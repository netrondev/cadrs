//! Chamfers by one distance or two along edges whose faces curve across them: the mouth of a
//! hole drilled square into a rod, a ball's rim, the crease round a ball sunk in a cone, a lofted
//! wall's rims. Each contact lies the chamfer's distance from the
//! edge in a straight line, in the plane square to it, as a rim's does; it used to lie where a
//! ball sized on the faces' tangent planes touched them (2 mm landed up to 2.45 mm away). And
//! the side of a chain's two distances, named by any one of its faces.
//!
//! Expected volumes are worked out apart from the kernel: the contacts solved on the two
//! cylinders at 1440 places round the mouth, and the solid between the faces and the straight
//! cut summed as tetrahedra.

use cadrs_kernel::native::*;
use cadrs_kernel::*;
use nalgebra::{Point2, Point3, Unit, Vector3};
use std::f64::consts::{FRAC_PI_2, PI};

/// A cylinder from `base` along `axis`, its seam turned a quarter about it `quarters` times.
fn cylinder(
    k: &mut NativeKernel,
    base: Point3<f64>,
    axis: Vector3<f64>,
    (radius, height): (f64, f64),
    quarters: f64,
) -> BodyId {
    let body = k
        .primitive(&Primitive::Cylinder {
            base,
            axis: Unit::new_normalize(axis),
            radius,
            height,
        })
        .unwrap()
        .bodies[0];
    let turn = Transform::rotation(axis * (quarters * FRAC_PI_2));
    k.transform(body, &turn).unwrap().bodies[0]
}

/// A rod of radius `rod` with a hole of radius `hole` drilled down to its axis, the mouth's
/// edges (one, or two with the hole's seam turned `seam` quarters the other way) chamfered `on`
/// the rod and down the hole: sound, and `want` mm³ lighter.
fn chamfered_mouth(rod: f64, hole: f64, on: [f64; 2], want: f64, (seam, edges): (f64, usize)) {
    let mut k = NativeKernel::new();
    let start = Point3::new(0.0, -2.0 * rod, 0.0);
    let bar = cylinder(&mut k, start, Vector3::y(), (rod, 4.0 * rod), 1.0);
    let drill = cylinder(
        &mut k,
        Point3::origin(),
        Vector3::z(),
        (hole, 2.0 * rod),
        seam,
    );
    let body = k.boolean(BoolOp::Subtract, bar, &[drill]).unwrap().bodies[0];
    let mouth: Vec<EdgeInfo> = k
        .edges(body)
        .unwrap()
        .into_iter()
        .filter(|e| {
            let on = |a: f64, b: f64, r: f64| (a.hypot(b) - r).abs() < 1e-6;
            on(e.mid.x, e.mid.y, hole) && on(e.mid.x, e.mid.z, rod)
        })
        .collect();
    assert_eq!(mouth.len(), edges, "the mouth's edges");
    let opts = if on[0] == on[1] {
        ChamferOpts::new(ChamferSpec::EqualDistance(on[0]))
    } else {
        // (The rod's face, by its radius.)
        let is_rod = |f: &FaceId| {
            matches!(&k.get(body).unwrap().faces[f.0 as usize].surf,
                surface::Surface::Cylinder { r, .. } if (r - rod).abs() < 1e-9)
        };
        let outer = mouth[0].faces.into_iter().flatten().find(is_rod).unwrap();
        ChamferOpts::new(ChamferSpec::TwoDistances(on[0], on[1])).first_on(outer)
    };
    let ids: Vec<EdgeId> = mouth.iter().map(|e| e.id).collect();
    let case = format!("rod {rod}, hole {hole}, chamfer {on:?}, mouth in {edges}");
    chamfered(&mut k, body, &ids, &opts, (want, 2e-4), &case);
}

