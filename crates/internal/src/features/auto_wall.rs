//! CS 1.6 AutoWall penetration and damage prediction mirroring GoldSrc `FireBullets`.
//! Wall material modifiers are queried from live engine textures via `EV_TraceTexture`.

use crate::core::constants::autowall;
use crate::core::offsets::{ballistics, trace};
use crate::sdk::event_api::EventApi;
use crate::sdk::vector::Vec3;
use crate::sdk::weapons::{WeaponBallistics, hitgroup_damage_multiplier};

/// Computes CS 1.6 distance-attenuated damage for a hitgroup (`damage * range_mod^(dist/500) * mult`).
#[inline]
pub fn scale_damage(base_damage: f32, range_modifier: f32, distance: f32, hitgroup: i32) -> f32 {
    if base_damage <= 0.0 || distance < 0.0 {
        return 0.0;
    }
    let atten = range_modifier.powf(distance / ballistics::RANGE_DIVISOR);
    (base_damage * atten * hitgroup_damage_multiplier(hitgroup)).max(0.0)
}

fn texture_code(name: &str) -> u8 {
    let bytes = name.as_bytes();
    let stripped = bytes
        .strip_prefix(b"-")
        .or_else(|| bytes.strip_prefix(b"+"))
        .unwrap_or(bytes);
    let stripped = match stripped.first() {
        Some(b'{' | b'!' | b'~' | b' ') => &stripped[1..],
        _ => stripped,
    };
    stripped.first().copied().unwrap_or(ballistics::CHAR_TEX_CONCRETE)
}

/// Simulates `FireBullets` from `eye` toward `target` using `EV_PlayerTrace` + `EV_TraceTexture`
/// and returns estimated HP damage at `hitgroup`.
pub fn simulate_damage(
    eye: Vec3,
    target: Vec3,
    hitgroup: i32,
    ballistics: WeaponBallistics,
    allow_wallbang: bool,
    ev: EventApi,
) -> f32 {
    let delta = target.sub(eye);
    let target_dist = delta.length_3d();
    if target_dist < autowall::MIN_TRACE_DIST || target_dist > ballistics.max_range() {
        return 0.0;
    }
    let dir = delta.scale(1.0 / target_dist);
    let (mut pen_power, pen_distance) = ballistics.bullet_penetration();
    if !allow_wallbang || ballistics.penetration <= 0 || pen_power <= 0.0 {
        ev.set_trace_hull(trace::HULL_POINT);
        let Some(tr) = ev.player_trace(eye, target, trace::PM_WORLD_ONLY, trace::NO_IGNORE_ENT)
        else {
            return 0.0;
        };
        return if tr.startsolid == 0 && tr.fraction >= autowall::CLEAR_FRACTION {
            scale_damage(
                ballistics.damage,
                ballistics.range_modifier,
                target_dist,
                hitgroup,
            )
        } else {
            0.0
        };
    }

    let mut remaining_dist = ballistics.max_range();
    let mut cur_damage = ballistics.damage;
    let mut pen_left = ballistics.penetration + 1;
    let mut src = eye;

    for _ in 0..autowall::MAX_PENETRATION_STEPS {
        if pen_left <= 0 || cur_damage < autowall::MIN_TRACE_DIST {
            return 0.0;
        }
        let probe_end = src.add(dir.scale(remaining_dist));
        ev.set_trace_hull(trace::HULL_POINT);
        let Some(tr) = ev.player_trace(src, probe_end, trace::PM_WORLD_ONLY, trace::NO_IGNORE_ENT)
        else {
            return 0.0;
        };
        if tr.allsolid != 0 {
            return 0.0;
        }
        let hit_dist = tr.endpos.sub(eye).length_3d();
        if tr.fraction >= 1.0 || hit_dist >= target_dist - autowall::TARGET_REACH_EPS {
            let final_dist = target.sub(src).length_3d();
            return scale_damage(cur_damage, ballistics.range_modifier, final_dist, hitgroup);
        }
        if ev.index_from_trace(&tr) > 0 {
            return 0.0;
        }

        let seg_dist = remaining_dist * tr.fraction;
        cur_damage *= ballistics
            .range_modifier
            .powf(seg_dist / ballistics::RANGE_DIVISOR);
        if seg_dist > pen_distance {
            return 0.0;
        }

        let texture = ev
            .trace_texture(tr.ent, src, tr.endpos)
            .as_deref()
            .map(texture_code)
            .unwrap_or(ballistics::CHAR_TEX_CONCRETE);
        let (power_factor, dmg_mod) = autowall::texture_penetration(texture);
        pen_power *= power_factor;
        pen_left -= 1;

        if pen_left > 0 {
            src = tr.endpos.add(dir.scale(pen_power));
            remaining_dist = (remaining_dist - seg_dist) * ballistics::DEFAULT_DAMAGE_MODIFIER;
            cur_damage *= dmg_mod;
        } else {
            src = tr.endpos.add(dir.scale(ballistics::PEN_POWER_STEP));
            remaining_dist = (remaining_dist - seg_dist) * ballistics::PEN_DISTANCE_FALLOFF;
            cur_damage *= ballistics::PEN_DISTANCE_FALLOFF;
        }
    }

    0.0
}
