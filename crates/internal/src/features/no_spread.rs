//! GoldSrc NoSpread: reproduces `UTIL_SharedRandomFloat` (`seed_table[256]`) and applies
//! movement-corrected (`FixMove`) silent angle compensation while firing.

use std::cell::Cell;

use crate::config::Config;
use crate::core::constants::nospread;
use crate::features::aimbot::wrap_angle;
use crate::sdk::user_cmd::UserCmd;
use crate::sdk::vector::Vec3;
use crate::sdk::weapons::WeaponSlot;
use crate::sdk::{buttons, constants};

thread_local! {
    static SHOTS_FIRED: Cell<f32> = const { Cell::new(0.0) };
}

#[inline]
fn u_random(seed: &mut u32) -> u32 {
    *seed = seed.wrapping_mul(nospread::LCG_MULTIPLIER);
    *seed = seed.wrapping_add(nospread::SEED_TABLE[(*seed & nospread::SEED_BYTE_MASK) as usize] + 1);
    *seed & nospread::SEED_MASK
}

/// Exact GoldSrc `UTIL_SharedRandomFloat`.
pub fn shared_random_float(seed: u32, low: f32, high: f32) -> f32 {
    let range = high - low;
    let init = seed
        .wrapping_add(low.to_bits())
        .wrapping_add(high.to_bits());
    let mut state = nospread::SEED_TABLE[(init & nospread::SEED_BYTE_MASK) as usize];
    let _ = u_random(&mut state);
    let _ = u_random(&mut state);
    if range != 0.0 {
        let r = (u_random(&mut state) & nospread::RANDOM_MASK) as f32 / nospread::RANDOM_DIVISOR;
        low + r * range
    } else {
        low
    }
}

/// Estimates CS 1.6 `m_flSpread` for a weapon slot given shots fired, ground/duck, speed, and scope state.
pub fn estimate_weapon_spread(
    slot: WeaponSlot,
    flags: i32,
    speed_2d: f32,
    shots_fired: f32,
    scoped: bool,
) -> f32 {
    let on_ground = (flags & constants::FL_ONGROUND) != 0;
    let ducking = (flags & constants::FL_DUCKING) != 0;
    let s3 = shots_fired * shots_fired * shots_fired;
    match slot {
        WeaponSlot::Ak47 => {
            let acc = (s3 / 200.0 + 0.35).min(1.25);
            if !on_ground {
                0.40 * acc + 0.04
            } else if speed_2d > 140.0 {
                0.07 * acc + 0.04
            } else {
                0.0275 * acc
            }
        }
        WeaponSlot::M4a1 | WeaponSlot::Famas | WeaponSlot::Galil => {
            let acc = (s3 / 220.0 + 0.30).min(1.0);
            if !on_ground {
                0.40 * acc + 0.035
            } else if speed_2d > 140.0 {
                0.07 * acc + 0.035
            } else {
                0.02 * acc
            }
        }
        WeaponSlot::Aug | WeaponSlot::Sg552 => {
            let acc = (s3 / 215.0 + 0.30).min(1.0);
            if !on_ground {
                0.40 * acc + 0.035
            } else if speed_2d > 140.0 {
                0.07 * acc + 0.035
            } else {
                0.02 * acc
            }
        }
        WeaponSlot::Deagle => {
            let acc = (0.9 - shots_fired * 0.12).clamp(0.55, 0.9);
            if !on_ground {
                1.5 * (1.0 - acc)
            } else if speed_2d > 5.0 {
                0.25 * (1.0 - acc)
            } else if ducking {
                0.115 * (1.0 - acc)
            } else {
                0.13 * (1.0 - acc)
            }
        }
        WeaponSlot::Usp
        | WeaponSlot::Glock
        | WeaponSlot::P228
        | WeaponSlot::FiveSeven
        | WeaponSlot::Elite => {
            let acc = (0.9 - shots_fired * 0.08).clamp(0.6, 0.92);
            if !on_ground {
                1.2 * (1.0 - acc)
            } else if speed_2d > 5.0 {
                0.22 * (1.0 - acc)
            } else if ducking {
                0.08 * (1.0 - acc)
            } else {
                0.10 * (1.0 - acc)
            }
        }
        WeaponSlot::Mp5
        | WeaponSlot::P90
        | WeaponSlot::Ump45
        | WeaponSlot::Mac10
        | WeaponSlot::Tmp => {
            let acc = (s3 / 220.0 + 0.45).min(0.75);
            if on_ground { 0.04 * acc } else { 0.25 * acc }
        }
        WeaponSlot::Awp => {
            let base = if !on_ground {
                0.85
            } else if speed_2d > 140.0 {
                0.25
            } else if speed_2d > 10.0 {
                0.10
            } else if ducking {
                0.0
            } else {
                0.001
            };
            base + if scoped { 0.0 } else { 0.08 }
        }
        WeaponSlot::Scout => {
            let base = if !on_ground {
                0.20
            } else if speed_2d > 170.0 {
                0.075
            } else if ducking {
                0.0
            } else {
                0.007
            };
            base + if scoped { 0.0 } else { 0.025 }
        }
        WeaponSlot::G3sg1 | WeaponSlot::Sg550 => {
            let base = if !on_ground {
                0.45
            } else if speed_2d > 5.0 {
                0.15
            } else if ducking {
                0.02
            } else {
                0.025
            };
            base + if scoped { 0.0 } else { 0.025 }
        }
        WeaponSlot::M249 => {
            let acc = (s3 / 175.0 + 0.40).min(0.9);
            if !on_ground {
                0.50 * acc + 0.045
            } else {
                0.03 * acc
            }
        }
        WeaponSlot::Global | WeaponSlot::M3 | WeaponSlot::Xm1014 => 0.0,
    }
}

