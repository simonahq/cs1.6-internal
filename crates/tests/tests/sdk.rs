use std::mem::{offset_of, size_of};

use simona_cs16::core::offsets::studio;
use simona_cs16::sdk::effects::contains_ascii_ci;
use simona_cs16::sdk::engine::{MIN_USER_PTR, is_plausible_entity_ptr};
use simona_cs16::sdk::event_api::PmTrace;
use simona_cs16::sdk::pattern::{parse_pattern, scan_bytes};
use simona_cs16::sdk::studio::{
    angle_quaternion, quaternion_matrix, quaternion_slerp, transform_point,
};
use simona_cs16::sdk::user_cmd::UserCmd;
use simona_cs16::sdk::vector::Vec3;

#[test]
fn usercmd_abi_layout() {
    assert_eq!(size_of::<UserCmd>(), 52);
    assert_eq!(offset_of!(UserCmd, lerp_msec), 0);
    assert_eq!(offset_of!(UserCmd, msec), 2);
    assert_eq!(offset_of!(UserCmd, viewangles), 4);
    assert_eq!(offset_of!(UserCmd, forwardmove), 16);
    assert_eq!(offset_of!(UserCmd, sidemove), 20);
    assert_eq!(offset_of!(UserCmd, upmove), 24);
    assert_eq!(offset_of!(UserCmd, buttons), 30);
    assert_eq!(offset_of!(UserCmd, impact_index), 36);
    assert_eq!(offset_of!(UserCmd, impact_position), 40);
}

#[test]
fn pmtrace_abi_layout() {
    assert_eq!(size_of::<PmTrace>(), 0x44);
    assert_eq!(offset_of!(PmTrace, fraction), 0x10);
    assert_eq!(offset_of!(PmTrace, ent), 0x30);
    assert_eq!(offset_of!(PmTrace, hitgroup), 0x40);
}

#[test]
fn parses_valid_signature_and_scans() {
    let pat = parse_pattern("55 8B ? 83 E4").expect("valid signature");
    let hay = [0x90, 0x55, 0x8B, 0xEC, 0x83, 0xE4, 0xF8];
    assert_eq!(scan_bytes(&hay, &pat), Some(1));
}

#[test]
fn rejects_invalid_tokens() {
    assert!(parse_pattern("55 ZZ 8B").is_err());
    assert!(parse_pattern("0x55 8B").is_err());
    assert!(parse_pattern("5").is_err());
}

#[test]
fn model_name_matching_is_case_insensitive() {
    assert!(contains_ascii_ci(b"sprites/gas_puff_01.spr", b"gas_puff"));
    assert!(contains_ascii_ci(
        b"sprites/BLACK_SMOKE1.spr",
        b"black_smoke"
    ));
    assert!(!contains_ascii_ci(
        b"sprites/pistol_smoke1.spr",
        b"gas_puff"
    ));
}

#[test]
fn rejects_uninitialised_entity_pointers() {
    assert!(!is_plausible_entity_ptr(std::ptr::null()));
    assert!(!is_plausible_entity_ptr(0xbb8 as *const u8));
    assert!(is_plausible_entity_ptr(MIN_USER_PTR as *const u8));
}

#[cfg(target_arch = "x86")]
#[test]
fn hud_player_info_matches_engine_abi() {
    use simona_cs16::sdk::engine::HudPlayerInfo;
    assert_eq!(size_of::<HudPlayerInfo>(), 28);
    assert_eq!(offset_of!(HudPlayerInfo, name), 0);
    assert_eq!(offset_of!(HudPlayerInfo, model), 12);
    assert_eq!(offset_of!(HudPlayerInfo, topcolor), 16);
    assert_eq!(offset_of!(HudPlayerInfo, bottomcolor), 18);
    assert_eq!(offset_of!(HudPlayerInfo, m_n_steam_id), 20);
}

#[test]
fn studio_abi_sizes_match_goldsrc() {
    assert_eq!(size_of::<studio::SeqGroupLayout>(), 104);
    assert_eq!(studio::HDR_SIZE, 244);
    assert_eq!(studio::BONE_SIZE, 112);
    assert_eq!(studio::HITBOX_SIZE, 32);
    assert_eq!(studio::SEQ_SIZE, 176);
    assert_eq!(studio::BONECONTROLLER_SIZE, 24);
    assert_eq!(studio::SEQGROUP_SIZE, 104);
    assert_eq!(studio::ANIM_SIZE, 12);
    assert_eq!(offset_of!(studio::HitboxLayout, bbmax), 20);
    assert_eq!(offset_of!(studio::SequenceLayout, numblends), 120);
    assert_eq!(offset_of!(studio::BoneLayout, scale), 88);
    assert_eq!(offset_of!(studio::HeaderLayout, length), 72);
}

#[test]
fn quaternion_round_trip_identity_and_translation() {
    let q = angle_quaternion([0.0, 0.0, 0.0]);
    assert!((q[3] - 1.0).abs() < 1e-6);
    let mut m = [[0.0; 4]; 3];
    quaternion_matrix(&q, &mut m);
    assert!((m[0][0] - 1.0).abs() < 1e-6);
    assert!((m[1][1] - 1.0).abs() < 1e-6);
    assert!((m[2][2] - 1.0).abs() < 1e-6);
    let mut object = m;
    object[0][3] = 10.0;
    object[1][3] = 20.0;
    object[2][3] = 30.0;
    let p = transform_point(Vec3::new(1.0, 2.0, 3.0), &object);
    assert_eq!(p, Vec3::new(11.0, 22.0, 33.0));
}

