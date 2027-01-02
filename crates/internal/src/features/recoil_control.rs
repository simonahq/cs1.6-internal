//! Standalone Recoil Control System (RCS) compensating GoldSrc `punchangle` (`2.0x` server scale).
//!
//! Tracks `PREV_PUNCH` across the entire recoil-and-decay cycle so semi-auto clicks (Deagle) and
//! Auto Pistol pulses never reset `PREV_PUNCH` mid-recoil and never drag the crosshair into the floor.

use std::cell::Cell;

use crate::config::config::RcsConfig;
use crate::core::constants::rcs;
use crate::features::aimbot::wrap_angle;
use crate::sdk::buttons;
use crate::sdk::engine::EngineApi;
use crate::sdk::user_cmd::UserCmd;
use crate::sdk::vector::Vec3;

/// Verified CS 1.6 server recoil multiplier (`v_angle + punchangle * 2.0`).
pub use crate::core::constants::rcs::GOLDSRC_PUNCH_SCALE;

thread_local! {
    static PREV_PUNCH: Cell<Vec3> = const { Cell::new(Vec3::new(0.0, 0.0, 0.0)) };
    static TRACKING: Cell<bool> = const { Cell::new(false) };
}

#[inline]
fn is_zero(v: Vec3) -> bool {
    v.x.abs() < rcs::PUNCH_EPS && v.y.abs() < rcs::PUNCH_EPS
}

/// Clears tracked recoil state (e.g. on death or spectating).
#[inline]
pub fn reset() {
    PREV_PUNCH.with(|c| c.set(Vec3::default()));
    TRACKING.with(|c| c.set(false));
}

/// Updates the stored previous punch without moving the camera (e.g. while Aimbot owns recoil).
#[inline]
pub fn sync_punch(punch: Vec3) {
    PREV_PUNCH.with(|c| c.set(punch));
}

/// Computes recoil-compensated viewangles from the per-tick punchangle delta.
#[inline]
pub fn compensate_punch(
    current: Vec3,
    punch: Vec3,
    prev_punch: Vec3,
    pitch_pct: f32,
    yaw_pct: f32,
) -> Vec3 {
    let dp = punch.sub(prev_punch);
    let pitch_scale = (pitch_pct / 100.0).clamp(0.0, 1.0) * GOLDSRC_PUNCH_SCALE;
    let yaw_scale = (yaw_pct / 100.0).clamp(0.0, 1.0) * GOLDSRC_PUNCH_SCALE;
    let pitch = (current.x - dp.x * pitch_scale).clamp(-89.0, 89.0);
    let yaw = wrap_angle(current.y - dp.y * yaw_scale);
    Vec3::new(pitch, yaw, current.z)
}

/// Applies delta-based standalone RCS while firing (`IN_ATTACK`) and throughout recoil decay.
pub fn run(rcs: &RcsConfig, cmd: &mut UserCmd, punch: Vec3, api: Option<EngineApi>) {
    if !rcs.enabled.value || !rcs.standalone {
        PREV_PUNCH.with(|c| c.set(Vec3::default()));
        TRACKING.with(|c| c.set(false));
        return;
    }

    let firing = (cmd.buttons & buttons::IN_ATTACK) != 0;
    let tracking = TRACKING.with(|t| {
        if firing {
            t.set(true);
            true
        } else if t.get() && is_zero(punch) && is_zero(PREV_PUNCH.with(Cell::get)) {
            t.set(false);
            false
        } else {
            t.get()
        }
    });

    if !tracking {
        PREV_PUNCH.with(|c| c.set(Vec3::default()));
        return;
    }

    let prev = PREV_PUNCH.with(|c| c.replace(punch));
    if is_zero(punch.sub(prev)) {
        if !firing && is_zero(punch) {
            TRACKING.with(|t| t.set(false));
        }
        return;
    }

    let next = compensate_punch(
        cmd.viewangles,
        punch,
        prev,
        rcs.pitch.effective_value(),
        rcs.yaw.effective_value(),
    );
    cmd.viewangles = next;
    if let Some(engine) = api {
        engine.set_view_angles(next);
    }

    if !firing && is_zero(punch) {
        TRACKING.with(|t| t.set(false));
    }
}
