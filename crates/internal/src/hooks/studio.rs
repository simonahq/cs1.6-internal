//! Studio renderer hooks: animation fixer, flat chams at the mesh-draw level, and shadow suppression.

use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::config::config::EspGroupConfig;
use crate::core::offsets::{
    Offsets, cl_entity as ent_off, engine_studio_api as esa, entity_state as es, studio as st,
    studio_interface as si,
};
use crate::sdk::cl_entity::{
    is_point_visible, local_player_eye, local_player_index, player_dead, player_team,
};
use crate::sdk::engine::EngineApi;
use crate::sdk::event_api::EventApi;
use crate::sdk::studio::EngineStudioApi;
use crate::sdk::vector::Vec3;
use crate::system::{gl, memory};

type DrawModelFn = unsafe extern "C" fn(flags: i32) -> i32;
type DrawPlayerFn = unsafe extern "C" fn(flags: i32, pplayer: *const u8) -> i32;
type DrawPointsFn = unsafe extern "C" fn();
type RenderShadowFn = unsafe extern "C" fn(i32, *const f32, *const f32, *const f32, *const f32);

static ORIG_DRAW_MODEL: AtomicUsize = AtomicUsize::new(0);
static ORIG_DRAW_PLAYER: AtomicUsize = AtomicUsize::new(0);
static ORIG_DRAW_POINTS: AtomicUsize = AtomicUsize::new(0);
static ORIG_RENDER_SHADOW: AtomicUsize = AtomicUsize::new(0);
static TABLE_ADDR: AtomicUsize = AtomicUsize::new(0);
static ENGINE_STUDIO_ADDR: AtomicUsize = AtomicUsize::new(0);
static POINTS_SLOT_ADDR: AtomicUsize = AtomicUsize::new(0);
static SHADOW_SLOT_ADDR: AtomicUsize = AtomicUsize::new(0);
static ENG_FUNCS_ADDR: AtomicUsize = AtomicUsize::new(0);
static EXTRA_INFO_ADDR: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Copy)]
struct ChamsCtx {
    through_wall: bool,
    through_color: [f32; 4],
    visible_color: [f32; 4],
}

thread_local! {
    static CHAMS_CTX: Cell<Option<ChamsCtx>> = const { Cell::new(None) };
    static SHADOWS_SUPPRESSED: Cell<bool> = const { Cell::new(false) };
}

struct ChamsCtxGuard {
    prev: Option<ChamsCtx>,
}

impl ChamsCtxGuard {
    fn enter(ctx: ChamsCtx) -> Self {
        let prev = CHAMS_CTX.with(|cell| cell.replace(Some(ctx)));
        Self { prev }
    }
}

impl Drop for ChamsCtxGuard {
    fn drop(&mut self) {
        CHAMS_CTX.with(|cell| cell.set(self.prev));
    }
}

struct ShadowSuppressGuard {
    prev: bool,
}

impl ShadowSuppressGuard {
    fn enter() -> Self {
        let prev = SHADOWS_SUPPRESSED.with(|cell| cell.replace(true));
        Self { prev }
    }
}

impl Drop for ShadowSuppressGuard {
    fn drop(&mut self) {
        SHADOWS_SUPPRESSED.with(|cell| cell.set(self.prev));
    }
}

#[inline]
unsafe fn read_i32(base: *const u8, off: usize) -> i32 {
    unsafe { base.add(off).cast::<i32>().read_unaligned() }
}

#[inline]
unsafe fn read_u8(base: *const u8, off: usize) -> u8 {
    unsafe { base.add(off).read() }
}

#[inline]
unsafe fn write_i32(base: *mut u8, off: usize, v: i32) {
    unsafe { base.add(off).cast::<i32>().write_unaligned(v) };
}

#[inline]
unsafe fn write_u8(base: *mut u8, off: usize, v: u8) {
    unsafe { base.add(off).write(v) };
}

struct CurStateRestore {
    ent: usize,
    rendermode: i32,
    renderamt: i32,
    renderfx: i32,
    rendercolor: [u8; 3],
}

