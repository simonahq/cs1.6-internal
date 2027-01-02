use simona_cs16::config::Config;
use simona_cs16::sdk::cl_entity::{
    DropKind, classify_drop_model, collect_sound_rings, record_sound_ring,
};
use simona_cs16::sdk::vector::Vec3;

#[test]
fn classifies_world_drop_models() {
    assert_eq!(
        classify_drop_model("models/w_ak47.mdl"),
        Some((DropKind::Weapon, "AK-47"))
    );
    assert_eq!(
        classify_drop_model("models/w_awp.mdl"),
        Some((DropKind::Weapon, "AWP"))
    );
    assert_eq!(
        classify_drop_model("models/w_hegrenade.mdl"),
        Some((DropKind::Grenade, "HE"))
    );
    assert_eq!(
        classify_drop_model("models/w_flashbang.mdl"),
        Some((DropKind::Grenade, "Flash"))
    );
    assert_eq!(
        classify_drop_model("models/w_smokegrenade.mdl"),
        Some((DropKind::Grenade, "Smoke"))
    );
    assert_eq!(
        classify_drop_model("models/w_c4.mdl"),
        Some((DropKind::Bomb, "C4"))
    );
    assert_eq!(
        classify_drop_model("models/w_backpack.mdl"),
        Some((DropKind::Bomb, "C4"))
    );
    assert_eq!(
        classify_drop_model("models/w_thighpack.mdl"),
        Some((DropKind::DefuseKit, "Defuse Kit"))
    );
    assert_eq!(
        classify_drop_model("models/w_kevlar.mdl"),
        Some((DropKind::Item, "Kevlar"))
    );
    assert_eq!(classify_drop_model("models/player/arctic/arctic.mdl"), None);
    assert_eq!(classify_drop_model("models/v_ak47.mdl"), None);
}

#[test]
fn esp_defaults_include_dormant_and_drops() {
    let cfg = Config::new();
    assert!(cfg.esp.enemy.dormant);
    assert!(cfg.esp.teammate.dormant);
    assert!(!cfg.esp.drops.enabled.value);
    assert!(cfg.esp.drops.weapons);
    assert!(cfg.esp.drops.grenades);
    assert!(cfg.esp.drops.bomb);
    assert!(cfg.esp.drops.defuse_kit);
    assert!(!cfg.esp.enemy.sound_rings);
    assert!(!cfg.esp.teammate.sound_rings);
}

#[test]
fn sound_rings_progress_and_expire() {
    let origin = Vec3::new(100.0, 200.0, 36.0);
    record_sound_ring(origin, false, 10.0);

    let mid = collect_sound_rings(10.6);
    assert_eq!(mid.len(), 1);
    assert_eq!(mid[0].0, origin);
    assert!(!mid[0].1);
    assert!((mid[0].2 - 0.5).abs() < 0.01);

    let expired = collect_sound_rings(12.0);
    assert!(expired.is_empty());

    // Clock reset on map change must drop stale rings safely without panicking.
    record_sound_ring(origin, true, 50.0);
    let reset = collect_sound_rings(1.0);
    assert!(reset.is_empty());
}

#[test]
fn he_self_damage_scales_with_distance_and_cover() {
    use simona_cs16::features::grenade_prediction::estimate_he_self_damage;
    let p = Vec3::new(0.0, 0.0, 0.0);
    assert_eq!(estimate_he_self_damage(p, Vec3::new(400.0, 0.0, 0.0), true), 0);
    let open = estimate_he_self_damage(p, Vec3::new(100.0, 0.0, 0.0), true);
    let covered = estimate_he_self_damage(p, Vec3::new(100.0, 0.0, 0.0), false);
    assert!(open > 60 && open < 98);
    assert!(covered > 0 && covered < open);
}

#[test]
fn classifies_player_weapon_models_and_icons() {
    use simona_cs16::features::esp_icons::{EspIconKind, icon_for_label};
    use simona_cs16::sdk::cl_entity::classify_weapon_model;

    assert_eq!(classify_weapon_model("models/p_ak47.mdl"), Some("AK-47"));
    assert_eq!(classify_weapon_model("models/p_awp.mdl"), Some("AWP"));
    assert_eq!(classify_weapon_model("models/p_deagle.mdl"), Some("DEAGLE"));
    assert_eq!(classify_weapon_model("models/p_knife.mdl"), Some("KNIFE"));
    assert_eq!(classify_weapon_model("models/p_c4.mdl"), Some("C4"));
    assert_eq!(classify_weapon_model("models/p_mp5.mdl"), Some("MP5"));
    assert_eq!(classify_weapon_model("models/p_unknown.mdl"), None);

    assert_eq!(icon_for_label("AK-47", None), EspIconKind::Rifle);
    assert_eq!(icon_for_label("AWP", None), EspIconKind::Sniper);
    assert_eq!(icon_for_label("MP5", None), EspIconKind::Smg);
    assert_eq!(icon_for_label("M3", None), EspIconKind::Shotgun);
    assert_eq!(icon_for_label("DEAGLE", None), EspIconKind::Pistol);
    assert_eq!(icon_for_label("KNIFE", None), EspIconKind::Knife);
    assert_eq!(icon_for_label("C4", Some(DropKind::Bomb)), EspIconKind::Bomb);
    assert_eq!(
        icon_for_label("Defuse Kit", Some(DropKind::DefuseKit)),
        EspIconKind::DefuseKit
    );
    assert_eq!(
        icon_for_label("HE", Some(DropKind::Grenade)),
        EspIconKind::Grenade
    );
}

#[test]
fn bomb_timer_tracks_plant_beeps_and_defuse() {
    use simona_cs16::features::bomb_timer;

    bomb_timer::reset();
    assert_eq!(bomb_timer::poll(10.0), None);

    // Plant with no cvar defaults to 45s; duplicate radio/plant sound within 5s does not jitter.
    bomb_timer::on_sound("weapons/c4_plant.wav", 10.0, None);
    bomb_timer::on_sound("radio/bombpl.wav", 10.6, None);
    let (rem, dur) = bomb_timer::poll(22.0).expect("persists across entire round without PVS/beeps");
    assert!((dur - 45.0).abs() < 0.01);
    assert!((rem - 33.0).abs() < 0.01);

    // Auto-calibrates to 35s server when c4_beep2 (<= 30s remaining) fires 5s after plant.
    bomb_timer::reset();
    bomb_timer::on_sound("weapons/c4_plant.wav", 10.0, None);
    bomb_timer::on_sound("weapons/c4_beep2.wav", 15.0, None);
    let (rem, dur) = bomb_timer::poll(15.5).expect("active after beep2 calibration");
    assert!((dur - 35.0).abs() < 0.01);
    assert!((rem - 29.5).abs() < 0.01);

    // Defuse / round-end clears immediately.
    bomb_timer::on_sound("radio/bombdef.wav", 18.0, None);
    assert_eq!(bomb_timer::poll(18.1), None);

    // Map-change timestamp rewind clears an active timer.
    bomb_timer::on_sound("weapons/c4_plant.wav", 50.0, Some(45.0));
    assert!(bomb_timer::poll(51.0).is_some());
    assert_eq!(bomb_timer::poll(1.0), None);
}
