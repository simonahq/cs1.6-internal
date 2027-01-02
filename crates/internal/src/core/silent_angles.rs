//! Unified per-tick silent angle manager (`SilentAngles`) with priority arbitration and
//! automatic GoldSrc `fix_move` compensation.
//!
//! Single choke point for Silent Aim, NoRecoil, NoSpread, Ragebot, and Anti-Aim so features
//! do not contend for `UserCmd::viewangles` or duplicate movement corrections.

use crate::features::aimbot::wrap_angle;
use crate::features::no_spread::fix_move;
use crate::sdk::user_cmd::UserCmd;
use crate::sdk::vector::Vec3;

/// Priority levels for silent `UserCmd::viewangles` requests within a single `CL_CreateMove` tick.
/// Higher priority wins (e.g. a firing Silent Aim / Ragebot shot overrides passive Anti-Aim).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnglePriority {
    AntiAim = 1,
    LegitSilent = 2,
    Ragebot = 3,
}

/// Collects silent angle overrides and additive deltas during one `CL_CreateMove` tick and
/// applies the winning result once with exact 2D `fix_move` preservation.
#[derive(Debug, Clone, Copy)]
pub struct SilentAngles {
    real_angles: Vec3,
    override_target: Option<(AnglePriority, Vec3)>,
    additive_delta: Vec3,
}

impl SilentAngles {
    /// Starts a new tick anchored to the player's real camera/input `viewangles`.
    #[inline]
    pub fn begin(real_angles: Vec3) -> Self {
        Self {
            real_angles,
            override_target: None,
            additive_delta: Vec3::default(),
        }
    }

    /// Updates the baseline real angles when a non-silent feature (e.g. smooth legit aimbot or
    /// visible RCS) legitimately moves the player's camera before silent features run.
    #[inline]
    pub fn sync_real_angles(&mut self, angles: Vec3) {
        self.real_angles = angles;
    }

    /// Requests an absolute silent `UserCmd::viewangles` override at `priority`.
    /// Higher-priority requests win; equal priority replaces the previous request.
    #[inline]
    pub fn request(&mut self, priority: AnglePriority, angles: Vec3) {
        let should_take = match self.override_target {
            None => true,
            Some((cur_prio, _)) => priority >= cur_prio,
        };
        if should_take {
            self.override_target = Some((priority, angles));
        }
    }

    /// Adds a silent angular offset (e.g. NoRecoil or NoSpread compensation) stacked onto the
    /// active base angle (either the winning silent override or `real_angles`).
    #[inline]
    pub fn add_delta(&mut self, delta: Vec3) {
        self.additive_delta.x += delta.x;
        self.additive_delta.y += delta.y;
        self.additive_delta.z += delta.z;
    }

    /// Returns `true` if any silent override or non-zero delta was submitted this tick.
    #[inline]
    pub fn is_active(&self) -> bool {
        self.override_target.is_some()
            || self.additive_delta.x.abs() > 1e-4
            || self.additive_delta.y.abs() > 1e-4
            || self.additive_delta.z.abs() > 1e-4
    }

    /// Computes the final clamped/wrapped silent angles without mutating `cmd`.
    #[inline]
    pub fn resolved_angles(&self) -> Vec3 {
        let base = self
            .override_target
            .map(|(_, ang)| ang)
            .unwrap_or(self.real_angles);
        Vec3::new(
            (base.x + self.additive_delta.x).clamp(-89.0, 89.0),
            wrap_angle(base.y + self.additive_delta.y),
            base.z + self.additive_delta.z,
        )
    }

    /// Commits the winning silent angles to `cmd.viewangles` and compensates `forwardmove`/`sidemove`
    /// via `fix_move` so WASD movement stays aligned with `real_angles`.
    #[inline]
    pub fn apply(&self, cmd: &mut UserCmd) {
        if !self.is_active() {
            return;
        }
        let final_angles = self.resolved_angles();
        fix_move(cmd, self.real_angles.y, final_angles.y);
        cmd.viewangles = final_angles;
    }
}
