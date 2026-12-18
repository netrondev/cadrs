//! Booleans the brep-conformance suite found wrong, each reduced to what went wrong.

use cadrs_kernel::native::curve::Curve;
use cadrs_kernel::native::math::*;
use cadrs_kernel::native::nurbs::{NurbsCurve, hom};
use cadrs_kernel::native::ssi;
use cadrs_kernel::native::surface::Surface;

/// A closed uniform cubic B-spline through the given poles (the first three repeated at the end),
/// at height `z`, clamped as a sketch's spline becomes.
fn closed_spline(poles: &[[f64; 2]], z: f64) -> NurbsCurve {
    let mut ps: Vec<[f64; 2]> = poles.to_vec();
    ps.extend_from_slice(&poles[..3]);
    let knots: Vec<f64> = (0..ps.len() + 4).map(|i| i as f64).collect();
    let cps = ps
        .iter()
        .map(|p| hom(&P3::new(p[0], p[1], z), 1.0))
        .collect();
    NurbsCurve::new(3, knots, cps).unwrap().clamped()
}

const A: [[f64; 2]; 12] = [
    [2.8018606634132044, 0.0],
    [2.5679439377342153, 1.4826031237147164],
    [1.3797557534071818, 2.3898070669367133],
    [1.7075139842222685e-16, 2.7885819575262127],
    [-1.4780206476942437, 2.5600068564422913],
    [-1.682133032855744, 0.9711799593320253],
    [-2.7901858576617413, 3.416992179611664e-16],
    [-2.179280367485408, -1.258208106807366],
    [-1.1510099528952042, -1.9936077184319516],
    [-4.884311554764415e-16, -2.658895369214516],
    [1.2701435258423606, -2.1999531196636415],
    [2.157623321111984, -1.24570440525382],
];

const B: [[f64; 2]; 12] = [
    [2.787863030624791, 0.2797193229968888],
    [2.407101578874299, 1.7315629006118713],
    [1.1342801170874393, 2.515613716813649],
    [-0.2783936644195419, 2.7746506629577325],
    [-1.726210931940638, 2.399661634166511],
    [-1.7706855877622671, 0.7983950168454287],
    [-2.7762465502732736, -0.2785537872500318],
    [-2.0427818288012913, -1.469487311977332],
    [-0.946231027422643, -2.0985572399622465],
    [0.26544660921511426, -2.645611967406898],
    [1.4834269351129363, -2.062159749665019],
    [2.271207118515926, -1.0240781639492509],
];

/// A spline crossing the side of a prism of another spline crosses it at as many points as the
/// two profiles cross in the plane.
#[test]
fn spline_edge_crosses_spline_prism_side() {
    let b = B;
    let pa = closed_spline(&A, 0.0);
    let eb = closed_spline(&b, 1.75);
    let surf = Surface::Extrusion {
        c: Curve::Nurbs(pa.clone().into()),
        d: V3::new(0.0, 0.0, 1.0),
    };
    let (lo, hi) = eb.range();
    let ts = ssi::curve_surface(&Curve::Nurbs(eb.clone().into()), lo, hi, &surf);
    eprintln!("{ts:?}");
    for t in &ts {
        assert!(surf.distance(&eb.point(*t)) < 1e-7);
    }
    assert_eq!(ts.len(), 8, "{ts:?}");
}

/// The nearest point of a clamped closed spline to a point on it just before its end.
#[test]
fn closest_near_the_end_of_a_closed_spline() {
    let e: [[f64; 2]; 14] = [
        [2.345981289851668, 1.526211944530817],
        [2.052024345262844, 2.0285106797790062],
        [1.3763528769849425, 3.0137924114891335],
        [-0.4545393949609349, 3.161390932742787],
        [-2.338932594938957, 2.69927210693947],
        [-3.0122917155283857, 0.884488652137896],
        [-3.6998837590899942, -1.0863838924612148],
        [-2.7780441672349623, -3.2060338757470377],
        [-0.6175023034761249, -4.294822857598472],
        [1.581694135861133, -3.463427049607789],
        [2.662651351150616, -1.7111821191890315],
        [3.1400945445178894, 0.0],
        [2.6399382344404927, 1.023913209282628],
        [2.345981289851668, 1.526211944530817],
    ];
    let knots = vec![
        3.0, 3.0, 3.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 14.0, 14.0,
        14.0,
    ];
    let z = 3.438136172363456;
    let cps = e
        .iter()
        .map(|p| hom(&P3::new(p[0], p[1], z), 1.0))
        .collect();
    let c = Curve::Nurbs(NurbsCurve::new(3, knots, cps).unwrap().into());
    let p = P3::new(2.4306797909570745, 1.3787891119194988, z);
    let t = c.closest(&p, 3.0, 14.0);
    eprintln!("t {t} off {:e}", (c.point(t) - p).norm());
    for k in 0..=20 {
        let s = 13.0 + k as f64 * 0.05;
        eprintln!("  {s} {:e}", (c.point(s) - p).norm());
    }
    assert!((c.point(t) - p).norm() < 1e-6);
}

