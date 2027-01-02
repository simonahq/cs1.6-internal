//! 2D Player ESP (stable hitbox-height boxes, names, healthbar, tracers) with per-team config.

use imgui::Ui;

use crate::config::Config;
use crate::config::config::{EspGroupConfig, EspZone};
use crate::core::constants::esp;
use crate::sdk::cl_entity::{
    DropKind, PlayerSnapshot, collect_drops, collect_players, collect_sound_rings,
    is_point_visible, local_player_eye,
};
use crate::sdk::engine::EngineApi;
use crate::sdk::event_api::EventApi;
use crate::sdk::studio::{EngineStudioApi, WorldHitbox};
use crate::sdk::vector::Vec3;

/// Projects a 3D world point using GoldSrc's 4x4 column-major `gWorldToScreen` matrix.
/// Guards against near-plane blowup so boxes never explode across the screen.
#[inline]
fn project_matrix(world: Vec3, m: &[f32; 16], screen_w: f32, screen_h: f32) -> Option<[f32; 2]> {
    let w = world.x * m[3] + world.y * m[7] + world.z * m[11] + m[15];
    if w < 1.0 {
        return None;
    }
    let inv_w = 1.0 / w;
    let ndc_x = (world.x * m[0] + world.y * m[4] + world.z * m[8] + m[12]) * inv_w;
    let ndc_y = (world.x * m[1] + world.y * m[5] + world.z * m[9] + m[13]) * inv_w;
    let x = (1.0 + ndc_x) * 0.5 * screen_w;
    let y = (1.0 - ndc_y) * 0.5 * screen_h;
    if !x.is_finite()
        || !y.is_finite()
        || x < -screen_w * 2.0
        || x > screen_w * 3.0
        || y < -screen_h * 2.0
        || y > screen_h * 3.0
    {
        return None;
    }
    Some([x, y])
}

/// Projects a 3D world point using `gWorldToScreen` when available, falling back to `EngineApi`.
#[inline]
pub(crate) fn project_world(
    world: Vec3,
    matrix: Option<&[f32; 16]>,
    api: EngineApi,
    screen_w: f32,
    screen_h: f32,
) -> Option<[f32; 2]> {
    match matrix {
        Some(m) => project_matrix(world, m, screen_w, screen_h),
        None => api.world_to_screen(world, screen_w, screen_h),
    }
}

/// Computes a 2D unit screen direction from screen center toward `world` using camera `(forward, right)`.
/// Enemy in front -> up (`dy < 0`), behind -> down (`dy > 0`), right -> right (`dx > 0`).
#[inline]
fn oof_screen_dir(eye: Vec3, world: Vec3, forward: Vec3, right: Vec3) -> Option<[f32; 2]> {
    let delta = world.sub(eye);
    let dx = delta.dot(right);
    let dy = -delta.dot(forward);
    let len = (dx * dx + dy * dy).sqrt();
    if !len.is_finite() || len < 1e-4 {
        return None;
    }
    Some([dx / len, dy / len])
}

fn draw_oof_arrow(
    dl: &imgui::DrawListMut<'_>,
    screen_w: f32,
    screen_h: f32,
    dir: [f32; 2],
    color: [f32; 4],
    outline: [f32; 4],
) {
    let cx = screen_w * 0.5;
    let cy = screen_h * 0.5;
    let radius = screen_w.min(screen_h) * 0.24;
    let size = 11.0;
    let half_w = 6.5;

    let tip = [cx + dir[0] * radius, cy + dir[1] * radius];
    let base = [tip[0] - dir[0] * size, tip[1] - dir[1] * size];
    let perp = [-dir[1], dir[0]];
    let left = [base[0] + perp[0] * half_w, base[1] + perp[1] * half_w];
    let right = [base[0] - perp[0] * half_w, base[1] - perp[1] * half_w];

    dl.add_triangle(tip, left, right, color)
        .filled(true)
        .build();
    dl.add_triangle(tip, left, right, outline)
        .thickness(1.2)
        .build();
}

