//! Cross-platform `CL_CreateMove` x86-32 inline detour and feature dispatcher.

use std::cell::Cell;
use std::ffi::c_int;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::config::Config;
use crate::core::offsets::Offsets;
use crate::sdk::cl_entity::{is_local_player_spectating, local_player_eye, local_viewmodel_name};
use crate::sdk::engine::EngineApi;
use crate::sdk::event_api::EventApi;
use crate::sdk::pmove::{self, PlayerMoveState};
use crate::sdk::vec::Vec3;
use crate::sdk::weapons::WeaponSlot;
use crate::sdk::{buttons, usercmd::UserCmd};
use crate::system::memory::InlineDetour;

thread_local! {
    static MENU_LOCKED_ANGLES: Cell<Option<Vec3>> = const { Cell::new(None) };
}

type ClCreateMoveFn = unsafe extern "C" fn(frametime: f32, cmd: *mut UserCmd, active: c_int);

static HOOK_ACTIVE: AtomicBool = AtomicBool::new(false);
static DETOUR: InlineDetour = InlineDetour::new();
static PMOVE_PTR_ADDR: AtomicUsize = AtomicUsize::new(0);
static ENG_FUNCS_ADDR: AtomicUsize = AtomicUsize::new(0);
static EXTRA_INFO_ADDR: AtomicUsize = AtomicUsize::new(0);
static SCREENFADE_ADDR: AtomicUsize = AtomicUsize::new(0);
static ENGINE_STUDIO_ADDR: AtomicUsize = AtomicUsize::new(0);
static HUD_FOV_ADDR: AtomicUsize = AtomicUsize::new(0);

fn apply_menu_angle_lock(cfg: &Config, cmd: &mut UserCmd, api: Option<EngineApi>) {
    if cfg.menu_open {
        // Block attack inputs and freeze viewangles while the menu is open.
        cmd.buttons &= !(buttons::IN_ATTACK | buttons::IN_ATTACK2);
        let locked = MENU_LOCKED_ANGLES.with(|cell| match cell.get() {
            Some(ang) => ang,
            None => {
                let ang = cmd.viewangles;
                cell.set(Some(ang));
                ang
            }
        });
        cmd.viewangles = locked;
        if let Some(engine) = api {
            engine.set_view_angles(locked);
        }
    } else {
        MENU_LOCKED_ANGLES.with(|cell| cell.set(None));
    }
}

fn run_movement_features(
    cfg: &Config,
    cmd: &mut UserCmd,
    state: &PlayerMoveState,
    frametime: f32,
    speed_2d: f32,
    api: Option<EngineApi>,
) {
    let need_ground_height = cfg.movement.double_duck.value
        || (cfg.movement.jumpbug.value
            && (state.flags & crate::sdk::consts::FL_ONGROUND) == 0
            && state.fall_velocity > 0.0);
    let ground_height = if need_ground_height {
        let ev = api.and_then(EventApi::from_engine);
        crate::features::double_duck::height_to_ground(state.origin, state.flags, state.usehull, ev)
    } else {
        None
    };

    crate::features::bhop::run(cfg, cmd, state.flags);
    crate::features::double_duck::run(cfg, cmd, state.flags, ground_height);
    crate::features::fastrun::run(cfg, cmd, state.flags, speed_2d, state.fall_velocity);
    crate::features::airstrafer::run(
        cfg,
        cmd,
        state.flags,
        state.movetype,
        state.velocity,
        frametime,
        state.maxspeed,
        state.client_maxspeed,
    );
    crate::features::jumpbug::run(
        cfg,
        cmd,
        state.flags,
        state.usehull,
        state.fall_velocity,
        ground_height,
        frametime,
    );
}

