//! Inline detour for `V_CalcRefdef`: visual No-Recoil punch removal and Thirdperson camera.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use crate::core::offsets::{Offsets, cl_entity, movevars, ref_params, trace};
use crate::sdk::engine::EngineApi;
use crate::sdk::event_api::EventApi;
use crate::sdk::vector::Vec3;
use crate::system::memory::InlineDetour;

type VCalcRefdefFn = unsafe extern "C" fn(pparams: *mut u8);

static HOOK_ACTIVE: AtomicBool = AtomicBool::new(false);
static DETOUR: InlineDetour = InlineDetour::new();
static ENG_FUNCS_ADDR: AtomicUsize = AtomicUsize::new(0);
static PMOVE_PTR_ADDR: AtomicUsize = AtomicUsize::new(0);
static EXTRA_INFO_ADDR: AtomicUsize = AtomicUsize::new(0);
static LAST_PUNCH_X: AtomicU32 = AtomicU32::new(0);
static LAST_PUNCH_Y: AtomicU32 = AtomicU32::new(0);
static LAST_PUNCH_Z: AtomicU32 = AtomicU32::new(0);
static LAST_FWD_X: AtomicU32 = AtomicU32::new(0);
static LAST_FWD_Y: AtomicU32 = AtomicU32::new(0);
static LAST_FWD_Z: AtomicU32 = AtomicU32::new(0);
static LAST_RIGHT_X: AtomicU32 = AtomicU32::new(0);
static LAST_RIGHT_Y: AtomicU32 = AtomicU32::new(0);
static LAST_RIGHT_Z: AtomicU32 = AtomicU32::new(0);
static LAST_MOVEVARS: AtomicUsize = AtomicUsize::new(0);
static IN_CALC_REFDEF: AtomicBool = AtomicBool::new(false);
static LAST_AIR_ACCEL: AtomicU32 = AtomicU32::new(10.0f32.to_bits());
static LAST_MV_MAXSPEED: AtomicU32 = AtomicU32::new(250.0f32.to_bits());

/// Returns `(airaccelerate, maxspeed)` captured from `movevars_s`.
#[inline]
pub fn last_movevars_air() -> (f32, f32) {
    (
        f32::from_bits(LAST_AIR_ACCEL.load(Ordering::Acquire)),
        f32::from_bits(LAST_MV_MAXSPEED.load(Ordering::Acquire)),
    )
}

/// Returns `true` while `V_CalcRefdef` is executing so `CL_IsThirdPerson` does not corrupt
/// GoldSrc's camera angles (`cam_ofs`) while still enabling 3rd-person player model rendering.
#[inline]
pub fn is_in_calc_refdef() -> bool {
    IN_CALC_REFDEF.load(Ordering::Acquire)
}

struct CalcRefdefGuard;

impl CalcRefdefGuard {
    fn enter() -> Self {
        IN_CALC_REFDEF.store(true, Ordering::Release);
        Self
    }
}

impl Drop for CalcRefdefGuard {
    fn drop(&mut self) {
        IN_CALC_REFDEF.store(false, Ordering::Release);
    }
}

/// Returns the latest `movevars_s *` captured from `ref_params_s::movevars`.
#[inline]
pub fn last_movevars() -> usize {
    LAST_MOVEVARS.load(Ordering::Acquire)
}

/// Clears the cached `movevars_s *` pointer on unload/disconnect.
#[inline]
pub fn clear_movevars() {
    LAST_MOVEVARS.store(0, Ordering::Release);
    LAST_AIR_ACCEL.store(10.0f32.to_bits(), Ordering::Release);
    LAST_MV_MAXSPEED.store(250.0f32.to_bits(), Ordering::Release);
}

/// Returns the pre-zeroed `ref_params_s::punchangle` captured before `V_CalcRefdef`.
#[inline]
pub fn last_punchangle() -> Vec3 {
    Vec3::new(
        f32::from_bits(LAST_PUNCH_X.load(Ordering::Acquire)),
        f32::from_bits(LAST_PUNCH_Y.load(Ordering::Acquire)),
        f32::from_bits(LAST_PUNCH_Z.load(Ordering::Acquire)),
    )
}

