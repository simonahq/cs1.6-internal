//! GoldSrc `cl_entity_s` and CS 1.6 `extra_player_info_t` 32-bit ABI readers.

use std::sync::{Mutex, OnceLock};

use crate::core::constants::visibility;
use crate::core::offsets::{cl_entity, entity_state, extra_info, model, trace};
use crate::sdk::engine::EngineApi;
use crate::sdk::event_api::EventApi;
use crate::sdk::studio::{self, EngineStudioApi, WorldHitbox};
use crate::sdk::vector::Vec3;

#[derive(Debug, Clone)]
pub struct PlayerSnapshot {
    pub index: i32,
    pub name: String,
    pub origin: Vec3,
    pub ducking: bool,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub is_teammate: bool,
    pub dead: bool,
    pub health: i32,
    pub hitboxes: Vec<WorldHitbox>,
    pub dormant: bool,
    pub alpha: f32,
    pub weapon: String,
    pub has_c4: bool,
    pub dormant_age: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropKind {
    Weapon,
    Grenade,
    Bomb,
    DefuseKit,
    Item,
}

#[derive(Debug, Clone)]
pub struct WorldDrop {
    pub kind: DropKind,
    pub label: String,
    pub origin: Vec3,
}

#[derive(Clone, Default)]
struct DormantSlot {
    last_seen: f32,
    snapshot: Option<PlayerSnapshot>,
}

static DORMANT_CACHE: OnceLock<Mutex<Vec<DormantSlot>>> = OnceLock::new();
static SOUND_RINGS: OnceLock<Mutex<Vec<SoundRing>>> = OnceLock::new();

#[derive(Clone, Copy)]
struct SoundRing {
    origin: Vec3,
    is_teammate: bool,
    created_at: f32,
}

fn dormant_cache() -> &'static Mutex<Vec<DormantSlot>> {
    DORMANT_CACHE.get_or_init(|| Mutex::new(vec![DormantSlot::default(); visibility::MAX_PLAYER_SLOTS]))
}

fn sound_rings() -> &'static Mutex<Vec<SoundRing>> {
    SOUND_RINGS.get_or_init(|| Mutex::new(Vec::with_capacity(visibility::MAX_SOUND_RINGS)))
}

/// Appends a world-space sound ring event (pruning oldest when at capacity).
pub fn record_sound_ring(origin: Vec3, is_teammate: bool, now: f32) {
    if !(origin.x.is_finite() && origin.y.is_finite() && origin.z.is_finite())
        || (origin.x == 0.0 && origin.y == 0.0 && origin.z == 0.0)
    {
        return;
    }
    if let Ok(mut rings) = sound_rings().lock() {
        if rings.len() >= visibility::MAX_SOUND_RINGS {
            rings.remove(0);
        }
        rings.push(SoundRing {
            origin,
            is_teammate,
            created_at: now,
        });
    }
}

/// Returns active sound rings as `(origin, is_teammate, progress_0_to_1)` and prunes expired ones.
pub fn collect_sound_rings(now: f32) -> Vec<(Vec3, bool, f32)> {
    let Ok(mut rings) = sound_rings().lock() else {
        return Vec::new();
    };
    rings.retain(|r| now >= r.created_at && (now - r.created_at) < visibility::SOUND_RING_LIFETIME_SECS);
    rings
        .iter()
        .map(|r| {
            let progress = ((now - r.created_at) / visibility::SOUND_RING_LIFETIME_SECS).clamp(0.0, 1.0);
            (r.origin, r.is_teammate, progress)
        })
        .collect()
}

