//! Silent No-Recoil (subtracts `punchangle * 2.0` from outgoing `UserCmd` while firing).
//! Visual camera punch suppression is applied in `hooks::calc_refdef`.

use crate::config::Config;
use crate::features::aimbot::wrap_angle;
use crate::sdk::buttons;
use crate::sdk::user_cmd::UserCmd;
use crate::sdk::vector::Vec3;

/// Computes outgoing `UserCmd` angles with silent recoil compensation.
#[inline]
pub fn compensate_cmd_angles(viewangles: Vec3, punch: Vec3) -> Vec3 {
    Vec3::new(
        (viewangles.x - punch.x * 2.0).clamp(-89.0, 89.0),
        wrap_angle(viewangles.y - punch.y * 2.0),
        viewangles.z,
    )
}

/// Applies silent recoil compensation to `cmd.viewangles` when `No Recoil` is enabled and firing.
#[inline]
pub fn run(cfg: &Config, cmd: &mut UserCmd, punch: Vec3) {
    if !cfg.combat.no_recoil.value || (cmd.buttons & buttons::IN_ATTACK) == 0 {
        return;
    }
    let old_yaw = cmd.viewangles.y;
    cmd.viewangles = compensate_cmd_angles(cmd.viewangles, punch);
    crate::features::no_spread::fix_move(cmd, old_yaw, cmd.viewangles.y);
}
