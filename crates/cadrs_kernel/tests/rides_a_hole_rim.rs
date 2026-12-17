//! A round along a wall's foot riding the rim of a hole through the wall, where the hole comes
//! nearer the floor than the round's contact on the wall (brep-conformance
//! `fillets/rides-a-hole-rim` and its mirror `fillets/rides-a-rod-root`): over the hole the ball
//! touches the floor and the hole's rim, its centre the radius from both.

use cadrs_kernel::native::NativeKernel;
use cadrs_kernel::*;
use nalgebra::{Point3, Unit, Vector3};

fn one(r: OpResult) -> BodyId {
    assert_eq!(r.bodies.len(), 1, "one body");
    r.bodies[0]
}

fn block(k: &mut NativeKernel, min: [f64; 3], max: [f64; 3]) -> BodyId {
    one(k
        .primitive(&Primitive::Box {
            min: min.into(),
            max: max.into(),
        })
        .unwrap())
}

/// The rod of radius 2.5 along x from x = 9 to 17 about (y, z) = (6, 3.25).
fn rod(k: &mut NativeKernel) -> BodyId {
    one(k
        .primitive(&Primitive::Cylinder {
            base: Point3::new(9.0, 6.0, 3.25),
            axis: Unit::new_normalize(Vector3::x()),
            radius: 2.5,
            height: 8.0,
        })
        .unwrap())
}

/// The edge of `b` through `p`.
fn edge_at(k: &NativeKernel, b: BodyId, p: [f64; 3]) -> EdgeId {
    let p = Point3::new(p[0], p[1], p[2]);
    k.edges(b)
        .unwrap()
        .into_iter()
        .find(|e| {
            let d = e.end - e.start;
            let t = (p - e.start).dot(&d) / d.norm_squared();
            (0.0..=1.0).contains(&t) && (e.start + d * t - p).norm() < 1e-9
        })
        .expect("no edge there")
        .id
}

fn riding(k: &mut NativeKernel, b: BodyId) -> BodyId {
    let e = edge_at(k, b, [12.0, 2.0, 0.0]);
    let spec = FilletSpec {
        ride_rims: true,
        ..FilletSpec::radius(1.5)
    };
    let out = one(k.fillet_with(b, &[e], &spec).unwrap());
    let issues = k.get(out).unwrap().check();
    assert!(issues.is_empty(), "{issues:?}");
    out
}

fn measures(k: &NativeKernel, b: BodyId) -> (f64, f64) {
    let m = k.mass_properties(b).unwrap();
    (m.volume, m.surface_area)
}

fn close(what: &str, got: f64, want: f64) {
    assert!(
        (got - want).abs() <= 1e-7 * want,
        "{what} {got} vs {want} ({:.1e} off)",
        got - want
    );
}

/// The plate and wall less the hole, the wall's concave foot rounded 1.5.
#[test]
fn round_rides_a_hole_rim() {
    let mut k = NativeKernel::new();
    let plate = block(&mut k, [0.0, 0.0, -4.0], [24.0, 12.0, 0.0]);
    let wall = block(&mut k, [12.0, 0.0, 0.0], [15.0, 12.0, 9.0]);
    let both = one(k.boolean(BoolOp::Union, plate, &[wall]).unwrap());
    let hole = rod(&mut k);
    let b = one(k.boolean(BoolOp::Subtract, both, &[hole]).unwrap());
    let out = riding(&mut k, b);
    let (v, a) = measures(&k, out);
    close("volume", v, 1422.480436365);
    close("area", a, 1135.441248529);
}

/// The block with the rod, its convex bottom edge at x = 12 rounded 1.5.
#[test]
fn round_rides_a_rod_root() {
    let mut k = NativeKernel::new();
    let blk = block(&mut k, [0.0; 3], [12.0, 12.0, 9.0]);
    let r = rod(&mut k);
    let b = one(k.boolean(BoolOp::Union, blk, &[r]).unwrap());
    let out = riding(&mut k, b);
    let (v, a) = measures(&k, out);
    close("volume", v, 1388.789471805);
    close("area", a, 790.195666706);
}

/// The boss of radius 8, 9 tall, standing on the plate 24 × 24 × 4, the hole of radius 2.5
/// along x through it about z = 3.25 (`inside` false); or the drum alone with the rod through it
/// from x = −12 to 12. The foot's (or the bottom rim's) round rides both rims.
fn turned(inside: bool) -> (NativeKernel, BodyId) {
    let mut k = NativeKernel::new();
    let drum = one(k
        .primitive(&Primitive::Cylinder {
            base: Point3::origin(),
            axis: Unit::new_normalize(Vector3::z()),
            radius: 8.0,
            height: 9.0,
        })
        .unwrap());
    let rod = one(k
        .primitive(&Primitive::Cylinder {
            base: Point3::new(-12.0, 0.0, 3.25),
            axis: Unit::new_normalize(Vector3::x()),
            radius: 2.5,
            height: 24.0,
        })
        .unwrap());
    let b = if inside {
        one(k.boolean(BoolOp::Union, drum, &[rod]).unwrap())
    } else {
        let plate = block(&mut k, [-12.0, -12.0, -4.0], [12.0, 12.0, 0.0]);
        let both = one(k.boolean(BoolOp::Union, plate, &[drum]).unwrap());
        one(k.boolean(BoolOp::Subtract, both, &[rod]).unwrap())
    };
    (k, b)
}

fn ride_turned(k: &mut NativeKernel, b: BodyId) -> BodyId {
    let e = edge_at_circle(k, b, [8.0 * 0.6, 8.0 * 0.8, 0.0]);
    let spec = FilletSpec {
        ride_rims: true,
        ..FilletSpec::radius(1.5)
    };
    let out = one(k.fillet_with(b, &[e], &spec).unwrap());
    let issues = k.get(out).unwrap().check();
    assert!(issues.is_empty(), "{issues:?}");
    out
}

/// The edge of `b` through `p`, whatever its curve.
fn edge_at_circle(k: &NativeKernel, b: BodyId, p: [f64; 3]) -> EdgeId {
    let p = Point3::new(p[0], p[1], p[2]);
    let body = k.get(b).unwrap();
    let e = (0..body.edges.len())
        .find(|&e| {
            let ed = &body.edges[e];
            let t = ed.curve.closest(&p, ed.t[0], ed.t[1]);
            (ed.curve.point(t) - p).norm() < 1e-9
        })
        .expect("no edge there");
    EdgeId(e as u64)
}

#[test]
fn round_rides_both_rims_of_a_hole_through_a_boss() {
    let (mut k, b) = turned(false);
    let out = ride_turned(&mut k, b);
    let (v, a) = measures(&k, out);
    close("volume", v, 3827.707962183);
    close("area", a, 2162.984246827);
}

#[test]
fn round_rides_both_roots_of_a_rod_through_a_drum() {
    let (mut k, b) = turned(true);
    let out = ride_turned(&mut k, b);
    let (v, _) = measures(&k, out);
    close("volume", v, 1948.048166980);
}
