//! Single source of truth for CS 1.6 ABI offsets, signature patterns, and runtime addresses.

use crate::sdk::pattern::{parse_pattern, scan_bytes};
use crate::system::platform;

/// Verified 32-bit GoldSrc `cl_entity_s` field offsets.
pub mod cl_entity {
    pub const SIZE: usize = 0xBAC;
    pub const INDEX: usize = 0x000;
    pub const PLAYER: usize = 0x004;
    pub const CURSTATE: usize = 0x2B0;
    pub const CURSTATE_MESSAGENUM: usize = 0x2BC;
    pub const CURRENT_POSITION: usize = 0x404;
    pub const PH: usize = 0x408;
    pub const HISTORY_MAX: usize = 64;
    pub const HISTORY_MASK: usize = 63;
    pub const MOUTH: usize = 0xB08;
    pub const LATCHED: usize = 0xB10;
    pub const ORIGIN: usize = 0xB48;
    pub const ANGLES: usize = 0xB54;
    pub const MODEL: usize = 0xB94;
}

/// Verified 32-bit GoldSrc `position_history_t` (`cl_entity::ph[64]`) offsets.
pub mod position_history {
    pub const SIZE: usize = 0x1C;
    pub const ANIMTIME: usize = 0x00;
    pub const ORIGIN: usize = 0x04;
    pub const ANGLES: usize = 0x10;
}

/// Verified 32-bit GoldSrc `entity_state_s` (`cl_entity::curstate`) offsets.
pub mod entity_state {
    pub const ORIGIN: usize = 0x010;
    pub const ANGLES: usize = 0x01C;
    pub const SEQUENCE: usize = 0x02C;
    pub const FRAME: usize = 0x030;
    pub const SCALE: usize = 0x040;
    pub const RENDERMODE: usize = 0x048;
    pub const RENDERAMT: usize = 0x04C;
    pub const RENDERCOLOR: usize = 0x050;
    pub const RENDERFX: usize = 0x054;
    pub const MOVETYPE: usize = 0x058;
    pub const ANIMTIME: usize = 0x05C;
    pub const FRAMERATE: usize = 0x060;
    pub const CONTROLLER: usize = 0x068;
    pub const BLENDING: usize = 0x06C;
    pub const MINS: usize = 0x07C;
    pub const MAXS: usize = 0x088;
    pub const USEHULL: usize = 0x0C8;
    pub const IUSER1: usize = 0x104;
    pub const IUSER2: usize = 0x108;
    pub const WEAPONMODEL: usize = 0x0B4;
}

/// Verified 32-bit GoldSrc `latchedvars_s` offsets relative to `cl_entity.latched`.
pub mod latched {
    pub const PREVANIMTIME: usize = 0x00;
    pub const SEQUENCETIME: usize = 0x04;
    pub const PREVSEQBLENDING: usize = 0x08;
    pub const PREVSEQUENCE: usize = 0x24;
    pub const PREVFRAME: usize = 0x28;
    pub const PREVCONTROLLER: usize = 0x2C;
    pub const PREVBLENDING: usize = 0x30;
}

/// Verified 32-bit GoldSrc `mouth_s` (`cl_entity::mouth`) offsets.
pub mod mouth {
    pub const MOUTHOPEN: usize = 0x00;
}

/// Verified 32-bit GoldSrc `player_info_s` offsets.
pub mod player_info {
    pub const GAITSEQUENCE: usize = 380;
    pub const GAITFRAME: usize = 384;
    pub const GAITYAW: usize = 388;
}

/// Verified CS 1.6 `extra_player_info_t` stride and field offsets.
pub mod extra_info {
    pub const STRIDE: usize = 0x74;
    pub const TEAMNUMBER: usize = 0x2A;
    pub const DEAD: usize = 0x3C;
    /// Live player health written by `SpecHealth`/`SpecHealth2` and status-bar target updates.
    pub const HEALTH: usize = 0x44;
}

/// Verified 32-bit GoldSrc `cl_enginefunc_t`, `triangleapi_t`, `efx_api_t` and `event_api_t` slots.
pub mod engine {
    pub const SET_CROSSHAIR: usize = 0x34;
    pub const GET_CVAR_FLOAT: usize = 0x3C;
    pub const GET_PLAYER_INFO: usize = 0x54;
    pub const ANGLE_VECTORS: usize = 0x60;
    pub const GET_VIEW_ANGLES: usize = 0x88;
    pub const SET_VIEW_ANGLES: usize = 0x8C;
    pub const GET_MAX_CLIENTS: usize = 0x90;
    pub const GET_CLIENT_MAXSPEED: usize = 0xB8;
    pub const GET_LOCAL_PLAYER: usize = 0xCC;
    pub const GET_VIEW_MODEL: usize = 0xD0;
    pub const GET_ENTITY_BY_INDEX: usize = 0xD4;
    pub const GET_CLIENT_TIME: usize = 0xD8;
    pub const PM_TRACE_LINE: usize = 0xEC;
    pub const RANDOM_FLOAT: usize = 0x10C;
    pub const RANDOM_LONG: usize = 0x110;
    pub const GET_CVAR_POINTER: usize = 0x120;
    pub const GET_SCREEN_FADE: usize = 0x12C;
    pub const PTRI_API: usize = 0x148;
    pub const PEFX_API: usize = 0x14C;
    pub const EVENT_API: usize = 0x150;
    pub const PNET_API: usize = 0x158;
    pub const GET_SERVER_GRAVITY: usize = 0x1A8;
    pub const GET_MODEL_BY_INDEX: usize = 0x1AC;
    pub const SET_FILTER_MODE: usize = 0x1B0;
    pub const SET_FILTER_COLOR: usize = 0x1B4;
    pub const SET_FILTER_BRIGHTNESS: usize = 0x1B8;
    pub const CVAR_SET: usize = 0x1E4;
    pub const TRI_WORLD_TO_SCREEN: usize = 0x30;
}

