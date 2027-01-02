//! 3D Bullet Tracers rendered inside `HUD_DrawTransparentTriangles`.
//! Traces along the server bullet vector (`viewangles + 2 * punchangle`).

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

use crate::config::Config;
use crate::core::constants::bullet_tracers;
use crate::core::offsets::trace;
use crate::features::aimbot::forward_from_angles;
use crate::features::no_spread::{estimate_weapon_spread, shared_random_float};
use crate::sdk::buttons;
use crate::sdk::cl_entity::local_player_eye;
use crate::sdk::engine::EngineApi;
use crate::sdk::event_api::EventApi;
use crate::sdk::user_cmd::UserCmd;
use crate::sdk::vector::Vec3;
use crate::sdk::weapons::WeaponSlot;
use crate::system::gl;

#[derive(Clone, Copy)]
struct BulletBeam {
    start: Vec3,
    end: Vec3,
    created_at: f32,
}

#[derive(Clone, Copy)]
struct PendingShot {
    eye: Vec3,
    angles: Vec3,
    cam_right: Vec3,
    seed: u32,
    spread: f32,
    time: f32,
}

struct BeamState {
    beams: VecDeque<BulletBeam>,
    prev_punch: Vec3,
    last_shot_counter: u32,
    last_shot_time: f32,
    pending_shot: Option<PendingShot>,
}

static STATE: OnceLock<Mutex<BeamState>> = OnceLock::new();

fn state() -> &'static Mutex<BeamState> {
    STATE.get_or_init(|| {
        Mutex::new(BeamState {
            beams: VecDeque::with_capacity(bullet_tracers::MAX_BEAMS),
            prev_punch: Vec3::default(),
            last_shot_counter: 0,
            last_shot_time: -1.0,
            pending_shot: None,
        })
    })
}

/// Records a bullet ray when a firearm fires, caching `(eye, cmd.viewangles + 2 * punch, seed, spread)`
/// so 1-tick-delayed `m_iClip` confirmations trace the actual shot vector.
#[allow(clippy::too_many_arguments)]
pub fn on_create_move(
    cfg: &Config,
    cmd: &UserCmd,
    weapon: Option<WeaponSlot>,
    flags: i32,
    speed_2d: f32,
    is_scoped: bool,
    pmove_eye: Vec3,
    can_attack: bool,
    random_seed: u32,
    punch: Vec3,
    api: Option<EngineApi>,
) {
    let Ok(mut st) = state().lock() else {
        return;
    };
    let prev_punch = st.prev_punch;
    let prev_pmag = (prev_punch.x * prev_punch.x + prev_punch.y * prev_punch.y).sqrt();
    let cur_pmag = (punch.x * punch.x + punch.y * punch.y).sqrt();
    let cur_counter = crate::hooks::post_run_cmd::shot_counter();
    let clip_fired = cur_counter != st.last_shot_counter;
    st.last_shot_counter = cur_counter;
    st.prev_punch = punch;

    if !cfg.visuals.bullet_tracers.value {
        st.pending_shot = None;
        return;
    }
    let Some(slot) = weapon else {
        st.pending_shot = None;
        return;
    };
    let Some(engine) = api else {
        return;
    };
    let Some(ev) = EventApi::from_engine(engine) else {
        return;
    };
    let now = engine.client_time().unwrap_or(0.0);

    let live_eye = if pmove_eye.x != 0.0 || pmove_eye.y != 0.0 || pmove_eye.z != 0.0 {
        pmove_eye
    } else if let Some(fallback) = local_player_eye(engine) {
        fallback
    } else {
        return;
    };

    // GoldSrc server adds `2 * punchangle` to `cmd.viewangles`.
    let server_angles = Vec3::new(
        (cmd.viewangles.x + punch.x * 2.0).clamp(-89.0, 89.0),
        cmd.viewangles.y + punch.y * 2.0,
        0.0,
    );
    let (_, live_right) = crate::hooks::calc_refdef::last_camera_basis();
    let eff_spread = estimate_weapon_spread(
        slot,
        flags,
        speed_2d,
        crate::features::no_spread::current_shots_fired(),
        is_scoped,
    );

    let attacking = (cmd.buttons & buttons::IN_ATTACK) != 0 && can_attack;
    if attacking {
        st.pending_shot = Some(PendingShot {
            eye: live_eye,
            angles: server_angles,
            cam_right: live_right,
            seed: random_seed,
            spread: eff_spread,
            time: now,
        });
    }

    let punch_fired =
        attacking && cur_pmag > prev_pmag + 0.35 && (now - st.last_shot_time) >= 0.065;
    if !(clip_fired || punch_fired) {
        return;
    }
    st.last_shot_time = now;

    let (eye, shot_angles, cam_right, shot_seed, shot_spread) = match st.pending_shot.take() {
        Some(p) if now >= p.time && (now - p.time) <= 0.12 => {
            (p.eye, p.angles, p.cam_right, p.seed, p.spread)
        }
        _ if attacking => (live_eye, server_angles, live_right, random_seed, eff_spread),
        _ => return,
    };

    let mut fwd = forward_from_angles(shot_angles);
    // When NoSpread is OFF, apply GoldSrc's real forward spread deflection so the tracer
    // matches the actual spread-shifted bullet impact rather than a laser-straight line.
    if shot_spread > 1e-5 && shot_seed != 0 {
        let sx = (shared_random_float(shot_seed + 1, -0.5, 0.5)
            + shared_random_float(shot_seed + 2, -0.5, 0.5))
            * shot_spread;
        let sy = (shared_random_float(shot_seed + 3, -0.5, 0.5)
            + shared_random_float(shot_seed + 4, -0.5, 0.5))
            * shot_spread;
        let (sp, cp) = shot_angles.x.to_radians().sin_cos();
        let (syaw, cyaw) = shot_angles.y.to_radians().sin_cos();
        let right = Vec3::new(syaw, -cyaw, 0.0);
        let up = Vec3::new(sp * cyaw, sp * syaw, cp);
        if let Some(deflected) = fwd.add(right.scale(sx)).add(up.scale(sy)).normalized() {
            fwd = deflected;
        }
    }
    let up = Vec3::new(0.0, 0.0, 1.0);
    let start = eye
        .add(fwd.scale(10.0))
        .add(cam_right.scale(3.0))
        .add(up.scale(-2.5));

    let far = eye.add(fwd.scale(bullet_tracers::TRACE_DIST));
    ev.set_trace_hull(trace::HULL_POINT);
    let end = ev
        .player_trace(eye, far, trace::PM_GLASS_IGNORE, trace::NO_IGNORE_ENT)
        .map(|tr| tr.endpos)
        .unwrap_or(far);

    if st.beams.len() >= bullet_tracers::MAX_BEAMS {
        st.beams.pop_front();
    }
    st.beams.push_back(BulletBeam {
        start,
        end,
        created_at: now,
    });
}

