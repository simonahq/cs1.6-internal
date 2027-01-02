use simona_cs16::config::Config;
use simona_cs16::features::double_duck;
use simona_cs16::sdk::{buttons, constants, user_cmd::UserCmd};

#[test]
fn pulses_duck_on_fresh_ground_tick_and_releases_on_repeat() {
    let mut cfg = Config::new();
    cfg.movement.double_duck.value = true;
    let mut cmd = UserCmd::default();

    double_duck::run(&cfg, &mut cmd, constants::FL_ONGROUND, Some(0.0));
    assert_ne!(cmd.buttons & buttons::IN_DUCK, 0);

    double_duck::run(&cfg, &mut cmd, constants::FL_ONGROUND, Some(0.0));
    assert_eq!(cmd.buttons & buttons::IN_DUCK, 0);
}

#[test]
fn pre_ducks_near_ground_and_clears_high_in_air() {
    let mut cfg = Config::new();
    cfg.movement.double_duck.value = true;
    let mut cmd = UserCmd::default();

    double_duck::run(&cfg, &mut cmd, 0, Some(10.0));
    assert_ne!(cmd.buttons & buttons::IN_DUCK, 0);

    double_duck::run(&cfg, &mut cmd, 0, Some(60.0));
    assert_eq!(cmd.buttons & buttons::IN_DUCK, 0);
}