impl CurStateRestore {
    unsafe fn save_and_clear(ent: *mut u8) -> Self {
        let base = unsafe { ent.add(ent_off::CURSTATE) };
        let restore = Self {
            ent: ent as usize,
            rendermode: unsafe { read_i32(base, es::RENDERMODE) },
            renderamt: unsafe { read_i32(base, es::RENDERAMT) },
            renderfx: unsafe { read_i32(base, es::RENDERFX) },
            rendercolor: [
                unsafe { read_u8(base, es::RENDERCOLOR) },
                unsafe { read_u8(base, es::RENDERCOLOR + 1) },
                unsafe { read_u8(base, es::RENDERCOLOR + 2) },
            ],
        };
        unsafe {
            write_i32(base, es::RENDERMODE, 0);
            write_i32(base, es::RENDERAMT, 0);
            write_i32(base, es::RENDERFX, 0);
        }
        restore
    }
}

impl Drop for CurStateRestore {
    fn drop(&mut self) {
        if self.ent == 0 {
            return;
        }
        let base = unsafe { (self.ent as *mut u8).add(ent_off::CURSTATE) };
        unsafe {
            write_i32(base, es::RENDERMODE, self.rendermode);
            write_i32(base, es::RENDERAMT, self.renderamt);
            write_i32(base, es::RENDERFX, self.renderfx);
            write_u8(base, es::RENDERCOLOR, self.rendercolor[0]);
            write_u8(base, es::RENDERCOLOR + 1, self.rendercolor[1]);
            write_u8(base, es::RENDERCOLOR + 2, self.rendercolor[2]);
        }
    }
}

#[inline]
unsafe fn read_vec3(base: *const u8, off: usize) -> Vec3 {
    unsafe {
        Vec3::new(
            base.add(off).cast::<f32>().read_unaligned(),
            base.add(off + 4).cast::<f32>().read_unaligned(),
            base.add(off + 8).cast::<f32>().read_unaligned(),
        )
    }
}

#[inline]
unsafe fn write_vec3(base: *mut u8, off: usize, v: Vec3) {
    unsafe {
        base.add(off).cast::<f32>().write_unaligned(v.x);
        base.add(off + 4).cast::<f32>().write_unaligned(v.y);
        base.add(off + 8).cast::<f32>().write_unaligned(v.z);
    }
}

struct OriginRestore {
    ent: usize,
    pplayer: usize,
    origin: Vec3,
    cur_origin: Vec3,
    pplayer_origin: Vec3,
}

impl OriginRestore {
    unsafe fn save_and_set(ent: *mut u8, pplayer: *mut u8, pos: Vec3) -> Self {
        let origin = unsafe { read_vec3(ent, ent_off::ORIGIN) };
        let cur_origin = unsafe { read_vec3(ent, ent_off::CURSTATE + es::ORIGIN) };
        let cur_state_ptr = unsafe { ent.add(ent_off::CURSTATE) } as usize;
        let pplayer_addr = if !pplayer.is_null() && (pplayer as usize) != cur_state_ptr {
            pplayer as usize
        } else {
            0
        };
        let pplayer_origin = if pplayer_addr != 0 {
            unsafe { read_vec3(pplayer, es::ORIGIN) }
        } else {
            Vec3::default()
        };

        unsafe {
            write_vec3(ent, ent_off::ORIGIN, pos);
            write_vec3(ent, ent_off::CURSTATE + es::ORIGIN, pos);
            if pplayer_addr != 0 {
                write_vec3(pplayer, es::ORIGIN, pos);
            }
        }
        Self {
            ent: ent as usize,
            pplayer: pplayer_addr,
            origin,
            cur_origin,
            pplayer_origin,
        }
    }
}

impl Drop for OriginRestore {
    fn drop(&mut self) {
        if self.ent != 0 {
            let ent = self.ent as *mut u8;
            unsafe {
                write_vec3(ent, ent_off::ORIGIN, self.origin);
                write_vec3(ent, ent_off::CURSTATE + es::ORIGIN, self.cur_origin);
            }
        }
        if self.pplayer != 0 {
            unsafe {
                write_vec3(self.pplayer as *mut u8, es::ORIGIN, self.pplayer_origin);
            }
        }
    }
}

unsafe fn entity_world_origin(ent: *const u8) -> Vec3 {
    let origin = unsafe { read_vec3(ent, ent_off::ORIGIN) };
    if origin.x == 0.0 && origin.y == 0.0 && origin.z == 0.0 {
        unsafe { read_vec3(ent, ent_off::CURSTATE + es::ORIGIN) }
    } else {
        origin
    }
}

