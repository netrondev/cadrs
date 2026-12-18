//! A square post standing on a ball, one wall's foot rounded (brep-conformance
//! `fillets/posts-on-a-ball`): the round between the wall and the sphere is turned about the axis
//! square to the wall, run on past the wall's ends and cut there by the side faces' planes.

use cadrs_kernel::native::NativeKernel;
use cadrs_kernel::*;
use nalgebra::{Point3, Vector3};

fn one(r: OpResult) -> BodyId {
    assert_eq!(r.bodies.len(), 1, "one body");
    r.bodies[0]
}

/// The ball of radius `big` about the origin united with the post from `lo` up `size`, its wall
/// x = lo.x rounded `r` at its foot through `at`; the result's volume and area.
fn foot(big: f64, lo: [f64; 3], size: [f64; 3], at: [f64; 3], r: f64) -> (f64, f64) {
    feet(big, lo, size, &[at], r)
}

/// [`foot`] with the feet through each of `at` rounded in one call.
fn feet(big: f64, lo: [f64; 3], size: [f64; 3], at: &[[f64; 3]], r: f64) -> (f64, f64) {
    let mut k = NativeKernel::new();
    let ball = one(k
        .primitive(&Primitive::Sphere {
            center: Point3::origin(),
            radius: big,
            axis: Vector3::z_axis(),
            seam: Vector3::x_axis(),
        })
        .unwrap());
    let hi = [lo[0] + size[0], lo[1] + size[1], lo[2] + size[2]];
    let post = one(k
        .primitive(&Primitive::Box {
            min: lo.into(),
            max: hi.into(),
        })
        .unwrap());
    let b = one(k.boolean(BoolOp::Union, ball, &[post]).unwrap());
    let body = k.get(b).unwrap();
    let edges: Vec<EdgeId> = at
        .iter()
        .map(|&at| {
            let p = Point3::from(at);
            let e = (0..body.edges.len())
                .find(|&e| {
                    let ed = &body.edges[e];
                    let t = ed.curve.closest(&p, ed.t[0], ed.t[1]);
                    (ed.curve.point(t) - p).norm() < 1e-7
                })
                .expect("no edge there");
            EdgeId(e as u64)
        })
        .collect();
    let out = one(k.fillet(b, &edges, r).unwrap());
    let issues = k.get(out).unwrap().check();
    assert!(issues.is_empty(), "{issues:?}");
    let m = k.mass_properties(out).unwrap();
    (m.volume, m.surface_area)
}

fn close(what: &str, got: f64, want: f64, rel: f64) {
    assert!(
        (got - want).abs() <= rel * want,
        "{what} {got} vs {want} ({:.1e} off)",
        got - want
    );
}

/// The wall 10⁻⁶ beside the pole, the pole off its end.
#[test]
fn foot_round_beside_the_pole() {
    let (v, a) = foot(
        7.503876907256833,
        [1e-6, 0.12076589717262709, 2.2511630721770497],
        [2.622067566058375, 2.6220675660583748, 8.532074536307777],
        [1e-6, 1.4317996802018147, 7.366011017846454],
        0.3066148835141698,
    );
    close("volume", v, 1794.809651345, 1e-7);
    close("area", a, 745.775910662, 1e-7);
}

/// The wall 0.01 from the pole, the pole beside it.
#[test]
fn foot_round_over_the_pole() {
    let (v, a) = foot(
        8.861967121324453,
        [0.01, -1.3580399343925484, 2.658590136397336],
        [3.5154869282741874, 3.5154869282741874, 9.044528273268625],
        [0.01, 0.39970352974454526, 8.852942920167584],
        0.4109019849099327,
    );
    close("volume", v, 2954.334840673, 1e-7);
    close("area", a, 1031.964674055, 1e-7);
}