/// A closed curve on the side of a prism on a closed spline outline, round it once from its
/// seam: its p-curve runs the outline's whole range, seam to seam, not back to its start (the
/// extrusion is closed in u without being periodic, like a closed B-spline surface).
#[test]
fn pcurve_round_a_closed_spline_prism() {
    let pa = closed_spline(&A, 0.0);
    let surf = Surface::Extrusion {
        c: Curve::Nurbs(pa.clone().into()),
        d: V3::new(0.0, 0.0, 1.0),
    };
    assert_eq!(
        cadrs_kernel::native::pcurve::closed_periods(&surf),
        [Some(12.0), None]
    );
    // The outline with its poles lifted unevenly: on the side, its height varying.
    let mut lifted = pa.clone();
    let n = lifted.cps.len();
    for (i, h) in lifted.cps.iter_mut().enumerate() {
        h.z = h.w * (1.0 + 0.5 * ((i * 7 % n) as f64 / n as f64));
    }
    // (Its ends one point.)
    let z0 = lifted.cps[0].z;
    lifted.cps[n - 1].z = z0;
    let c = Curve::Nurbs(lifted.into());
    let (lo, hi) = pa.range();
    for near in [None, Some(P2::new(lo, 1.0)), Some(P2::new(hi, 1.0))] {
        let pc = cadrs_kernel::native::pcurve::pcurve(&surf, &c, lo, hi, near);
        let (s, e) = (pc.point(lo), pc.point(hi));
        assert!(
            (s.x - lo).abs() < 1e-7 && (e.x - hi).abs() < 1e-7,
            "{s:?} {e:?}"
        );
        for k in 0..=40 {
            let t = lo + (hi - lo) * k as f64 / 40.0;
            let q = pc.point(t);
            assert!((surf.eval(q.x, q.y) - c.point(t)).norm() < 1e-8);
        }
    }
}

/// A ball shaved by a box whose face lies a hair below its top: the cap, 7.8 µm high and 22 µm
/// across, is a solid of its own volume, not dropped as empty by the ball's size.
#[test]
fn cap_shaved_off_a_ball() {
    use cadrs_kernel::{BoolOp, DefaultKernel, Kernel, Primitive};
    use nalgebra::{Point3, Unit, Vector3};
    let r = 7.758466922627455;
    let z0 = 7.7584591641605325;
    let mut k = DefaultKernel::new();
    let ball = k
        .primitive(&Primitive::Sphere {
            center: Point3::origin(),
            radius: r,
            axis: Unit::new_normalize(Vector3::z()),
            seam: Unit::new_normalize(Vector3::x()),
        })
        .unwrap()
        .bodies[0];
    let block = k
        .primitive(&Primitive::Box {
            min: Point3::new(-23.0, -23.0, z0),
            max: Point3::new(23.0, 23.0, z0 + 15.0),
        })
        .unwrap()
        .bodies[0];
    let cap = k.boolean(BoolOp::Intersect, ball, &[block]).unwrap().bodies[0];
    let h = r - z0;
    let exact = std::f64::consts::PI * h * h * (3.0 * r - h) / 3.0;
    let v = k.mass_properties(cap).unwrap().volume;
    assert!((v - exact).abs() < 1e-6 * exact, "{v:e} against {exact:e}");
}