#[allow(clippy::too_many_arguments)]
fn run_combat_features(
    cfg: &Config,
    frametime: f32,
    cmd: &mut UserCmd,
    state: &PlayerMoveState,
    speed_2d: f32,
    api: Option<EngineApi>,
    engfuncs_addr: usize,
    extra_info_addr: usize,
    screenfade_addr: usize,
    studio_iface_addr: usize,
) {
    let mut silent = crate::core::silent_angles::SilentAngles::begin(cmd.viewangles);
    let weapon = api
        .and_then(local_viewmodel_name)
        .and_then(|name| WeaponSlot::from_viewmodel(&name));
    let rage_active = cfg.rage.master.value && cfg.rage.active_profile(weapon).enabled.value;
    let profile = cfg.aim.active_profile(weapon);
    let punch = {
        let ref_punch = crate::hooks::calc_refdef::last_punchangle();
        if ref_punch.x != 0.0 || ref_punch.y != 0.0 {
            ref_punch
        } else {
            state.punchangle
        }
    };
    let hud_fov = HUD_FOV_ADDR.load(Ordering::Acquire);
    let is_scoped = crate::hooks::post_run_cmd::is_local_scoped(hud_fov);
    let random_seed = crate::hooks::post_run_cmd::last_random_seed();
    let can_attack = crate::hooks::post_run_cmd::can_attack();
    let next_primary_attack = crate::hooks::post_run_cmd::last_next_primary_attack();
    let pmove_eye = if state.origin.length_3d() > 1.0 {
        state.origin.add(state.view_ofs)
    } else {
        api.and_then(local_player_eye).unwrap_or_default()
    };
    let mut rage_fired = false;

    crate::features::backtrack::record_players(
        cfg,
        engfuncs_addr,
        extra_info_addr,
        studio_iface_addr,
    );

    if cfg.rage.master.value {
        rage_fired = crate::features::ragebot::run(
            cfg,
            cmd,
            &mut silent,
            weapon,
            state.flags,
            state.old_buttons,
            pmove_eye,
            state.velocity,
            can_attack,
            punch,
            random_seed,
            engfuncs_addr,
            extra_info_addr,
            studio_iface_addr,
            hud_fov,
        );
        crate::features::antiaim::run(
            cfg,
            cmd,
            &mut silent,
            weapon,
            state.movetype,
            engfuncs_addr,
            extra_info_addr,
            studio_iface_addr,
        );
    } else if cfg.aim.master.value {
        crate::features::triggerbot::run(
            cfg,
            cmd,
            weapon,
            pmove_eye,
            punch,
            engfuncs_addr,
            extra_info_addr,
            screenfade_addr,
            studio_iface_addr,
            hud_fov,
        );
        let aim_bt = (profile.backtrack && cfg.combat.backtrack.value)
            .then(|| cfg.combat.backtrack_ms.effective_value());
        let aimed = crate::features::aimbot::run(
            profile,
            cmd,
            &mut silent,
            pmove_eye,
            if cfg.combat.no_recoil.value {
                Vec3::default()
            } else {
                punch
            },
            aim_bt,
            engfuncs_addr,
            extra_info_addr,
            screenfade_addr,
            studio_iface_addr,
        );
        if !aimed && !cfg.combat.no_recoil.value {
            crate::features::rcs::run(&profile.rcs, cmd, punch, api);
            silent.sync_real_angles(cmd.viewangles);
        } else {
            crate::features::rcs::sync_punch(punch);
        }
    }

    if !rage_active {
        crate::features::autopistol::run(cfg, cmd, weapon);
    }
    silent.apply(cmd);
    if !rage_fired {
        crate::features::norecoil::run(cfg, cmd, punch);
        crate::features::nospread::run(
            cfg,
            cmd,
            weapon,
            state.flags,
            speed_2d,
            frametime,
            random_seed,
            can_attack,
            is_scoped,
        );
    }
    crate::features::backtrack::apply_lerp(cfg, cmd, punch, engfuncs_addr);
    crate::features::fakelag::run(
        cfg,
        cmd,
        state.origin,
        state.in_duck,
        speed_2d,
        frametime,
        if rage_fired { 0.0 } else { next_primary_attack },
    );
    crate::features::bullet_tracers::on_create_move(
        cfg,
        cmd,
        weapon,
        state.flags,
        speed_2d,
        is_scoped,
        pmove_eye,
        can_attack || rage_fired,
        random_seed,
        punch,
        api,
    );
}

