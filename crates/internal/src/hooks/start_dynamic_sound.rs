//! Inline detour for `S_StartDynamicSound` powering FarESP dormant updates and sound rings.

use std::ffi::{c_int, c_void};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::core::offsets::Offsets;
use crate::sdk::vector::Vec3;
use crate::system::memory::InlineDetour;

type SStartDynamicSoundFn = unsafe extern "C" fn(
    entnum: c_int,
    entchannel: c_int,
    sfx: *const c_void,
    origin: *const f32,
    fvol: f32,
    attenuation: f32,
    flags: c_int,
    pitch: c_int,
);

static HOOK_ACTIVE: AtomicBool = AtomicBool::new(false);
static DETOUR: InlineDetour = InlineDetour::new();
static ENG_FUNCS_ADDR: AtomicUsize = AtomicUsize::new(0);
static EXTRA_INFO_ADDR: AtomicUsize = AtomicUsize::new(0);
static ENGINE_STUDIO_ADDR: AtomicUsize = AtomicUsize::new(0);

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn hooked_s_start_dynamic_sound(
    entnum: c_int,
    entchannel: c_int,
    sfx: *const c_void,
    origin: *const f32,
    fvol: f32,
    attenuation: f32,
    flags: c_int,
    pitch: c_int,
) {
    if HOOK_ACTIVE.load(Ordering::Acquire) {
        let engfuncs = ENG_FUNCS_ADDR.load(Ordering::Acquire);
        let api = crate::sdk::engine::EngineApi::from_addr(engfuncs);
        if !sfx.is_null() {
            let raw = unsafe { std::slice::from_raw_parts(sfx.cast::<u8>(), 64) };
            let len = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
            if let Ok(sample) = std::str::from_utf8(&raw[..len]) {
                let now = api.and_then(|a| a.client_time()).unwrap_or(0.0);
                let cvar_timer = api.and_then(|a| a.cvar_float("mp_c4timer"));
                crate::features::bomb_timer::on_sound(sample, now, cvar_timer);
            }
        }
        if !origin.is_null() && (1..=64).contains(&entnum) {
            let pos = Vec3::new(
                unsafe { origin.read_unaligned() },
                unsafe { origin.add(1).read_unaligned() },
                unsafe { origin.add(2).read_unaligned() },
            );
            let extra_info = EXTRA_INFO_ADDR.load(Ordering::Acquire);
            let studio_iface = ENGINE_STUDIO_ADDR.load(Ordering::Acquire);
            crate::sdk::cl_entity::on_dynamic_sound(entnum, pos, engfuncs, extra_info, studio_iface);
        }
    }

    let tramp = DETOUR.trampoline();
    if tramp != 0 {
        let orig: SStartDynamicSoundFn = unsafe { std::mem::transmute(tramp) };
        unsafe { orig(entnum, entchannel, sfx, origin, fvol, attenuation, flags, pitch) };
    }
}

/// Installs the `S_StartDynamicSound` inline detour using pre-resolved `offsets`.
pub fn install(offsets: &Offsets) -> bool {
    if HOOK_ACTIVE.load(Ordering::Acquire) {
        return true;
    }

    let target = offsets.s_start_dynamic_sound as *mut u8;
    if target.is_null() {
        return false;
    }

    ENG_FUNCS_ADDR.store(offsets.g_engfuncs, Ordering::Release);
    EXTRA_INFO_ADDR.store(offsets.g_player_extra_info, Ordering::Release);
    ENGINE_STUDIO_ADDR.store(offsets.engine_studio_interface, Ordering::Release);
    if !unsafe { DETOUR.install(target, hooked_s_start_dynamic_sound as *const () as usize) } {
        return false;
    }
    HOOK_ACTIVE.store(true, Ordering::Release);
    true
}

/// Restores the original `S_StartDynamicSound` prologue and page protection.
pub fn uninstall() {
    if !HOOK_ACTIVE.swap(false, Ordering::AcqRel) {
        return;
    }

    unsafe { DETOUR.uninstall() };
    ENG_FUNCS_ADDR.store(0, Ordering::Release);
    EXTRA_INFO_ADDR.store(0, Ordering::Release);
    ENGINE_STUDIO_ADDR.store(0, Ordering::Release);
}
