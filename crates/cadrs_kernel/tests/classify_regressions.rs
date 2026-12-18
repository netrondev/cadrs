//! Point classification against bodies that once gave the wrong answer.

use cadrs_kernel::PointClass;
use cadrs_kernel::native::classify;
use cadrs_kernel::native::math::*;
use cadrs_kernel::native::{bodyio, topo::Body};

fn polys(b: &Body) -> Vec<Vec<Vec<P2>>> {
    b.faces
        .iter()
        .map(|f| classify::face_polygons(b, f))
        .collect()
}

/// The blend tool of OCCT's `tolblend_simple/C9` (two B-spline faces, a third surface and two
/// planes): a point 0.29 behind its nearest faces is inside, though the first ray from it
/// counts an even number of crossings (one missed near a face's boundary). Regression: the
/// small piece of the box face it lies on was kept by the blend's subtraction.
#[test]
fn inside_the_tolblend_c9_tool() {
    let b = bodyio::read(include_bytes!("data/blend_tool_tolblend_c9.body")).unwrap();
    let p = P3::new(490.4947963950842, 3.3560290826370736, 26.104651656457563);
    assert_eq!(
        classify::classify_point(&b, &polys(&b), &p, 1e-6),
        PointClass::Inside
    );
}

/// A plate with a hole of radius 100 bored through it: a point of the hole a tenth of a micron
/// in from its wall is off the plate's top face, and one as far into the wall on it. The face
/// tests points against its loops as polygons, the hole's circle stepped in 805 chords a half
/// turn, which run up to 1.9e-4 inside it: a point between the circle and a chord was taken
/// for one of the face.
#[test]
fn beside_a_wide_holes_wall() {
    use cadrs_kernel::native::NativeKernel;
    use cadrs_kernel::{BoolOp, Kernel, Primitive};
    use nalgebra::{Point3, Vector3};
    let mut k = NativeKernel::new();
    let plate = k
        .primitive(&Primitive::block(
            Point3::new(-200.0, -200.0, 0.0),
            Point3::new(200.0, 200.0, 10.0),
        ))
        .unwrap()
        .first()
        .unwrap();
    let rod = k
        .primitive(&Primitive::cylinder(
            Point3::new(0.0, 0.0, -5.0),
            Vector3::z(),
            100.0,
            20.0,
        ))
        .unwrap()
        .first()
        .unwrap();
    let bored = k
        .boolean(BoolOp::Subtract, plate, &[rod])
        .unwrap()
        .first()
        .unwrap();
    let b = k.get(bored).unwrap();
    // The plate's top: the flat face at z = 10, the hole's circle one of its loops.
    let top = b
        .faces
        .iter()
        .find(|f| f.loops.len() == 2 && (f.surf.eval(0.0, 0.0).z - 10.0).abs() < 1e-9)
        .expect("the top face");
    let kept = classify::face_polygons_kept(b, top);
    let sampled = classify::face_polygons(b, top);
    let step = std::f64::consts::PI / 805.0;
    let mut were_wrong = 0;
    for i in 0..400 {
        // (Across the chords, wherever the circle's halves start.)
        let a = i as f64 * 0.05 * step;
        for (r, want) in [
            (100.0 - 1e-4, classify::InFace::Outside),
            (100.0 + 1e-4, classify::InFace::Inside),
        ] {
            let (u, v) = top
                .surf
                .project(&P3::new(r * a.cos(), r * a.sin(), 10.0), None);
            let uv = P2::new(u, v);
            assert_eq!(
                classify::in_face_boxed(&kept.0, &kept.1, &top.surf, uv, 1e-7),
                want,
                "at {a} rad, radius {r}"
            );
            if classify::in_face(&sampled, &top.surf, uv, 1e-7) != want {
                were_wrong += 1;
            }
        }
    }
    assert!(were_wrong > 0, "the polygons alone have every point right");
}

