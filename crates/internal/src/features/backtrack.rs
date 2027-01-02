//! GoldSrc Backtrack (up to 400 ms, all hitboxes) + historical origin lookup for model ghost chams.

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

use crate::config::Config;
use crate::core::constants::{backtrack, rage};
use crate::features::aimbot::forward_from_angles;
use crate::features::targeting::{HitboxMask, TargetBox, collect_target_boxes};
use crate::sdk::buttons;
use crate::sdk::cl_entity::{collect_players, interpolate_position_history, local_player_eye};
use crate::sdk::engine::EngineApi;
use crate::sdk::user_cmd::UserCmd;
use crate::sdk::vector::Vec3;

#[derive(Clone, Copy, Debug)]
pub struct LagCompParams {
    pub latency: f64,
    pub sv_unlag: bool,
    pub cl_lw: bool,
    pub cl_lc: bool,
    pub sv_maxunlag: f64,
    pub sv_unlagpush: f64,
    pub cl_updaterate: f64,
}

impl Default for LagCompParams {
    fn default() -> Self {
        Self {
            latency: 0.0,
            sv_unlag: true,
            cl_lw: true,
            cl_lc: true,
            sv_maxunlag: backtrack::DEFAULT_SV_MAXUNLAG,
            sv_unlagpush: 0.0,
            cl_updaterate: backtrack::DEFAULT_CL_UPDATERATE,
        }
    }
}

impl LagCompParams {
    pub fn from_engine(api: EngineApi) -> Self {
        let mut p = Self {
            latency: api.net_latency().unwrap_or(0.0),
            ..Self::default()
        };
        if let Some(v) = api.cvar_value("sv_unlag") {
            p.sv_unlag = v != 0.0;
        }
        if let Some(v) = api.cvar_value("cl_lw") {
            p.cl_lw = v != 0.0;
        }
        if let Some(v) = api.cvar_value("cl_lc") {
            p.cl_lc = v != 0.0;
        }
        if let Some(v) = api.cvar_value("sv_maxunlag") {
            p.sv_maxunlag = v.max(0.0) as f64;
        }
        if let Some(v) = api.cvar_value("sv_unlagpush") {
            p.sv_unlagpush = v as f64;
        }
        if let Some(v) = api.cvar_value("cl_updaterate") {
            p.cl_updaterate = v.max(backtrack::MIN_CL_UPDATERATE as f32) as f64;
        }
        p
    }
}

#[inline]
pub fn effective_correct_secs(params: &LagCompParams) -> f64 {
    let mut correct = params.latency.clamp(0.0, backtrack::MAX_LATENCY_SECS);
    if params.sv_maxunlag > 0.0 {
        correct = correct.min(params.sv_maxunlag);
    }
    correct
}

/// Maps a stored `record_time` to the GoldSrc `cmd.lerp_msec` needed for the server to rewind to
/// `record_time` under `targettime = now - correct - interptime + sv_unlagpush`.
/// Returns `None` when lag compensation is disabled or `interptime` falls outside `[1/cl_updaterate, min(max_ms, 100ms)]`.
pub fn lerp_msec_for_record_time(
    now: f32,
    record_time: f32,
    params: &LagCompParams,
    max_ms: f32,
) -> Option<i16> {
    if !params.sv_unlag || !params.cl_lw || !params.cl_lc {
        return None;
    }
    let correct = effective_correct_secs(params);
    let update_interval = 1.0 / params.cl_updaterate.max(backtrack::MIN_CL_UPDATERATE);
    let max_interp = (max_ms.clamp(0.0, backtrack::MAX_BACKTRACK_MS) as f64 * 0.001)
        .clamp(update_interval, backtrack::MAX_INTERP_SECS);
    let interptime = (now as f64 - correct + params.sv_unlagpush) - record_time as f64;
    if !(update_interval..=max_interp).contains(&interptime) {
        return None;
    }
    Some(
        (interptime * 1000.0)
            .round()
            .clamp(0.0, backtrack::MAX_BACKTRACK_MS as f64) as i16,
    )
}

#[derive(Clone, Debug)]
pub struct BacktrackRecord {
    pub time: f32,
    pub origin: Vec3,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub points: Vec<Vec3>,
}

#[derive(Clone, Debug)]
struct StoredRecord {
    rec: BacktrackRecord,
    boxes: Vec<TargetBox>,
}

static HISTORY: OnceLock<Mutex<Vec<VecDeque<StoredRecord>>>> = OnceLock::new();
static LAST_PARAMS: OnceLock<Mutex<LagCompParams>> = OnceLock::new();

fn last_params() -> &'static Mutex<LagCompParams> {
    LAST_PARAMS.get_or_init(|| Mutex::new(LagCompParams::default()))
}

