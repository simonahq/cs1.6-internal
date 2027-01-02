//! GoldSrc studio-model readers, exact GoldSrc bone solver and world hitbox computation.

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::core::offsets::{
    cl_entity as ent_off, engine_studio_api as esa, entity_state as es_off, latched as latched_off,
    model as model_off, mouth as mouth_off, player_info as pi_off, studio as st,
    studio_renderer as sr_off,
};
use crate::sdk::vector::Vec3;

static STUDIO_RENDERER_ADDR: AtomicUsize = AtomicUsize::new(0);

/// Registers the resolved `g_StudioRenderer` (`CGameStudioModelRenderer*`) address.
pub fn set_studio_renderer(addr: usize) {
    STUDIO_RENDERER_ADDR.store(addr, Ordering::Release);
}

pub type Matrix3x4 = [[f32; 4]; 3];

#[derive(Debug, Clone, Copy, Default)]
pub struct WorldHitbox {
    pub group: i32,
    pub center: Vec3,
    pub mins: Vec3,
    pub maxs: Vec3,
    /// Exact bone transform and untransformed `mstudiobox_s` bounds for bone-local OBB ray tests.
    pub bone: Option<Matrix3x4>,
    pub local_min: Vec3,
    pub local_max: Vec3,
}

#[derive(Debug, Clone, Copy)]
struct Bone {
    name: [u8; 32],
    parent: i32,
    controller: [i32; 6],
    value: [f32; 6],
    scale: [f32; 6],
}

#[derive(Debug, Clone, Copy)]
struct Sequence {
    fps: f32,
    flags: i32,
    numframes: i32,
    motiontype: i32,
    motionbone: i32,
    numblends: i32,
    animindex: i32,
    seqgroup: i32,
}

#[derive(Debug, Clone, Copy)]
struct Controller {
    kind: i32,
    start: f32,
    end: f32,
    index: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct AnimInput {
    pub origin: Vec3,
    pub angles: Vec3,
    pub is_player: bool,
    pub movetype: i32,
    pub sequence: i32,
    pub frame: f32,
    pub animtime: f32,
    pub framerate: f32,
    pub controller: [u8; 4],
    pub blending: [u8; 4],
    pub prevanimtime: f32,
    pub sequencetime: f32,
    pub prevseqblending: [u8; 2],
    pub prevsequence: i32,
    pub prevframe: f32,
    pub prevcontroller: [u8; 4],
    pub prevblending: [u8; 2],
    pub mouthopen: u8,
    pub gaitsequence: i32,
    pub gaitframe: f32,
    pub gait_yaw: Option<f32>,
    pub client_time: f32,
}

/// Thin wrapper for the static `engine_studio_api_t` table.
#[derive(Clone, Copy)]
pub struct EngineStudioApi {
    base: usize,
}

impl EngineStudioApi {
    pub fn from_addr(base: usize) -> Option<Self> {
        (base != 0).then_some(Self { base })
    }

    #[inline]
    unsafe fn slot(&self, offset: usize) -> usize {
        unsafe { ((self.base + offset) as *const usize).read_unaligned() }
    }

    pub fn get_current_entity(&self) -> *const u8 {
        let addr = unsafe { self.slot(esa::GET_CURRENT_ENTITY) };
        if addr == 0 {
            return std::ptr::null();
        }
        let f: unsafe extern "C" fn() -> *const u8 = unsafe { std::mem::transmute(addr) };
        unsafe { f() }
    }

    pub fn player_info(&self, index: i32) -> *const u8 {
        let addr = unsafe { self.slot(esa::PLAYER_INFO) };
        if addr == 0 || index < 0 {
            return std::ptr::null();
        }
        let f: unsafe extern "C" fn(i32) -> *const u8 = unsafe { std::mem::transmute(addr) };
        unsafe { f(index) }
    }

    /// Returns the renderer's `(framecount, current_time, old_time)` triple.
    pub fn get_times(&self) -> Option<(i32, f64, f64)> {
        let addr = unsafe { self.slot(esa::GET_TIMES) };
        if addr == 0 {
            return None;
        }
        let f: unsafe extern "C" fn(*mut i32, *mut f64, *mut f64) =
            unsafe { std::mem::transmute(addr) };
        let mut frame = 0i32;
        let mut current = 0f64;
        let mut old = 0f64;
        unsafe { f(&mut frame, &mut current, &mut old) };
        Some((frame, current, old))
    }

    pub fn get_force_face_flags(&self) -> i32 {
        let addr = unsafe { self.slot(esa::GET_FORCE_FACE_FLAGS) };
        if addr == 0 {
            return 0;
        }
        let f: unsafe extern "C" fn() -> i32 = unsafe { std::mem::transmute(addr) };
        unsafe { f() }
    }

    pub fn set_force_face_flags(&self, flags: i32) {
        let addr = unsafe { self.slot(esa::SET_FORCE_FACE_FLAGS) };
        if addr == 0 {
            return;
        }
        let f: unsafe extern "C" fn(i32) = unsafe { std::mem::transmute(addr) };
        unsafe { f(flags) };
    }

    pub fn is_hardware(&self) -> bool {
        let addr = unsafe { self.slot(esa::IS_HARDWARE) };
        if addr == 0 {
            return true;
        }
        let f: unsafe extern "C" fn() -> i32 = unsafe { std::mem::transmute(addr) };
        unsafe { f() != 0 }
    }
}

/// Resolves `ent->model->cache.data` as a validated studio header.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn studio_header_for_entity(ent: *const u8) -> Option<*const u8> {
    if ent.is_null() {
        return None;
    }
    let model_ptr = unsafe { rd_u32(ent, ent_off::MODEL) } as usize as *const u8;
    if model_ptr.is_null() {
        return None;
    }
    if unsafe { rd_i32(model_ptr, model_off::TYPE) } != model_off::MOD_STUDIO {
        return None;
    }
    let hdr = unsafe { rd_u32(model_ptr, model_off::CACHE_DATA) } as usize as *const u8;
    if hdr.is_null() {
        return None;
    }
    if unsafe { rd_i32(hdr, st::HDR_ID) } != model_off::IDST {
        return None;
    }
    let version = unsafe { rd_i32(hdr, st::HDR_VERSION) };
    let length = unsafe { rd_i32(hdr, st::HDR_LENGTH) };
    if !(8..=64).contains(&version) || length < st::HDR_SIZE as i32 || length > 64 * 1024 * 1024 {
        return None;
    }
    Some(hdr)
}