unsafe fn draw_ghost_model<F: FnMut(i32) -> i32>(
    ent: *mut u8,
    pplayer: *mut u8,
    flags: i32,
    studio_api: Option<EngineStudioApi>,
    ghost_origin: Vec3,
    color: [f32; 4],
    call: &mut F,
) {
    if studio_api.is_some_and(|s| !s.is_hardware()) {
        return;
    }
    let gl_state = gl::GlState::capture();
    let _origin_restore = unsafe { OriginRestore::save_and_set(ent, pplayer, ghost_origin) };
    let _face_restore = unsafe { ForceFaceRestore::clear(studio_api) };
    let _state_restore = unsafe { CurStateRestore::save_and_clear(ent) };
    let _chams_guard = ChamsCtxGuard::enter(ChamsCtx {
        through_wall: false,
        through_color: color,
        visible_color: color,
    });
    let _shadow_guard = ShadowSuppressGuard::enter();
    let _ = call(flags);
    gl_state.restore();
}

struct LocalPitchRestore {
    ent: *mut u8,
    old_ent_pitch: f32,
    old_state_pitch: f32,
}

impl LocalPitchRestore {
    unsafe fn save_and_set(ent: *mut u8, pitch: f32) -> Self {
        let old_ent_pitch = unsafe { ent.add(ent_off::ANGLES).cast::<f32>().read_unaligned() };
        let old_state_pitch = unsafe {
            ent.add(ent_off::CURSTATE + es::ANGLES)
                .cast::<f32>()
                .read_unaligned()
        };
        unsafe {
            ent.add(ent_off::ANGLES)
                .cast::<f32>()
                .write_unaligned(pitch);
            ent.add(ent_off::CURSTATE + es::ANGLES)
                .cast::<f32>()
                .write_unaligned(pitch);
        }
        Self {
            ent,
            old_ent_pitch,
            old_state_pitch,
        }
    }
}

impl Drop for LocalPitchRestore {
    fn drop(&mut self) {
        unsafe {
            self.ent
                .add(ent_off::ANGLES)
                .cast::<f32>()
                .write_unaligned(self.old_ent_pitch);
            self.ent
                .add(ent_off::CURSTATE + es::ANGLES)
                .cast::<f32>()
                .write_unaligned(self.old_state_pitch);
        }
    }
}

struct ForceFaceRestore {
    api: Option<EngineStudioApi>,
    old: i32,
}

impl ForceFaceRestore {
    unsafe fn clear(api: Option<EngineStudioApi>) -> Self {
        let old = api.map(|a| a.get_force_face_flags()).unwrap_or(0);
        if let Some(a) = api {
            a.set_force_face_flags(0);
        }
        Self { api, old }
    }
}

impl Drop for ForceFaceRestore {
    fn drop(&mut self) {
        if let Some(api) = self.api {
            api.set_force_face_flags(self.old);
        }
    }
}

fn entity_visible(api: EngineApi, ent: *const u8) -> bool {
    let Some(eye) = local_player_eye(api) else {
        return true;
    };
    let mut origin = unsafe {
        Vec3::new(
            ent.add(ent_off::ORIGIN).cast::<f32>().read_unaligned(),
            ent.add(ent_off::ORIGIN + 4).cast::<f32>().read_unaligned(),
            ent.add(ent_off::ORIGIN + 8).cast::<f32>().read_unaligned(),
        )
    };
    if origin.x == 0.0 && origin.y == 0.0 && origin.z == 0.0 {
        let cs = unsafe { ent.add(ent_off::CURSTATE + es::ORIGIN) };
        origin = unsafe {
            Vec3::new(
                cs.cast::<f32>().read_unaligned(),
                cs.add(4).cast::<f32>().read_unaligned(),
                cs.add(8).cast::<f32>().read_unaligned(),
            )
        };
    }
    let target = Vec3::new(origin.x, origin.y, origin.z + 28.0);
    is_point_visible(eye, target, EventApi::from_engine(api))
}