/// Verified 32-bit `cvar_s` field offsets (`engine/CDLL_INT2.H` / `cvar.h`).
pub mod cvar {
    pub const VALUE: usize = 0x0C;
}

/// Bullet types from `weapons.h` (`BULLET_PLAYER_*`) plus engine texture material codes
/// from `pm_materials.h` (`CHAR_TEX_*`).
pub mod ballistics {
    pub const BULLET_PLAYER_9MM: i32 = 1;
    pub const BULLET_PLAYER_MP5: i32 = 2;
    pub const BULLET_PLAYER_357: i32 = 3;
    pub const BULLET_PLAYER_BUCKSHOT: i32 = 4;
    pub const BULLET_PLAYER_45ACP: i32 = 9;
    pub const BULLET_PLAYER_338MAG: i32 = 10;
    pub const BULLET_PLAYER_762MM: i32 = 11;
    pub const BULLET_PLAYER_556MM: i32 = 12;
    pub const BULLET_PLAYER_50AE: i32 = 13;
    pub const BULLET_PLAYER_57MM: i32 = 14;
    pub const BULLET_PLAYER_357SIG: i32 = 15;

    pub const CHAR_TEX_CONCRETE: u8 = b'C';
    pub const CHAR_TEX_METAL: u8 = b'M';
    pub const CHAR_TEX_DIRT: u8 = b'D';
    pub const CHAR_TEX_VENT: u8 = b'V';
    pub const CHAR_TEX_GRATE: u8 = b'G';
    pub const CHAR_TEX_TILE: u8 = b'T';
    pub const CHAR_TEX_SLOSH: u8 = b'S';
    pub const CHAR_TEX_WOOD: u8 = b'W';
    pub const CHAR_TEX_COMPUTER: u8 = b'P';
    pub const CHAR_TEX_GLASS: u8 = b'Y';
    pub const CHAR_TEX_FLESH: u8 = b'F';

    /// GoldSrc `CBasePlayer::TraceAttack` hitgroup multipliers (`hl/hitbox.h`).
    pub const HITGROUP_HEAD: i32 = 1;
    pub const HITGROUP_CHEST: i32 = 2;
    pub const HITGROUP_STOMACH: i32 = 3;
    pub const HITGROUP_LEFTARM: i32 = 4;
    pub const HITGROUP_RIGHTARM: i32 = 5;
    pub const HITGROUP_LEFTLEG: i32 = 6;
    pub const HITGROUP_RIGHTLEG: i32 = 7;

    pub const HEAD_MULTIPLIER: f32 = 4.0;
    pub const STOMACH_MULTIPLIER: f32 = 1.25;
    pub const LIMB_MULTIPLIER: f32 = 0.75;
    pub const DEFAULT_MULTIPLIER: f32 = 1.0;

    pub const RANGE_DIVISOR: f32 = 500.0;
    pub const PEN_POWER_STEP: f32 = 42.0;
    pub const PEN_DISTANCE_FALLOFF: f32 = 0.75;
    pub const DEFAULT_DAMAGE_MODIFIER: f32 = 0.5;
}

/// Verified `net_api_s` and `net_status_s` 32-bit offsets.
pub mod net_api {
    pub const STATUS: usize = 0x04;
    pub const STATUS_SIZE: usize = 0x48;
    pub const STATUS_CONNECTED: usize = 0x00;
    pub const STATUS_LATENCY: usize = 0x30;
}

/// Verified 32-bit `CGameStudioModelRenderer` vtable and member offsets.
pub mod studio_renderer {
    #[cfg(target_os = "linux")]
    pub const VTABLE_SETUP_BONES: usize = 0x1C;
    #[cfg(target_os = "windows")]
    pub const VTABLE_SETUP_BONES: usize = 0x18;

    #[cfg(target_os = "linux")]
    pub const M_CL_TIME: usize = 0x04;
    #[cfg(target_os = "windows")]
    pub const M_CL_TIME: usize = 0x08;

    #[cfg(target_os = "linux")]
    pub const M_F_DO_INTERP: usize = 0x14;
    #[cfg(target_os = "windows")]
    pub const M_F_DO_INTERP: usize = 0x18;

    #[cfg(target_os = "linux")]
    pub const M_P_CURRENT_ENTITY: usize = 0x2C;
    #[cfg(target_os = "windows")]
    pub const M_P_CURRENT_ENTITY: usize = 0x30;

    #[cfg(target_os = "linux")]
    pub const M_P_RENDER_MODEL: usize = 0x30;
    #[cfg(target_os = "windows")]
    pub const M_P_RENDER_MODEL: usize = 0x34;

    #[cfg(target_os = "linux")]
    pub const M_P_PLAYER_INFO: usize = 0x34;
    #[cfg(target_os = "windows")]
    pub const M_P_PLAYER_INFO: usize = 0x38;

    #[cfg(target_os = "linux")]
    pub const M_N_PLAYER_INDEX: usize = 0x38;
    #[cfg(target_os = "windows")]
    pub const M_N_PLAYER_INDEX: usize = 0x3C;

    #[cfg(target_os = "linux")]
    pub const M_P_STUDIO_HEADER: usize = 0x40;
    #[cfg(target_os = "windows")]
    pub const M_P_STUDIO_HEADER: usize = 0x44;

    #[cfg(target_os = "linux")]
    pub const M_PROTATIONMATRIX: usize = 0x409C;
    #[cfg(target_os = "windows")]
    pub const M_PROTATIONMATRIX: usize = 0x40A0;

    #[cfg(target_os = "linux")]
    pub const M_PBONETRANSFORM: usize = 0x40A4;
    #[cfg(target_os = "windows")]
    pub const M_PBONETRANSFORM: usize = 0x40A8;

