//! Autonomous CS 1.6 C4 bomb timer driven by `S_StartDynamicSound` events (`c4_plant`,
//! `bombpl`, `c4_beep1..5`, `bombdef`, `c4_explode`, round-end radio), `mp_c4timer`, and
//! `client_time` map-change detection.

use std::sync::{Mutex, OnceLock};

use crate::core::constants::bomb_timer;

#[derive(Clone, Copy)]
struct BombState {
    active: bool,
    planted_at: f32,
    duration: f32,
    last_poll_at: f32,
    calibrated: bool,
}

impl Default for BombState {
    fn default() -> Self {
        Self {
            active: false,
            planted_at: 0.0,
            duration: bomb_timer::DEFAULT_C4_DURATION,
            last_poll_at: 0.0,
            calibrated: false,
        }
    }
}

static STATE: OnceLock<Mutex<BombState>> = OnceLock::new();

fn state() -> &'static Mutex<BombState> {
    STATE.get_or_init(|| Mutex::new(BombState::default()))
}

#[inline]
fn valid_cvar_duration(cvar_timer: Option<f32>) -> Option<f32> {
    cvar_timer
        .filter(|v| v.is_finite() && (bomb_timer::MIN_CVAR_DURATION..=bomb_timer::MAX_CVAR_DURATION).contains(v))
}

#[inline]
fn is_reset_sound(lower: &str) -> bool {
    lower.contains("c4_explode")
        || lower.contains("bombdef")
        || lower.contains("c4_disarm")
        || lower.contains("ctwin")
        || lower.contains("terwin")
        || lower.contains("rounddraw")
        || lower.contains("locknload")
        || lower.contains("letsgo")
        || lower.contains("moveout")
        || lower.contains("com_go")
}

/// Processes a dynamic sound sample name (`sfx_t::name`) for C4 plant/beep/defuse/explode events.
pub fn on_sound(sample: &str, now: f32, cvar_timer: Option<f32>) {
    if !now.is_finite() || now <= 0.0 {
        return;
    }
    let lower = sample.to_ascii_lowercase();
    let Ok(mut st) = state().lock() else {
        return;
    };

    if lower.contains("c4_plant") || lower.contains("bombpl") {
        // Ignore duplicate plant/radio notification within 5s so `planted_at` does not jitter.
        if st.active && (now - st.planted_at).abs() <= bomb_timer::RESET_WINDOW_SECS {
            return;
        }
        let (duration, calibrated) = match valid_cvar_duration(cvar_timer) {
            Some(d) => (d, true),
            None => (bomb_timer::DEFAULT_C4_DURATION, false),
        };
        st.active = true;
        st.planted_at = now;
        st.last_poll_at = now;
        st.duration = duration;
        st.calibrated = calibrated;
        return;
    }

    if is_reset_sound(&lower) {
        st.active = false;
        return;
    }

    // GoldSrc `CC4::C4Think` switches beep tiers at remaining-time thresholds:
    // beep2 <= 30s, beep3 <= 20s, beep4 <= 10s, beep5 <= 5s.
    let beep_info = match lower {
        l if l.contains("c4_beep1") => Some((None, bomb_timer::BEEP_TIERS[0].1)),
        l if l.contains("c4_beep2") => Some((Some(bomb_timer::BEEP_TIERS[1].0), bomb_timer::BEEP_TIERS[1].1)),
        l if l.contains("c4_beep3") => Some((Some(bomb_timer::BEEP_TIERS[2].0), bomb_timer::BEEP_TIERS[2].1)),
        l if l.contains("c4_beep4") => Some((Some(bomb_timer::BEEP_TIERS[3].0), bomb_timer::BEEP_TIERS[3].1)),
        l if l.contains("c4_beep5") => Some((Some(bomb_timer::BEEP_TIERS[4].0), bomb_timer::BEEP_TIERS[4].1)),
        _ => None,
    };

    if let Some((threshold_opt, rem_est)) = beep_info {
        if !st.active {
            let (duration, calibrated) = match valid_cvar_duration(cvar_timer) {
                Some(d) => (d, true),
                None => (bomb_timer::DEFAULT_C4_DURATION, false),
            };
            st.active = true;
            st.duration = duration;
            st.calibrated = calibrated;
            st.planted_at = (now - (duration - rem_est)).max(0.0);
            st.last_poll_at = now;
        } else if !st.calibrated
            && let Some(threshold) = threshold_opt
            && now > st.planted_at
        {
            let elapsed = now - st.planted_at;
            let est = (((elapsed + threshold) / 5.0).round()) * 5.0;
            if est.is_finite() {
                st.duration = est.clamp(25.0, 60.0);
                st.calibrated = true;
            }
        }
    }
}

/// Polls the autonomous bomb timer state. Returns `Some((remaining_secs, total_duration_secs))`
/// while a planted C4 is active, or `None` otherwise.
pub fn poll(now: f32) -> Option<(f32, f32)> {
    let Ok(mut st) = state().lock() else {
        return None;
    };

    if !st.active {
        if now.is_finite() && now > 0.0 {
            st.last_poll_at = now;
        }
        return None;
    }

    if !now.is_finite()
        || now <= 0.0
        || now + 0.5 < st.last_poll_at
        || now < st.planted_at
        || (now - st.planted_at) > st.duration + bomb_timer::POST_DETONATION_GRACE_SECS
    {
        st.active = false;
        st.last_poll_at = if now.is_finite() && now > 0.0 {
            now
        } else {
            0.0
        };
        return None;
    }

    st.last_poll_at = now;
    let remaining = (st.duration - (now - st.planted_at)).max(0.0);
    Some((remaining, st.duration))
}

/// Resets tracked bomb state (used on disconnect/tests).
pub fn reset() {
    if let Ok(mut st) = state().lock() {
        *st = BombState::default();
    }
}