unsafe fn draw_entity<F: FnMut(i32) -> i32>(
    ent: *mut u8,
    pplayer: *mut u8,
    flags: i32,
    mut call: F,
) -> i32 {
    if ent.is_null() {
        return call(flags);
    }
    let engfuncs = ENG_FUNCS_ADDR.load(Ordering::Acquire);
    let Some(api) = EngineApi::from_addr(engfuncs) else {
        return call(flags);
    };
    let studio_api = EngineStudioApi::from_addr(ENGINE_STUDIO_ADDR.load(Ordering::Acquire));
    let is_player = unsafe { read_i32(ent, ent_off::PLAYER) } != 0;
    if !is_player {
        let cfg = crate::core::runtime::config_snapshot();
        if cfg.visuals.hands_chams.value
            && (flags & st::STUDIO_RENDER) != 0
            && api.view_model().is_some_and(|vm| std::ptr::eq(vm, ent))
            && studio_api.is_none_or(|s| s.is_hardware())
        {
            let gl_state = gl::GlState::capture();
            let _face_restore = unsafe { ForceFaceRestore::clear(studio_api) };
            let _state_restore = unsafe { CurStateRestore::save_and_clear(ent) };
            let c = cfg.visuals.hands_chams_color;
            let _chams_guard = ChamsCtxGuard::enter(ChamsCtx {
                through_wall: false,
                through_color: c,
                visible_color: c,
            });
            let result = call(flags);
            gl_state.restore();
            return result;
        }
        return call(flags);
    }
    let cfg = crate::core::runtime::config_snapshot();
    let index = unsafe { read_i32(ent, ent_off::INDEX) };
    let local_idx = local_player_index(api);
    if index == local_idx {
        let _pitch_restore = if cfg.visuals.thirdperson.value && (flags & st::STUDIO_RENDER) != 0 {
            crate::features::anti_aim::last_active_pitch()
                .map(|aa_pitch| unsafe { LocalPitchRestore::save_and_set(ent, -aa_pitch / 3.0) })
        } else {
            None
        };
        if cfg.combat.fakelag.value
            && cfg.combat.fakelag_chams
            && (flags & st::STUDIO_RENDER) != 0
            && let Some(ghost_origin) = crate::features::fake_lag::last_sent_origin()
        {
            let cur_origin = unsafe { entity_world_origin(ent) };
            let moved = cur_origin.sub(ghost_origin).length_3d() > 3.0;
            let stationary_aa = crate::features::fake_lag::is_choking()
                && crate::features::anti_aim::last_active_pitch().is_some();
            if moved || stationary_aa {
                unsafe {
                    draw_ghost_model(
                        ent,
                        pplayer,
                        flags,
                        studio_api,
                        ghost_origin,
                        cfg.combat.fakelag_chams_color,
                        &mut call,
                    );
                }
            }
        }
        return call(flags);
    }
    let extra_info = EXTRA_INFO_ADDR.load(Ordering::Acquire);
    let local_team = player_team(extra_info, local_idx);
    let team = player_team(extra_info, index);
    let is_teammate = local_team != 0 && team == local_team;
    let group: &EspGroupConfig = if is_teammate {
        &cfg.esp.teammate
    } else {
        &cfg.esp.enemy
    };

    let client_time = api.client_time().unwrap_or(0.0);
    let is_dead = player_dead(extra_info, index);

    if !is_teammate
        && !is_dead
        && cfg.combat.backtrack.value
        && cfg.combat.backtrack_chams
        && (flags & st::STUDIO_RENDER) != 0
        && let Some(ghost_origin) = crate::features::backtrack::oldest_origin(
            index,
            cfg.combat.backtrack_ms.effective_value(),
            client_time,
        )
    {
        let cur_origin = unsafe { entity_world_origin(ent) };
        if cur_origin.sub(ghost_origin).length_3d() > 5.0 {
            unsafe {
                draw_ghost_model(
                    ent,
                    pplayer,
                    flags,
                    studio_api,
                    ghost_origin,
                    cfg.combat.backtrack_chams_color,
                    &mut call,
                );
            }
        }
    }

    let _anim_restore = if cfg.anim_fixer.enabled.value {
        crate::features::animation_fixer::apply(ent, client_time)
    } else {
        None
    };

    if !(group.enabled.value && group.chams)
        || (flags & st::STUDIO_RENDER) == 0
        || is_dead
        || (group.only_visible && !entity_visible(api, ent))
    {
        return call(flags);
    }

    if studio_api.map(|s| !s.is_hardware()).unwrap_or(false) {
        return call(flags);
    }
    let gl_state = gl::GlState::capture();
    let _face_restore = unsafe { ForceFaceRestore::clear(studio_api) };
    let _state_restore = unsafe { CurStateRestore::save_and_clear(ent) };
    let _chams_guard = ChamsCtxGuard::enter(ChamsCtx {
        through_wall: group.chams_through_wall && !group.only_visible,
        through_color: group.chams_through_wall_color,
        visible_color: group.chams_visible,
    });
    let _shadow_guard = ShadowSuppressGuard::enter();
    let result = call(flags);
    gl_state.restore();
    result
}