/// Reads entity animation fields for the studio solver.
pub(crate) fn read_anim_input(
    ent: *const u8,
    player_info: *const u8,
    client_time: f32,
) -> Option<AnimInput> {
    if ent.is_null() {
        return None;
    }
    let mut origin = unsafe { rd_vec3(ent, ent_off::ORIGIN) };
    if origin.x == 0.0 && origin.y == 0.0 && origin.z == 0.0 {
        origin = unsafe {
            rd_vec3(
                ent,
                ent_off::CURSTATE + crate::core::offsets::entity_state::ORIGIN,
            )
        };
    }
    let movetype = unsafe {
        rd_i32(
            ent,
            ent_off::CURSTATE + crate::core::offsets::entity_state::MOVETYPE,
        )
    };
    let cs = ent_off::CURSTATE;
    let angles = if movetype != 0 {
        unsafe { rd_vec3(ent, ent_off::ANGLES) }
    } else {
        unsafe { rd_vec3(ent, cs + crate::core::offsets::entity_state::ANGLES) }
    };
    let controller =
        unsafe { read_u8_array::<4>(ent, cs + crate::core::offsets::entity_state::CONTROLLER) };
    let blending =
        unsafe { read_u8_array::<4>(ent, cs + crate::core::offsets::entity_state::BLENDING) };
    let is_player = unsafe { rd_i32(ent, ent_off::PLAYER) } != 0;
    let (gaitsequence, gaitframe, gait_yaw) = if player_info.is_null() {
        (0i32, 0.0f32, None)
    } else {
        (
            unsafe { rd_i32(player_info, crate::core::offsets::player_info::GAITSEQUENCE) },
            unsafe { rd_f32(player_info, crate::core::offsets::player_info::GAITFRAME) },
            Some(unsafe { rd_f32(player_info, crate::core::offsets::player_info::GAITYAW) }),
        )
    };
    let sequence = unsafe { rd_i32(ent, cs + crate::core::offsets::entity_state::SEQUENCE) };
    let frame = unsafe { rd_f32(ent, cs + crate::core::offsets::entity_state::FRAME) };
    let animtime = unsafe { rd_f32(ent, cs + crate::core::offsets::entity_state::ANIMTIME) };
    // Per-tick aim geometry must match server `SV_StudioSetupBones` sequencing, not the
    // client's 0.2s latched sequence cross-fade. Force the current curstate animation and
    // expire the previous-sequence slerp (same invariant enforced by the draw-time anim fix).
    Some(AnimInput {
        origin,
        angles,
        is_player,
        movetype,
        sequence,
        frame,
        animtime,
        framerate: unsafe { rd_f32(ent, cs + crate::core::offsets::entity_state::FRAMERATE) },
        controller,
        blending,
        prevanimtime: animtime,
        sequencetime: client_time - 1.0,
        prevseqblending: [0, 0],
        prevsequence: sequence,
        prevframe: frame,
        prevcontroller: controller,
        prevblending: [blending[0], blending[1]],
        mouthopen: unsafe { *ent.add(ent_off::MOUTH + mouth_off::MOUTHOPEN) },
        gaitsequence,
        gaitframe,
        gait_yaw,
        client_time,
    })
}

struct NativeStudioGuard {
    renderer: *mut u8,
    ent: *mut u8,
    player_info: *mut u8,
    ent_index: i32,
    cl_time: f64,
    do_interp: i32,
    cur_ent: usize,
    render_model: usize,
    p_player_info: usize,
    n_player_index: i32,
    studio_header: usize,
    p_bone_transform: usize,
    p_light_transform: usize,
    rot_matrix_ptr: *mut Matrix3x4,
    rot_matrix: Matrix3x4,
    gait_seq: i32,
    blending0: u8,
    prevseqblending0: u8,
    sequencetime: f32,
    prevframe: f32,
    gaitframe: f32,
}

impl NativeStudioGuard {
    unsafe fn enter(
        renderer: *mut u8,
        ent: *mut u8,
        player_info: *mut u8,
        ent_index: i32,
        rot_matrix_ptr: *mut Matrix3x4,
    ) -> Self {
        let idx_off = sr_off::M_N_PLAYER_GAIT_SEQUENCES + ((ent_index - 1) as usize) * 4;
        let gaitframe = if !player_info.is_null() {
            unsafe { rd_f32(player_info, pi_off::GAITFRAME) }
        } else {
            0.0
        };
        Self {
            renderer,
            ent,
            player_info,
            ent_index,
            cl_time: unsafe {
                renderer
                    .add(sr_off::M_CL_TIME)
                    .cast::<f64>()
                    .read_unaligned()
            },
            do_interp: unsafe { rd_i32(renderer, sr_off::M_F_DO_INTERP) },
            cur_ent: unsafe { rd_u32(renderer, sr_off::M_P_CURRENT_ENTITY) as usize },
            render_model: unsafe { rd_u32(renderer, sr_off::M_P_RENDER_MODEL) as usize },
            p_player_info: unsafe { rd_u32(renderer, sr_off::M_P_PLAYER_INFO) as usize },
            n_player_index: unsafe { rd_i32(renderer, sr_off::M_N_PLAYER_INDEX) },
            studio_header: unsafe { rd_u32(renderer, sr_off::M_P_STUDIO_HEADER) as usize },
            p_bone_transform: unsafe { rd_u32(renderer, sr_off::M_PBONETRANSFORM) as usize },
            p_light_transform: unsafe { rd_u32(renderer, sr_off::M_PLIGHTTRANSFORM) as usize },
            rot_matrix_ptr,
            rot_matrix: unsafe { rot_matrix_ptr.read_unaligned() },
            gait_seq: unsafe { rd_i32(renderer, idx_off) },
            blending0: unsafe { *ent.add(ent_off::CURSTATE + es_off::BLENDING) },
            prevseqblending0: unsafe { *ent.add(ent_off::LATCHED + latched_off::PREVSEQBLENDING) },
            sequencetime: unsafe { rd_f32(ent, ent_off::LATCHED + latched_off::SEQUENCETIME) },
            prevframe: unsafe { rd_f32(ent, ent_off::LATCHED + latched_off::PREVFRAME) },
            gaitframe,
        }
    }
}

impl Drop for NativeStudioGuard {
    fn drop(&mut self) {
        let idx_off = sr_off::M_N_PLAYER_GAIT_SEQUENCES + ((self.ent_index - 1) as usize) * 4;
        unsafe {
            self.renderer
                .add(sr_off::M_CL_TIME)
                .cast::<f64>()
                .write_unaligned(self.cl_time);
            self.renderer
                .add(sr_off::M_F_DO_INTERP)
                .cast::<i32>()
                .write_unaligned(self.do_interp);
            self.renderer
                .add(sr_off::M_P_CURRENT_ENTITY)
                .cast::<usize>()
                .write_unaligned(self.cur_ent);
            self.renderer
                .add(sr_off::M_P_RENDER_MODEL)
                .cast::<usize>()
                .write_unaligned(self.render_model);
            self.renderer
                .add(sr_off::M_P_PLAYER_INFO)
                .cast::<usize>()
                .write_unaligned(self.p_player_info);
            self.renderer
                .add(sr_off::M_N_PLAYER_INDEX)
                .cast::<i32>()
                .write_unaligned(self.n_player_index);
            self.renderer
                .add(sr_off::M_P_STUDIO_HEADER)
                .cast::<usize>()
                .write_unaligned(self.studio_header);
            self.renderer
                .add(sr_off::M_PBONETRANSFORM)
                .cast::<usize>()
                .write_unaligned(self.p_bone_transform);
            self.renderer
                .add(sr_off::M_PLIGHTTRANSFORM)
                .cast::<usize>()
                .write_unaligned(self.p_light_transform);
            self.rot_matrix_ptr.write_unaligned(self.rot_matrix);
            self.renderer
                .add(idx_off)
                .cast::<i32>()
                .write_unaligned(self.gait_seq);
            *self.ent.add(ent_off::CURSTATE + es_off::BLENDING) = self.blending0;
            *self
                .ent
                .add(ent_off::LATCHED + latched_off::PREVSEQBLENDING) = self.prevseqblending0;
            self.ent
                .add(ent_off::LATCHED + latched_off::SEQUENCETIME)
                .cast::<f32>()
                .write_unaligned(self.sequencetime);
            self.ent
                .add(ent_off::LATCHED + latched_off::PREVFRAME)
                .cast::<f32>()
                .write_unaligned(self.prevframe);
            if !self.player_info.is_null() {
                self.player_info
                    .add(pi_off::GAITFRAME)
                    .cast::<f32>()
                    .write_unaligned(self.gaitframe);
            }
        }
    }
}

