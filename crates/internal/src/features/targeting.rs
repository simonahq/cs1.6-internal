//! Shared targeting, hitbox filtering, visibility/smoke/flash checks, and ray–AABB intersection
//! reused by Aimbot, Silent Aim, Triggerbot, and Ragebot.

use crate::core::constants::targeting;
use crate::core::offsets::{ballistics, trace};
use crate::sdk::cl_entity::PlayerSnapshot;
use crate::sdk::effects::SmokeCloud;
use crate::sdk::event_api::EventApi;
use crate::sdk::studio::Matrix3x4;
use crate::sdk::vector::Vec3;

pub use crate::core::constants::targeting::WALL_CLEAR_FRACTION;

#[derive(Debug, Clone, Copy, Default)]
pub struct HitboxMask {
    pub head: bool,
    pub chest: bool,
    pub stomach: bool,
    pub legs: bool,
}

impl HitboxMask {
    #[inline]
    pub const fn any(&self) -> bool {
        self.head || self.chest || self.stomach || self.legs
    }

    #[inline]
    pub const fn matches_group(&self, group: i32) -> bool {
        match group {
            ballistics::HITGROUP_HEAD => self.head,
            ballistics::HITGROUP_CHEST => self.chest,
            ballistics::HITGROUP_STOMACH => self.stomach,
            ballistics::HITGROUP_LEFTLEG | ballistics::HITGROUP_RIGHTLEG => self.legs,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TargetChecks {
    pub wall: bool,
    pub smoke: bool,
    pub flash: bool,
    pub team: bool,
}

/// A world-space hitbox volume (`group`, `center`, `mins`, `maxs`) suitable for aim, ray, and damage tests.
/// When `bone` is present, hit tests use the exact rotated bone-local OBB instead of the inflated AABB.
#[derive(Debug, Clone, Copy)]
pub struct TargetBox {
    pub group: i32,
    pub center: Vec3,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub bone: Option<Matrix3x4>,
    pub local_min: Vec3,
    pub local_max: Vec3,
}

impl TargetBox {
    /// Tests a ray against the exact rotated hitbox when bone data is available, else the AABB.
    #[inline]
    pub fn hits_ray(&self, origin: Vec3, dir: Vec3) -> Option<f32> {
        match self.bone {
            Some(m) => ray_hits_obb(origin, dir, &m, self.local_min, self.local_max),
            None => ray_hits_aabb(origin, dir, self.mins, self.maxs),
        }
    }
}

/// Returns `true` if segment `start -> end` intersects a sphere at `center` with `radius`.
#[inline]
pub fn segment_hits_sphere(start: Vec3, end: Vec3, center: Vec3, radius: f32) -> bool {
    let segment = end.sub(start);
    let len_sq = segment.dot(segment);
    let t = if len_sq <= targeting::MIN_STEP_EPS {
        0.0
    } else {
        (center.sub(start).dot(segment) / len_sq).clamp(0.0, 1.0)
    };
    let closest = start.add(segment.scale(t));
    closest.sub(center).length_3d() <= radius
}

/// Slab-method ray–AABB intersection. Returns `Some(distance)` if ray `origin + t * dir` (`t >= 0`)
/// intersects `[mins, maxs]`.
#[inline]
pub fn ray_hits_aabb(origin: Vec3, dir: Vec3, mins: Vec3, maxs: Vec3) -> Option<f32> {
    let mut tmin = 0.0f32;
    let mut tmax = f32::INFINITY;

    for (o, d, lo, hi) in [
        (origin.x, dir.x, mins.x, maxs.x),
        (origin.y, dir.y, mins.y, maxs.y),
        (origin.z, dir.z, mins.z, maxs.z),
    ] {
        if d.abs() < targeting::MIN_STEP_EPS {
            if o < lo || o > hi {
                return None;
            }
        } else {
            let inv = 1.0 / d;
            let mut t1 = (lo - o) * inv;
            let mut t2 = (hi - o) * inv;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
            }
            tmin = tmin.max(t1);
            tmax = tmax.min(t2);
            if tmin > tmax {
                return None;
            }
        }
    }
    Some(tmin)
}

/// Slab-method ray intersection against a bone-transformed `mstudiobox_s` OBB.
/// Transforms the ray into bone-local space so the test matches GoldSrc's server-side
/// rotated hitbox test rather than an inflated world AABB. `dir` must be normalized.
#[inline]
pub fn ray_hits_obb(
    origin: Vec3,
    dir: Vec3,
    m: &Matrix3x4,
    local_min: Vec3,
    local_max: Vec3,
) -> Option<f32> {
    let (a, b, c) = (m[0][0], m[0][1], m[0][2]);
    let (d, e, f) = (m[1][0], m[1][1], m[1][2]);
    let (g, h, i) = (m[2][0], m[2][1], m[2][2]);
    let det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
    if det.abs() < targeting::MIN_STEP_EPS {
        return None;
    }
    let inv_det = 1.0 / det;
    let inv = [
        [
            (e * i - f * h) * inv_det,
            (c * h - b * i) * inv_det,
            (b * f - c * e) * inv_det,
        ],
        [
            (f * g - d * i) * inv_det,
            (a * i - c * g) * inv_det,
            (c * d - a * f) * inv_det,
        ],
        [
            (d * h - e * g) * inv_det,
            (b * g - a * h) * inv_det,
            (a * e - b * d) * inv_det,
        ],
    ];
    let rel = Vec3::new(origin.x - m[0][3], origin.y - m[1][3], origin.z - m[2][3]);
    let local_origin = Vec3::new(
        inv[0][0] * rel.x + inv[0][1] * rel.y + inv[0][2] * rel.z,
        inv[1][0] * rel.x + inv[1][1] * rel.y + inv[1][2] * rel.z,
        inv[2][0] * rel.x + inv[2][1] * rel.y + inv[2][2] * rel.z,
    );
    let local_dir = Vec3::new(
        inv[0][0] * dir.x + inv[0][1] * dir.y + inv[0][2] * dir.z,
        inv[1][0] * dir.x + inv[1][1] * dir.y + inv[1][2] * dir.z,
        inv[2][0] * dir.x + inv[2][1] * dir.y + inv[2][2] * dir.z,
    );
    ray_hits_aabb(local_origin, local_dir, local_min, local_max)
}

/// Collects world-space hitboxes for `player` matching `mask`, falling back to proportional
/// player-hull AABBs when studio hitboxes are unavailable.
pub fn collect_target_boxes(player: &PlayerSnapshot, mask: HitboxMask) -> Vec<TargetBox> {
    if !player.hitboxes.is_empty() {
        return player
            .hitboxes
            .iter()
            .filter(|hb| mask.matches_group(hb.group))
            .map(|hb| TargetBox {
                group: hb.group,
                center: hb.center,
                mins: hb.mins,
                maxs: hb.maxs,
                bone: hb.bone,
                local_min: hb.local_min,
                local_max: hb.local_max,
            })
            .collect();
    }

    let mut fallback = Vec::with_capacity(4);
    let z_min = player.origin.z - if player.ducking { 18.0 } else { 36.0 };
    let z_max = player.origin.z + if player.ducking { 22.0 } else { 36.0 };
    let h = (z_max - z_min).max(1.0);
    let mk = |group: i32, frac: f32, rx: f32, rz: f32| {
        let c = Vec3::new(player.origin.x, player.origin.y, z_min + h * frac);
        TargetBox {
            group,
            center: c,
            mins: Vec3::new(c.x - rx, c.y - rx, c.z - rz),
            maxs: Vec3::new(c.x + rx, c.y + rx, c.z + rz),
            bone: None,
            local_min: Vec3::default(),
            local_max: Vec3::default(),
        }
    };
    if mask.head {
        fallback.push(mk(1, 0.90, 6.0, 6.0));
    }
    if mask.chest {
        fallback.push(mk(2, 0.68, 10.0, 9.0));
    }
    if mask.stomach {
        fallback.push(mk(3, 0.48, 9.5, 8.0));
    }
    if mask.legs {
        fallback.push(mk(6, 0.18, 9.0, 12.0));
    }
    fallback
}

/// Checks wall line-of-sight (with point hull) and memory-derived smoke occlusion for `eye -> point`.
pub fn is_point_clear(
    eye: Vec3,
    point: Vec3,
    checks: TargetChecks,
    event_api: Option<EventApi>,
    smoke_clouds: &[SmokeCloud],
) -> bool {
    if checks.wall {
        let Some(ev) = event_api else {
            return false;
        };
        ev.set_trace_hull(trace::HULL_POINT);
        let Some(tr) = ev.player_trace(eye, point, trace::PM_WORLD_ONLY, trace::NO_IGNORE_ENT)
        else {
            return false;
        };
        if tr.startsolid != 0 || tr.fraction < WALL_CLEAR_FRACTION {
            return false;
        }
    }
    !(checks.smoke
        && smoke_clouds
            .iter()
            .any(|cloud| segment_hits_sphere(eye, point, cloud.center, cloud.radius)))
}