/// A lemon (an arc turned about its chord, a spindle torus's inner part) with a slab cutting
/// just below its tip: the plane meets the torus in a circle round the far side of its axis
/// (radius rmaj − w < 0), which is the cap's rim at |rmaj − w|. Its volume is
/// π ∫ (√(25 − z²) − 3)² dz over the cap.
#[test]
fn a_lemons_tip_cut_off_by_a_slab() {
    use cadrs_kernel::*;
    use nalgebra::{Point2, Point3, Vector3};
    let half = Profile::of(
        Plane::xz(0.0),
        vec![Loop::new(vec![
            Curve2::Arc {
                center: Point2::new(-3.0, 0.0),
                radius: 5.0,
                start_angle: -0.8f64.asin(),
                sweep: 2.0 * 0.8f64.asin(),
                source: None,
            },
            Curve2::line([0.0, 4.0], [0.0, -4.0]),
        ])],
    );
    // ∫ (√(25 − z²) − 3)² dz
    let f = |z: f64| {
        34.0 * z
            - z * z * z / 3.0
            - 6.0 * (0.5 * z * (25.0 - z * z).sqrt() + 12.5 * (z / 5.0).asin())
    };
    for depth in [0.5, 0.01] {
        let mut k = DefaultKernel::new();
        let axis = Axis::new(Point3::origin(), Vector3::z());
        let lemon = k
            .revolve_with(&half, &RevolveSpec::solid(axis, None))
            .unwrap()
            .first()
            .unwrap();
        let slab = k
            .primitive(&Primitive::block(
                Point3::new(-9.0, -9.0, 4.0 - depth),
                Point3::new(9.0, 9.0, 9.0),
            ))
            .unwrap()
            .first()
            .unwrap();
        let cap = k.boolean(BoolOp::Intersect, lemon, &[slab]).unwrap();
        assert_eq!(cap.bodies.len(), 1, "at depth {depth}");
        let v = k.mass_properties(cap.bodies[0]).unwrap().volume;
        let exact = std::f64::consts::PI * (f(4.0) - f(4.0 - depth));
        assert!(
            (v - exact).abs() < 1e-6 * exact,
            "at depth {depth}: {v:e} against {exact:e}"
        );
    }
}

/// A 4 × 4 × 3 key in its own pocket of a block, moved 2 µm (twice the point tolerance) across
/// the pocket's side: it shares a sliver 2 µm × 4 × 3 with the block, whichever operand comes
/// first. The key's sides are not snapped onto the pocket's (they lie apart all over, past every
/// distance the boolean takes as one); the key's strips beside the pocket's faces, 2 µm wide,
/// are inside the block, not on the faces their middles lie a micron from; and the stubs of the
/// key's top edges past the pocket's corners imprint the block's top.
#[test]
fn a_key_moved_two_microns_across_its_pocket_shares_a_sliver() {
    use cadrs_kernel::*;
    use nalgebra::{Matrix3, Point3, Vector3};
    type F = [f64; 3];
    // (The block's frame; the pocket's and the key's corners, the key's 2 µm along gx; gx, gy.)
    let cases: [(F, F, F, F, F, F, F, F); 2] = [
        (
            [-1.8624911776890278, 6.104857767615691, -10.002023612633252],
            [0.28702073894376445, 0.11383524559688055, 0.9511364950815804],
            [-0.2708990313956219, -0.9427370124981362, 0.1945781078513263],
            [
                0.9188214245461896,
                -0.31350990754039393,
                -0.23974721618597417,
            ],
            [1.5206994949996329, 2.6831896764385803, -5.074855159616876],
            [1.520699721235104, 2.683188930869997, -5.074853317622034],
            [0.11311773564047067, -0.3727842917161288, 0.9209974211328046],
            [
                -0.37811581252108895,
                -0.8733518247096741,
                -0.3070586631212332,
            ],
        ),
        (
            [-4.685129190634159, 4.398948128703276, -7.080659152588798],
            [
                -0.26441216581114135,
                -0.5990118946440568,
                0.7558246864491783,
            ],
            [0.8902061498709832, 0.14987056915865216, 0.43019974806122596],
            [-0.3709706421038489, 0.7865898312176424, 0.49361647067542125],
            [-4.281802503731373, 4.092922801160618, -0.21229277470232333],
            [-4.281802071500529, 4.092921913512151, -0.21229103537581673],
            [0.2161154222733799, -0.4438242333514749, 0.8696632533030094],
            [
                0.9031472232989795,
                0.42929766749305376,
                -0.005348432701902106,
            ],
        ),
    ];
    for (o, x, y, z, po, ko, gx, gy) in cases {
        let mut k = DefaultKernel::new();
        let mut framed = |o: F, x: F, y: F, s: F| {
            let b = k
                .primitive(&Primitive::Box {
                    min: Point3::origin(),
                    max: Point3::new(s[0], s[1], s[2]),
                })
                .unwrap()
                .bodies[0];
            let r = Matrix3::from_columns(&[Vector3::from(x), Vector3::from(y), Vector3::from(z)]);
            k.transform_affine(b, r, Vector3::from(o)).unwrap().bodies[0]
        };
        let block = framed(o, x, y, [12.0, 12.0, 6.0]);
        let pocket = framed(po, gx, gy, [4.0, 4.0, 3.0]);
        let key = framed(ko, gx, gy, [4.0, 4.0, 3.0]);
        let held = k
            .boolean(BoolOp::Subtract, block, &[pocket])
            .unwrap()
            .bodies[0];
        let s = 2e-6;
        for (x, y) in [(held, key), (key, held)] {
            let r = k.boolean(BoolOp::Intersect, x, &[y]).unwrap();
            assert_eq!(r.bodies.len(), 1);
            let m = k.mass_properties(r.bodies[0]).unwrap();
            assert!(
                (m.volume - 12.0 * s).abs() < 1e-3 * 12.0 * s,
                "volume {:e}",
                m.volume
            );
            let area = 24.0 + 14.0 * s;
            assert!(
                (m.surface_area - area).abs() < 1e-6,
                "area {}",
                m.surface_area
            );
        }
    }
}

