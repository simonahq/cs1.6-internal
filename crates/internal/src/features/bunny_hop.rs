//! Bunny-hop (auto-jump) movement feature.

use crate::config::config::Config;
use crate::sdk::{buttons, constants, user_cmd::UserCmd};

/// Clears `IN_JUMP` while airborne so holding jump triggers a jump on the next ground tick.
#[inline]
pub fn run(cfg: &Config, cmd: &mut UserCmd, flags: i32) {
    if !cfg.movement.bhop.value {
        return;
    }

    if (cmd.buttons & buttons::IN_JUMP) != 0 && (flags & constants::FL_ONGROUND) == 0 {
        cmd.buttons &= !buttons::IN_JUMP;
    }
}