unsafe fn native_setup_bones(
    ent: *mut u8,
    model_ptr: *const u8,
    hdr: *const u8,
    player_info: *mut u8,
    input: &AnimInput,
    bone_out: &mut [Matrix3x4; st::MAX_BONES],
) -> bool {
    let renderer = STUDIO_RENDERER_ADDR.load(Ordering::Acquire) as *mut u8;
    if renderer.is_null() || ent.is_null() || model_ptr.is_null() || hdr.is_null() {
        return false;
    }
    let ent_index = unsafe { rd_i32(ent, ent_off::INDEX) };
    if !(1..=32).contains(&ent_index) {
        return false;
    }
    let vptr = unsafe { rd_u32(renderer, 0) as usize as *const usize };
    let rot_ptr = unsafe { rd_u32(renderer, sr_off::M_PROTATIONMATRIX) as usize as *mut Matrix3x4 };
    let bone_ptr = unsafe { rd_u32(renderer, sr_off::M_PBONETRANSFORM) as usize };
    let light_ptr = unsafe { rd_u32(renderer, sr_off::M_PLIGHTTRANSFORM) as usize };
    if vptr.is_null() || rot_ptr.is_null() || bone_ptr == 0 || light_ptr == 0 {
        return false;
    }
    let setup_bones_fn =
        unsafe { ((vptr as usize + sr_off::VTABLE_SETUP_BONES) as *const usize).read_unaligned() };
    if setup_bones_fn == 0 {
        return false;
    }

    let _guard =
        unsafe { NativeStudioGuard::enter(renderer, ent, player_info, ent_index, rot_ptr) };

    let mut object_angles = input.angles;
    if input.gait_yaw.is_some() && input.movetype != 0 {
        object_angles.x = 0.0;
        if let Some(yaw) = input.gait_yaw
            && yaw.is_finite()
        {
            object_angles.y = if yaw < 0.0 { yaw + 360.0 } else { yaw };
        }
    }
    let mut object = angle_matrix(&Vec3::new(
        -object_angles.x,
        object_angles.y,
        object_angles.z,
    ));
    object[0][3] = input.origin.x;
    object[1][3] = input.origin.y;
    object[2][3] = input.origin.z;

    let mut light_out = [[[0.0f32; 4]; 3]; st::MAX_BONES];
    unsafe {
        rot_ptr.write_unaligned(object);
        renderer
            .add(sr_off::M_CL_TIME)
            .cast::<f64>()
            .write_unaligned(input.client_time as f64);
        renderer
            .add(sr_off::M_F_DO_INTERP)
            .cast::<i32>()
            .write_unaligned(1);
        renderer
            .add(sr_off::M_P_CURRENT_ENTITY)
            .cast::<usize>()
            .write_unaligned(ent as usize);
        renderer
            .add(sr_off::M_P_RENDER_MODEL)
            .cast::<usize>()
            .write_unaligned(model_ptr as usize);
        renderer
            .add(sr_off::M_P_STUDIO_HEADER)
            .cast::<usize>()
            .write_unaligned(hdr as usize);
        renderer
            .add(sr_off::M_P_PLAYER_INFO)
            .cast::<usize>()
            .write_unaligned(player_info as usize);
        renderer
            .add(sr_off::M_N_PLAYER_INDEX)
            .cast::<i32>()
            .write_unaligned(ent_index - 1);
        renderer
            .add(sr_off::M_PBONETRANSFORM)
            .cast::<usize>()
            .write_unaligned(bone_out.as_mut_ptr() as usize);
        renderer
            .add(sr_off::M_PLIGHTTRANSFORM)
            .cast::<usize>()
            .write_unaligned(light_out.as_mut_ptr() as usize);
        ent.add(ent_off::LATCHED + latched_off::SEQUENCETIME)
            .cast::<f32>()
            .write_unaligned(input.client_time - 1.0);
    }

    #[cfg(target_os = "linux")]
    {
        let f: unsafe extern "C" fn(*mut u8) = unsafe { std::mem::transmute(setup_bones_fn) };
        unsafe { f(renderer) };
    }
    #[cfg(target_os = "windows")]
    {
        let f: unsafe extern "thiscall" fn(*mut u8) =
            unsafe { std::mem::transmute(setup_bones_fn) };
        unsafe { f(renderer) };
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = setup_bones_fn;
        return false;
    }

    true
}

fn build_world_hitboxes(matrices: &[Matrix3x4], hitboxes: &[HitboxDef]) -> Vec<WorldHitbox> {
    let mut out = Vec::with_capacity(hitboxes.len());
    for hb in hitboxes {
        if hb.bone < 0 || hb.bone as usize >= matrices.len() {
            continue;
        }
        let m = matrices[hb.bone as usize];
        let mut mins = Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
        let mut maxs = Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
        for corner in box_corners(hb.bbmin, hb.bbmax) {
            let p = transform_point(corner, &m);
            mins.x = mins.x.min(p.x);
            mins.y = mins.y.min(p.y);
            mins.z = mins.z.min(p.z);
            maxs.x = maxs.x.max(p.x);
            maxs.y = maxs.y.max(p.y);
            maxs.z = maxs.z.max(p.z);
        }
        if !(mins.x.is_finite()
            && mins.y.is_finite()
            && mins.z.is_finite()
            && maxs.x.is_finite()
            && maxs.y.is_finite()
            && maxs.z.is_finite())
        {
            continue;
        }
        let local_center = Vec3::new(
            (hb.bbmin.x + hb.bbmax.x) * 0.5,
            (hb.bbmin.y + hb.bbmax.y) * 0.5,
            (hb.bbmin.z + hb.bbmax.z) * 0.5,
        );
        let center = transform_point(local_center, &m);
        out.push(WorldHitbox {
            group: hb.group,
            center,
            mins,
            maxs,
            bone: Some(m),
            local_min: hb.bbmin,
            local_max: hb.bbmax,
        });
    }
    out
}

/// Computes world-space hitboxes for an entity using GoldSrc `CGameStudioModelRenderer::StudioSetupBones`
/// (with pure-Rust fallback before `g_StudioRenderer` is initialized).
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn world_hitboxes(
    ent: *const u8,
    player_info: *const u8,
    client_time: f32,
) -> Vec<WorldHitbox> {
    let Some(hdr) = studio_header_for_entity(ent) else {
        return Vec::new();
    };
    let Some(input) = read_anim_input(ent, player_info, client_time) else {
        return Vec::new();
    };
    let Some(hdr_view) = HdrView::new(hdr) else {
        return Vec::new();
    };
    let model_ptr = unsafe { rd_u32(ent, ent_off::MODEL) } as usize as *const u8;
    let mut bone_out = [[[0.0f32; 4]; 3]; st::MAX_BONES];
    if unsafe {
        native_setup_bones(
            ent.cast_mut(),
            model_ptr,
            hdr,
            player_info.cast_mut(),
            &input,
            &mut bone_out,
        )
    } {
        let hitboxes = hdr_view.hitboxes();
        return build_world_hitboxes(&bone_out[..hdr_view.num_bones], &hitboxes);
    }
    let Some((matrices, _bones, hitboxes)) = solve_entity(&hdr_view, &input) else {
        return Vec::new();
    };
    build_world_hitboxes(&matrices, &hitboxes)
}

/// Model-space bounds from `model_t`, transformed by the entity origin fallback.
pub(crate) fn model_bounds_for_entity(ent: *const u8) -> Option<(Vec3, Vec3)> {
    if ent.is_null() {
        return None;
    }
    let model_ptr = unsafe { rd_u32(ent, ent_off::MODEL) } as usize as *const u8;
    if model_ptr.is_null() {
        return None;
    }
    let origin = read_anim_input(ent, std::ptr::null(), 0.0)?.origin;
    let mins = unsafe { rd_vec3(model_ptr, model_off::MINS) };
    let maxs = unsafe { rd_vec3(model_ptr, model_off::MAXS) };
    if origin.x == 0.0 && origin.y == 0.0 && origin.z == 0.0 {
        return None;
    }
    Some((
        Vec3::new(origin.x + mins.x, origin.y + mins.y, origin.z + mins.z),
        Vec3::new(origin.x + maxs.x, origin.y + maxs.y, origin.z + maxs.z),
    ))
}

