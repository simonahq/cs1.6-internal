//! Temp-entity observation used for CS 1.6 smoke-cloud checks.

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::core::constants::effects;
use crate::core::offsets::{
    cl_entity as cl_ent, efx_api as off, entity_state as es, model, temp_entity as tent,
};
use crate::sdk::engine::EngineApi;
use crate::sdk::vector::Vec3;
use crate::system::memory;

static TRACKED: [AtomicUsize; effects::TRACKED_CAP] = [const { AtomicUsize::new(0) }; effects::TRACKED_CAP];
static NEXT_SLOT: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_ALLOC: AtomicUsize = AtomicUsize::new(0);
static SLOT_ADDR: AtomicUsize = AtomicUsize::new(0);

type AllocNoModelFn = unsafe extern "C" fn(origin: *const f32) -> *mut u8;

unsafe extern "C" fn hooked_alloc_no_model(origin: *const f32) -> *mut u8 {
    let original = ORIGINAL_ALLOC.load(Ordering::Acquire);
    if original == 0 {
        return std::ptr::null_mut();
    }
    let alloc: AllocNoModelFn = unsafe { std::mem::transmute(original) };
    let ptr = unsafe { alloc(origin) };
    if !ptr.is_null() {
        let idx = NEXT_SLOT.fetch_add(1, Ordering::Relaxed) % effects::TRACKED_CAP;
        TRACKED[idx].store(ptr as usize, Ordering::Release);
    }
    ptr
}

/// Replaces the engine's `CL_TempEntAllocNoModel` table entry with a recording wrapper.
pub fn install(api: EngineApi) -> bool {
    if ORIGINAL_ALLOC.load(Ordering::Acquire) != 0 {
        return true;
    }
    let Some(efx) = api.efx_api() else {
        return false;
    };
    let slot = (efx + off::CL_TEMP_ENT_ALLOC_NO_MODEL) as *mut usize;
    let original = unsafe { slot.read_volatile() };
    if original == 0 {
        return false;
    }

    ORIGINAL_ALLOC.store(original, Ordering::Release);
    SLOT_ADDR.store(slot as usize, Ordering::Release);
    unsafe {
        if let Ok(old_prot) = memory::make_rwx(slot.cast::<u8>(), std::mem::size_of::<usize>()) {
            slot.write_volatile(hooked_alloc_no_model as *const () as usize);
            memory::restore_prot(slot.cast::<u8>(), std::mem::size_of::<usize>(), old_prot);
        } else {
            ORIGINAL_ALLOC.store(0, Ordering::Release);
            SLOT_ADDR.store(0, Ordering::Release);
            return false;
        }
    }
    true
}

/// Restores the original `CL_TempEntAllocNoModel` entry and clears tracked pointers.
pub fn uninstall() {
    let slot = SLOT_ADDR.swap(0, Ordering::AcqRel) as *mut usize;
    let original = ORIGINAL_ALLOC.swap(0, Ordering::AcqRel);
    if !slot.is_null() && original != 0 {
        unsafe {
            if let Ok(old_prot) = memory::make_rwx(slot.cast::<u8>(), std::mem::size_of::<usize>())
            {
                slot.write_volatile(original);
                memory::restore_prot(slot.cast::<u8>(), std::mem::size_of::<usize>(), old_prot);
            }
        }
    }
    for slot in &TRACKED {
        slot.store(0, Ordering::Release);
    }
    NEXT_SLOT.store(0, Ordering::Release);
}

#[inline]
unsafe fn read_u32(base: *const u8, offset: usize) -> u32 {
    unsafe { base.add(offset).cast::<u32>().read_unaligned() }
}

#[inline]
unsafe fn read_f32(base: *const u8, offset: usize) -> f32 {
    unsafe { base.add(offset).cast::<f32>().read_unaligned() }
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

#[inline]
pub fn contains_ascii_ci(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|w| w.iter().zip(needle).all(|(a, b)| a.eq_ignore_ascii_case(b)))
}

fn is_smoke_model(model_ptr: *const u8) -> bool {
    if !crate::sdk::engine::is_plausible_entity_ptr(model_ptr) {
        return false;
    }
    let bytes = unsafe { std::slice::from_raw_parts(model_ptr, model::NAME_MAX) };
    let len = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let name = &bytes[..len];
    effects::SMOKE_MODEL_PATTERNS
        .iter()
        .any(|pattern| contains_ascii_ci(name, pattern))
}

/// Active smoke puff with its bounding radius read from the live `model_t` / `TEMPENTITY`.
#[derive(Debug, Clone, Copy)]
pub struct SmokeCloud {
    pub center: Vec3,
    pub radius: f32,
}

/// Reads a smoke puff's world radius from `model_t::mins/maxs` and `entity_state_t::scale`.
fn cloud_radius(base: *const u8, model_ptr: *const u8) -> Option<f32> {
    let mins = unsafe { read_vec3(model_ptr, model::MINS) };
    let maxs = unsafe { read_vec3(model_ptr, model::MAXS) };
    let ext = maxs.sub(mins);
    let half = ext.x.max(ext.y).max(ext.z) * 0.5;
    if !half.is_finite() || half <= 0.0 || half > effects::CLOUD_MAX_EXTENT {
        return None;
    }
    let ent = unsafe { base.add(tent::ENTITY) };
    let scale = unsafe { read_f32(ent, cl_ent::CURSTATE + es::SCALE) };
    let scale = if scale.is_finite() && (effects::CLOUD_MIN_SCALE..=effects::CLOUD_MAX_SCALE).contains(&scale)
    {
        scale
    } else {
        1.0
    };
    Some(half * scale)
}

/// Returns active gas/black smoke puffs with dimensions read directly from engine memory.
pub fn smoke_clouds(api: EngineApi) -> Vec<SmokeCloud> {
    let now = api.client_time().unwrap_or(0.0);
    let mut pointers = Vec::with_capacity(effects::TRACKED_CAP);
    for slot in &TRACKED {
        let ptr = slot.load(Ordering::Acquire);
        if ptr != 0 {
            pointers.push(ptr);
        }
    }
    pointers.sort_unstable();
    pointers.dedup();

    let mut out = Vec::new();
    for ptr in pointers {
        if !crate::sdk::engine::is_plausible_entity_ptr(ptr as *const u8) {
            continue;
        }
        let base = ptr as *const u8;
        let die = unsafe { read_f32(base, tent::DIE) };
        if now > 0.0 && die < now {
            continue;
        }
        let model_ptr = unsafe { read_u32(base, tent::MODEL) } as *const u8;
        if !is_smoke_model(model_ptr) {
            continue;
        }
        let Some(radius) = cloud_radius(base, model_ptr) else {
            continue;
        };
        out.push(SmokeCloud {
            center: unsafe { read_vec3(base, tent::ORIGIN) },
            radius,
        });
    }
    out
}

/// Returns only the centers of active smoke puffs.
pub fn smoke_cloud_centers(api: EngineApi) -> Vec<Vec3> {
    smoke_clouds(api).into_iter().map(|c| c.center).collect()
}
