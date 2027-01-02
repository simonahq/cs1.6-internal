//! Inline detour for `HUD_DrawTransparentTriangles` (GoldSrc's native 3D transparent OpenGL pass).
//! Renders depth-tested 3D additive-glow visuals (Player Trail ribbon, Bullet Tracers, Grenade arcs).

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::core::offsets::Offsets;
use crate::system::gl;
use crate::system::memory::InlineDetour;

type HudDrawTransparentFn = unsafe extern "C" fn();

static HOOK_ACTIVE: AtomicBool = AtomicBool::new(false);
static DETOUR: InlineDetour = InlineDetour::new();
static ENG_FUNCS_ADDR: AtomicUsize = AtomicUsize::new(0);
static PMOVE_PTR_ADDR: AtomicUsize = AtomicUsize::new(0);

unsafe extern "C" fn hooked_hud_draw_transparent() {
    let tramp = DETOUR.trampoline();
    if tramp != 0 {
        let orig: HudDrawTransparentFn = unsafe { std::mem::transmute(tramp) };
        unsafe { orig() };
    }

    if !HOOK_ACTIVE.load(Ordering::Acquire) {
        return;
    }

    let cfg = crate::core::runtime::config_snapshot();
    if !(cfg.visuals.trail.value
        || cfg.visuals.bullet_tracers.value
        || cfg.visuals.grenade_pred.value)
    {
        return;
    }

    let engfuncs = ENG_FUNCS_ADDR.load(Ordering::Acquire);
    let pmove_ptr = PMOVE_PTR_ADDR.load(Ordering::Acquire);

    gl::begin_additive_3d();
    crate::features::trail::render_3d(&cfg, engfuncs, pmove_ptr);
    crate::features::bullet_tracers::render_3d(&cfg, engfuncs);
    crate::features::grenade_prediction::render_3d(&cfg, engfuncs, pmove_ptr);
    gl::end_additive_3d();
}

/// Installs the `HUD_DrawTransparentTriangles` inline detour using pre-resolved `offsets`.
pub fn install(offsets: &Offsets) -> bool {
    if HOOK_ACTIVE.load(Ordering::Acquire) {
        return true;
    }

    let target = offsets.hud_draw_transparent_triangles as *mut u8;
    if target.is_null() {
        return false;
    }

    ENG_FUNCS_ADDR.store(offsets.g_engfuncs, Ordering::Release);
    PMOVE_PTR_ADDR.store(offsets.pmove_ptr_addr, Ordering::Release);
    if !unsafe { DETOUR.install(target, hooked_hud_draw_transparent as *const () as usize) } {
        return false;
    }
    HOOK_ACTIVE.store(true, Ordering::Release);
    true
}

/// Restores the original `HUD_DrawTransparentTriangles` prologue.
pub fn uninstall() {
    if !HOOK_ACTIVE.swap(false, Ordering::AcqRel) {
        return;
    }

    unsafe { DETOUR.uninstall() };
    ENG_FUNCS_ADDR.store(0, Ordering::Release);
    PMOVE_PTR_ADDR.store(0, Ordering::Release);
}
