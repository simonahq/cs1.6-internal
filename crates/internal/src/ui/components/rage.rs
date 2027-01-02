//! Per-weapon Ragebot UI (`RageUi`) and conditionally visible Anti-Aim UI (`AntiAimUi`).

use imgui::{FontId, Ui};
use simona_ui::backend::settings::{BoolSetting, BoolStyle, ModeSetting, MultiBoolSetting};
use simona_ui::style::metrics::UiMetrics;
use simona_ui::style::ui_divider::Divider;
use simona_ui::wrapper::element::{Element, ElementId, Widget};
use simona_ui::wrapper::windows::header::DEFAULT_POPUP_WIDTH;
use simona_ui::wrapper::windows::settings_window::SettingsWindow;
use simona_ui::wrapper::windows::shell::spawn_at_cursor;

use super::{PlainSlider, bind_or_default};
use crate::config::config::{
    AA_PITCH_MODES, AA_YAW_MODES, AntiAimConfig, RageConfig, WeaponRageProfile,
};
use crate::sdk::weapons::WeaponSlot;
use crate::ui::registry::draw_more_button;

#[derive(Clone, Copy, PartialEq, Eq)]
enum RagePopupKind {
    Multipoints,
    MinDamage,
}

/// Per-weapon Ragebot controls with `...` popups for Multipoints (`Point Scale`) and Min Damage
/// (`Override` + `Override Value`).
pub struct RageUi {
    id_base: u64,
    weapon_selector: ModeSetting,
    last_selected: usize,
    override_global: BoolSetting,
    enabled: BoolSetting,
    options: MultiBoolSetting,
    hitboxes: MultiBoolSetting,
    multipoints: BoolSetting,
    point_scale: PlainSlider,
    divider: Divider,
    fov: PlainSlider,
    hitchance: PlainSlider,
    min_damage: PlainSlider,
    min_damage_override: BoolSetting,
    min_damage_override_val: PlainSlider,
    popup: Option<(RagePopupKind, SettingsWindow)>,
}

impl RageUi {
    pub fn new(id_base: u64, cfg: &RageConfig) -> Self {
        let weapon_opts = WeaponSlot::ALL
            .iter()
            .map(|w| w.display_name().to_owned())
            .collect();
        let p = cfg.global();
        Self {
            id_base,
            weapon_selector: ModeSetting::new(
                Element::new(ElementId(id_base), 0.0, 0.0, 0.0, 0.0),
                "Weapon",
                weapon_opts,
            ),
            last_selected: 0,
            override_global: BoolSetting::new(
                Element::new(ElementId(id_base + 1), 0.0, 0.0, 0.0, 0.0),
                "Override Global",
                false,
            )
            .with_style(BoolStyle::Toggle),
            enabled: BoolSetting::new(
                Element::new(ElementId(id_base + 2), 0.0, 0.0, 0.0, 0.0),
                "Enabled",
                p.enabled.value,
            )
            .with_style(BoolStyle::Toggle)
            .with_bind(bind_or_default(p.enabled.bind)),
            options: MultiBoolSetting::new(
                Element::new(ElementId(id_base + 3), 0.0, 0.0, 0.0, 0.0),
                "Options",
                vec![
                    ("Silent".into(), p.silent),
                    ("Auto Fire".into(), p.auto_fire),
                    ("Auto Wall".into(), p.auto_wall),
                    ("Auto Stop".into(), p.auto_stop),
                    ("Auto Scope".into(), p.auto_scope),
                    ("Dormant Aim".into(), p.dormant_aim),
                    ("Team Check".into(), p.team_check),
                    ("Smoke Check".into(), p.smoke_check),
                    ("Flash Check".into(), p.flash_check),
                ],
            ),
            hitboxes: MultiBoolSetting::new(
                Element::new(ElementId(id_base + 4), 0.0, 0.0, 0.0, 0.0),
                "Hitboxes",
                vec![
                    ("Head".into(), p.head),
                    ("Chest".into(), p.chest),
                    ("Stomach".into(), p.stomach),
                    ("Legs".into(), p.legs),
                ],
            ),
            multipoints: BoolSetting::new(
                Element::new(ElementId(id_base + 5), 0.0, 0.0, 0.0, 0.0),
                "Multipoints",
                p.multipoints,
            )
            .with_style(BoolStyle::Toggle),
            point_scale: PlainSlider::new(id_base + 6, "Point Scale", &p.point_scale),
            divider: Divider::new(Element::new(ElementId(id_base + 7), 0.0, 0.0, 0.0, 0.0)),
            fov: PlainSlider::new(id_base + 8, "FOV", &p.fov),
            hitchance: PlainSlider::new(id_base + 9, "Hitchance", &p.hitchance),
            min_damage: PlainSlider::new(id_base + 10, "Min Damage", &p.min_damage),
            min_damage_override: BoolSetting::new(
                Element::new(ElementId(id_base + 11), 0.0, 0.0, 0.0, 0.0),
                "Override",
                p.min_damage_override.value,
            )
            .with_style(BoolStyle::Toggle)
            .with_bind(bind_or_default(p.min_damage_override.bind)),
            min_damage_override_val: PlainSlider::new(
                id_base + 12,
                "Override Value",
                &p.min_damage_override_val,
            ),
            popup: None,
        }
    }