    #[cfg(target_os = "linux")]
    pub const M_PLIGHTTRANSFORM: usize = 0x40A8;
    #[cfg(target_os = "windows")]
    pub const M_PLIGHTTRANSFORM: usize = 0x40AC;

    #[cfg(target_os = "linux")]
    pub const M_N_PLAYER_GAIT_SEQUENCES: usize = 0x40AC;
    #[cfg(target_os = "windows")]
    pub const M_N_PLAYER_GAIT_SEQUENCES: usize = 0x40B0;
}

/// Verified `event_api_t` slots in CS 1.6 `hw.so` / `hw.dll` (`common/event_api.h`).
pub mod event_api {
    pub const FIND_MODEL_INDEX: usize = 0x0C;
    pub const LOCAL_PLAYER_VIEWHEIGHT: usize = 0x18;
    pub const INDEX_FROM_TRACE: usize = 0x20;
    pub const GET_PHYSENT: usize = 0x24;
    pub const SET_UP_PLAYER_PREDICTION: usize = 0x28;
    pub const PUSH_PM_STATES: usize = 0x2C;
    pub const POP_PM_STATES: usize = 0x30;
    pub const SET_SOLID_PLAYERS: usize = 0x34;
    pub const SET_TRACE_HULL: usize = 0x38;
    pub const PLAYER_TRACE: usize = 0x3C;
    pub const TRACE_TEXTURE: usize = 0x4C;
}

/// Verified `efx_api_t` slots in CS 1.6 `hw.so` / `hw.dll`.
pub mod efx_api {
    pub const R_BEAM_POINTS: usize = 0x0F8;
    pub const CL_TEMP_ENT_ALLOC_NO_MODEL: usize = 0x10C;
}

/// GoldSrc `PM_*` trace flags (verified from `EV_PlayerTrace`/`PM_PlayerTrace`).
pub mod trace {
    pub const PM_NORMAL: i32 = 0;
    pub const PM_STUDIO_BOX: i32 = 2;
    pub const PM_GLASS_IGNORE: i32 = 4;
    pub const PM_WORLD_ONLY: i32 = 8;

    pub const HULL_POINT: i32 = 2;
    pub const HULL_DUCK: i32 = 1;
    pub const HULL_STAND: i32 = 0;
    pub const NO_IGNORE_ENT: i32 = -1;
    pub const MAX_TRACE_DIST: f32 = 8192.0;
}

pub const MAX_CLIENTS: i32 = 64;

/// Verified `TEMPENTITY` and `model_t` fields from `CL_TempEntAllocNoModel`/`CL_TempEntAllocHigh`.
pub mod temp_entity {
    pub const DIE: usize = 0x04;
    pub const FRAME_MAX: usize = 0x08;
    pub const ENTITY: usize = 0x44;
    pub const ORIGIN: usize = 0xB8C;
    pub const MODEL: usize = 0xBD8;
}

/// Verified 32-bit GoldSrc `model_t` offsets.
pub mod model {
    pub const SIZE: usize = 392;
    pub const NAME_MAX: usize = 64;
    pub const TYPE: usize = 68;
    pub const MINS: usize = 84;
    pub const MAXS: usize = 96;
    pub const CACHE_DATA: usize = 388;
    pub const MOD_STUDIO: i32 = 3;
    pub const IDST: i32 = 0x5453_4449;
}

/// Verified GoldSrc `studiohdr_t`, `mstudioseqdesc_t`, `mstudiobone_t` and hitbox ABI layouts.
pub mod studio {
    pub const HDR_ID: usize = 0;
    pub const HDR_VERSION: usize = 4;
    pub const HDR_LENGTH: usize = 72;
    pub const HDR_NUMBONES: usize = 140;
    pub const HDR_BONEINDEX: usize = 144;
    pub const HDR_NUMBONECONTROLLERS: usize = 148;
    pub const HDR_BONECONTROLLERINDEX: usize = 152;
    pub const HDR_NUMHITBOXES: usize = 156;
    pub const HDR_HITBOXINDEX: usize = 160;
    pub const HDR_NUMSEQ: usize = 164;
    pub const HDR_SEQINDEX: usize = 168;
    pub const HDR_SIZE: usize = 244;

    pub const BONE_PARENT: usize = 32;
    pub const BONE_CONTROLLER: usize = 40;
    pub const BONE_VALUE: usize = 64;
    pub const BONE_SCALE: usize = 88;
    pub const BONE_SIZE: usize = 112;

    pub const HITBOX_BONE: usize = 0;
    pub const HITBOX_GROUP: usize = 4;
    pub const HITBOX_BBMIN: usize = 8;
    pub const HITBOX_BBMAX: usize = 20;
    pub const HITBOX_SIZE: usize = 32;

    pub const BONECONTROLLER_TYPE: usize = 4;
    pub const BONECONTROLLER_START: usize = 8;
    pub const BONECONTROLLER_END: usize = 12;
    pub const BONECONTROLLER_INDEX: usize = 20;
    pub const BONECONTROLLER_SIZE: usize = 24;

    pub const SEQ_FPS: usize = 32;
    pub const SEQ_FLAGS: usize = 36;
    pub const SEQ_NUMFRAMES: usize = 56;
    pub const SEQ_MOTIONTYPE: usize = 68;
    pub const SEQ_MOTIONBONE: usize = 72;
    pub const SEQ_NUMBLENDS: usize = 120;
    pub const SEQ_ANIMINDEX: usize = 124;
    pub const SEQ_SEQGROUP: usize = 156;
    pub const SEQ_SIZE: usize = 176;
    pub const SEQGROUP_SIZE: usize = 104;

    pub const ANIM_OFFSET: usize = 0;
    pub const ANIM_SIZE: usize = 12;
    pub const ANIM_VALUE_SIZE: usize = 2;

