//! Inline detour for `CL_IsThirdPerson` so GoldSrc renders the local player's 3rd-person model.

use std::ffi::c_int;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::core::offsets::Offsets;
use crate::sdk::cl_entity::is_local_player_spectating;
use crate::sdk::engine::EngineApi;
use crate::sdk::player_move;
use crate::system::memory::InlineDetour;

type ClIsThirdPersonFn = unsafe extern "C" fn() -> c_int;

static HOOK_ACTIVE: AtomicBool = AtomicBool::new(false);
static DETOUR: InlineDetour = InlineDetour::new();
static PMOVE_PTR_ADDR: AtomicUsize = AtomicUsize::new(0);
static ENG_FUNCS_ADDR: AtomicUsize = AtomicUsize::new(0);
static EXTRA_INFO_ADDR: AtomicUsize = AtomicUsize::new(0);

unsafe extern "C" fn hooked_cl_is_third_person() -> c_int {
    if HOOK_ACTIVE.load(Ordering::Acquire) && !crate::hooks::calc_refdef::is_in_calc_refdef() {
        let cfg = crate::core::runtime::config_snapshot();
        if cfg.visuals.thirdperson.value {
            let alive = unsafe {
                player_move::read_state_from_ptr_var(PMOVE_PTR_ADDR.load(Ordering::Acquire))
            }
            .is_none_or(|s| !s.dead && !s.spectator);
            let spec = EngineApi::from_addr(ENG_FUNCS_ADDR.load(Ordering::Acquire))
                .is_some_and(|api| {
                    is_local_player_spectating(api, EXTRA_INFO_ADDR.load(Ordering::Acquire))
                });
            if alive && !spec {
                return 1;
            }
        }
    }

    let tramp = DETOUR.trampoline();
    if tramp != 0 {
        let orig: ClIsThirdPersonFn = unsafe { std::mem::transmute(tramp) };
        return unsafe { orig() };
    }
    0
}

/// Installs the `CL_IsThirdPerson` inline detour using pre-resolved `offsets`.
pub fn install(offsets: &Offsets) -> bool {
    if HOOK_ACTIVE.load(Ordering::Acquire) {
        return true;
    }

    let target = offsets.cl_is_third_person as *mut u8;
    if target.is_null() {
        return false;
    }

    PMOVE_PTR_ADDR.store(offsets.pmove_ptr_addr, Ordering::Release);
    ENG_FUNCS_ADDR.store(offsets.g_engfuncs, Ordering::Release);
    EXTRA_INFO_ADDR.store(offsets.g_player_extra_info, Ordering::Release);
    if !unsafe { DETOUR.install(target, hooked_cl_is_third_person as *const () as usize) } {
        return false;
    }
    HOOK_ACTIVE.store(true, Ordering::Release);
    true
}

/// Restores the original `CL_IsThirdPerson` prologue.
pub fn uninstall() {
    if !HOOK_ACTIVE.swap(false, Ordering::AcqRel) {
        return;
    }

    unsafe { DETOUR.uninstall() };
    PMOVE_PTR_ADDR.store(0, Ordering::Release);
    ENG_FUNCS_ADDR.store(0, Ordering::Release);
    EXTRA_INFO_ADDR.store(0, Ordering::Release);
}