#[derive(Clone, Copy)]
struct HitboxDef {
    bone: i32,
    group: i32,
    bbmin: Vec3,
    bbmax: Vec3,
}

struct HdrView {
    base: *const u8,
    length: usize,
    num_bones: usize,
    bone_index: usize,
    num_seq: i32,
    seq_index: usize,
    num_controllers: usize,
    controller_index: usize,
    num_hitboxes: usize,
    hitbox_index: usize,
}

impl HdrView {
    fn new(base: *const u8) -> Option<Self> {
        let length = unsafe { rd_i32(base, st::HDR_LENGTH) } as usize;
        if length < st::HDR_SIZE {
            return None;
        }
        let num_bones = unsafe { rd_i32(base, st::HDR_NUMBONES) };
        let bone_index = unsafe { rd_i32(base, st::HDR_BONEINDEX) };
        let num_seq = unsafe { rd_i32(base, st::HDR_NUMSEQ) };
        let seq_index = unsafe { rd_i32(base, st::HDR_SEQINDEX) };
        let num_controllers = unsafe { rd_i32(base, st::HDR_NUMBONECONTROLLERS) };
        let controller_index = unsafe { rd_i32(base, st::HDR_BONECONTROLLERINDEX) };
        let num_hitboxes = unsafe { rd_i32(base, st::HDR_NUMHITBOXES) };
        let hitbox_index = unsafe { rd_i32(base, st::HDR_HITBOXINDEX) };
        if !(0..=st::MAX_BONES as i32).contains(&num_bones)
            || !(0..=4096).contains(&num_seq)
            || !(0..=16).contains(&num_controllers)
            || !(0..=4096).contains(&num_hitboxes)
        {
            return None;
        }
        let view = Self {
            base,
            length,
            num_bones: num_bones as usize,
            bone_index: bone_index as usize,
            num_seq,
            seq_index: seq_index as usize,
            num_controllers: num_controllers as usize,
            controller_index: controller_index as usize,
            num_hitboxes: num_hitboxes as usize,
            hitbox_index: hitbox_index as usize,
        };
        if !view.check(bone_index, view.num_bones * st::BONE_SIZE)
            || !view.check(seq_index, (num_seq as usize).saturating_mul(st::SEQ_SIZE))
            || !view.check(
                controller_index,
                view.num_controllers * st::BONECONTROLLER_SIZE,
            )
            || !view.check(hitbox_index, view.num_hitboxes * st::HITBOX_SIZE)
        {
            return None;
        }
        Some(view)
    }

    #[inline]
    fn check(&self, off: i32, len: usize) -> bool {
        off >= 0 && (off as usize).saturating_add(len) <= self.length
    }

    fn seq(&self, index: i32) -> Option<Sequence> {
        if index < 0 || index >= self.num_seq {
            return None;
        }
        let off = self.seq_index + index as usize * st::SEQ_SIZE;
        if !self.check(off as i32, st::SEQ_SIZE) {
            return None;
        }
        Some(Sequence {
            fps: unsafe { rd_f32(self.base, off + st::SEQ_FPS) },
            flags: unsafe { rd_i32(self.base, off + st::SEQ_FLAGS) },
            numframes: unsafe { rd_i32(self.base, off + st::SEQ_NUMFRAMES) },
            motiontype: unsafe { rd_i32(self.base, off + st::SEQ_MOTIONTYPE) },
            motionbone: unsafe { rd_i32(self.base, off + st::SEQ_MOTIONBONE) },
            numblends: unsafe { rd_i32(self.base, off + st::SEQ_NUMBLENDS) },
            animindex: unsafe { rd_i32(self.base, off + st::SEQ_ANIMINDEX) },
            seqgroup: unsafe { rd_i32(self.base, off + st::SEQ_SEQGROUP) },
        })
    }

    fn bone(&self, index: usize) -> Option<Bone> {
        if index >= self.num_bones {
            return None;
        }
        let off = self.bone_index + index * st::BONE_SIZE;
        let mut name = [0u8; 32];
        let src = unsafe { std::slice::from_raw_parts(self.base.add(off), 32) };
        name.copy_from_slice(src);
        let mut controller = [-1i32; 6];
        let mut value = [0.0f32; 6];
        let mut scale = [0.0f32; 6];
        for i in 0..6 {
            controller[i] = unsafe { rd_i32(self.base, off + st::BONE_CONTROLLER + i * 4) };
            value[i] = unsafe { rd_f32(self.base, off + st::BONE_VALUE + i * 4) };
            scale[i] = unsafe { rd_f32(self.base, off + st::BONE_SCALE + i * 4) };
        }
        Some(Bone {
            name,
            parent: unsafe { rd_i32(self.base, off + st::BONE_PARENT) },
            controller,
            value,
            scale,
        })
    }

    fn controller(&self, index: usize) -> Option<Controller> {
        if index >= self.num_controllers {
            return None;
        }
        let off = self.controller_index + index * st::BONECONTROLLER_SIZE;
        Some(Controller {
            kind: unsafe { rd_i32(self.base, off + st::BONECONTROLLER_TYPE) },
            start: unsafe { rd_f32(self.base, off + st::BONECONTROLLER_START) },
            end: unsafe { rd_f32(self.base, off + st::BONECONTROLLER_END) },
            index: unsafe { rd_i32(self.base, off + st::BONECONTROLLER_INDEX) },
        })
    }

    fn hitboxes(&self) -> Vec<HitboxDef> {
        let mut out = Vec::with_capacity(self.num_hitboxes);
        for i in 0..self.num_hitboxes {
            let off = self.hitbox_index + i * st::HITBOX_SIZE;
            out.push(HitboxDef {
                bone: unsafe { rd_i32(self.base, off + st::HITBOX_BONE) },
                group: unsafe { rd_i32(self.base, off + st::HITBOX_GROUP) },
                bbmin: unsafe { rd_vec3(self.base, off + st::HITBOX_BBMIN) },
                bbmax: unsafe { rd_vec3(self.base, off + st::HITBOX_BBMAX) },
            });
        }
        out
    }
}

