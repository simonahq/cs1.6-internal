use simona_cs16::config::Config;
use simona_cs16::config::storage::{deserialize_into, serialize};
use simona_cs16::core::silent_angles::{AnglePriority, SilentAngles};
use simona_cs16::features::anti_aim;
use simona_cs16::features::auto_wall::scale_damage;
use simona_cs16::features::ragebot::{apply_auto_stop, compute_hitchance, generate_multipoints};
use simona_cs16::features::targeting::TargetBox;
use simona_cs16::sdk::constants;
use simona_cs16::sdk::user_cmd::UserCmd;
use simona_cs16::sdk::vector::Vec3;
use simona_cs16::sdk::weapons::WeaponSlot;

#[test]
fn autowall_damage_scales_by_hitgroup_and_distance() {
    let ak = WeaponSlot::Ak47.ballistics();
    let head = scale_damage(ak.damage, ak.range_modifier, 250.0, 1);
    let chest = scale_damage(ak.damage, ak.range_modifier, 250.0, 2);
    let stomach = scale_damage(ak.damage, ak.range_modifier, 250.0, 3);
    let legs = scale_damage(ak.damage, ak.range_modifier, 250.0, 6);
    let far_head = scale_damage(ak.damage, ak.range_modifier, 2000.0, 1);

    assert!(head > stomach && stomach > chest && chest > legs);
    assert!((head / chest - 4.0).abs() < 0.01);
    assert!((stomach / chest - 1.25).abs() < 0.01);
    assert!((legs / chest - 0.75).abs() < 0.01);
    assert!(far_head < head);
}

#[test]
fn multipoints_generate_center_and_scaled_surface_points() {
    let tb = TargetBox {
        group: 1,
        center: Vec3::new(100.0, 0.0, 50.0),
        mins: Vec3::new(94.0, -6.0, 44.0),
        maxs: Vec3::new(106.0, 6.0, 56.0),
        bone: None,
        local_min: Vec3::default(),
        local_max: Vec3::default(),
    };
    let single = generate_multipoints(tb, false, 70.0);
    assert_eq!(single.len(), 1);
    assert_eq!(single[0].x, 100.0);

    let multi = generate_multipoints(tb, true, 50.0);
    assert_eq!(multi.len(), 7);
    // 50% of half-extent (6.0) = 3.0 units from center.
    assert!((multi[1].z - 53.0).abs() < 0.01);
    assert!((multi[2].z - 47.0).abs() < 0.01);
}

#[test]
fn hitchance_drops_with_spread_and_distance() {
    let eye = Vec3::new(0.0, 0.0, 0.0);
    let tb = TargetBox {
        group: 1,
        center: Vec3::new(300.0, 0.0, 0.0),
        mins: Vec3::new(294.0, -6.0, -6.0),
        maxs: Vec3::new(306.0, 6.0, 6.0),
        bone: None,
        local_min: Vec3::default(),
        local_max: Vec3::default(),
    };
    let aim = Vec3::new(0.0, 0.0, 0.0);
    let perfect = compute_hitchance(eye, tb, aim, 0.0);
    let tight = compute_hitchance(eye, tb, aim, 0.01);
    let wide = compute_hitchance(eye, tb, aim, 0.12);

    assert_eq!(perfect, 100.0);
    assert!(tight > 70.0);
    assert!(wide < tight);
}

#[test]
fn min_damage_override_and_auto_stop_work() {
    let mut cfg = Config::new();
    cfg.rage.global_mut().min_damage.set(35.0);
    cfg.rage.global_mut().min_damage_override_val.set(7.0);
    cfg.rage.global_mut().min_damage_override.value = false;
    assert!((cfg.rage.global().effective_min_damage() - 35.0).abs() < 0.01);
    cfg.rage.global_mut().min_damage_override.value = true;
    assert!((cfg.rage.global().effective_min_damage() - 7.0).abs() < 0.01);

    let mut cmd = UserCmd {
        viewangles: Vec3::new(0.0, 0.0, 0.0),
        forwardmove: 250.0,
        sidemove: -120.0,
        ..UserCmd::default()
    };
    apply_auto_stop(
        &mut cmd,
        constants::FL_ONGROUND,
        Vec3::new(200.0, 100.0, 0.0),
        450.0,
    );
    assert!(cmd.forwardmove < 0.0);
    assert!(cmd.sidemove > 0.0);
}

