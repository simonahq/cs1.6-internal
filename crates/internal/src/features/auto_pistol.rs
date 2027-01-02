//! Auto Pistol: pulses `IN_ATTACK` while holding fire with a semi-automatic pistol.

use std::cell::Cell;

use crate::config::Config;
use crate::sdk::weapons::WeaponSlot;
use crate::sdk::{buttons, user_cmd::UserCmd};

thread_local! {
    static HELD_LAST_TICK: Cell<bool> = const { Cell::new(false) };
}

/// Returns `true` for CS 1.6 semi-automatic pistols.
#[inline]
pub const fn is_pistol(slot: WeaponSlot) -> bool {
    matches!(
        slot,
        WeaponSlot::Glock
            | WeaponSlot::Usp
            | WeaponSlot::P228
            | WeaponSlot::Deagle
            | WeaponSlot::FiveSeven
            | WeaponSlot::Elite
    )
}

/// Pure tick logic: alternates `IN_ATTACK` on consecutive held ticks, returning next `held_prev`.
#[inline]
pub fn apply_step(cmd: &mut UserCmd, held_prev: bool) -> bool {
    if (cmd.buttons & buttons::IN_ATTACK) == 0 {
        return false;
    }
    if held_prev {
        cmd.buttons &= !buttons::IN_ATTACK;
        false
    } else {
        true
    }
}

/// Runs Auto Pistol when enabled and holding a pistol.
#[inline]
pub fn run(cfg: &Config, cmd: &mut UserCmd, weapon: Option<WeaponSlot>) {
    if !cfg.combat.auto_pistol.value || !weapon.is_some_and(is_pistol) {
        HELD_LAST_TICK.with(|c| c.set(false));
        return;
    }
    HELD_LAST_TICK.with(|c| {
        let next = apply_step(cmd, c.get());
        c.set(next);
    });
}
