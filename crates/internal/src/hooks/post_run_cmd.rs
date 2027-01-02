//! Inline detour for `HUD_PostRunCmd` capturing live GoldSrc `random_seed` for NoSpread.

use std::ffi::{c_int, c_void};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};

use crate::core::offsets::{Offsets, local_state};
use crate::system::memory::InlineDetour;

type HudPostRunCmdFn = unsafe extern "C" fn(
    from: *mut c_void,
    to: *mut c_void,
    cmd: *mut c_void,
    runfuncs: c_int,
    time: f64,
    random_seed: u32,
);

static HOOK_ACTIVE: AtomicBool = AtomicBool::new(false);
static DETOUR: InlineDetour = InlineDetour::new();
static LAST_RANDOM_SEED: AtomicU32 = AtomicU32::new(0);
static LAST_WEAPON_ID: AtomicI32 = AtomicI32::new(-1);
static LAST_WEAPON_CLIP: AtomicI32 = AtomicI32::new(-1);
static LAST_NEXT_PRIMARY_BITS: AtomicU32 = AtomicU32::new(0);
static LAST_NEXT_ATTACK_BITS: AtomicU32 = AtomicU32::new(0);
static LAST_CLIENT_FOV_BITS: AtomicU32 = AtomicU32::new(0);
static LAST_IN_RELOAD: AtomicBool = AtomicBool::new(false);
static SHOT_COUNTER: AtomicU32 = AtomicU32::new(0);

/// Returns the most recent `random_seed` observed from `HUD_PostRunCmd`.
#[inline]
pub fn last_random_seed() -> u32 {
    LAST_RANDOM_SEED.load(Ordering::Acquire)
}

/// Monotonic counter incremented on every verified `m_iClip` decrease in `HUD_PostRunCmd`.
#[inline]
pub fn shot_counter() -> u32 {
    SHOT_COUNTER.load(Ordering::Acquire)
}

/// Returns `true` when the active weapon in `local_state_t::weapondata` can fire this tick
/// (`m_iClip > 0`, `!m_fInReload`, `m_flNextPrimaryAttack <= 0.0`, `m_flNextAttack <= 0.0`).
#[inline]
pub fn can_attack() -> bool {
    let wid = LAST_WEAPON_ID.load(Ordering::Acquire);
    if wid <= 0 {
        return true;
    }
    let clip = LAST_WEAPON_CLIP.load(Ordering::Acquire);
    let in_reload = LAST_IN_RELOAD.load(Ordering::Acquire);
    let npa = f32::from_bits(LAST_NEXT_PRIMARY_BITS.load(Ordering::Acquire));
    let na = f32::from_bits(LAST_NEXT_ATTACK_BITS.load(Ordering::Acquire));
    clip > 0 && !in_reload && npa <= 0.001 && na <= 0.001
}

/// Returns the latest `weapon_data_t::m_flNextPrimaryAttack` from `HUD_PostRunCmd`.
#[inline]
pub fn last_next_primary_attack() -> f32 {
    f32::from_bits(LAST_NEXT_PRIMARY_BITS.load(Ordering::Acquire))
}

/// Returns `true` when the server-replicated `local_state_t::client.fov` indicates an active
/// sniper scope (`0 < fov < 89.5`), unaffected by `NoScope` overriding `gHUD.m_iFOV`.
#[inline]
pub fn is_scoped() -> bool {
    let fov = f32::from_bits(LAST_CLIENT_FOV_BITS.load(Ordering::Acquire));
    fov > 0.0 && fov < 89.5
}

/// Shared scoped-state check combining `NoScope`, server `client.fov`, and `gHUD.m_iFOV`.
#[inline]
pub fn is_local_scoped(hud_fov_addr: usize) -> bool {
    crate::hooks::set_fov::is_server_scoped()
        || crate::features::visuals::is_noscope_active()
        || is_scoped()
        || (hud_fov_addr != 0 && {
            let cur_fov = unsafe { (hud_fov_addr as *const i32).read_volatile() };
            cur_fov > 0 && cur_fov < 90
        })
}

