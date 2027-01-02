//! Fake Lag packet-choking controller (`Maximum`, `Dynamic`, `Jitter`) backed by `hooks::netchan_can_packet`.

use std::cell::Cell;
use std::sync::{Mutex, OnceLock};

use crate::config::Config;
use crate::sdk::buttons;
use crate::sdk::user_cmd::UserCmd;
use crate::sdk::vector::Vec3;

thread_local! {
    static CHOKED_TICKS: Cell<u32> = const { Cell::new(0) };
    static JITTER_FLIP: Cell<bool> = const { Cell::new(false) };
}

#[derive(Clone, Copy)]
struct SentPose {
    origin: Vec3,
    angles: Vec3,
    choking: bool,
    valid: bool,
}

static LAST_SENT: OnceLock<Mutex<SentPose>> = OnceLock::new();

fn last_sent() -> &'static Mutex<SentPose> {
    LAST_SENT.get_or_init(|| {
        Mutex::new(SentPose {
            origin: Vec3::default(),
            angles: Vec3::default(),
            choking: false,
            valid: false,
        })
    })
}

/// Pure choke decision (`true` = choke packet this tick, `false` = send packet).
/// Always flushes (`false`) on firing ticks so shots register immediately.
#[allow(clippy::too_many_arguments)]
pub fn decide_choke(
    enabled: bool,
    mode: usize,
    limit: u32,
    shooting: bool,
    speed_2d: f32,
    frametime: f32,
    choked: &mut u32,
    jitter: &mut bool,
) -> bool {
    if !enabled || limit == 0 || shooting {
        *choked = 0;
        return false;
    }
    let max_choke = limit.clamp(1, 14);
    match mode {
        // 0 = Maximum: choke `max_choke` ticks, then send 1 tick.
        0 => {
            if *choked < max_choke {
                *choked += 1;
                true
            } else {
                *choked = 0;
                false
            }
        }
        // 1 = Dynamic: choke enough ticks to break 64-unit lag compensation when moving.
        1 => {
            let step = (speed_2d * frametime.clamp(0.001, 0.05)).max(0.0);
            if step < 0.5 {
                *choked = 0;
                return false;
            }
            let needed = ((64.0 / step).ceil() as u32).clamp(1, max_choke);
            if *choked < needed {
                *choked += 1;
                true
            } else {
                *choked = 0;
                false
            }
        }
        _ => {
            *jitter = !*jitter;
            if *jitter {
                *choked = (*choked + 1).min(max_choke);
                true
            } else {
                *choked = 0;
                false
            }
        }
    }
}

/// Updates `hooks::netchan_can_packet::set_choke` and records the last sent server-side player origin
/// for Fake Lag Chams.
pub fn run(
    cfg: &Config,
    cmd: &UserCmd,
    origin: Vec3,
    ducking: bool,
    speed_2d: f32,
    frametime: f32,
    next_primary_attack: f32,
) {
    let shooting = (cmd.buttons & buttons::IN_ATTACK) != 0 && next_primary_attack <= 0.001;
    let limit = cfg.combat.fakelag_limit.effective_value().round() as u32;
    let choke = CHOKED_TICKS.with(|c| {
        JITTER_FLIP.with(|j| {
            let mut ch = c.get();
            let mut jf = j.get();
            let res = decide_choke(
                cfg.combat.fakelag.value,
                cfg.combat.fakelag_mode,
                limit,
                shooting,
                speed_2d,
                frametime,
                &mut ch,
                &mut jf,
            );
            c.set(ch);
            j.set(jf);
            res
        })
    });
    if let Ok(mut sent) = last_sent().lock() {
        let _ = ducking;
        sent.choking = choke;
        if !choke {
            sent.origin = origin;
            sent.angles = cmd.viewangles;
            sent.valid = cfg.combat.fakelag.value;
        }
    }
    crate::hooks::netchan_can_packet::set_choke(choke);
}

/// Returns the local player's last server-sent world origin while Fake Lag is active.
pub fn last_sent_origin() -> Option<Vec3> {
    let g = last_sent().lock().ok()?;
    g.valid.then_some(g.origin)
}

/// Returns `true` while Fake Lag is actively choking the current packet.
pub fn is_choking() -> bool {
    last_sent()
        .lock()
        .map(|g| g.valid && g.choking)
        .unwrap_or(false)
}
