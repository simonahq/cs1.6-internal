//! Double-duck / Stand-up Ground Strafe (SGS) movement acceleration feature.

use std::sync::atomic::{AtomicU8, Ordering};

use crate::config::Config;
use crate::core::constants::movement;
use crate::core::offsets::trace;
use crate::sdk::event_api::EventApi;
use crate::sdk::vector::Vec3;
use crate::sdk::{buttons, constants, user_cmd::UserCmd};

static STATE: AtomicU8 = AtomicU8::new(0);

/// Traces vertical height from the player's current hull feet to any solid surface below.
pub fn height_to_ground(
    origin: Vec3,
    flags: i32,
    usehull: i32,
    event_api: Option<EventApi>,
) -> Option<f32> {
    let ev = event_api?;
    let hull = if (flags & constants::FL_DUCKING) != 0 || usehull != 0 {
        1
    } else {
        0
    };
    ev.set_trace_hull(hull);
    let end = Vec3::new(origin.x, origin.y, origin.z - trace::MAX_TRACE_DIST);
    let tr = ev.player_trace(origin, end, trace::PM_NORMAL, trace::NO_IGNORE_ENT)?;
    if tr.allsolid != 0 || tr.startsolid != 0 {
        return Some(0.0);
    }
    Some((origin.z - tr.endpos.z).max(0.0))
}

/// 2-state Ground Strafe / SGS logic.
#[inline]
pub fn run(cfg: &Config, cmd: &mut UserCmd, flags: i32, ground_height: Option<f32>) {
    if !cfg.movement.double_duck.value {
        STATE.store(0, Ordering::Relaxed);
        return;
    }

    let predusk = ground_height.is_some_and(|h| h < movement::SGS_PREDUCK_HEIGHT);
    if predusk {
        cmd.buttons |= buttons::IN_DUCK;
    }

    match STATE.load(Ordering::Relaxed) {
        0 => {
            if (flags & constants::FL_ONGROUND) != 0 {
                cmd.buttons |= buttons::IN_DUCK;
                STATE.store(1, Ordering::Relaxed);
            } else if !predusk {
                cmd.buttons &= !buttons::IN_DUCK;
            }
        }
        _ => {
            cmd.buttons &= !buttons::IN_DUCK;
            STATE.store(0, Ordering::Relaxed);
        }
    }
}
