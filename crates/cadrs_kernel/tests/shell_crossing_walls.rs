//! A sharp shell of a body with a feature thinner than twice the wall (a rib, a boss, a pin):
//! the walls moved in cross inside the feature, so it stays solid and the rest is hollowed.
//! Found by the Dutchman stress corpus (S0010, S0012, S0083, S0085), which refused these.

use std::f64::consts::PI;

use cadrs_kernel::native::kernel::NativeKernel;
use cadrs_kernel::native::topo::CheckLevel;
use cadrs_kernel::*;
use nalgebra::{Point2, Point3, Vector3};

fn level(z: f64) -> Plane {
    Plane {
        origin: Point3::new(0.0, 0.0, z),
        ..Plane::top()
    }
}

fn region(curves: Vec<Curve2>) -> Vec<Region> {
    vec![Region {
        outer: Loop { curves },
        holes: vec![],
        source: None,
    }]
}

fn block(k: &mut NativeKernel, x: (f64, f64), y: (f64, f64), z: (f64, f64)) -> BodyId {
    let pts = [(x.0, y.0), (x.1, y.0), (x.1, y.1), (x.0, y.1)];
    let curves = (0..4)
        .map(|i| Curve2::Line {
            a: Point2::new(pts[i].0, pts[i].1),
            b: Point2::new(pts[(i + 1) % 4].0, pts[(i + 1) % 4].1),
            source: None,
        })
        .collect();
    k.extrude(
        &Profile::new(level(z.0), region(curves)),
        Extent::Blind(z.1 - z.0),
    )
    .unwrap()
    .bodies[0]
}

fn cylinder(k: &mut NativeKernel, r: f64, z: (f64, f64)) -> BodyId {
    let curves = vec![Curve2::Circle {
        center: Point2::new(0.0, 0.0),
        radius: r,
        source: None,
    }];
    k.extrude(
        &Profile::new(level(z.0), region(curves)),
        Extent::Blind(z.1 - z.0),
    )
    .unwrap()
    .bodies[0]
}

fn joined(k: &mut NativeKernel, a: BodyId, b: BodyId) -> BodyId {
    k.boolean(BoolOp::Union, a, &[b]).unwrap().bodies[0]
}

fn shell(remove: Vec<FaceId>, thickness: f64, hollow: bool) -> ShellSpec {
    ShellSpec {
        remove,
        thickness,
        outward: false,
        hollow,
        sharp: true,
        nothing_hollowed: NothingHollowed::default(),
    }
}

/// The body's volume, having checked it sound.
fn volume(k: &NativeKernel, b: BodyId) -> f64 {
    let found = k.get(b).unwrap().check_with(CheckLevel::Full);
    assert!(found.is_empty(), "not sound: {found:?}");
    k.mass_properties(b).unwrap().volume
}

fn near(got: f64, want: f64) {
    assert!(
        (got - want).abs() < 1e-6 * want.max(1.0),
        "volume {got} for {want}"
    );
}

#[test]
fn a_cylinder_with_a_thin_boss_is_hollowed() {
    let mut k = NativeKernel::new();
    let body = cylinder(&mut k, 1.5, (0.0, 4.0));
    // A boss exactly twice the wall across, and a pin thinner than the wall.
    let boss = block(&mut k, (-0.18, 0.18), (-0.18, 0.18), (4.0, 5.5));
    let pin = cylinder(&mut k, 0.15, (5.5, 6.7));
    let body = joined(&mut k, body, boss);
    let body = joined(&mut k, body, pin);
    let solid = volume(&k, body);
    let out = k.shell_with(body, &shell(vec![], 0.18, true)).unwrap();
    assert_eq!(out.bodies.len(), 1);
    // The cavity is the cylinder's alone: the boss and the pin stay solid.
    near(volume(&k, out.bodies[0]), solid - PI * 1.32 * 1.32 * 3.64);
}

#[test]
fn a_block_with_a_thin_rib_is_opened() {
    let mut k = NativeKernel::new();
    let body = block(&mut k, (0.0, 10.0), (0.0, 10.0), (0.0, 10.0));
    let rib = block(&mut k, (4.0, 6.0), (4.85, 5.15), (10.0, 13.0));
    let body = joined(&mut k, body, rib);
    let bottom = k
        .faces(body)
        .unwrap()
        .iter()
        .find(|f| {
            f.plane
                .is_some_and(|p| p.normal.dot(&-Vector3::z()) > 1.0 - 1e-9)
        })
        .map(|f| f.id)
        .unwrap();
    let out = k
        .shell_with(body, &shell(vec![bottom], 1.0, false))
        .unwrap();
    // The block's cavity, open below: 8 x 8 x 9.
    near(volume(&k, out.bodies[0]), 1000.0 + 2.0 * 0.3 * 3.0 - 576.0);
}

#[test]
fn walls_that_cross_everywhere_are_still_refused() {
    let mut k = NativeKernel::new();
    let plate = block(&mut k, (0.0, 10.0), (0.0, 10.0), (0.0, 0.3));
    let e = k.shell_with(plate, &shell(vec![], 0.18, true)).unwrap_err();
    assert!(e.to_string().contains("intersect themselves"), "{e}");
}
