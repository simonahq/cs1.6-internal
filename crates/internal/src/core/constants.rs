//! Single source of truth for GoldSrc gameplay constants and feature tuning values.
//! Engine/CVar-backed values are queried at runtime via `EngineApi` / `EventApi` and
//! used as fallbacks only when the engine value is unavailable.

use crate::core::offsets::ballistics as bal;

pub mod autowall {
    pub const MAX_PENETRATION_STEPS: usize = 4;
    pub const MIN_TRACE_DIST: f32 = 1.0;
    pub const TARGET_REACH_EPS: f32 = 1.5;
    pub const CLEAR_FRACTION: f32 = 0.98;

    /// GoldSrc `FireBullets` material `(pen_power_factor, damage_modifier)` by `CHAR_TEX_*`.
    pub const fn texture_penetration(texture: u8) -> (f32, f32) {
        match texture {
            super::bal::CHAR_TEX_CONCRETE => (0.25, super::bal::DEFAULT_DAMAGE_MODIFIER),
            super::bal::CHAR_TEX_GRATE => (0.50, 0.40),
            super::bal::CHAR_TEX_METAL => (0.15, 0.20),
            super::bal::CHAR_TEX_COMPUTER => (0.40, 0.45),
            super::bal::CHAR_TEX_TILE => (0.65, 0.30),
            super::bal::CHAR_TEX_VENT => (0.50, 0.45),
            super::bal::CHAR_TEX_WOOD => (1.00, 0.60),
            _ => (1.00, super::bal::DEFAULT_DAMAGE_MODIFIER),
        }
    }
}

pub mod backtrack {
    pub const MAX_PLAYERS: usize = 33;
    pub const MAX_RECORDS_PER_PLAYER: usize = 48;
    pub const MAX_WINDOW_SECS: f32 = 0.42;
    pub const MAX_BACKTRACK_MS: f32 = 400.0;
    pub const MAX_BACKTRACK_FOV_DEG: f32 = 8.0;
    pub const DEFAULT_SV_MAXUNLAG: f64 = 0.5;
    pub const DEFAULT_CL_UPDATERATE: f64 = 100.0;
    pub const MIN_CL_UPDATERATE: f64 = 10.0;
    pub const MAX_LATENCY_SECS: f64 = 1.0;
    pub const MAX_INTERP_SECS: f64 = 0.1;
    pub const HISTORY_RECORDS_PER_SCAN: usize = 6;
}

pub mod bomb_timer {
    pub const DEFAULT_C4_DURATION: f32 = 45.0;
    pub const MIN_CVAR_DURATION: f32 = 10.0;
    pub const MAX_CVAR_DURATION: f32 = 90.0;
    pub const POST_DETONATION_GRACE_SECS: f32 = 1.5;
    pub const RESET_WINDOW_SECS: f32 = 5.0;
    pub const BEEP_TIERS: [(f32, f32); 5] = [
        (35.0, 35.0),
        (30.0, 25.0),
        (20.0, 15.0),
        (10.0, 7.5),
        (5.0, 2.5),
    ];
}

pub mod grenade {
    pub const DEFAULT_SV_GRAVITY: f32 = 800.0;
    pub const SIM_STEP_DT: f32 = 0.01;
    pub const MAX_SIM_ITERS: usize = 320;
    pub const GRAVITY_MIN: f32 = 50.0;
    pub const GRAVITY_MAX: f32 = 4000.0;
    pub const HE_GRAVITY_SCALE: f32 = 0.55;
    pub const FLASH_SMOKE_GRAVITY_SCALE: f32 = 0.50;
    pub const BOUNCE_DAMPING: f32 = 0.75;
    pub const HE_BLAST_RADIUS: f32 = 350.0;
    pub const HE_MAX_DAMAGE: f32 = 98.0;
    pub const HE_OBSCURED_DAMAGE_FACTOR: f32 = 0.35;
    pub const GRENADE_FUSE_SECS: f32 = 1.50;
    pub const SMOKE_ROLL_SECS: f32 = 3.0;
    pub const THROW_PITCH_DOWN_SCALE: f32 = 80.0 / 90.0;
    pub const THROW_PITCH_UP_SCALE: f32 = 100.0 / 90.0;
    pub const THROW_SPEED_FACTOR: f32 = 6.0;
    pub const THROW_SPEED_MIN: f32 = 80.0;
    pub const THROW_SPEED_MAX: f32 = 750.0;
    pub const THROW_START_OFFSET: f32 = 16.0;
    pub const SELF_DAMAGE_EYE_OFFSET: f32 = 4.0;
    pub const TRACE_HULL: i32 = 2;
    pub const BLAST_RING_SEGS: usize = 48;
    pub const REST_NORMAL_MIN_Z: f32 = 0.7;
    pub const REST_SPEED_EPS: f32 = 20.0;
    pub const MAX_COLLISIONS: u32 = 30;
    pub const SURFACE_NUDGE: f32 = 0.5;
}