/// Updates the dormant player cache and records a sound ring from `S_StartDynamicSound`.
pub fn on_dynamic_sound(
    entnum: i32,
    origin: Vec3,
    engfuncs_addr: usize,
    extra_info_addr: usize,
    studio_iface_addr: usize,
) {
    if !(origin.x.is_finite() && origin.y.is_finite() && origin.z.is_finite())
        || (origin.x == 0.0 && origin.y == 0.0 && origin.z == 0.0)
    {
        return;
    }
    let Some(api) = EngineApi::from_addr(engfuncs_addr) else {
        return;
    };
    let max_clients = api.max_clients();
    let local_idx = local_player_index(api);
    if !(1..=max_clients).contains(&entnum) || entnum == local_idx {
        return;
    }
    let (team, dead, health) = unsafe { read_extra_info(extra_info_addr, entnum) };
    if dead {
        return;
    }
    let local_team = player_team(extra_info_addr, local_idx);
    let is_teammate = local_team != 0 && team == local_team;
    let client_time = EngineStudioApi::from_addr(studio_iface_addr)
        .and_then(|s| s.get_times())
        .map(|(_, current, _)| current as f32)
        .filter(|t| t.is_finite() && *t > 0.0)
        .or_else(|| api.client_time())
        .unwrap_or(0.0);

    let mins = Vec3::new(
        origin.x - visibility::DEFAULT_HULL_HALF_W,
        origin.y - visibility::DEFAULT_HULL_HALF_W,
        origin.z - visibility::DEFAULT_HULL_HALF_Z,
    );
    let maxs = Vec3::new(
        origin.x + visibility::DEFAULT_HULL_HALF_W,
        origin.y + visibility::DEFAULT_HULL_HALF_W,
        origin.z + visibility::DEFAULT_HULL_HALF_Z,
    );
    if let Ok(mut cache) = dormant_cache().lock() {
        let slot = &mut cache[entnum as usize];
        slot.last_seen = client_time;
        if let Some(ref mut snap) = slot.snapshot {
            snap.origin = origin;
            snap.is_teammate = is_teammate;
            snap.health = health;
            snap.mins = mins;
            snap.maxs = maxs;
            snap.hitboxes.clear();
        } else {
            slot.snapshot = Some(PlayerSnapshot {
                index: entnum,
                name: api.player_name(entnum).unwrap_or_default(),
                origin,
                ducking: false,
                mins,
                maxs,
                is_teammate,
                dead: false,
                health,
                hitboxes: Vec::new(),
                dormant: true,
                alpha: 1.0,
                weapon: String::new(),
                has_c4: false,
                dormant_age: 0.0,
            });
        }
    }
    record_sound_ring(origin, is_teammate, client_time);
}

#[inline]
unsafe fn read_i16(base: *const u8, offset: usize) -> i16 {
    unsafe { base.add(offset).cast::<i16>().read_unaligned() }
}

#[inline]
unsafe fn read_i32(base: *const u8, offset: usize) -> i32 {
    unsafe { base.add(offset).cast::<i32>().read_unaligned() }
}

#[inline]
unsafe fn read_u8(base: *const u8, offset: usize) -> u8 {
    unsafe { base.add(offset).read() }
}

#[inline]
unsafe fn read_vec3(base: *const u8, offset: usize) -> Vec3 {
    let p = unsafe { base.add(offset) };
    Vec3::new(
        unsafe { p.cast::<f32>().read_unaligned() },
        unsafe { p.add(4).cast::<f32>().read_unaligned() },
        unsafe { p.add(8).cast::<f32>().read_unaligned() },
    )
}

unsafe fn read_extra_info(base_addr: usize, idx: i32) -> (i16, bool, i32) {
    if base_addr == 0 || !(0..=64).contains(&idx) {
        return (0, false, 100);
    }
    let entry = (base_addr + (idx as usize) * extra_info::STRIDE) as *const u8;
    let team = unsafe { read_i16(entry, extra_info::TEAMNUMBER) };
    let dead = unsafe { read_u8(entry, extra_info::DEAD) } != 0;
    let raw_health = unsafe { read_i32(entry, extra_info::HEALTH) };
    let health = if dead {
        0
    } else if (1..=100).contains(&raw_health) {
        raw_health
    } else {
        100
    };
    (team, dead, health)
}

/// Reads a non-zero world origin from `ent->origin`, falling back to `curstate.origin`.
fn read_nonzero_origin(ent: *const u8) -> Option<Vec3> {
    let mut origin = unsafe { read_vec3(ent, cl_entity::ORIGIN) };
    if origin.x == 0.0 && origin.y == 0.0 && origin.z == 0.0 {
        origin = unsafe { read_vec3(ent, cl_entity::CURSTATE + entity_state::ORIGIN) };
    }
    (origin.x != 0.0 || origin.y != 0.0 || origin.z != 0.0).then_some(origin)
}

/// Reads the null-terminated model name referenced by `ent->model`.
unsafe fn read_entity_model_name<'a>(ent: *const u8) -> Option<&'a str> {
    let model_ptr = unsafe { ent.add(cl_entity::MODEL).cast::<usize>().read_unaligned() } as *const u8;
    if model_ptr.is_null() {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(model_ptr, model::NAME_MAX) };
    let len = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    std::str::from_utf8(&bytes[..len]).ok()
}

