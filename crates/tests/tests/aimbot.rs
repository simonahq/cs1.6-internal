use simona_cs16::core::silent_angles::{AnglePriority, SilentAngles};
use simona_cs16::features::aimbot::{
    angles_to_point, forward_from_angles, segment_hits_sphere, smooth_viewangles, wrap_angle,
};
use simona_cs16::features::targeting::ray_hits_aabb;
use simona_cs16::sdk::user_cmd::UserCmd;
use simona_cs16::sdk::vector::Vec3;

#[test]
fn angles_and_direction_round_trip() {
    let eye = Vec3::new(10.0, -20.0, 30.0);
    for (pitch, yaw) in [(0.0, 0.0), (15.0, -30.0), (-40.0, 135.0)] {
        let forward = forward_from_angles(Vec3::new(pitch, yaw, 0.0));
        let target = eye.add(forward.scale(100.0));
        let result = angles_to_point(eye, target);
        assert!((wrap_angle(result.x - pitch)).abs() < 0.01);
        assert!((wrap_angle(result.y - yaw)).abs() < 0.01);
    }
}

#[test]
fn smoothing_moves_towards_target_and_wraps_yaw() {
    let current = Vec3::new(0.0, 170.0, 0.0);
    let target = Vec3::new(10.0, -170.0, 0.0);
    let next = smooth_viewangles(current, target, 0.5);
    assert!((next.x - 5.0).abs() < 0.01);
    assert!((wrap_angle(next.y - 180.0)).abs() < 0.01);
}

#[test]
fn smoke_sphere_intersection() {
    let eye = Vec3::new(0.0, 0.0, 0.0);
    let target = Vec3::new(100.0, 0.0, 0.0);
    assert!(segment_hits_sphere(
        eye,
        target,
        Vec3::new(50.0, 20.0, 0.0),
        30.0
    ));
    assert!(!segment_hits_sphere(
        eye,
        target,
        Vec3::new(50.0, 80.0, 0.0),
        30.0
    ));
}

#[test]
fn silent_angles_priority_and_fix_move() {
    let mut cmd = UserCmd {
        viewangles: Vec3::new(0.0, 0.0, 0.0),
        forwardmove: 250.0,
        sidemove: 0.0,
        ..UserCmd::default()
    };
    let mut silent = SilentAngles::begin(cmd.viewangles);
    silent.request(AnglePriority::AntiAim, Vec3::new(89.0, 180.0, 0.0));
    silent.request(AnglePriority::LegitSilent, Vec3::new(5.0, 90.0, 0.0));
    // Lower priority after higher priority must not overwrite.
    silent.request(AnglePriority::AntiAim, Vec3::new(45.0, -90.0, 0.0));
    silent.apply(&mut cmd);

    assert!((cmd.viewangles.x - 5.0).abs() < 0.01);
    assert!((cmd.viewangles.y - 90.0).abs() < 0.01);
    let speed = (cmd.forwardmove * cmd.forwardmove + cmd.sidemove * cmd.sidemove).sqrt();
    assert!((speed - 250.0).abs() < 0.5);
}

#[test]
fn ray_aabb_intersection() {
    let origin = Vec3::new(0.0, 0.0, 0.0);
    let dir = Vec3::new(1.0, 0.0, 0.0);
    let mins = Vec3::new(40.0, -6.0, -6.0);
    let maxs = Vec3::new(52.0, 6.0, 6.0);

    let hit = ray_hits_aabb(origin, dir, mins, maxs);
    assert!(hit.is_some_and(|d| (d - 40.0).abs() < 0.01));

    let miss_dir = Vec3::new(0.0, 1.0, 0.0);
    assert!(ray_hits_aabb(origin, miss_dir, mins, maxs).is_none());
}