/// `edges` of `body` chamfered: sound, and lighter by `want` mm³ within that fraction of it
/// (heavier by as much where it is negative).
fn chamfered(
    k: &mut NativeKernel,
    body: BodyId,
    edges: &[EdgeId],
    opts: &ChamferOpts,
    (want, within): (f64, f64),
    case: &str,
) -> BodyId {
    let before = k.mass_properties(body).unwrap().volume;
    let out = k
        .chamfer_with(body, edges, opts)
        .unwrap_or_else(|e| panic!("{case}: {e}"))
        .bodies[0];
    let problems = k.get(out).unwrap().check();
    assert!(problems.is_empty(), "{case}: {problems:?}");
    let off = before - k.mass_properties(out).unwrap().volume;
    assert!(
        (off - want).abs() < within * want.abs(),
        "{case}: {off} mm³ off, want {want}"
    );
    out
}

const CASES: [(f64, f64, f64, f64); 5] = [
    (10.0, 5.0, 1.0, 16.14),
    (10.0, 5.0, 2.0, 68.22),
    (10.0, 7.0, 2.0, 87.97),
    (20.0, 14.0, 4.0, 703.72),
    (20.0, 4.0, 2.0, 58.55),
];

#[test]
fn a_holes_mouth_in_a_rod_is_cut_the_distance_from_its_edge() {
    for (rod, hole, d, want) in CASES {
        chamfered_mouth(rod, hole, [d, d], want, (-1.0, 2));
    }
}

/// The mouth one closed edge: the wider chamfers' strip stopped a hair short of closing (its
/// last section dropped for a kink beside it), and its face covered the hole over.
#[test]
fn a_chamfer_round_a_closed_edge_leaves_the_hole_open() {
    for (rod, hole, d, want) in CASES {
        chamfered_mouth(rod, hole, [d, d], want, (1.0, 1));
    }
}

/// Two distances round the mouth, on the rod and down the hole: each its own straight line.
#[test]
fn a_holes_mouth_in_a_rod_is_cut_by_two_distances() {
    for (rod, hole, on, want) in [
        (10.0, 5.0, [2.0, 1.5], 51.55),
        (10.0, 5.0, [1.5, 2.0], 49.55),
        (20.0, 14.0, [4.0, 3.5], 618.18),
    ] {
        for mouth in [(-1.0, 2), (1.0, 1)] {
            chamfered_mouth(rod, hole, on, want, mouth);
        }
    }
}

/// A ball of radius 5 cut in half, its rim chamfered 2 along the flat face and 1 from the rim
/// on the ball: the cone between the circles of radius 3 and 4.9, the second 3√11/10 up.
#[test]
fn a_balls_rim_is_cut_by_two_distances() {
    let mut k = NativeKernel::new();
    let ball = k
        .primitive(&Primitive::ball(Point3::origin(), 5.0))
        .unwrap()
        .bodies[0];
    let above = k
        .primitive(&Primitive::block(
            Point3::new(-9.0, -9.0, 0.0),
            Point3::new(9.0, 9.0, 9.0),
        ))
        .unwrap()
        .bodies[0];
    let half = k.boolean(BoolOp::Intersect, ball, &[above]).unwrap().bodies[0];
    let rim = k.edge_at(half, Point3::new(0.0, -5.0, 0.0)).unwrap();
    let flat = k.edges(half).unwrap()[rim.0 as usize]
        .faces
        .into_iter()
        .flatten()
        .partition::<Vec<_>, _>(|f| {
            matches!(
                k.get(half).unwrap().faces[f.0 as usize].surf,
                surface::Surface::Plane { .. }
            )
        });
    let h = 3.0 * 11f64.sqrt() / 10.0;
    let want = PI * (25.0 * h - h.powi(3) / 3.0) - PI * h * (9.0 + 3.0 * 4.9 + 4.9 * 4.9) / 3.0;
    for (first, second, face) in [(2.0, 1.0, flat.0[0]), (1.0, 2.0, flat.1[0])] {
        let opts = ChamferOpts::new(ChamferSpec::TwoDistances(first, second)).first_on(face);
        let case = format!("{first} on the face named, {second} on the other");
        chamfered(&mut k, half, &[rim], &opts, (want, 1e-9), &case);
    }
}