unsafe extern "C" fn hooked_draw_points() {
    let orig = ORIG_DRAW_POINTS.load(Ordering::Acquire);
    if orig == 0 {
        return;
    }
    let func: DrawPointsFn = unsafe { std::mem::transmute(orig) };
    let ctx = CHAMS_CTX.with(|cell| cell.get());
    let Some(ctx) = ctx else {
        unsafe { func() };
        return;
    };
    if ctx.through_wall {
        gl::begin_through_wall_pass(ctx.through_color);
        unsafe { func() };
    }
    gl::begin_visible_pass(ctx.visible_color);
    unsafe { func() };
}

unsafe extern "C" fn hooked_render_shadow(
    sprite: i32,
    p1: *const f32,
    p2: *const f32,
    p3: *const f32,
    p4: *const f32,
) {
    if SHADOWS_SUPPRESSED.with(|cell| cell.get()) {
        return;
    }
    let orig = ORIG_RENDER_SHADOW.load(Ordering::Acquire);
    if orig != 0 {
        let func: RenderShadowFn = unsafe { std::mem::transmute(orig) };
        unsafe { func(sprite, p1, p2, p3, p4) };
    }
}

unsafe extern "C" fn hooked_draw_model(flags: i32) -> i32 {
    let orig = ORIG_DRAW_MODEL.load(Ordering::Acquire);
    if orig == 0 {
        return 0;
    }
    let func: DrawModelFn = unsafe { std::mem::transmute(orig) };
    let ent = EngineStudioApi::from_addr(ENGINE_STUDIO_ADDR.load(Ordering::Acquire))
        .map(|s| s.get_current_entity() as *mut u8)
        .unwrap_or(std::ptr::null_mut());
    if ent.is_null() {
        return unsafe { func(flags) };
    }
    unsafe { draw_entity(ent, std::ptr::null_mut(), flags, |f| func(f)) }
}

unsafe extern "C" fn hooked_draw_player(flags: i32, pplayer: *const u8) -> i32 {
    let orig = ORIG_DRAW_PLAYER.load(Ordering::Acquire);
    if orig == 0 {
        return 0;
    }
    let func: DrawPlayerFn = unsafe { std::mem::transmute(orig) };
    let ent = EngineStudioApi::from_addr(ENGINE_STUDIO_ADDR.load(Ordering::Acquire))
        .map(|s| s.get_current_entity() as *mut u8)
        .unwrap_or(std::ptr::null_mut());
    if ent.is_null() {
        return unsafe { func(flags, pplayer) };
    }
    unsafe { draw_entity(ent, pplayer as *mut u8, flags, |f| func(f, pplayer)) }
}

#[inline]
unsafe fn patch_slot(slot: *mut usize, value: usize) -> bool {
    let len = std::mem::size_of::<usize>();
    if let Ok(old_prot) = unsafe { memory::make_rwx(slot.cast::<u8>(), len) } {
        unsafe {
            slot.write_volatile(value);
            memory::restore_prot(slot.cast::<u8>(), len, old_prot);
        }
        true
    } else {
        false
    }
}

