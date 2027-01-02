use simona_cs16::features::{air_strafer, fast_run, jump_bug};
use simona_cs16::sdk::vector::Vec3;
use simona_cs16::sdk::{buttons, user_cmd::UserCmd};

#[test]
fn fastrun_alternates_lateral_impulse() {
    let mut cmd = UserCmd {
        buttons: buttons::IN_FORWARD,
        ..Default::default()
    };
    fast_run::apply_step(&mut cmd, true);
    assert!(cmd.sidemove > 100.0);

    cmd.sidemove = 0.0;
    fast_run::apply_step(&mut cmd, false);
    assert!(cmd.sidemove < -100.0);
}

#[test]
fn airstrafer_steers_omnidirectionally_with_wasd_and_yaw_delta() {
    let vel = Vec3::new(300.0, 0.0, 0.0);

    let frame = 0.01;
    let air_accel = 10.0;
    let wish_speed = 250.0;

    // Turning left (positive yaw delta) while flying forward -> strafe left (-sidemove).
    let mut cmd = UserCmd::default();
    air_strafer::compute_strafe(&mut cmd, vel, 1.5, frame, air_accel, wish_speed);
    assert!(cmd.sidemove < -100.0);

    // Holding A (IN_MOVELEFT) steers left regardless of mouse yaw delta.
    let mut cmd_left = UserCmd {
        buttons: buttons::IN_MOVELEFT,
        ..Default::default()
    };
    air_strafer::compute_strafe(&mut cmd_left, vel, 0.0, frame, air_accel, wish_speed);
    assert!(cmd_left.sidemove < -100.0);

    // Holding D (IN_MOVERIGHT) steers right (+sidemove).
    let mut cmd_right = UserCmd {
        buttons: buttons::IN_MOVERIGHT,
        ..Default::default()
    };
    air_strafer::compute_strafe(&mut cmd_right, vel, 0.0, frame, air_accel, wish_speed);
    assert!(cmd_right.sidemove > 100.0);
}

#[test]
fn jumpbug_ducks_high_and_unducks_in_exact_window() {
    let mut cmd = UserCmd::default();
    // Safe hop -> untouched.
    jump_bug::apply_jumpbug(&mut cmd, 100.0, 40.0, 0.01, false);
    assert_eq!(cmd.buttons, 0);

    // High damaging fall -> holds IN_DUCK.
    jump_bug::apply_jumpbug(&mut cmd, 550.0, 120.0, 0.01, false);
    assert_ne!(cmd.buttons & buttons::IN_DUCK, 0);
    assert_eq!(cmd.buttons & buttons::IN_JUMP, 0);

    // Ducked inside the exact [18..20] unduck window -> releases IN_DUCK + presses IN_JUMP.
    jump_bug::apply_jumpbug(&mut cmd, 600.0, 19.2, 0.01, true);
    assert_eq!(cmd.buttons & buttons::IN_DUCK, 0);
    assert_ne!(cmd.buttons & buttons::IN_JUMP, 0);
}