/// GoldSrc `AngleVectors` basis `(forward, right, up)` for `(pitch, yaw, 0)`.
#[inline]
fn angle_vectors_basis(angles: Vec3) -> (Vec3, Vec3, Vec3) {
    let (sp, cp) = angles.x.to_radians().sin_cos();
    let (sy, cy) = angles.y.to_radians().sin_cos();
    let forward = Vec3::new(cp * cy, cp * sy, -sp);
    let right = Vec3::new(sy, -cy, 0.0);
    let up = Vec3::new(sp * cy, sp * sy, cp);
    (forward, right, up)
}

/// Converts a 3D direction vector to GoldSrc `(pitch, yaw, 0)` Euler angles.
#[inline]
fn vector_to_angles(dir: Vec3) -> Vec3 {
    let horiz = dir.x.hypot(dir.y);
    let pitch = (-dir.z.atan2(horiz).to_degrees()).clamp(-89.0, 89.0);
    let yaw = wrap_angle(dir.y.atan2(dir.x).to_degrees());
    Vec3::new(pitch, yaw, 0.0)
}

/// Computes exact spread-compensated viewangles for `(seed, spread, in_angles)` via a
/// 5-iteration fixed-point solver matching GoldSrc `FireBullets` (`forward + sx*right + sy*up`).
pub fn compensate_spread(seed: u32, spread: f32, in_angles: Vec3) -> Vec3 {
    if spread <= 1e-6 {
        return in_angles;
    }
    let sx = (shared_random_float(seed + 1, -0.5, 0.5) + shared_random_float(seed + 2, -0.5, 0.5))
        * spread;
    let sy = (shared_random_float(seed + 3, -0.5, 0.5) + shared_random_float(seed + 4, -0.5, 0.5))
        * spread;

    let mut out = in_angles;
    for _ in 0..nospread::FIXED_POINT_ITERS {
        let (fwd, right, up) = angle_vectors_basis(out);
        let actual_dir = fwd.add(right.scale(sx)).add(up.scale(sy));
        let actual_angles = vector_to_angles(actual_dir);
        out.x = (out.x + wrap_angle(in_angles.x - actual_angles.x)).clamp(-89.0, 89.0);
        out.y = wrap_angle(out.y + wrap_angle(in_angles.y - actual_angles.y));
    }
    out.z = in_angles.z;
    out
}

/// Rotates `forwardmove`/`sidemove` so ground movement direction is preserved after changing `cmd.viewangles`.
/// GoldSrc basis: `forward = (cos yaw, sin yaw)`, `right = (sin yaw, -cos yaw)`.
pub fn fix_move(cmd: &mut UserCmd, old_yaw: f32, new_yaw: f32) {
    let delta = wrap_angle(new_yaw - old_yaw).to_radians();
    let (s, c) = delta.sin_cos();
    let fwd = cmd.forwardmove;
    let side = cmd.sidemove;
    cmd.forwardmove = c * fwd - s * side;
    cmd.sidemove = s * fwd + c * side;
}

/// Returns the tracked spray shot count used for GoldSrc spread estimation.
#[inline]
pub fn current_shots_fired() -> f32 {
    SHOTS_FIRED.with(Cell::get)
}

/// Applies NoSpread with `FixMove` while firing (`IN_ATTACK` + `can_attack`).
#[allow(clippy::too_many_arguments)]
pub fn run(
    cfg: &Config,
    cmd: &mut UserCmd,
    weapon: Option<WeaponSlot>,
    flags: i32,
    speed_2d: f32,
    frametime: f32,
    random_seed: u32,
    can_attack: bool,
    scoped: bool,
) {
    let dt = frametime.clamp(0.001, 0.05);
    let holding_attack = (cmd.buttons & buttons::IN_ATTACK) != 0;
    let firing = holding_attack && can_attack;
    let shots = SHOTS_FIRED.with(|c| {
        let cur = c.get();
        let next = if firing {
            (cur + 1.0).min(12.0)
        } else if holding_attack {
            cur
        } else {
            (cur - dt * 10.0).max(0.0)
        };
        c.set(next);
        next
    });

    if !cfg.combat.no_spread.value || !firing || random_seed == 0 {
        return;
    }
    let Some(slot) = weapon else {
        return;
    };
    let spread = estimate_weapon_spread(slot, flags, speed_2d, shots, scoped);
    if spread <= 1e-6 {
        return;
    }
    let old_yaw = cmd.viewangles.y;
    let next = compensate_spread(random_seed, spread, cmd.viewangles);
    cmd.viewangles = next;
    fix_move(cmd, old_yaw, next.y);
}
