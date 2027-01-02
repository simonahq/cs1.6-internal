use simona_cs16::features::backtrack::{BacktrackRecord, select_best_lerp_msec};
use simona_cs16::features::{auto_pistol, fake_lag, no_recoil, no_spread};
use simona_cs16::sdk::{buttons, user_cmd::UserCmd, vector::Vec3, weapons::WeaponSlot};

#[test]
fn norecoil_subtracts_2x_punchangle() {
    let next = no_recoil::compensate_cmd_angles(Vec3::new(10.0, 20.0, 0.0), Vec3::new(-2.0, 1.0, 0.0));
    assert!((next.x - 14.0).abs() < 0.01);
    assert!((next.y - 18.0).abs() < 0.01);
}

#[test]
fn nospread_random_is_deterministic_and_bounded() {
    let a = no_spread::shared_random_float(12345, -0.5, 0.5);
    let b = no_spread::shared_random_float(12345, -0.5, 0.5);
    assert_eq!(a, b);
    assert!((-0.5..=0.5).contains(&a));

    let spread = 0.08;
    for in_angles in [
        Vec3::new(0.0, 90.0, 0.0),
        Vec3::new(-45.0, 135.0, 0.0),
        Vec3::new(60.0, -120.0, 0.0),
    ] {
        let out = no_spread::compensate_spread(12345, spread, in_angles);
        let sx = (no_spread::shared_random_float(12346, -0.5, 0.5)
            + no_spread::shared_random_float(12347, -0.5, 0.5))
            * spread;
        let sy = (no_spread::shared_random_float(12348, -0.5, 0.5)
            + no_spread::shared_random_float(12349, -0.5, 0.5))
            * spread;
        let (sp, cp) = out.x.to_radians().sin_cos();
        let (syaw, cyaw) = out.y.to_radians().sin_cos();
        let fwd = Vec3::new(cp * cyaw, cp * syaw, -sp);
        let right = Vec3::new(syaw, -cyaw, 0.0);
        let up = Vec3::new(sp * cyaw, sp * syaw, cp);
        let dir = fwd.add(right.scale(sx)).add(up.scale(sy));
        let got_pitch = -dir.z.atan2(dir.x.hypot(dir.y)).to_degrees();
        let got_yaw = dir.y.atan2(dir.x).to_degrees();
        assert!((got_pitch - in_angles.x).abs() < 0.02);
        let dyaw = ((got_yaw - in_angles.y + 180.0).rem_euclid(360.0)) - 180.0;
        assert!(dyaw.abs() < 0.02);
    }
}

#[test]
fn fix_move_preserves_world_velocity_vector() {
    // GoldSrc basis: forward = (cos yaw, sin yaw), right = (sin yaw, -cos yaw).
    let world_vel = |yaw_deg: f32, fwd: f32, side: f32| -> (f32, f32) {
        let r = yaw_deg.to_radians();
        let (s, c) = r.sin_cos();
        (fwd * c + side * s, fwd * s - side * c)
    };

    for (old_yaw, new_yaw) in [(0.0, 90.0), (0.0, 180.0), (35.0, -145.0), (-70.0, 110.0)] {
        let mut cmd = UserCmd {
            forwardmove: 250.0,
            sidemove: -120.0,
            ..Default::default()
        };
        let want = world_vel(old_yaw, cmd.forwardmove, cmd.sidemove);
        no_spread::fix_move(&mut cmd, old_yaw, new_yaw);
        let got = world_vel(new_yaw, cmd.forwardmove, cmd.sidemove);
        assert!((got.0 - want.0).abs() < 0.2, "x mismatch: {got:?} vs {want:?}");
        assert!((got.1 - want.1).abs() < 0.2, "y mismatch: {got:?} vs {want:?}");
    }
}

