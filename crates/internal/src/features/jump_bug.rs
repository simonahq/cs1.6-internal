//! Passive GoldSrc JumpBug: negates fall damage from any height by holding `IN_DUCK` during
//! damaging falls (`predicted_impact_speed >= 560 u/s`) and releasing `IN_DUCK` + pressing `IN_JUMP`
//! in the exact `PM_UnDuck` landing window (`17.5 <= duck_feet_height` and `next_height <= 20.0`).

use crate::config::Config;
use crate::core::constants::movement;
use crate::sdk::{buttons, constants, user_cmd::UserCmd};

pub use crate::core::constants::movement::IMPACT_DAMAGE_THRESHOLD;
/// Predicts vertical impact velocity at floor contact from current downward velocity and height.
#[inline]
pub fn predicted_impact_speed(fall_velocity: f32, height: f32) -> f32 {
    let v = fall_velocity.max(0.0);
    let h = height.max(0.0);
    (v * v + 2.0 * movement::GRAVITY * h).sqrt()
}

/// Pure JumpBug tick logic using exact `EV_PlayerTrace` feet-to-floor clearance `height`.
/// When ducked (`usehull == 1`), releasing `IN_DUCK` expands feet down by `18.0` units;
/// `PM_UnDuck` + `PM_Jump` succeed when standing feet land within `0..=2` units above the floor.
#[inline]
pub fn apply_jumpbug(
    cmd: &mut UserCmd,
    fall_velocity: f32,
    height: f32,
    frametime: f32,
    ducked: bool,
) {
    if fall_velocity <= 0.0
        || predicted_impact_speed(fall_velocity, height) < IMPACT_DAMAGE_THRESHOLD
    {
        return;
    }
    let dt = frametime.clamp(0.001, 0.05);
    let next_drop = (fall_velocity + movement::GRAVITY * dt) * dt;
    let next_height = height - next_drop;

    // `PM_UnDuck` executes BEFORE `PM_FlyMove` on the current tick:
    // trigger strictly inside the [movement::JUMPBUG_MIN_HEIGHT .. movement::JUMPBUG_MAX_HEIGHT] window (or if next tick would skip below movement::JUMPBUG_MIN_HEIGHT).
    let in_window = ((movement::UNDUCK_EXPAND_Z - 0.2)..=(movement::UNDUCK_EXPAND_Z + 2.2)).contains(&height);
    let would_skip = height > (movement::UNDUCK_EXPAND_Z + 2.2)
        && height <= (movement::UNDUCK_EXPAND_Z + 3.5)
        && next_height < (movement::UNDUCK_EXPAND_Z - 0.2);
    if ducked && (in_window || would_skip) {
        cmd.buttons &= !buttons::IN_DUCK;
        cmd.buttons |= buttons::IN_JUMP;
    } else {
        cmd.buttons |= buttons::IN_DUCK;
        cmd.buttons &= !buttons::IN_JUMP;
    }
}

/// Passive JumpBug: runs automatically on any downward fall that can inflict fall damage.
#[inline]
pub fn run(
    cfg: &Config,
    cmd: &mut UserCmd,
    flags: i32,
    usehull: i32,
    fall_velocity: f32,
    ground_height: Option<f32>,
    frametime: f32,
) {
    if !cfg.movement.jumpbug.value || (flags & constants::FL_ONGROUND) != 0 || fall_velocity <= 0.0 {
        return;
    }
    if let Some(height) = ground_height {
        let ducked = (flags & constants::FL_DUCKING) != 0 || usehull == 1;
        apply_jumpbug(cmd, fall_velocity, height, frametime, ducked);
    }
}