    pub const SEQ_FLAG_LOOPING: i32 = 0x0001;
    pub const STUDIO_RENDER: i32 = 1;
    pub const MOTION_X: i32 = 0x0001;
    pub const MOTION_Y: i32 = 0x0002;
    pub const MOTION_Z: i32 = 0x0004;
    pub const MOTION_XR: i32 = 0x0008;
    pub const MOTION_YR: i32 = 0x0010;
    pub const MOTION_ZR: i32 = 0x0020;
    pub const MOTION_TYPES: i32 = 0x7FFF;
    pub const MOTION_RLOOP: i32 = 0x8000;
    pub const MAX_CONTROLLERS: usize = 8;
    pub const MAX_BONES: usize = 128;

    #[repr(C)]
    pub struct HeaderLayout {
        pub id: i32,
        pub version: i32,
        pub name: [u8; 64],
        pub length: i32,
        pub eyeposition: [f32; 3],
        pub min: [f32; 3],
        pub max: [f32; 3],
        pub bbmin: [f32; 3],
        pub bbmax: [f32; 3],
        pub flags: i32,
        pub numbones: i32,
        pub boneindex: i32,
        pub numbonecontrollers: i32,
        pub bonecontrollerindex: i32,
        pub numhitboxes: i32,
        pub hitboxindex: i32,
        pub numseq: i32,
        pub seqindex: i32,
        pub numseqgroups: i32,
        pub seqgroupindex: i32,
        pub numtextures: i32,
        pub textureindex: i32,
        pub texturedataindex: i32,
        pub numskinref: i32,
        pub numskinfamilies: i32,
        pub skinindex: i32,
        pub numbodyparts: i32,
        pub bodypartindex: i32,
        pub numattachments: i32,
        pub attachmentindex: i32,
        pub soundtable: i32,
        pub soundindex: i32,
        pub soundgroups: i32,
        pub soundgroupindex: i32,
        pub numtransitions: i32,
        pub transitionindex: i32,
    }

    #[repr(C)]
    pub struct BoneLayout {
        pub name: [u8; 32],
        pub parent: i32,
        pub flags: i32,
        pub bonecontroller: [i32; 6],
        pub value: [f32; 6],
        pub scale: [f32; 6],
    }

    #[repr(C)]
    pub struct HitboxLayout {
        pub bone: i32,
        pub group: i32,
        pub bbmin: [f32; 3],
        pub bbmax: [f32; 3],
    }

    #[repr(C)]
    pub struct SequenceLayout {
        pub label: [u8; 32],
        pub fps: f32,
        pub flags: i32,
        pub activity: i32,
        pub actweight: i32,
        pub numevents: i32,
        pub eventindex: i32,
        pub numframes: i32,
        pub numpivots: i32,
        pub pivotindex: i32,
        pub motiontype: i32,
        pub motionbone: i32,
        pub linearmovement: [f32; 3],
        pub automoveposindex: i32,
        pub automoveangleindex: i32,
        pub bbmin: [f32; 3],
        pub bbmax: [f32; 3],
        pub numblends: i32,
        pub animindex: i32,
        pub blendtype: [i32; 2],
        pub blendstart: [f32; 2],
        pub blendend: [f32; 2],
        pub blendparent: i32,
        pub seqgroup: i32,
        pub entrynode: i32,
        pub exitnode: i32,
        pub nodeflags: i32,
        pub nextseq: i32,
    }

    #[repr(C)]
    pub struct SeqGroupLayout {
        pub label: [u8; 32],
        pub name: [u8; 64],
        pub unused1: i32,
        pub unused2: i32,
    }
}

/// Verified GoldSrc `engine_studio_api_t` slots from `r_studioint.h`.
pub mod engine_studio_api {
    pub const GET_CURRENT_ENTITY: usize = 0x18;
    pub const PLAYER_INFO: usize = 0x1C;
    pub const GET_TIMES: usize = 0x28;
    pub const STUDIO_DRAW_POINTS: usize = 0x64;
    pub const GET_FORCE_FACE_FLAGS: usize = 0x84;
    pub const SET_FORCE_FACE_FLAGS: usize = 0x88;
    pub const IS_HARDWARE: usize = 0xA0;
    pub const STUDIO_RENDER_SHADOW: usize = 0xB4;
}

/// Verified GoldSrc `r_studio_interface_t` slots.
pub mod studio_interface {
    pub const STUDIO_DRAW_MODEL: usize = 0x04;
    pub const STUDIO_DRAW_PLAYER: usize = 0x08;
}

/// Verified GoldSrc engine `screenfade_t` global layout and fade flags.
pub mod screenfade {
    pub const FADE_SPEED: usize = 0x00;
    pub const FADE_END: usize = 0x04;
    pub const FADE_TOTAL_END: usize = 0x08;
    pub const FADE_RESET: usize = 0x0C;
    pub const FADER: usize = 0x10;
    pub const FADEG: usize = 0x11;
    pub const FADEB: usize = 0x12;
    pub const FADEALPHA: usize = 0x13;
    pub const FLAGS: usize = 0x14;
    #[cfg(target_os = "linux")]
    pub const NOW: usize = 0x4C;
    #[cfg(target_os = "windows")]
    pub const NOW: usize = 0x50;
    pub const FFADE_IN: i32 = 0x01;
    pub const FFADE_OUT: i32 = 0x02;
    pub const WHITE_MIN: u8 = 200;
    pub const ALPHA_MIN: u8 = 40;
}