/// Iterates non-player world entities in PVS, invoking `f(index, model_name, origin)`.
/// Stops early when `f` returns `true`.
fn for_each_world_entity(
    api: EngineApi,
    max_idx: i32,
    max_msg_delta: i32,
    mut f: impl FnMut(i32, &str, Option<Vec3>) -> bool,
) {
    let max_clients = api.max_clients();
    let Some(local) = api.local_player() else {
        return;
    };
    let local_msg = unsafe { read_i32(local, cl_entity::CURSTATE_MESSAGENUM) };
    let start = (max_clients + 1).max(visibility::WORLD_ENTITY_START);

    for idx in start..=max_idx {
        let Some(ent) = api.entity_by_index(idx) else {
            continue;
        };
        if unsafe { read_i32(ent, cl_entity::PLAYER) } != 0 {
            continue;
        }
        let msg = unsafe { read_i32(ent, cl_entity::CURSTATE_MESSAGENUM) };
        if (local_msg - msg).abs() > max_msg_delta {
            continue;
        }
        let Some(name) = (unsafe { read_entity_model_name(ent) }) else {
            continue;
        };
        let origin = read_nonzero_origin(ent);
        if f(idx, name, origin) {
            return;
        }
    }
}

#[inline]
fn ends_with_ascii_ci(s: &str, suffix: &str) -> bool {
    s.len() >= suffix.len()
        && s.as_bytes()[s.len() - suffix.len()..].eq_ignore_ascii_case(suffix.as_bytes())
}

/// Reads the local player's world origin from `ent->origin`, falling back to `curstate.origin`.
pub fn local_player_origin(api: EngineApi) -> Option<Vec3> {
    read_nonzero_origin(api.local_player()?)
}

/// Returns the local player entity index, or 0 when unavailable.
pub fn local_player_index(api: EngineApi) -> i32 {
    api.local_player()
        .map(|local| unsafe { read_i32(local, cl_entity::INDEX) })
        .unwrap_or(0)
}

/// Returns the team number stored in `g_PlayerExtraInfo` for `idx`.
pub fn player_team(extra_info_addr: usize, idx: i32) -> i16 {
    unsafe { read_extra_info(extra_info_addr, idx).0 }
}

/// Returns `true` when the local player is dead, unassigned, or spectating.
pub fn is_local_player_spectating(api: EngineApi, extra_info_addr: usize) -> bool {
    let Some(local) = api.local_player() else {
        return true;
    };
    let local_idx = unsafe { read_i32(local, cl_entity::INDEX) };
    if local_idx <= 0 {
        return true;
    }
    let iuser1 = unsafe { read_i32(local, cl_entity::CURSTATE + entity_state::IUSER1) };
    if iuser1 != 0 || api.is_player_spectator(local_idx) {
        return true;
    }
    if extra_info_addr != 0 {
        let (team, dead, _) = unsafe { read_extra_info(extra_info_addr, local_idx) };
        if dead || (team != 1 && team != 2) {
            return true;
        }
    }
    false
}

/// Reads the local player's first-person viewmodel name (`models/v_*.mdl`).
pub fn local_viewmodel_name(api: EngineApi) -> Option<String> {
    let vm = api.view_model()?;
    unsafe { read_entity_model_name(vm) }.map(str::to_owned)
}

/// Returns whether `g_PlayerExtraInfo` marks player `idx` as dead.
pub fn player_dead(extra_info_addr: usize, idx: i32) -> bool {
    unsafe { read_extra_info(extra_info_addr, idx).1 }
}

/// Returns the local player's eye position (origin + viewheight).
pub fn local_player_eye(api: EngineApi) -> Option<Vec3> {
    let origin = local_player_origin(api)?;
    let view_offset = EventApi::from_engine(api)
        .and_then(|ev| ev.local_player_viewheight())
        .unwrap_or(Vec3::new(0.0, 0.0, visibility::DEFAULT_VIEWHEIGHT_Z));
    Some(origin.add(view_offset))
}