#[test]
fn slerp_endpoints() {
    let a = angle_quaternion([0.3, 0.2, 0.1]);
    let b = angle_quaternion([-0.4, 0.5, 0.7]);
    let q0 = quaternion_slerp(a, b, 0.0);
    for i in 0..4 {
        assert!((q0[i] - a[i]).abs() < 1e-4);
    }
    let q1 = quaternion_slerp(a, b, 1.0);
    let dot: f32 = (0..4).map(|i| q1[i] * b[i]).sum();
    assert!(dot.abs() > 0.999);
}

#[cfg(target_pointer_width = "32")]
#[test]
fn solves_synthetic_single_bone_hitbox() {
    use simona_cs16::core::offsets::{cl_entity, model};
    use simona_cs16::sdk::studio::{studio_header_for_entity, world_hitboxes};

    let mut data = vec![0u8; 1024];
    let base = data.as_mut_ptr();
    unsafe {
        let w_i32 = |p: *mut u8, off: usize, v: i32| p.add(off).cast::<i32>().write_unaligned(v);
        let w_u16 = |p: *mut u8, off: usize, v: u16| p.add(off).cast::<u16>().write_unaligned(v);
        w_i32(base, studio::HDR_ID, model::IDST);
        w_i32(base, studio::HDR_VERSION, 10);
        w_i32(base, studio::HDR_LENGTH, 1024);
        w_i32(base, studio::HDR_NUMBONES, 1);
        w_i32(base, studio::HDR_BONEINDEX, 244);
        w_i32(base, studio::HDR_NUMSEQ, 1);
        w_i32(base, studio::HDR_SEQINDEX, 356);
        w_i32(base, studio::HDR_NUMHITBOXES, 1);
        w_i32(base, studio::HDR_HITBOXINDEX, 532);
        w_i32(base, 356 + studio::SEQ_NUMFRAMES, 1);
        w_i32(base, 356 + studio::SEQ_NUMBLENDS, 1);
        w_i32(base, 356 + studio::SEQ_ANIMINDEX, 564);
        w_i32(base, 532, 0);
        w_i32(base, 532 + 4, 1);
        for j in 0..3 {
            base.add(532 + studio::HITBOX_BBMIN + j * 4)
                .cast::<f32>()
                .write_unaligned(-1.0);
            base.add(532 + studio::HITBOX_BBMAX + j * 4)
                .cast::<f32>()
                .write_unaligned(1.0);
        }
        w_i32(base, 244 + studio::BONE_PARENT, -1);
        for j in 0..6 {
            w_i32(base, 244 + studio::BONE_CONTROLLER + j * 4, -1);
            base.add(244 + studio::BONE_SCALE + j * 4)
                .cast::<f32>()
                .write_unaligned(1.0);
        }
        for j in 0..6 {
            w_u16(base, 564 + j * 2, 0);
        }
    }

    let mut ent = vec![0u8; cl_entity::SIZE];
    let mut model = vec![0u8; model::SIZE];
    let ep = ent.as_mut_ptr();
    let mp = model.as_mut_ptr();
    unsafe {
        ep.add(cl_entity::MODEL)
            .cast::<u32>()
            .write_unaligned(mp as u32);
        mp.add(model::TYPE)
            .cast::<i32>()
            .write_unaligned(model::MOD_STUDIO);
        mp.add(model::CACHE_DATA)
            .cast::<u32>()
            .write_unaligned(base as u32);
        ep.add(cl_entity::ORIGIN).cast::<f32>().write_unaligned(100.0);
        ep.add(cl_entity::ORIGIN + 8)
            .cast::<f32>()
            .write_unaligned(50.0);
    }

    assert!(studio_header_for_entity(ep).is_some());
    let hbs = world_hitboxes(ep, std::ptr::null(), 1.0);
    assert_eq!(hbs.len(), 1);
    let hb = hbs[0];
    assert!((hb.center.x - 100.0).abs() < 0.01);
    assert!((hb.center.y - 0.0).abs() < 0.01);
    assert!((hb.center.z - 50.0).abs() < 0.01);
    assert_eq!(hb.group, 1);
}

#[test]
fn flash_percentage_uses_fade_end_and_speed() {
    let fade = simona_cs16::sdk::engine::ScreenFade {
        fade_speed: 200.0,
        fade_end: 10.0,
        fade_reset: 0.0,
        fader: 255,
        fadeg: 255,
        fadeb: 255,
        fadealpha: 255,
        ..Default::default()
    };
    assert!(
        (simona_cs16::sdk::screenfade::flash_percentage_from_fade(fade, 9.5) - 39.22).abs() < 0.1
    );
    assert!(
        (simona_cs16::sdk::screenfade::flash_percentage_from_fade(fade, 9.0) - 78.43).abs() < 0.1
    );
    assert_eq!(
        simona_cs16::sdk::screenfade::flash_percentage_from_fade(fade, 10.5),
        0.0
    );

    let colored = simona_cs16::sdk::engine::ScreenFade { fader: 0, ..fade };
    assert_eq!(
        simona_cs16::sdk::screenfade::flash_percentage_from_fade(colored, 9.5),
        0.0
    );
}