/// Projects the 8 corners of the player's origin-centered hull (standing or ducking) to a tight 2D box.
fn project_player_box<F: Fn(Vec3) -> Option<[f32; 2]>>(
    origin: Vec3,
    ducking: bool,
    w2s: &F,
) -> Option<(f32, f32, f32, f32)> {
    const HALF_XY: f32 = 16.0;
    let (z_min, z_max) = if ducking {
        (origin.z - 18.0, origin.z + 22.0)
    } else {
        (origin.z - 36.0, origin.z + 36.0)
    };

    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;

    for dx in [-HALF_XY, HALF_XY] {
        for dy in [-HALF_XY, HALF_XY] {
            for z in [z_min, z_max] {
                let p = w2s(Vec3::new(origin.x + dx, origin.y + dy, z))?;
                min_x = min_x.min(p[0]);
                min_y = min_y.min(p[1]);
                max_x = max_x.max(p[0]);
                max_y = max_y.max(p[1]);
            }
        }
    }
    if !(min_x.is_finite() && max_x.is_finite()) || max_x - min_x < 2.0 || max_y - min_y < 4.0 {
        return None;
    }
    Some((min_x, min_y, max_x, max_y))
}

fn visibility_target(mins: Vec3, maxs: Vec3, hitboxes: &[WorldHitbox]) -> Vec3 {
    if let Some(head) = hitboxes.iter().find(|h| h.group == 1) {
        return head.center;
    }
    Vec3::new(
        (mins.x + maxs.x) * 0.5,
        (mins.y + maxs.y) * 0.5,
        maxs.z - 6.0,
    )
}

#[inline]
fn fade_rgba(mut c: [f32; 4], alpha: f32) -> [f32; 4] {
    c[3] *= alpha;
    c
}

struct PlayerEnv {
    event_api: Option<EventApi>,
    local_eye: Option<Vec3>,
    cam_fwd: Vec3,
    cam_right: Vec3,
    screen: [f32; 2],
}

struct ZoneOffsets {
    top: f32,
    bot: f32,
    left_x: f32,
    right_x: f32,
    left_y: f32,
    right_y: f32,
}

impl Default for ZoneOffsets {
    fn default() -> Self {
        Self {
            top: 2.0,
            bot: 2.0,
            left_x: 3.0,
            right_x: 3.0,
            left_y: 0.0,
            right_y: 0.0,
        }
    }
}

fn try_draw_oof_arrow(
    dl: &imgui::DrawListMut<'_>,
    group: &EspGroupConfig,
    env: &PlayerEnv,
    origin: Vec3,
    alpha: f32,
) {
    if group.oof_arrows
        && let Some(eye) = env.local_eye
        && let Some(dir) = oof_screen_dir(eye, origin, env.cam_fwd, env.cam_right)
    {
        draw_oof_arrow(
            dl,
            env.screen[0],
            env.screen[1],
            dir,
            fade_rgba(group.oof_color, alpha),
            fade_rgba(esp::OUTLINE_RGBA, alpha),
        );
    }
}

fn draw_health_bar(
    dl: &imgui::DrawListMut<'_>,
    zone: EspZone,
    rect: (f32, f32, f32, f32),
    health: i32,
    color: [f32; 4],
    alpha: f32,
    off: &mut ZoneOffsets,
) {
    let (left_x, top_y, right_x, bot_y) = rect;
    let frac = (health.clamp(0, 100) as f32) / 100.0;
    let bar_t = 3.0;
    let (bg_min, bg_max, fg_min, fg_max) = match zone {
        EspZone::Left | EspZone::Right => {
            let bar_x = if matches!(zone, EspZone::Left) {
                let x = left_x - bar_t - off.left_x;
                off.left_x += bar_t + 4.0;
                x
            } else {
                let x = right_x + off.right_x;
                off.right_x += bar_t + 4.0;
                x
            };
            let fill_top = bot_y - (bot_y - top_y) * frac;
            (
                [bar_x - 1.0, top_y - 1.0],
                [bar_x + bar_t + 1.0, bot_y + 1.0],
                [bar_x, fill_top],
                [bar_x + bar_t, bot_y],
            )
        }
        EspZone::Top | EspZone::Bottom => {
            let bar_y = if matches!(zone, EspZone::Top) {
                let y = top_y - off.top - bar_t;
                off.top += bar_t + 4.0;
                y
            } else {
                let y = bot_y + off.bot;
                off.bot += bar_t + 4.0;
                y
            };
            let fill_w = (right_x - left_x) * frac;
            (
                [left_x - 1.0, bar_y - 1.0],
                [right_x + 1.0, bar_y + bar_t + 1.0],
                [left_x, bar_y],
                [left_x + fill_w, bar_y + bar_t],
            )
        }
    };
    dl.add_rect(bg_min, bg_max, fade_rgba(esp::HEALTH_BG_RGBA, alpha))
        .filled(true)
        .build();
    dl.add_rect(fg_min, fg_max, fade_rgba(color, alpha))
        .filled(true)
        .build();
}