/// Verified 32-bit GoldSrc `playermove_s` field offsets.
pub mod pmove {
    pub const ORIGIN: usize = 0x38;
    pub const VELOCITY: usize = 0x5C;
    pub const VIEW_OFS: usize = 0x80;
    pub const B_IN_DUCK: usize = 0x90;
    pub const FL_FALL_VELOCITY: usize = 0x9C;
    pub const PUNCHANGLE: usize = 0xA0;
    pub const FL_NEXT_PRIMARY_ATTACK: usize = 0xB0;
    pub const FLAGS: usize = 0xB8;
    pub const USEHULL: usize = 0xBC;
    pub const OLD_BUTTONS: usize = 0xC8;
    pub const DEAD: usize = 0xD0;
    pub const SPECTATOR: usize = 0xD8;
    pub const MOVETYPE: usize = 0xDC;
    pub const ONGROUND: usize = 0xE0;
    pub const MAXSPEED: usize = 0x1F4;
    pub const CLIENT_MAXSPEED: usize = 0x1F8;
}

/// Verified 32-bit GoldSrc `ref_params_s` field offsets from `ref_params.h`.
pub mod ref_params {
    pub const VIEWORG: usize = 0x00;
    pub const FORWARD: usize = 0x18;
    pub const RIGHT: usize = 0x24;
    pub const UP: usize = 0x30;
    pub const SPECTATOR: usize = 0x4C;
    pub const HEALTH: usize = 0x8C;
    pub const PUNCHANGLE: usize = 0xA0;
    pub const MOVEVARS: usize = 0xCC;
}

/// Verified 32-bit GoldSrc `movevars_s` field offsets from `pm_movevars.h`.
pub mod movevars {
    pub const GRAVITY: usize = 0x00;
    pub const SKY_NAME: usize = 0x44;
    pub const SKY_NAME_LEN: usize = 32;
    pub const MAXSPEED: usize = 0x08;
    pub const AIRACCELERATE: usize = 0x14;
}

/// Verified 32-bit GoldSrc `local_state_t` and `weapon_data_t` offsets (`entity_state.h`, `weaponinfo.h`).
pub mod local_state {
    pub const CLIENT_FOV: usize = 0x1B4;
    pub const CLIENT_WEAPON_ID: usize = 0x1BC;
    pub const CLIENT_NEXT_ATTACK: usize = 0x1D0;
    pub const WEAPONDATA: usize = 0x330;
    pub const WEAPONDATA_STRIDE: usize = 0x58;
    pub const WEAPON_CLIP: usize = 0x04;
    pub const WEAPON_NEXT_PRIMARY_ATTACK: usize = 0x08;
    pub const WEAPON_IN_RELOAD: usize = 0x14;
    pub const WEAPON_IN_ZOOM: usize = 0x30;
    pub const MAX_WEAPONS: usize = 32;
}

#[cfg(target_os = "linux")]
pub const HW_MODULE: &str = "hw.so";
#[cfg(target_os = "windows")]
pub const HW_MODULE: &str = "hw.dll";

#[cfg(target_os = "linux")]
pub const CLIENT_MODULE: &str = "client.so";
#[cfg(target_os = "windows")]
pub const CLIENT_MODULE: &str = "client.dll";

#[cfg(target_os = "linux")]
const S_START_DYNAMIC_SOUND_SIG: &str =
    "83 EC 0C 83 3D ? ? ? ? 00 D9 44 24 20 89 1C 24 8B 44 24 10 89 74 24 04 8B 54 24 14";

#[cfg(target_os = "windows")]
const S_START_DYNAMIC_SOUND_SIG: &str = "55 8B EC 83 EC 5C A1 ? ? ? ? 33 C5 89 45 FC 83 3D ? ? ? ? 00 8B 45 08 8B 4D 0C 53 8B 5D 10 89 45 B8 C7 45 AC 00 00 00 00";

#[cfg(target_os = "linux")]
const G_HUD_FOV_SIG: AddrSig = AddrSig {
    // `client.so::__MsgFunc_SetFOV`: `fsts g_lastFOV; jne; fstp; mov %esi, gHUD.m_iFOV`.
    pattern: "89 5C 24 1C 85 DB DB 44 24 1C D9 15 ? ? ? ? 75 2B DD D8 89 35 ? ? ? ?",
    operand_offset: 22,
    adjust: 0,
};

#[cfg(target_os = "windows")]
const G_HUD_FOV_SIG: AddrSig = AddrSig {
    // `client.dll::MsgFunc_SetFOV`: `movss g_lastFOV, xmm0; test esi,esi; jne; mov gHUD.m_iFOV, edi`.
    pattern: "F3 0F 11 05 ? ? ? ? 85 F6 75 15 89 3D ? ? ? ?",
    operand_offset: 14,
    adjust: 0,
};

#[cfg(target_os = "linux")]
const G_LAST_FOV_SIG: AddrSig = AddrSig {
    pattern: G_HUD_FOV_SIG.pattern,
    operand_offset: 12,
    adjust: 0,
};

#[cfg(target_os = "windows")]
const G_LAST_FOV_SIG: AddrSig = AddrSig {
    pattern: G_HUD_FOV_SIG.pattern,
    operand_offset: 4,
    adjust: 0,
};

#[cfg(target_os = "linux")]
const MSG_FUNC_SET_FOV_SIG: &str = "56 53 83 EC 24 8B 44 24 34 89 44 24 04 8B 44 24 38 89 04 24 E8 ? ? ? ? E8 ? ? ? ? 89 C3 A1 ? ? ? ? F3 0F 2C 70 0C";

#[cfg(target_os = "windows")]
const MSG_FUNC_SET_FOV_SIG: &str = "55 8B EC 51 56 57 FF 75 0C FF 75 10 E8 ? ? ? ? 83 C4 08 E8 ? ? ? ? 8B 0D ? ? ? ? 8B F0 68 ? ? ? ? F3 0F 2C 79 0C";

#[cfg(target_os = "linux")]
const R_LOAD_SKYS_SIG: &str = "55 57 56 53 81 EC BC 00 00 00 65 A1 14 00 00 00 89 84 24 AC 00 00 00 31 C0 A1 ? ? ? ? 85 C0 75 6F";
#[cfg(target_os = "linux")]
const G_LOAD_SKY_OPERAND_OFFSET: usize = 26;