/// Traces from the eye to `point` against world geometry (`PM_WORLD_ONLY`).
pub fn is_point_visible(eye: Vec3, point: Vec3, event_api: Option<EventApi>) -> bool {
    let Some(ev) = event_api else {
        return true;
    };
    ev.set_trace_hull(trace::HULL_POINT);
    let Some(tr) = ev.player_trace(eye, point, trace::PM_WORLD_ONLY, trace::NO_IGNORE_ENT) else {
        return true;
    };
    tr.startsolid == 0 && tr.fraction >= visibility::WALL_CLEAR_FRACTION
}

/// Builds a world-space AABB from the entity's studio hitboxes, falling back to model/state bounds.
fn bounds_from_hitboxes(ent: *const u8, hitboxes: &[WorldHitbox]) -> Option<(Vec3, Vec3)> {
    if !hitboxes.is_empty() {
        let mut mins = Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
        let mut maxs = Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
        for hb in hitboxes {
            mins.x = mins.x.min(hb.mins.x);
            mins.y = mins.y.min(hb.mins.y);
            mins.z = mins.z.min(hb.mins.z);
            maxs.x = maxs.x.max(hb.maxs.x);
            maxs.y = maxs.y.max(hb.maxs.y);
            maxs.z = maxs.z.max(hb.maxs.z);
        }
        if mins.x.is_finite() && maxs.x.is_finite() {
            return Some((mins, maxs));
        }
    }
    studio::model_bounds_for_entity(ent)
}

fn resolve_dormant_player(
    slot: &mut DormantSlot,
    client_time: f32,
    is_teammate: bool,
    health: i32,
) -> Option<PlayerSnapshot> {
    let prev = slot.snapshot.as_ref()?;
    let age = (client_time - slot.last_seen).max(0.0);
    if client_time > 0.0 && (client_time < slot.last_seen || age >= visibility::DORMANT_FADE_SECS) {
        slot.snapshot = None;
        return None;
    }
    let mut faded = prev.clone();
    faded.is_teammate = is_teammate;
    faded.health = health;
    faded.dormant = true;
    faded.dormant_age = age;
    faded.alpha = if client_time > 0.0 {
        (1.0 - age / visibility::DORMANT_FADE_SECS).clamp(0.15, 0.85)
    } else {
        0.85
    };
    Some(faded)
}

#[allow(clippy::too_many_arguments)]
fn build_live_player_snapshot(
    api: EngineApi,
    studio_api: Option<EngineStudioApi>,
    ent: *const u8,
    idx: i32,
    client_time: f32,
    is_teammate: bool,
    health: i32,
    prev_has_c4: bool,
) -> Option<PlayerSnapshot> {
    let origin = read_nonzero_origin(ent)?;

    let player_info = studio_api
        .map(|s| s.player_info(idx - 1))
        .unwrap_or(std::ptr::null());
    // Per-tick exact bone solve: aim geometry is never served from a render-frame cache.
    let hitboxes = studio::world_hitboxes(ent, player_info, client_time);
    let (mins, maxs) = bounds_from_hitboxes(ent, &hitboxes).unwrap_or_else(|| {
        let cmin = unsafe { read_vec3(ent, cl_entity::CURSTATE + entity_state::MINS) };
        let cmax = unsafe { read_vec3(ent, cl_entity::CURSTATE + entity_state::MAXS) };
        let (local_min, local_max) = if cmax.x > cmin.x && cmax.z > cmin.z {
            (cmin, cmax)
        } else {
            (
                Vec3::new(
                    -visibility::DEFAULT_HULL_HALF_W,
                    -visibility::DEFAULT_HULL_HALF_W,
                    -visibility::DEFAULT_HULL_HALF_Z,
                ),
                Vec3::new(
                    visibility::DEFAULT_HULL_HALF_W,
                    visibility::DEFAULT_HULL_HALF_W,
                    visibility::DEFAULT_HULL_HALF_Z,
                ),
            )
        };
        (
            Vec3::new(
                origin.x + local_min.x,
                origin.y + local_min.y,
                origin.z + local_min.z,
            ),
            Vec3::new(
                origin.x + local_max.x,
                origin.y + local_max.y,
                origin.z + local_max.z,
            ),
        )
    });

    let ducking = unsafe { read_i32(ent, cl_entity::CURSTATE + entity_state::USEHULL) } == 1;
    let name = api.player_name(idx).unwrap_or_default();
    let weaponmodel = unsafe { read_i32(ent, cl_entity::CURSTATE + entity_state::WEAPONMODEL) };
    let weapon = api
        .model_name_by_index(weaponmodel)
        .and_then(|n| classify_weapon_model(&n))
        .unwrap_or("")
        .to_owned();
    let has_c4 = weapon == "C4" || prev_has_c4;

    Some(PlayerSnapshot {
        index: idx,
        name,
        origin,
        ducking,
        mins,
        maxs,
        is_teammate,
        dead: false,
        health,
        hitboxes,
        dormant: false,
        alpha: 1.0,
        weapon,
        has_c4,
        dormant_age: 0.0,
    })
}

