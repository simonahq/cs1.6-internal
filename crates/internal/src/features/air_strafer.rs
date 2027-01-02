use std::cell::Cell;

use crate::config::Config;
use crate::core::constants::movement;
use crate::features::aimbot::wrap_angle;
use crate::sdk::vector::Vec3;
use crate::sdk::{buttons, constants, user_cmd::UserCmd};

thread_local! {
    static PREV_YAW: Cell<Option<f32>> = const { Cell::new(None) };
    static ZIGZAG_DIR: Cell<f32> = const { Cell::new(1.0) };
}

/// Computes desired relative yaw offset (degrees) from WASD movement buttons.
#[inline]
pub fn wish_yaw_offset(btn: u16) -> f32 {
    let fwd = ((btn & buttons::IN_FORWARD) != 0) as i32 - ((btn & buttons::IN_BACK) != 0) as i32;
    let side =
        ((btn & buttons::IN_MOVELEFT) != 0) as i32 - ((btn & buttons::IN_MOVERIGHT) != 0) as i32;
    if fwd == 0 && side == 0 {
        return 0.0;
    }
    (side as f32).atan2(fwd as f32).to_degrees()
}

#[inline]
pub fn compute_strafe(
    cmd: &mut UserCmd,
    velocity: Vec3,
    yaw_delta: f32,
    frametime: f32,
    air_accel: f32,
    wish_speed: f32,
) {
    let speed_2d = velocity.length_2d();
    let wish_offset = wish_yaw_offset(cmd.buttons);
    let wish_yaw = wrap_angle(cmd.viewangles.y + wish_offset);

    let move_yaw = if speed_2d < 15.0 {
        wish_yaw
    } else {
        let vel_yaw = velocity.y.atan2(velocity.x).to_degrees();
        let delta = wrap_angle(wish_yaw - vel_yaw);

        let accelspeed =
            air_accel * wish_speed * frametime.clamp(movement::AIR_FRAME_MIN, movement::YAW_DELTA_EPS_DEG);
        let optimal_angle = if speed_2d > 30.0 {
            ((30.0 - accelspeed).max(0.0) / speed_2d)
                .clamp(0.0, 1.0)
                .acos()
                .to_degrees()
        } else {
            90.0
        };
        let turn_angle = optimal_angle + (delta.abs() - 90.0).clamp(0.0, movement::REVERSAL_BONUS_DEG);

        if delta.abs() > movement::YAW_EPS_DEG {
            wrap_angle(vel_yaw + delta.signum() * turn_angle)
        } else if yaw_delta.abs() > movement::YAW_DELTA_EPS_DEG {
            wrap_angle(vel_yaw + yaw_delta.signum() * optimal_angle)
        } else {
            let dir = ZIGZAG_DIR.with(|c| {
                let d = c.get();
                c.set(-d);
                d
            });
            wrap_angle(vel_yaw + dir * optimal_angle)
        }
    };

    let move_mag = wish_speed.max(400.0);
    let rel = wrap_angle(move_yaw - cmd.viewangles.y).to_radians();
    let (s, c) = rel.sin_cos();
    cmd.forwardmove = c * move_mag;
    cmd.sidemove = -s * move_mag;
}

/// Runs Omnidirectional Air Strafer while airborne in `movement::MOVETYPE_WALK`.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn run(
    cfg: &Config,
    cmd: &mut UserCmd,
    flags: i32,
    movetype: i32,
    velocity: Vec3,
    frametime: f32,
    maxspeed: f32,
    client_maxspeed: f32,
) {
    let cur_yaw = cmd.viewangles.y;
    let prev = PREV_YAW.with(|c| c.replace(Some(cur_yaw)));

    if !cfg.movement.airstrafer.value
        || (flags & constants::FL_ONGROUND) != 0
        || (movetype != 0 && movetype != movement::MOVETYPE_WALK)
    {
        return;
    }

    let (air_accel, mv_maxspeed) = crate::hooks::calc_refdef::last_movevars_air();
    let wish_speed = if client_maxspeed > 0.0 {
        client_maxspeed
    } else if maxspeed > 0.0 {
        maxspeed
    } else if mv_maxspeed > 0.0 {
        mv_maxspeed
    } else {
        250.0
    };

    let delta = prev.map(|p| wrap_angle(cur_yaw - p)).unwrap_or(0.0);
    compute_strafe(cmd, velocity, delta, frametime, air_accel, wish_speed);
}
