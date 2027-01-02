use simona_cs16::config::Config;
use simona_cs16::features::bunny_hop;
use simona_cs16::sdk::{buttons, constants, user_cmd::UserCmd};

#[test]
fn clears_jump_when_airborne_and_enabled() {
    let mut cfg = Config::new();
    cfg.movement.bhop.value = true;
    let mut cmd = UserCmd {
        buttons: buttons::IN_JUMP | buttons::IN_FORWARD,
        ..Default::default()
    };

    bunny_hop::run(&cfg, &mut cmd, 0);
    assert_eq!(cmd.buttons & buttons::IN_JUMP, 0);
    assert_ne!(cmd.buttons & buttons::IN_FORWARD, 0);
}

#[test]
fn keeps_jump_when_on_ground() {
    let mut cfg = Config::new();
    cfg.movement.bhop.value = true;
    let mut cmd = UserCmd {
        buttons: buttons::IN_JUMP,
        ..Default::default()
    };

    bunny_hop::run(&cfg, &mut cmd, constants::FL_ONGROUND);
    assert_ne!(cmd.buttons & buttons::IN_JUMP, 0);
}

#[test]
fn noop_when_disabled() {
    let cfg = Config::new();
    let mut cmd = UserCmd {
        buttons: buttons::IN_JUMP,
        ..Default::default()
    };

    bunny_hop::run(&cfg, &mut cmd, 0);
    assert_ne!(cmd.buttons & buttons::IN_JUMP, 0);
}