#[test]
fn fakelag_chokes_up_to_limit_and_flushes_on_shot() {
    let mut choked = 0u32;
    let mut jitter = false;
    assert!(fake_lag::decide_choke(true, 0, 2, false, 200.0, 0.01, &mut choked, &mut jitter));
    assert!(fake_lag::decide_choke(true, 0, 2, false, 200.0, 0.01, &mut choked, &mut jitter));
    assert!(!fake_lag::decide_choke(true, 0, 2, false, 200.0, 0.01, &mut choked, &mut jitter));

    // Firing tick must immediately flush even mid-choke.
    assert!(fake_lag::decide_choke(true, 0, 6, false, 200.0, 0.01, &mut choked, &mut jitter));
    assert!(!fake_lag::decide_choke(true, 0, 6, true, 200.0, 0.01, &mut choked, &mut jitter));
    assert_eq!(choked, 0);
}

#[test]
fn backtrack_selects_aligned_historical_record_lerp_msec() {
    let eye = Vec3::new(0.0, 0.0, 0.0);
    let aim_dir = Vec3::new(1.0, 0.0, 0.0);
    let records = [
        BacktrackRecord {
            time: 10.00,
            origin: Vec3::new(200.0, 60.0, 0.0),
            mins: Vec3::new(184.0, 44.0, -36.0),
            maxs: Vec3::new(216.0, 76.0, 36.0),
            points: vec![Vec3::new(200.0, 60.0, 0.0)],
        },
        BacktrackRecord {
            time: 9.65, // 350 ms old, chest aligned
            origin: Vec3::new(200.0, 0.0, 0.0),
            mins: Vec3::new(184.0, -16.0, -36.0),
            maxs: Vec3::new(216.0, 16.0, 36.0),
            points: vec![Vec3::new(200.0, 20.0, 24.0), Vec3::new(200.0, 1.0, 0.0)],
        },
    ];
    let lerp = select_best_lerp_msec(&records, eye, aim_dir, 10.0, 400.0);
    assert_eq!(lerp, Some(350));

    // Too old for 200 ms window -> None.
    assert_eq!(select_best_lerp_msec(&records, eye, aim_dir, 10.0, 200.0), None);
}

#[test]
fn backtrack_goldsrc_lag_comp_accounts_for_latency_unlagpush_and_caps() {
    use simona_cs16::features::backtrack::{LagCompParams, lerp_msec_for_record_time};

    let params = LagCompParams {
        latency: 0.050,     // 50 ms ping
        sv_unlag: true,
        cl_lw: true,
        cl_lc: true,
        sv_maxunlag: 0.50,
        sv_unlagpush: 0.010, // +10 ms push
        cl_updaterate: 100.0, // min interp = 10 ms
    };
    // Target time = now - 0.050 - interptime + 0.010 = now - 0.040 - interptime.
    // For record 100 ms old (9.90 at now=10.0): interptime = 0.100 - 0.040 = 0.060 (60 ms).
    assert_eq!(lerp_msec_for_record_time(10.0, 9.90, &params, 200.0), Some(60));

    // Record 180 ms old (9.82) -> interptime = 0.140 > 0.100 server ceiling -> None.
    assert_eq!(lerp_msec_for_record_time(10.0, 9.82, &params, 200.0), None);

    // Record 45 ms old (9.955) -> interptime = 0.005 < 10 ms update_interval floor -> None.
    assert_eq!(lerp_msec_for_record_time(10.0, 9.955, &params, 200.0), None);

    // Disabled sv_unlag -> None.
    let disabled = LagCompParams {
        sv_unlag: false,
        ..params
    };
    assert_eq!(lerp_msec_for_record_time(10.0, 9.90, &disabled, 200.0), None);
}

#[test]
fn autopistol_alternates_attack_and_recognizes_pistols() {
    assert!(auto_pistol::is_pistol(WeaponSlot::Deagle));
    assert!(auto_pistol::is_pistol(WeaponSlot::Usp));
    assert!(!auto_pistol::is_pistol(WeaponSlot::Ak47));

    let mut cmd = UserCmd {
        buttons: buttons::IN_ATTACK,
        ..Default::default()
    };
    let held1 = auto_pistol::apply_step(&mut cmd, false);
    assert!(held1);
    assert_ne!(cmd.buttons & buttons::IN_ATTACK, 0);

    let held2 = auto_pistol::apply_step(&mut cmd, held1);
    assert!(!held2);
    assert_eq!(cmd.buttons & buttons::IN_ATTACK, 0);
}