fn draw_centered_row(
    ui: &Ui,
    dl: &imgui::DrawListMut<'_>,
    row: &[(String, [f32; 4])],
    center_x: f32,
    anchor_y: f32,
    above: bool,
    outline: [f32; 4],
) {
    const H_GAP: f32 = 6.0;
    if row.is_empty() {
        return;
    }
    let sizes: Vec<[f32; 2]> = row.iter().map(|(s, _)| ui.calc_text_size(s)).collect();
    let total_w: f32 =
        sizes.iter().map(|s| s[0]).sum::<f32>() + H_GAP * (sizes.len().saturating_sub(1) as f32);
    let y = if above {
        let max_h = sizes.iter().map(|s| s[1]).fold(0.0f32, f32::max);
        anchor_y - max_h
    } else {
        anchor_y
    };
    let mut x = center_x - total_w * 0.5;
    for ((text, col), sz) in row.iter().zip(sizes.iter()) {
        dl.add_text([x + 1.0, y + 1.0], outline, text);
        dl.add_text([x, y], *col, text);
        x += sz[0] + H_GAP;
    }
}

fn render_drops<F: Fn(Vec3) -> Option<[f32; 2]>>(
    ui: &Ui,
    dl: &imgui::DrawListMut<'_>,
    cfg: &Config,
    api: EngineApi,
    w2s: &F,
) {
    let drops = collect_drops(api);
    let mode = cfg.esp.drops.display_mode;
    let show_icon = mode == 1 || mode == 2;
    let show_text = mode == 0 || mode == 2;
    let icon_h = 11.0;

    for d in &drops {
        let (enabled, color) = match d.kind {
            DropKind::Weapon => (cfg.esp.drops.weapons, cfg.esp.drops.weapons_color),
            DropKind::Grenade => (cfg.esp.drops.grenades, cfg.esp.drops.grenades_color),
            DropKind::Bomb => (cfg.esp.drops.bomb, cfg.esp.drops.bomb_color),
            DropKind::DefuseKit => (cfg.esp.drops.defuse_kit, cfg.esp.drops.defuse_kit_color),
            DropKind::Item => (cfg.esp.drops.items, cfg.esp.drops.items_color),
        };
        if !enabled {
            continue;
        }
        let Some(pos) = w2s(d.origin) else {
            continue;
        };
        if show_icon {
            let kind = crate::features::esp_icons::icon_for_label(&d.label, Some(d.kind));
            let [iw, ih] = crate::features::esp_icons::icon_size(kind, icon_h);
            let iy = if show_text {
                pos[1] - ih - 1.0
            } else {
                pos[1] - ih * 0.5
            };
            crate::features::esp_icons::draw_esp_icon(
                dl,
                [pos[0] - iw * 0.5, iy],
                icon_h,
                kind,
                color,
                esp::OUTLINE_RGBA,
            );
        }
        if show_text {
            let ts = ui.calc_text_size(&d.label);
            let tx = pos[0] - ts[0] * 0.5;
            let ty = if show_icon {
                pos[1] + 1.0
            } else {
                pos[1] - ts[1] * 0.5
            };
            dl.add_text([tx + 1.0, ty + 1.0], esp::OUTLINE_RGBA, &d.label);
            dl.add_text([tx, ty], color, &d.label);
        }
    }
}

fn render_sound_rings<F: Fn(Vec3) -> Option<[f32; 2]>>(
    dl: &imgui::DrawListMut<'_>,
    cfg: &Config,
    api: EngineApi,
    studio_iface_addr: usize,
    w2s: &F,
) {
    let client_time = EngineStudioApi::from_addr(studio_iface_addr)
        .and_then(|s| s.get_times())
        .map(|(_, current, _)| current as f32)
        .filter(|t| t.is_finite() && *t > 0.0)
        .or_else(|| api.client_time())
        .unwrap_or(0.0);
    const SEGMENTS: usize = 24;
    for (origin, is_teammate, progress) in collect_sound_rings(client_time) {
        let group = if is_teammate {
            &cfg.esp.teammate
        } else {
            &cfg.esp.enemy
        };
        if !group.enabled.value || !group.sound_rings {
            continue;
        }
        let radius = 6.0 + progress * 28.0;
        let z = origin.z - 34.0;
        let color = fade_rgba(group.sound_ring_color, 1.0 - progress);
        let mut prev: Option<[f32; 2]> = None;
        for i in 0..=SEGMENTS {
            let angle = (i as f32 / SEGMENTS as f32) * std::f32::consts::TAU;
            let pt = Vec3::new(
                origin.x + angle.cos() * radius,
                origin.y + angle.sin() * radius,
                z,
            );
            let cur = w2s(pt);
            if let (Some(a), Some(b)) = (prev, cur) {
                dl.add_line(a, b, color).thickness(1.6).build();
            }
            prev = cur;
        }
    }
}