fn current_params() -> LagCompParams {
    last_params().lock().map(|g| *g).unwrap_or_default()
}

fn history() -> &'static Mutex<Vec<VecDeque<StoredRecord>>> {
    HISTORY.get_or_init(|| {
        let mut slots = Vec::with_capacity(backtrack::MAX_PLAYERS);
        for _ in 0..backtrack::MAX_PLAYERS {
            slots.push(VecDeque::with_capacity(backtrack::MAX_RECORDS_PER_PLAYER));
        }
        Mutex::new(slots)
    })
}

fn best_record_in<'a>(
    records: impl IntoIterator<Item = &'a BacktrackRecord>,
    eye: Vec3,
    aim_dir: Vec3,
    now: f32,
    max_ms: f32,
    params: Option<&LagCompParams>,
    best: &mut Option<(f32, i16)>,
) {
    let max_secs = (max_ms.clamp(0.0, backtrack::MAX_BACKTRACK_MS)) * 0.001;
    for rec in records {
        let lerp = if let Some(p) = params {
            let Some(l) = lerp_msec_for_record_time(now, rec.time, p, max_ms) else {
                continue;
            };
            l
        } else {
            let age = now - rec.time;
            if !(0.0..=max_secs).contains(&age) {
                continue;
            }
            (age * 1000.0).round().clamp(0.0, backtrack::MAX_BACKTRACK_MS) as i16
        };
        for &pt in &rec.points {
            let Some(dir) = pt.sub(eye).normalized() else {
                continue;
            };
            let fov = aim_dir.dot(dir).clamp(-1.0, 1.0).acos().to_degrees();
            if fov <= backtrack::MAX_BACKTRACK_FOV_DEG && best.is_none_or(|(best_fov, _)| fov < best_fov) {
                *best = Some((fov, lerp));
            }
        }
    }
}

/// Computes the best `lerp_msec` rewind (in ms, up to 400 ms) across all hitbox points of each
/// historical record relative to `eye` and `aim_dir` within `max_ms`.
pub fn select_best_lerp_msec(
    records: &[BacktrackRecord],
    eye: Vec3,
    aim_dir: Vec3,
    now: f32,
    max_ms: f32,
) -> Option<i16> {
    let mut best: Option<(f32, i16)> = None;
    best_record_in(records.iter(), eye, aim_dir, now, max_ms, None, &mut best);
    best.map(|(_, lerp)| lerp)
}

/// Same as `select_best_lerp_msec`, using GoldSrc `LagCompParams` (`latency`, `sv_maxunlag`,
/// `sv_unlagpush`, `cl_updaterate`) to compute the exact server-accepted `cmd.lerp_msec`.
pub fn select_best_lerp_msec_with(
    records: &[BacktrackRecord],
    eye: Vec3,
    aim_dir: Vec3,
    now: f32,
    max_ms: f32,
    params: &LagCompParams,
) -> Option<i16> {
    let mut best: Option<(f32, i16)> = None;
    best_record_in(
        records.iter(),
        eye,
        aim_dir,
        now,
        max_ms,
        Some(params),
        &mut best,
    );
    best.map(|(_, lerp)| lerp)
}

/// Records current enemy hitboxes (all body groups) into the rolling backtrack history table.
pub fn record_players(
    cfg: &Config,
    engfuncs_addr: usize,
    extra_info_addr: usize,
    studio_iface_addr: usize,
) {
    if !cfg.combat.backtrack.value {
        return;
    }
    let Some(api) = EngineApi::from_addr(engfuncs_addr) else {
        return;
    };
    if api.max_clients() <= 0 {
        return;
    }
    let Some(now) = api.client_time() else {
        return;
    };

    let params = LagCompParams::from_engine(api);
    if let Ok(mut lp) = last_params().lock() {
        *lp = params;
    }

    let players = collect_players(api, extra_info_addr, studio_iface_addr);
    let Ok(mut table) = history().lock() else {
        return;
    };

    let all_mask = HitboxMask {
        head: true,
        chest: true,
        stomach: true,
        legs: true,
    };

    for player in &players {
        let idx = player.index as usize;
        if idx == 0 || idx >= backtrack::MAX_PLAYERS {
            continue;
        }
        let buf = &mut table[idx];
        while let Some(front) = buf.front() {
            if now < front.rec.time || (now - front.rec.time) > backtrack::MAX_WINDOW_SECS {
                buf.pop_front();
            } else {
                break;
            }
        }
        if player.dead || player.dormant || player.is_teammate {
            buf.clear();
            continue;
        }
        let boxes = collect_target_boxes(player, all_mask);
        let mut pts: Vec<Vec3> = boxes.iter().map(|b| b.center).collect();
        if pts.is_empty() {
            let o = player.origin;
            pts.push(Vec3::new(o.x, o.y, o.z + 24.0));
            pts.push(Vec3::new(o.x, o.y, o.z + 8.0));
            pts.push(Vec3::new(o.x, o.y, o.z - 8.0));
        }
        if buf.len() >= backtrack::MAX_RECORDS_PER_PLAYER {
            buf.pop_front();
        }
        let ph_origin = api
            .entity_by_index(player.index)
            .and_then(|ent| interpolate_position_history(ent, now))
            .unwrap_or(player.origin);
        buf.push_back(StoredRecord {
            rec: BacktrackRecord {
                time: now,
                origin: ph_origin,
                mins: player.mins,
                maxs: player.maxs,
                points: pts,
            },
            boxes,
        });
    }
}

