//! Named configuration persistence (save / load / list / delete).

use std::fs;
use std::path::PathBuf;

use imgui::Key;
use simona_ui::backend::bind::{BindMode, BindState};

use crate::config::Config;
use crate::config::config::{
    DropsConfig, EspGroupConfig, NumberFeature, WeaponAimProfile, WeaponRageProfile,
};
use crate::sdk::weapons::WeaponSlot;

/// Sanitizes a user-provided config name to `[A-Za-z0-9_-]`, preventing path traversal.
pub fn sanitize_name(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 48 {
        return None;
    }
    let clean: String = trimmed
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if clean.is_empty() { None } else { Some(clean) }
}

/// Returns the per-user configuration directory via `system::platform`.
pub fn configs_dir() -> Option<PathBuf> {
    crate::system::platform::configs_dir()
}

fn config_path(name: &str) -> Option<PathBuf> {
    let clean = sanitize_name(name)?;
    Some(configs_dir()?.join(format!("{clean}.cfg")))
}

/// Lists all saved config names (sorted alphabetically, without `.cfg` extension).
pub fn list_configs() -> Vec<String> {
    let Some(dir) = configs_dir() else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()) == Some("cfg") {
                p.file_stem().and_then(|s| s.to_str()).map(|s| s.to_owned())
            } else {
                None
            }
        })
        .collect();
    names.sort();
    names
}

fn fmt_rgba(c: [f32; 4]) -> String {
    format!("{:.4},{:.4},{:.4},{:.4}", c[0], c[1], c[2], c[3])
}

fn push_bind(out: &mut String, key: &str, bind: Option<BindState>) {
    if let Some(b) = bind
        && let Some(k) = b.key
    {
        let mode = match b.mode {
            BindMode::Toggle => "toggle",
            BindMode::Hold => "hold",
        };
        out.push_str(&format!("{key}={k:?},{mode}\n"));
    }
}

fn push_number_bind(out: &mut String, prefix: &str, f: &NumberFeature) {
    push_bind(out, &format!("{prefix}.bind"), f.bind);
    if f.bind.and_then(|b| b.key).is_some() || (f.bind_target - f.value).abs() > 1e-4 {
        out.push_str(&format!("{prefix}.bind_target={:.3}\n", f.bind_target));
    }
}

fn parse_bind(val: &str) -> Option<BindState> {
    let (key_str, mode_str) = val.split_once(',')?;
    let key_str = key_str.trim();
    let key = Key::VARIANTS
        .iter()
        .copied()
        .find(|k| format!("{k:?}") == key_str)?;
    let mode = match mode_str.trim() {
        "hold" => BindMode::Hold,
        _ => BindMode::Toggle,
    };
    Some(BindState::new(Some(key), mode))
}

fn apply_bind(v: &str, out: &mut Option<BindState>) {
    if let Some(b) = parse_bind(v) {
        *out = Some(b);
    }
}

fn serialize_esp_group(prefix: &str, g: &EspGroupConfig) -> String {
    use crate::config::config::EspZone;
    let mut out = format!(
        "{prefix}.enabled={}\n\
         {prefix}.only_visible={}\n\
         {prefix}.dormant={}\n\
         {prefix}.boxes={}\n\
         {prefix}.tracers={}\n\
         {prefix}.chams={}\n\
         {prefix}.chams_through_wall={}\n\
         {prefix}.sound_rings={}\n\
         {prefix}.oof_arrows={}\n\
         {prefix}.name_zone={}\n\
         {prefix}.health_zone={}\n\
         {prefix}.weapon_zone={}\n\
         {prefix}.weapon_display={}\n\
         {prefix}.weapon_color={}\n\
         {prefix}.flag_distance={}\n\
         {prefix}.flag_duck={}\n\
         {prefix}.flag_dormant={}\n\
         {prefix}.flag_hp_text={}\n\
         {prefix}.flag_visible={}\n\
         {prefix}.flag_bomb={}\n\
         {prefix}.box_visible={}\n\
         {prefix}.box_through_wall={}\n\
         {prefix}.name_color={}\n\
         {prefix}.health_color={}\n\
         {prefix}.flags_color={}\n\
         {prefix}.flag_distance_color={}\n\
         {prefix}.flag_duck_color={}\n\
         {prefix}.flag_dormant_color={}\n\
         {prefix}.flag_hp_text_color={}\n\
         {prefix}.flag_visible_color={}\n\
         {prefix}.flag_bomb_color={}\n\
         {prefix}.tracer_color={}\n\
         {prefix}.chams_visible={}\n\
         {prefix}.chams_through_wall_color={}\n\
         {prefix}.sound_ring_color={}\n\
         {prefix}.oof_color={}\n",
        g.enabled.value,
        g.only_visible,
        g.dormant,
        g.boxes,
        g.tracers,
        g.chams,
        g.chams_through_wall,
        g.sound_rings,
        g.oof_arrows,
        EspZone::opt_str(g.name_zone),
        EspZone::opt_str(g.health_zone),
        EspZone::opt_str(g.weapon_zone),
        g.weapon_display,
        fmt_rgba(g.weapon_color),
        EspZone::opt_str(g.flag_distance),
        EspZone::opt_str(g.flag_duck),
        EspZone::opt_str(g.flag_dormant),
        EspZone::opt_str(g.flag_hp_text),
        EspZone::opt_str(g.flag_visible),
        EspZone::opt_str(g.flag_bomb),
        fmt_rgba(g.box_visible),
        fmt_rgba(g.box_through_wall),
        fmt_rgba(g.name_color),
        fmt_rgba(g.health_color),
        fmt_rgba(g.flags_color),
        fmt_rgba(g.flag_distance_color),
        fmt_rgba(g.flag_duck_color),
        fmt_rgba(g.flag_dormant_color),
        fmt_rgba(g.flag_hp_text_color),
        fmt_rgba(g.flag_visible_color),
        fmt_rgba(g.flag_bomb_color),
        fmt_rgba(g.tracer_color),
        fmt_rgba(g.chams_visible),
        fmt_rgba(g.chams_through_wall_color),
        fmt_rgba(g.sound_ring_color),
        fmt_rgba(g.oof_color),
    );
    push_bind(&mut out, &format!("{prefix}.enabled.bind"), g.enabled.bind);
    out
}