/// Coaxial cylinders whose radii differ by 1.99 µm (just under twice the point tolerance), the
/// wider one lower and shorter: every boolean of the two is the closed form's. The seam vertex of
/// the wider one's top rim lies 2 µm out from the circle its top plane cuts the narrower one's
/// side in, and is not on it (it was, and the circle cut neither face).
#[test]
fn coaxial_cylinders_two_microns_apart_in_radius() {
    use cadrs_kernel::*;
    use nalgebra::{Point3, Unit, Vector3};
    let (za, ha, ra) = (1.094515280344444, 7.770873191170258, 1.985751962378047);
    let (zb, hb, rb) = (0.18257992047726834, 5.4906672938192385, 1.9857539481300095);
    let mut k = DefaultKernel::new();
    let mut c = |z: f64, h: f64, r: f64| {
        k.primitive(&Primitive::Cylinder {
            base: Point3::new(0.0, 0.0, z),
            axis: Unit::new_normalize(Vector3::z()),
            radius: r,
            height: h,
        })
        .unwrap()
        .bodies[0]
    };
    let (a, b) = (c(za, ha, ra), c(zb, hb, rb));
    let pi = std::f64::consts::PI;
    let (va, vb) = (pi * ra * ra * ha, pi * rb * rb * hb);
    let both = pi * ra * ra * (zb + hb - za);
    for (op, x, y, want) in [
        (BoolOp::Intersect, a, b, both),
        (BoolOp::Intersect, b, a, both),
        (BoolOp::Union, a, b, va + vb - both),
        (BoolOp::Subtract, a, b, va - both),
        (BoolOp::Subtract, b, a, vb - both),
    ] {
        let r = k.boolean(op, x, &[y]).unwrap();
        let v: f64 = r
            .bodies
            .iter()
            .map(|b| k.mass_properties(*b).unwrap().volume)
            .sum();
        assert!(
            (v - want).abs() < 1e-9 * want.max(1.0),
            "{op:?}: {v} against {want}"
        );
    }
}

#[test]
fn cylinder_crossing_through_a_node_is_fitted_between_corners() {
    // The suite's calibration: a cylinder of radius 1.5 across one of radius 2 whose side it
    // just reaches, so their curve crosses itself where they touch. Fitted through that node as
    // one loop it took 15 000 points (a cubic rings round a corner); each branch closing at the
    // node takes a few hundred. The volume is ∫ 2√(4 − y²) · 2√(2.25 − (y − 0.5)²) dy.
    use cadrs_kernel::*;
    use nalgebra::{Point3, Unit, Vector3};
    let mut k = DefaultKernel::default();
    let cyl = |k: &mut DefaultKernel, base: Point3<f64>, axis: Vector3<f64>, radius: f64| {
        k.primitive(&Primitive::Cylinder {
            base,
            axis: Unit::new_normalize(axis),
            radius,
            height: 10.0,
        })
        .unwrap()
        .first()
        .unwrap()
    };
    let a = cyl(&mut k, Point3::new(0.0, 0.0, -5.0), Vector3::z(), 2.0);
    let b = cyl(&mut k, Point3::new(-5.0, 0.5, 0.0), Vector3::x(), 1.5);
    let i = k
        .boolean(BoolOp::Intersect, a, &[b])
        .unwrap()
        .first()
        .unwrap();
    let v = k.mass_properties(i).unwrap().volume;
    let want = 24.835511089434053;
    assert!((v - want).abs() <= 1e-9 * want, "volume {v} vs {want}");
    let body = k.get(i).unwrap();
    assert!(body.check().is_empty());
    for e in &body.edges {
        if let Curve::Nurbs(n) = &e.curve {
            assert!(
                n.cps.len() < 2000,
                "an edge fitted with {} poles",
                n.cps.len()
            );
        }
    }
}