fn render_player<F: Fn(Vec3) -> Option<[f32; 2]>>(
    ui: &Ui,
    dl: &imgui::DrawListMut<'_>,
    p: &PlayerSnapshot,
    cfg: &Config,
    env: &PlayerEnv,
    w2s: &F,
) {
    if p.dead {
        return;
    }
    let group = if p.is_teammate {
        &cfg.esp.teammate
    } else {
        &cfg.esp.enemy
    };
    if !group.enabled.value || (p.dormant && !group.dormant) {
        return;
    }

    let target = visibility_target(p.mins, p.maxs, &p.hitboxes);
    let visible = if p.dormant {
        false
    } else {
        match env.local_eye {
            Some(eye) => is_point_visible(eye, target, env.event_api),
            None => true,
        }
    };
    if group.only_visible && !visible {
        return;
    }

    let [screen_w, screen_h] = env.screen;
    let Some((left_x, top_y, right_x, bot_y)) = project_player_box(p.origin, p.ducking, w2s) else {
        try_draw_oof_arrow(dl, group, env, p.origin, p.alpha);
        return;
    };

    let on_screen = right_x >= 0.0 && left_x <= screen_w && bot_y >= 0.0 && top_y <= screen_h;
    if !on_screen {
        try_draw_oof_arrow(dl, group, env, p.origin, p.alpha);
        return;
    }

    let a = p.alpha;
    let outline = fade_rgba(esp::OUTLINE_RGBA, a);
    let box_color = fade_rgba(
        if visible {
            group.box_visible
        } else {
            group.box_through_wall
        },
        a,
    );

    if group.boxes {
        dl.add_rect(
            [left_x - 1.0, top_y - 1.0],
            [right_x + 1.0, bot_y + 1.0],
            outline,
        )
        .thickness(1.0)
        .build();
        dl.add_rect([left_x, top_y], [right_x, bot_y], box_color)
            .thickness(1.4)
            .build();
    }

    let mut off = ZoneOffsets::default();
    if let Some(health_zone) = group.health_zone {
        draw_health_bar(
            dl,
            health_zone,
            (left_x, top_y, right_x, bot_y),
            p.health,
            group.health_color,
            a,
            &mut off,
        );
    }

    let mut top_row: Vec<(String, [f32; 4])> = Vec::new();
    let mut bot_row: Vec<(String, [f32; 4])> = Vec::new();

    let mut draw_text_in_zone = |zone: EspZone, text: &str, col: [f32; 4]| match zone {
        EspZone::Top => top_row.push((text.to_owned(), col)),
        EspZone::Bottom => bot_row.push((text.to_owned(), col)),
        EspZone::Left => {
            let ts = ui.calc_text_size(text);
            let tx = left_x - off.left_x - ts[0];
            let ty = top_y + off.left_y;
            off.left_y += ts[1] + 1.0;
            dl.add_text([tx + 1.0, ty + 1.0], outline, text);
            dl.add_text([tx, ty], col, text);
        }
        EspZone::Right => {
            let ts = ui.calc_text_size(text);
            let tx = right_x + off.right_x;
            let ty = top_y + off.right_y;
            off.right_y += ts[1] + 1.0;
            dl.add_text([tx + 1.0, ty + 1.0], outline, text);
            dl.add_text([tx, ty], col, text);
        }
    };

    if let Some(zone) = group.name_zone
        && !p.name.is_empty()
    {
        draw_text_in_zone(zone, &p.name, fade_rgba(group.name_color, a));
    }

    if let Some(zone) = group.flag_hp_text {
        let s = format!("{} HP", p.health.clamp(0, 100));
        draw_text_in_zone(zone, &s, fade_rgba(group.flag_hp_text_color, a));
    }
    if let Some(zone) = group.flag_distance
        && let Some(eye) = env.local_eye
    {
        let meters = p.origin.sub(eye).length_3d() * 0.0254;
        let s = format!("{meters:.0}m");
        draw_text_in_zone(zone, &s, fade_rgba(group.flag_distance_color, a));
    }
    if let Some(zone) = group.flag_duck
        && p.ducking
    {
        draw_text_in_zone(zone, "DUCK", fade_rgba(group.flag_duck_color, a));
    }
    if let Some(zone) = group.flag_dormant
        && p.dormant
    {
        draw_text_in_zone(zone, "DORMANT", fade_rgba(group.flag_dormant_color, a));
    }
    if let Some(zone) = group.flag_visible {
        draw_text_in_zone(
            zone,
            if visible { "VIS" } else { "WALL" },
            fade_rgba(group.flag_visible_color, a),
        );
    }
    if let Some(zone) = group.flag_bomb
        && p.has_c4
    {
        draw_text_in_zone(zone, "C4", fade_rgba(group.flag_bomb_color, a));
    }
    if let Some(zone) = group.weapon_zone
        && !p.weapon.is_empty()
    {
        let wcol = fade_rgba(group.weapon_color, a);
        let mode = group.weapon_display;
        let show_icon = mode == 1 || mode == 2;
        let show_text = mode == 0 || mode == 2;
        if show_text {
            draw_text_in_zone(zone, &p.weapon, wcol);
        }
        if show_icon {
            let kind = crate::features::esp_icons::icon_for_label(&p.weapon, None);
            let icon_h = 10.0;
            let [iw, ih] = crate::features::esp_icons::icon_size(kind, icon_h);
            let (ix, iy) = match zone {
                EspZone::Top => {
                    let y = top_y - off.top - ih - 1.0;
                    off.top += ih + 2.0;
                    ((left_x + right_x - iw) * 0.5, y)
                }
                EspZone::Bottom => {
                    let y = bot_y + off.bot;
                    off.bot += ih + 2.0;
                    ((left_x + right_x - iw) * 0.5, y)
                }
                EspZone::Left => (left_x - off.left_x - iw, top_y + off.left_y),
                EspZone::Right => (right_x + off.right_x, top_y + off.right_y),
            };
            crate::features::esp_icons::draw_esp_icon(dl, [ix, iy], icon_h, kind, wcol, outline);
        }
    }

    let center_x = (left_x + right_x) * 0.5;
    draw_centered_row(ui, dl, &top_row, center_x, top_y - off.top, true, outline);
    draw_centered_row(ui, dl, &bot_row, center_x, bot_y + off.bot, false, outline);

    if group.tracers {
        dl.add_line(
            [screen_w * 0.5, screen_h],
            [center_x, bot_y],
            fade_rgba(group.tracer_color, a),
        )
        .thickness(1.2)
        .build();
    }
}