fn serialize_drops(g: &DropsConfig) -> String {
    let mut out = format!(
        "esp.drops.enabled={}\n\
         esp.drops.weapons={}\n\
         esp.drops.grenades={}\n\
         esp.drops.bomb={}\n\
         esp.drops.defuse_kit={}\n\
         esp.drops.items={}\n\
         esp.drops.display_mode={}\n\
         esp.drops.weapons_color={}\n\
         esp.drops.grenades_color={}\n\
         esp.drops.bomb_color={}\n\
         esp.drops.defuse_kit_color={}\n\
         esp.drops.items_color={}\n",
        g.enabled.value,
        g.weapons,
        g.grenades,
        g.bomb,
        g.defuse_kit,
        g.items,
        g.display_mode,
        fmt_rgba(g.weapons_color),
        fmt_rgba(g.grenades_color),
        fmt_rgba(g.bomb_color),
        fmt_rgba(g.defuse_kit_color),
        fmt_rgba(g.items_color),
    );
    push_bind(&mut out, "esp.drops.enabled.bind", g.enabled.bind);
    out
}

fn serialize_aim_profile(prefix: &str, p: &WeaponAimProfile, include_override: bool) -> String {
    let mut out = String::new();
    if include_override {
        out.push_str(&format!("{prefix}.override_global={}\n", p.override_global));
    }
    out.push_str(&format!(
        "{prefix}.enabled={}\n\
         {prefix}.silent={}\n\
         {prefix}.backtrack={}\n\
         {prefix}.head={}\n\
         {prefix}.chest={}\n\
         {prefix}.stomach={}\n\
         {prefix}.legs={}\n\
         {prefix}.wall_check={}\n\
         {prefix}.smoke_check={}\n\
         {prefix}.flash_check={}\n\
         {prefix}.team_check={}\n\
         {prefix}.fov={:.3}\n\
         {prefix}.speed={:.3}\n\
         {prefix}.rcs.enabled={}\n\
         {prefix}.rcs.standalone={}\n\
         {prefix}.rcs.pitch={:.3}\n\
         {prefix}.rcs.yaw={:.3}\n",
        p.enabled.value,
        p.silent,
        p.backtrack,
        p.head,
        p.chest,
        p.stomach,
        p.legs,
        p.wall_check,
        p.smoke_check,
        p.flash_check,
        p.team_check,
        p.fov.value,
        p.speed.value,
        p.rcs.enabled.value,
        p.rcs.standalone,
        p.rcs.pitch.value,
        p.rcs.yaw.value,
    ));
    push_bind(&mut out, &format!("{prefix}.enabled.bind"), p.enabled.bind);
    push_number_bind(&mut out, &format!("{prefix}.fov"), &p.fov);
    push_number_bind(&mut out, &format!("{prefix}.speed"), &p.speed);
    push_bind(
        &mut out,
        &format!("{prefix}.rcs.enabled.bind"),
        p.rcs.enabled.bind,
    );
    push_number_bind(&mut out, &format!("{prefix}.rcs.pitch"), &p.rcs.pitch);
    push_number_bind(&mut out, &format!("{prefix}.rcs.yaw"), &p.rcs.yaw);
    out
}

fn serialize_rage_profile(prefix: &str, p: &WeaponRageProfile, include_override: bool) -> String {
    let mut out = String::new();
    if include_override {
        out.push_str(&format!("{prefix}.override_global={}\n", p.override_global));
    }
    out.push_str(&format!(
        "{prefix}.enabled={}\n\
         {prefix}.silent={}\n\
         {prefix}.auto_fire={}\n\
         {prefix}.auto_wall={}\n\
         {prefix}.auto_stop={}\n\
         {prefix}.auto_scope={}\n\
         {prefix}.dormant_aim={}\n\
         {prefix}.team_check={}\n\
         {prefix}.smoke_check={}\n\
         {prefix}.flash_check={}\n\
         {prefix}.head={}\n\
         {prefix}.chest={}\n\
         {prefix}.stomach={}\n\
         {prefix}.legs={}\n\
         {prefix}.multipoints={}\n\
         {prefix}.point_scale={:.1}\n\
         {prefix}.fov={:.1}\n\
         {prefix}.hitchance={:.1}\n\
         {prefix}.min_damage={:.1}\n\
         {prefix}.min_damage_override={}\n\
         {prefix}.min_damage_override_val={:.1}\n",
        p.enabled.value,
        p.silent,
        p.auto_fire,
        p.auto_wall,
        p.auto_stop,
        p.auto_scope,
        p.dormant_aim,
        p.team_check,
        p.smoke_check,
        p.flash_check,
        p.head,
        p.chest,
        p.stomach,
        p.legs,
        p.multipoints,
        p.point_scale.value,
        p.fov.value,
        p.hitchance.value,
        p.min_damage.value,
        p.min_damage_override.value,
        p.min_damage_override_val.value,
    ));
    push_bind(&mut out, &format!("{prefix}.enabled.bind"), p.enabled.bind);
    push_bind(
        &mut out,
        &format!("{prefix}.min_damage_override.bind"),
        p.min_damage_override.bind,
    );
    out
}

fn push_pos(out: &mut String, key: &str, pos: Option<[f32; 2]>) {
    if let Some([x, y]) = pos {
        out.push_str(&format!("{key}={x:.1},{y:.1}\n"));
    }
}

fn parse_pos(v: &str) -> Option<[f32; 2]> {
    let mut parts = v.split(',');
    let x = parts.next()?.trim().parse::<f32>().ok()?;
    let y = parts.next()?.trim().parse::<f32>().ok()?;
    (x.is_finite() && y.is_finite()).then_some([x, y])
}

