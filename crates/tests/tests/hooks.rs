use simona_cs16::config::Config;
use simona_cs16::hooks::create_move::{on_create_move, on_create_move_state};
use simona_cs16::sdk::player_move::PlayerMoveState;
use simona_cs16::sdk::{buttons, constants, user_cmd::UserCmd};

#[test]
fn dispatches_bhop_when_enabled() {
    let mut cfg = Config::new();
    cfg.menu_open = false;
    cfg.movement.bhop.value = true;
    let mut cmd = UserCmd {
        buttons: buttons::IN_JUMP,
        ..Default::default()
    };

    on_create_move(&cfg, &mut cmd, 0, 0, 0, 0);
    assert_eq!(cmd.buttons & buttons::IN_JUMP, 0);

    cmd.buttons = buttons::IN_JUMP;
    on_create_move(&cfg, &mut cmd, constants::FL_ONGROUND, 0, 0, 0);
    assert_ne!(cmd.buttons & buttons::IN_JUMP, 0);
}

#[test]
fn disables_features_when_spectating_or_dead() {
    let mut cfg = Config::new();
    cfg.menu_open = false;
    cfg.movement.bhop.value = true;
    cfg.movement.double_duck.value = true;
    let mut cmd = UserCmd {
        buttons: buttons::IN_JUMP,
        ..Default::default()
    };

    on_create_move_state(
        &cfg,
        1.0 / 100.0,
        &mut cmd,
        PlayerMoveState {
            flags: 0,
            spectator: true,
            ..Default::default()
        },
        0,
        0,
        0,
    );
    assert_ne!(cmd.buttons & buttons::IN_JUMP, 0);
    assert_eq!(cmd.buttons & buttons::IN_DUCK, 0);
}

#[test]
fn blocks_attack_buttons_when_menu_open() {
    let mut cfg = Config::new();
    cfg.menu_open = true;
    let mut cmd = UserCmd {
        buttons: buttons::IN_ATTACK | buttons::IN_ATTACK2 | buttons::IN_FORWARD,
        ..Default::default()
    };

    on_create_move(&cfg, &mut cmd, constants::FL_ONGROUND, 0, 0, 0);
    assert_eq!(cmd.buttons & (buttons::IN_ATTACK | buttons::IN_ATTACK2), 0);
    assert_ne!(cmd.buttons & buttons::IN_FORWARD, 0);
}