#[test]
fn a_drilled_block_offset_past_its_hole_has_a_dimple_each_end() {
    // A box a × b × c drilled through by a hole of radius r, offset by d ≥ r: the box grown
    // (abc + 2(ab + bc + ca)d + πd²(a + b + c) + 4πd³/3) less, at each end of the hole, the
    // dimple the ball rolled round its rim leaves: πdr² − 2π(r·I₀ − I₁) with
    // I₀ = ∫₀ʳ√(d² − s²) ds and I₁ = ∫₀ʳ s√(d² − s²) ds.
    use cadrs_kernel::*;
    use nalgebra::{Point3, Unit, Vector3};
    use std::f64::consts::PI;
    let (a, b, c, r, d) = (5.3, 5.2, 5.6, 0.616, 2.0);
    let mut k = DefaultKernel::default();
    let bx = k
        .primitive(&Primitive::Box {
            min: Point3::new(0.0, 0.0, 0.0),
            max: Point3::new(a, b, c),
        })
        .unwrap()
        .first()
        .unwrap();
    let hole = k
        .primitive(&Primitive::Cylinder {
            base: Point3::new(a / 2.0, b / 2.0, -1.0),
            axis: Unit::new_normalize(Vector3::z()),
            radius: r,
            height: c + 2.0,
        })
        .unwrap()
        .first()
        .unwrap();
    let drilled = k
        .boolean(BoolOp::Subtract, bx, &[hole])
        .unwrap()
        .first()
        .unwrap();
    let grown = k
        .offset(
            drilled,
            &OffsetSpec {
                distance: d,
                faces: vec![],
                sharp: false,
            },
        )
        .unwrap()
        .first()
        .unwrap();
    let i0 = 0.5 * r * (d * d - r * r).sqrt() + 0.5 * d * d * (r / d).asin();
    let i1 = (d.powi(3) - (d * d - r * r).powf(1.5)) / 3.0;
    let dimple = PI * d * r * r - 2.0 * PI * (r * i0 - i1);
    let want = a * b * c
        + 2.0 * (a * b + b * c + c * a) * d
        + PI * d * d * (a + b + c)
        + 4.0 / 3.0 * PI * d.powi(3)
        - 2.0 * dimple;
    let got = k.mass_properties(grown).unwrap().volume;
    assert!((got - want).abs() <= 1e-9 * want, "volume {got} vs {want}");
    assert!(k.get(grown).unwrap().check().is_empty());
}

#[test]
fn a_drilled_block_offset_short_of_its_hole_narrows_it() {
    // A box a × b × c drilled through by a hole of radius r, offset by d < r: the box grown
    // less the hole narrowed to r − d through its height and, over each mouth, the disc of
    // radius r d high less the quarter of the ring the ball rolled round the rim keeps
    // (πd²/4 round the circle of radius r − 4d/3π).
    use cadrs_kernel::*;
    use nalgebra::{Point3, Unit, Vector3};
    use std::f64::consts::PI;
    let (a, b, c, r, d) = (5.3, 5.2, 5.6, 1.2, 0.4);
    let mut k = DefaultKernel::default();
    let bx = k
        .primitive(&Primitive::Box {
            min: Point3::new(0.0, 0.0, 0.0),
            max: Point3::new(a, b, c),
        })
        .unwrap()
        .first()
        .unwrap();
    let hole = k
        .primitive(&Primitive::Cylinder {
            base: Point3::new(a / 2.0, b / 2.0, -1.0),
            axis: Unit::new_normalize(Vector3::z()),
            radius: r,
            height: c + 2.0,
        })
        .unwrap()
        .first()
        .unwrap();
    let drilled = k
        .boolean(BoolOp::Subtract, bx, &[hole])
        .unwrap()
        .first()
        .unwrap();
    let grown = k
        .offset(
            drilled,
            &OffsetSpec {
                distance: d,
                faces: vec![],
                sharp: false,
            },
        )
        .unwrap()
        .first()
        .unwrap();
    let quarter = PI * d * d / 4.0 * 2.0 * PI * (r - 4.0 * d / (3.0 * PI));
    let want = a * b * c
        + 2.0 * (a * b + b * c + c * a) * d
        + PI * d * d * (a + b + c)
        + 4.0 / 3.0 * PI * d.powi(3)
        - PI * (r - d).powi(2) * c
        - 2.0 * (PI * r * r * d - quarter);
    let got = k.mass_properties(grown).unwrap().volume;
    assert!((got - want).abs() <= 1e-9 * want, "volume {got} vs {want}");
    assert!(k.get(grown).unwrap().check().is_empty());
}

