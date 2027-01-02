//! Legit Aimbot & Silent Aim using shared `targeting` helpers and `SilentAngles` arbitration.

use imgui::Ui;

use crate::config::Config;
use crate::config::config::WeaponAimProfile;
use crate::core::silent_angles::{AnglePriority, SilentAngles};
pub use crate::features::targeting::segment_hits_sphere;
use crate::features::targeting::{HitboxMask, TargetChecks, collect_target_boxes, is_point_clear};
use crate::sdk::buttons;
use crate::sdk::cl_entity::{collect_players, local_viewmodel_name};
use crate::sdk::effects;
use crate::sdk::engine::EngineApi;
use crate::sdk::event_api::EventApi;
use crate::sdk::screenfade;
use crate::sdk::user_cmd::UserCmd;
use crate::sdk::vector::Vec3;
use crate::sdk::weapons::WeaponSlot;

pub fn forward_from_angles(angles: Vec3) -> Vec3 {
    let pitch = angles.x.to_radians();
    let yaw = angles.y.to_radians();
    Vec3::new(
        pitch.cos() * yaw.cos(),
        pitch.cos() * yaw.sin(),
        -pitch.sin(),
    )
}

pub fn angles_to_point(eye: Vec3, point: Vec3) -> Vec3 {
    let delta = point.sub(eye);
    let horizontal = delta.length_2d();
    let pitch = -delta.z.atan2(horizontal).to_degrees();
    let yaw = delta.y.atan2(delta.x).to_degrees();
    Vec3::new(pitch, yaw, 0.0)
}

pub fn wrap_angle(angle: f32) -> f32 {
    (angle + 180.0).rem_euclid(360.0) - 180.0
}

pub fn smooth_viewangles(current: Vec3, target: Vec3, fraction: f32) -> Vec3 {
    let fraction = fraction.clamp(0.01, 1.0);
    let pitch = current.x + wrap_angle(target.x - current.x) * fraction;
    let yaw = current.y + wrap_angle(target.y - current.y) * fraction;
    Vec3::new(pitch.clamp(-89.0, 89.0), wrap_angle(yaw), current.z)
}

/// Resolves the active `WeaponAimProfile` for the local player's currently held weapon.
pub fn active_profile_for_engine(cfg: &Config, engfuncs_addr: usize) -> &WeaponAimProfile {
    let weapon = EngineApi::from_addr(engfuncs_addr)
        .and_then(local_viewmodel_name)
        .and_then(|name| WeaponSlot::from_viewmodel(&name));
    cfg.aim.active_profile(weapon)
}

