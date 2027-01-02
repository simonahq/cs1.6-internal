use simona_cs16::config::config::RcsConfig;
use simona_cs16::features::recoil_control::{self, compensate_punch};
use simona_cs16::sdk::vector::Vec3;
use simona_cs16::sdk::weapons::WeaponSlot;
use simona_cs16::sdk::{buttons, user_cmd::UserCmd};

#[test]
fn compensates_punch_delta_by_goldsrc_2x_scale() {
    let cur = Vec3::new(10.0, 20.0, 0.0);
    let prev = Vec3::new(-1.0, 0.5, 0.0);
    let punch = Vec3::new(-2.0, 1.0, 0.0);
    // dp = (-1.0, 0.5), 2x * 100% => subtract (-2.0, 1.0) => (12.0, 19.0)
    let next = compensate_punch(cur, punch, prev, 100.0, 100.0);
    assert!((next.x - 12.0).abs() < 0.01);
    assert!((next.y - 19.0).abs() < 0.01);
}

#[test]
fn semi_auto_release_returns_crosshair_instead_of_dragging_down() {
    let mut cfg = RcsConfig::default();
    cfg.enabled.value = true;
    cfg.standalone = true;
    cfg.pitch.set(100.0);
    cfg.yaw.set(100.0);

    let mut cmd = UserCmd {
        viewangles: Vec3::new(0.0, 90.0, 0.0),
        buttons: buttons::IN_ATTACK,
        ..Default::default()
    };

    // Shot 1 (Deagle kick): punch = -3.0 -> pulls down to +6.0.
    recoil_control::run(&cfg, &mut cmd, Vec3::new(-3.0, 0.0, 0.0), None);
    assert!((cmd.viewangles.x - 6.0).abs() < 0.01);

    // Release attack (or Auto Pistol off-tick): punch decays -3.0 -> -1.5 -> 0.0.
    // Must decay back toward 0.0 instead of resetting prev_punch.
    cmd.buttons = 0;
    recoil_control::run(&cfg, &mut cmd, Vec3::new(-1.5, 0.0, 0.0), None);
    assert!((cmd.viewangles.x - 3.0).abs() < 0.01);

    recoil_control::run(&cfg, &mut cmd, Vec3::new(0.0, 0.0, 0.0), None);
    assert!(cmd.viewangles.x.abs() < 0.01);
}

#[test]
fn parses_weapon_viewmodel_names() {
    assert_eq!(
        WeaponSlot::from_viewmodel("models/v_ak47.mdl"),
        Some(WeaponSlot::Ak47)
    );
    assert_eq!(
        WeaponSlot::from_viewmodel("models/v_m4a1.mdl"),
        Some(WeaponSlot::M4a1)
    );
    assert_eq!(
        WeaponSlot::from_viewmodel("models/v_awp.mdl"),
        Some(WeaponSlot::Awp)
    );
    assert_eq!(WeaponSlot::from_viewmodel("models/v_knife.mdl"), None);
}
