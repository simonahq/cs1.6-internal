//! GoldSrc Anti-Aim integrated with `SilentAngles` (`AnglePriority::AntiAim`) so firing
//! Ragebot/Silent Aim ticks automatically override it and `fix_move` preserves WASD movement.

use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::config::Config;
use crate::core::constants::movement;
use crate::core::silent_angles::{AnglePriority, SilentAngles};
use crate::features::aimbot::{angles_to_point, wrap_angle};
use crate::sdk::buttons;
use crate::sdk::cl_entity::{collect_players, local_player_eye};
use crate::sdk::engine::EngineApi;
use crate::sdk::user_cmd::UserCmd;
use crate::sdk::vector::Vec3;
use crate::sdk::weapons::WeaponSlot;

thread_local! {
    static TICK_PHASE: Cell<u32> = const { Cell::new(0) };
}

static LAST_AA_PITCH_BITS: AtomicU32 = AtomicU32::new(f32::NAN.to_bits());

/// Returns the last active Anti-Aim pitch sent to the server, or `None` when pitch AA is off.
#[inline]
pub fn last_active_pitch() -> Option<f32> {
    let v = f32::from_bits(LAST_AA_PITCH_BITS.load(Ordering::Acquire));
    v.is_finite().then_some(v)
}

/// Computes Anti-Aim `(pitch, yaw)` given base angles, mode indices, manual overrides, and time.
///
/// Pitch modes: `0 = Off`, `1 = Down`, `2 = Up`, `3 = Zero`, `4 = Jitter`.
/// Yaw modes: `0 = Off`, `1 = Backward`, `2 = Jitter`, `3 = Spin`, `4 = Sway`.
/// Manual Left (`+90°`) / Manual Right (`-90°`) override yaw mode when active.
#[allow(clippy::too_many_arguments)]
pub fn compute_angles(
    base_pitch: f32,
    base_yaw: f32,
    pitch_mode: usize,
    yaw_mode: usize,
    manual_left: bool,
    manual_right: bool,
    yaw_offset: f32,
    jitter_range: f32,
    spin_speed: f32,
    tick: u32,
    time: f32,
) -> Vec3 {
    let flip = (tick & 1) == 0;
    let pitch = match pitch_mode {
        1 => 89.0,  // Down
        2 => -89.0, // Up
        3 => 0.0,   // Zero
        4 => {
            if flip {
                89.0
            } else {
                -89.0
            }
        } // Jitter
        _ => base_pitch, // Off
    };

    let yaw = if manual_left {
        base_yaw + 90.0
    } else if manual_right {
        base_yaw - 90.0
    } else {
        match yaw_mode {
            1 => base_yaw + 180.0 + yaw_offset, // Backward
            2 => {
                let delta = if flip { jitter_range } else { -jitter_range };
                base_yaw + 180.0 + yaw_offset + delta
            } // Jitter
            3 => time * spin_speed * 36.0 + yaw_offset, // Spin
            4 => {
                let sway = (time * spin_speed * 0.45).sin() * jitter_range;
                base_yaw + 180.0 + yaw_offset + sway
            } // Sway
            _ => base_yaw,                      // Off
        }
    };

    Vec3::new(pitch.clamp(-89.0, 89.0), wrap_angle(yaw), 0.0)
}

fn nearest_enemy_yaw(
    api: EngineApi,
    eye: Vec3,
    extra_info_addr: usize,
    studio_iface_addr: usize,
) -> Option<f32> {
    let players = collect_players(api, extra_info_addr, studio_iface_addr);
    let mut best: Option<(f32, f32)> = None;
    for p in &players {
        if p.dead || p.dormant || p.is_teammate {
            continue;
        }
        let dist = p.origin.sub(eye).length_3d();
        if best.is_none_or(|(d, _)| dist < d) {
            let ang = angles_to_point(eye, p.origin);
            best = Some((dist, ang.y));
        }
    }
    best.map(|(_, yaw)| yaw)
}

/// Submits Anti-Aim angles to `silent` at `AnglePriority::AntiAim` when Rage Master is active.
#[allow(clippy::too_many_arguments)]
pub fn run(
    cfg: &Config,
    cmd: &UserCmd,
    silent: &mut SilentAngles,
    weapon: Option<WeaponSlot>,
    movetype: i32,
    engfuncs_addr: usize,
    extra_info_addr: usize,
    studio_iface_addr: usize,
) {
    let aa = &cfg.antiaim;
    if !cfg.rage.master.value
        || !aa.enabled.value
        || (aa.pitch_mode == 0
            && aa.yaw_mode == 0
            && !aa.manual_left.value
            && !aa.manual_right.value)
    {
        LAST_AA_PITCH_BITS.store(f32::NAN.to_bits(), Ordering::Release);
        return;
    }
    if movetype != movement::MOVETYPE_WALK
        || (cmd.buttons & (buttons::IN_USE | buttons::IN_ATTACK)) != 0
        || weapon.is_none()
    {
        LAST_AA_PITCH_BITS.store(f32::NAN.to_bits(), Ordering::Release);
        return;
    }

    let api = EngineApi::from_addr(engfuncs_addr);
    if api.is_some_and(|a| a.max_clients() <= 0) {
        return;
    }
    let time = api.and_then(|a| a.client_time()).unwrap_or(0.0);
    let mut base_yaw = cmd.viewangles.y;

    if aa.at_targets
        && !aa.manual_left.value
        && !aa.manual_right.value
        && let Some(engine) = api
        && let Some(eye) = local_player_eye(engine)
        && let Some(enemy_yaw) = nearest_enemy_yaw(engine, eye, extra_info_addr, studio_iface_addr)
    {
        base_yaw = enemy_yaw;
    }

    let tick = TICK_PHASE.with(|p| {
        let v = p.get().wrapping_add(1);
        p.set(v);
        v
    });

    let angles = compute_angles(
        cmd.viewangles.x,
        base_yaw,
        aa.pitch_mode,
        aa.yaw_mode,
        aa.manual_left.value,
        aa.manual_right.value,
        aa.yaw_offset.effective_value(),
        aa.jitter_range.effective_value(),
        aa.spin_speed.effective_value(),
        tick,
        time,
    );
    if aa.pitch_mode != 0 {
        LAST_AA_PITCH_BITS.store(angles.x.to_bits(), Ordering::Release);
    } else {
        LAST_AA_PITCH_BITS.store(f32::NAN.to_bits(), Ordering::Release);
    }
    silent.request(AnglePriority::AntiAim, angles);
}