/// Returns the latest camera `(forward, right)` basis vectors captured from `V_CalcRefdef`.
#[inline]
pub fn last_camera_basis() -> (Vec3, Vec3) {
    (
        Vec3::new(
            f32::from_bits(LAST_FWD_X.load(Ordering::Acquire)),
            f32::from_bits(LAST_FWD_Y.load(Ordering::Acquire)),
            f32::from_bits(LAST_FWD_Z.load(Ordering::Acquire)),
        ),
        Vec3::new(
            f32::from_bits(LAST_RIGHT_X.load(Ordering::Acquire)),
            f32::from_bits(LAST_RIGHT_Y.load(Ordering::Acquire)),
            f32::from_bits(LAST_RIGHT_Z.load(Ordering::Acquire)),
        ),
    )
}

#[inline]
unsafe fn read_vec3(base: *const u8, off: usize) -> Vec3 {
    let p = unsafe { base.add(off).cast::<[f32; 3]>().read_unaligned() };
    Vec3::new(p[0], p[1], p[2])
}

#[inline]
unsafe fn write_vec3(base: *mut u8, off: usize, v: Vec3) {
    unsafe {
        base.add(off)
            .cast::<[f32; 3]>()
            .write_unaligned([v.x, v.y, v.z]);
    }
}

unsafe extern "C" fn hooked_v_calc_refdef(pparams: *mut u8) {
    let active = HOOK_ACTIVE.load(Ordering::Acquire) && !pparams.is_null();
    let cfg = if active {
        Some(crate::core::runtime::config_snapshot())
    } else {
        None
    };

    if let Some(ref c) = cfg {
        let punch = unsafe { read_vec3(pparams, ref_params::PUNCHANGLE) };
        LAST_PUNCH_X.store(punch.x.to_bits(), Ordering::Release);
        LAST_PUNCH_Y.store(punch.y.to_bits(), Ordering::Release);
        LAST_PUNCH_Z.store(punch.z.to_bits(), Ordering::Release);
        // Zero `pparams->punchangle` before `V_CalcRefdef` so the engine does not add recoil kick to the camera.
        if c.combat.no_recoil.value {
            unsafe { write_vec3(pparams, ref_params::PUNCHANGLE, Vec3::default()) };
        }
    }

    let tramp = DETOUR.trampoline();
    if tramp != 0 {
        let _guard = CalcRefdefGuard::enter();
        let orig: VCalcRefdefFn = unsafe { std::mem::transmute(tramp) };
        unsafe { orig(pparams) };
    }

    let Some(cfg) = cfg else {
        return;
    };

    let cam_fwd = unsafe { read_vec3(pparams, ref_params::FORWARD) };
    let cam_right = unsafe { read_vec3(pparams, ref_params::RIGHT) };
    let movevars = unsafe { pparams.add(ref_params::MOVEVARS).cast::<usize>().read_unaligned() };
    LAST_MOVEVARS.store(movevars, Ordering::Release);

    if movevars != 0 {
        let mv_ptr = movevars as *const u8;
        let aa = unsafe { mv_ptr.add(movevars::AIRACCELERATE).cast::<f32>().read_unaligned() };
        let ms = unsafe { mv_ptr.add(movevars::MAXSPEED).cast::<f32>().read_unaligned() };
        if aa.is_finite() && aa > 0.0 {
            LAST_AIR_ACCEL.store(aa.to_bits(), Ordering::Release);
        }
        if ms.is_finite() && ms > 0.0 {
            LAST_MV_MAXSPEED.store(ms.to_bits(), Ordering::Release);
        }
    }

    LAST_FWD_X.store(cam_fwd.x.to_bits(), Ordering::Release);
    LAST_FWD_Y.store(cam_fwd.y.to_bits(), Ordering::Release);
    LAST_FWD_Z.store(cam_fwd.z.to_bits(), Ordering::Release);
    LAST_RIGHT_X.store(cam_right.x.to_bits(), Ordering::Release);
    LAST_RIGHT_Y.store(cam_right.y.to_bits(), Ordering::Release);
    LAST_RIGHT_Z.store(cam_right.z.to_bits(), Ordering::Release);

    if cfg.visuals.thirdperson.value {
        let spectator = unsafe { pparams.add(ref_params::SPECTATOR).cast::<i32>().read_unaligned() };
        let health = unsafe { pparams.add(ref_params::HEALTH).cast::<i32>().read_unaligned() };
        let pmove_alive = unsafe {
            crate::sdk::player_move::read_state_from_ptr_var(PMOVE_PTR_ADDR.load(Ordering::Acquire))
        }
        .is_none_or(|s| !s.dead && !s.spectator);
        let api = EngineApi::from_addr(ENG_FUNCS_ADDR.load(Ordering::Acquire));
        let extra_spec = api.is_some_and(|a| {
            crate::sdk::cl_entity::is_local_player_spectating(
                a,
                EXTRA_INFO_ADDR.load(Ordering::Acquire),
            )
        });
        if spectator == 0 && health > 0 && pmove_alive && !extra_spec {
            let eye = unsafe { read_vec3(pparams, ref_params::VIEWORG) };
            let forward = unsafe { read_vec3(pparams, ref_params::FORWARD) };
            let up = unsafe { read_vec3(pparams, ref_params::UP) };
            let dist = cfg.visuals.thirdperson_dist.effective_value();
            let desired = eye.add(forward.scale(-dist)).add(up.scale(8.0));

            let cam = EngineApi::from_addr(ENG_FUNCS_ADDR.load(Ordering::Acquire))
                .and_then(EventApi::from_engine)
                .and_then(|ev| {
                    ev.set_trace_hull(trace::HULL_POINT);
                    ev.player_trace(eye, desired, trace::PM_WORLD_ONLY, trace::NO_IGNORE_ENT)
                })
                .map(|tr| {
                    if tr.fraction < 1.0 {
                        // Pull slightly forward from wall contact to prevent near-plane clipping.
                        let safe_frac = (tr.fraction - 0.05).max(0.0);
                        eye.add(desired.sub(eye).scale(safe_frac))
                    } else {
                        desired
                    }
                })
                .unwrap_or(desired);

            unsafe { write_vec3(pparams, ref_params::VIEWORG, cam) };
        }
    } else if cfg.visuals.viewmodel_offset.value
        && let Some(api) = EngineApi::from_addr(ENG_FUNCS_ADDR.load(Ordering::Acquire))
        && let Some(vm) = api.view_model()
    {
        let vm_mut = vm.cast_mut();
        let orig = unsafe { read_vec3(vm_mut, cl_entity::ORIGIN) };
        let forward = unsafe { read_vec3(pparams, ref_params::FORWARD) };
        let right = unsafe { read_vec3(pparams, ref_params::RIGHT) };
        let up = unsafe { read_vec3(pparams, ref_params::UP) };
        let ox = cfg.visuals.viewmodel_x.effective_value();
        let oy = cfg.visuals.viewmodel_y.effective_value();
        let oz = cfg.visuals.viewmodel_z.effective_value();
        let shifted = orig
            .add(right.scale(ox))
            .add(forward.scale(oy))
            .add(up.scale(oz));
        unsafe { write_vec3(vm_mut, cl_entity::ORIGIN, shifted) };
    }
}

