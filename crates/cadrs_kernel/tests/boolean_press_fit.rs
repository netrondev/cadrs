//! A pin a hair over the hole it goes through: what the two share is a thin ring, however the
//! pin is turned about its axis. (The ring's two circles were told apart by polygons that run
//! farther inside them than the ring is thick: the whole pin was taken for the ring.)

use cadrs_kernel::native::NativeKernel;
use cadrs_kernel::*;
use nalgebra::{Unit, Vector3};
use std::f64::consts::PI;

/// The volume of `op` of a plate 8 thick with a hole of radius `bore`, and a pin `over` wider
/// through it, 2 longer at either end and turned `turn` about its axis: sound. With the plate's
/// volume, the pin's and their common ring's.
fn press_fit(op: BoolOp, bore: f64, over: f64, turn: f64) -> (f64, [f64; 3]) {
    let mut k = NativeKernel::new();
    let half = 3.0 * bore;
    let plate = Profile::with_holes(
        Plane::xy(0.0),
        Loop::rectangle(-half, -half, half, half),
        vec![Loop::circle([0.0, 0.0], bore)],
    );
    let plate = k.extrude(&plate, Extent::Blind(8.0)).unwrap().bodies[0];
    let mut plane = Plane::xy(-2.0);
    plane.x_dir = Unit::new_normalize(Vector3::new(turn.cos(), turn.sin(), 0.0));
    let r = bore + over;
    let pin = Profile::with_holes(plane, Loop::circle([0.0, 0.0], r), vec![]);
    let pin = k.extrude(&pin, Extent::Blind(12.0)).unwrap().bodies[0];
    let out = k.boolean(op, plate, &[pin]).unwrap().bodies;
    let volume = out
        .iter()
        .map(|&b| {
            let problems = k.get(b).unwrap().check();
            assert!(problems.is_empty(), "{problems:?}");
            k.mass_properties(b).unwrap().volume
        })
        .sum();
    let ring = 8.0 * PI * over * (2.0 * bore + over);
    let plate = 8.0 * (4.0 * half * half - PI * bore * bore);
    (volume, [plate, 12.0 * PI * r * r, ring])
}

#[test]
fn a_pin_a_hair_over_its_hole_shares_a_thin_ring_with_it() {
    for (bore, over) in [
        (2.0, 2e-3),
        (2.0, 1e-4),
        (2.0, 1e-5),
        (20.0, 2e-2),
        (20.0, 1e-3),
    ] {
        for turn in [0.0, 0.03, 1.0] {
            let at = format!("bore {bore}, {over} over, turned {turn}");
            let close = |got: f64, want: f64| {
                assert!(
                    (got - want).abs() < 1e-9 * want.max(1000.0),
                    "{at}: {got}, want {want}"
                );
            };
            let (got, [_, _, ring]) = press_fit(BoolOp::Intersect, bore, over, turn);
            close(got, ring);
            let (got, [plate, _, ring]) = press_fit(BoolOp::Subtract, bore, over, turn);
            close(got, plate - ring);
            let (got, [plate, pin, ring]) = press_fit(BoolOp::Union, bore, over, turn);
            close(got, plate + pin - ring);
        }
    }
}