/// Collects all active, non-dormant non-local players via `gEngfuncs` and optional `g_PlayerExtraInfo`.
pub fn collect_players(
    api: EngineApi,
    extra_info_addr: usize,
    studio_iface_addr: usize,
) -> Vec<PlayerSnapshot> {
    let max_clients = api.max_clients();
    if max_clients <= 0 {
        return Vec::new();
    }
    let Some(local) = api.local_player() else {
        return Vec::new();
    };
    let local_idx = unsafe { read_i32(local, cl_entity::INDEX) };
    if local_idx <= 0 || local_idx > max_clients {
        return Vec::new();
    }
    let local_msg = unsafe { read_i32(local, cl_entity::CURSTATE_MESSAGENUM) };
    let (local_team, _, _) = unsafe { read_extra_info(extra_info_addr, local_idx) };
    let studio_api = EngineStudioApi::from_addr(studio_iface_addr);
    let client_time = studio_api
        .and_then(|s| s.get_times())
        .map(|(_, current, _)| current as f32)
        .filter(|t| t.is_finite() && *t > 0.0)
        .or_else(|| api.client_time())
        .unwrap_or(0.0);

    let mut out = Vec::with_capacity(max_clients as usize);
    let mut cache = dormant_cache().lock().ok();
    for idx in 1..=max_clients {
        if idx == local_idx {
            continue;
        }
        let Some(ent) = api.entity_by_index(idx) else {
            continue;
        };
        let is_player = unsafe { read_i32(ent, cl_entity::PLAYER) } != 0;
        if !is_player {
            continue;
        }
        let model = unsafe { ent.add(cl_entity::MODEL).cast::<usize>().read_unaligned() };
        let msg = unsafe { read_i32(ent, cl_entity::CURSTATE_MESSAGENUM) };
        let (team, dead, health) = unsafe { read_extra_info(extra_info_addr, idx) };
        let is_teammate = local_team != 0 && team == local_team;

        if dead {
            if let Some(ref mut slots) = cache {
                slots[idx as usize].snapshot = None;
            }
            continue;
        }

        let in_pvs = model != 0 && (local_msg - msg).abs() <= visibility::PVS_MSG_DELTA;
        if !in_pvs {
            if let Some(ref mut slots) = cache
                && let Some(faded) = resolve_dormant_player(
                    &mut slots[idx as usize],
                    client_time,
                    is_teammate,
                    health,
                )
            {
                out.push(faded);
            }
            continue;
        }

        let prev_has_c4 = cache
            .as_ref()
            .and_then(|slots| slots[idx as usize].snapshot.as_ref())
            .is_some_and(|s| s.has_c4);
        let Some(snap) = build_live_player_snapshot(
            api,
            studio_api,
            ent,
            idx,
            client_time,
            is_teammate,
            health,
            prev_has_c4,
        ) else {
            continue;
        };
        if let Some(ref mut slots) = cache {
            slots[idx as usize] = DormantSlot {
                last_seen: client_time,
                snapshot: Some(snap.clone()),
            };
        }
        out.push(snap);
    }
    out
}