#[test]
fn a_frustum_shelled_open_at_its_base_by_its_section() {
    // A frustum (radii r0 at the base, r1 at the top, h high) shelled t thick open at its
    // base: the cavity is the frustum with its slanted side moved in by t (its radius t·L/h
    // less, L the slant length) and its top down by t.
    use cadrs_kernel::*;
    use nalgebra::{Point3, Unit, Vector3};
    use std::f64::consts::PI;
    let (r0, r1, h, t) = (6.8, 4.5, 6.4, 0.57);
    let mut k = DefaultKernel::default();
    let c = k
        .primitive(&Primitive::Cone {
            base: Point3::new(1.0, 2.0, 3.0),
            axis: Unit::new_normalize(Vector3::z()),
            base_radius: r0,
            top_radius: r1,
            height: h,
        })
        .unwrap()
        .first()
        .unwrap();
    let base = k
        .faces(c)
        .unwrap()
        .iter()
        .find(|f| (f.center.z - 3.0).abs() < 1e-9)
        .map(|f| f.id)
        .unwrap();
    let s = k.shell(c, &[base], t).unwrap().first().unwrap();
    let frustum = |a: f64, b: f64, h: f64| PI * h / 3.0 * (a * a + a * b + b * b);
    let l = (r0 - r1).hypot(h);
    let shift = t * l / h;
    let (a, b) = (r0 - shift, r0 + (r1 - r0) * (h - t) / h - shift);
    let want = frustum(r0, r1, h) - frustum(a, b, h - t);
    let got = k.mass_properties(s).unwrap().volume;
    assert!((got - want).abs() <= 1e-9 * want, "volume {got} vs {want}");
    assert!(k.get(s).unwrap().check().is_empty());
}

#[test]
fn a_coil_meets_a_cylinder_about_its_axis_along_helices() {
    // A circle screwed three turns about z, and a cylinder about z through its tube: every
    // side face of the coil keeps its screw, and meets the cylinder in curves of the screw,
    // their p-curves lines on both surfaces. The booleans agree: |a ∪ b| + |a ∩ b| = |a| + |b|.
    use cadrs_kernel::native::NativeKernel;
    use cadrs_kernel::native::surface::Surface;
    use cadrs_kernel::*;
    use nalgebra::{Point2, Point3, Unit, Vector3};
    let mut k = NativeKernel::new();
    let profile = Profile::new(
        Plane {
            origin: Point3::origin(),
            x_dir: Unit::new_normalize(Vector3::x()),
            normal: Unit::new_normalize(-Vector3::y()),
        },
        vec![Region {
            outer: Loop {
                curves: vec![Curve2::Circle {
                    center: Point2::new(7.79, 0.89),
                    radius: 0.48,
                    source: None,
                }],
            },
            holes: vec![],
            source: None,
        }],
    );
    let axis = Axis {
        origin: Point3::origin(),
        dir: Unit::new_normalize(Vector3::z()),
    };
    let coil = k
        .screw(
            &profile,
            &ScrewSpec {
                axis,
                rise: 0.516,
                angle: 18.6,
            },
        )
        .unwrap()
        .bodies[0];
    let cyl = k
        .primitive(&Primitive::Cylinder {
            base: Point3::new(0.0, 0.0, -1.0),
            axis: Unit::new_normalize(Vector3::z()),
            radius: 7.697,
            height: 13.39,
        })
        .unwrap()
        .bodies[0];
    let (a, b) = (
        (**k.get(coil).unwrap()).clone(),
        (**k.get(cyl).unwrap()).clone(),
    );
    let sheets: Vec<&Surface> = a
        .faces
        .iter()
        .filter_map(|f| matches!(&f.surf, Surface::Nurbs(_)).then_some(&f.surf))
        .collect();
    assert!(!sheets.is_empty());
    assert!(
        sheets
            .iter()
            .all(|s| matches!(s, Surface::Nurbs(n) if n.screw.is_some()))
    );
    let side = &b
        .faces
        .iter()
        .find(|f| matches!(f.surf, Surface::Cylinder { .. }))
        .unwrap()
        .surf;
    let any = ((-100.0, 100.0), (-100.0, 100.0));
    let bb = Bbox {
        min: Point3::new(-20.0, -20.0, -20.0),
        max: Point3::new(20.0, 20.0, 20.0),
    };
    let curves = ssi::surface_surface(sheets[0], any, side, any, &bb);
    assert_eq!(curves.len(), 2, "the tube crosses the cylinder twice");
    for ic in &curves {
        let pcs = ic.pcs.as_ref().expect("the screw's p-curves");
        for (pc, s) in pcs.iter().zip([sheets[0], side]) {
            let pc = pc.as_ref().unwrap();
            assert!(matches!(pc, Curve::Line { .. }));
            for i in 0..=8 {
                let t = ic.t0 + (ic.t1 - ic.t0) * i as f64 / 8.0;
                let q = pc.point(t);
                assert!((s.eval(q.x, q.y) - ic.c.point(t)).norm() <= 1e-8);
            }
        }
    }
    let u = k.boolean(BoolOp::Union, coil, &[cyl]).unwrap().bodies[0];
    let i = k.boolean(BoolOp::Intersect, coil, &[cyl]).unwrap().bodies[0];
    for id in [u, i] {
        assert!(k.get(id).unwrap().check().is_empty());
    }
    let v = |k: &NativeKernel, id| k.mass_properties(id).unwrap().volume;
    let (vu, vi, va, vb) = (v(&k, u), v(&k, i), v(&k, coil), v(&k, cyl));
    assert!(
        (vu + vi - va - vb).abs() <= 1e-7 * (va + vb),
        "{vu} + {vi} vs {va} + {vb}"
    );
}