pub fn serialize(cfg: &Config) -> String {
    let mut out = format!(
        "accent_rgb={:06X}\n\
         hud.watermark={}\n\
         hud.keybinds={}\n\
         hud.spectators={}\n\
         hud.bomb_timer={}\n\
         movement.bhop={}\n\
         movement.double_duck={}\n\
         movement.fastrun={}\n\
         movement.airstrafer={}\n\
         movement.jumpbug={}\n\
         combat.no_recoil={}\n\
         combat.no_spread={}\n\
         combat.auto_pistol={}\n\
         combat.fakelag={}\n\
         combat.fakelag_mode={}\n\
         combat.fakelag_limit={:.0}\n\
         combat.fakelag_chams={}\n\
         combat.fakelag_chams_color={}\n\
         combat.backtrack={}\n\
         combat.backtrack_ms={:.0}\n\
         combat.backtrack_chams={}\n\
         combat.backtrack_chams_color={}\n\
         visuals.thirdperson={}\n\
         visuals.thirdperson_dist={:.3}\n\
         visuals.no_flash={}\n\
         visuals.no_scope={}\n\
         visuals.trail={}\n\
         visuals.trail_style={}\n\
         visuals.trail_lifetime={:.2}\n\
         visuals.trail_width={:.2}\n\
         visuals.trail_rainbow={}\n\
         visuals.trail_color={}\n\
         visuals.viewmodel_offset={}\n\
         visuals.viewmodel_x={:.2}\n\
         visuals.viewmodel_y={:.2}\n\
         visuals.viewmodel_z={:.2}\n\
         visuals.world_fog={}\n\
         visuals.fog_color={}\n\
         visuals.fog_start={:.1}\n\
         visuals.fog_end={:.1}\n\
         visuals.nightmode={}\n\
         visuals.nightmode_color={}\n\
         visuals.nightmode_brightness={:.2}\n\
         visuals.skybox={}\n\
         visuals.skybox_preset={}\n\
         visuals.hands_chams={}\n\
         visuals.hands_chams_color={}\n\
         visuals.bullet_tracers={}\n\
         visuals.bullet_tracer_color={}\n\
         visuals.bullet_tracer_lifetime={:.2}\n\
         visuals.grenade_pred={}\n\
         visuals.grenade_pred_color={}\n",
        cfg.accent_rgb & 0x00FF_FFFF,
        cfg.hud.watermark.value,
        cfg.hud.keybinds.value,
        cfg.hud.spectators.value,
        cfg.hud.bomb_timer.value,
        cfg.movement.bhop.value,
        cfg.movement.double_duck.value,
        cfg.movement.fastrun.value,
        cfg.movement.airstrafer.value,
        cfg.movement.jumpbug.value,
        cfg.combat.no_recoil.value,
        cfg.combat.no_spread.value,
        cfg.combat.auto_pistol.value,
        cfg.combat.fakelag.value,
        cfg.combat.fakelag_mode,
        cfg.combat.fakelag_limit.value,
        cfg.combat.fakelag_chams,
        fmt_rgba(cfg.combat.fakelag_chams_color),
        cfg.combat.backtrack.value,
        cfg.combat.backtrack_ms.value,
        cfg.combat.backtrack_chams,
        fmt_rgba(cfg.combat.backtrack_chams_color),
        cfg.visuals.thirdperson.value,
        cfg.visuals.thirdperson_dist.value,
        cfg.visuals.no_flash.value,
        cfg.visuals.no_scope.value,
        cfg.visuals.trail.value,
        cfg.visuals.trail_style,
        cfg.visuals.trail_lifetime.value,
        cfg.visuals.trail_width.value,
        cfg.visuals.trail_rainbow,
        fmt_rgba(cfg.visuals.trail_color),
        cfg.visuals.viewmodel_offset.value,
        cfg.visuals.viewmodel_x.value,
        cfg.visuals.viewmodel_y.value,
        cfg.visuals.viewmodel_z.value,
        cfg.visuals.world_fog.value,
        fmt_rgba(cfg.visuals.fog_color),
        cfg.visuals.fog_start.value,
        cfg.visuals.fog_end.value,
        cfg.visuals.nightmode.value,
        fmt_rgba(cfg.visuals.nightmode_color),
        cfg.visuals.nightmode_brightness.value,
        cfg.visuals.skybox.value,
        cfg.visuals.skybox_preset,
        cfg.visuals.hands_chams.value,
        fmt_rgba(cfg.visuals.hands_chams_color),
        cfg.visuals.bullet_tracers.value,
        fmt_rgba(cfg.visuals.bullet_tracer_color),
        cfg.visuals.bullet_tracer_lifetime.value,
        cfg.visuals.grenade_pred.value,
        fmt_rgba(cfg.visuals.grenade_pred_color),
    );
    push_pos(&mut out, "menu_pos", cfg.menu_pos);
    push_pos(&mut out, "hud.watermark_pos", cfg.hud.watermark_pos);
    push_pos(&mut out, "hud.keybinds_pos", cfg.hud.keybinds_pos);
    push_pos(&mut out, "hud.spectators_pos", cfg.hud.spectators_pos);
    push_pos(&mut out, "hud.bomb_timer_pos", cfg.hud.bomb_timer_pos);
    push_bind(&mut out, "hud.watermark.bind", cfg.hud.watermark.bind);
    push_bind(&mut out, "hud.keybinds.bind", cfg.hud.keybinds.bind);
    push_bind(&mut out, "hud.spectators.bind", cfg.hud.spectators.bind);
    push_bind(&mut out, "hud.bomb_timer.bind", cfg.hud.bomb_timer.bind);
    push_bind(&mut out, "movement.bhop.bind", cfg.movement.bhop.bind);
    push_bind(
        &mut out,
        "movement.double_duck.bind",
        cfg.movement.double_duck.bind,
    );
    push_bind(&mut out, "movement.fastrun.bind", cfg.movement.fastrun.bind);
    push_bind(
        &mut out,
        "movement.airstrafer.bind",
        cfg.movement.airstrafer.bind,
    );
    push_bind(&mut out, "movement.jumpbug.bind", cfg.movement.jumpbug.bind);
    push_bind(&mut out, "combat.no_recoil.bind", cfg.combat.no_recoil.bind);
    push_bind(&mut out, "combat.no_spread.bind", cfg.combat.no_spread.bind);
    push_bind(
        &mut out,
        "combat.auto_pistol.bind",
        cfg.combat.auto_pistol.bind,
    );
    push_bind(&mut out, "combat.fakelag.bind", cfg.combat.fakelag.bind);
    push_bind(&mut out, "combat.backtrack.bind", cfg.combat.backtrack.bind);
    push_bind(
        &mut out,
        "visuals.thirdperson.bind",
        cfg.visuals.thirdperson.bind,
    );
    push_number_bind(
        &mut out,
        "visuals.thirdperson_dist",
        &cfg.visuals.thirdperson_dist,
    );
    push_bind(&mut out, "visuals.no_flash.bind", cfg.visuals.no_flash.bind);
    push_bind(&mut out, "visuals.no_scope.bind", cfg.visuals.no_scope.bind);
    push_bind(&mut out, "visuals.trail.bind", cfg.visuals.trail.bind);
    push_bind(
        &mut out,
        "visuals.viewmodel_offset.bind",
        cfg.visuals.viewmodel_offset.bind,
    );
    push_bind(
        &mut out,
        "visuals.world_fog.bind",
        cfg.visuals.world_fog.bind,
    );
    push_bind(
        &mut out,
        "visuals.nightmode.bind",
        cfg.visuals.nightmode.bind,
    );
    push_bind(&mut out, "visuals.skybox.bind", cfg.visuals.skybox.bind);
    push_bind(
        &mut out,
        "visuals.hands_chams.bind",
        cfg.visuals.hands_chams.bind,
    );
    push_bind(
        &mut out,
        "visuals.bullet_tracers.bind",
        cfg.visuals.bullet_tracers.bind,
    );
    push_bind(
        &mut out,
        "visuals.grenade_pred.bind",
        cfg.visuals.grenade_pred.bind,
    );
    out.push_str(&format!("aim.master={}\n", cfg.aim.master.value));
    push_bind(&mut out, "aim.master.bind", cfg.aim.master.bind);
    out.push_str(&serialize_aim_profile(
        "aim.global",
        cfg.aim.global(),
        false,
    ));
    for slot in WeaponSlot::ALL.into_iter().skip(1) {
        let prof = &cfg.aim.profiles[slot.index()];
        if prof.override_global {
            let prefix = format!("aim.{}", slot.key());
            out.push_str(&serialize_aim_profile(&prefix, prof, true));
        }
    }
    out.push_str(&serialize_esp_group("esp.enemy", &cfg.esp.enemy));
    out.push_str(&serialize_esp_group("esp.teammate", &cfg.esp.teammate));
    out.push_str(&serialize_drops(&cfg.esp.drops));
    out.push_str(&format!(
        "anim_fixer.enabled={}\n\
         trigger.enabled={}\n\
         trigger.head={}\n\
         trigger.chest={}\n\
         trigger.stomach={}\n\
         trigger.legs={}\n\
         trigger.wall_check={}\n\
         trigger.smoke_check={}\n\
         trigger.flash_check={}\n\
         trigger.team_check={}\n\
         trigger.only_scoped={}\n\
         trigger.backtrack={}\n\
         trigger.delay_ms={:.1}\n",
        cfg.anim_fixer.enabled.value,
        cfg.trigger.enabled.value,
        cfg.trigger.head,
        cfg.trigger.chest,
        cfg.trigger.stomach,
        cfg.trigger.legs,
        cfg.trigger.wall_check,
        cfg.trigger.smoke_check,
        cfg.trigger.flash_check,
        cfg.trigger.team_check,
        cfg.trigger.only_scoped,
        cfg.trigger.backtrack,
        cfg.trigger.delay_ms.value,
    ));
    push_bind(&mut out, "trigger.enabled.bind", cfg.trigger.enabled.bind);
    push_number_bind(&mut out, "trigger.delay_ms", &cfg.trigger.delay_ms);
    out.push_str(&format!("rage.master={}\n", cfg.rage.master.value));
    push_bind(&mut out, "rage.master.bind", cfg.rage.master.bind);
    out.push_str(&serialize_rage_profile(
        "rage.global",
        cfg.rage.global(),
        false,
    ));
    for slot in WeaponSlot::ALL.into_iter().skip(1) {
        let prof = &cfg.rage.profiles[slot.index()];
        if prof.override_global {
            let prefix = format!("rage.{}", slot.key());
            out.push_str(&serialize_rage_profile(&prefix, prof, true));
        }
    }
    out.push_str(&format!(
        "antiaim.enabled={}\n\
         antiaim.pitch_mode={}\n\
         antiaim.yaw_mode={}\n\
         antiaim.at_targets={}\n\
         antiaim.manual_left={}\n\
         antiaim.manual_right={}\n\
         antiaim.yaw_offset={:.1}\n\
         antiaim.jitter_range={:.1}\n\
         antiaim.spin_speed={:.1}\n",
        cfg.antiaim.enabled.value,
        cfg.antiaim.pitch_mode,
        cfg.antiaim.yaw_mode,
        cfg.antiaim.at_targets,
        cfg.antiaim.manual_left.value,
        cfg.antiaim.manual_right.value,
        cfg.antiaim.yaw_offset.value,
        cfg.antiaim.jitter_range.value,
        cfg.antiaim.spin_speed.value,
    ));
    push_bind(&mut out, "antiaim.enabled.bind", cfg.antiaim.enabled.bind);
    push_bind(
        &mut out,
        "antiaim.manual_left.bind",
        cfg.antiaim.manual_left.bind,
    );
    push_bind(
        &mut out,
        "antiaim.manual_right.bind",
        cfg.antiaim.manual_right.bind,
    );
    push_bind(
        &mut out,
        "anim_fixer.enabled.bind",
        cfg.anim_fixer.enabled.bind,
    );
    out
}