#[cfg(target_os = "windows")]
const R_LOAD_SKYS_SIG: &str =
    "55 8B EC 83 EC 6C A1 ? ? ? ? 33 C5 89 45 FC 83 3D ? ? ? ? 00 56 C7 45 AC 00 00 00 00 75 33";
#[cfg(target_os = "windows")]
const G_LOAD_SKY_OPERAND_OFFSET: usize = 18;

#[cfg(target_os = "linux")]
const NETCHAN_CAN_PACKET_SIG: &str =
    "D9 05 ? ? ? ? D9 EE D9 C9 8B 44 24 04 DF E9 DD D8 7A 08 75 06 83 78 04 01";

#[cfg(target_os = "windows")]
const NETCHAN_CAN_PACKET_SIG: &str =
    "55 8B EC F3 0F 10 05 ? ? ? ? 0F 2E 05 ? ? ? ? 8B 4D 08 9F F6 C4 44 7A 1A 83 79 04 01";

/// Signature descriptor for extracting a relocated 32-bit absolute address from an instruction.
struct AddrSig {
    pattern: &'static str,
    operand_offset: usize,
    adjust: isize,
}

#[cfg(target_os = "linux")]
const PMOVE_SIG: AddrSig = AddrSig {
    // `PM_Jump`: `push %ebx; sub $0x38, %esp; mov pmove, %eax; mov 0xd0(%eax), %ebx`
    pattern: "53 83 EC 38 A1 ? ? ? ? 8B 98 D0 00 00 00",
    operand_offset: 5,
    adjust: 0,
};

#[cfg(target_os = "windows")]
const PMOVE_SIG: AddrSig = AddrSig {
    // Modern Steam `PM_Init`: flag check at `pmove_ptr + 8`, followed by `je`.
    pattern: "55 8B EC 83 3D ? ? ? ? 00 74 18",
    operand_offset: 5,
    adjust: -0x08,
};

#[cfg(target_os = "linux")]
const G_ENGFUNCS_SIG: AddrSig = AddrSig {
    // `Initialize`: `mov %edx, gEngfuncs(%eax); je ...`
    pattern: "83 FB 07 89 90 ? ? ? ? 74",
    operand_offset: 5,
    adjust: 0,
};

#[cfg(target_os = "windows")]
const G_ENGFUNCS_SIG: AddrSig = AddrSig {
    // `client.dll::Initialize`: `mov esi, [ebp+8]; push edi; mov edi, offset gEngfuncs; rep movsd`.
    // Verified unique on Steam CS 1.6 `client.dll` (Dec 11 2023): operand is the `gEngfuncs` array.
    pattern: "56 8B 75 08 57 BF ? ? ? ? F3 A5",
    operand_offset: 6,
    adjust: 0,
};

#[cfg(target_os = "linux")]
const G_PLAYER_EXTRA_INFO_SIG: AddrSig = AddrSig {
    // `MsgFunc_Location`: `imul $0x74, %ebx, %esi; mov %edx, 8(%esp); add $(g_PlayerExtraInfo+0x48), %esi`
    pattern: "6B F3 74 89 54 24 08 81 C6 ? ? ? ?",
    operand_offset: 9,
    adjust: -0x48,
};

#[cfg(target_os = "windows")]
const G_PLAYER_EXTRA_INFO_SIG: AddrSig = AddrSig {
    // `client.dll::GetPlayerLocation`: bounds check (`index < 0x41`), `imul eax, 0x74`,
    // `add eax, offset (g_PlayerExtraInfo + 0x48)` (`location[32]` sits at `+0x48`).
    pattern: "83 F8 41 73 0C 6B C0 74 05 ? ? ? ?",
    operand_offset: 9,
    adjust: -0x48,
};

fn resolve_sig_addr(bytes: &[u8], sig: &AddrSig) -> usize {
    let Ok(pat) = parse_pattern(sig.pattern) else {
        return 0;
    };
    let Some(pos) = scan_bytes(bytes, &pat) else {
        return 0;
    };
    let op_pos = pos + sig.operand_offset;
    if op_pos + 4 > bytes.len() {
        return 0;
    }
    let raw = u32::from_le_bytes([
        bytes[op_pos],
        bytes[op_pos + 1],
        bytes[op_pos + 2],
        bytes[op_pos + 3],
    ]) as usize;
    if raw == 0 {
        0
    } else {
        raw.wrapping_add_signed(sig.adjust)
    }
}

#[cfg(target_os = "linux")]
const G_WORLD_TO_SCREEN_SIG: AddrSig = AddrSig {
    // `hw.so::ScreenTransform`: full 2D projection body (the `WorldTransform` sibling writes z and
    // differs in the final divide/branch epilogue), so this pattern matches only `ScreenTransform`.
    pattern: "8B 44 24 04 D9 05 ? ? ? ? 8B 54 24 08 D8 08 D9 05 ? ? ? ? D8 48 04 DE C1 D9 05 ? ? ? ? D8 48 08 DE C1 D8 05 ? ? ? ? D9 12 D9 05 ? ? ? ? D8 08 D9 05 ? ? ? ? D8 48 04 DE C1 D9 05 ? ? ? ? D8 48 08 DE C1 D8 05 ? ? ? ? D9 52 04 D9 05 ? ? ? ? D8 08 D9 05 ? ? ? ? D8 48 04 DE C1 D9 05 ? ? ? ? D8 48 08 DE C1 D8 05 ? ? ? ? D9 EE D9 C9 DB E9 DD D9 7A 02 74 1B D8 3D ? ? ? ? DC CA D9 CA D9 1A D8 C9 D9 5A 04",
    operand_offset: 6,
    adjust: 0,
};

#[cfg(target_os = "linux")]
const G_SCREENFADE_SIG: AddrSig = AddrSig {
    // `hw.so::V_FadeAlpha`: `fldl now; flds screenfade.fadeReset; fxch; fucomi; fstp`
    pattern: "DD 05 ? ? ? ? D9 05 ? ? ? ? D9 C9 DB E9",
    operand_offset: 8,
    adjust: -0x0C,
};