/// The same beside a slanted hole's wall: its rim on the plate's top is an ellipse, stepped in
/// chords like a circle, and a point between the two is asked of the ellipse itself.
#[test]
fn beside_a_slanted_holes_wall() {
    use cadrs_kernel::native::NativeKernel;
    use cadrs_kernel::native::curve::Curve;
    use cadrs_kernel::{BoolOp, Kernel, Primitive};
    use nalgebra::{Point3, Vector3};
    let mut k = NativeKernel::new();
    let plate = k
        .primitive(&Primitive::block(
            Point3::new(-300.0, -300.0, 0.0),
            Point3::new(300.0, 300.0, 10.0),
        ))
        .unwrap()
        .first()
        .unwrap();
    let lean = Vector3::new(1.0, 0.0, 1.0).normalize();
    let rod = k
        .primitive(&Primitive::cylinder(
            Point3::origin() - lean * 300.0,
            lean,
            100.0,
            600.0,
        ))
        .unwrap()
        .first()
        .unwrap();
    let bored = k
        .boolean(BoolOp::Subtract, plate, &[rod])
        .unwrap()
        .first()
        .unwrap();
    let b = k.get(bored).unwrap();
    let top = b
        .faces
        .iter()
        .find(|f| f.loops.len() == 2 && (f.surf.eval(0.0, 0.0).z - 10.0).abs() < 1e-9)
        .expect("the top face");
    assert!(
        top.loops
            .iter()
            .flatten()
            .any(|c| matches!(c.pc, Curve::Ellipse { .. })),
        "the rim is an ellipse on the plate"
    );
    let kept = classify::face_polygons_kept(b, top);
    let sampled = classify::face_polygons(b, top);
    // The rim: the wall's points at z = 10, (10 + 100√2 cos t, 100 sin t).
    let (a, c) = (100.0 * 2f64.sqrt(), 100.0);
    let mut were_wrong = 0;
    for i in 0..800 {
        let t = 0.3 + i as f64 * 0.05 * std::f64::consts::PI / 805.0;
        for (s, want) in [
            (1.0 - 1e-6, classify::InFace::Outside),
            (1.0 + 1e-6, classify::InFace::Inside),
        ] {
            let p = P3::new(10.0 + s * a * t.cos(), s * c * t.sin(), 10.0);
            let (u, v) = top.surf.project(&p, None);
            let uv = P2::new(u, v);
            assert_eq!(
                classify::in_face_boxed(&kept.0, &kept.1, &top.surf, uv, 1e-7),
                want,
                "at {t} rad, {s} of the rim"
            );
            if classify::in_face(&sampled, &top.surf, uv, 1e-7) != want {
                were_wrong += 1;
            }
        }
    }
    assert!(were_wrong > 0, "the polygons alone have every point right");
}

/// Two balls' common part: each ball is turned so the circle they meet in is one of its
/// latitudes, whose p-curve is a straight line in the sphere's (u, v), exact, where a circle
/// about another line had to be fitted. The lens is two caps, each of height r − d/2.
#[test]
fn two_balls_meet_in_a_latitude_of_each() {
    use cadrs_kernel::native::NativeKernel;
    use cadrs_kernel::native::curve::Curve;
    use cadrs_kernel::{BoolOp, Kernel, Primitive};
    use nalgebra::{Point3, Vector3};
    let mut k = NativeKernel::new();
    let ball = |k: &mut NativeKernel, c: Point3<f64>| {
        k.primitive(&Primitive::ball(c, 5.0))
            .unwrap()
            .first()
            .unwrap()
    };
    // (Aslant of every axis: neither ball's own poles are on the line of centres.)
    let d = Vector3::new(3.0, 4.0, 5.0).normalize() * 6.0;
    let (a, b) = (
        ball(&mut k, Point3::origin()),
        ball(&mut k, Point3::origin() + d),
    );
    let lens = k
        .boolean(BoolOp::Intersect, a, &[b])
        .unwrap()
        .first()
        .unwrap();
    let body = k.get(lens).unwrap();
    assert!(body.check().is_empty(), "{:?}", body.check());
    assert_eq!(body.faces.len(), 2);
    for f in &body.faces {
        for c in f.loops.iter().flatten() {
            assert!(
                !matches!(c.pc, Curve::Nurbs(_)),
                "a fitted p-curve on a face of the lens"
            );
        }
    }
    let h: f64 = 5.0 - 3.0;
    let want = 2.0 * std::f64::consts::PI * h * h * (3.0 * 5.0 - h) / 3.0;
    let v = k.mass_properties(lens).unwrap().volume;
    assert!((v - want).abs() < 1e-9 * want, "{v} for {want}");
}