fn parse_rgba(val: &str) -> Option<[f32; 4]> {
    let mut parts = val.split(',');
    let r = parts.next()?.trim().parse::<f32>().ok()?.clamp(0.0, 1.0);
    let g = parts.next()?.trim().parse::<f32>().ok()?.clamp(0.0, 1.0);
    let b = parts.next()?.trim().parse::<f32>().ok()?.clamp(0.0, 1.0);
    let a = parts.next()?.trim().parse::<f32>().ok()?.clamp(0.0, 1.0);
    Some([r, g, b, a])
}

fn apply_esp_group_kv(field: &str, v: &str, g: &mut EspGroupConfig) {
    match field {
        "enabled" => {
            if let Ok(b) = v.parse::<bool>() {
                g.enabled.value = b;
            }
        }
        "enabled.bind" => apply_bind(v, &mut g.enabled.bind),
        "only_visible" => set_bool(v, &mut g.only_visible),
        "dormant" => set_bool(v, &mut g.dormant),
        "boxes" => set_bool(v, &mut g.boxes),
        "tracers" => set_bool(v, &mut g.tracers),
        "chams" => set_bool(v, &mut g.chams),
        "chams_through_wall" => set_bool(v, &mut g.chams_through_wall),
        "sound_rings" => set_bool(v, &mut g.sound_rings),
        "oof_arrows" => set_bool(v, &mut g.oof_arrows),
        "oof_color" => {
            if let Some(rgba) = parse_rgba(v) {
                g.oof_color = rgba;
            }
        }
        "chams_visible" => {
            if let Some(rgba) = parse_rgba(v) {
                g.chams_visible = rgba;
            }
        }
        "chams_through_wall_color" => {
            if let Some(rgba) = parse_rgba(v) {
                g.chams_through_wall_color = rgba;
            }
        }
        "sound_ring_color" => {
            if let Some(rgba) = parse_rgba(v) {
                g.sound_ring_color = rgba;
            }
        }
        "box_color" | "box_visible" => {
            if let Some(rgba) = parse_rgba(v) {
                g.box_visible = rgba;
            }
        }
        "box_through_wall" => {
            if let Some(rgba) = parse_rgba(v) {
                g.box_through_wall = rgba;
            }
        }
        "name_color" => {
            if let Some(rgba) = parse_rgba(v) {
                g.name_color = rgba;
            }
        }
        "health_color" => {
            if let Some(rgba) = parse_rgba(v) {
                g.health_color = rgba;
            }
        }
        "flags_color" => {
            if let Some(rgba) = parse_rgba(v) {
                g.flags_color = rgba;
            }
        }
        "name_zone" => g.name_zone = crate::config::config::EspZone::parse(v),
        "health_zone" => g.health_zone = crate::config::config::EspZone::parse(v),
        "weapon_zone" => g.weapon_zone = crate::config::config::EspZone::parse(v),
        "weapon_display" => {
            if let Ok(m) = v.parse::<usize>() {
                g.weapon_display = m.min(crate::config::config::ESP_DISPLAY_MODES.len() - 1);
            }
        }
        "weapon_color" => {
            if let Some(rgba) = parse_rgba(v) {
                g.weapon_color = rgba;
            }
        }
        "flag_distance" => g.flag_distance = crate::config::config::EspZone::parse(v),
        "flag_duck" => g.flag_duck = crate::config::config::EspZone::parse(v),
        "flag_dormant" => g.flag_dormant = crate::config::config::EspZone::parse(v),
        "flag_hp_text" => g.flag_hp_text = crate::config::config::EspZone::parse(v),
        "flag_visible" => g.flag_visible = crate::config::config::EspZone::parse(v),
        "flag_bomb" => g.flag_bomb = crate::config::config::EspZone::parse(v),
        "flag_distance_color" => {
            if let Some(rgba) = parse_rgba(v) {
                g.flag_distance_color = rgba;
            }
        }
        "flag_duck_color" => {
            if let Some(rgba) = parse_rgba(v) {
                g.flag_duck_color = rgba;
            }
        }
        "flag_dormant_color" => {
            if let Some(rgba) = parse_rgba(v) {
                g.flag_dormant_color = rgba;
            }
        }
        "flag_hp_text_color" => {
            if let Some(rgba) = parse_rgba(v) {
                g.flag_hp_text_color = rgba;
            }
        }
        "flag_visible_color" => {
            if let Some(rgba) = parse_rgba(v) {
                g.flag_visible_color = rgba;
            }
        }
        "flag_bomb_color" => {
            if let Some(rgba) = parse_rgba(v) {
                g.flag_bomb_color = rgba;
            }
        }
        "tracer_color" => {
            if let Some(rgba) = parse_rgba(v) {
                g.tracer_color = rgba;
            }
        }
        _ => {}
    }
}

