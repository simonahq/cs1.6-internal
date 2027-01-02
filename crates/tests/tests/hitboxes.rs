use simona_cs16::features::ragebot::generate_multipoints;
use simona_cs16::features::targeting::{TargetBox, ray_hits_aabb, ray_hits_obb};
use simona_cs16::sdk::studio::Matrix3x4;
use simona_cs16::sdk::vector::Vec3;

fn identity_at(x: f32) -> Matrix3x4 {
    [
        [1.0, 0.0, 0.0, x],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ]
}

fn rot_z_30_at(x: f32) -> Matrix3x4 {
    let (c, s) = (30.0_f32.to_radians().cos(), 30.0_f32.to_radians().sin());
    [
        [c, -s, 0.0, x],
        [s, c, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ]
}

#[test]
fn identity_obb_matches_aabb_ray_hit() {
    let m = identity_at(200.0);
    let lo = Vec3::new(-6.0, -6.0, -6.0);
    let hi = Vec3::new(6.0, 6.0, 6.0);
    let dir = Vec3::new(1.0, 0.0, 0.0);
    let eye = Vec3::default();
    let obb = ray_hits_obb(eye, dir, &m, lo, hi);
    let aabb = ray_hits_aabb(eye, dir, Vec3::new(194.0, -6.0, -6.0), Vec3::new(206.0, 6.0, 6.0));
    assert!(obb.is_some() && aabb.is_some());
    assert!((obb.unwrap() - aabb.unwrap()).abs() < 0.01);
}

#[test]
fn rotated_obb_rejects_inflated_aabb_corner() {
    let m = rot_z_30_at(200.0);
    let lo = Vec3::new(-50.0, -3.0, -3.0);
    let hi = Vec3::new(50.0, 3.0, 3.0);
    let c = 30.0_f32.to_radians().cos();
    let s = 30.0_f32.to_radians().sin();
    let ex = 50.0 * c + 3.0 * s;
    let ey = 50.0 * s + 3.0 * c;
    let eye = Vec3::default();
    // Aiming near the corner of the inflated world AABB hits the AABB but misses the
    // rotated server OBB — the exact false positive that caused model-vs-hitbox misses.
    let corner = Vec3::new(200.0 + ex * 0.5, ey * 0.95, 2.9);
    let dir = Vec3::new(corner.x, corner.y, corner.z).normalized().unwrap();
    assert!(ray_hits_aabb(
        eye,
        dir,
        Vec3::new(200.0 - ex, -ey, -3.0),
        Vec3::new(200.0 + ex, ey, 3.0),
    )
    .is_some());
    assert!(ray_hits_obb(eye, dir, &m, lo, hi).is_none());

    // A ray aimed at the true rotated center still hits.
    let aim = Vec3::new(200.0, 0.0, 0.0).normalized().unwrap();
    assert!(ray_hits_obb(eye, aim, &m, lo, hi).is_some());
}

#[test]
fn multipoints_use_bone_local_space_and_stay_inside_rotated_box() {
    let m = rot_z_30_at(300.0);
    let lo = Vec3::new(-4.0, -4.0, -8.0);
    let hi = Vec3::new(4.0, 4.0, 8.0);
    let tb = TargetBox {
        group: 1,
        center: Vec3::new(300.0, 0.0, 0.0),
        mins: Vec3::default(),
        maxs: Vec3::default(),
        bone: Some(m),
        local_min: lo,
        local_max: hi,
    };
    let pts = generate_multipoints(tb, true, 65.0);
    assert_eq!(pts.len(), 7);
    // Inverse of rot_z_45 is its transpose: local = R^T * (world - T).
    for p in pts {
        let dx = p.x - 300.0;
        let dy = p.y;
        let lx = m[0][0] * dx + m[1][0] * dy;
        let ly = m[0][1] * dx + m[1][1] * dy;
        assert!(lx >= lo.x - 0.01 && lx <= hi.x + 0.01, "lx={lx}");
        assert!(ly >= lo.y - 0.01 && ly <= hi.y + 0.01, "ly={ly}");
        assert!(p.z >= lo.z - 0.01 && p.z <= hi.z + 0.01, "z={}", p.z);
    }
}