    pub fn has_open_popup(&self) -> bool {
        self.popup.is_some()
    }

    fn pull_profile(&mut self, p: &WeaponRageProfile) {
        self.override_global.value = p.override_global;
        self.enabled.value = p.enabled.value;
        self.enabled.bind = p.enabled.bind;
        for (item, v) in self.options.items.iter_mut().zip([
            p.silent,
            p.auto_fire,
            p.auto_wall,
            p.auto_stop,
            p.auto_scope,
            p.dormant_aim,
            p.team_check,
            p.smoke_check,
            p.flash_check,
        ]) {
            item.1 = v;
        }
        for (item, v) in self
            .hitboxes
            .items
            .iter_mut()
            .zip([p.head, p.chest, p.stomach, p.legs])
        {
            item.1 = v;
        }
        self.multipoints.value = p.multipoints;
        self.point_scale.pull(&p.point_scale);
        self.fov.pull(&p.fov);
        self.hitchance.pull(&p.hitchance);
        self.min_damage.pull(&p.min_damage);
        self.min_damage_override.value = p.min_damage_override.value;
        self.min_damage_override.bind = p.min_damage_override.bind;
        self.min_damage_override_val
            .pull(&p.min_damage_override_val);
    }

    fn push_profile(&self, p: &mut WeaponRageProfile, is_weapon: bool) {
        if is_weapon {
            p.override_global = self.override_global.value;
        }
        p.enabled.value = self.enabled.value;
        p.enabled.bind = self.enabled.bind;
        p.silent = self.options.items.first().map(|i| i.1).unwrap_or(true);
        p.auto_fire = self.options.items.get(1).map(|i| i.1).unwrap_or(true);
        p.auto_wall = self.options.items.get(2).map(|i| i.1).unwrap_or(true);
        p.auto_stop = self.options.items.get(3).map(|i| i.1).unwrap_or(true);
        p.auto_scope = self.options.items.get(4).map(|i| i.1).unwrap_or(true);
        p.dormant_aim = self.options.items.get(5).map(|i| i.1).unwrap_or(false);
        p.team_check = self.options.items.get(6).map(|i| i.1).unwrap_or(true);
        p.smoke_check = self.options.items.get(7).map(|i| i.1).unwrap_or(true);
        p.flash_check = self.options.items.get(8).map(|i| i.1).unwrap_or(true);
        p.head = self.hitboxes.items.first().map(|i| i.1).unwrap_or(false);
        p.chest = self.hitboxes.items.get(1).map(|i| i.1).unwrap_or(false);
        p.stomach = self.hitboxes.items.get(2).map(|i| i.1).unwrap_or(false);
        p.legs = self.hitboxes.items.get(3).map(|i| i.1).unwrap_or(false);
        p.multipoints = self.multipoints.value;
        p.min_damage_override.value = self.min_damage_override.value;
        p.min_damage_override.bind = self.min_damage_override.bind;
    }

    pub fn pull(&mut self, cfg: &RageConfig) {
        let idx = self.weapon_selector.selected.min(WeaponSlot::COUNT - 1);
        self.pull_profile(&cfg.profiles[idx]);
    }

    fn toggle_popup(&mut self, ui: &Ui, kind: RagePopupKind, title: &'static str, est_h: f32) {
        if self.popup.as_ref().is_some_and(|(k, _)| *k == kind) {
            self.popup = None;
        } else {
            let [x, y] = spawn_at_cursor(ui, DEFAULT_POPUP_WIDTH, est_h);
            let win_id = self.id_base
                + if kind == RagePopupKind::Multipoints {
                    20
                } else {
                    21
                };
            let win = SettingsWindow::new(
                Element::new(ElementId(win_id), x, y, DEFAULT_POPUP_WIDTH, 0.0),
                ElementId(1),
            )
            .with_title(title);
            self.popup = Some((kind, win));
        }
    }