/// A spherical sector (a cone's apex at a ball's centre, the cone capped by the ball) about `z`
/// from `o`, its half-angle atan(2.397/4.388), radius 5: revolved from its profile drawn in the
/// plane of `x` and `z`.
fn sector(
    k: &mut cadrs_kernel::DefaultKernel,
    o: [f64; 3],
    x: [f64; 3],
    y: [f64; 3],
    z: [f64; 3],
) -> cadrs_kernel::BodyId {
    use cadrs_kernel::*;
    use nalgebra::{Point2, Point3, Unit, Vector3};
    let o = Point3::from(o);
    let plane = Plane {
        origin: o,
        x_dir: Unit::new_normalize(Vector3::from(x)),
        normal: Unit::new_normalize(-Vector3::from(y)),
    };
    let p = Profile::of(
        plane,
        vec![Loop::new(vec![
            Curve2::Line {
                a: Point2::new(0.0, 0.0),
                b: Point2::new(2.397127693021015, 4.387912809451864),
                source: None,
            },
            Curve2::Arc {
                center: Point2::new(0.0, 0.0),
                radius: 5.0,
                start_angle: 1.0707963267948966,
                sweep: 0.5,
                source: None,
            },
            Curve2::Line {
                a: Point2::new(0.0, 5.0),
                b: Point2::new(0.0, 0.0),
                source: None,
            },
        ])],
    );
    let axis = Axis {
        origin: o,
        dir: Unit::new_normalize(Vector3::from(z)),
    };
    k.revolve_with(&p, &RevolveSpec::solid(axis, None))
        .unwrap()
        .bodies[0]
}

/// Two spherical sectors sharing their apex, each one's axis on the other's cone: the second
/// ball's pole falls on the first's rim, at its seam. Their caps, on one sphere, merge into one
/// face, and the second's pole edge was taken for a pole of the merged face (a dome's) where
/// the first sphere is regular, the face built round it and its p-curve 4.8 off the point.
#[test]
fn sectors_whose_axes_lie_on_each_others_cones_unite() {
    use cadrs_kernel::*;
    let mut k = DefaultKernel::new();
    let o = [2.9661893929555454, -2.184506708625368, 3.162234163507545];
    let y = [
        0.9533053913217535,
        -0.08881958800829226,
        -0.2886518866436102,
    ];
    let a = sector(
        &mut k,
        o,
        [0.0682095559797824, -0.8677584216922278, 0.49228322950843517],
        y,
        [0.2942044992006738, 0.48898507376836253, 0.8211804371037037],
    );
    let b = sector(
        &mut k,
        o,
        [
            -0.08118963360692062,
            -0.9959615911714249,
            0.038324304378000884,
        ],
        y,
        [0.2908901412417622, 0.013099225065663023, 0.9566667842206225],
    );
    let union = k.boolean(BoolOp::Union, a, &[b]).unwrap().bodies[0];
    let common = k.boolean(BoolOp::Intersect, a, &[b]).unwrap().bodies[0];
    let vu = k.mass_properties(union).unwrap().volume;
    let vi = k.mass_properties(common).unwrap().volume;
    // A sector's volume, (2/3)πr³(1 − cos α), twice over: the union and the common part.
    let one = 2.0 / 3.0 * std::f64::consts::PI * 125.0 * (1.0 - 4.387912809451864 / 5.0);
    assert!(
        (vu + vi - 2.0 * one).abs() < 1e-7 * one,
        "{vu} + {vi} against {}",
        2.0 * one
    );
}