/// Returns up to `max_samples` evenly spaced historical `(lerp_msec, target_boxes)` entries
/// for `ent_index` inside `[10 ms, max_ms]`.
pub fn records_for_player(
    ent_index: i32,
    max_ms: f32,
    now: f32,
    max_samples: usize,
) -> Vec<(i16, Vec<TargetBox>)> {
    let idx = ent_index as usize;
    if idx == 0 || idx >= backtrack::MAX_PLAYERS || max_samples == 0 {
        return Vec::new();
    }
    let params = current_params();
    let Ok(table) = history().lock() else {
        return Vec::new();
    };
    let buf = &table[idx];
    let valid: Vec<(i16, &StoredRecord)> = buf
        .iter()
        .filter_map(|s| {
            if s.boxes.is_empty() {
                return None;
            }
            let lerp = lerp_msec_for_record_time(now, s.rec.time, &params, max_ms)?;
            Some((lerp, s))
        })
        .collect();
    if valid.is_empty() {
        return Vec::new();
    }
    let count = valid.len();
    let step = (count as f32 / max_samples as f32).max(1.0);
    let mut out = Vec::with_capacity(max_samples.min(count));
    let mut i = 0.0f32;
    while (i as usize) < count && out.len() < max_samples {
        let (lerp, s) = valid[i as usize];
        out.push((lerp, s.boxes.clone()));
        i += step;
    }
    out
}

/// Rewinds `cmd.lerp_msec` when firing along `cmd.viewangles + punch * 2.0`, preserving any
/// `cmd.lerp_msec` already chosen by Ragebot/Aimbot/Triggerbot.
pub fn apply_lerp(cfg: &Config, cmd: &mut UserCmd, punch: Vec3, engfuncs_addr: usize) {
    if !cfg.combat.backtrack.value || cmd.lerp_msec != 0 || (cmd.buttons & buttons::IN_ATTACK) == 0
    {
        return;
    }
    let Some(api) = EngineApi::from_addr(engfuncs_addr) else {
        return;
    };
    let Some(now) = api.client_time() else {
        return;
    };
    let Some(eye) = local_player_eye(api) else {
        return;
    };
    let Ok(table) = history().lock() else {
        return;
    };

    let server_angles = Vec3::new(
        (cmd.viewangles.x + punch.x * 2.0).clamp(rage::MIN_AIM_PITCH, rage::MAX_AIM_PITCH),
        cmd.viewangles.y + punch.y * 2.0,
        0.0,
    );
    let aim_dir = forward_from_angles(server_angles);
    let max_ms = cfg.combat.backtrack_ms.effective_value();
    let params = current_params();
    let mut best: Option<(f32, i16)> = None;
    for buf in table.iter() {
        best_record_in(
            buf.iter().map(|s| &s.rec),
            eye,
            aim_dir,
            now,
            max_ms,
            Some(&params),
            &mut best,
        );
    }
    if let Some((_, lerp)) = best {
        cmd.lerp_msec = lerp;
    }
}

/// Records current enemy hitboxes (all body groups) and rewinds `cmd.lerp_msec` when firing.
pub fn run(
    cfg: &Config,
    cmd: &mut UserCmd,
    punch: Vec3,
    engfuncs_addr: usize,
    extra_info_addr: usize,
    studio_iface_addr: usize,
) {
    record_players(cfg, engfuncs_addr, extra_info_addr, studio_iface_addr);
    apply_lerp(cfg, cmd, punch, engfuncs_addr);
}

/// Returns the oldest reachable historical world origin for `ent_index` inside `max_ms`.
pub fn oldest_origin(ent_index: i32, max_ms: f32, now: f32) -> Option<Vec3> {
    let idx = ent_index as usize;
    if idx == 0 || idx >= backtrack::MAX_PLAYERS {
        return None;
    }
    let params = current_params();
    let table = history().lock().ok()?;
    let buf = &table[idx];
    buf.iter()
        .find(|r| lerp_msec_for_record_time(now, r.rec.time, &params, max_ms).is_some())
        .map(|r| r.rec.origin)
}