/// Runs one aimbot tick against `cmd` and `silent`.
/// Returns `true` when visible aimbot moved the player's camera this tick (so standalone RCS
/// does not double-compensate). Silent Aim submits through `SilentAngles` without touching the camera.
#[allow(clippy::too_many_arguments)]
pub fn run(
    profile: &WeaponAimProfile,
    cmd: &mut UserCmd,
    silent: &mut SilentAngles,
    eye: Vec3,
    punch: Vec3,
    backtrack_ms: Option<f32>,
    engfuncs_addr: usize,
    extra_info_addr: usize,
    studio_iface_addr: usize,
) -> bool {
    if !profile.enabled.value {
        return false;
    }
    if profile.silent && (cmd.buttons & buttons::IN_ATTACK) == 0 {
        return false;
    }
    let mask = HitboxMask {
        head: profile.head,
        chest: profile.chest,
        stomach: profile.stomach,
        legs: profile.legs,
    };
    if !mask.any() {
        return false;
    }
    let checks = TargetChecks {
        wall: profile.wall_check,
        smoke: profile.smoke_check,
        flash: profile.flash_check,
        team: profile.team_check,
    };
    let Some(api) = EngineApi::from_addr(engfuncs_addr) else {
        return false;
    };
    if checks.flash && screenfade::flash_percentage(api) > screenfade::FLASH_CHECK_PERCENT {
        return false;
    }
    let _ = effects::install(api);

    if eye.length_3d() <= 1.0 {
        return false;
    }
    let event_api = EventApi::from_engine(api);

    let players = collect_players(api, extra_info_addr, studio_iface_addr);
    let smoke_clouds = if checks.smoke {
        effects::smoke_clouds(api)
    } else {
        Vec::new()
    };

    let current = cmd.viewangles;
    let forward = forward_from_angles(current);
    let max_fov = profile.fov.effective_value();
    let now = api.client_time().unwrap_or(0.0);
    let mut best: Option<(f32, Vec3, Option<i16>)> = None;

    for player in &players {
        if player.dead || player.dormant || (checks.team && player.is_teammate) {
            continue;
        }
        for tb in collect_target_boxes(player, mask) {
            let Some(direction) = tb.center.sub(eye).normalized() else {
                continue;
            };
            let angle = forward.dot(direction).clamp(-1.0, 1.0).acos().to_degrees();
            if angle > max_fov {
                continue;
            }
            if best.is_some_and(|(best_angle, _, _)| angle >= best_angle) {
                continue;
            }
            if !is_point_clear(eye, tb.center, checks, event_api, &smoke_clouds) {
                continue;
            }
            best = Some((angle, tb.center, None));
        }
        if let Some(max_ms) = backtrack_ms {
            for (lerp, hist_boxes) in
                crate::features::backtrack::records_for_player(player.index, max_ms, now, 6)
            {
                for tb in hist_boxes {
                    if !mask.matches_group(tb.group) {
                        continue;
                    }
                    let Some(direction) = tb.center.sub(eye).normalized() else {
                        continue;
                    };
                    let angle = forward.dot(direction).clamp(-1.0, 1.0).acos().to_degrees();
                    if angle > max_fov {
                        continue;
                    }
                    if best.is_some_and(|(best_angle, _, _)| angle >= best_angle) {
                        continue;
                    }
                    if !is_point_clear(eye, tb.center, checks, event_api, &smoke_clouds) {
                        continue;
                    }
                    best = Some((angle, tb.center, Some(lerp)));
                }
            }
        }
    }

    let Some((_, target, lerp_msec)) = best else {
        return false;
    };
    if let Some(lerp) = lerp_msec {
        cmd.lerp_msec = lerp;
    }
    let mut target_angles = angles_to_point(eye, target);
    if profile.rcs.enabled.value {
        let scale = crate::features::recoil_control::GOLDSRC_PUNCH_SCALE;
        target_angles.x = (target_angles.x
            - punch.x * scale * (profile.rcs.pitch.effective_value() / 100.0))
            .clamp(-89.0, 89.0);
        target_angles.y = wrap_angle(
            target_angles.y - punch.y * scale * (profile.rcs.yaw.effective_value() / 100.0),
        );
    }

    if profile.silent {
        silent.request(AnglePriority::LegitSilent, target_angles);
        return false;
    }

    let next_angles = smooth_viewangles(
        current,
        target_angles,
        profile.speed.effective_value() / 100.0,
    );
    cmd.viewangles = next_angles;
    api.set_view_angles(next_angles);
    silent.sync_real_angles(next_angles);
    true
}

/// Draws the configured FOV cone radius around the screen center while Legit aimbot is active.
pub fn render_fov(ui: &Ui, cfg: &Config, engfuncs_addr: usize) {
    if !cfg.aim.master.value {
        return;
    }
    let profile = active_profile_for_engine(cfg, engfuncs_addr);
    if !profile.enabled.value {
        return;
    }
    let [width, height] = ui.io().display_size;
    if width <= 0.0 || height <= 0.0 {
        return;
    }
    let half_fov = profile.fov.effective_value().min(89.0).to_radians();
    let radius =
        ((half_fov.tan() / 45.0f32.to_radians().tan()) * (width * 0.5)).clamp(4.0, width * 0.48);
    let dl = ui.get_background_draw_list();
    dl.add_circle(
        [width * 0.5, height * 0.5],
        radius,
        [0.92, 0.92, 0.96, 0.35],
    )
    .thickness(1.2)
    .build();
}