fn set_bool(v: &str, out: &mut bool) {
    if let Ok(b) = v.parse::<bool>() {
        *out = b;
    }
}

fn apply_drops_kv(field: &str, v: &str, g: &mut DropsConfig) {
    match field {
        "enabled" => set_bool(v, &mut g.enabled.value),
        "enabled.bind" => apply_bind(v, &mut g.enabled.bind),
        "weapons" => set_bool(v, &mut g.weapons),
        "grenades" => set_bool(v, &mut g.grenades),
        "bomb" => set_bool(v, &mut g.bomb),
        "defuse_kit" => set_bool(v, &mut g.defuse_kit),
        "items" => set_bool(v, &mut g.items),
        "display_mode" => {
            if let Ok(m) = v.parse::<usize>() {
                g.display_mode = m.min(crate::config::config::ESP_DISPLAY_MODES.len() - 1);
            }
        }
        "weapons_color" => {
            if let Some(rgba) = parse_rgba(v) {
                g.weapons_color = rgba;
            }
        }
        "grenades_color" => {
            if let Some(rgba) = parse_rgba(v) {
                g.grenades_color = rgba;
            }
        }
        "bomb_color" => {
            if let Some(rgba) = parse_rgba(v) {
                g.bomb_color = rgba;
            }
        }
        "defuse_kit_color" => {
            if let Some(rgba) = parse_rgba(v) {
                g.defuse_kit_color = rgba;
            }
        }
        "items_color" => {
            if let Some(rgba) = parse_rgba(v) {
                g.items_color = rgba;
            }
        }
        _ => {}
    }
}

fn apply_aim_profile_kv(field: &str, v: &str, p: &mut WeaponAimProfile) {
    match field {
        "override_global" => set_bool(v, &mut p.override_global),
        "enabled" => set_bool(v, &mut p.enabled.value),
        "enabled.bind" => apply_bind(v, &mut p.enabled.bind),
        "silent" => set_bool(v, &mut p.silent),
        "backtrack" => set_bool(v, &mut p.backtrack),
        "head" => set_bool(v, &mut p.head),
        "chest" => set_bool(v, &mut p.chest),
        "stomach" => set_bool(v, &mut p.stomach),
        "legs" => set_bool(v, &mut p.legs),
        "wall_check" => set_bool(v, &mut p.wall_check),
        "smoke_check" => set_bool(v, &mut p.smoke_check),
        "flash_check" => set_bool(v, &mut p.flash_check),
        "team_check" => set_bool(v, &mut p.team_check),
        "fov" => {
            if let Ok(n) = v.parse::<f32>() {
                p.fov.set(n);
            }
        }
        "fov.bind" => apply_bind(v, &mut p.fov.bind),
        "fov.bind_target" => {
            if let Ok(n) = v.parse::<f32>() {
                p.fov.set_bind_target(n);
            }
        }
        "speed" => {
            if let Ok(n) = v.parse::<f32>() {
                p.speed.set(n);
            }
        }
        "speed.bind" => apply_bind(v, &mut p.speed.bind),
        "speed.bind_target" => {
            if let Ok(n) = v.parse::<f32>() {
                p.speed.set_bind_target(n);
            }
        }
        "rcs.enabled" => set_bool(v, &mut p.rcs.enabled.value),
        "rcs.enabled.bind" => apply_bind(v, &mut p.rcs.enabled.bind),
        "rcs.standalone" => set_bool(v, &mut p.rcs.standalone),
        "rcs.pitch" => {
            if let Ok(n) = v.parse::<f32>() {
                p.rcs.pitch.set(n);
            }
        }
        "rcs.pitch.bind" => apply_bind(v, &mut p.rcs.pitch.bind),
        "rcs.pitch.bind_target" => {
            if let Ok(n) = v.parse::<f32>() {
                p.rcs.pitch.set_bind_target(n);
            }
        }
        "rcs.yaw" => {
            if let Ok(n) = v.parse::<f32>() {
                p.rcs.yaw.set(n);
            }
        }
        "rcs.yaw.bind" => apply_bind(v, &mut p.rcs.yaw.bind),
        "rcs.yaw.bind_target" => {
            if let Ok(n) = v.parse::<f32>() {
                p.rcs.yaw.set_bind_target(n);
            }
        }
        _ => {}
    }
}