fn solve_entity(
    hdr: &HdrView,
    input: &AnimInput,
) -> Option<(Vec<Matrix3x4>, Vec<Bone>, Vec<HitboxDef>)> {
    let bones: Vec<Bone> = (0..hdr.num_bones)
        .map(|i| hdr.bone(i))
        .collect::<Option<Vec<_>>>()?;
    let mut sequence = input.sequence;
    if sequence < 0 || sequence >= hdr.num_seq {
        sequence = 0;
    }
    let seq = hdr.seq(sequence)?;

    let anim_base_offset = if seq.seqgroup == 0 {
        seq.animindex
    } else {
        // CS player models keep animations in sequence group 0. If a model requires a demand-loaded
        // group we fall back to the rest pose rather than dereferencing a not-yet-loaded group.
        -1
    };

    let mut blending = input.blending;
    let mut prevseqblending = input.prevseqblending;
    // CS 1.6 `CGameStudioModelRenderer::StudioSetupBones`: walk sequence biases yaw blend down by 26.
    if input.gait_yaw.is_some() && input.gaitsequence == 3 {
        blending[0] = blending[0].saturating_sub(26);
        prevseqblending[0] = blending[0];
    }

    let mut pos = vec![[0.0f32; 3]; hdr.num_bones];
    let mut quat = vec![[0.0f32; 4]; hdr.num_bones];
    if anim_base_offset >= 0 && hdr.check(anim_base_offset, hdr.num_bones * st::ANIM_SIZE) {
        let anim_base = hdr.base.wrapping_add(anim_base_offset as usize) as usize;
        let f = estimate_frame(&seq, input);
        let mut s = vec![[0.0f32; 3]; hdr.num_bones];
        let mut q = vec![[0.0f32; 4]; hdr.num_bones];
        if input.is_player && seq.numblends == 9 {
            let mut s_val = blending[0] as f32;
            let mut t_val = blending[1] as f32;
            let anims: (usize, usize, usize, usize) = if s_val <= 127.0 {
                s_val *= 2.0;
                if t_val <= 127.0 {
                    t_val *= 2.0;
                    (0, 1, 3, 4)
                } else {
                    t_val = 2.0 * (t_val - 127.0);
                    (3, 4, 6, 7)
                }
            } else {
                s_val = 2.0 * (s_val - 127.0);
                if t_val <= 127.0 {
                    t_val *= 2.0;
                    (1, 2, 4, 5)
                } else {
                    t_val = 2.0 * (t_val - 127.0);
                    (4, 5, 7, 8)
                }
            };
            let anim_at = |idx: usize| -> Option<usize> {
                let off = anim_base_offset as usize + idx * hdr.num_bones * st::ANIM_SIZE;
                (hdr.check(off as i32, hdr.num_bones * st::ANIM_SIZE)).then_some(off)
            };
            let (a0, a1, a2, a3) = anims;
            let mut p3 = vec![[0.0f32; 3]; hdr.num_bones];
            let mut q3 = vec![[0.0f32; 4]; hdr.num_bones];
            let mut p4 = vec![[0.0f32; 3]; hdr.num_bones];
            let mut q4 = vec![[0.0f32; 4]; hdr.num_bones];
            if let Some(off) = anim_at(a0) {
                calc_rotations(
                    hdr,
                    &seq,
                    hdr.base.wrapping_add(off) as usize,
                    f,
                    input,
                    &bones,
                    &mut pos,
                    &mut quat,
                )?;
            }
            if let Some(off) = anim_at(a1) {
                calc_rotations(
                    hdr,
                    &seq,
                    hdr.base.wrapping_add(off) as usize,
                    f,
                    input,
                    &bones,
                    &mut s,
                    &mut q,
                )?;
            }
            if let Some(off) = anim_at(a2) {
                calc_rotations(
                    hdr,
                    &seq,
                    hdr.base.wrapping_add(off) as usize,
                    f,
                    input,
                    &bones,
                    &mut p3,
                    &mut q3,
                )?;
            }
            if let Some(off) = anim_at(a3) {
                calc_rotations(
                    hdr,
                    &seq,
                    hdr.base.wrapping_add(off) as usize,
                    f,
                    input,
                    &bones,
                    &mut p4,
                    &mut q4,
                )?;
            }
            let bs = s_val / 255.0;
            let bt = t_val / 255.0;
            slerp_bones(&mut quat, &mut pos, &q, &s, bs);
            slerp_bones(&mut q3, &mut p3, &q4, &p4, bs);
            slerp_bones(&mut quat, &mut pos, &q3, &p3, bt);
        } else {
            calc_rotations(hdr, &seq, anim_base, f, input, &bones, &mut pos, &mut quat)?;
            if !input.is_player && seq.numblends > 1 {
                let anim2 = anim_base + hdr.num_bones * st::ANIM_SIZE;
                let mut p2 = vec![[0.0f32; 3]; hdr.num_bones];
                let mut q2 = vec![[0.0f32; 4]; hdr.num_bones];
                calc_rotations(hdr, &seq, anim2, f, input, &bones, &mut p2, &mut q2)?;
                let dadt = estimate_interpolant(input);
                let mut blend = (blending[0] as f32 * dadt
                    + input.prevblending[0] as f32 * (1.0 - dadt))
                    / 255.0;
                blend = blend.clamp(0.0, 1.0);
                slerp_bones(&mut quat, &mut pos, &q2, &p2, blend);
                if seq.numblends == 4 {
                    let anim3 = anim2 + hdr.num_bones * st::ANIM_SIZE;
                    let anim4 = anim3 + hdr.num_bones * st::ANIM_SIZE;
                    let mut p3 = vec![[0.0f32; 3]; hdr.num_bones];
                    let mut q3 = vec![[0.0f32; 4]; hdr.num_bones];
                    let mut p4 = vec![[0.0f32; 3]; hdr.num_bones];
                    let mut q4 = vec![[0.0f32; 4]; hdr.num_bones];
                    calc_rotations(hdr, &seq, anim3, f, input, &bones, &mut p3, &mut q3)?;
                    calc_rotations(hdr, &seq, anim4, f, input, &bones, &mut p4, &mut q4)?;
                    slerp_bones(&mut q3, &mut p3, &q4, &p4, blend);
                    let blend2 = ((blending[1] as f32 * dadt
                        + input.prevblending[1] as f32 * (1.0 - dadt))
                        / 255.0)
                        .clamp(0.0, 1.0);
                    slerp_bones(&mut quat, &mut pos, &q3, &p3, blend2);
                }
            }
        }

        // Previous-sequence interpolation for 0.2s after a sequence change.
        if input.sequencetime != 0.0
            && input.sequencetime + 0.2 > input.client_time
            && input.prevsequence >= 0
            && input.prevsequence < hdr.num_seq
            && let Some(prevseq) = hdr.seq(input.prevsequence)
            && prevseq.seqgroup == 0
            && hdr.check(prevseq.animindex, hdr.num_bones * st::ANIM_SIZE)
        {
            let prev_anim = hdr.base.wrapping_add(prevseq.animindex as usize) as usize;
            let mut p1b = vec![[0.0f32; 3]; hdr.num_bones];
            let mut q1b = vec![[0.0f32; 4]; hdr.num_bones];
            calc_rotations(
                hdr,
                &prevseq,
                prev_anim,
                input.prevframe,
                input,
                &bones,
                &mut p1b,
                &mut q1b,
            )?;
            if input.is_player && prevseq.numblends == 9 {
                let mut s_val = prevseqblending[0] as f32;
                let mut t_val = prevseqblending[1] as f32;
                let idxs: [usize; 4] = if s_val <= 127.0 {
                    s_val *= 2.0;
                    if t_val <= 127.0 {
                        t_val *= 2.0;
                        [0, 1, 3, 4]
                    } else {
                        t_val = 2.0 * (t_val - 127.0);
                        [3, 4, 6, 7]
                    }
                } else {
                    s_val = 2.0 * (s_val - 127.0);
                    if t_val <= 127.0 {
                        t_val *= 2.0;
                        [1, 2, 4, 5]
                    } else {
                        t_val = 2.0 * (t_val - 127.0);
                        [4, 5, 7, 8]
                    }
                };
                let mut p2 = vec![[0.0f32; 3]; hdr.num_bones];
                let mut q2 = vec![[0.0f32; 4]; hdr.num_bones];
                let mut p3 = vec![[0.0f32; 3]; hdr.num_bones];
                let mut q3 = vec![[0.0f32; 4]; hdr.num_bones];
                let mut p4 = vec![[0.0f32; 3]; hdr.num_bones];
                let mut q4 = vec![[0.0f32; 4]; hdr.num_bones];
                let anim_off =
                    |i: usize| prevseq.animindex as usize + i * hdr.num_bones * st::ANIM_SIZE;
                if hdr.check(anim_off(idxs[1]) as i32, hdr.num_bones * st::ANIM_SIZE) {
                    calc_rotations(
                        hdr,
                        &prevseq,
                        hdr.base.wrapping_add(anim_off(idxs[1])) as usize,
                        input.prevframe,
                        input,
                        &bones,
                        &mut p2,
                        &mut q2,
                    )?;
                }
                if hdr.check(anim_off(idxs[2]) as i32, hdr.num_bones * st::ANIM_SIZE) {
                    calc_rotations(
                        hdr,
                        &prevseq,
                        hdr.base.wrapping_add(anim_off(idxs[2])) as usize,
                        input.prevframe,
                        input,
                        &bones,
                        &mut p3,
                        &mut q3,
                    )?;
                }
                if hdr.check(anim_off(idxs[3]) as i32, hdr.num_bones * st::ANIM_SIZE) {
                    calc_rotations(
                        hdr,
                        &prevseq,
                        hdr.base.wrapping_add(anim_off(idxs[3])) as usize,
                        input.prevframe,
                        input,
                        &bones,
                        &mut p4,
                        &mut q4,
                    )?;
                }
                let bs = s_val / 255.0;
                let bt = t_val / 255.0;
                slerp_bones(&mut q1b, &mut p1b, &q2, &p2, bs);
                slerp_bones(&mut q3, &mut p3, &q4, &p4, bs);
                slerp_bones(&mut q1b, &mut p1b, &q3, &p3, bt);
            }
            let blend = (1.0 - (input.client_time - input.sequencetime) / 0.2).clamp(0.0, 1.0);
            slerp_bones(&mut quat, &mut pos, &q1b, &p1b, blend);
        }

        // Gait overrides lower-body bones until "Bip01 Spine" whenever player_info exists.
        if input.gait_yaw.is_some() {
            let death_or_emotion = (101..=159).contains(&sequence)
                || (198..=207).contains(&sequence)
                || sequence == 8
                || sequence == 9;
            if !death_or_emotion {
                let mut gait_seq = input.gaitsequence;
                if gait_seq >= hdr.num_seq || gait_seq < 0 {
                    gait_seq = 0;
                }
                if let Some(gaits) = hdr.seq(gait_seq)
                    && gaits.seqgroup == 0
                    && hdr.check(gaits.animindex, hdr.num_bones * st::ANIM_SIZE)
                {
                    let mut gp = vec![[0.0f32; 3]; hdr.num_bones];
                    let mut gq = vec![[0.0f32; 4]; hdr.num_bones];
                    let ga = hdr.base.wrapping_add(gaits.animindex as usize) as usize;
                    calc_rotations(
                        hdr,
                        &gaits,
                        ga,
                        input.gaitframe,
                        input,
                        &bones,
                        &mut gp,
                        &mut gq,
                    )?;
                    let mut copy = true;
                    for i in 0..hdr.num_bones {
                        if bone_name_is(&bones[i].name, b"Bip01 Spine") {
                            copy = false;
                        } else if bones[i].parent >= 0 {
                            let p = bones[i].parent as usize;
                            if p < bones.len() && bone_name_is(&bones[p].name, b"Bip01 Pelvis") {
                                copy = true;
                            }
                        }
                        if copy {
                            pos[i] = gp[i];
                            quat[i] = gq[i];
                        }
                    }
                }
            }
        }
        let _ = &s;
    } else {
        for i in 0..hdr.num_bones {
            let b = &bones[i];
            quat[i] = angle_quaternion([b.value[3], b.value[4], b.value[5]]);
            pos[i] = [b.value[0], b.value[1], b.value[2]];
        }
    }

    // `StudioSetUpTransform`: curstate angles unless movetype != MOVETYPE_NONE, pitch inverted.
    // For players `CalculatePitchBlend/CalculateYawBlend` zero pitch and use gait yaw on ent->angles.
    let mut object_angles = input.angles;
    if input.gait_yaw.is_some() && input.movetype != 0 {
        object_angles.x = 0.0;
        if let Some(yaw) = input.gait_yaw
            && yaw.is_finite()
        {
            object_angles.y = if yaw < 0.0 { yaw + 360.0 } else { yaw };
        }
    }
    let rot = angle_matrix(&Vec3::new(
        -object_angles.x,
        object_angles.y,
        object_angles.z,
    ));
    let mut object = rot;
    object[0][3] = input.origin.x;
    object[1][3] = input.origin.y;
    object[2][3] = input.origin.z;

    let mut matrices = vec![[[0.0f32; 4]; 3]; hdr.num_bones];
    let mut local = [[0.0f32; 4]; 3];
    for i in 0..hdr.num_bones {
        quaternion_matrix(&quat[i], &mut local);
        local[0][3] = pos[i][0];
        local[1][3] = pos[i][1];
        local[2][3] = pos[i][2];
        let parent = bones[i].parent;
        if parent < 0 {
            matrices[i] = concat_transforms(&object, &local);
        } else if (parent as usize) < i {
            matrices[i] = concat_transforms(&matrices[parent as usize], &local);
        } else {
            matrices[i] = concat_transforms(&object, &local);
        }
    }
    Some((matrices, bones, hdr.hitboxes()))
}

