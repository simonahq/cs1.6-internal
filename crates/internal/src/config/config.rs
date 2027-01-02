//! Strongly-typed bindable configuration store for all internal features.

use simona_ui::backend::bind::{BindMode, BindState};
use simona_ui::style::colors::DEFAULT_ACCENT_RGB;

use crate::sdk::weapons::WeaponSlot;

#[derive(Debug, Clone, Copy)]
pub struct BoolFeature {
    pub value: bool,
    pub bind: Option<BindState>,
}

impl BoolFeature {
    pub fn new(value: bool) -> Self {
        Self {
            value,
            bind: Some(BindState::new(None, BindMode::Toggle)),
        }
    }

    #[inline]
    pub fn poll(&mut self, ui: &imgui::Ui) {
        if let Some(bind) = &mut self.bind {
            if bind.mode == BindMode::Toggle {
                bind.active = self.value;
            }
            if bind.poll(ui) {
                self.value = bind.active;
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct NumberFeature {
    pub value: f32,
    pub bind_target: f32,
    pub min: f32,
    pub max: f32,
    pub bind: Option<BindState>,
}

impl NumberFeature {
    pub fn new(value: f32, min: f32, max: f32) -> Self {
        let clamped = value.clamp(min, max);
        Self {
            value: clamped,
            bind_target: clamped,
            min,
            max,
            bind: Some(BindState::new(None, BindMode::Toggle)),
        }
    }

    #[inline]
    pub fn set(&mut self, value: f32) {
        self.value = value.clamp(self.min, self.max);
    }

    #[inline]
    pub fn set_bind_target(&mut self, value: f32) {
        self.bind_target = value.clamp(self.min, self.max);
    }

    /// Returns `bind_target` while the keybind is bound and active, otherwise `value`.
    #[inline]
    pub fn effective_value(&self) -> f32 {
        if let Some(b) = self.bind
            && b.key.is_some()
            && b.active
        {
            return self.bind_target;
        }
        self.value
    }

    #[inline]
    pub fn poll(&mut self, ui: &imgui::Ui) {
        if let Some(bind) = &mut self.bind {
            let _ = bind.poll(ui);
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct HudConfig {
    pub watermark: BoolFeature,
    pub keybinds: BoolFeature,
    pub spectators: BoolFeature,
    pub bomb_timer: BoolFeature,
    pub watermark_pos: Option<[f32; 2]>,
    pub keybinds_pos: Option<[f32; 2]>,
    pub spectators_pos: Option<[f32; 2]>,
    pub bomb_timer_pos: Option<[f32; 2]>,
}

impl Default for HudConfig {
    fn default() -> Self {
        Self {
            watermark: BoolFeature::new(true),
            keybinds: BoolFeature::new(false),
            spectators: BoolFeature::new(false),
            bomb_timer: BoolFeature::new(false),
            watermark_pos: None,
            keybinds_pos: None,
            spectators_pos: None,
            bomb_timer_pos: None,
        }
    }
}

/// Snapshot of a bound feature for the Keybinds HUD list.
#[derive(Debug, Clone)]
pub struct KeybindHudEntry {
    pub name: &'static str,
    pub badge: String,
    pub active: bool,
}

/// Display modes for ESP weapons and world drops.
pub const ESP_DISPLAY_MODES: &[&str] = &["Text", "Icon", "Both"];

/// Side of the 2D player bounding box where an ESP element (`Name`, `Health`, `Flags`) is docked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EspZone {
    Top,
    Bottom,
    Left,
    Right,
}

impl EspZone {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Bottom => "bottom",
            Self::Left => "left",
            Self::Right => "right",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "top" => Some(Self::Top),
            "bottom" => Some(Self::Bottom),
            "left" => Some(Self::Left),
            "right" => Some(Self::Right),
            _ => None,
        }
    }

    pub fn opt_str(z: Option<Self>) -> &'static str {
        z.map_or("none", Self::as_str)
    }
}

/// Per-team (Enemy / Teammate) visual settings: 2D ESP elements, DnD zones, and chams.
#[derive(Debug, Clone, Copy)]
pub struct EspGroupConfig {
    pub enabled: BoolFeature,
    pub only_visible: bool,
    pub dormant: bool,
    pub boxes: bool,
    pub tracers: bool,
    pub chams: bool,
    pub chams_through_wall: bool,
    pub sound_rings: bool,
    pub oof_arrows: bool,
    pub name_zone: Option<EspZone>,
    pub health_zone: Option<EspZone>,
    pub weapon_zone: Option<EspZone>,
    pub weapon_display: usize,
    pub weapon_color: [f32; 4],
    pub flag_distance: Option<EspZone>,
    pub flag_duck: Option<EspZone>,
    pub flag_dormant: Option<EspZone>,
    pub flag_hp_text: Option<EspZone>,
    pub flag_visible: Option<EspZone>,
    pub flag_bomb: Option<EspZone>,
    pub box_visible: [f32; 4],
    pub box_through_wall: [f32; 4],
    pub name_color: [f32; 4],
    pub health_color: [f32; 4],
    pub flags_color: [f32; 4],
    pub flag_distance_color: [f32; 4],
    pub flag_duck_color: [f32; 4],
    pub flag_dormant_color: [f32; 4],
    pub flag_hp_text_color: [f32; 4],
    pub flag_visible_color: [f32; 4],
    pub flag_bomb_color: [f32; 4],
    pub tracer_color: [f32; 4],
    pub chams_visible: [f32; 4],
    pub chams_through_wall_color: [f32; 4],
    pub sound_ring_color: [f32; 4],
    pub oof_color: [f32; 4],
}

impl EspGroupConfig {
    pub fn any_flag_enabled(&self) -> bool {
        self.flag_distance.is_some()
            || self.flag_duck.is_some()
            || self.flag_dormant.is_some()
            || self.flag_hp_text.is_some()
            || self.flag_visible.is_some()
            || self.flag_bomb.is_some()
    }

    pub fn enemy_default() -> Self {
        Self {
            enabled: BoolFeature::new(false),
            only_visible: false,
            dormant: true,
            boxes: true,
            tracers: false,
            chams: false,
            chams_through_wall: true,
            sound_rings: false,
            oof_arrows: false,
            name_zone: Some(EspZone::Top),
            health_zone: Some(EspZone::Left),
            weapon_zone: Some(EspZone::Bottom),
            weapon_display: 0,
            weapon_color: [0.92, 0.92, 0.96, 0.95],
            flag_distance: None,
            flag_duck: None,
            flag_dormant: None,
            flag_hp_text: None,
            flag_visible: None,
            flag_bomb: None,
            box_visible: [0.94, 0.45, 0.48, 1.0],
            box_through_wall: [0.94, 0.45, 0.48, 0.55],
            name_color: [0.95, 0.95, 0.97, 1.0],
            health_color: [0.56, 0.83, 0.66, 1.0],
            flags_color: [0.85, 0.87, 0.92, 0.95],
            flag_distance_color: [0.85, 0.87, 0.92, 0.95],
            flag_duck_color: [0.85, 0.87, 0.92, 0.95],
            flag_dormant_color: [0.85, 0.87, 0.92, 0.95],
            flag_hp_text_color: [0.85, 0.87, 0.92, 0.95],
            flag_visible_color: [0.85, 0.87, 0.92, 0.95],
            flag_bomb_color: [0.96, 0.30, 0.34, 1.0],
            tracer_color: [0.94, 0.45, 0.48, 0.85],
            chams_visible: [0.94, 0.45, 0.48, 0.9],
            chams_through_wall_color: [0.94, 0.45, 0.48, 0.45],
            sound_ring_color: [0.98, 0.72, 0.30, 0.90],
            oof_color: [0.94, 0.45, 0.48, 0.92],
        }
    }

    pub fn teammate_default() -> Self {
        Self {
            enabled: BoolFeature::new(false),
            only_visible: false,
            dormant: true,
            boxes: true,
            tracers: false,
            chams: false,
            chams_through_wall: true,
            sound_rings: false,
            oof_arrows: false,
            name_zone: Some(EspZone::Top),
            health_zone: None,
            weapon_zone: None,
            weapon_display: 0,
            weapon_color: [0.90, 0.94, 0.98, 0.95],
            flag_distance: None,
            flag_duck: None,
            flag_dormant: None,
            flag_hp_text: None,
            flag_visible: None,
            flag_bomb: None,
            box_visible: [0.49, 0.65, 0.85, 1.0],
            box_through_wall: [0.49, 0.65, 0.85, 0.55],
            name_color: [0.90, 0.94, 0.98, 1.0],
            health_color: [0.56, 0.83, 0.66, 1.0],
            flags_color: [0.80, 0.88, 0.98, 0.95],
            flag_distance_color: [0.80, 0.88, 0.98, 0.95],
            flag_duck_color: [0.80, 0.88, 0.98, 0.95],
            flag_dormant_color: [0.80, 0.88, 0.98, 0.95],
            flag_hp_text_color: [0.80, 0.88, 0.98, 0.95],
            flag_visible_color: [0.80, 0.88, 0.98, 0.95],
            flag_bomb_color: [0.96, 0.30, 0.34, 1.0],
            tracer_color: [0.49, 0.65, 0.85, 0.85],
            chams_visible: [0.49, 0.65, 0.85, 0.9],
            chams_through_wall_color: [0.49, 0.65, 0.85, 0.45],
            sound_ring_color: [0.38, 0.76, 0.98, 0.85],
            oof_color: [0.49, 0.65, 0.85, 0.90],
        }
    }
}

/// World dropped-item ESP settings.
#[derive(Debug, Clone, Copy)]
pub struct DropsConfig {
    pub enabled: BoolFeature,
    pub weapons: bool,
    pub grenades: bool,
    pub bomb: bool,
    pub defuse_kit: bool,
    pub items: bool,
    pub display_mode: usize,
    pub weapons_color: [f32; 4],
    pub grenades_color: [f32; 4],
    pub bomb_color: [f32; 4],
    pub defuse_kit_color: [f32; 4],
    pub items_color: [f32; 4],
}

impl Default for DropsConfig {
    fn default() -> Self {
        Self {
            enabled: BoolFeature::new(false),
            weapons: true,
            grenades: true,
            bomb: true,
            defuse_kit: true,
            items: false,
            display_mode: 0,
            weapons_color: [0.90, 0.86, 0.72, 1.0],
            grenades_color: [0.94, 0.62, 0.38, 1.0],
            bomb_color: [0.96, 0.30, 0.34, 1.0],
            defuse_kit_color: [0.45, 0.82, 0.95, 1.0],
            items_color: [0.68, 0.88, 0.68, 1.0],
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct EspConfig {
    pub enemy: EspGroupConfig,
    pub teammate: EspGroupConfig,
    pub drops: DropsConfig,
}

impl Default for EspConfig {
    fn default() -> Self {
        Self {
            enemy: EspGroupConfig::enemy_default(),
            teammate: EspGroupConfig::teammate_default(),
            drops: DropsConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MovementConfig {
    pub bhop: BoolFeature,
    pub double_duck: BoolFeature,
    pub fastrun: BoolFeature,
    pub airstrafer: BoolFeature,
    pub jumpbug: BoolFeature,
}

impl Default for MovementConfig {
    fn default() -> Self {
        Self {
            bhop: BoolFeature::new(false),
            double_duck: BoolFeature::new(false),
            fastrun: BoolFeature::new(false),
            airstrafer: BoolFeature::new(false),
            jumpbug: BoolFeature::new(false),
        }
    }
}

/// Fake Lag packet-choking modes.
pub const FAKELAG_MODES: &[&str] = &["Maximum", "Dynamic", "Jitter"];

#[derive(Debug, Clone, Copy)]
pub struct CombatConfig {
    pub no_recoil: BoolFeature,
    pub no_spread: BoolFeature,
    pub auto_pistol: BoolFeature,
    pub fakelag: BoolFeature,
    pub fakelag_mode: usize,
    pub fakelag_limit: NumberFeature,
    pub fakelag_chams: bool,
    pub fakelag_chams_color: [f32; 4],
    pub backtrack: BoolFeature,
    pub backtrack_ms: NumberFeature,
    pub backtrack_chams: bool,
    pub backtrack_chams_color: [f32; 4],
}

impl Default for CombatConfig {
    fn default() -> Self {
        Self {
            no_recoil: BoolFeature::new(false),
            no_spread: BoolFeature::new(false),
            auto_pistol: BoolFeature::new(false),
            fakelag: BoolFeature::new(false),
            fakelag_mode: 0,
            fakelag_limit: NumberFeature::new(6.0, 1.0, 14.0),
            fakelag_chams: false,
            fakelag_chams_color: [0.86, 0.62, 0.98, 0.45],
            backtrack: BoolFeature::new(false),
            backtrack_ms: NumberFeature::new(200.0, 10.0, 400.0),
            backtrack_chams: false,
            backtrack_chams_color: [0.68, 0.60, 0.96, 0.45],
        }
    }
}

/// Built-in CS 1.6 skybox presets `(display_label, sky_name)` where `""` keeps the map default.
pub const SKYBOX_PRESETS: &[(&str, &str)] = &[
    ("Default", ""),
    ("Night", "night"),
    ("Space", "space"),
    ("Nebula", "neb6"),
    ("Storm", "de_storm"),
    ("Doom", "doom1"),
    ("Dusk", "dusk"),
    ("Black", "black"),
    ("Snow", "snow"),
    ("Backalley", "backalley"),
];

/// Available 3D Player Trail rendering modes.
pub const TRAIL_STYLES: &[&str] = &["Glow Line", "Ribbon"];

#[derive(Debug, Clone, Copy)]
pub struct VisualsConfig {
    pub thirdperson: BoolFeature,
    pub thirdperson_dist: NumberFeature,
    pub no_flash: BoolFeature,
    pub no_scope: BoolFeature,
    pub trail: BoolFeature,
    pub trail_style: usize,
    pub trail_lifetime: NumberFeature,
    pub trail_width: NumberFeature,
    pub trail_rainbow: bool,
    pub trail_color: [f32; 4],
    pub viewmodel_offset: BoolFeature,
    pub viewmodel_x: NumberFeature,
    pub viewmodel_y: NumberFeature,
    pub viewmodel_z: NumberFeature,
    pub world_fog: BoolFeature,
    pub fog_color: [f32; 4],
    pub fog_start: NumberFeature,
    pub fog_end: NumberFeature,
    pub nightmode: BoolFeature,
    pub nightmode_color: [f32; 4],
    pub nightmode_brightness: NumberFeature,
    pub skybox: BoolFeature,
    pub skybox_preset: usize,
    pub hands_chams: BoolFeature,
    pub hands_chams_color: [f32; 4],
    pub bullet_tracers: BoolFeature,
    pub bullet_tracer_color: [f32; 4],
    pub bullet_tracer_lifetime: NumberFeature,
    pub grenade_pred: BoolFeature,
    pub grenade_pred_color: [f32; 4],
}

impl Default for VisualsConfig {
    fn default() -> Self {
        Self {
            thirdperson: BoolFeature::new(false),
            thirdperson_dist: NumberFeature::new(120.0, 30.0, 250.0),
            no_flash: BoolFeature::new(false),
            no_scope: BoolFeature::new(false),
            trail: BoolFeature::new(false),
            trail_style: 0,
            trail_lifetime: NumberFeature::new(1.5, 0.3, 5.0),
            trail_width: NumberFeature::new(2.5, 1.0, 6.0),
            trail_rainbow: false,
            trail_color: [0.81, 0.66, 0.89, 0.95],
            viewmodel_offset: BoolFeature::new(false),
            viewmodel_x: NumberFeature::new(0.0, -10.0, 10.0),
            viewmodel_y: NumberFeature::new(0.0, -10.0, 10.0),
            viewmodel_z: NumberFeature::new(0.0, -10.0, 10.0),
            world_fog: BoolFeature::new(false),
            fog_color: [0.16, 0.14, 0.24, 1.0],
            fog_start: NumberFeature::new(120.0, 0.0, 2000.0),
            fog_end: NumberFeature::new(1400.0, 100.0, 4000.0),
            nightmode: BoolFeature::new(false),
            nightmode_color: [0.22, 0.24, 0.36, 1.0],
            nightmode_brightness: NumberFeature::new(0.45, 0.10, 1.0),
            skybox: BoolFeature::new(false),
            skybox_preset: 1,
            hands_chams: BoolFeature::new(false),
            hands_chams_color: [0.81, 0.66, 0.89, 1.0],
            bullet_tracers: BoolFeature::new(false),
            bullet_tracer_color: [0.98, 0.78, 0.42, 0.95],
            bullet_tracer_lifetime: NumberFeature::new(1.5, 0.3, 5.0),
            grenade_pred: BoolFeature::new(false),
            grenade_pred_color: [0.56, 0.86, 0.72, 0.95],
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RcsConfig {
    pub enabled: BoolFeature,
    pub standalone: bool,
    pub pitch: NumberFeature,
    pub yaw: NumberFeature,
}

impl Default for RcsConfig {
    fn default() -> Self {
        Self {
            enabled: BoolFeature::new(false),
            standalone: true,
            pitch: NumberFeature::new(80.0, 0.0, 100.0),
            yaw: NumberFeature::new(80.0, 0.0, 100.0),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct WeaponAimProfile {
    pub override_global: bool,
    pub enabled: BoolFeature,
    pub silent: bool,
    pub backtrack: bool,
    pub head: bool,
    pub chest: bool,
    pub stomach: bool,
    pub legs: bool,
    pub wall_check: bool,
    pub smoke_check: bool,
    pub flash_check: bool,
    pub team_check: bool,
    pub fov: NumberFeature,
    pub speed: NumberFeature,
    pub rcs: RcsConfig,
}

impl Default for WeaponAimProfile {
    fn default() -> Self {
        Self {
            override_global: false,
            enabled: BoolFeature::new(false),
            silent: false,
            backtrack: false,
            head: true,
            chest: true,
            stomach: false,
            legs: false,
            wall_check: true,
            smoke_check: true,
            flash_check: true,
            team_check: true,
            fov: NumberFeature::new(30.0, 1.0, 180.0),
            speed: NumberFeature::new(30.0, 1.0, 100.0),
            rcs: RcsConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TriggerConfig {
    pub enabled: BoolFeature,
    pub head: bool,
    pub chest: bool,
    pub stomach: bool,
    pub legs: bool,
    pub wall_check: bool,
    pub smoke_check: bool,
    pub flash_check: bool,
    pub team_check: bool,
    pub only_scoped: bool,
    pub backtrack: bool,
    pub delay_ms: NumberFeature,
}

impl Default for TriggerConfig {
    fn default() -> Self {
        Self {
            enabled: BoolFeature::new(false),
            head: true,
            chest: true,
            stomach: false,
            legs: false,
            wall_check: true,
            smoke_check: true,
            flash_check: true,
            team_check: true,
            only_scoped: false,
            backtrack: false,
            delay_ms: NumberFeature::new(15.0, 0.0, 300.0),
        }
    }
}

#[derive(Debug, Clone)]
pub struct AimConfig {
    pub master: BoolFeature,
    pub profiles: Vec<WeaponAimProfile>,
}

impl AimConfig {
    #[inline]
    pub fn global(&self) -> &WeaponAimProfile {
        &self.profiles[WeaponSlot::Global.index()]
    }

    #[inline]
    pub fn global_mut(&mut self) -> &mut WeaponAimProfile {
        &mut self.profiles[WeaponSlot::Global.index()]
    }

    /// Returns the weapon-specific profile when `override_global` is enabled, otherwise `Global`.
    #[inline]
    pub fn active_profile(&self, weapon: Option<WeaponSlot>) -> &WeaponAimProfile {
        if let Some(slot) = weapon {
            let prof = &self.profiles[slot.index()];
            if slot != WeaponSlot::Global && prof.override_global {
                return prof;
            }
        }
        self.global()
    }
}

impl Default for AimConfig {
    fn default() -> Self {
        Self {
            master: BoolFeature::new(true),
            profiles: vec![WeaponAimProfile::default(); WeaponSlot::COUNT],
        }
    }
}

/// Anti-Aim pitch modes.
pub const AA_PITCH_MODES: &[&str] = &["Off", "Down", "Up", "Zero", "Jitter"];

/// Anti-Aim yaw modes (Left/Right are bindable manuals).
pub const AA_YAW_MODES: &[&str] = &["Off", "Backward", "Jitter", "Spin", "Sway"];

#[derive(Debug, Clone, Copy)]
pub struct WeaponRageProfile {
    pub override_global: bool,
    pub enabled: BoolFeature,
    pub silent: bool,
    pub auto_fire: bool,
    pub auto_wall: bool,
    pub auto_stop: bool,
    pub auto_scope: bool,
    pub dormant_aim: bool,
    pub team_check: bool,
    pub smoke_check: bool,
    pub flash_check: bool,
    pub head: bool,
    pub chest: bool,
    pub stomach: bool,
    pub legs: bool,
    pub multipoints: bool,
    pub point_scale: NumberFeature,
    pub fov: NumberFeature,
    pub hitchance: NumberFeature,
    pub min_damage: NumberFeature,
    pub min_damage_override: BoolFeature,
    pub min_damage_override_val: NumberFeature,
}

impl Default for WeaponRageProfile {
    fn default() -> Self {
        Self {
            override_global: false,
            enabled: BoolFeature::new(false),
            silent: true,
            auto_fire: true,
            auto_wall: true,
            auto_stop: true,
            auto_scope: true,
            dormant_aim: false,
            team_check: true,
            smoke_check: true,
            flash_check: true,
            head: true,
            chest: true,
            stomach: true,
            legs: false,
            multipoints: true,
            point_scale: NumberFeature::new(65.0, 10.0, 95.0),
            fov: NumberFeature::new(180.0, 1.0, 180.0),
            hitchance: NumberFeature::new(55.0, 0.0, 100.0),
            min_damage: NumberFeature::new(25.0, 1.0, 100.0),
            min_damage_override: BoolFeature::new(false),
            min_damage_override_val: NumberFeature::new(5.0, 1.0, 100.0),
        }
    }
}

impl WeaponRageProfile {
    #[inline]
    pub fn effective_min_damage(&self) -> f32 {
        if self.min_damage_override.value {
            self.min_damage_override_val.effective_value()
        } else {
            self.min_damage.effective_value()
        }
    }
}

#[derive(Debug, Clone)]
pub struct RageConfig {
    pub master: BoolFeature,
    pub profiles: Vec<WeaponRageProfile>,
}

impl RageConfig {
    #[inline]
    pub fn global(&self) -> &WeaponRageProfile {
        &self.profiles[WeaponSlot::Global.index()]
    }

    #[inline]
    pub fn global_mut(&mut self) -> &mut WeaponRageProfile {
        &mut self.profiles[WeaponSlot::Global.index()]
    }

    /// Returns the weapon-specific Ragebot profile when `override_global` is enabled, otherwise `Global`.
    #[inline]
    pub fn active_profile(&self, weapon: Option<WeaponSlot>) -> &WeaponRageProfile {
        if let Some(slot) = weapon {
            let prof = &self.profiles[slot.index()];
            if slot != WeaponSlot::Global && prof.override_global {
                return prof;
            }
        }
        self.global()
    }
}

impl Default for RageConfig {
    fn default() -> Self {
        Self {
            master: BoolFeature::new(false),
            profiles: vec![WeaponRageProfile::default(); WeaponSlot::COUNT],
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AntiAimConfig {
    pub enabled: BoolFeature,
    pub pitch_mode: usize,
    pub yaw_mode: usize,
    pub at_targets: bool,
    pub manual_left: BoolFeature,
    pub manual_right: BoolFeature,
    pub yaw_offset: NumberFeature,
    pub jitter_range: NumberFeature,
    pub spin_speed: NumberFeature,
}

impl Default for AntiAimConfig {
    fn default() -> Self {
        Self {
            enabled: BoolFeature::new(false),
            pitch_mode: 1, // Down
            yaw_mode: 1,   // Backward
            at_targets: true,
            manual_left: BoolFeature::new(false),
            manual_right: BoolFeature::new(false),
            yaw_offset: NumberFeature::new(0.0, -180.0, 180.0),
            jitter_range: NumberFeature::new(45.0, 0.0, 180.0),
            spin_speed: NumberFeature::new(12.0, 1.0, 40.0),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AnimFixerConfig {
    pub enabled: BoolFeature,
}

impl Default for AnimFixerConfig {
    fn default() -> Self {
        Self {
            enabled: BoolFeature::new(false),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    pub menu_open: bool,
    pub menu_pos: Option<[f32; 2]>,
    pub accent_rgb: u32,
    pub hud: HudConfig,
    pub esp: EspConfig,
    pub aim: AimConfig,
    pub trigger: TriggerConfig,
    pub rage: RageConfig,
    pub antiaim: AntiAimConfig,
    pub movement: MovementConfig,
    pub combat: CombatConfig,
    pub visuals: VisualsConfig,
    pub anim_fixer: AnimFixerConfig,
}

impl Config {
    pub fn new() -> Self {
        Self {
            menu_open: true,
            menu_pos: None,
            accent_rgb: DEFAULT_ACCENT_RGB,
            hud: HudConfig::default(),
            esp: EspConfig::default(),
            aim: AimConfig::default(),
            trigger: TriggerConfig::default(),
            rage: RageConfig::default(),
            antiaim: AntiAimConfig::default(),
            movement: MovementConfig::default(),
            combat: CombatConfig::default(),
            visuals: VisualsConfig::default(),
            anim_fixer: AnimFixerConfig::default(),
        }
    }

    /// Collects all features that have a bound key, keeping inactive binds visible for dimmed styling.
    pub fn collect_keybinds(&self) -> Vec<KeybindHudEntry> {
        fn push_bool(out: &mut Vec<KeybindHudEntry>, name: &'static str, f: &BoolFeature) {
            if let Some(b) = f.bind
                && let Some(key) = b.key
            {
                out.push(KeybindHudEntry {
                    name,
                    badge: format!("[{key:?}] {}", b.mode.label()),
                    active: f.value,
                });
            }
        }
        fn push_num(out: &mut Vec<KeybindHudEntry>, name: &'static str, f: &NumberFeature) {
            if let Some(b) = f.bind
                && let Some(key) = b.key
            {
                out.push(KeybindHudEntry {
                    name,
                    badge: format!("[{key:?}] {}", b.mode.label()),
                    active: b.active,
                });
            }
        }

        let mut out = Vec::new();
        let global_aim = self.aim.global();
        let global_rage = self.rage.global();
        push_bool(&mut out, "Legit Master", &self.aim.master);
        push_bool(&mut out, "Aimbot", &global_aim.enabled);
        push_num(&mut out, "Aimbot FOV", &global_aim.fov);
        push_num(&mut out, "Aimbot Speed", &global_aim.speed);
        push_bool(&mut out, "Recoil Control", &global_aim.rcs.enabled);
        push_bool(&mut out, "Triggerbot", &self.trigger.enabled);
        push_bool(&mut out, "Rage Master", &self.rage.master);
        push_bool(&mut out, "Ragebot", &global_rage.enabled);
        push_bool(
            &mut out,
            "Min Dmg Override",
            &global_rage.min_damage_override,
        );
        push_bool(&mut out, "Anti-Aim", &self.antiaim.enabled);
        push_bool(&mut out, "Manual Left", &self.antiaim.manual_left);
        push_bool(&mut out, "Manual Right", &self.antiaim.manual_right);
        push_bool(&mut out, "Enemy ESP", &self.esp.enemy.enabled);
        push_bool(&mut out, "Teammate ESP", &self.esp.teammate.enabled);
        push_bool(&mut out, "Drops ESP", &self.esp.drops.enabled);
        push_bool(&mut out, "Bunny Hop", &self.movement.bhop);
        push_bool(&mut out, "Double Duck", &self.movement.double_duck);
        push_bool(&mut out, "Fast Run", &self.movement.fastrun);
        push_bool(&mut out, "Air Strafer", &self.movement.airstrafer);
        push_bool(&mut out, "JumpBug", &self.movement.jumpbug);
        push_bool(&mut out, "No Recoil", &self.combat.no_recoil);
        push_bool(&mut out, "No Spread", &self.combat.no_spread);
        push_bool(&mut out, "Auto Pistol", &self.combat.auto_pistol);
        push_bool(&mut out, "Fake Lag", &self.combat.fakelag);
        push_bool(&mut out, "Backtrack", &self.combat.backtrack);
        push_bool(&mut out, "Thirdperson", &self.visuals.thirdperson);
        push_num(&mut out, "Thirdperson Dist", &self.visuals.thirdperson_dist);
        push_bool(&mut out, "No Flash", &self.visuals.no_flash);
        push_bool(&mut out, "No Scope", &self.visuals.no_scope);
        push_bool(&mut out, "Player Trail", &self.visuals.trail);
        push_bool(&mut out, "Viewmodel Offset", &self.visuals.viewmodel_offset);
        push_bool(&mut out, "World Fog", &self.visuals.world_fog);
        push_bool(&mut out, "Nightmode", &self.visuals.nightmode);
        push_bool(&mut out, "Skybox Changer", &self.visuals.skybox);
        push_bool(&mut out, "Hands Chams", &self.visuals.hands_chams);
        push_bool(&mut out, "Bullet Tracers", &self.visuals.bullet_tracers);
        push_bool(&mut out, "Grenade Pred", &self.visuals.grenade_pred);
        push_bool(&mut out, "Animation Fixer", &self.anim_fixer.enabled);
        push_bool(&mut out, "Watermark", &self.hud.watermark);
        push_bool(&mut out, "Keybinds", &self.hud.keybinds);
        push_bool(&mut out, "Spectators", &self.hud.spectators);
        push_bool(&mut out, "Bomb Timer", &self.hud.bomb_timer);
        out
    }

    /// Polls all feature keybinds against live ImGui key state (used while the menu is closed).
    pub fn poll_binds(&mut self, ui: &imgui::Ui) {
        self.hud.watermark.poll(ui);
        self.hud.keybinds.poll(ui);
        self.hud.spectators.poll(ui);
        self.hud.bomb_timer.poll(ui);
        self.esp.enemy.enabled.poll(ui);
        self.esp.teammate.enabled.poll(ui);
        self.esp.drops.enabled.poll(ui);
        self.movement.bhop.poll(ui);
        self.movement.double_duck.poll(ui);
        self.movement.fastrun.poll(ui);
        self.movement.airstrafer.poll(ui);
        self.movement.jumpbug.poll(ui);
        self.combat.no_recoil.poll(ui);
        self.combat.no_spread.poll(ui);
        self.combat.auto_pistol.poll(ui);
        self.combat.fakelag.poll(ui);
        self.combat.backtrack.poll(ui);
        self.visuals.thirdperson.poll(ui);
        self.visuals.thirdperson_dist.poll(ui);
        self.visuals.no_flash.poll(ui);
        self.visuals.no_scope.poll(ui);
        self.visuals.trail.poll(ui);
        self.visuals.viewmodel_offset.poll(ui);
        self.visuals.world_fog.poll(ui);
        self.visuals.nightmode.poll(ui);
        self.visuals.skybox.poll(ui);
        self.visuals.hands_chams.poll(ui);
        self.visuals.bullet_tracers.poll(ui);
        self.visuals.grenade_pred.poll(ui);
        self.anim_fixer.enabled.poll(ui);
        let prev_legit_master = self.aim.master.value;
        let prev_rage_master = self.rage.master.value;
        self.aim.master.poll(ui);
        self.rage.master.poll(ui);
        if self.rage.master.value && !prev_rage_master {
            self.aim.master.value = false;
        } else if self.aim.master.value && !prev_legit_master {
            self.rage.master.value = false;
        }

        self.trigger.enabled.poll(ui);
        self.trigger.delay_ms.poll(ui);
        for p in &mut self.rage.profiles {
            p.enabled.poll(ui);
            p.min_damage_override.poll(ui);
            p.hitchance.poll(ui);
            p.min_damage.poll(ui);
        }
        let prev_left = self.antiaim.manual_left.value;
        let prev_right = self.antiaim.manual_right.value;
        self.antiaim.enabled.poll(ui);
        self.antiaim.manual_left.poll(ui);
        self.antiaim.manual_right.poll(ui);
        if self.antiaim.manual_left.value && !prev_left {
            self.antiaim.manual_right.value = false;
        } else if self.antiaim.manual_right.value && !prev_right {
            self.antiaim.manual_left.value = false;
        }
        for p in &mut self.aim.profiles {
            p.enabled.poll(ui);
            p.fov.poll(ui);
            p.speed.poll(ui);
            p.rcs.enabled.poll(ui);
            p.rcs.pitch.poll(ui);
            p.rcs.yaw.poll(ui);
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self::new()
    }
}