/// The top of a block with rounded corners, all eight of its edges chamfered 2 down the walls
/// and 1 across the top, the first distance's face any one of the eight walls: the others take
/// their sides from it. (Only the named wall's edge did, and its neighbours' chamfers didn't
/// meet it.)
#[test]
fn a_chains_distances_take_their_sides_from_whichever_face_is_named() {
    let mut k = NativeKernel::new();
    let (w, l, r, h) = (20.0, 12.0, 3.0, 8.0);
    let block = k
        .primitive(&Primitive::block(Point3::origin(), Point3::new(w, l, h)))
        .unwrap()
        .bodies[0];
    let corners = [(0.0, 0.0), (w, 0.0), (w, l), (0.0, l)];
    let up: Vec<EdgeId> = corners
        .map(|(x, y)| k.edge_at(block, Point3::new(x, y, h / 2.0)).unwrap())
        .to_vec();
    let body = k.fillet(block, &up, r).unwrap().bodies[0];
    let top: Vec<EdgeInfo> = k
        .edges(body)
        .unwrap()
        .into_iter()
        .filter(|e| (e.mid.z - h).abs() < 1e-9)
        .collect();
    assert_eq!(top.len(), 8);
    let ids: Vec<EdgeId> = top.iter().map(|e| e.id).collect();
    let shared = |f: &FaceId| top.iter().all(|e| e.faces.contains(&Some(*f)));
    // Each depth t of the 2 takes the strip t/2 wide inside the outline there.
    let outline = 2.0 * (w + l) - 8.0 * r + 2.0 * PI * r;
    let (across, down) = (1.0, 2.0);
    let want = down * (outline * across / 2.0 - PI * across * across / 3.0);
    for e in &top {
        let wall = e.faces.into_iter().flatten().find(|f| !shared(f)).unwrap();
        let opts = ChamferOpts::new(ChamferSpec::TwoDistances(down, across)).first_on(wall);
        let case = format!("{wall:?} named");
        chamfered(&mut k, body, &ids, &opts, (want, 1e-6), &case);
    }
}

/// The mouth's two edges cut by one tool along both: the tool's volume wasn't counted, so the
/// chamfer was refused for taking more than its tools hold.
#[test]
fn a_chain_cut_by_one_tool_takes_what_it_holds() {
    let mut k = NativeKernel::new();
    let start = Point3::new(0.0, -20.0, 0.0);
    let bar = cylinder(&mut k, start, Vector3::y(), (10.0, 40.0), 1.0);
    let drill = cylinder(&mut k, Point3::origin(), Vector3::z(), (5.0, 20.0), -1.0);
    let body = k.boolean(BoolOp::Subtract, bar, &[drill]).unwrap().bodies[0];
    let x = 10f64.powi(2) - 5f64.powi(2);
    let mouth = [5.0, -5.0].map(|y| k.edge_at(body, Point3::new(0.0, y, x.sqrt())));
    let mouth: Vec<EdgeId> = mouth.into_iter().map(Result::unwrap).collect();
    let before = k.mass_properties(body).unwrap().volume;
    let opts = ChamferOpts::new(ChamferSpec::EqualDistance(1.0));
    let out = blend::chamfer_tool(&mut k, body, &mouth, &opts)
        .unwrap()
        .bodies[0];
    let off = before - k.mass_properties(out).unwrap().volume;
    // (The tool measures round the faces: a little under the straight distances' 16.14.)
    assert!((off - 16.1).abs() < 0.1, "{off} mm³ off");
}