/// Classifies a GoldSrc player/world weapon model (`p_*.mdl`, `w_*.mdl`, `v_*.mdl`) into a
/// compact display label.
pub fn classify_weapon_model(model_name: &str) -> Option<&'static str> {
    let base = model_name.rsplit(['/', '\\']).next()?.to_ascii_lowercase();
    let stem = base
        .strip_prefix("p_")
        .or_else(|| base.strip_prefix("w_"))
        .or_else(|| base.strip_prefix("v_"))
        .unwrap_or(&base)
        .strip_suffix(".mdl")?;
    let label = match stem {
        "ak47" => "AK-47",
        "m4a1" => "M4A1",
        "awp" => "AWP",
        "scout" => "SCOUT",
        "deagle" => "DEAGLE",
        "usp" => "USP",
        "glock18" => "GLOCK",
        "famas" => "FAMAS",
        "galil" => "GALIL",
        "aug" => "AUG",
        "sg552" => "SG552",
        "sg550" => "SG550",
        "g3sg1" => "G3SG1",
        "mp5" => "MP5",
        "p90" => "P90",
        "ump45" => "UMP",
        "mac10" => "MAC10",
        "tmp" => "TMP",
        "m3" => "M3",
        "xm1014" => "XM1014",
        "m249" => "M249",
        "p228" => "P228",
        "fiveseven" => "5-7",
        "elite" => "ELITE",
        "knife" => "KNIFE",
        "hegrenade" => "HE",
        "flashbang" => "FLASH",
        "smokegrenade" => "SMOKE",
        "c4" | "backpack" => "C4",
        "shield" => "SHIELD",
        _ => return None,
    };
    Some(label)
}

/// Classifies a GoldSrc `models/w_*.mdl` world model name into a drop category and display label.
pub fn classify_drop_model(model_name: &str) -> Option<(DropKind, &'static str)> {
    let stem = model_name
        .rsplit(['/', '\\'])
        .next()?
        .strip_prefix("w_")?
        .strip_suffix(".mdl")?;
    let entry = match stem {
        "c4" | "backpack" => (DropKind::Bomb, "C4"),
        "thighpack" => (DropKind::DefuseKit, "Defuse Kit"),
        "hegrenade" => (DropKind::Grenade, "HE"),
        "flashbang" => (DropKind::Grenade, "Flash"),
        "smokegrenade" => (DropKind::Grenade, "Smoke"),
        "kevlar" | "assault" => (DropKind::Item, "Kevlar"),
        "ak47" => (DropKind::Weapon, "AK-47"),
        "m4a1" => (DropKind::Weapon, "M4A1"),
        "awp" => (DropKind::Weapon, "AWP"),
        "deagle" => (DropKind::Weapon, "Deagle"),
        "usp" => (DropKind::Weapon, "USP"),
        "glock18" => (DropKind::Weapon, "Glock"),
        "famas" => (DropKind::Weapon, "FAMAS"),
        "galil" => (DropKind::Weapon, "Galil"),
        "aug" => (DropKind::Weapon, "AUG"),
        "sg552" => (DropKind::Weapon, "SG552"),
        "scout" => (DropKind::Weapon, "Scout"),
        "mp5" => (DropKind::Weapon, "MP5"),
        "p90" => (DropKind::Weapon, "P90"),
        "ump45" => (DropKind::Weapon, "UMP-45"),
        "mac10" => (DropKind::Weapon, "MAC-10"),
        "tmp" => (DropKind::Weapon, "TMP"),
        "m3" => (DropKind::Weapon, "M3"),
        "xm1014" => (DropKind::Weapon, "XM1014"),
        "m249" => (DropKind::Weapon, "M249"),
        "p228" => (DropKind::Weapon, "P228"),
        "fiveseven" => (DropKind::Weapon, "Five-SeveN"),
        "elite" => (DropKind::Weapon, "Dualies"),
        "g3sg1" => (DropKind::Weapon, "G3SG1"),
        "sg550" => (DropKind::Weapon, "SG550"),
        "shield" => (DropKind::Item, "Shield"),
        _ => return None,
    };
    Some(entry)
}

/// Collects active dropped weapons, grenades, C4, defuse kits, and items in the current PVS.
pub fn collect_drops(api: EngineApi) -> Vec<WorldDrop> {
    let mut out = Vec::new();
    for_each_world_entity(
        api,
        visibility::MAX_WORLD_ENTITY_INDEX,
        visibility::DROP_MSG_DELTA,
        |_idx, name, origin| {
            if let Some((kind, label)) = classify_drop_model(name)
                && let Some(origin) = origin
            {
                out.push(WorldDrop {
                    kind,
                    label: label.to_owned(),
                    origin,
                });
            }
            false
        },
    );
    out
}