/// Two walls beside each other rounded alike: the ball rolls round the post's corner edge
/// between them.
#[test]
fn feet_round_a_corner() {
    let (v, a) = feet(
        5.030689399937631,
        [-0.788732987802348, -0.3736646513707985, 1.5092068199812894],
        [1.5498997988706704, 1.5498997988706704, 7.35696414510028],
        &[
            [-0.788732987802348, 0.40128524806453675, 4.952242548813922],
            [
                -0.013783088367012808,
                -0.3736646513707985,
                5.016773922894657,
            ],
        ],
        0.18734470685483268,
    );
    close("volume", v, 542.665529583, 1e-7);
    close("area", a, 342.210233054, 1e-7);
}

/// The ball of radius `big` about the origin united with the post from `lo` up `size`, the feet
/// through each of `at` rounded at its radius in one call (each foot's chain), then each of the
/// boxes `zones` (from, size) taken away in turn: every result sound.
fn zones_beside_feet(
    big: f64,
    lo: [f64; 3],
    size: [f64; 3],
    at: &[([f64; 3], f64)],
    zones: &[([f64; 3], [f64; 3])],
) {
    let mut k = NativeKernel::new();
    let ball = one(k
        .primitive(&Primitive::Sphere {
            center: Point3::origin(),
            radius: big,
            axis: Vector3::z_axis(),
            seam: Vector3::x_axis(),
        })
        .unwrap());
    let box_at = |k: &mut NativeKernel, lo: [f64; 3], size: [f64; 3]| {
        one(k
            .primitive(&Primitive::Box {
                min: lo.into(),
                max: [lo[0] + size[0], lo[1] + size[1], lo[2] + size[2]].into(),
            })
            .unwrap())
    };
    let post = box_at(&mut k, lo, size);
    let b = one(k.boolean(BoolOp::Union, ball, &[post]).unwrap());
    let body = k.get(b).unwrap();
    let edge = |p: [f64; 3]| {
        let p = Point3::from(p);
        let e = (0..body.edges.len())
            .find(|&e| {
                let ed = &body.edges[e];
                let t = ed.curve.closest(&p, ed.t[0], ed.t[1]);
                (ed.curve.point(t) - p).norm() < 1e-7
            })
            .expect("no edge there");
        EdgeId(e as u64)
    };
    let picked: Vec<(EdgeId, f64)> = at.iter().map(|&(p, r)| (edge(p), r)).collect();
    let mut laws: Vec<FilletLaw> = Vec::new();
    for (edge, r) in picked {
        for e in k.tangent_chain(b, edge).unwrap() {
            if !laws.iter().any(|l| l.edge == e) {
                laws.push(FilletLaw {
                    edge: e,
                    radii: vec![(0.0, r), (1.0, r)],
                    by_length: false,
                });
            }
        }
    }
    let mut rest = one(k.fillet_variable(b, &laws, true).unwrap());
    assert!(k.get(rest).unwrap().check().is_empty());
    for &(lo, size) in zones {
        let zone = box_at(&mut k, lo, size);
        rest = one(k
            .boolean(BoolOp::Subtract, rest, &[zone])
            .unwrap_or_else(|e| panic!("{lo:?}: {e}")));
        let issues = k.get(rest).unwrap().check();
        assert!(issues.is_empty(), "{lo:?}: {issues:?}");
    }
}

