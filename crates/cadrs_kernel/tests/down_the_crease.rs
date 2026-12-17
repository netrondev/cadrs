//! A round run down the crease where two earlier rounds meet (brep-conformance
//! `fillets/down-the-crease-of-two-earlier-rounds`): a box's two top edges at a corner rounded,
//! then the upright there, whose round runs on along the crease the first two left; or the
//! room's floor edges, then its corner. At the earlier rounds' radius the balls along the crease
//! all sit where the rounds' axes meet: no section square to the crease holds one.

use cadrs_kernel::native::NativeKernel;
use cadrs_kernel::*;
use nalgebra::Point3;

fn one(r: OpResult) -> BodyId {
    assert_eq!(r.bodies.len(), 1, "one body");
    r.bodies[0]
}

/// The edge of `body` through `p`.
fn edge_at(k: &NativeKernel, body: BodyId, p: [f64; 3]) -> EdgeId {
    let b = k.get(body).unwrap();
    let p = Point3::from(p);
    let e = (0..b.edges.len())
        .find(|&e| {
            let ed = &b.edges[e];
            let t = ed.curve.closest(&p, ed.t[0], ed.t[1]);
            (ed.curve.point(t) - p).norm() < 1e-7
        })
        .expect("no edge there");
    EdgeId(e as u64)
}

/// The box 20 × 20 × 10 (or the room: a block with that box taken from it, its floor z = 0),
/// its two edges at the corner along the top (the floor) rounded 2, then the upright through
/// `up` rounded `r`; the result's volume and area, and the volume after the first call.
fn crease(room: bool, at: f64, up: f64, r: f64) -> (f64, f64, f64) {
    let mut k = NativeKernel::new();
    let mut make = |min: [f64; 3], max: [f64; 3]| {
        one(k
            .primitive(&Primitive::Box {
                min: min.into(),
                max: max.into(),
            })
            .unwrap())
    };
    let (base, z) = if room {
        let block = make([-4.0; 3], [20.0, 20.0, 10.0]);
        let cut = make([0.0; 3], [24.0, 24.0, 14.0]);
        (
            one(k.boolean(BoolOp::Subtract, block, &[cut]).unwrap()),
            0.0,
        )
    } else {
        (make([0.0; 3], [20.0, 20.0, 10.0]), 10.0)
    };
    let edges = [
        edge_at(&k, base, [at, 0.0, z]),
        edge_at(&k, base, [0.0, at, z]),
    ];
    let first = one(k.fillet(base, &edges, 2.0).unwrap());
    let before = k.mass_properties(first).unwrap().volume;
    let upright = edge_at(&k, first, [0.0, 0.0, up]);
    let out = one(k.fillet(first, &[upright], r).unwrap());
    let issues = k.get(out).unwrap().check();
    assert!(issues.is_empty(), "{issues:?}");
    let m = k.mass_properties(out).unwrap();
    (m.volume, m.surface_area, before)
}

fn near(got: (f64, f64, f64), want: (f64, f64)) {
    for (g, w, what) in [(got.0, want.0, "volume"), (got.1, want.1, "area")] {
        assert!(
            (g - w).abs() <= 1e-7 * w,
            "{what} {g} vs {w} ({:.1e} off)",
            (g - w).abs() / w
        );
    }
}

/// The upright as wide as the earlier rounds: the crease's balls all one, the rounds' corner
/// the ball's octant.
#[test]
fn box_corner_as_wide_as_the_rounds() {
    near(
        crease(false, 8.459636208678614, 2.8105373073790796, 2.0),
        (3958.418866962737, 1553.9380400259),
    );
}

/// A hair narrower: the balls' centres run round an ellipse a few millionths across.
#[test]
fn room_corner_a_hair_narrower_than_the_rounds() {
    near(
        crease(
            true,
            6.83707367608202,
            3.4949999065042663,
            2.0 * (1.0 - 1e-6),
        ),
        (4105.58111695076, 2455.08849160681),
    );
}

/// Wider than the rounds: no ball of its radius touches either round from within, so the
/// upright's round doesn't run on down the crease but past its edge's end, into the faces
/// beyond (between what the balls leave and the box as the first call left it).
#[test]
fn box_corner_wider_than_the_rounds_runs_past_the_crease() {
    let (v, _, before) = crease(false, 9.0, 3.0, 2.3);
    assert!(v < before, "{v} not under {before}");
}