pub mod rage {
    pub const HITCHANCE_SAMPLES: usize = 64;
    pub const GOLDEN_ANGLE: f32 = 2.399_963_2;
    pub const DEFAULT_MAX_SPEED: f32 = 450.0;
    pub const STOP_EPSILON: f32 = 15.0;
    pub const AWP_STOP_LIMIT: f32 = 12.0;
    pub const DEFAULT_STOP_LIMIT: f32 = 45.0;
    pub const LETHAL_BONUS: f32 = 500.0;
    pub const FOV_PENALTY_WEIGHT: f32 = 0.15;
    pub const DEFAULT_TARGET_HP: f32 = 100.0;
    pub const MAX_DORMANT_AIM_AGE_SECS: f32 = 0.75;
    pub const MULTIPOINT_MIN_SCALE: f32 = 10.0;
    pub const MULTIPOINT_MAX_SCALE: f32 = 95.0;
    pub const SCOPE_COOLDOWN_TICKS: u8 = 12;
    pub const MIN_AIM_PITCH: f32 = -89.0;
    pub const MAX_AIM_PITCH: f32 = 89.0;
}

pub mod backtrack_scan {
    pub const MAX_HISTORY_RECORDS: usize = 6;
}

pub mod targeting {
    pub const WALL_CLEAR_FRACTION: f32 = 0.98;
    pub const MIN_STEP_EPS: f32 = 1e-6;
    pub const DET_EPS: f32 = 1e-6;
}

pub mod visibility {
    pub const DEFAULT_VIEWHEIGHT_Z: f32 = 17.0;
    pub const WALL_CLEAR_FRACTION: f32 = 0.98;
    pub const DORMANT_FADE_SECS: f32 = 8.0;
    pub const SOUND_RING_LIFETIME_SECS: f32 = 1.2;
    pub const MAX_SOUND_RINGS: usize = 64;
    pub const MAX_PLAYER_SLOTS: usize = 65;
    pub const PVS_MSG_DELTA: i32 = 10;
    pub const SPECTATOR_MSG_DELTA: i32 = 16;
    pub const DROP_MSG_DELTA: i32 = 20;
    pub const GRENADE_MSG_DELTA: i32 = 6;
    pub const MAX_WORLD_ENTITY_INDEX: i32 = 1024;
    pub const MAX_GRENADE_ENTITY_INDEX: i32 = 512;
    pub const WORLD_ENTITY_START: i32 = 33;
    pub const TELEPORT_DIST_SQ: f32 = 4096.0;
    pub const DEFAULT_HULL_HALF_W: f32 = 16.0;
    pub const DEFAULT_HULL_HALF_Z: f32 = 36.0;
    pub const DUCKING_HULL_Z_BOTTOM: f32 = 18.0;
    pub const DUCKING_HULL_Z_TOP: f32 = 22.0;
    pub const STANDING_HULL_Z: f32 = 36.0;
    pub const MAX_SOUND_ORIGIN_ZERO_EPS: f32 = 1.0;
}

pub mod effects {
    pub const TRACKED_CAP: usize = 512;
    pub const SMOKE_MODEL_PATTERNS: [&[u8]; 2] = [b"gas_puff", b"black_smoke"];
    pub const CLOUD_MAX_EXTENT: f32 = 1000.0;
    pub const CLOUD_MIN_SCALE: f32 = 0.1;
    pub const CLOUD_MAX_SCALE: f32 = 20.0;
}

pub mod screenfade {
    pub const FLASH_CHECK_PERCENT: f32 = 30.0;
    pub const MAX_ALPHA: f32 = 255.0;
}

pub mod movement {
    pub const MOVETYPE_WALK: i32 = 3;
    pub const MAX_GROUND_SPEED: f32 = 450.0;
    pub const STOP_SPEED_EPS: f32 = 15.0;
    pub const SGS_PREDUCK_HEIGHT: f32 = 16.0;
    pub const MAX_TRACE_DIST: f32 = 8192.0;
    pub const IMPACT_DAMAGE_THRESHOLD: f32 = 560.0;
    pub const GRAVITY: f32 = 800.0;
    pub const UNDUCK_EXPAND_Z: f32 = 18.0;
    pub const JUMPBUG_MIN_HEIGHT: f32 = 17.8;
    pub const JUMPBUG_MAX_HEIGHT: f32 = 20.2;
    pub const FALL_VELOCITY_SCALE: f32 = 0.20;
    pub const CARDINAL_IMPULSE: f32 = 126.6;
    pub const DIAGONAL_IMPULSE: f32 = 89.6;
    pub const AIR_ACCEL_DEFAULT: f32 = 10.0;
    pub const WISH_SPEED_DEFAULT: f32 = 250.0;
    pub const FALLBACK_SPEED_MAG: f32 = 400.0;
    pub const AIR_FRAME_MIN: f32 = 0.0005;
    pub const AIR_FRAME_MAX: f32 = 0.05;
    pub const REVERSAL_BONUS_DEG: f32 = 35.0;
    pub const YAW_EPS_DEG: f32 = 0.1;
    pub const YAW_DELTA_EPS_DEG: f32 = 0.05;
}