/// The crease round a ball sunk in a cone's side, filled by a straight cut at each distance:
/// rolled along it, the ball placing the contacts jumped to a second one on the far side of
/// the sphere at some sizes, and the tool built instead closed at some and not at others.
#[test]
fn the_crease_round_a_ball_in_a_cone_is_filled_at_every_size() {
    let mut k = NativeKernel::new();
    let (base, height, r) = (30.11021400610637, 50.0, 4.2613529165980735);
    let cone = k
        .primitive(&Primitive::Cone {
            base: Point3::origin(),
            axis: Vector3::z_axis(),
            base_radius: base,
            top_radius: 0.0,
            height,
        })
        .unwrap()
        .bodies[0];
    let centre = Point3::new(16.892574653137128, 0.0, 19.071058002194587);
    let ball = k.primitive(&Primitive::ball(centre, r)).unwrap().bodies[0];
    let body = k.boolean(BoolOp::Union, cone, &[ball]).unwrap().bodies[0];
    let crease: Vec<EdgeId> = k
        .edges(body)
        .unwrap()
        .into_iter()
        .filter(|e| {
            let side = base * (1.0 - e.mid.z / height);
            ((e.mid - centre).norm() - r).abs() < 1e-5
                && (e.mid.x.hypot(e.mid.y) - side).abs() < 1e-5
        })
        .map(|e| e.id)
        .collect();
    assert_eq!(crease.len(), 2);
    for (d, fill) in [
        (0.2, 0.465704),
        (0.6, 4.089540),
        (0.7, 5.526278),
        (0.81, 7.337325),
        (1.0, 11.007235),
        (2.0, 39.362941),
        (3.0, 74.807978),
    ] {
        let opts = ChamferOpts::new(ChamferSpec::EqualDistance(d));
        let case = format!("crease chamfered {d}");
        chamfered(&mut k, body, &crease, &opts, (-fill, 1e-5), &case);
    }
}

/// A loft from a bean, one closed spline, to its copy scaled by 0.6 ten up: the cone over the
/// bean from 25 up. Each rim chamfered 0.5. Points by the wall's seam were taken for off the
/// wall, so the chamfer was refused; and points by the chamfer, one long narrow face round the
/// bean's bends, were told on the wrong side of it.
#[test]
fn a_lofted_walls_rims_are_chamfered_past_its_seam() {
    let half = [
        (14.0, 5.0),
        (11.326237921249264, 6.247366990214522),
        (4.326237921249264, 3.563367158486492),
        (-4.326237921249264, 3.563367158486492),
        (-11.326237921249264, 6.247366990214522),
        (-14.0, 5.0),
        (-11.326237921249264, -3.157197046465049),
        (-4.326237921249264, -11.653537102235966),
        (4.326237921249264, -11.653537102235966),
        (11.326237921249264, -3.157197046465049),
    ];
    let bean = |scale: f64, z: f64| {
        let pole = |i: usize| {
            let (x, y) = half[i % half.len()];
            Point2::new(scale * x, scale * y)
        };
        Profile::new(
            Plane::xy(z),
            vec![Region {
                outer: Loop {
                    curves: vec![Curve2::Spline {
                        degree: 3,
                        knots: (0..17).map(f64::from).collect(),
                        poles: (0..13).map(pole).collect(),
                        weights: vec![],
                        source: None,
                    }],
                },
                holes: vec![],
                source: None,
            }],
        )
    };
    let mut k = NativeKernel::new();
    let loft = LoftSpec {
        body: BodyKind::Solid,
        sections: vec![
            LoftSection::Profile(bean(1.0, 0.0)),
            LoftSection::Profile(bean(0.6, 10.0)),
        ],
        start: LoftEnd::default(),
        end: LoftEnd::default(),
        source: 0,
    };
    let body = k.loft_with(&loft).unwrap().bodies[0];
    let opts = ChamferOpts::new(ChamferSpec::EqualDistance(0.5));
    for (z, want) in [(0.0, 8.277251), (10.0, 5.001697)] {
        let rim: Vec<EdgeId> = k
            .edges(body)
            .unwrap()
            .into_iter()
            .filter(|e| (e.mid.z - z).abs() < 1e-9)
            .map(|e| e.id)
            .collect();
        assert_eq!(rim.len(), 1);
        let case = format!("rim at {z}");
        let out = chamfered(&mut k, body, &rim, &opts, (want, 1e-5), &case);
        if z == 0.0 {
            // Outside the cut, from a hair off it to past its width.
            let off = [
                [-3.085279835711497, -10.90040885326392, 0.08388375249769076],
                [4.116807566632253, -9.95629013688104, 0.42263575249769136],
                [-2.271314991961497, -10.887605926880747, 0.3258037524976908],
                [-5.770155323992747, -8.875191841331976, 0.40791575249769096],
            ]
            .map(Point3::from);
            let sides = k.classify_many(out, &off, 1e-7).unwrap();
            assert!(sides.iter().all(|s| *s == PointClass::Outside), "{sides:?}");
        }
    }
}
