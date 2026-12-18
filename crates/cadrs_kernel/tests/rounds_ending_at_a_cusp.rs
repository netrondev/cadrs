//! A straight rim between two arcs that each leave its end back the way it came: the edges are
//! parallel where they meet, but the path turns back on itself there, so a blend of the rim
//! doesn't run on along the arcs. (Brep-conformance's `fillets/rim-round-ending-at-a-cusp`.)
//! Every volume is worked by hand from the plan.

use std::f64::consts::{FRAC_PI_2, PI};

use cadrs_kernel::native::NativeKernel;
use cadrs_kernel::*;
use nalgebra::Point3;

/// The rim's half length, how far the bridge runs out from it, and the step's height.
const HALF: f64 = 15.0;
const LONG: f64 = 40.0;
const STEP: f64 = 5.0;

/// The bridge's plan: from the rim on x = 0 between y = ±15 out to x = 40, its sides first the
/// quarter circles of radius `waist` about (waist, ±15), which leave the rim's ends along it.
fn bridge(waist: f64) -> Loop {
    let y = HALF - waist;
    Loop::from_point([0.0, -HALF])
        .arc_about([waist, -HALF], -FRAC_PI_2)
        .line_to([LONG, -y])
        .line_to([LONG, y])
        .line_to([waist, y])
        .arc_about([waist, HALF], -FRAC_PI_2)
        .close()
}

/// A plate with the bridge standing on it, or a block with a pocket of that shape: the top of
/// the bridge (the floor of the pocket) at z = 0, the plate's top at z = −`STEP` (+`STEP`).
fn stepped(k: &mut NativeKernel, waist: f64, pocket: bool) -> BodyId {
    let prism = |k: &mut NativeKernel, outline: Loop, [z0, z1]: [f64; 2]| {
        let profile = Profile::with_holes(Plane::xy(z0), outline, vec![]);
        k.extrude(&profile, Extent::Blind(z1 - z0)).unwrap().bodies[0]
    };
    let plate = Loop::rectangle(-30.0, -20.0, LONG, 20.0);
    let [plate, bridge] = if pocket {
        let wide = prism(k, plate, [STEP, 2.0 * STEP]);
        [wide, prism(k, bridge(waist), [0.0, 2.0 * STEP])]
    } else {
        let low = prism(k, plate, [-2.0 * STEP, -STEP]);
        [low, prism(k, bridge(waist), [-2.0 * STEP, 0.0])]
    };
    let shape = k.boolean(BoolOp::Union, plate, &[bridge]).unwrap().bodies[0];
    if !pocket {
        return shape;
    }
    let block = Loop::rectangle(-35.0, -25.0, LONG + 5.0, 25.0);
    let block = prism(k, block, [-STEP, 2.0 * STEP]);
    k.boolean(BoolOp::Subtract, block, &[shape]).unwrap().bodies[0]
}

/// The edge of `body` whose middle is at `p`.
fn edge_at(k: &NativeKernel, body: BodyId, p: [f64; 3]) -> EdgeId {
    let edges = k.edges(body).unwrap();
    let p = Point3::from(p);
    edges.iter().find(|e| (e.mid - p).norm() < 1e-6).unwrap().id
}

/// What a blend `r` wide, `depth(x)` deep at `x` from the rim's wall, takes between the arcs:
/// `∫₀^r depth(x)·(2·HALF − 2√(x(2·waist − x))) dx`, with x = r(1 − cos θ), which makes both
/// roots smooth, by Simpson's rule.
fn between_the_arcs(waist: f64, r: f64, depth: impl Fn(f64) -> f64) -> f64 {
    let at = |t: f64| {
        let x = r * (1.0 - t.cos());
        let wide = 2.0 * HALF - 2.0 * (x * (2.0 * waist - x)).sqrt();
        depth(x) * wide * r * t.sin()
    };
    let n = 2000;
    let h = FRAC_PI_2 / n as f64;
    let inner = |i: usize| at(i as f64 * h) * if i % 2 == 1 { 4.0 } else { 2.0 };
    (at(0.0) + at(FRAC_PI_2) + (1..n).map(inner).sum::<f64>()) * h / 3.0
}

#[test]
fn a_blend_stops_where_its_edges_meet_in_a_cusp() {
    for (waist, r) in [(5.0, 2.0), (5.0, 0.5), (3.0, 2.9), (8.0, 2.0)] {
        for pocket in [false, true] {
            let mut k = NativeKernel::new();
            let body = stepped(&mut k, waist, pocket);
            let before = k.mass_properties(body).unwrap().volume;
            let rim = edge_at(&k, body, [0.0, 0.0, 0.0]);
            assert_eq!(k.tangent_chain(body, rim).unwrap(), vec![rim]);

            let fillet = k.fillet(body, &[rim], r).unwrap().bodies[0];
            let chamfer = k
                .chamfer(body, &[rim], ChamferSpec::EqualDistance(r))
                .unwrap()
                .bodies[0];
            let round = between_the_arcs(waist, r, |x| r - (x * (2.0 * r - x)).max(0.0).sqrt());
            let flat = between_the_arcs(waist, r, |x| r - x);
            for (blended, want) in [(fillet, round), (chamfer, flat)] {
                assert_eq!(k.get(blended).unwrap().check(), Vec::<String>::new());
                let got = (k.mass_properties(blended).unwrap().volume - before).abs();
                assert!(
                    (got - want).abs() < 1e-6,
                    "waist {waist} r {r} pocket {pocket}: {got}, not {want}"
                );
            }
        }
    }
}

/// From the other side of the cusp: an arc's chain runs on along the bridge's straight side, its
/// smooth end, and not onto the rim.
#[test]
fn an_arcs_chain_runs_on_at_its_smooth_end_only() {
    let waist = 5.0;
    let mut k = NativeKernel::new();
    let body = stepped(&mut k, waist, false);
    let (s, c) = (PI / 4.0).sin_cos();
    let arc = edge_at(&k, body, [waist * (1.0 - c), HALF - waist * s, 0.0]);
    let side = edge_at(&k, body, [(waist + LONG) / 2.0, HALF - waist, 0.0]);
    let mut want = vec![arc, side];
    want.sort_by_key(|e| e.0);
    assert_eq!(k.tangent_chain(body, arc).unwrap(), want);
    assert_eq!(k.tangent_chain(body, side).unwrap(), want);
}