    pub fn draw(&mut self, ui: &Ui, cfg: &mut RageConfig) {
        self.weapon_selector.draw(ui);
        let idx = self.weapon_selector.selected.min(WeaponSlot::COUNT - 1);
        if idx != self.last_selected {
            self.last_selected = idx;
            self.pull_profile(&cfg.profiles[idx]);
        }

        let is_weapon = idx != WeaponSlot::Global.index();
        if is_weapon {
            self.override_global.draw(ui);
            if !self.override_global.value {
                cfg.profiles[idx].override_global = false;
                self.popup = None;
                return;
            }
        }

        let prof = &mut cfg.profiles[idx];
        self.enabled.draw(ui);
        self.options.draw(ui);
        self.hitboxes.draw(ui);

        let m = UiMetrics::default();
        let pill_w = (m.toggle_height * m.scale) * m.toggle_aspect;
        let mp_start = ui.cursor_pos();
        self.multipoints.draw(ui);
        if draw_more_button(ui, self.id_base + 15, mp_start, pill_w) {
            self.toggle_popup(ui, RagePopupKind::Multipoints, "Multipoints", 110.0);
        }

        self.divider.draw(ui);
        self.fov.draw(ui, &mut prof.fov);
        self.hitchance.draw(ui, &mut prof.hitchance);

        let md_start = ui.cursor_pos();
        self.min_damage.draw(ui, &mut prof.min_damage);
        let val_str = format!("{:.1}", prof.min_damage.value);
        let val_w = ui.calc_text_size(&val_str)[0];
        if draw_more_button(
            ui,
            self.id_base + 16,
            md_start,
            120.0 * m.scale + val_w + m.padding(),
        ) {
            self.toggle_popup(ui, RagePopupKind::MinDamage, "Min Damage", 150.0);
        }

        self.push_profile(prof, is_weapon);
    }

    pub fn draw_popup(&mut self, ui: &Ui, title_font: Option<FontId>, cfg: &mut RageConfig) {
        let Some((kind, mut win)) = self.popup.take() else {
            return;
        };
        let idx = self.weapon_selector.selected.min(WeaponSlot::COUNT - 1);
        let prof = &mut cfg.profiles[idx];
        let keep_open = win.draw_window_with(ui, title_font, false, |ui| match kind {
            RagePopupKind::Multipoints => {
                self.point_scale.draw(ui, &mut prof.point_scale);
            }
            RagePopupKind::MinDamage => {
                self.min_damage_override.draw(ui);
                prof.min_damage_override.value = self.min_damage_override.value;
                prof.min_damage_override.bind = self.min_damage_override.bind;
                self.min_damage_override_val
                    .draw(ui, &mut prof.min_damage_override_val);
            }
        });
        if keep_open {
            self.popup = Some((kind, win));
        }
    }
}

/// Conditionally visible Anti-Aim controls (`Off / Backward / Jitter / Spin / Sway` + Manual L/R).
pub struct AntiAimUi {
    enabled: BoolSetting,
    pitch: ModeSetting,
    yaw: ModeSetting,
    at_targets: BoolSetting,
    divider_manuals: Divider,
    manual_left: BoolSetting,
    manual_right: BoolSetting,
    divider_tuning: Divider,
    yaw_offset: PlainSlider,
    jitter_range: PlainSlider,
    spin_speed: PlainSlider,
}

