//! FastRun: alternating lateral ground-strafe impulses to exceed standard 250 u/s run speed.

use std::cell::Cell;

use crate::config::Config;
use crate::core::constants::movement;
use crate::sdk::{buttons, constants, user_cmd::UserCmd};

thread_local! {
    static FLIP: Cell<bool> = const { Cell::new(false) };
}

/// Pure tick step for alternating lateral FastRun impulses.
#[inline]
pub fn apply_step(cmd: &mut UserCmd, flip: bool) {
    let fwd = (cmd.buttons & buttons::IN_FORWARD) != 0;
    let back = (cmd.buttons & buttons::IN_BACK) != 0;
    let left = (cmd.buttons & buttons::IN_MOVELEFT) != 0;
    let right = (cmd.buttons & buttons::IN_MOVERIGHT) != 0;
    let sign = if flip { 1.0 } else { -1.0 };

    if (fwd && left) || (back && right) {
        cmd.sidemove += sign * movement::DIAGONAL_IMPULSE;
        cmd.forwardmove += sign * movement::DIAGONAL_IMPULSE;
    } else if (fwd && right) || (back && left) {
        cmd.sidemove += sign * movement::DIAGONAL_IMPULSE;
        cmd.forwardmove -= sign * movement::DIAGONAL_IMPULSE;
    } else if fwd || back {
        cmd.sidemove += sign * movement::CARDINAL_IMPULSE;
    } else if left || right {
        cmd.forwardmove += sign * movement::CARDINAL_IMPULSE;
    }
}

/// Applies FastRun micro-zigzag on the ground when moving (yields to Double Duck).
#[inline]
pub fn run(cfg: &Config, cmd: &mut UserCmd, flags: i32, speed_2d: f32, fall_velocity: f32) {
    if !cfg.movement.fastrun.value
        || cfg.movement.double_duck.value
        || (flags & constants::FL_ONGROUND) == 0
        || speed_2d <= 1.0
        || fall_velocity.abs() > 1.0
    {
        return;
    }
    let flip = FLIP.with(|c| {
        let next = !c.get();
        c.set(next);
        next
    });
    apply_step(cmd, flip);
}