#[cfg(target_os = "windows")]
const G_WORLD_TO_SCREEN_SIG: AddrSig = AddrSig {
    // `hw.dll::ScreenTransform` SSE body: `mulss xmm2, [gWorldToScreen]` at pattern offset 33
    // yields the base of the 4x4 `gWorldToScreen` matrix (column-major, matching `project_matrix`).
    pattern: "55 8B EC 8B 45 08 0F 57 E4 F3 0F 10 05 ? ? ? ? 8B 4D 0C F3 0F 59 40 04 F3 0F 10 10 F3 0F 59 15 ? ? ? ?",
    operand_offset: 33,
    adjust: 0,
};

#[cfg(target_os = "windows")]
const G_SCREENFADE_SIG: AddrSig = AddrSig {
    // `hw.dll::V_FadeAlpha`: `movss xmm0, screenfade.fadeReset; movsd xmm2, screenfade.now`.
    // `fadeReset` sits at `+0x0C` (`screenfade::FADE_RESET`) on Windows; verified layout:
    // fadeReset `+0x0C`, flags `+0x14`, now `+0x50`.
    pattern: "F3 0F 10 05 ? ? ? ? F2 0F 10 15 ? ? ? ? A0 ? ? ? ? F3 0F 10 0D ? ? ? ?",
    operand_offset: 4,
    adjust: -0x0C,
};

#[cfg(target_os = "linux")]
const STUDIO_IFACE_SIG: AddrSig = AddrSig {
    // `HUD_GetStudioModelInterface`: `movl $studio, (%eax)`.
    pattern: "8B 44 24 24 C7 00 ? ? ? ? 31 C0 8B 54 24 28",
    operand_offset: 6,
    adjust: 0,
};

#[cfg(target_os = "windows")]
const STUDIO_IFACE_SIG: AddrSig = AddrSig {
    // `client.dll::HUD_GetStudioModelInterface`: stores `&studio` (`r_studio_interface_t`)
    // via `mov [eax], imm32`. Verified unique on Steam CS 1.6 `client.dll`.
    pattern: "8B 45 0C B9 2E 00 00 00 56 8B 75 10 57 C7 00 ? ? ? ? BF ? ? ? ? F3 A5 B9",
    operand_offset: 15,
    adjust: 0,
};

#[cfg(target_os = "linux")]
const ENGINE_STUDIO_IFACE_SIG: AddrSig = AddrSig {
    // `HUD_GetStudioModelInterface` copies IEngineStudio fields: `mov %ecx, disp(%eax)`.
    pattern: "89 88 ? ? ? ? 89 90 ? ? ? ? 3D B8 00 00 00",
    operand_offset: 2,
    adjust: 8,
};

#[cfg(target_os = "windows")]
const ENGINE_STUDIO_IFACE_SIG: AddrSig = AddrSig {
    // `client.dll::HUD_GetStudioModelInterface`: `rep movsd` copying `engine_studio_api_s`
    // into the global `IEngineStudio` table (`mov edi, offset engine_studio_interface`).
    pattern: "57 C7 00 ? ? ? ? BF ? ? ? ? F3 A5 B9 ? ? ? ? E8",
    operand_offset: 8,
    adjust: 0,
};

#[cfg(target_os = "linux")]
const G_STUDIO_RENDERER_SIG: AddrSig = AddrSig {
    // `HUD_GetStudioModelInterface`: pushes `&g_StudioRenderer` before `CStudioModelRenderer::Init`.
    pattern: "89 88 ? ? ? ? 89 90 ? ? ? ? 3D B8 00 00 00 72 DF C7 04 24 ? ? ? ? E8",
    operand_offset: 22,
    adjust: 0,
};

#[cfg(target_os = "windows")]
const G_STUDIO_RENDERER_SIG: AddrSig = AddrSig {
    // `client.dll::HUD_GetStudioModelInterface`: `mov ecx, offset g_StudioRenderer; call Init`.
    pattern: "57 C7 00 ? ? ? ? BF ? ? ? ? F3 A5 B9 ? ? ? ? E8",
    operand_offset: 15,
    adjust: 0,
};

#[cfg(target_os = "linux")]
const CLS_NETCHAN_SIG: AddrSig = AddrSig {
    // `hw.so::CL_Move`: `movl $cls.netchan, (%esp); call Netchan_CanPacket; test %eax,%eax; je; mov edx`.
    pattern: "C7 04 24 ? ? ? ? E8 ? ? ? ? 85 C0 0F 84 ? ? ? ? 8B 15",
    operand_offset: 3,
    adjust: 0,
};

#[cfg(target_os = "windows")]
fn normalize_pe_runtime_addr(module_name: &str, module_bytes_len: usize, raw: usize) -> usize {
    if raw == 0 {
        return 0;
    }
    let Some(module_base) = platform::find_module_base(module_name) else {
        return raw;
    };
    if raw >= module_base && raw < module_base.saturating_add(module_bytes_len) {
        return raw;
    }
    // If the immediate operand still contains the PE preferred VA, translate it to runtime.
    if let Some((_, bytes)) = platform::module_bytes(module_name)
        && bytes.len() > 0x40
    {
        let e_lfanew =
            u32::from_le_bytes([bytes[0x3C], bytes[0x3D], bytes[0x3E], bytes[0x3F]]) as usize;
        if e_lfanew + 0x38 <= bytes.len() {
            let ib = &bytes[e_lfanew + 0x34..e_lfanew + 0x38];
            let preferred = u32::from_le_bytes([ib[0], ib[1], ib[2], ib[3]]) as usize;
            if preferred != 0
                && raw >= preferred
                && raw < preferred.saturating_add(module_bytes_len)
            {
                return module_base + (raw - preferred);
            }
        }
    }
    raw
}

