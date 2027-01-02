//! GoldSrc 32-bit `event_api_t` and `pmtrace_t` wrappers.

use std::ffi::{CStr, CString, c_char, c_int};

use crate::core::offsets::event_api;
use crate::sdk::engine::EngineApi;
use crate::sdk::vector::Vec3;

#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct PmTrace {
    pub allsolid: i32,
    pub startsolid: i32,
    pub inopen: i32,
    pub inwater: i32,
    pub fraction: f32,
    pub endpos: Vec3,
    pub plane_normal: Vec3,
    pub plane_dist: f32,
    pub ent: i32,
    pub deltavelocity: Vec3,
    pub hitgroup: i32,
}

type FindModelIndexFn = unsafe extern "C" fn(path: *const c_char) -> c_int;
type LocalPlayerViewheightFn = unsafe extern "C" fn(view_ofs: *mut f32);
type IndexFromTraceFn = unsafe extern "C" fn(tr: *const PmTrace) -> c_int;
type SetUpPlayerPredictionFn = unsafe extern "C" fn(dopred: c_int, include_local: c_int);
type VoidFn = unsafe extern "C" fn();
type SetSolidPlayersFn = unsafe extern "C" fn(playernum: c_int);
type SetTraceHullFn = unsafe extern "C" fn(hull: c_int);
type PlayerTraceFn = unsafe extern "C" fn(
    start: *const f32,
    end: *const f32,
    flags: i32,
    ignore_pe: i32,
    out: *mut PmTrace,
);
type TraceTextureFn =
    unsafe extern "C" fn(ground: c_int, start: *const f32, end: *const f32) -> *const c_char;

#[derive(Clone, Copy)]
pub struct EventApi {
    base: usize,
}

impl EventApi {
    pub fn from_engine(api: EngineApi) -> Option<Self> {
        api.event_api().and_then(Self::from_addr)
    }

    pub fn from_addr(base: usize) -> Option<Self> {
        (base != 0).then_some(Self { base })
    }

    #[inline]
    unsafe fn slot_addr(&self, offset: usize) -> usize {
        unsafe { ((self.base + offset) as *const usize).read() }
    }

    pub fn find_model_index(&self, path: &str) -> i32 {
        let addr = unsafe { self.slot_addr(event_api::FIND_MODEL_INDEX) };
        if addr == 0 {
            return 0;
        }
        let Ok(cpath) = CString::new(path) else {
            return 0;
        };
        let f: FindModelIndexFn = unsafe { std::mem::transmute(addr) };
        unsafe { f(cpath.as_ptr()) }
    }

    pub fn index_from_trace(&self, tr: &PmTrace) -> i32 {
        let addr = unsafe { self.slot_addr(event_api::INDEX_FROM_TRACE) };
        if addr == 0 {
            return 0;
        }
        let f: IndexFromTraceFn = unsafe { std::mem::transmute(addr) };
        unsafe { f(tr) }
    }

    /// Queries the surface material name at the trace hit via `EV_TraceTexture`.
    pub fn trace_texture(&self, ent: i32, start: Vec3, end: Vec3) -> Option<String> {
        let addr = unsafe { self.slot_addr(event_api::TRACE_TEXTURE) };
        if addr == 0 {
            return None;
        }
        let f: TraceTextureFn = unsafe { std::mem::transmute(addr) };
        let s = [start.x, start.y, start.z];
        let e = [end.x, end.y, end.z];
        let ptr = unsafe { f(ent, s.as_ptr(), e.as_ptr()) };
        if ptr.is_null() {
            return None;
        }
        unsafe { CStr::from_ptr(ptr) }
            .to_str()
            .ok()
            .map(str::to_owned)
    }

    /// Sets up GoldSrc player prediction state (`EV_SetUpPlayerPrediction`).
    pub fn set_up_player_prediction(&self, dopred: bool, include_local: bool) {
        let addr = unsafe { self.slot_addr(event_api::SET_UP_PLAYER_PREDICTION) };
        if addr == 0 {
            return;
        }
        let f: SetUpPlayerPredictionFn = unsafe { std::mem::transmute(addr) };
        unsafe { f(dopred as c_int, include_local as c_int) };
    }

    pub fn push_pm_states(&self) {
        let addr = unsafe { self.slot_addr(event_api::PUSH_PM_STATES) };
        if addr != 0 {
            let f: VoidFn = unsafe { std::mem::transmute(addr) };
            unsafe { f() };
        }
    }

    pub fn pop_pm_states(&self) {
        let addr = unsafe { self.slot_addr(event_api::POP_PM_STATES) };
        if addr != 0 {
            let f: VoidFn = unsafe { std::mem::transmute(addr) };
            unsafe { f() };
        }
    }

    pub fn set_solid_players(&self, playernum: i32) {
        let addr = unsafe { self.slot_addr(event_api::SET_SOLID_PLAYERS) };
        if addr != 0 {
            let f: SetSolidPlayersFn = unsafe { std::mem::transmute(addr) };
            unsafe { f(playernum) };
        }
    }

    pub fn set_trace_hull(&self, hull: i32) {
        let addr = unsafe { self.slot_addr(event_api::SET_TRACE_HULL) };
        if addr == 0 {
            return;
        }
        let f: SetTraceHullFn = unsafe { std::mem::transmute(addr) };
        unsafe { f(hull) };
    }

    pub fn local_player_viewheight(&self) -> Option<Vec3> {
        let addr = unsafe { self.slot_addr(event_api::LOCAL_PLAYER_VIEWHEIGHT) };
        if addr == 0 {
            return None;
        }
        let f: LocalPlayerViewheightFn = unsafe { std::mem::transmute(addr) };
        let mut out = [0.0f32; 3];
        unsafe { f(out.as_mut_ptr()) };
        Some(Vec3::new(out[0], out[1], out[2]))
    }

    pub fn player_trace(
        &self,
        start: Vec3,
        end: Vec3,
        flags: i32,
        ignore_pe: i32,
    ) -> Option<PmTrace> {
        let addr = unsafe { self.slot_addr(event_api::PLAYER_TRACE) };
        if addr == 0 {
            return None;
        }
        let f: PlayerTraceFn = unsafe { std::mem::transmute(addr) };
        let start_arr = [start.x, start.y, start.z];
        let end_arr = [end.x, end.y, end.z];
        let mut out = PmTrace::default();
        unsafe {
            f(
                start_arr.as_ptr(),
                end_arr.as_ptr(),
                flags,
                ignore_pe,
                &mut out,
            )
        };
        Some(out)
    }
}