#[inline]
fn draw_soft_beam(start: Vec3, end: Vec3, side: Vec3, half_w: f32, center_rgba: [f32; 4]) {
    let edge_rgba = [center_rgba[0], center_rgba[1], center_rgba[2], 0.0];
    let s0 = [start.x, start.y, start.z];
    let e0 = [end.x, end.y, end.z];
    let off = side.scale(half_w);
    let sp = start.add(off);
    let ep = end.add(off);
    let sm = start.sub(off);
    let em = end.sub(off);

    gl::draw_3d_quad([
        (s0, center_rgba),
        (e0, center_rgba),
        ([ep.x, ep.y, ep.z], edge_rgba),
        ([sp.x, sp.y, sp.z], edge_rgba),
    ]);
    gl::draw_3d_quad([
        (s0, center_rgba),
        (e0, center_rgba),
        ([em.x, em.y, em.z], edge_rgba),
        ([sm.x, sm.y, sm.z], edge_rgba),
    ]);
}

/// Renders active bullet tracers as 3D camera-billboarded additive beams.
pub fn render_3d(cfg: &Config, engfuncs: usize) {
    if !cfg.visuals.bullet_tracers.value {
        if let Ok(mut st) = state().lock() {
            st.beams.clear();
        }
        return;
    }
    let Some(api) = EngineApi::from_addr(engfuncs) else {
        return;
    };
    let now = api.client_time().unwrap_or(0.0);
    let lifetime = cfg
        .visuals
        .bullet_tracer_lifetime
        .effective_value()
        .max(0.1);

    let Ok(mut st) = state().lock() else {
        return;
    };
    while let Some(&b) = st.beams.front() {
        if now < b.created_at || (now - b.created_at) > lifetime {
            st.beams.pop_front();
        } else {
            break;
        }
    }
    if st.beams.is_empty() {
        return;
    }

    let (cam_fwd, _) = crate::hooks::calc_refdef::last_camera_basis();
    let col = cfg.visuals.bullet_tracer_color;
    let mut impact_lines = Vec::with_capacity(st.beams.len() * 3);

    for beam in &st.beams {
        let age = ((now - beam.created_at) / lifetime).clamp(0.0, 1.0);
        let fade = (1.0 - age) * (1.0 - age);
        let a = col[3] * fade;

        let dir = beam.end.sub(beam.start);
        let len = dir.length_3d();
        if len < 1.0 {
            continue;
        }
        let dir_n = dir.scale(1.0 / len);
        let mut side = dir_n.cross(cam_fwd);
        let slen = side.length_3d();
        if slen < 1e-4 {
            side = dir_n.cross(Vec3::new(0.0, 0.0, 1.0));
        }
        let slen = side.length_3d().max(1e-4);
        side = side.scale(1.0 / slen);

        draw_soft_beam(
            beam.start,
            beam.end,
            side,
            3.2,
            [col[0], col[1], col[2], a * 0.45],
        );
        draw_soft_beam(
            beam.start,
            beam.end,
            side,
            0.75,
            [
                (col[0] + 0.4).min(1.0),
                (col[1] + 0.4).min(1.0),
                (col[2] + 0.4).min(1.0),
                a * 0.95,
            ],
        );

        let r = 3.2;
        let e = beam.end;
        let ic = [col[0], col[1], col[2], a * 0.85];
        impact_lines.push(([e.x - r, e.y, e.z], [e.x + r, e.y, e.z], ic));
        impact_lines.push(([e.x, e.y - r, e.z], [e.x, e.y + r, e.z], ic));
        impact_lines.push(([e.x, e.y, e.z - r], [e.x, e.y, e.z + r], ic));
    }

    gl::draw_3d_lines(&impact_lines, 1.8);
}
