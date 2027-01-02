//! 3D additive-glow Player Trail rendered inside `HUD_DrawTransparentTriangles`:
//! - Style 0 (`Glow Line`): camera-billboarded 3D glowing neon line with omnidirectional glow.
//! - Style 1 (`Ribbon`): vertical gradient ribbon rising from feet.

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

use crate::config::Config;
use crate::core::constants::trail;
use crate::sdk::cl_entity::local_player_origin;
use crate::sdk::engine::EngineApi;
use crate::sdk::player_move;
use crate::sdk::vector::Vec3;
use crate::system::gl;

static TRAIL_POINTS: OnceLock<Mutex<VecDeque<(Vec3, f32)>>> = OnceLock::new();

fn points() -> &'static Mutex<VecDeque<(Vec3, f32)>> {
    TRAIL_POINTS.get_or_init(|| Mutex::new(VecDeque::with_capacity(trail::MAX_POINTS)))
}

#[inline]
fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [f32; 3] {
    let h6 = h.rem_euclid(1.0) * 6.0;
    let i = h6.floor() as i32;
    let f = h6 - i as f32;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    match i % 6 {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

fn draw_glow_line(pts: &[(Vec3, [f32; 4])], base_w: f32) {
    let (cam_fwd, _) = crate::hooks::calc_refdef::last_camera_basis();
    let outer_half = base_w * 3.2;
    let core_half = base_w * 0.72;

    let mut pos_outer = Vec::with_capacity(pts.len());
    let mut neg_outer = Vec::with_capacity(pts.len());
    let mut pos_core = Vec::with_capacity(pts.len());
    let mut neg_core = Vec::with_capacity(pts.len());
    let mut center_line = Vec::with_capacity(pts.len());

    for i in 0..pts.len() {
        let (pt, c) = pts[i];
        let tangent = if i == 0 {
            pts[1].0.sub(pt)
        } else if i + 1 == pts.len() {
            pt.sub(pts[i - 1].0)
        } else {
            pts[i + 1].0.sub(pts[i - 1].0)
        };
        let tlen = tangent.length_3d().max(1e-4);
        let dir = tangent.scale(1.0 / tlen);

        let mut side = dir.cross(cam_fwd);
        let slen = side.length_3d();
        if slen < 1e-4 {
            side = dir.cross(Vec3::new(0.0, 0.0, 1.0));
        }
        let slen = side.length_3d().max(1e-4);
        side = side.scale(1.0 / slen);

        let center = [pt.x, pt.y, pt.z];
        let o_pos = pt.add(side.scale(outer_half));
        let o_neg = pt.sub(side.scale(outer_half));
        let c_pos = pt.add(side.scale(core_half));
        let c_neg = pt.sub(side.scale(core_half));

        let outer_center_col = [c[0], c[1], c[2], c[3] * 0.52];
        let edge_zero = [c[0], c[1], c[2], 0.0];
        let core_center_col = [
            (c[0] + 0.35).min(1.0),
            (c[1] + 0.35).min(1.0),
            (c[2] + 0.35).min(1.0),
            c[3] * 0.90,
        ];

        pos_outer.push(gl::RibbonSlice {
            bot: center,
            top: [o_pos.x, o_pos.y, o_pos.z],
            bot_col: outer_center_col,
            top_col: edge_zero,
        });
        neg_outer.push(gl::RibbonSlice {
            bot: center,
            top: [o_neg.x, o_neg.y, o_neg.z],
            bot_col: outer_center_col,
            top_col: edge_zero,
        });
        pos_core.push(gl::RibbonSlice {
            bot: center,
            top: [c_pos.x, c_pos.y, c_pos.z],
            bot_col: core_center_col,
            top_col: edge_zero,
        });
        neg_core.push(gl::RibbonSlice {
            bot: center,
            top: [c_neg.x, c_neg.y, c_neg.z],
            bot_col: core_center_col,
            top_col: edge_zero,
        });
        center_line.push((center, core_center_col));
    }

    gl::draw_3d_quad_strip(&pos_outer);
    gl::draw_3d_quad_strip(&neg_outer);
    gl::draw_3d_quad_strip(&pos_core);
    gl::draw_3d_quad_strip(&neg_core);
    gl::draw_3d_line_strip(&center_line, 2.0);
}

fn draw_ribbon(pts: &[(Vec3, [f32; 4])], base_w: f32) {
    let ribbon_h = base_w * 9.0;
    let mut outer_quads = Vec::with_capacity(pts.len());
    let mut inner_quads = Vec::with_capacity(pts.len());
    let mut bottom_line = Vec::with_capacity(pts.len());

    for &(pt, c) in pts {
        let bot = [pt.x, pt.y, pt.z];
        let top_outer = [pt.x, pt.y, pt.z + ribbon_h];
        let top_inner = [pt.x, pt.y, pt.z + ribbon_h * 0.28];

        outer_quads.push(gl::RibbonSlice {
            bot,
            top: top_outer,
            bot_col: [c[0], c[1], c[2], c[3] * 0.68],
            top_col: [c[0], c[1], c[2], 0.0],
        });
        inner_quads.push(gl::RibbonSlice {
            bot,
            top: top_inner,
            bot_col: [
                (c[0] + 0.35).min(1.0),
                (c[1] + 0.35).min(1.0),
                (c[2] + 0.35).min(1.0),
                c[3] * 0.42,
            ],
            top_col: [c[0], c[1], c[2], 0.0],
        });
        bottom_line.push((bot, [c[0], c[1], c[2], c[3] * 0.95]));
    }

    gl::draw_3d_quad_strip(&outer_quads);
    gl::draw_3d_quad_strip(&inner_quads);
    gl::draw_3d_line_strip(&bottom_line, 2.5);
}

/// Samples the local player's feet and renders the selected 3D additive-glow trail style.
pub fn render_3d(cfg: &Config, engfuncs: usize, pmove_ptr: usize) {
    if !cfg.visuals.trail.value {
        if let Ok(mut buf) = points().lock() {
            buf.clear();
        }
        return;
    }

    let Some(api) = EngineApi::from_addr(engfuncs) else {
        return;
    };
    let now = api.client_time().unwrap_or(0.0);
    let lifetime = cfg.visuals.trail_lifetime.effective_value().max(0.1);
    let alive = unsafe { player_move::read_state_from_ptr_var(pmove_ptr) }
        .is_none_or(|s| !s.dead && !s.spectator);

    let Ok(mut buf) = points().lock() else {
        return;
    };

    while let Some(&(_, ts)) = buf.front() {
        if now < ts || (now - ts) > lifetime {
            buf.pop_front();
        } else {
            break;
        }
    }

    if alive && let Some(orig) = local_player_origin(api) {
        let foot = Vec3::new(orig.x, orig.y, orig.z - 34.0);
        let push = match buf.back() {
            None => true,
            Some(&(prev, _)) => {
                let d = foot.sub(prev).length_3d();
                if d > trail::TELEPORT_RESET_UNITS {
                    buf.clear();
                    true
                } else {
                    d >= trail::MIN_STEP_UNITS
                }
            }
        };
        if push {
            if buf.len() >= trail::MAX_POINTS {
                buf.pop_front();
            }
            buf.push_back((foot, now));
        }
    }

    if buf.len() < 2 {
        return;
    }

    let base_w = cfg.visuals.trail_width.effective_value().max(1.0);
    let base_col = cfg.visuals.trail_color;
    let rainbow = cfg.visuals.trail_rainbow;
    let len = buf.len() as f32;

    let colored: Vec<(Vec3, [f32; 4])> = buf
        .iter()
        .enumerate()
        .map(|(idx, &(pt, ts))| {
            let age = ((now - ts) / lifetime).clamp(0.0, 1.0);
            let fade = (1.0 - age) * (1.0 - age);
            let [r, g, b] = if rainbow {
                hsv_to_rgb(now * 0.35 + (idx as f32 / len) * 0.85, 0.72, 1.0)
            } else {
                [base_col[0], base_col[1], base_col[2]]
            };
            (pt, [r, g, b, base_col[3] * fade])
        })
        .collect();

    if cfg.visuals.trail_style == 1 {
        draw_ribbon(&colored, base_w);
    } else {
        draw_glow_line(&colored, base_w);
    }
}