fn bone_name_is(name: &[u8; 32], expected: &[u8]) -> bool {
    let len = name.iter().position(|&b| b == 0).unwrap_or(name.len());
    &name[..len] == expected
}

fn estimate_interpolant(input: &AnimInput) -> f32 {
    let mut dadt = 1.0f32;
    if input.animtime >= input.prevanimtime + 0.01 {
        dadt = (input.client_time - input.animtime) / 0.1;
        if dadt > 2.0 {
            dadt = 2.0;
        }
    }
    dadt
}

fn estimate_frame(seq: &Sequence, input: &AnimInput) -> f32 {
    let dfdt = if input.client_time < input.animtime {
        0.0
    } else {
        (input.client_time - input.animtime) as f64 * input.framerate as f64 * seq.fps as f64
    };
    let mut f = if seq.numframes <= 1 {
        0.0
    } else {
        (input.frame as f64 * (seq.numframes as f64 - 1.0)) / 256.0
    };
    f += dfdt;
    if (seq.flags & st::SEQ_FLAG_LOOPING) != 0 {
        if seq.numframes > 1 {
            let span = seq.numframes as f64 - 1.0;
            f -= (f / span) as i32 as f64 * span;
        }
        if f < 0.0 {
            f += seq.numframes as f64 - 1.0;
        }
    } else {
        let max_f = seq.numframes as f64 - 1.001;
        if f >= max_f {
            f = max_f;
        }
        if f < 0.0 {
            f = 0.0;
        }
    }
    f as f32
}

fn calc_bone_adj(
    hdr: &HdrView,
    dadt: f32,
    pcontroller1: &[u8; 4],
    pcontroller2: &[u8; 4],
    mouthopen: u8,
) -> [f32; st::MAX_CONTROLLERS] {
    let mut adj = [0.0f32; st::MAX_CONTROLLERS];
    for (j, slot) in adj.iter_mut().enumerate().take(hdr.num_controllers) {
        let Some(pc) = hdr.controller(j) else {
            continue;
        };
        let i = pc.index;
        let value = if (0..=3).contains(&i) {
            let a = pcontroller1[i as usize] as f32;
            let b = pcontroller2[i as usize] as f32;
            if (pc.kind & st::MOTION_RLOOP) != 0 {
                if (a - b).abs() > 128.0 {
                    let aa = ((pcontroller1[i as usize] as i32 + 128) % 256) as f32;
                    let bb = ((pcontroller2[i as usize] as i32 + 128) % 256) as f32;
                    ((aa * dadt + bb * (1.0 - dadt) - 128.0) * (360.0 / 256.0)) + pc.start
                } else {
                    (a * dadt + b * (1.0 - dadt)) * (360.0 / 256.0) + pc.start
                }
            } else {
                let mut v = (a * dadt + b * (1.0 - dadt)) / 255.0;
                v = v.clamp(0.0, 1.0);
                (1.0 - v) * pc.start + v * pc.end
            }
        } else {
            let v = (mouthopen as f32 / 64.0).min(1.0);
            (1.0 - v) * pc.start + v * pc.end
        };
        match pc.kind & st::MOTION_TYPES {
            st::MOTION_XR | st::MOTION_YR | st::MOTION_ZR => {
                *slot = value * (std::f32::consts::PI / 180.0);
            }
            st::MOTION_X | st::MOTION_Y | st::MOTION_Z => {
                *slot = value;
            }
            _ => {}
        }
    }
    adj
}