unsafe extern "C" fn hooked_hud_post_run_cmd(
    from: *mut c_void,
    to: *mut c_void,
    cmd: *mut c_void,
    runfuncs: c_int,
    time: f64,
    random_seed: u32,
) {
    if HOOK_ACTIVE.load(Ordering::Acquire) && runfuncs != 0 {
        LAST_RANDOM_SEED.store(random_seed, Ordering::Release);
    }

    let tramp = DETOUR.trampoline();
    if tramp != 0 {
        let orig: HudPostRunCmdFn = unsafe { std::mem::transmute(tramp) };
        unsafe { orig(from, to, cmd, runfuncs, time, random_seed) };
    }

    if HOOK_ACTIVE.load(Ordering::Acquire) && runfuncs != 0 && !to.is_null() {
        let base = to.cast::<u8>();
        let client_fov = unsafe { base.add(local_state::CLIENT_FOV).cast::<f32>().read_unaligned() };
        LAST_CLIENT_FOV_BITS.store(client_fov.to_bits(), Ordering::Release);
        let next_attack = unsafe {
            base.add(local_state::CLIENT_NEXT_ATTACK)
                .cast::<f32>()
                .read_unaligned()
        };
        LAST_NEXT_ATTACK_BITS.store(next_attack.to_bits(), Ordering::Release);
        let wid = unsafe { base.add(local_state::CLIENT_WEAPON_ID).cast::<i32>().read_unaligned() };
        if wid > 0 && (wid as usize) < local_state::MAX_WEAPONS {
            let wbase = local_state::WEAPONDATA + (wid as usize) * local_state::WEAPONDATA_STRIDE;
            let clip = unsafe {
                base.add(wbase + local_state::WEAPON_CLIP)
                    .cast::<i32>()
                    .read_unaligned()
            };
            let npa = unsafe {
                base.add(wbase + local_state::WEAPON_NEXT_PRIMARY_ATTACK)
                    .cast::<f32>()
                    .read_unaligned()
            };
            let in_reload = unsafe {
                base.add(wbase + local_state::WEAPON_IN_RELOAD)
                    .cast::<i32>()
                    .read_unaligned()
            } != 0;
            LAST_NEXT_PRIMARY_BITS.store(npa.to_bits(), Ordering::Release);
            LAST_IN_RELOAD.store(in_reload, Ordering::Release);
            let prev_id = LAST_WEAPON_ID.swap(wid, Ordering::AcqRel);
            let prev_clip = LAST_WEAPON_CLIP.swap(clip, Ordering::AcqRel);
            if prev_id == wid && clip >= 0 && prev_clip > clip && (prev_clip - clip) <= 3 {
                SHOT_COUNTER.fetch_add((prev_clip - clip) as u32, Ordering::Release);
            }
        } else {
            LAST_WEAPON_ID.store(-1, Ordering::Release);
            LAST_WEAPON_CLIP.store(-1, Ordering::Release);
            LAST_IN_RELOAD.store(false, Ordering::Release);
            LAST_NEXT_PRIMARY_BITS.store(0, Ordering::Release);
        }
    }
}

/// Installs the `HUD_PostRunCmd` inline detour using pre-resolved `offsets`.
pub fn install(offsets: &Offsets) -> bool {
    if HOOK_ACTIVE.load(Ordering::Acquire) {
        return true;
    }

    let target = offsets.hud_post_run_cmd as *mut u8;
    if target.is_null() {
        return false;
    }

    if !unsafe { DETOUR.install(target, hooked_hud_post_run_cmd as *const () as usize) } {
        return false;
    }
    HOOK_ACTIVE.store(true, Ordering::Release);
    true
}

/// Restores the original `HUD_PostRunCmd` prologue and page protection.
pub fn uninstall() {
    if !HOOK_ACTIVE.swap(false, Ordering::AcqRel) {
        return;
    }

    unsafe { DETOUR.uninstall() };
    LAST_RANDOM_SEED.store(0, Ordering::Release);
    LAST_WEAPON_ID.store(-1, Ordering::Release);
    LAST_WEAPON_CLIP.store(-1, Ordering::Release);
    LAST_IN_RELOAD.store(false, Ordering::Release);
    LAST_NEXT_PRIMARY_BITS.store(0, Ordering::Release);
    LAST_NEXT_ATTACK_BITS.store(0, Ordering::Release);
    LAST_CLIENT_FOV_BITS.store(0, Ordering::Release);
}