impl AntiAimUi {
    pub fn new(id_base: u64, cfg: &AntiAimConfig) -> Self {
        let mut pitch = ModeSetting::new(
            Element::new(ElementId(id_base + 1), 0.0, 0.0, 0.0, 0.0),
            "Pitch",
            AA_PITCH_MODES.iter().map(|&s| s.to_owned()).collect(),
        );
        pitch.selected = cfg.pitch_mode.min(AA_PITCH_MODES.len() - 1);

        let mut yaw = ModeSetting::new(
            Element::new(ElementId(id_base + 2), 0.0, 0.0, 0.0, 0.0),
            "Yaw",
            AA_YAW_MODES.iter().map(|&s| s.to_owned()).collect(),
        );
        yaw.selected = cfg.yaw_mode.min(AA_YAW_MODES.len() - 1);

        Self {
            enabled: BoolSetting::new(
                Element::new(ElementId(id_base), 0.0, 0.0, 0.0, 0.0),
                "Enabled",
                cfg.enabled.value,
            )
            .with_style(BoolStyle::Toggle)
            .with_bind(bind_or_default(cfg.enabled.bind)),
            pitch,
            yaw,
            at_targets: BoolSetting::new(
                Element::new(ElementId(id_base + 3), 0.0, 0.0, 0.0, 0.0),
                "At Targets",
                cfg.at_targets,
            )
            .with_style(BoolStyle::Toggle),
            divider_manuals: Divider::new(Element::new(ElementId(id_base + 4), 0.0, 0.0, 0.0, 0.0)),
            manual_left: BoolSetting::new(
                Element::new(ElementId(id_base + 5), 0.0, 0.0, 0.0, 0.0),
                "Manual Left",
                cfg.manual_left.value,
            )
            .with_style(BoolStyle::Toggle)
            .with_bind(bind_or_default(cfg.manual_left.bind)),
            manual_right: BoolSetting::new(
                Element::new(ElementId(id_base + 6), 0.0, 0.0, 0.0, 0.0),
                "Manual Right",
                cfg.manual_right.value,
            )
            .with_style(BoolStyle::Toggle)
            .with_bind(bind_or_default(cfg.manual_right.bind)),
            divider_tuning: Divider::new(Element::new(ElementId(id_base + 7), 0.0, 0.0, 0.0, 0.0)),
            yaw_offset: PlainSlider::new(id_base + 8, "Yaw Offset", &cfg.yaw_offset),
            jitter_range: PlainSlider::new(id_base + 9, "Range", &cfg.jitter_range),
            spin_speed: PlainSlider::new(id_base + 10, "Speed", &cfg.spin_speed),
        }
    }

    pub fn pull(&mut self, cfg: &AntiAimConfig) {
        self.enabled.value = cfg.enabled.value;
        self.enabled.bind = cfg.enabled.bind;
        self.pitch.selected = cfg.pitch_mode.min(AA_PITCH_MODES.len() - 1);
        self.yaw.selected = cfg.yaw_mode.min(AA_YAW_MODES.len() - 1);
        self.at_targets.value = cfg.at_targets;
        self.manual_left.value = cfg.manual_left.value;
        self.manual_left.bind = cfg.manual_left.bind;
        self.manual_right.value = cfg.manual_right.value;
        self.manual_right.bind = cfg.manual_right.bind;
        self.yaw_offset.pull(&cfg.yaw_offset);
        self.jitter_range.pull(&cfg.jitter_range);
        self.spin_speed.pull(&cfg.spin_speed);
    }

    pub fn draw(&mut self, ui: &Ui, cfg: &mut AntiAimConfig) {
        self.enabled.draw(ui);
        cfg.enabled.value = self.enabled.value;
        cfg.enabled.bind = self.enabled.bind;
        if !cfg.enabled.value {
            return;
        }

        self.pitch.draw(ui);
        self.yaw.draw(ui);
        cfg.pitch_mode = self.pitch.selected;
        cfg.yaw_mode = self.yaw.selected;

        if cfg.yaw_mode != 0 {
            self.at_targets.draw(ui);
            cfg.at_targets = self.at_targets.value;
        }

        self.divider_manuals.draw(ui);
        let prev_l = cfg.manual_left.value;
        let prev_r = cfg.manual_right.value;
        self.manual_left.draw(ui);
        self.manual_right.draw(ui);
        if self.manual_left.value && !prev_l {
            self.manual_right.value = false;
        } else if self.manual_right.value && !prev_r {
            self.manual_left.value = false;
        }
        cfg.manual_left.value = self.manual_left.value;
        cfg.manual_left.bind = self.manual_left.bind;
        cfg.manual_right.value = self.manual_right.value;
        cfg.manual_right.bind = self.manual_right.bind;

        let show_offset = matches!(cfg.yaw_mode, 1 | 2 | 4);
        let show_range = matches!(cfg.yaw_mode, 2 | 4);
        let show_speed = matches!(cfg.yaw_mode, 3 | 4);
        if show_offset || show_range || show_speed {
            self.divider_tuning.draw(ui);
            if show_offset {
                self.yaw_offset.draw(ui, &mut cfg.yaw_offset);
            }
            if show_range {
                self.jitter_range.draw(ui, &mut cfg.jitter_range);
            }
            if show_speed {
                self.spin_speed.draw(ui, &mut cfg.spin_speed);
            }
        }
    }
}