#[inline]
fn anim_num(off: i32, hdr: &HdrView) -> Option<(u8, u8, i16)> {
    if off < 0 || !hdr.check(off, 2) {
        return None;
    }
    let p = hdr.base.wrapping_add(off as usize);
    let valid = unsafe { *p };
    let total = unsafe { *p.add(1) };
    let value = unsafe { rd_i16(hdr.base, off as usize) };
    Some((valid, total, value))
}

fn navigate_anim(hdr: &HdrView, start_off: i32, mut k: i32) -> Option<(i32, u8, u8)> {
    let mut off = start_off;
    for _ in 0..128 {
        let (valid, total, _) = anim_num(off, hdr)?;
        if (total as i32) < (valid as i32) {
            k = 0;
        }
        if (total as i32) > k {
            return Some((off, valid, total));
        }
        k -= total as i32;
        off = off.checked_add((valid as i32 + 1) * st::ANIM_VALUE_SIZE as i32)?;
    }
    None
}

#[inline]
fn anim_value_at(hdr: &HdrView, off: i32) -> Option<i16> {
    if off < 0 || !hdr.check(off, 2) {
        return None;
    }
    Some(unsafe { rd_i16(hdr.base, off as usize) })
}

fn calc_bone_quaternion(
    hdr: &HdrView,
    frame: i32,
    s: f32,
    bone: &Bone,
    panim_off: i32,
    adj: &[f32; st::MAX_CONTROLLERS],
) -> Option<[f32; 4]> {
    let mut angle1 = [0.0f32; 3];
    let mut angle2 = [0.0f32; 3];
    for j in 0..3 {
        let off = anim_u16(hdr, panim_off, j + 3)? as i32;
        if off == 0 {
            angle1[j] = bone.value[j + 3];
            angle2[j] = bone.value[j + 3];
        } else {
            let start = panim_off.checked_add(off)?;
            let (field_off, valid, total) = navigate_anim(hdr, start, frame)?;
            let valid_i = valid as i32;
            let total_i = total as i32;
            let (a1, a2) = if valid_i > frame {
                let v1 = anim_value_at(hdr, field_off + (frame + 1) * 2)? as f32;
                let v2 = if valid_i > frame + 1 {
                    anim_value_at(hdr, field_off + (frame + 2) * 2)? as f32
                } else if total_i > frame + 1 {
                    v1
                } else {
                    anim_value_at(hdr, field_off + (valid_i + 2) * 2)? as f32
                };
                (v1, v2)
            } else {
                let v1 = anim_value_at(hdr, field_off + valid_i * 2)? as f32;
                let v2 = if total_i > frame + 1 {
                    v1
                } else {
                    anim_value_at(hdr, field_off + (valid_i + 2) * 2)? as f32
                };
                (v1, v2)
            };
            angle1[j] = bone.value[j + 3] + a1 * bone.scale[j + 3];
            angle2[j] = bone.value[j + 3] + a2 * bone.scale[j + 3];
        }
        let ctrl = bone.controller[j + 3];
        if ctrl >= 0 && (ctrl as usize) < adj.len() {
            angle1[j] += adj[ctrl as usize];
            angle2[j] += adj[ctrl as usize];
        }
    }
    let differ = (0..3).any(|i| (angle1[i] - angle2[i]).abs() > 0.001);
    if differ {
        let q1 = angle_quaternion(angle1);
        let q2 = angle_quaternion(angle2);
        Some(quaternion_slerp(q1, q2, s))
    } else {
        Some(angle_quaternion(angle1))
    }
}

fn calc_bone_position(
    hdr: &HdrView,
    frame: i32,
    s: f32,
    bone: &Bone,
    panim_off: i32,
    adj: &[f32; st::MAX_CONTROLLERS],
) -> Option<[f32; 3]> {
    let mut pos = [bone.value[0], bone.value[1], bone.value[2]];
    for j in 0..3 {
        let off = anim_u16(hdr, panim_off, j)? as i32;
        if off != 0 {
            let start = panim_off.checked_add(off)?;
            let (field_off, valid, total) = navigate_anim(hdr, start, frame)?;
            let valid_i = valid as i32;
            let total_i = total as i32;
            let delta = if valid_i > frame {
                if valid_i > frame + 1 {
                    let v1 = anim_value_at(hdr, field_off + (frame + 1) * 2)? as f32;
                    let v2 = anim_value_at(hdr, field_off + (frame + 2) * 2)? as f32;
                    (v1 * (1.0 - s) + s * v2) * bone.scale[j]
                } else {
                    anim_value_at(hdr, field_off + (frame + 1) * 2)? as f32 * bone.scale[j]
                }
            } else if total_i <= frame + 1 {
                let v1 = anim_value_at(hdr, field_off + valid_i * 2)? as f32;
                let v2 = anim_value_at(hdr, field_off + (valid_i + 2) * 2)? as f32;
                (v1 * (1.0 - s) + s * v2) * bone.scale[j]
            } else {
                anim_value_at(hdr, field_off + valid_i * 2)? as f32 * bone.scale[j]
            };
            pos[j] += delta;
        }
        let ctrl = bone.controller[j];
        if ctrl >= 0 && (ctrl as usize) < adj.len() {
            pos[j] += adj[ctrl as usize];
        }
    }
    Some(pos)
}

#[inline]
fn anim_u16(hdr: &HdrView, anim_off: i32, field: usize) -> Option<u16> {
    let off = anim_off.checked_add(st::ANIM_OFFSET as i32 + (field * 2) as i32)?;
    if off < 0 || !hdr.check(off, 2) {
        return None;
    }
    let p = unsafe { hdr.base.add(off as usize) };
    Some(unsafe { p.cast::<u16>().read_unaligned() })
}

#[allow(clippy::too_many_arguments)]
fn calc_rotations(
    hdr: &HdrView,
    seq: &Sequence,
    panim_base: usize,
    mut f: f32,
    input: &AnimInput,
    bones: &[Bone],
    pos_out: &mut [[f32; 3]],
    quat_out: &mut [[f32; 4]],
) -> Option<()> {
    if f > (seq.numframes - 1) as f32 {
        f = (seq.numframes - 1).max(0) as f32;
    } else if f < -0.01 {
        f = -0.01;
    }
    let frame = f as i32;
    let s = f - frame as f32;
    let dadt = estimate_interpolant(input);
    let adj = calc_bone_adj(
        hdr,
        dadt,
        &input.controller,
        &input.prevcontroller,
        input.mouthopen,
    );
    let base_off = panim_base.wrapping_sub(hdr.base as usize) as isize;
    if base_off < 0 || base_off as usize > hdr.length {
        return None;
    }
    for i in 0..hdr.num_bones {
        let anim_off = base_off as i32 + (i * st::ANIM_SIZE) as i32;
        if !hdr.check(anim_off, st::ANIM_SIZE) {
            return None;
        }
        quat_out[i] = calc_bone_quaternion(hdr, frame, s, &bones[i], anim_off, &adj)?;
        pos_out[i] = calc_bone_position(hdr, frame, s, &bones[i], anim_off, &adj)?;
    }
    let mb = seq.motionbone;
    if mb >= 0 && (mb as usize) < hdr.num_bones {
        if (seq.motiontype & st::MOTION_X) != 0 {
            pos_out[mb as usize][0] = 0.0;
        }
        if (seq.motiontype & st::MOTION_Y) != 0 {
            pos_out[mb as usize][1] = 0.0;
        }
        if (seq.motiontype & st::MOTION_Z) != 0 {
            pos_out[mb as usize][2] = 0.0;
        }
    }
    Some(())
}

