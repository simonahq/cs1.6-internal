//! Inline detour for `Netchan_CanPacket` enabling clean Fake Lag packet choking without
//! runtime code patching.

use std::ffi::{c_int, c_void};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use crate::core::constants::netchan;
use crate::core::offsets::Offsets;
use crate::system::memory::InlineDetour;

type NetchanCanPacketFn = unsafe extern "C" fn(chan: *mut c_void) -> c_int;

static HOOK_ACTIVE: AtomicBool = AtomicBool::new(false);
static SHOULD_CHOKE: AtomicBool = AtomicBool::new(false);
static CHOKE_WATCHDOG: AtomicU32 = AtomicU32::new(0);
static CLS_NETCHAN_ADDR: AtomicUsize = AtomicUsize::new(0);
static DETOUR: InlineDetour = InlineDetour::new();

/// Sets whether outgoing client packets should be choked by `Netchan_CanPacket`.
#[inline]
pub fn set_choke(choke: bool) {
    if !choke {
        CHOKE_WATCHDOG.store(0, Ordering::Release);
    }
    SHOULD_CHOKE.store(choke, Ordering::Release);
}

unsafe extern "C" fn hooked_netchan_can_packet(chan: *mut c_void) -> c_int {
    let cls_chan = CLS_NETCHAN_ADDR.load(Ordering::Acquire);
    let is_client_chan = cls_chan == 0 || (chan as usize) == cls_chan;
    if is_client_chan && HOOK_ACTIVE.load(Ordering::Acquire) && SHOULD_CHOKE.load(Ordering::Acquire)
    {
        let count = CHOKE_WATCHDOG.fetch_add(1, Ordering::AcqRel) + 1;
        if count <= netchan::MAX_CONSECUTIVE_CHOKES {
            return 0;
        }
        // Fail-safe: release choke if CreateMove stopped updating during join/load.
        SHOULD_CHOKE.store(false, Ordering::Release);
        CHOKE_WATCHDOG.store(0, Ordering::Release);
    } else if is_client_chan {
        CHOKE_WATCHDOG.store(0, Ordering::Release);
    }
    let tramp = DETOUR.trampoline();
    if tramp != 0 {
        let orig: NetchanCanPacketFn = unsafe { std::mem::transmute(tramp) };
        return unsafe { orig(chan) };
    }
    1
}

/// Installs the `Netchan_CanPacket` inline detour using pre-resolved `offsets`.
pub fn install(offsets: &Offsets) -> bool {
    if HOOK_ACTIVE.load(Ordering::Acquire) {
        return true;
    }

    let target = offsets.netchan_can_packet as *mut u8;
    if target.is_null() {
        return false;
    }

    CLS_NETCHAN_ADDR.store(offsets.cls_netchan, Ordering::Release);
    if !unsafe { DETOUR.install(target, hooked_netchan_can_packet as *const () as usize) } {
        CLS_NETCHAN_ADDR.store(0, Ordering::Release);
        return false;
    }
    HOOK_ACTIVE.store(true, Ordering::Release);
    true
}

/// Restores the original `Netchan_CanPacket` prologue and clears choke state.
pub fn uninstall() {
    set_choke(false);
    CLS_NETCHAN_ADDR.store(0, Ordering::Release);
    if !HOOK_ACTIVE.swap(false, Ordering::AcqRel) {
        return;
    }

    unsafe { DETOUR.uninstall() };
}