#[test]
fn antiaim_angles_manuals_and_ragebot_priority() {
    let down_back = anti_aim::compute_angles(0.0, 10.0, 1, 1, false, false, 0.0, 45.0, 12.0, 0, 1.0);
    assert!((down_back.x - 89.0).abs() < 0.01);
    assert!((down_back.y - (-170.0)).abs() < 0.01);

    let man_l = anti_aim::compute_angles(0.0, 10.0, 1, 1, true, false, 0.0, 45.0, 12.0, 0, 1.0);
    assert!((man_l.y - 100.0).abs() < 0.01);
    let man_r = anti_aim::compute_angles(0.0, 10.0, 1, 1, false, true, 0.0, 45.0, 12.0, 0, 1.0);
    assert!((man_r.y - (-80.0)).abs() < 0.01);

    let j0 = anti_aim::compute_angles(0.0, 0.0, 4, 2, false, false, 0.0, 30.0, 12.0, 0, 1.0);
    let j1 = anti_aim::compute_angles(0.0, 0.0, 4, 2, false, false, 0.0, 30.0, 12.0, 1, 1.0);
    assert!((j0.x - 89.0).abs() < 0.01);
    assert!((j1.x - (-89.0)).abs() < 0.01);
    assert!((j0.y - j1.y).abs() > 10.0);

    let mut cmd = UserCmd {
        viewangles: Vec3::new(0.0, 0.0, 0.0),
        forwardmove: 250.0,
        ..UserCmd::default()
    };
    let mut silent = SilentAngles::begin(cmd.viewangles);
    silent.request(AnglePriority::Ragebot, Vec3::new(-4.0, 32.0, 0.0));
    silent.request(AnglePriority::AntiAim, down_back);
    silent.apply(&mut cmd);
    assert!((cmd.viewangles.x - (-4.0)).abs() < 0.01);
    assert!((cmd.viewangles.y - 32.0).abs() < 0.01);
}

#[test]
fn rage_and_antiaim_config_roundtrip() {
    let mut cfg = Config::new();
    cfg.aim.master.value = false;
    cfg.rage.master.value = true;
    cfg.rage.global_mut().enabled.value = true;
    cfg.rage.global_mut().multipoints = false;
    cfg.rage.global_mut().point_scale.set(42.0);
    cfg.rage.global_mut().hitchance.set(78.0);
    cfg.rage.global_mut().min_damage.set(40.0);
    cfg.rage.global_mut().min_damage_override.value = true;
    cfg.rage.global_mut().min_damage_override_val.set(8.0);
    let awp = &mut cfg.rage.profiles[WeaponSlot::Awp.index()];
    awp.override_global = true;
    awp.enabled.value = true;
    awp.min_damage.set(95.0);
    cfg.antiaim.enabled.value = true;
    cfg.antiaim.pitch_mode = 4;
    cfg.antiaim.yaw_mode = 2;
    cfg.antiaim.manual_left.value = true;
    cfg.antiaim.yaw_offset.set(-25.0);
    cfg.antiaim.jitter_range.set(60.0);
    cfg.antiaim.spin_speed.set(22.0);

    let text = serialize(&cfg);
    let mut loaded = Config::new();
    deserialize_into(&text, &mut loaded);

    assert!(!loaded.aim.master.value);
    assert!(loaded.rage.master.value);
    assert!(loaded.rage.global().enabled.value);
    assert!(!loaded.rage.global().multipoints);
    assert!((loaded.rage.global().point_scale.value - 42.0).abs() < 0.1);
    assert!((loaded.rage.global().hitchance.value - 78.0).abs() < 0.1);
    assert!((loaded.rage.global().min_damage.value - 40.0).abs() < 0.1);
    assert!(loaded.rage.global().min_damage_override.value);
    assert!((loaded.rage.global().min_damage_override_val.value - 8.0).abs() < 0.1);
    assert!(
        loaded
            .rage
            .active_profile(Some(WeaponSlot::Awp))
            .override_global
    );
    assert!(
        (loaded
            .rage
            .active_profile(Some(WeaponSlot::Awp))
            .min_damage
            .value
            - 95.0)
            .abs()
            < 0.1
    );
    assert!(loaded.antiaim.enabled.value);
    assert_eq!(loaded.antiaim.pitch_mode, 4);
    assert_eq!(loaded.antiaim.yaw_mode, 2);
    assert!(loaded.antiaim.manual_left.value);
    assert!((loaded.antiaim.yaw_offset.value - (-25.0)).abs() < 0.1);
    assert!((loaded.antiaim.jitter_range.value - 60.0).abs() < 0.1);
    assert!((loaded.antiaim.spin_speed.value - 22.0).abs() < 0.1);
}