fn apply_rage_profile_kv(field: &str, v: &str, p: &mut WeaponRageProfile) {
    match field {
        "override_global" => set_bool(v, &mut p.override_global),
        "enabled" => set_bool(v, &mut p.enabled.value),
        "enabled.bind" => apply_bind(v, &mut p.enabled.bind),
        "silent" => set_bool(v, &mut p.silent),
        "auto_fire" => set_bool(v, &mut p.auto_fire),
        "auto_wall" => set_bool(v, &mut p.auto_wall),
        "auto_stop" => set_bool(v, &mut p.auto_stop),
        "auto_scope" => set_bool(v, &mut p.auto_scope),
        "dormant_aim" => set_bool(v, &mut p.dormant_aim),
        "team_check" => set_bool(v, &mut p.team_check),
        "smoke_check" => set_bool(v, &mut p.smoke_check),
        "flash_check" => set_bool(v, &mut p.flash_check),
        "head" => set_bool(v, &mut p.head),
        "chest" => set_bool(v, &mut p.chest),
        "stomach" => set_bool(v, &mut p.stomach),
        "legs" => set_bool(v, &mut p.legs),
        "multipoints" => set_bool(v, &mut p.multipoints),
        "point_scale" => {
            if let Ok(n) = v.parse::<f32>() {
                p.point_scale.set(n);
            }
        }
        "fov" => {
            if let Ok(n) = v.parse::<f32>() {
                p.fov.set(n);
            }
        }
        "hitchance" => {
            if let Ok(n) = v.parse::<f32>() {
                p.hitchance.set(n);
            }
        }
        "min_damage" => {
            if let Ok(n) = v.parse::<f32>() {
                p.min_damage.set(n);
            }
        }
        "min_damage_override" => set_bool(v, &mut p.min_damage_override.value),
        "min_damage_override.bind" => apply_bind(v, &mut p.min_damage_override.bind),
        "min_damage_override_val" => {
            if let Ok(n) = v.parse::<f32>() {
                p.min_damage_override_val.set(n);
            }
        }
        _ => {}
    }
}