fn slerp_bones(
    q1: &mut [[f32; 4]],
    pos1: &mut [[f32; 3]],
    q2: &[[f32; 4]],
    pos2: &[[f32; 3]],
    s: f32,
) {
    let s = s.clamp(0.0, 1.0);
    let s1 = 1.0 - s;
    for i in 0..q1.len().min(q2.len()).min(pos1.len()).min(pos2.len()) {
        q1[i] = quaternion_slerp(q1[i], q2[i], s);
        for j in 0..3 {
            pos1[i][j] = pos1[i][j] * s1 + pos2[i][j] * s;
        }
    }
}

pub fn concat_transforms(in1: &Matrix3x4, in2: &Matrix3x4) -> Matrix3x4 {
    let mut out = [[0.0f32; 4]; 3];
    for r in 0..3 {
        for c in 0..3 {
            out[r][c] = in1[r][0] * in2[0][c] + in1[r][1] * in2[1][c] + in1[r][2] * in2[2][c];
        }
        out[r][3] =
            in1[r][0] * in2[0][3] + in1[r][1] * in2[1][3] + in1[r][2] * in2[2][3] + in1[r][3];
    }
    out
}

pub fn transform_point(p: Vec3, m: &Matrix3x4) -> Vec3 {
    Vec3::new(
        p.x * m[0][0] + p.y * m[0][1] + p.z * m[0][2] + m[0][3],
        p.x * m[1][0] + p.y * m[1][1] + p.z * m[1][2] + m[1][3],
        p.x * m[2][0] + p.y * m[2][1] + p.z * m[2][2] + m[2][3],
    )
}

pub fn angle_matrix(angles: &Vec3) -> Matrix3x4 {
    let rad = std::f32::consts::PI * 2.0 / 360.0;
    let sp = (angles.x * rad).sin();
    let sy = (angles.y * rad).sin();
    let sr = (angles.z * rad).sin();
    let cp = (angles.x * rad).cos();
    let cy = (angles.y * rad).cos();
    let cr = (angles.z * rad).cos();
    let mut m = [[0.0f32; 4]; 3];
    m[0][0] = cp * cy;
    m[0][1] = cp * sy;
    m[0][2] = -sp;
    m[1][0] = sr * sp * cy + cr * -sy;
    m[1][1] = sr * sp * sy + cr * cy;
    m[1][2] = sr * cp;
    m[2][0] = cr * sp * cy + -sr * -sy;
    m[2][1] = cr * sp * sy + -sr * cy;
    m[2][2] = cr * cp;
    m[0][3] = 0.0;
    m[1][3] = 0.0;
    m[2][3] = 0.0;
    m
}

pub fn angle_quaternion(angles: [f32; 3]) -> [f32; 4] {
    let (sy, cy) = (angles[2] * 0.5).sin_cos();
    let (sp, cp) = (angles[1] * 0.5).sin_cos();
    let (sr, cr) = (angles[0] * 0.5).sin_cos();
    [
        sr * cp * cy - cr * sp * sy,
        cr * sp * cy + sr * cp * sy,
        cr * cp * sy - sr * sp * cy,
        cr * cp * cy + sr * sp * sy,
    ]
}

pub fn quaternion_slerp(p: [f32; 4], mut q: [f32; 4], t: f32) -> [f32; 4] {
    let mut a = 0.0f32;
    let mut b = 0.0f32;
    for i in 0..4 {
        let d = p[i] - q[i];
        let s = p[i] + q[i];
        a += d * d;
        b += s * s;
    }
    if a > b {
        for v in &mut q {
            *v = -*v;
        }
    }
    let cosom = p[0] * q[0] + p[1] * q[1] + p[2] * q[2] + p[3] * q[3];
    if 1.0 + cosom > 0.000_001 {
        let (sclp, sclq) = if 1.0 - cosom > 0.000_001 {
            let omega = cosom.clamp(-1.0, 1.0).acos();
            let sinom = omega.sin();
            (((1.0 - t) * omega).sin() / sinom, (t * omega).sin() / sinom)
        } else {
            (1.0 - t, t)
        };
        [
            sclp * p[0] + sclq * q[0],
            sclp * p[1] + sclq * q[1],
            sclp * p[2] + sclq * q[2],
            sclp * p[3] + sclq * q[3],
        ]
    } else {
        let qt0 = -q[1];
        let qt1 = q[0];
        let qt2 = -q[3];
        let qt3 = q[2];
        let sclp = ((1.0 - t) * (0.5 * std::f32::consts::PI)).sin();
        let sclq = (t * (0.5 * std::f32::consts::PI)).sin();
        [
            sclp * p[0] + sclq * qt0,
            sclp * p[1] + sclq * qt1,
            sclp * p[2] + sclq * qt2,
            sclp * p[3] + sclq * qt3,
        ]
    }
}

pub fn quaternion_matrix(q: &[f32; 4], m: &mut Matrix3x4) {
    m[0][0] = 1.0 - 2.0 * q[1] * q[1] - 2.0 * q[2] * q[2];
    m[1][0] = 2.0 * q[0] * q[1] + 2.0 * q[3] * q[2];
    m[2][0] = 2.0 * q[0] * q[2] - 2.0 * q[3] * q[1];
    m[0][1] = 2.0 * q[0] * q[1] - 2.0 * q[3] * q[2];
    m[1][1] = 1.0 - 2.0 * q[0] * q[0] - 2.0 * q[2] * q[2];
    m[2][1] = 2.0 * q[1] * q[2] + 2.0 * q[3] * q[0];
    m[0][2] = 2.0 * q[0] * q[2] + 2.0 * q[3] * q[1];
    m[1][2] = 2.0 * q[1] * q[2] - 2.0 * q[3] * q[0];
    m[2][2] = 1.0 - 2.0 * q[0] * q[0] - 2.0 * q[1] * q[1];
    m[0][3] = 0.0;
    m[1][3] = 0.0;
    m[2][3] = 0.0;
}

fn box_corners(mins: Vec3, maxs: Vec3) -> [Vec3; 8] {
    [
        Vec3::new(mins.x, mins.y, mins.z),
        Vec3::new(mins.x, maxs.y, mins.z),
        Vec3::new(maxs.x, maxs.y, mins.z),
        Vec3::new(maxs.x, mins.y, mins.z),
        Vec3::new(maxs.x, maxs.y, maxs.z),
        Vec3::new(mins.x, maxs.y, maxs.z),
        Vec3::new(mins.x, mins.y, maxs.z),
        Vec3::new(maxs.x, mins.y, maxs.z),
    ]
}

#[inline]
unsafe fn rd_i32(base: *const u8, off: usize) -> i32 {
    unsafe { base.add(off).cast::<i32>().read_unaligned() }
}

#[inline]
unsafe fn rd_u32(base: *const u8, off: usize) -> u32 {
    unsafe { base.add(off).cast::<u32>().read_unaligned() }
}

#[inline]
unsafe fn rd_i16(base: *const u8, off: usize) -> i16 {
    unsafe { base.add(off).cast::<i16>().read_unaligned() }
}

#[inline]
unsafe fn rd_f32(base: *const u8, off: usize) -> f32 {
    unsafe { base.add(off).cast::<f32>().read_unaligned() }
}

#[inline]
unsafe fn rd_vec3(base: *const u8, off: usize) -> Vec3 {
    Vec3::new(
        unsafe { rd_f32(base, off) },
        unsafe { rd_f32(base, off + 4) },
        unsafe { rd_f32(base, off + 8) },
    )
}

#[inline]
unsafe fn read_u8_array<const N: usize>(base: *const u8, off: usize) -> [u8; N] {
    let mut out = [0u8; N];
    unsafe { std::ptr::copy_nonoverlapping(base.add(off), out.as_mut_ptr(), N) };
    out
}