/// Collects display names of players currently spectating the local player (`iuser2 == local_idx`).
pub fn collect_spectators(api: EngineApi) -> Vec<String> {
    let Some(local) = api.local_player() else {
        return Vec::new();
    };
    let local_idx = unsafe { read_i32(local, cl_entity::INDEX) };
    if local_idx <= 0 {
        return Vec::new();
    }
    let local_msg = unsafe { read_i32(local, cl_entity::CURSTATE_MESSAGENUM) };
    let max_clients = api.max_clients().clamp(0, 64);

    let mut out = Vec::new();
    for idx in 1..=max_clients {
        if idx == local_idx {
            continue;
        }
        let Some(ent) = api.entity_by_index(idx) else {
            continue;
        };
        let msg = unsafe { read_i32(ent, cl_entity::CURSTATE_MESSAGENUM) };
        if (local_msg - msg).abs() > visibility::SPECTATOR_MSG_DELTA {
            continue;
        }
        let iuser1 = unsafe { read_i32(ent, cl_entity::CURSTATE + entity_state::IUSER1) };
        let iuser2 = unsafe { read_i32(ent, cl_entity::CURSTATE + entity_state::IUSER2) };
        if iuser1 != 0 && iuser2 == local_idx {
            let name = api
                .player_name(idx)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("Player #{idx}"));
            out.push(name);
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThrownGrenadeKind {
    He,
    Flash,
    Smoke,
}

#[derive(Debug, Clone, Copy)]
pub struct ThrownGrenade {
    pub index: i32,
    pub kind: ThrownGrenadeKind,
    pub origin: Vec3,
}

/// Collects active grenade world entities (`w_hegrenade`/`w_flashbang`/`w_smokegrenade`) in PVS.
pub fn collect_thrown_grenades(api: EngineApi) -> Vec<ThrownGrenade> {
    let mut out = Vec::new();
    for_each_world_entity(
        api,
        visibility::MAX_GRENADE_ENTITY_INDEX,
        visibility::GRENADE_MSG_DELTA,
        |idx, name, origin| {
            let kind = if ends_with_ascii_ci(name, "w_hegrenade.mdl") {
                ThrownGrenadeKind::He
            } else if ends_with_ascii_ci(name, "w_flashbang.mdl") {
                ThrownGrenadeKind::Flash
            } else if ends_with_ascii_ci(name, "w_smokegrenade.mdl") {
                ThrownGrenadeKind::Smoke
            } else {
                return false;
            };
            if let Some(origin) = origin {
                out.push(ThrownGrenade {
                    index: idx,
                    kind,
                    origin,
                });
            }
            false
        },
    );
    out
}

/// Interpolates a player's `cl_entity_s::ph[64]` (`position_history_t`) ring buffer at `target_time`,
/// matching GoldSrc lag-compensation span lookup and rejecting teleport jumps (`> 64^2` units).
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn interpolate_position_history(ent: *const u8, target_time: f32) -> Option<Vec3> {
    if ent.is_null() {
        return None;
    }
    let imod = unsafe { read_i32(ent, cl_entity::CURRENT_POSITION) };
    let ph_base = unsafe { ent.add(cl_entity::PH) };
    let ph_stride = crate::core::offsets::position_history::SIZE;
    let anim_off = crate::core::offsets::position_history::ANIMTIME;
    let orig_off = crate::core::offsets::position_history::ORIGIN;

    for i in 1..(cl_entity::HISTORY_MAX - 1) {
        let idx1 = ((imod - i as i32) as usize) & cl_entity::HISTORY_MASK;
        let idx2 = ((imod - i as i32 + 1) as usize) & cl_entity::HISTORY_MASK;
        let p1 = unsafe { ph_base.add(idx1 * ph_stride) };
        let p2 = unsafe { ph_base.add(idx2 * ph_stride) };
        let t1 = unsafe { p1.add(anim_off).cast::<f32>().read_unaligned() };
        if t1 == 0.0 {
            break;
        }
        let t2 = unsafe { p2.add(anim_off).cast::<f32>().read_unaligned() };
        if t1 <= target_time && t2 >= target_time {
            let o1 = unsafe { read_vec3(p1, orig_off) };
            let o2 = unsafe { read_vec3(p2, orig_off) };
            let delta = o2.sub(o1);
            if delta.dot(delta) > visibility::TELEPORT_DIST_SQ {
                return None;
            }
            let span = t2 - t1;
            let frac = if span > 1e-6 {
                ((target_time - t1) / span).clamp(0.0, 1.0)
            } else {
                0.0
            };
            return Some(o1.add(delta.scale(frac)));
        }
    }
    None
}