/// Two walls of a post on a ball rounded at unequal radii in one call, then the boxes beside their
/// corner taken away, their sides in the walls' planes (brep-conformance's zones about the
/// corner): the rounds touch those planes along their rails, the corner's patch has the post's
/// edge in it, and the larger round's end circle touches the other wall's plane where it ends.
#[test]
fn boxes_taken_from_beside_unequal_feet() {
    let (big, lo, size) = (
        5.862453907070636,
        [-1.4219793759370865, -0.6417544211741671, 1.7587361721211907],
        [1.7597509547532542, 1.7597509547532542, 5.8831540543822305],
    );
    let feet = [
        (
            [-1.4219793759370865, 0.23812105620245988, 5.682397278396712],
            0.10536700729167124,
        ),
        (
            [-0.5421038985604594, -0.6417544211741671, 5.801951433664084],
            0.15168996308295762,
        ),
    ];
    let side = [0.4550698892488729, 0.4550698892488728, 4.558787624198318];
    zones_beside_feet(
        big,
        lo,
        size,
        &feet,
        &[
            (
                [-1.8770492651859594, -1.09682431042304, 1.7587361721211907],
                side,
            ),
            (
                [-1.8770492651859594, -0.6417544211741671, 1.7587361721211907],
                side,
            ),
            (
                [-1.4219793759370865, -1.09682431042304, 1.7587361721211907],
                side,
            ),
        ],
    );
    // The first box with its side a ulp inside the wall's plane, as parsed from the suite's
    // decimal digits by a parser that rounds the last digit loosely: the plane meets the corner's
    // patch in its straight edge and a curve crossing that at a shallow angle, a hair off a
    // branch point.
    zones_beside_feet(
        big,
        lo,
        size,
        &feet,
        &[(
            [-1.8770492651859592, -1.09682431042304, 1.7587361721211907],
            side,
        )],
    );
}

/// [`boxes_taken_from_beside_unequal_feet`] with all four feet of a long post rounded.
#[test]
fn box_taken_from_beside_four_unequal_feet() {
    zones_beside_feet(
        7.402145335614204,
        [0.17953299383008015, -2.1543959259609617, 2.220643600684261],
        [1.4362639506406412, 5.385989814902404, 7.707560312219531],
        &[
            (
                [0.17953299383008015, 0.5385989814902403, 7.380341090411688],
                0.09587866652083422,
            ),
            (
                [0.8976649691504006, -2.1543959259609617, 7.024566276071295],
                0.18396430315660436,
            ),
            (
                [1.6157969444707212, 0.5385989814902403, 7.203531560348151],
                0.15962486764769368,
            ),
            (
                [0.8976649691504006, 3.2315938889414424, 6.598693363816177],
                0.1874413313460202,
            ),
        ],
        &[
            (
                [-0.3827910002079805, -2.716719919999022, 2.220643600684261],
                [0.5623239940380607, 0.5623239940380604, 5.7438257289680035],
            ),
            (
                [-0.3827910002079805, -2.1543959259609617, 2.220643600684261],
                [0.5623239940380607, 0.5623239940380607, 5.7438257289680035],
            ),
            (
                [0.17953299383008015, -2.716719919999022, 2.220643600684261],
                [0.5623239940380607, 0.5623239940380604, 5.7438257289680035],
            ),
            (
                [-0.3827910002079805, 3.2315938889414424, 2.220643600684261],
                [0.5623239940380607, 0.5623239940380609, 5.7438257289680035],
            ),
            (
                [-0.3827910002079805, 2.6692698949033815, 2.220643600684261],
                [0.5623239940380607, 0.5623239940380609, 5.7438257289680035],
            ),
            (
                [0.17953299383008015, 3.2315938889414424, 2.220643600684261],
                [0.5623239940380607, 0.5623239940380609, 5.7438257289680035],
            ),
            (
                [1.6157969444707212, -2.716719919999022, 2.220643600684261],
                [0.5623239940380604, 0.5623239940380604, 5.7438257289680035],
            ),
            (
                [1.0534729504326605, -2.716719919999022, 2.220643600684261],
                [0.5623239940380607, 0.5623239940380604, 5.7438257289680035],
            ),
            (
                [1.6157969444707212, -2.1543959259609617, 2.220643600684261],
                [0.5623239940380604, 0.5623239940380607, 5.7438257289680035],
            ),
            (
                [1.6157969444707212, 3.2315938889414424, 2.220643600684261],
                [0.5623239940380604, 0.5623239940380609, 5.7438257289680035],
            ),
        ],
    );
}