/// Replaces `r_studio_interface_t::StudioDrawModel/StudioDrawPlayer` and the
/// `IEngineStudio::StudioDrawPoints/StudioRenderShadow` slots using pre-resolved `offsets`.
pub fn install(offsets: &Offsets) -> bool {
    let table = offsets.studio_interface;
    let engine_studio = offsets.engine_studio_interface;
    if table == 0 {
        return false;
    }

    TABLE_ADDR.store(table, Ordering::Release);
    ENGINE_STUDIO_ADDR.store(engine_studio, Ordering::Release);
    ENG_FUNCS_ADDR.store(offsets.g_engfuncs, Ordering::Release);
    EXTRA_INFO_ADDR.store(offsets.g_player_extra_info, Ordering::Release);

    if engine_studio != 0 && ORIG_DRAW_POINTS.load(Ordering::Acquire) == 0 {
        let points_slot = (engine_studio + esa::STUDIO_DRAW_POINTS) as *mut usize;
        let orig_points = unsafe { points_slot.read_volatile() };
        let hook_points = hooked_draw_points as *const () as usize;
        if orig_points != 0 && orig_points != hook_points {
            ORIG_DRAW_POINTS.store(orig_points, Ordering::Release);
            POINTS_SLOT_ADDR.store(points_slot as usize, Ordering::Release);
            let _ = unsafe { patch_slot(points_slot, hook_points) };
        }
        let shadow_slot = (engine_studio + esa::STUDIO_RENDER_SHADOW) as *mut usize;
        let orig_shadow = unsafe { shadow_slot.read_volatile() };
        let hook_shadow = hooked_render_shadow as *const () as usize;
        if orig_shadow != 0 && orig_shadow != hook_shadow {
            ORIG_RENDER_SHADOW.store(orig_shadow, Ordering::Release);
            SHADOW_SLOT_ADDR.store(shadow_slot as usize, Ordering::Release);
            let _ = unsafe { patch_slot(shadow_slot, hook_shadow) };
        }
    }

    if ORIG_DRAW_PLAYER.load(Ordering::Acquire) == 0 {
        let slot_model = (table + si::STUDIO_DRAW_MODEL) as *mut usize;
        let slot_player = (table + si::STUDIO_DRAW_PLAYER) as *mut usize;
        let orig_model = unsafe { slot_model.read_volatile() };
        let orig_player = unsafe { slot_player.read_volatile() };
        let hook_model = hooked_draw_model as *const () as usize;
        let hook_player = hooked_draw_player as *const () as usize;
        if orig_model == 0
            || orig_player == 0
            || orig_model == hook_model
            || orig_player == hook_player
        {
            return false;
        }
        ORIG_DRAW_MODEL.store(orig_model, Ordering::Release);
        ORIG_DRAW_PLAYER.store(orig_player, Ordering::Release);
        let ok_model = unsafe { patch_slot(slot_model, hook_model) };
        let ok_player = unsafe { patch_slot(slot_player, hook_player) };
        return ok_model && ok_player;
    }

    true
}

/// Restores all original studio function pointers.
pub fn uninstall() {
    let table = TABLE_ADDR.swap(0, Ordering::AcqRel);
    let orig_model = ORIG_DRAW_MODEL.swap(0, Ordering::AcqRel);
    let orig_player = ORIG_DRAW_PLAYER.swap(0, Ordering::AcqRel);
    let points_slot = POINTS_SLOT_ADDR.swap(0, Ordering::AcqRel);
    let orig_points = ORIG_DRAW_POINTS.swap(0, Ordering::AcqRel);
    let shadow_slot = SHADOW_SLOT_ADDR.swap(0, Ordering::AcqRel);
    let orig_shadow = ORIG_RENDER_SHADOW.swap(0, Ordering::AcqRel);
    if table != 0 {
        if orig_model != 0 {
            let _ =
                unsafe { patch_slot((table + si::STUDIO_DRAW_MODEL) as *mut usize, orig_model) };
        }
        if orig_player != 0 {
            let _ =
                unsafe { patch_slot((table + si::STUDIO_DRAW_PLAYER) as *mut usize, orig_player) };
        }
    }
    if points_slot != 0 && orig_points != 0 {
        let _ = unsafe { patch_slot(points_slot as *mut usize, orig_points) };
    }
    if shadow_slot != 0 && orig_shadow != 0 {
        let _ = unsafe { patch_slot(shadow_slot as *mut usize, orig_shadow) };
    }
    SHADOWS_SUPPRESSED.with(|cell| cell.set(false));
    ENGINE_STUDIO_ADDR.store(0, Ordering::Release);
    ENG_FUNCS_ADDR.store(0, Ordering::Release);
    EXTRA_INFO_ADDR.store(0, Ordering::Release);
}