/// Runs per-tick movement/aim/RCS/combat features and input guards against the outgoing `UserCmd`.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn on_create_move_state(
    cfg: &Config,
    frametime: f32,
    cmd: &mut UserCmd,
    state: PlayerMoveState,
    engfuncs_addr: usize,
    extra_info_addr: usize,
    screenfade_addr: usize,
    studio_iface_addr: usize,
) {
    let api = EngineApi::from_addr(engfuncs_addr);
    apply_menu_angle_lock(cfg, cmd, api);

    if state.dead || state.spectator {
        crate::features::rcs::reset();
        crate::hooks::netchan::set_choke(false);
        return;
    }
    if let Some(engine) = api
        && is_local_player_spectating(engine, extra_info_addr)
    {
        crate::features::rcs::reset();
        crate::hooks::netchan::set_choke(false);
        return;
    }

    let speed_2d = state.velocity.length_2d();
    run_movement_features(cfg, cmd, &state, frametime, speed_2d, api);
    run_combat_features(
        cfg,
        frametime,
        cmd,
        &state,
        speed_2d,
        api,
        engfuncs_addr,
        extra_info_addr,
        screenfade_addr,
        studio_iface_addr,
    );
}

/// Convenience wrapper for unit tests and flag-only callers.
#[inline]
pub fn on_create_move(
    cfg: &Config,
    cmd: &mut UserCmd,
    flags: i32,
    engfuncs_addr: usize,
    extra_info_addr: usize,
    screenfade_addr: usize,
    studio_iface_addr: usize,
) {
    on_create_move_state(
        cfg,
        1.0 / 100.0,
        cmd,
        PlayerMoveState {
            flags,
            ..Default::default()
        },
        engfuncs_addr,
        extra_info_addr,
        screenfade_addr,
        studio_iface_addr,
    );
}

unsafe extern "C" fn hooked_cl_create_move(frametime: f32, cmd: *mut UserCmd, active: c_int) {
    let tramp = DETOUR.trampoline();
    if tramp != 0 {
        let orig: ClCreateMoveFn = unsafe { std::mem::transmute(tramp) };
        unsafe { orig(frametime, cmd, active) };
    }

    if !HOOK_ACTIVE.load(Ordering::Acquire) || active == 0 || cmd.is_null() {
        crate::hooks::netchan::set_choke(false);
        return;
    }

    let pmove_var = PMOVE_PTR_ADDR.load(Ordering::Acquire);
    if let Some(state) = unsafe { pmove::read_state_from_ptr_var(pmove_var) } {
        let engfuncs = ENG_FUNCS_ADDR.load(Ordering::Acquire);
        let extra_info = EXTRA_INFO_ADDR.load(Ordering::Acquire);
        let screenfade = SCREENFADE_ADDR.load(Ordering::Acquire);
        let studio_iface = ENGINE_STUDIO_ADDR.load(Ordering::Acquire);
        crate::core::runtime::on_create_move(
            frametime,
            unsafe { &mut *cmd },
            state,
            engfuncs,
            extra_info,
            screenfade,
            studio_iface,
        );
    } else {
        crate::hooks::netchan::set_choke(false);
    }
}

/// Installs the `CL_CreateMove` inline detour using pre-resolved `offsets`.
pub fn install(offsets: &Offsets) -> bool {
    if HOOK_ACTIVE.load(Ordering::Acquire) {
        return true;
    }

    let target = offsets.cl_create_move as *mut u8;
    if target.is_null() {
        return false;
    }

    PMOVE_PTR_ADDR.store(offsets.pmove_ptr_addr, Ordering::Release);
    ENG_FUNCS_ADDR.store(offsets.g_engfuncs, Ordering::Release);
    EXTRA_INFO_ADDR.store(offsets.g_player_extra_info, Ordering::Release);
    SCREENFADE_ADDR.store(offsets.g_screenfade, Ordering::Release);
    ENGINE_STUDIO_ADDR.store(offsets.engine_studio_interface, Ordering::Release);
    HUD_FOV_ADDR.store(offsets.g_hud_fov, Ordering::Release);
    if !unsafe { DETOUR.install(target, hooked_cl_create_move as *const () as usize) } {
        return false;
    }
    HOOK_ACTIVE.store(true, Ordering::Release);
    true
}

/// Restores the original `CL_CreateMove` prologue and page protection.
pub fn uninstall() {
    if !HOOK_ACTIVE.swap(false, Ordering::AcqRel) {
        return;
    }

    unsafe { DETOUR.uninstall() };

    PMOVE_PTR_ADDR.store(0, Ordering::Release);
    ENG_FUNCS_ADDR.store(0, Ordering::Release);
    EXTRA_INFO_ADDR.store(0, Ordering::Release);
    SCREENFADE_ADDR.store(0, Ordering::Release);
    ENGINE_STUDIO_ADDR.store(0, Ordering::Release);
    HUD_FOV_ADDR.store(0, Ordering::Release);
}