pub mod esp {
    pub const OUTLINE_RGBA: [f32; 4] = [0.0, 0.0, 0.0, 0.75];
    pub const HEALTH_BG_RGBA: [f32; 4] = [0.05, 0.05, 0.07, 0.75];
}

pub mod rcs {
    pub const GOLDSRC_PUNCH_SCALE: f32 = 2.0;
    pub const PUNCH_EPS: f32 = 1e-4;
}

pub mod trail {
    pub const MAX_POINTS: usize = 256;
    pub const MIN_STEP_UNITS: f32 = 3.0;
    pub const TELEPORT_RESET_UNITS: f32 = 220.0;
}

pub mod bullet_tracers {
    pub const MAX_BEAMS: usize = 32;
    pub const TRACE_DIST: f32 = 8192.0;
    pub const RECENT_ATTACK_SECS: f32 = 0.12;
}

pub mod world_visuals {
    pub const SKY_RELOAD_MIN_INTERVAL_SECS: f32 = 1.5;
}

pub mod netchan {
    pub const MAX_CONSECUTIVE_CHOKES: u32 = 16;
}

pub mod analytics {
    pub const SAMPLE_COUNT: usize = 120;
}

pub mod nospread {
    pub const SEED_MASK: u32 = 0x0FFF_FFFF;
    pub const SEED_BYTE_MASK: u32 = 0xFF;
    pub const RANDOM_MASK: u32 = 0xFFFF;
    pub const RANDOM_DIVISOR: f32 = 65536.0;
    pub const FIXED_POINT_ITERS: usize = 5;
    pub const LCG_MULTIPLIER: u32 = 69069;

    /// GoldSrc `RandomLong` seed table (`engine/pr_cmds.c`).
    pub const SEED_TABLE: [u32; 256] = [
        28985, 27138, 26457, 9451, 17764, 10909, 28790, 8716, 6361, 4853, 17798, 21977, 19643,
        20662, 10834, 20103, 27067, 28634, 18623, 25849, 8576, 26234, 23887, 18228, 32587, 4836,
        3306, 1811, 3035, 24559, 18399, 315, 26766, 907, 24102, 12370, 9674, 2972, 10472, 16492,
        22683, 11529, 27968, 30406, 13213, 2319, 23620, 16823, 10013, 23772, 21567, 1251, 19579,
        20313, 18241, 30130, 8402, 20807, 27354, 7169, 21211, 17293, 5410, 19223, 10255, 22480,
        27388, 9946, 15628, 24389, 17308, 2370, 9530, 31683, 25927, 23567, 11694, 26397, 32602,
        15031, 18255, 17582, 1422, 28835, 23607, 12597, 20602, 10138, 5212, 1252, 10074, 23166,
        19823, 31667, 5902, 24630, 18948, 14330, 14950, 8939, 23540, 21311, 22428, 22391, 3583,
        29004, 30498, 18714, 4278, 2437, 22430, 3439, 28313, 23161, 25396, 13471, 19324, 15287,
        2563, 18901, 13103, 16867, 9714, 14322, 15197, 26889, 19372, 26241, 31925, 14640, 11497,
        8941, 10056, 6451, 28656, 10737, 13874, 17356, 8281, 25937, 1661, 4850, 7448, 12744, 21826,
        5477, 10167, 16705, 26897, 8839, 30947, 27978, 27283, 24685, 32298, 3525, 12398, 28726,
        9475, 10208, 617, 13467, 22287, 2376, 6097, 26312, 2974, 9114, 21787, 28010, 4725, 15387,
        3274, 10762, 31695, 17320, 18324, 12441, 16801, 27376, 22464, 7500, 5666, 18144, 15314,
        31914, 31627, 6495, 5226, 31203, 2331, 4668, 12650, 18275, 351, 7268, 31319, 30119, 7600,
        2905, 13826, 11343, 13053, 15583, 30055, 31093, 5067, 761, 9685, 11070, 21369, 27155, 3663,
        26542, 20169, 12161, 15411, 30401, 7580, 31784, 8985, 29367, 20989, 14203, 29694, 21167,
        10337, 1706, 28578, 887, 3373, 19477, 14382, 675, 7033, 15111, 26138, 12252, 30996, 21409,
        25678, 18555, 13256, 23316, 22407, 16727, 991, 9236, 5373, 29402, 6117, 15241, 27715,
        19291, 19888, 19847,
    ];
}

pub mod sdl {
    pub const SDL_KEYDOWN: u32 = 0x300;
    pub const SDL_KEYUP: u32 = 0x301;
    pub const SDL_TEXTINPUT: u32 = 0x303;
    pub const SDL_MOUSEMOTION: u32 = 0x400;
    pub const SDL_MOUSEBUTTONDOWN: u32 = 0x401;
    pub const SDL_MOUSEBUTTONUP: u32 = 0x402;
    pub const SDL_MOUSEWHEEL: u32 = 0x403;
    pub const SDL_MOUSEWHEEL_FLIPPED: u32 = 1;
    pub const SDL_SCANCODE_DELETE: i32 = 76;
    pub const SDLK_DELETE: i32 = 127;
}
