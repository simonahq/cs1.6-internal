//! Flashbang intensity and removal via GoldSrc `pfnGetScreenFade` / `pfnSetScreenFade`.
//!
//! GoldSrc computes active flash alpha as `(fadeEnd - clientTime) * fadeSpeed` clamped to
//! `0..255`; checking `fadeReset` alone misses flashbang fades.

use crate::core::constants::screenfade;
pub use crate::core::constants::screenfade::FLASH_CHECK_PERCENT;
use crate::core::offsets::screenfade as fade_offsets;
use crate::sdk::engine::{EngineApi, ScreenFade};

/// Minimum white-flash percentage that blocks aim/trigger checks.
/// Computes active white-flash percentage from a `screenfade_t` snapshot.
pub fn flash_percentage_from_fade(fade: ScreenFade, now: f32) -> f32 {
    let flashed = if fade.fade_end > now {
        (fade.fade_end - now) * fade.fade_speed
    } else {
        0.0
    }
    .clamp(0.0, screenfade::MAX_ALPHA);
    let white = fade.fader >= fade_offsets::WHITE_MIN
        && fade.fadeg >= fade_offsets::WHITE_MIN
        && fade.fadeb >= fade_offsets::WHITE_MIN;
    if !white {
        return 0.0;
    }
    (flashed / screenfade::MAX_ALPHA) * 100.0
}

/// Returns active white-flash intensity in percent (`0..=100`).
pub fn flash_percentage(api: EngineApi) -> f32 {
    let Some(fade) = api.get_screen_fade() else {
        return 0.0;
    };
    flash_percentage_from_fade(fade, api.client_time().unwrap_or(0.0))
}

/// Returns `true` while an active white flash exceeds `min_percent`.
pub fn is_local_player_flashed(api: EngineApi, min_percent: f32) -> bool {
    flash_percentage(api) > min_percent
}

/// Suppresses an active white flash in the engine's `screenfade_t` (`g_screenfade`).
/// `hudSetScreenFade` in `hw.so` writes at `screenfade - 4`, so direct writes are required.
pub fn clear_flash(api: EngineApi, screenfade_addr: usize) {
    if screenfade_addr == 0 || flash_percentage(api) <= 0.0 {
        return;
    }
    let base = screenfade_addr as *mut u8;
    unsafe {
        base.add(fade_offsets::FADE_SPEED).cast::<f32>().write_unaligned(0.0);
        base.add(fade_offsets::FADE_END).cast::<f32>().write_unaligned(0.0);
        base.add(fade_offsets::FADE_TOTAL_END)
            .cast::<f32>()
            .write_unaligned(0.0);
        base.add(fade_offsets::FADE_RESET).cast::<f32>().write_unaligned(0.0);
        *base.add(fade_offsets::FADEALPHA) = 0;
        base.add(fade_offsets::FLAGS).cast::<i32>().write_unaligned(0);
    }
}