/// Renders enabled ESP primitives (players + world drops) onto the ImGui background draw list.
pub fn render(
    ui: &Ui,
    cfg: &Config,
    engfuncs_addr: usize,
    extra_info_addr: usize,
    w2s_matrix_addr: usize,
    studio_iface_addr: usize,
) {
    let any_players = cfg.esp.enemy.enabled.value || cfg.esp.teammate.enabled.value;
    let any_drops = cfg.esp.drops.enabled.value;
    if !any_players && !any_drops {
        return;
    }
    let Some(api) = EngineApi::from_addr(engfuncs_addr) else {
        return;
    };

    let [screen_w, screen_h] = ui.io().display_size;
    if screen_w <= 0.0 || screen_h <= 0.0 {
        return;
    }

    let matrix = (w2s_matrix_addr != 0)
        .then(|| unsafe { (w2s_matrix_addr as *const [f32; 16]).read_unaligned() });
    let w2s = |pt: Vec3| match matrix {
        Some(ref m) => project_matrix(pt, m, screen_w, screen_h),
        None => api.world_to_screen(pt, screen_w, screen_h),
    };
    let dl = ui.get_background_draw_list();

    if any_drops {
        render_drops(ui, &dl, cfg, api, &w2s);
    }

    let any_sound_rings = (cfg.esp.enemy.enabled.value && cfg.esp.enemy.sound_rings)
        || (cfg.esp.teammate.enabled.value && cfg.esp.teammate.sound_rings);
    if any_sound_rings {
        render_sound_rings(&dl, cfg, api, studio_iface_addr, &w2s);
    }

    if !any_players {
        return;
    }

    let (cam_fwd, cam_right) = crate::hooks::calc_refdef::last_camera_basis();
    let env = PlayerEnv {
        event_api: EventApi::from_engine(api),
        local_eye: local_player_eye(api),
        cam_fwd,
        cam_right,
        screen: [screen_w, screen_h],
    };
    for p in &collect_players(api, extra_info_addr, studio_iface_addr) {
        render_player(ui, &dl, p, cfg, &env, &w2s);
    }
}