#[inline]
fn resolve_sig_runtime(module_name: &str, bytes: &[u8], sig: &AddrSig) -> usize {
    let raw = resolve_sig_addr(bytes, sig);
    #[cfg(target_os = "windows")]
    {
        normalize_pe_runtime_addr(module_name, bytes.len(), raw)
    }
    #[cfg(target_os = "linux")]
    {
        // The game's `.so` files use TEXTREL: the dynamic loader already patched every absolute
        // operand (`R_386_RELATIVE`) in the live image, so `raw` is a runtime address. Adding the
        // load base here would double-relocate it.
        let _ = module_name;
        raw
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = module_name;
        raw
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Offsets {
    pub cl_create_move: usize,
    pub pmove_ptr_addr: usize,
    pub g_engfuncs: usize,
    pub g_player_extra_info: usize,
    pub g_world_to_screen: usize,
    pub g_screenfade: usize,
    pub studio_interface: usize,
    pub engine_studio_interface: usize,
    pub s_start_dynamic_sound: usize,
    pub v_calc_refdef: usize,
    pub hud_post_run_cmd: usize,
    pub cl_is_third_person: usize,
    pub hud_draw_transparent_triangles: usize,
    pub g_hud_fov: usize,
    pub g_last_fov: usize,
    pub msg_func_set_fov: usize,
    pub r_load_skys: usize,
    pub g_load_sky: usize,
    pub netchan_can_packet: usize,
    pub cls_netchan: usize,
    pub g_studio_renderer: usize,
}

impl Offsets {
    pub fn resolve_all() -> Self {
        let mut out = Self {
            cl_create_move: platform::find_export(CLIENT_MODULE, "CL_CreateMove").unwrap_or(0),
            v_calc_refdef: platform::find_export(CLIENT_MODULE, "V_CalcRefdef").unwrap_or(0),
            hud_post_run_cmd: platform::find_export(CLIENT_MODULE, "HUD_PostRunCmd").unwrap_or(0),
            cl_is_third_person: platform::find_export(CLIENT_MODULE, "CL_IsThirdPerson")
                .unwrap_or(0),
            hud_draw_transparent_triangles: platform::find_export(
                CLIENT_MODULE,
                "HUD_DrawTransparentTriangles",
            )
            .unwrap_or(0),
            ..Self::default()
        };

        if let Some((client_base, client_bytes)) = platform::module_bytes(CLIENT_MODULE) {
            out.pmove_ptr_addr = resolve_sig_runtime(CLIENT_MODULE, client_bytes, &PMOVE_SIG);
            out.g_engfuncs = resolve_sig_runtime(CLIENT_MODULE, client_bytes, &G_ENGFUNCS_SIG);
            out.g_player_extra_info =
                resolve_sig_runtime(CLIENT_MODULE, client_bytes, &G_PLAYER_EXTRA_INFO_SIG);
            out.studio_interface =
                resolve_sig_runtime(CLIENT_MODULE, client_bytes, &STUDIO_IFACE_SIG);
            out.engine_studio_interface =
                resolve_sig_runtime(CLIENT_MODULE, client_bytes, &ENGINE_STUDIO_IFACE_SIG);
            out.g_studio_renderer =
                resolve_sig_runtime(CLIENT_MODULE, client_bytes, &G_STUDIO_RENDERER_SIG);
            out.g_hud_fov = resolve_sig_runtime(CLIENT_MODULE, client_bytes, &G_HUD_FOV_SIG);
            out.g_last_fov = resolve_sig_runtime(CLIENT_MODULE, client_bytes, &G_LAST_FOV_SIG);
            if let Ok(pat) = parse_pattern(MSG_FUNC_SET_FOV_SIG)
                && let Some(off) = scan_bytes(client_bytes, &pat)
            {
                out.msg_func_set_fov = client_base + off;
            }
        }

        if let Some((hw_base, hw_bytes)) = platform::module_bytes(HW_MODULE) {
            out.g_world_to_screen =
                resolve_sig_runtime(HW_MODULE, hw_bytes, &G_WORLD_TO_SCREEN_SIG);
            out.g_screenfade = resolve_sig_runtime(HW_MODULE, hw_bytes, &G_SCREENFADE_SIG);
            if let Ok(pat) = parse_pattern(S_START_DYNAMIC_SOUND_SIG)
                && let Some(off) = scan_bytes(hw_bytes, &pat)
            {
                out.s_start_dynamic_sound = hw_base + off;
            }
            if let Ok(pat) = parse_pattern(R_LOAD_SKYS_SIG)
                && let Some(off) = scan_bytes(hw_bytes, &pat)
            {
                out.r_load_skys = hw_base + off;
                let imm = off + G_LOAD_SKY_OPERAND_OFFSET;
                if imm + 4 <= hw_bytes.len() {
                    let raw = u32::from_le_bytes([
                        hw_bytes[imm],
                        hw_bytes[imm + 1],
                        hw_bytes[imm + 2],
                        hw_bytes[imm + 3],
                    ]) as usize;
                    #[cfg(target_os = "windows")]
                    {
                        out.g_load_sky = normalize_pe_runtime_addr(HW_MODULE, hw_bytes.len(), raw);
                    }
                    #[cfg(not(target_os = "windows"))]
                    {
                        out.g_load_sky = raw;
                    }
                }
            }
            if let Ok(pat) = parse_pattern(NETCHAN_CAN_PACKET_SIG)
                && let Some(off) = scan_bytes(hw_bytes, &pat)
            {
                out.netchan_can_packet = hw_base + off;
            }
            #[cfg(target_os = "linux")]
            {
                out.cls_netchan = resolve_sig_runtime(HW_MODULE, hw_bytes, &CLS_NETCHAN_SIG);
            }
        }

        out
    }
}
