//! Legit Triggerbot using shared `targeting` ray–hitbox intersection, visibility/smoke/flash
//! checks, optional sniper-scope gate, and reaction delay.

use std::cell::Cell;

use crate::config::Config;
use crate::features::aimbot::{forward_from_angles, wrap_angle};
use crate::features::targeting::{HitboxMask, TargetChecks, collect_target_boxes, is_point_clear};
use crate::sdk::buttons;
use crate::sdk::cl_entity::collect_players;
use crate::sdk::effects;
use crate::sdk::engine::EngineApi;
use crate::sdk::event_api::EventApi;
use crate::sdk::screenfade;
use crate::sdk::user_cmd::UserCmd;
use crate::sdk::vector::Vec3;
use crate::sdk::weapons::WeaponSlot;

thread_local! {
    static ACQUIRED_AT: Cell<Option<f32>> = const { Cell::new(None) };
}

/// Evaluates whether the player's shot ray intersects a valid target hitbox and pulses `IN_ATTACK`
/// once the configured reaction delay has elapsed.
#[allow(clippy::too_many_arguments)]
pub fn run(
    cfg: &Config,
    cmd: &mut UserCmd,
    weapon: Option<WeaponSlot>,
    eye: Vec3,
    punch: Vec3,
    engfuncs_addr: usize,
    extra_info_addr: usize,
    studio_iface_addr: usize,
    hud_fov_addr: usize,
) -> bool {
    let trig = &cfg.trigger;
    let Some(slot) = weapon else {
        ACQUIRED_AT.with(|c| c.set(None));
        return false;
    };
    if !trig.enabled.value {
        ACQUIRED_AT.with(|c| c.set(None));
        return false;
    }

    let mask = HitboxMask {
        head: trig.head,
        chest: trig.chest,
        stomach: trig.stomach,
        legs: trig.legs,
    };
    if !mask.any() {
        return false;
    }

    if trig.only_scoped
        && slot.is_sniper()
        && !crate::hooks::post_run_cmd::is_local_scoped(hud_fov_addr)
    {
        ACQUIRED_AT.with(|c| c.set(None));
        return false;
    }

    let checks = TargetChecks {
        wall: trig.wall_check,
        smoke: trig.smoke_check,
        flash: trig.flash_check,
        team: trig.team_check,
    };
    let Some(api) = EngineApi::from_addr(engfuncs_addr) else {
        return false;
    };
    if checks.flash && screenfade::flash_percentage(api) > screenfade::FLASH_CHECK_PERCENT {
        ACQUIRED_AT.with(|c| c.set(None));
        return false;
    }
    let _ = effects::install(api);
    if eye.length_3d() <= 1.0 {
        return false;
    }

    let aim_angles = if cfg.combat.no_recoil.value {
        cmd.viewangles
    } else {
        Vec3::new(
            (cmd.viewangles.x + punch.x * 2.0).clamp(-89.0, 89.0),
            wrap_angle(cmd.viewangles.y + punch.y * 2.0),
            0.0,
        )
    };
    let ray_dir = forward_from_angles(aim_angles);

    let event_api = EventApi::from_engine(api);
    let players = collect_players(api, extra_info_addr, studio_iface_addr);
    let smoke_clouds = if checks.smoke {
        effects::smoke_clouds(api)
    } else {
        Vec::new()
    };

    let mut hit_target = false;
    let mut hit_lerp: Option<i16> = None;
    let now = api.client_time().unwrap_or(0.0);
    'outer: for player in &players {
        if player.dead || player.dormant || (checks.team && player.is_teammate) {
            continue;
        }
        for tb in collect_target_boxes(player, mask) {
            let Some(dist) = tb.hits_ray(eye, ray_dir) else {
                continue;
            };
            let hit_point = eye.add(ray_dir.scale(dist));
            if is_point_clear(eye, hit_point, checks, event_api, &smoke_clouds) {
                hit_target = true;
                break 'outer;
            }
        }
    }
    if !hit_target && trig.backtrack && cfg.combat.backtrack.value {
        let max_ms = cfg.combat.backtrack_ms.effective_value();
        'bt: for player in &players {
            if player.dead || player.dormant || (checks.team && player.is_teammate) {
                continue;
            }
            for (lerp, hist_boxes) in
                crate::features::backtrack::records_for_player(player.index, max_ms, now, 8)
            {
                for tb in hist_boxes {
                    if !mask.matches_group(tb.group) {
                        continue;
                    }
                    let Some(dist) = tb.hits_ray(eye, ray_dir) else {
                        continue;
                    };
                    let hit_point = eye.add(ray_dir.scale(dist));
                    if is_point_clear(eye, hit_point, checks, event_api, &smoke_clouds) {
                        hit_target = true;
                        hit_lerp = Some(lerp);
                        break 'bt;
                    }
                }
            }
        }
    }

    if !hit_target {
        ACQUIRED_AT.with(|c| c.set(None));
        return false;
    }

    let delay_secs = (trig.delay_ms.effective_value().max(0.0)) * 0.001;
    let first = ACQUIRED_AT.with(|c| {
        let prev = c.get().filter(|&t| now >= t && (now - t) < 2.0);
        let start = prev.unwrap_or(now);
        c.set(Some(start));
        start
    });

    if (now - first) >= delay_secs {
        if let Some(lerp) = hit_lerp {
            cmd.lerp_msec = lerp;
        }
        cmd.buttons |= buttons::IN_ATTACK;
        return true;
    }
    false
}