pub fn deserialize_into(text: &str, cfg: &mut Config) {
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let k = k.trim();
        let v = v.trim();
        if let Some(field) = k.strip_prefix("esp.enemy.") {
            apply_esp_group_kv(field, v, &mut cfg.esp.enemy);
            continue;
        }
        if let Some(field) = k.strip_prefix("esp.teammate.") {
            apply_esp_group_kv(field, v, &mut cfg.esp.teammate);
            continue;
        }
        if let Some(field) = k.strip_prefix("esp.drops.") {
            apply_drops_kv(field, v, &mut cfg.esp.drops);
            continue;
        }
        if let Some(rest) = k.strip_prefix("aim.") {
            if rest == "master" {
                set_bool(v, &mut cfg.aim.master.value);
                continue;
            }
            if rest == "master.bind" {
                apply_bind(v, &mut cfg.aim.master.bind);
                continue;
            }
            if let Some((slot_key, field)) = rest.split_once('.')
                && let Some(slot) = WeaponSlot::from_key(slot_key)
            {
                apply_aim_profile_kv(field, v, &mut cfg.aim.profiles[slot.index()]);
                continue;
            }
            apply_aim_profile_kv(rest, v, cfg.aim.global_mut());
            continue;
        }
        if let Some(rest) = k.strip_prefix("rage.") {
            if rest == "master" {
                set_bool(v, &mut cfg.rage.master.value);
                continue;
            }
            if rest == "master.bind" {
                apply_bind(v, &mut cfg.rage.master.bind);
                continue;
            }
            if let Some((slot_key, field)) = rest.split_once('.')
                && let Some(slot) = WeaponSlot::from_key(slot_key)
            {
                apply_rage_profile_kv(field, v, &mut cfg.rage.profiles[slot.index()]);
                continue;
            }
            apply_rage_profile_kv(rest, v, cfg.rage.global_mut());
            continue;
        }
        match k {
            "accent_rgb" => {
                if let Ok(rgb) = u32::from_str_radix(v, 16) {
                    cfg.accent_rgb = rgb & 0x00FF_FFFF;
                }
            }
            "menu_pos" => cfg.menu_pos = parse_pos(v),
            "hud.watermark" => set_bool(v, &mut cfg.hud.watermark.value),
            "hud.watermark.bind" => apply_bind(v, &mut cfg.hud.watermark.bind),
            "hud.watermark_pos" => cfg.hud.watermark_pos = parse_pos(v),
            "hud.keybinds" => set_bool(v, &mut cfg.hud.keybinds.value),
            "hud.keybinds.bind" => apply_bind(v, &mut cfg.hud.keybinds.bind),
            "hud.keybinds_pos" => cfg.hud.keybinds_pos = parse_pos(v),
            "hud.spectators" => set_bool(v, &mut cfg.hud.spectators.value),
            "hud.spectators.bind" => apply_bind(v, &mut cfg.hud.spectators.bind),
            "hud.spectators_pos" => cfg.hud.spectators_pos = parse_pos(v),
            "hud.bomb_timer" => set_bool(v, &mut cfg.hud.bomb_timer.value),
            "hud.bomb_timer.bind" => apply_bind(v, &mut cfg.hud.bomb_timer.bind),
            "hud.bomb_timer_pos" => cfg.hud.bomb_timer_pos = parse_pos(v),
            "hud.bomb_duration" => {}
            "movement.bhop" => set_bool(v, &mut cfg.movement.bhop.value),
            "movement.bhop.bind" => apply_bind(v, &mut cfg.movement.bhop.bind),
            "movement.double_duck" => set_bool(v, &mut cfg.movement.double_duck.value),
            "movement.double_duck.bind" => apply_bind(v, &mut cfg.movement.double_duck.bind),
            "movement.fastrun" => set_bool(v, &mut cfg.movement.fastrun.value),
            "movement.fastrun.bind" => apply_bind(v, &mut cfg.movement.fastrun.bind),
            "movement.airstrafer" | "movement.autostrafe" => {
                set_bool(v, &mut cfg.movement.airstrafer.value)
            }
            "movement.airstrafer.bind" | "movement.autostrafe.bind" => {
                apply_bind(v, &mut cfg.movement.airstrafer.bind)
            }
            "movement.jumpbug" => set_bool(v, &mut cfg.movement.jumpbug.value),
            "movement.jumpbug.bind" => apply_bind(v, &mut cfg.movement.jumpbug.bind),
            "combat.no_recoil" => set_bool(v, &mut cfg.combat.no_recoil.value),
            "combat.no_recoil.bind" => apply_bind(v, &mut cfg.combat.no_recoil.bind),
            "combat.no_spread" => set_bool(v, &mut cfg.combat.no_spread.value),
            "combat.no_spread.bind" => apply_bind(v, &mut cfg.combat.no_spread.bind),
            "combat.auto_pistol" => set_bool(v, &mut cfg.combat.auto_pistol.value),
            "combat.auto_pistol.bind" => apply_bind(v, &mut cfg.combat.auto_pistol.bind),
            "combat.fakelag" => set_bool(v, &mut cfg.combat.fakelag.value),
            "combat.fakelag.bind" => apply_bind(v, &mut cfg.combat.fakelag.bind),
            "combat.fakelag_mode" => {
                if let Ok(idx) = v.parse::<usize>() {
                    cfg.combat.fakelag_mode =
                        idx.min(crate::config::config::FAKELAG_MODES.len().saturating_sub(1));
                }
            }
            "combat.fakelag_limit" => {
                if let Ok(n) = v.parse::<f32>() {
                    cfg.combat.fakelag_limit.set(n);
                }
            }
            "combat.backtrack" => set_bool(v, &mut cfg.combat.backtrack.value),
            "combat.backtrack.bind" => apply_bind(v, &mut cfg.combat.backtrack.bind),
            "combat.backtrack_ms" => {
                if let Ok(n) = v.parse::<f32>() {
                    cfg.combat.backtrack_ms.set(n);
                }
            }
            "visuals.thirdperson" => set_bool(v, &mut cfg.visuals.thirdperson.value),
            "visuals.thirdperson.bind" => apply_bind(v, &mut cfg.visuals.thirdperson.bind),
            "visuals.thirdperson_dist" => {
                if let Ok(n) = v.parse::<f32>() {
                    cfg.visuals.thirdperson_dist.set(n);
                }
            }
            "visuals.thirdperson_dist.bind" => {
                apply_bind(v, &mut cfg.visuals.thirdperson_dist.bind)
            }
            "visuals.thirdperson_dist.bind_target" => {
                if let Ok(n) = v.parse::<f32>() {
                    cfg.visuals.thirdperson_dist.set_bind_target(n);
                }
            }
            "visuals.no_flash" => set_bool(v, &mut cfg.visuals.no_flash.value),
            "visuals.no_flash.bind" => apply_bind(v, &mut cfg.visuals.no_flash.bind),
            "visuals.no_scope" => set_bool(v, &mut cfg.visuals.no_scope.value),
            "visuals.no_scope.bind" => apply_bind(v, &mut cfg.visuals.no_scope.bind),
            "visuals.trail" => set_bool(v, &mut cfg.visuals.trail.value),
            "visuals.trail.bind" => apply_bind(v, &mut cfg.visuals.trail.bind),
            "visuals.trail_lifetime" => {
                if let Ok(n) = v.parse::<f32>() {
                    cfg.visuals.trail_lifetime.set(n);
                }
            }
            "visuals.trail_width" => {
                if let Ok(n) = v.parse::<f32>() {
                    cfg.visuals.trail_width.set(n);
                }
            }
            "visuals.trail_style" => {
                if let Ok(idx) = v.parse::<usize>() {
                    cfg.visuals.trail_style =
                        idx.min(crate::config::config::TRAIL_STYLES.len().saturating_sub(1));
                }
            }
            "visuals.trail_rainbow" => set_bool(v, &mut cfg.visuals.trail_rainbow),
            "visuals.trail_color" => {
                if let Some(rgba) = parse_rgba(v) {
                    cfg.visuals.trail_color = rgba;
                }
            }
            "visuals.viewmodel_offset" => set_bool(v, &mut cfg.visuals.viewmodel_offset.value),
            "visuals.viewmodel_offset.bind" => {
                apply_bind(v, &mut cfg.visuals.viewmodel_offset.bind)
            }
            "visuals.viewmodel_x" => {
                if let Ok(n) = v.parse::<f32>() {
                    cfg.visuals.viewmodel_x.set(n);
                }
            }
            "visuals.viewmodel_y" => {
                if let Ok(n) = v.parse::<f32>() {
                    cfg.visuals.viewmodel_y.set(n);
                }
            }
            "visuals.viewmodel_z" => {
                if let Ok(n) = v.parse::<f32>() {
                    cfg.visuals.viewmodel_z.set(n);
                }
            }
            "visuals.world_fog" => set_bool(v, &mut cfg.visuals.world_fog.value),
            "visuals.world_fog.bind" => apply_bind(v, &mut cfg.visuals.world_fog.bind),
            "visuals.fog_color" => {
                if let Some(rgba) = parse_rgba(v) {
                    cfg.visuals.fog_color = rgba;
                }
            }
            "visuals.fog_start" => {
                if let Ok(n) = v.parse::<f32>() {
                    cfg.visuals.fog_start.set(n);
                }
            }
            "visuals.fog_end" => {
                if let Ok(n) = v.parse::<f32>() {
                    cfg.visuals.fog_end.set(n);
                }
            }
            "visuals.nightmode" => set_bool(v, &mut cfg.visuals.nightmode.value),
            "visuals.nightmode.bind" => apply_bind(v, &mut cfg.visuals.nightmode.bind),
            "visuals.nightmode_color" => {
                if let Some(rgba) = parse_rgba(v) {
                    cfg.visuals.nightmode_color = rgba;
                }
            }
            "visuals.nightmode_brightness" => {
                if let Ok(n) = v.parse::<f32>() {
                    cfg.visuals.nightmode_brightness.set(n);
                }
            }
            "visuals.skybox" => set_bool(v, &mut cfg.visuals.skybox.value),
            "visuals.skybox.bind" => apply_bind(v, &mut cfg.visuals.skybox.bind),
            "visuals.skybox_preset" => {
                if let Ok(idx) = v.parse::<usize>() {
                    cfg.visuals.skybox_preset = idx.min(
                        crate::config::config::SKYBOX_PRESETS
                            .len()
                            .saturating_sub(1),
                    );
                }
            }
            "visuals.hands_chams" => set_bool(v, &mut cfg.visuals.hands_chams.value),
            "visuals.hands_chams.bind" => apply_bind(v, &mut cfg.visuals.hands_chams.bind),
            "visuals.hands_chams_color" => {
                if let Some(rgba) = parse_rgba(v) {
                    cfg.visuals.hands_chams_color = rgba;
                }
            }
            "combat.backtrack_chams" | "visuals.backtrack_chams" => {
                set_bool(v, &mut cfg.combat.backtrack_chams)
            }
            "combat.backtrack_chams_color" | "visuals.backtrack_chams_color" => {
                if let Some(rgba) = parse_rgba(v) {
                    cfg.combat.backtrack_chams_color = rgba;
                }
            }
            "combat.fakelag_chams" | "visuals.fakelag_chams" => {
                set_bool(v, &mut cfg.combat.fakelag_chams)
            }
            "combat.fakelag_chams_color" | "visuals.fakelag_chams_color" => {
                if let Some(rgba) = parse_rgba(v) {
                    cfg.combat.fakelag_chams_color = rgba;
                }
            }
            "visuals.bullet_tracers" => set_bool(v, &mut cfg.visuals.bullet_tracers.value),
            "visuals.bullet_tracers.bind" => apply_bind(v, &mut cfg.visuals.bullet_tracers.bind),
            "visuals.bullet_tracer_color" => {
                if let Some(rgba) = parse_rgba(v) {
                    cfg.visuals.bullet_tracer_color = rgba;
                }
            }
            "visuals.bullet_tracer_lifetime" => {
                if let Ok(n) = v.parse::<f32>() {
                    cfg.visuals.bullet_tracer_lifetime.set(n);
                }
            }
            "visuals.grenade_pred" => set_bool(v, &mut cfg.visuals.grenade_pred.value),
            "visuals.grenade_pred.bind" => apply_bind(v, &mut cfg.visuals.grenade_pred.bind),
            "visuals.grenade_pred_color" => {
                if let Some(rgba) = parse_rgba(v) {
                    cfg.visuals.grenade_pred_color = rgba;
                }
            }
            "anim_fixer.enabled" => set_bool(v, &mut cfg.anim_fixer.enabled.value),
            "anim_fixer.enabled.bind" => apply_bind(v, &mut cfg.anim_fixer.enabled.bind),
            "trigger.enabled" => set_bool(v, &mut cfg.trigger.enabled.value),
            "trigger.enabled.bind" => apply_bind(v, &mut cfg.trigger.enabled.bind),
            "trigger.head" => set_bool(v, &mut cfg.trigger.head),
            "trigger.chest" => set_bool(v, &mut cfg.trigger.chest),
            "trigger.stomach" => set_bool(v, &mut cfg.trigger.stomach),
            "trigger.legs" => set_bool(v, &mut cfg.trigger.legs),
            "trigger.wall_check" => set_bool(v, &mut cfg.trigger.wall_check),
            "trigger.smoke_check" => set_bool(v, &mut cfg.trigger.smoke_check),
            "trigger.flash_check" => set_bool(v, &mut cfg.trigger.flash_check),
            "trigger.team_check" => set_bool(v, &mut cfg.trigger.team_check),
            "trigger.only_scoped" => set_bool(v, &mut cfg.trigger.only_scoped),
            "trigger.backtrack" => set_bool(v, &mut cfg.trigger.backtrack),
            "trigger.delay_ms" => {
                if let Ok(n) = v.parse::<f32>() {
                    cfg.trigger.delay_ms.set(n);
                }
            }
            "trigger.delay_ms.bind" => apply_bind(v, &mut cfg.trigger.delay_ms.bind),
            "trigger.delay_ms.bind_target" => {
                if let Ok(n) = v.parse::<f32>() {
                    cfg.trigger.delay_ms.set_bind_target(n);
                }
            }
            "antiaim.enabled" => set_bool(v, &mut cfg.antiaim.enabled.value),
            "antiaim.enabled.bind" => apply_bind(v, &mut cfg.antiaim.enabled.bind),
            "antiaim.pitch_mode" => {
                if let Ok(idx) = v.parse::<usize>() {
                    cfg.antiaim.pitch_mode = idx.min(
                        crate::config::config::AA_PITCH_MODES
                            .len()
                            .saturating_sub(1),
                    );
                }
            }
            "antiaim.yaw_mode" => {
                if let Ok(idx) = v.parse::<usize>() {
                    cfg.antiaim.yaw_mode =
                        idx.min(crate::config::config::AA_YAW_MODES.len().saturating_sub(1));
                }
            }
            "antiaim.at_targets" => set_bool(v, &mut cfg.antiaim.at_targets),
            "antiaim.manual_left" => set_bool(v, &mut cfg.antiaim.manual_left.value),
            "antiaim.manual_left.bind" => apply_bind(v, &mut cfg.antiaim.manual_left.bind),
            "antiaim.manual_right" => set_bool(v, &mut cfg.antiaim.manual_right.value),
            "antiaim.manual_right.bind" => apply_bind(v, &mut cfg.antiaim.manual_right.bind),
            "antiaim.yaw_offset" => {
                if let Ok(n) = v.parse::<f32>() {
                    cfg.antiaim.yaw_offset.set(n);
                }
            }
            "antiaim.jitter_range" => {
                if let Ok(n) = v.parse::<f32>() {
                    cfg.antiaim.jitter_range.set(n);
                }
            }
            "antiaim.spin_speed" => {
                if let Ok(n) = v.parse::<f32>() {
                    cfg.antiaim.spin_speed.set(n);
                }
            }
            _ => {}
        }
    }
}

pub fn save_named(name: &str, cfg: &Config) -> bool {
    let Some(path) = config_path(name) else {
        return false;
    };
    if let Some(parent) = path.parent()
        && fs::create_dir_all(parent).is_err()
    {
        return false;
    }
    fs::write(path, serialize(cfg)).is_ok()
}

pub fn load_named(name: &str, cfg: &mut Config) -> bool {
    let Some(path) = config_path(name) else {
        return false;
    };
    let Ok(text) = fs::read_to_string(path) else {
        return false;
    };
    let menu_open = cfg.menu_open;
    *cfg = Config::new();
    cfg.menu_open = menu_open;
    deserialize_into(&text, cfg);
    true
}

pub fn delete_named(name: &str) -> bool {
    let Some(path) = config_path(name) else {
        return false;
    };
    fs::remove_file(path).is_ok()
}