/// A cylinder's top cut aslant and its rim rounded: a ray's search from a cell's middle (where
/// neither of its triangles holds the ray) ran on past the round's range onto its continuation,
/// which passes the ray at the round's own crossing, and the crossing kept was the one off the
/// face: nine points under the round came out outside.
#[test]
fn under_a_round_on_a_slant_cut_rim() {
    use cadrs_kernel::*;
    use nalgebra::{Matrix3, Point3, Vector3};
    let mut k = DefaultKernel::new();
    let cyl = k
        .primitive(&Primitive::Cylinder {
            base: Point3::origin(),
            axis: Vector3::z_axis(),
            radius: 4.084242604102311,
            height: 13.183014172584503,
        })
        .unwrap()
        .bodies[0];
    let s = 32.67394083281849;
    let block = k
        .primitive(&Primitive::Box {
            min: Point3::origin(),
            max: Point3::new(s, s, s / 2.0),
        })
        .unwrap()
        .bodies[0];
    let (x, z) = (
        Vector3::new(0.9605181823122723, 0.0, -0.27821721989756215),
        Vector3::new(0.27821721989756215, 0.0, 0.9605181823122723),
    );
    let r = Matrix3::from_columns(&[x, Vector3::y(), z]);
    let o = Vector3::new(-15.691957128858773, -16.336970416409244, 14.545226490802097);
    let block = k.transform_affine(block, r, o).unwrap().bodies[0];
    let cut = k.boolean(BoolOp::Subtract, cyl, &[block]).unwrap().bodies[0];
    let at = Point3::new(2.7765620604651904, -2.9952864259615843, 9.1957597559725);
    let rim = k
        .edges(cut)
        .unwrap()
        .into_iter()
        .map(|e| {
            let d = k
                .min_distance(&DistanceTarget::Point(at), &DistanceTarget::Edge(cut, e.id))
                .unwrap()
                .distance;
            (d, e.id)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap()
        .1;
    let spec = FilletSpec {
        ride_rims: true,
        ..FilletSpec::radius(0.31453225356895753)
    };
    let b = k.fillet_with(cut, &[rim], &spec).unwrap().bodies[0];
    let inside = [
        [-2.7666122842903746, -2.6365739861004274, 10.767671371233416],
        [-3.322634653088672, -2.162941963549372, 10.761894252154383],
        [-1.708075155042999, -3.6382238307266497, 10.313946094736178],
        [-1.329364809474861, -3.612107143265705, 10.32257605969253],
        [-3.3051265100677436, -2.1399309161917897, 10.77638789839884],
        [-2.3703526861880335, -3.1071838861800836, 10.546400359432461],
        [-3.3000583634037906, -2.0969769611243017, 10.833396240293705],
        [-2.77905228064735, -2.7662028862148094, 10.665249604439248],
        [-2.361598614677569, -3.0872409784701786, 10.598577485912507],
    ];
    let outside = [[-2.3800282389101253, -3.674885600364445, 10.119280656633988]];
    let pts: Vec<Point3<f64>> = inside
        .iter()
        .chain(&outside)
        .map(|&p| Point3::from(p))
        .collect();
    let got = k.classify_many(b, &pts, 1e-7).unwrap();
    for (i, (p, c)) in pts.iter().zip(&got).enumerate() {
        let want = if i < inside.len() {
            PointClass::Inside
        } else {
            PointClass::Outside
        };
        assert_eq!(*c, want, "at {p:?}");
    }
}

/// Solids turned from a profile of conic arcs (rational quadratic quarters, weight 1/√2), in a
/// frame turned off the axes: the arcs are taken for the ellipses they are, so the faces are
/// surfaces of revolution with an ellipse for their meridian. A spheroid with its axis along
/// the turn (oblate and prolate) and a ring of elliptic section about it (an elliptic torus):
/// each point of a grid through the solid is classified as the implicit equation has it, and the
/// volume is the closed form ((4/3)π a² c; Pappus, 2πR · πab). Regression: rays found no hit
/// on a meridian with no parameter range (a grid over ±1000 of a periodic curve's parameter),
/// and a spheroid's ray equation, squared out, has only double roots.
#[test]
fn points_in_solids_turned_from_elliptic_arcs() {
    use cadrs_kernel::{Axis, Curve2, DefaultKernel, Kernel, Loop, Plane, Profile, RevolveSpec};
    use nalgebra::{Point2, Point3, Rotation3, Unit, Vector3};
    use std::f64::consts::{FRAC_1_SQRT_2, PI};
    let rot = Rotation3::from_euler_angles(0.7, -0.4, 1.9);
    let (fx, fy, fz) = (rot * Vector3::x(), rot * Vector3::y(), rot * Vector3::z());
    let at = Point3::new(-4.9, -1.6, 4.7);
    let quarter = |c: (f64, f64), from: (f64, f64), corner: (f64, f64), to: (f64, f64)| {
        let p = |q: (f64, f64)| Point2::new(c.0 + q.0, c.1 + q.1);
        Curve2::Spline {
            degree: 2,
            knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            poles: vec![p(from), p(corner), p(to)],
            weights: vec![1.0, FRAC_1_SQRT_2, 1.0],
            source: None,
        }
    };
    // (ring radius R, semi-axis a out from the axis, semi-axis c along it): R = 0 is a spheroid,
    // its profile the half ellipse right of the axis closed by the axis.
    for (big, a, c) in [(0.0, 6.0, 3.0), (0.0, 3.0, 6.0), (8.0, 2.0, 3.0)] {
        let mut k = DefaultKernel::new();
        let o = (big, 0.0);
        let mut edges = vec![
            quarter(o, (0.0, -c), (a, -c), (a, 0.0)),
            quarter(o, (a, 0.0), (a, c), (0.0, c)),
        ];
        if big > 0.0 {
            edges.push(quarter(o, (0.0, c), (-a, c), (-a, 0.0)));
            edges.push(quarter(o, (-a, 0.0), (-a, -c), (0.0, -c)));
        } else {
            edges.push(Curve2::Line {
                a: Point2::new(0.0, c),
                b: Point2::new(0.0, -c),
                source: None,
            });
        }
        let plane = Plane {
            origin: at,
            x_dir: Unit::new_normalize(fx),
            normal: Unit::new_normalize(-fy),
        };
        let axis = Axis {
            origin: at,
            dir: Unit::new_normalize(fz),
        };
        let profile = Profile::of(plane, vec![Loop::new(edges)]);
        let b = k
            .revolve_with(&profile, &RevolveSpec::solid(axis, None))
            .unwrap()
            .bodies[0];
        let want = if big > 0.0 {
            2.0 * PI * big * PI * a * c
        } else {
            4.0 / 3.0 * PI * a * a * c
        };
        let got = k.mass_properties(b).unwrap().volume;
        assert!(
            (got - want).abs() < 1e-9 * want,
            "({big}, {a}, {c}): volume {got}, not {want}"
        );
        let reach = big + a;
        let steps = 11;
        let mut wrong = Vec::new();
        for i in 0..=steps {
            for j in 0..=steps {
                for l in 0..=steps {
                    let s = |n: usize, h: f64| -1.1 * h + 2.2 * h * n as f64 / steps as f64;
                    let (x, y, z) = (s(i, reach), s(j, reach), s(l, c));
                    let rho = (x * x + y * y).sqrt();
                    let f = ((rho - big) / a).powi(2) + (z / c).powi(2) - 1.0;
                    // (Points on the surface, to the grid's rounding, go either way.)
                    if f.abs() < 1e-6 {
                        continue;
                    }
                    let p = at + fx * x + fy * y + fz * z;
                    let inside = k.classify(b, p, 1e-7).unwrap() == PointClass::Inside;
                    if inside != (f < 0.0) {
                        wrong.push((x, y, z));
                    }
                }
            }
        }
        assert!(
            wrong.is_empty(),
            "({big}, {a}, {c}): {} points wrong, as {:?}",
            wrong.len(),
            &wrong[..wrong.len().min(3)]
        );
    }
}

/// A cylinder under a cap of a ball (a turned meridian), its foot's rim rounded and then its
/// top's by more than the cap's radius reaches in: the top's round is the outer side of a
/// spindle torus (ring 0.36, tube 5.18). Points are classified against the meridian turned.
/// Regression: a root of the torus's quartic's slope far from any crossing, a few Newton steps
/// from one, stopped short of it and was counted beside it, and a ray's parity flipped: a
/// quarter of the points inside read outside.
#[test]
fn points_under_a_spindle_round_on_a_capped_cylinder() {
    use cadrs_kernel::native::NativeKernel;
    use cadrs_kernel::*;
    use nalgebra::{Point2, Point3, Unit, Vector3};
    let (big, h): (f64, f64) = (5.545475116897177, 6.957253680456408);
    let (cap_c, cap_r): (f64, f64) = (-2.63154784057605, 11.076886244874059);
    let (ra, rb) = (1.3556742881728994, 5.184968104178078);
    let top = cap_c + cap_r;
    let start = (h - cap_c).atan2(big);
    let mut k = NativeKernel::new();
    let plane = Plane {
        origin: Point3::origin(),
        x_dir: Vector3::x_axis(),
        normal: Unit::new_normalize(-Vector3::y()),
    };
    let edges = vec![
        Curve2::Line {
            a: Point2::new(0.0, 0.0),
            b: Point2::new(big, 0.0),
            source: None,
        },
        Curve2::Line {
            a: Point2::new(big, 0.0),
            b: Point2::new(big, h),
            source: None,
        },
        Curve2::Arc {
            center: Point2::new(0.0, cap_c),
            radius: cap_r,
            start_angle: start,
            sweep: std::f64::consts::FRAC_PI_2 - start,
            source: None,
        },
        Curve2::Line {
            a: Point2::new(0.0, top),
            b: Point2::new(0.0, 0.0),
            source: None,
        },
    ];
    let axis = Axis {
        origin: Point3::origin(),
        dir: Vector3::z_axis(),
    };
    let b = k
        .revolve_with(
            &Profile::of(plane, vec![Loop::new(edges)]),
            &RevolveSpec::solid(axis, None),
        )
        .unwrap()
        .bodies[0];
    let rim = |k: &NativeKernel, b, z: f64| -> Vec<EdgeId> {
        k.edges(b)
            .unwrap()
            .iter()
            .filter(|e| (e.mid.z - z).abs() < 1e-6 && (e.mid.x.hypot(e.mid.y) - big).abs() < 1e-6)
            .map(|e| e.id)
            .collect()
    };
    let foot = rim(&k, b, 0.0);
    let b = k.fillet(b, &foot, ra).unwrap().bodies[0];
    let head = rim(&k, b, h);
    let b = k.fillet(b, &head, rb).unwrap().bodies[0];
    // The meridian's depth at (ρ, z): the cap, the wall, the foot's round and the top's round
    // (centre 0.36 out, as far below the rim as the round is under the cap there).
    let foot_c = (big - ra, ra);
    let top_c = {
        let x = big - rb;
        (x, cap_c + ((cap_r - rb).powi(2) - x * x).sqrt())
    };
    let depth = |rho: f64, z: f64| {
        let mut d = z.min(big - rho).min(cap_r - rho.hypot(z - cap_c));
        if rho > foot_c.0 && z < foot_c.1 {
            d = d.min(ra - (rho - foot_c.0).hypot(z - foot_c.1));
        }
        let a = (z - top_c.1).atan2(rho - top_c.0);
        let cap_a = (top_c.1 - cap_c).atan2(top_c.0);
        if z > top_c.1 && a < cap_a {
            d = d.min(rb - (rho - top_c.0).hypot(z - top_c.1));
        }
        d
    };
    let n = 14;
    let mut wrong = Vec::new();
    for i in 0..n {
        for j in 0..n {
            let (rho, z) = (
                big * (i as f64 + 0.5) / n as f64,
                top * (j as f64 + 0.5) / n as f64,
            );
            let want = depth(rho, z);
            if want.abs() < 1e-4 {
                continue;
            }
            for turn in 0..3 {
                let a = 0.7 + 2.1 * turn as f64;
                let p = Point3::new(rho * a.cos(), rho * a.sin(), z);
                let got = k.classify(b, p, 1e-7).unwrap();
                if (got == PointClass::Inside) != (want > 0.0) {
                    wrong.push(p);
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} points placed wrongly, e.g. {:?}",
        wrong.len(),
        &wrong[..wrong.len().min(3)]
    );
}