/// Installs the `V_CalcRefdef` inline detour using pre-resolved `offsets`.
pub fn install(offsets: &Offsets) -> bool {
    if HOOK_ACTIVE.load(Ordering::Acquire) {
        return true;
    }

    let target = offsets.v_calc_refdef as *mut u8;
    if target.is_null() {
        return false;
    }

    ENG_FUNCS_ADDR.store(offsets.g_engfuncs, Ordering::Release);
    PMOVE_PTR_ADDR.store(offsets.pmove_ptr_addr, Ordering::Release);
    EXTRA_INFO_ADDR.store(offsets.g_player_extra_info, Ordering::Release);
    if !unsafe { DETOUR.install(target, hooked_v_calc_refdef as *const () as usize) } {
        return false;
    }
    HOOK_ACTIVE.store(true, Ordering::Release);
    true
}

/// Restores the original `V_CalcRefdef` prologue and clears cached pointers.
pub fn uninstall() {
    if !HOOK_ACTIVE.swap(false, Ordering::AcqRel) {
        return;
    }

    unsafe { DETOUR.uninstall() };
    clear_movevars();
    ENG_FUNCS_ADDR.store(0, Ordering::Release);
    PMOVE_PTR_ADDR.store(0, Ordering::Release);
    EXTRA_INFO_ADDR.store(0, Ordering::Release);
}