/// A shaft 1e-5 off its bore's axis shares a crescent with the tube, 1e-5 thick at most; a plane
/// cutting it near the crescent's horns meets it in a sliver under 1e-6 wide, whose two sides
/// (one on each cylinder) are found as one edge. The section ran along that edge once and
/// stopped short: now it runs back along it, the sliver's area under the tolerance times its
/// length.
#[test]
fn a_plane_across_a_shaft_a_hair_off_its_bore_cuts_a_closed_sliver() {
    use cadrs_kernel::*;
    use nalgebra::{Point2, Point3, Unit, Vector3};
    let mut k = DefaultKernel::new();
    let o = Point3::new(0.605210810477109, -3.2680998477546144, 4.065057738443867);
    let x = Vector3::new(
        -0.8614741216167725,
        -0.5033477882486758,
        -0.06710694337977921,
    );
    let z = Vector3::new(
        -0.26309454784867803,
        0.32938779142768426,
        0.9067992841586787,
    );
    let plane = Plane {
        origin: o,
        x_dir: Unit::new_normalize(x),
        normal: Unit::new_normalize(z),
    };
    let circle = |r: f64| {
        Loop::new(vec![Curve2::Circle {
            center: Point2::origin(),
            radius: r,
            source: None,
        }])
    };
    let p = Profile::new(
        plane,
        vec![Region {
            outer: circle(5.0),
            holes: vec![circle(-2.0)],
            source: None,
        }],
    );
    let tube = k.extrude(&p, Extent::Blind(10.0)).unwrap().bodies[0];
    let shaft = k
        .primitive(&Primitive::Cylinder {
            base: Point3::new(0.8682966796312019, -3.59748434171704, 3.158254738510281),
            axis: Unit::new_normalize(z),
            radius: 2.0,
            height: 12.0,
        })
        .unwrap()
        .bodies[0];
    let c = k.boolean(BoolOp::Intersect, tube, &[shaft]).unwrap().bodies[0];
    let area = k
        .section_area(
            c,
            Point3::new(-0.7102706074608665, -1.6211575931509348, 8.599050443462353),
            Vector3::new(0.8941305269799558, -0.2887840750411003, 0.34224897183951153),
        )
        .unwrap();
    // The sliver runs 11.5 long: under 1e-6 wide, at most 1.15e-5 of area.
    assert!((0.0..1.15e-5).contains(&area), "{area}");
}

/// A prism on a closed cubic spline and the same prism turned 1e-4 about its axis and raised:
/// their sides cross where the outlines do, and between two crossings 0.27 apart they stay
/// within 7e-7 of each other, a lens under the tolerance. Neither side is found coincident with
/// the other as a whole, and each piece of the lens lay inside the other body: both were kept,
/// four edges each on three faces. Bounded by the same edges, on each other's surfaces, they
/// are one face.
#[test]
fn spline_prisms_turned_a_hair_share_their_lenses_once() {
    use cadrs_kernel::*;
    use nalgebra::{Point2, Point3, Unit, Vector3};
    let mut k = DefaultKernel::new();
    let prism = |k: &mut DefaultKernel, z0: f64, turn: f64| {
        let outline = [
            [2.9188442399839936, 0.0],
            [2.396604835026767, 1.3836804466438621],
            [1.1399885888372745, 1.9745181559149056],
            [0.0, 3.1120647279503224],
            [-1.180561075375576, 2.0447917639886497],
            [-1.8598761641050625, 1.073800004005426],
            [-2.0531455170912807, 0.0],
            [-2.2268095121965414, -1.2856490713006914],
            [-1.2536867355267447, -2.1714491227074855],
            [0.0, -3.066902656395875],
            [1.49991484220954, -2.5979287137335785],
            [2.706440220909405, -1.562563990087677],
        ];
        let (s, c) = turn.sin_cos();
        let mut poles: Vec<Point2<f64>> = outline
            .iter()
            .map(|q| Point2::new(c * q[0] - s * q[1], s * q[0] + c * q[1]))
            .collect();
        poles.extend_from_slice(&poles.clone()[..3]);
        let plane = Plane {
            origin: Point3::new(0.0, 0.0, z0),
            x_dir: Unit::new_normalize(Vector3::x()),
            normal: Unit::new_normalize(Vector3::z()),
        };
        let p = Profile::of(
            plane,
            vec![Loop::new(vec![Curve2::Spline {
                degree: 3,
                knots: (0..19).map(f64::from).collect(),
                poles,
                weights: Vec::new(),
                source: None,
            }])],
        );
        k.extrude(&p, Extent::Blind(5.873035445023598))
            .unwrap()
            .bodies[0]
    };
    let a = prism(&mut k, 0.0, 0.0);
    let b = prism(&mut k, 1.4247163241902339, 1e-4);
    let mut vol = |op: BoolOp| {
        let r = k.boolean(op, a, &[b]).unwrap().bodies[0];
        k.mass_properties(r).unwrap().volume
    };
    let (u, i, d) = (
        vol(BoolOp::Union),
        vol(BoolOp::Intersect),
        vol(BoolOp::Subtract),
    );
    let va = k.mass_properties(a).unwrap().volume;
    let vb = k.mass_properties(b).unwrap().volume;
    assert!(
        (u + i - va - vb).abs() < 1e-7 * va,
        "{u} + {i} against {va} + {vb}"
    );
    assert!((d + i - va).abs() < 1e-7 * va, "{d} + {i} against {va}");
}
