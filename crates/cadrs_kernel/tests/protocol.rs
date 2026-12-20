//! The protocol backend against a real adapter: the one `CADRS_KERNEL_ADAPTER` names. Without it
//! those tests say they are skipped, and only the ones on scripts that stand for a broken adapter
//! run. Run them with
//! `CADRS_KERNEL_ADAPTER=/path/to/adapter cargo test -r -p cadrs_kernel --features protocol --test protocol`.
//!
//! What a solid measures is held to closed forms and identities. What its faces are called is
//! held to the native kernel's names for the same model: a name is what a document stores, so it
//! must not depend on the kernel.

use std::collections::BTreeSet;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};
use std::time::Duration;

use cadrs_kernel::backend::protocol::{ADAPTER_ENV, ProtocolKernel};
use cadrs_kernel::naming::{FaceName, OpId, name_body};
use cadrs_kernel::*;
use nalgebra::{Matrix3, Point2, Point3, Unit, Vector3};

/// The adapter's kernel, where one is named and it offers `functions`.
fn adapter(functions: &[&str]) -> Option<ProtocolKernel> {
    let Some(k) = ProtocolKernel::from_env() else {
        eprintln!("skipped: {ADAPTER_ENV} names no adapter");
        return None;
    };
    let k = k.expect("the adapter starts");
    let supports = &k.adapter().supports;
    let lacks: Vec<_> = functions
        .iter()
        .filter(|f| !supports.iter().any(|s| s == *f))
        .collect();
    if lacks.is_empty() {
        return Some(k);
    }
    eprintln!("skipped: {} has no {lacks:?}", k.adapter().name);
    None
}

/// What the adapter's kernel made, or `None` where it says it doesn't make that.
#[track_caller]
fn unless_unsupported(r: Result<OpResult>) -> Option<OpResult> {
    if let Err(KernelError::Unsupported(what)) = &r {
        eprintln!("skipped: the adapter does not make this {what}");
        return None;
    }
    Some(r.unwrap())
}

macro_rules! with {
    ($k:ident: $($f:literal),*) => {
        let Some(mut $k) = adapter(&[$($f),*]) else { return };
    };
}

// Models.

fn p2(x: f64, y: f64) -> Point2<f64> {
    Point2::new(x, y)
}

fn line(a: Point2<f64>, b: Point2<f64>, source: u64) -> Curve2 {
    Curve2::Line {
        a,
        b,
        source: Some(source),
    }
}

/// The rectangle of size (w, h) with a corner at `at`, its sides' sources from `first` on.
fn rect(at: (f64, f64), (w, h): (f64, f64), first: u64) -> Loop {
    let c = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)].map(|(x, y)| p2(at.0 + x, at.1 + y));
    Loop {
        curves: (0..4)
            .map(|i| line(c[i], c[(i + 1) % 4], first + i as u64))
            .collect(),
    }
}

fn circle(at: (f64, f64), radius: f64, source: u64) -> Loop {
    Loop {
        curves: vec![Curve2::Circle {
            center: p2(at.0, at.1),
            radius,
            source: Some(source),
        }],
    }
}

fn region(outer: Loop, holes: Vec<Loop>, source: u64) -> Region {
    Region {
        outer,
        holes,
        source: Some(source),
    }
}

fn top(regions: Vec<Region>) -> Profile {
    Profile::new(Plane::top(), regions)
}

fn block(k: &mut dyn Kernel, at: (f64, f64), size: (f64, f64), h: f64) -> BodyId {
    let profile = top(vec![region(rect(at, size, 1), vec![], 7)]);
    k.extrude(&profile, Extent::Blind(h)).unwrap().bodies[0]
}

fn volume(k: &dyn Kernel, b: BodyId) -> f64 {
    k.mass_properties(b).unwrap().volume
}

fn area(k: &dyn Kernel, b: BodyId) -> f64 {
    k.mass_properties(b).unwrap().surface_area
}

/// A measured volume or area is its closed form, to the relative error the protocol's contract
/// allows a measurement.
#[track_caller]
fn near(got: f64, want: f64) {
    assert!((got - want).abs() <= 1e-6 * want.abs(), "{got}, not {want}");
}

fn face_at(k: &dyn Kernel, b: BodyId, p: [f64; 3]) -> FaceId {
    let p = Point3::from(p);
    k.faces(b)
        .unwrap()
        .iter()
        .map(|f| {
            let d = k
                .min_distance(&DistanceTarget::Point(p), &DistanceTarget::Face(b, f.id))
                .unwrap()
                .distance;
            (d, f.id)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap()
        .1
}

fn edge_at(k: &dyn Kernel, b: BodyId, p: [f64; 3]) -> EdgeId {
    let p = Point3::from(p);
    k.edges(b)
        .unwrap()
        .iter()
        .map(|e| {
            let d = k
                .min_distance(&DistanceTarget::Point(p), &DistanceTarget::Edge(b, e.id))
                .unwrap()
                .distance;
            (d, e.id)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap()
        .1
}

// Names.

/// A model built in steps, each a named operation on the last one's body.
struct Built<'a> {
    k: &'a mut dyn Kernel,
    names: Vec<(BodyId, BodyNames)>,
}

impl<'a> Built<'a> {
    fn new(k: &'a mut dyn Kernel) -> Self {
        Self {
            k,
            names: Vec::new(),
        }
    }

    #[track_caller]
    fn step(&mut self, f: impl FnOnce(&mut dyn Kernel) -> Result<OpResult>) -> BodyId {
        let r = f(self.k).unwrap();
        let op = OpId::from_u128(1 + self.names.len() as u128);
        let inputs: Vec<_> = self.names.iter().map(|(b, n)| (*b, n)).collect();
        let names = name_body(self.k, r.bodies[0], op, &r.history, &inputs).unwrap();
        self.names.push((r.bodies[0], names));
        r.bodies[0]
    }

    /// What the last body's faces are called.
    fn called(&self) -> Vec<FaceName> {
        self.names.last().unwrap().1.faces.clone()
    }
}

/// The same model by the adapter's kernel and by the native one: its faces have the same names.
/// (The protocol leaves open whether coplanar faces that meet are one, and kernels differ: then
/// every native name is there, but for the numbers of a face's pieces.)
#[track_caller]
fn same_names(k: &mut ProtocolKernel, model: impl Fn(&mut Built)) -> BodyId {
    let mut native = DefaultKernel::new();
    let mut ours = Built::new(&mut native);
    model(&mut ours);
    let mut theirs = Built::new(k);
    model(&mut theirs);
    let (got, want) = (theirs.called(), ours.called());
    let shown = |names: &[FaceName], split: bool| -> BTreeSet<String> {
        let number = |n: &FaceName| if split { n.split } else { 0 };
        let one = |n: &FaceName| format!("{:?}/{:?}/{}", n.op, n.origin, number(n));
        names.iter().map(one).collect()
    };
    if got.len() == want.len() {
        assert_eq!(shown(&got, true), shown(&want, true));
    } else {
        let (got, want) = (shown(&got, false), shown(&want, false));
        assert!(got.is_superset(&want), "{got:?}, not {want:?}");
    }
    theirs.names.last().unwrap().0
}

// Making solids.

#[test]
fn an_extrusion_is_its_area_by_its_height_and_names_its_faces() {
    with!(k: "extrude");
    let plate = top(vec![region(
        rect((0.0, 0.0), (40.0, 20.0), 1),
        vec![circle((10.0, 10.0), 4.0, 9)],
        7,
    )]);
    let section = 800.0 - PI * 16.0;
    let around = 120.0 + TAU * 4.0;
    for (extent, h, mid) in [
        (Extent::Blind(5.0), 5.0, 2.5),
        (Extent::Blind(-5.0), 5.0, -2.5),
        (Extent::Symmetric(6.0), 6.0, 0.0),
        (
            Extent::TwoSided {
                forward: 5.0,
                backward: 2.0,
            },
            7.0,
            1.5,
        ),
    ] {
        let b = same_names(&mut k, |m| {
            m.step(|k| k.extrude(&plate, extent));
        });
        near(volume(&k, b), section * h);
        near(area(&k, b), 2.0 * section + around * h);
        let m = k.mass_properties(b).unwrap();
        assert!((m.center_of_mass.z - mid).abs() < 1e-6, "{extent:?}");
    }
}

#[test]
fn an_extrudes_ends_are_where_the_spec_puts_them() {
    with!(k: "extrude");
    let post = top(vec![region(rect((0.0, 0.0), (2.0, 3.0), 1), vec![], 7)]);
    let wall = block(&mut k, (0.0, 0.0), (50.0, 50.0), 30.0);
    let up = Vector3::z_axis();
    let base = ExtrudeSpec {
        start_offset: 4.0,
        ..ExtrudeSpec::blind(up, 10.0)
    };
    let lid = face_at(&k, wall, [25.0, 25.0, 30.0]);
    for (spec, lo, hi) in [
        (base.clone(), 4.0, 14.0),
        (
            ExtrudeSpec {
                direction: -up,
                ..base.clone()
            },
            -14.0,
            -4.0,
        ),
        (
            ExtrudeSpec {
                symmetric: true,
                ..base.clone()
            },
            -1.0,
            9.0,
        ),
        (
            ExtrudeSpec {
                end: ExtrudeEnd::ThroughAll,
                second: Some(ExtrudeEnd::Blind(5.0)),
                scene: vec![wall],
                ..base.clone()
            },
            -1.0,
            30.0,
        ),
        (
            ExtrudeSpec {
                end: ExtrudeEnd::UpToFace {
                    body: wall,
                    face: lid,
                    offset: 1.0,
                },
                ..base.clone()
            },
            4.0,
            29.0,
        ),
    ] {
        let b = k.extrude_with(&post, &spec).unwrap().bodies[0];
        let bb = k.bounding_box(b).unwrap();
        assert!(
            (bb.min.z - lo).abs() < 1e-6 && (bb.max.z - hi).abs() < 1e-6,
            "{spec:?}: {bb:?}"
        );
    }
    let wall_of = ExtrudeSpec {
        body: BodyKind::Thin {
            left: 0.0,
            right: 0.5,
        },
        ..ExtrudeSpec::blind(up, 10.0)
    };
    let ring = top(vec![region(circle((0.0, 0.0), 5.0, 1), vec![], 7)]);
    let tube = k.extrude_with(&ring, &wall_of).unwrap().bodies[0];
    // (The right of a circle run counter-clockwise is its outside.)
    near(volume(&k, tube), PI * (5.5f64.powi(2) - 25.0) * 10.0);
}

#[test]
fn regions_that_touch_make_one_solid() {
    with!(k: "extrude", "union_all");
    let two = top(vec![
        region(rect((0.0, 0.0), (10.0, 10.0), 1), vec![], 7),
        region(rect((10.0, 2.0), (5.0, 5.0), 11), vec![], 8),
    ]);
    let b = same_names(&mut k, |m| {
        m.step(|k| k.extrude(&two, Extent::Blind(3.0)));
    });
    near(volume(&k, b), 125.0 * 3.0);
    assert_eq!(k.solid_count(b).unwrap(), 1);
}

/// A part's own face, with a hole in it, extruded onward: its walls are named for the edges they
/// rise from.
#[test]
fn a_face_of_a_part_is_extruded() {
    with!(k: "extrude", "union");
    let plate = top(vec![region(
        rect((0.0, 0.0), (40.0, 20.0), 1),
        vec![circle((10.0, 10.0), 4.0, 9)],
        7,
    )]);
    let b = same_names(&mut k, |m| {
        let a = m.step(|k| k.extrude(&plate, Extent::Blind(5.0)));
        let lid = face_at(m.k, a, [30.0, 10.0, 5.0]);
        let mut empty = top(vec![]);
        empty.plane.origin.z = 5.0;
        let spec = ExtrudeSpec {
            faces: vec![FaceInput {
                body: a,
                face: lid,
                source: 8,
            }],
            ..ExtrudeSpec::blind(Vector3::z_axis(), 3.0)
        };
        let more = m.step(|k| k.extrude_with(&empty, &spec));
        m.step(|k| k.boolean(BoolOp::Union, a, &[more]));
    });
    near(volume(&k, b), (800.0 - 16.0 * PI) * 8.0);
}

/// Two regions level with one another: each face the solid has is made of both, its middle on the
/// line the regions shared, where there is no side.
#[test]
fn a_face_of_two_regions_is_not_named_for_the_line_between_them() {
    with!(k: "extrude", "union_all");
    let two = top(vec![
        region(rect((0.0, 0.0), (10.0, 10.0), 1), vec![], 7),
        region(rect((10.0, 0.0), (10.0, 10.0), 11), vec![], 8),
    ]);
    for h in [5.0, -5.0] {
        let b = same_names(&mut k, |m| {
            m.step(|k| k.extrude(&two, Extent::Blind(h)));
        });
        near(volume(&k, b), 1000.0);
        let r = k.extrude(&two, Extent::Blind(h)).unwrap();
        // (The lines between them, region 7's right and region 8's left, made nothing.)
        for (region, curve) in [(7, 2), (8, 14)] {
            let between = Origin::ProfileCurve { region, curve };
            assert!(r.history.generated.iter().all(|(_, o)| *o != between));
        }
    }
}

/// Simpson's rule over `n` panels, for outlines no formula here measures.
fn enclosed(curves: &[Curve2], n: usize) -> f64 {
    let step = 1.0 / n as f64;
    let dy = |c: &Curve2, s: f64| {
        let e = 1e-5;
        (c.point_at(s + e).y - c.point_at(s - e).y) / (2.0 * e)
    };
    curves
        .iter()
        .flat_map(|c| (0..n).map(move |i| (c, i as f64 * step)))
        .map(|(c, s)| {
            let f = |s: f64| c.point_at(s).x * dy(c, s);
            step / 6.0 * (f(s) + 4.0 * f(s + 0.5 * step) + f(s + step))
        })
        .sum()
}

#[test]
fn curved_outlines_go_over_exactly() {
    with!(k: "extrude");
    let h = 4.0;
    // A whole ellipse, turned.
    let ellipse = Loop {
        curves: vec![Curve2::Ellipse {
            center: p2(3.0, -2.0),
            major_radius: 10.0,
            minor_radius: 4.0,
            rotation: 0.4,
            source: Some(1),
        }],
    };
    let made = k.extrude(&top(vec![region(ellipse, vec![], 7)]), Extent::Blind(h));
    let Some(b) = unless_unsupported(made) else {
        return;
    };
    near(volume(&k, b.bodies[0]), PI * 40.0 * h);
    // Half of one, run clockwise and closed by its long axis.
    let half = Curve2::EllipseArc {
        center: p2(0.0, 0.0),
        major_radius: 10.0,
        minor_radius: 4.0,
        rotation: 0.0,
        start: PI,
        sweep: -PI,
        source: Some(1),
    };
    let dome = Loop {
        curves: vec![half, line(p2(10.0, 0.0), p2(-10.0, 0.0), 2)],
    };
    let b = k
        .extrude(&top(vec![region(dome, vec![], 7)]), Extent::Blind(h))
        .unwrap();
    near(volume(&k, b.bodies[0]), PI * 20.0 * h);
    let named = |r: &OpResult, curve| {
        let o = Origin::ProfileCurve { region: 7, curve };
        r.history.generated.iter().filter(|(_, x)| *x == o).count()
    };
    assert!(named(&b, 1) >= 1 && named(&b, 2) == 1, "{:?}", b.history);
    // Under a parabola: two thirds of its box.
    let arch = Loop {
        curves: vec![
            line(p2(0.0, 0.0), p2(6.0, 0.0), 1),
            Curve2::Spline {
                degree: 2,
                knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                poles: vec![p2(6.0, 0.0), p2(3.0, 10.0), p2(0.0, 0.0)],
                weights: vec![],
                source: Some(2),
            },
        ],
    };
    let b = k
        .extrude(&top(vec![region(arch, vec![], 7)]), Extent::Blind(h))
        .unwrap();
    near(volume(&k, b.bodies[0]), 2.0 / 3.0 * 6.0 * 5.0 * h);
    // A closed cubic, smooth where it closes.
    let around = [
        (0.0, -6.0),
        (8.0, -6.0),
        (9.0, 5.0),
        (1.0, 7.0),
        (-7.0, 4.0),
        (-8.0, -6.0),
    ];
    let mut poles: Vec<_> = around.iter().map(|&(x, y)| p2(x, y)).collect();
    poles.push(poles[0]);
    let cubic = Curve2::Spline {
        degree: 3,
        knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 4.0, 4.0, 4.0],
        poles,
        weights: vec![],
        source: Some(1),
    };
    let section = enclosed(std::slice::from_ref(&cubic), 4000);
    let outline = Loop {
        curves: vec![cubic],
    };
    let b = k
        .extrude(&top(vec![region(outline, vec![], 7)]), Extent::Blind(h))
        .unwrap();
    near(volume(&k, b.bodies[0]), section * h);
    assert_eq!(named(&b, 1), k.face_count(b.bodies[0]).unwrap() - 2);
}

#[test]
fn a_revolve_is_its_moment_by_its_angle_on_either_side_of_its_axis() {
    with!(k: "revolve");
    let axis = Axis {
        origin: Point3::origin(),
        dir: Vector3::y_axis(),
    };
    // Area 6 at 5 from the axis.
    for (x, side) in [(4.0, 1.0), (-6.0, -1.0)] {
        let section = top(vec![region(rect((x, 1.0), (2.0, 3.0), 1), vec![], 7)]);
        for (spec, angle, middle) in [
            (RevolveSpec::solid(axis, None), TAU, None),
            (RevolveSpec::solid(axis, Some(1.2)), 1.2, Some(0.6)),
            (RevolveSpec::solid(axis, Some(-1.2)), 1.2, Some(-0.6)),
            (
                RevolveSpec {
                    symmetric: true,
                    ..RevolveSpec::solid(axis, Some(4.0))
                },
                4.0,
                Some(0.0),
            ),
            (
                RevolveSpec {
                    second: Some(RevolveEnd::Angle(0.5)),
                    ..RevolveSpec::solid(axis, Some(1.0))
                },
                1.5,
                Some(0.25),
            ),
        ] {
            let b = same_names(&mut k, |m| {
                m.step(|k| k.revolve_with(&section, &spec));
            });
            near(volume(&k, b), 5.0 * 6.0 * angle);
            // It is centred halfway round, right-handed about the axis.
            if let Some(a) = middle {
                let c = k.mass_properties(b).unwrap().center_of_mass;
                let turned = (-c.z * side).atan2(c.x * side);
                assert!((turned - a).abs() < 1e-6, "{turned}, not {a}");
            }
        }
    }
}

#[test]
fn a_profile_on_its_axis_turns_into_a_solid_with_no_hole() {
    with!(k: "revolve");
    let axis = Axis {
        origin: Point3::origin(),
        dir: Vector3::y_axis(),
    };
    let half = Loop {
        curves: vec![
            line(p2(0.0, 5.0), p2(0.0, -5.0), 1),
            Curve2::Arc {
                center: p2(0.0, 0.0),
                radius: 5.0,
                start_angle: -FRAC_PI_2,
                sweep: PI,
                source: Some(2),
            },
        ],
    };
    let r = k
        .revolve(&top(vec![region(half, vec![], 7)]), axis, TAU)
        .unwrap();
    near(volume(&k, r.bodies[0]), 4.0 / 3.0 * PI * 125.0);
    let round = Origin::ProfileCurve {
        region: 7,
        curve: 2,
    };
    assert!(r.history.generated.iter().all(|(_, o)| *o == round));
}

#[test]
fn a_screw_is_its_moment_by_its_angle() {
    with!(k: "screw");
    let spec = ScrewSpec {
        axis: Axis {
            origin: Point3::origin(),
            dir: Vector3::y_axis(),
        },
        rise: 0.8,
        angle: 2.5 * TAU,
    };
    let tooth = top(vec![region(rect((5.0, 0.0), (1.0, 2.0), 1), vec![], 7)]);
    let r = k.screw(&tooth, &spec).unwrap();
    near(volume(&k, r.bodies[0]), 5.5 * 2.0 * spec.angle);
    // Each side and both ends are named, whichever turn a face is on.
    let mut named: Vec<u64> = r.history.generated.iter().map(|(f, _)| f.0).collect();
    named.sort_unstable();
    named.dedup();
    assert_eq!(named.len(), k.face_count(r.bodies[0]).unwrap());
    for o in [Origin::StartCap { region: 7 }, Origin::EndCap { region: 7 }] {
        assert_eq!(
            r.history.generated.iter().filter(|(_, x)| *x == o).count(),
            1
        );
    }
}

#[test]
fn primitives_measure_as_their_formulas() {
    with!(k: "box", "cylinder", "cone", "sphere", "torus");
    let at = Point3::new(1.0, 2.0, 3.0);
    let axis = Unit::new_normalize(Vector3::new(1.0, 2.0, 2.0));
    for (p, v) in [
        (
            Primitive::Box {
                min: at,
                max: at + Vector3::new(2.0, 3.0, 4.0),
            },
            24.0,
        ),
        (
            Primitive::Cylinder {
                base: at,
                axis,
                radius: 2.0,
                height: 5.0,
            },
            20.0 * PI,
        ),
        (
            Primitive::Cone {
                base: at,
                axis,
                base_radius: 3.0,
                top_radius: 0.0,
                height: 5.0,
            },
            15.0 * PI,
        ),
        (
            Primitive::Sphere {
                center: at,
                radius: 3.0,
                axis,
                seam: Vector3::x_axis(),
            },
            36.0 * PI,
        ),
        (
            Primitive::Torus {
                center: at,
                axis,
                major: 5.0,
                minor: 1.0,
                spindle: Spindle::Refuse,
            },
            10.0 * PI * PI,
        ),
    ] {
        let b = k.primitive(&p).unwrap().bodies[0];
        near(volume(&k, b), v);
    }
    let wedge = CylindricalBox {
        frame: Plane::top(),
        length: 3.0,
        inner_radius: 2.0,
        outer_radius: 4.0,
        start_angle: 1.0,
        end_angle: 2.5,
    };
    let b = k.cylindrical_box(&wedge).unwrap().bodies[0];
    near(volume(&k, b), 0.5 * 1.5 * 12.0 * 3.0);
    let c = k.mass_properties(b).unwrap().center_of_mass;
    assert!((c.y.atan2(c.x) - 1.75).abs() < 1e-6 && (c.z - 1.5).abs() < 1e-6);
}

/// A pipe up, round a quarter turn and along.
fn bent_path() -> Vec<PathCurve> {
    // In the plane of x and z, its 2D x along x and 2D y along z.
    let plane = Plane {
        origin: Point3::origin(),
        x_dir: Vector3::x_axis(),
        normal: -Vector3::y_axis(),
    };
    [
        line(p2(0.0, 0.0), p2(0.0, 10.0), 1),
        Curve2::Arc {
            center: p2(6.0, 10.0),
            radius: 6.0,
            start_angle: PI,
            sweep: -FRAC_PI_2,
            source: None,
        },
        line(p2(6.0, 16.0), p2(11.0, 16.0), 3),
    ]
    .map(|curve| PathCurve::Sketch { plane, curve })
    .to_vec()
}

fn along(path: Vec<PathCurve>) -> SweepSpec {
    SweepSpec {
        body: BodyKind::Solid,
        path,
        control: SweepControl::None,
        faces: vec![],
        corners: SweepCorners::Mitre,
    }
}

#[test]
fn a_sweep_round_a_bend_is_its_section_by_its_centre_line() {
    with!(k: "sweep");
    let bar = top(vec![region(rect((-1.0, -1.5), (2.0, 3.0), 1), vec![], 7)]);
    let spec = along(bent_path());
    let b = same_names(&mut k, |m| {
        m.step(|k| k.sweep_with(&bar, &spec));
    });
    near(volume(&k, b), 6.0 * (10.0 + 6.0 * FRAC_PI_2 + 5.0));
    let bb = k.bounding_box(b).unwrap();
    assert!((bb.max.x - 11.0).abs() < 1e-6 && (bb.max.z - 17.0).abs() < 1e-6);
}

#[test]
fn a_sweep_along_a_spline_is_its_section_by_its_length() {
    with!(k: "sweep_path");
    let bar = top(vec![region(rect((-1.0, -1.0), (2.0, 2.0), 1), vec![], 7)]);
    let poles = [
        (0.0, 0.0, 0.0),
        (0.0, 0.0, 10.0),
        (4.0, 3.0, 20.0),
        (9.0, 3.0, 30.0),
    ];
    let spec = along(vec![PathCurve::Bspline(Bspline3 {
        degree: 3,
        knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        poles: poles.map(|(x, y, z)| Point3::new(x, y, z)).to_vec(),
        weights: vec![],
    })]);
    let length = k.path_length(&spec.path).unwrap();
    for twist in [0.0, 0.7] {
        let law = SweepLaw {
            twist,
            ..SweepLaw::default()
        };
        let made = k.sweep_with_law(&bar, &spec, &law);
        let Some(r) = unless_unsupported(made) else {
            continue;
        };
        near(volume(&k, r.bodies[0]), 4.0 * length);
        for curve in 1..=4 {
            let o = Origin::ProfileCurve { region: 7, curve };
            assert!(r.history.generated.iter().any(|(_, x)| *x == o));
        }
        for o in [Origin::StartCap { region: 7 }, Origin::EndCap { region: 7 }] {
            assert_eq!(
                r.history.generated.iter().filter(|(_, x)| *x == o).count(),
                1
            );
        }
    }
}

#[test]
fn a_loft_between_two_squares_is_a_prismatoid() {
    with!(k: "loft_through");
    for h in [10.0, -10.0] {
        let section = |side: f64, z: f64| {
            let mut p = top(vec![region(
                rect((-0.5 * side, -0.5 * side), (side, side), 1),
                vec![],
                7,
            )]);
            p.plane.origin.z = z;
            LoftSection::Profile(p)
        };
        let spec = LoftSpec {
            body: BodyKind::Solid,
            sections: vec![section(8.0, 0.0), section(4.0, h)],
            start: LoftEnd::default(),
            end: LoftEnd::default(),
            source: 5,
        };
        let b = same_names(&mut k, |m| {
            m.step(|k| k.loft_with(&spec));
        });
        near(volume(&k, b), 10.0 / 3.0 * (64.0 + 32.0 + 16.0));
    }
}

#[test]
fn a_slab_stands_under_its_heights() {
    with!(k: "slab");
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    let spec = SlabSpec {
        origin: Point3::new(1.0, 1.0, 1.0),
        x: Vector3::x_axis(),
        y: Vector3::y_axis(),
        size: [10.0, 8.0],
        knots_u: knots.clone(),
        knots_v: knots,
        heights: (0..4)
            .map(|i| (0..4).map(|j| 3.0 + (i * j) as f64 * 0.5).collect())
            .collect(),
    };
    // Each Bernstein polynomial of a cubic integrates to a quarter.
    let mean = spec.heights.iter().flatten().sum::<f64>() / 16.0;
    let b = k.slab(&spec).unwrap().bodies[0];
    near(volume(&k, b), 80.0 * mean);
}

// Combining and changing solids.

#[test]
fn a_union_and_an_intersection_hold_what_their_operands_do() {
    with!(k: "extrude", "union", "intersection", "difference");
    let a = block(&mut k, (0.0, 0.0), (10.0, 10.0), 10.0);
    let ball = region(circle((10.0, 6.0), 4.0, 21), vec![], 8);
    let rod = k
        .extrude(&top(vec![ball]), Extent::Blind(15.0))
        .unwrap()
        .bodies[0];
    let v = |k: &ProtocolKernel, b| volume(k, b);
    let u = k.boolean(BoolOp::Union, a, &[rod]).unwrap().bodies[0];
    let i = k.boolean(BoolOp::Intersect, a, &[rod]).unwrap().bodies[0];
    let d = k.boolean(BoolOp::Subtract, a, &[rod]).unwrap().bodies[0];
    near(v(&k, u) + v(&k, i), v(&k, a) + v(&k, rod));
    near(v(&k, d) + v(&k, i), v(&k, a));
    near(v(&k, i), 0.5 * PI * 16.0 * 10.0);
    let far = block(&mut k, (90.0, 0.0), (1.0, 1.0), 1.0);
    let none = k.boolean(BoolOp::Intersect, a, &[far]);
    assert!(matches!(none, Err(KernelError::EmptyResult(_))), "{none:?}");
    assert!(k.joins(a, rod).unwrap() && !k.joins(a, far).unwrap());
    assert!(k.overlaps(a, rod).unwrap() && !k.overlaps(a, far).unwrap());
}

#[test]
fn faces_keep_their_names_through_booleans() {
    with!(k: "extrude", "union", "difference", "difference_all", "union_all", "intersection");
    let sketch = |at, size, first, source| top(vec![region(rect(at, size, first), vec![], source)]);
    // Two blocks level on top (their tops merge), cut by a slot that splits faces.
    let b = same_names(&mut k, |m| {
        let base =
            m.step(|k| k.extrude(&sketch((0.0, 0.0), (30.0, 10.0), 1, 1), Extent::Blind(10.0)));
        let wing = m.step(|k| {
            k.extrude(
                &sketch((10.0, 5.0), (10.0, 20.0), 11, 2),
                Extent::Blind(10.0),
            )
        });
        let tee = m.step(|k| k.boolean(BoolOp::Union, base, &[wing]));
        let slot =
            m.step(|k| k.extrude(&sketch((4.0, -1.0), (2.0, 12.0), 21, 3), Extent::Blind(4.0)));
        let other = m.step(|k| {
            k.extrude(
                &sketch((24.0, -1.0), (2.0, 12.0), 31, 4),
                Extent::Blind(4.0),
            )
        });
        m.step(|k| k.boolean(BoolOp::Subtract, tee, &[slot, other]));
    });
    near(
        volume(&k, b),
        (300.0 + 150.0) * 10.0 - 2.0 * 2.0 * 10.0 * 4.0,
    );
    // An intersection with several tools is what they all share.
    let b = same_names(&mut k, |m| {
        let a = m.step(|k| k.extrude(&sketch((0.0, 0.0), (30.0, 10.0), 1, 1), Extent::Blind(10.0)));
        let l = m.step(|k| k.extrude(&sketch((-5.0, 0.0), (20.0, 5.0), 11, 2), Extent::Blind(5.0)));
        let r = m.step(|k| k.extrude(&sketch((5.0, 2.0), (30.0, 9.0), 21, 3), Extent::Blind(7.0)));
        m.step(|k| k.boolean(BoolOp::Intersect, a, &[l, r]));
    });
    near(volume(&k, b), 10.0 * 3.0 * 5.0);
}

/// What a quarter round of radius 1 takes from a square edge, for a millimetre of it.
const ROUND: f64 = 1.0 - FRAC_PI_4;

#[test]
fn fillets_take_what_a_rolling_ball_leaves() {
    with!(k: "extrude", "fillet");
    let r = 2.0;
    // One edge.
    let b = same_names(&mut k, |m| {
        let a = m.step(|k| {
            let outline = region(rect((0.0, 0.0), (20.0, 15.0), 1), vec![], 7);
            k.extrude(&top(vec![outline]), Extent::Blind(10.0))
        });
        let e = edge_at(m.k, a, [0.0, 0.0, 5.0]);
        m.step(|k| k.fillet(a, &[e], r));
    });
    near(volume(&k, b), 3000.0 - ROUND * r * r * 10.0);
    // Three that meet: an eighth of a ball at the corner.
    let b = same_names(&mut k, |m| {
        let a = m.step(|k| {
            let outline = region(rect((0.0, 0.0), (20.0, 15.0), 1), vec![], 7);
            k.extrude(&top(vec![outline]), Extent::Blind(10.0))
        });
        let e = [[0.0, 0.0, 5.0], [0.0, 7.0, 10.0], [9.0, 0.0, 10.0]];
        let e = e.map(|p| edge_at(m.k, a, p));
        m.step(|k| k.fillet(a, &e, r));
    });
    let along = 10.0 + 15.0 + 20.0 - 3.0 * r;
    let corner = r * r * r * (1.0 - PI / 6.0);
    near(volume(&k, b), 3000.0 - ROUND * r * r * along - corner);
    // Deleting the round gives the corner back.
    if adapter(&["delete_faces"]).is_some() {
        let a = block(&mut k, (0.0, 0.0), (20.0, 15.0), 10.0);
        let e = edge_at(&k, a, [0.0, 0.0, 5.0]);
        let f = k.fillet(a, &[e], r).unwrap().bodies[0];
        let s = r * (1.0 - 0.5f64.sqrt());
        let round = face_at(&k, f, [s, s, 5.0]);
        let back = k.delete_faces(f, &[round]).unwrap();
        near(volume(&k, back.bodies[0]), 3000.0);
        assert_eq!(back.history.deleted.len(), 1);
    }
}

#[test]
fn other_blends_are_their_own_sections() {
    with!(k: "extrude", "fillet_conic", "fillet_radii", "fillet_variable", "fillet_faces", "full_round");
    let a = block(&mut k, (0.0, 0.0), (20.0, 15.0), 10.0);
    let e = edge_at(&k, a, [0.0, 0.0, 5.0]);
    // A parabola on legs of 3 takes a third of their square.
    let conic = |size| FilletSpec {
        size,
        profile: FilletProfile::Conic { rho: 0.5 },
        ..FilletSpec::radius(3.0)
    };
    for size in [FilletSize::Setback(3.0), FilletSize::Radius(3.0)] {
        let b = k.fillet_with(a, &[e], &conic(size)).unwrap().bodies[0];
        near(volume(&k, b), 3000.0 - 9.0 / 6.0 * 10.0);
    }
    // Two radii on edges that don't meet.
    let across = edge_at(&k, a, [20.0, 15.0, 5.0]);
    let laws = [(e, 1.0), (across, 2.0)].map(|(e, r)| FilletLaw::linear(e, vec![(0.0, r)]));
    let b = k.fillet_variable(a, &laws, true).unwrap();
    near(volume(&k, b.bodies[0]), 3000.0 - ROUND * 5.0 * 10.0);
    for edge in [e, across] {
        let o = Origin::FromEdge { body: a, edge };
        assert_eq!(
            b.history.generated.iter().filter(|(_, x)| *x == o).count(),
            1
        );
    }
    // A radius that grows from the start: wider at that end, between the two rounds.
    let start = k
        .edges(a)
        .unwrap()
        .iter()
        .find(|x| x.id == e)
        .unwrap()
        .start;
    let b = k
        .fillet_variable(
            a,
            &[FilletLaw::linear(e, vec![(0.0, 3.0), (1.0, 1.0)])],
            true,
        )
        .unwrap()
        .bodies[0];
    let taken = 3000.0 - volume(&k, b);
    assert!(taken > ROUND * 10.0 && taken < ROUND * 90.0, "{taken}");
    let c = k.mass_properties(b).unwrap().center_of_mass.z;
    assert_eq!(c > 5.0, start.z < 5.0, "the wide end is the edge's start");
    // Two faces, and a rib's full round.
    let (front, side) = (
        face_at(&k, a, [9.0, 0.0, 5.0]),
        face_at(&k, a, [0.0, 7.0, 5.0]),
    );
    let b = k.fillet_faces(a, front, side, 2.0).unwrap();
    near(volume(&k, b.bodies[0]), 3000.0 - ROUND * 4.0 * 10.0);
    let o = Origin::FromEdge { body: a, edge: e };
    assert!(b.history.generated.iter().any(|(_, x)| *x == o));
    let back = face_at(&k, a, [9.0, 15.0, 5.0]);
    let b = k.full_round(a, front, side, back);
    near(
        volume(&k, b.unwrap().bodies[0]),
        3000.0 - 10.0 * 7.5 * 7.5 * (2.0 - FRAC_PI_2),
    );
}

#[test]
fn chamfers_take_their_triangles_from_the_right_faces() {
    with!(k: "extrude", "chamfer", "chamfer_two");
    let b = same_names(&mut k, |m| {
        let a = m.step(|k| {
            let outline = region(rect((0.0, 0.0), (20.0, 15.0), 1), vec![], 7);
            k.extrude(&top(vec![outline]), Extent::Blind(10.0))
        });
        let e = [[0.0, 0.0, 5.0], [20.0, 15.0, 5.0]].map(|p| edge_at(m.k, a, p));
        m.step(|k| k.chamfer(a, &e, ChamferSpec::EqualDistance(2.0)));
    });
    near(volume(&k, b), 3000.0 - 2.0 * 2.0 * 10.0);
    // Two distances: 1 along the named face and 3 along the other, on two edges at once.
    let a = block(&mut k, (0.0, 0.0), (20.0, 15.0), 10.0);
    let edges = [[0.0, 0.0, 5.0], [20.0, 15.0, 5.0]].map(|p| edge_at(&k, a, p));
    let (front, back) = (
        face_at(&k, a, [9.0, 0.0, 5.0]),
        face_at(&k, a, [9.0, 15.0, 5.0]),
    );
    for spec in [
        ChamferSpec::TwoDistances(1.0, 3.0),
        ChamferSpec::DistanceAngle {
            distance: 1.0,
            angle: 3.0f64.atan(),
        },
    ] {
        let opts = ChamferOpts::new(spec).first_on(front).first_on(back);
        let r = k.chamfer_with(a, &edges, &opts).unwrap();
        let b = r.bodies[0];
        near(volume(&k, b), 3000.0 - 2.0 * 1.5 * 10.0);
        // (The front face, 20 long, lost a millimetre at one end and the side lost three.)
        let sizes = |p: [f64; 3]| {
            let f = face_at(&k, b, p);
            k.faces(b).unwrap().iter().find(|x| x.id == f).unwrap().area
        };
        near(sizes([9.0, 0.0, 5.0]), 190.0);
        near(sizes([0.0, 7.0, 5.0]), 120.0);
        assert_eq!(r.history.generated.len(), 2);
    }
}

#[test]
fn a_corner_of_three_chamfers_closes_at_a_point() {
    with!(k: "extrude", "chamfer");
    let a = block(&mut k, (0.0, 0.0), (20.0, 15.0), 10.0);
    let e = [[0.0, 0.0, 5.0], [0.0, 7.0, 10.0], [9.0, 0.0, 10.0]].map(|p| edge_at(&k, a, p));
    let d = 2.0;
    let opts = ChamferOpts::new(ChamferSpec::EqualDistance(d));
    let b = k.chamfer_with(a, &e, &opts).unwrap().bodies[0];
    // Three prisms of d²/2, less what they share by the corner: what is cut of its cube of side
    // d lies under x + y, y + z or z + x = d, which leaves a quarter of it.
    let along = 10.0 + 15.0 + 20.0 - 3.0 * d;
    near(
        volume(&k, b),
        3000.0 - 0.5 * d * d * along - 0.75 * d * d * d,
    );
    let flat = ChamferOpts {
        corners: ChamferCorners::Flat,
        ..opts
    };
    let flat = k.chamfer_with(a, &e, &flat);
    assert!(matches!(flat, Err(KernelError::Unsupported(_))), "{flat:?}");
}

/// The protocol's shell is sharp inside a concave edge: one asked to be round there is refused,
/// where there is such an edge.
#[test]
fn a_shell_rounded_inside_a_corner_is_refused() {
    with!(k: "extrude", "shell");
    let corners = [
        (0.0, 0.0),
        (30.0, 0.0),
        (30.0, 10.0),
        (10.0, 10.0),
        (10.0, 30.0),
        (0.0, 30.0),
    ]
    .map(|(x, y)| p2(x, y));
    let l = Loop {
        curves: (0..6)
            .map(|i| line(corners[i], corners[(i + 1) % 6], i as u64))
            .collect(),
    };
    let a = k
        .extrude(&top(vec![region(l, vec![], 7)]), Extent::Blind(10.0))
        .unwrap()
        .bodies[0];
    let lid = face_at(&k, a, [5.0, 5.0, 10.0]);
    let round = k.shell(a, &[lid], 1.0);
    assert!(
        matches!(round, Err(KernelError::Unsupported(_))),
        "{round:?}"
    );
    let sharp = ShellSpec {
        remove: vec![lid],
        thickness: 1.0,
        outward: false,
        hollow: false,
        sharp: true,
        nothing_hollowed: NothingHollowed::Refuse,
    };
    let b = k.shell_with(a, &sharp).unwrap().bodies[0];
    // (Where the walls' insides meet at the L's corner, an adapter whose `join` is an arc leaves
    // its wall round: the cadrs one does.)
    let sharp = 5000.0 - 9.0 * (28.0 * 8.0 + 8.0 * 20.0);
    let v = volume(&k, b);
    assert!(
        v <= sharp + 1e-6 && v >= sharp - ROUND * 9.0 - 1e-6,
        "{v} of {sharp}"
    );
}

#[test]
fn a_wire_holds_its_curves() {
    with!(k: "extrude", "union");
    let w = k.create_wire(&bent_path()).unwrap().bodies[0];
    assert_eq!(k.body_class(w).unwrap(), BodyClass::Wire);
    assert_eq!(k.edges(w).unwrap().len(), 3);
    let a = block(&mut k, (0.0, 0.0), (20.0, 15.0), 10.0);
    let r = k.boolean(BoolOp::Union, a, &[w]);
    assert!(matches!(r, Err(KernelError::Unsupported(_))), "{r:?}");
}

#[test]
fn shells_drafts_and_offsets_move_the_faces_they_name() {
    with!(k: "extrude", "shell", "draft", "offset", "offset_faces", "move_faces");
    let outline = || top(vec![region(rect((0.0, 0.0), (20.0, 15.0), 1), vec![], 7)]);
    let cup = same_names(&mut k, |m| {
        let a = m.step(|k| k.extrude(&outline(), Extent::Blind(10.0)));
        let lid = face_at(m.k, a, [9.0, 7.0, 10.0]);
        m.step(|k| k.shell(a, &[lid], 1.0));
    });
    near(volume(&k, cup), 3000.0 - 18.0 * 13.0 * 9.0);
    let a = block(&mut k, (0.0, 0.0), (20.0, 15.0), 10.0);
    let hollow = ShellSpec {
        remove: vec![],
        thickness: 1.0,
        outward: false,
        hollow: true,
        sharp: false,
        nothing_hollowed: NothingHollowed::Refuse,
    };
    let b = k.shell_with(a, &hollow).unwrap().bodies[0];
    near(volume(&k, b), 3000.0 - 18.0 * 13.0 * 8.0);
    assert_eq!(k.betti_numbers(b).unwrap(), [1, 0, 1]);
    // A side leant in by the angle from the bottom, and leant out.
    for (angle, sign) in [(0.1f64, -1.0), (-0.1, 1.0)] {
        let b = same_names(&mut k, |m| {
            let a = m.step(|k| k.extrude(&outline(), Extent::Blind(10.0)));
            let side = face_at(m.k, a, [0.0, 7.0, 5.0]);
            let spec = DraftSpec {
                faces: vec![side],
                angle,
                pull: Vector3::z_axis(),
                neutral: Point3::origin(),
                neutral_normal: None,
                tangent_propagation: false,
            };
            m.step(|k| k.draft(a, &spec));
        });
        near(
            volume(&k, b),
            3000.0 + sign * 0.5 * 100.0 * 0.1f64.tan() * 15.0,
        );
    }
    // Steiner's formula for a box grown by a ball.
    let grown = |sharp| OffsetSpec {
        distance: 2.0,
        faces: vec![],
        sharp,
    };
    let b = same_names(&mut k, |m| {
        let a = m.step(|k| k.extrude(&outline(), Extent::Blind(10.0)));
        m.step(|k| k.offset(a, &grown(false)));
    });
    let faces = 2.0 * (20.0 * 15.0 + 20.0 * 10.0 + 15.0 * 10.0);
    let edges = FRAC_PI_4 * 4.0 * 4.0 * (20.0 + 15.0 + 10.0);
    near(
        volume(&k, b),
        3000.0 + 2.0 * faces + edges + 4.0 / 3.0 * PI * 8.0,
    );
    let b = k.offset(a, &grown(true)).unwrap().bodies[0];
    near(volume(&k, b), 24.0 * 19.0 * 14.0);
    // One face out, by its distance and by a move.
    let top_of = |k: &ProtocolKernel| face_at(k, a, [9.0, 7.0, 10.0]);
    let up = top_of(&k);
    let one = OffsetSpec {
        distance: 0.0,
        faces: vec![(up, 3.0)],
        sharp: true,
    };
    let lift = Motion::translation(Vector3::new(0.0, 0.0, 3.0));
    for r in [
        k.offset(a, &one).unwrap(),
        k.move_faces(a, &[up], &lift).unwrap(),
    ] {
        near(volume(&k, r.bodies[0]), 20.0 * 15.0 * 13.0);
        assert!(r.history.deleted.is_empty() && r.history.generated.is_empty());
        assert_eq!(r.history.modified.len(), 6);
    }
}

#[test]
fn a_thickened_face_is_a_plate() {
    with!(k: "extrude", "thicken", "union");
    let a = block(&mut k, (0.0, 0.0), (20.0, 15.0), 10.0);
    let spec = ThickenSpec {
        bodies: vec![],
        faces: vec![FaceInput {
            body: a,
            face: face_at(&k, a, [9.0, 7.0, 10.0]),
            source: 0,
        }],
        profiles: vec![],
        along: 2.0,
        against: 1.0,
        sharp: true,
        source: 4,
    };
    let b = k.thicken_surfaces(&spec).unwrap().bodies[0];
    near(volume(&k, b), 300.0 * 3.0);
    let bb = k.bounding_box(b).unwrap();
    assert!((bb.min.z - 9.0).abs() < 1e-6 && (bb.max.z - 12.0).abs() < 1e-6);
}

#[test]
fn a_split_by_a_plane_loses_nothing_and_its_pieces_go_on() {
    with!(k: "extrude", "split", "read_step", "union");
    let plane = Plane {
        origin: Point3::new(7.0, 0.0, 0.0),
        x_dir: Vector3::y_axis(),
        normal: Vector3::x_axis(),
    };
    let b = same_names(&mut k, |m| {
        let a = m.step(|k| {
            let outline = region(rect((0.0, 0.0), (20.0, 15.0), 1), vec![], 7);
            k.extrude(&top(vec![outline]), Extent::Blind(10.0))
        });
        m.step(|k| k.split(a, &SplitTool::Plane(plane), 3));
    });
    near(volume(&k, b), 3000.0);
    let halves = k.split_solids(b).unwrap();
    let mut v: Vec<f64> = halves.iter().map(|h| volume(&k, h.bodies[0])).collect();
    v.sort_by(f64::total_cmp);
    near(v[0], 1050.0);
    near(v[1], 1950.0);
    let whole = k
        .boolean(BoolOp::Union, halves[0].bodies[0], &[halves[1].bodies[0]])
        .unwrap()
        .bodies[0];
    near(volume(&k, whole), 3000.0);
    // (Six, or the four cut through still in two.)
    assert!([6, 10].contains(&k.face_count(whole).unwrap()));
    let miss = Plane {
        origin: Point3::new(70.0, 0.0, 0.0),
        ..plane
    };
    assert!(k.split(whole, &SplitTool::Plane(miss), 3).is_err());
}

#[test]
fn moved_bodies_keep_their_ids_and_go_on() {
    with!(k: "extrude", "transform", "difference", "read_step");
    let a = block(&mut k, (0.0, 0.0), (20.0, 15.0), 10.0);
    let turn = Motion::rotation(
        &Axis {
            origin: Point3::new(3.0, 0.0, 0.0),
            dir: Unit::new_normalize(Vector3::new(1.0, 1.0, 0.5)),
        },
        0.7,
    );
    let mirror = Motion::reflection(Point3::new(5.0, 0.0, 0.0), Vector3::x_axis());
    for m in [turn, mirror] {
        let b = k.transform_motion(a, &m).unwrap().bodies[0];
        near(volume(&k, b), 3000.0);
        for (f, g) in k.faces(a).unwrap().iter().zip(k.faces(b).unwrap()) {
            assert_eq!(f.id, g.id);
            assert!((m.point(&f.center) - g.center).norm() < 1e-6);
        }
        // The adapter's solid moved as its mirror did: less the native kernel's there, nothing is
        // left.
        let mut native = DefaultKernel::new();
        let same = block(&mut native, (0.0, 0.0), (20.0, 15.0), 10.0);
        let same = native.transform_motion(same, &m).unwrap().bodies[0];
        let there = k
            .import_step(&native.export_step(&[same]).unwrap())
            .unwrap()[0];
        let none = k.boolean(BoolOp::Subtract, b, &[there]);
        assert!(matches!(none, Err(KernelError::EmptyResult(_))), "{none:?}");
    }
    let b = k.scale(a, Point3::new(1.0, 2.0, 3.0), 0.5).unwrap().bodies[0];
    near(volume(&k, b), 3000.0 / 8.0);
    let Some(mut k) = adapter(&["extrude", "affine"]) else {
        return;
    };
    let a = block(&mut k, (0.0, 0.0), (20.0, 15.0), 10.0);
    let shear = Matrix3::new(1.0, 0.3, 0.0, 0.0, 2.0, 0.0, 0.1, 0.0, 1.0);
    let b = k.transform_affine(a, shear, Vector3::zeros()).unwrap();
    near(volume(&k, b.bodies[0]), 3000.0 * shear.determinant());
}

// Queries and files.

#[test]
fn queries_agree_with_the_solid() {
    with!(k: "extrude", "difference");
    let a = block(&mut k, (0.0, 0.0), (20.0, 15.0), 10.0);
    let hole = region(circle((8.0, 7.0), 3.0, 11), vec![], 8);
    let rod = k
        .extrude(&top(vec![hole]), Extent::Blind(10.0))
        .unwrap()
        .bodies[0];
    let b = k.boolean(BoolOp::Subtract, a, &[rod]).unwrap().bodies[0];
    let at = [
        Point3::new(1.0, 1.0, 1.0),
        Point3::new(8.0, 7.0, 5.0),
        Point3::new(11.0, 7.0, 5.0),
    ];
    let want = [
        PointClass::Inside,
        PointClass::Outside,
        PointClass::OnBoundary,
    ];
    assert_eq!(k.classify_many(b, &at, 1e-7).unwrap(), want);
    assert_eq!(k.betti_numbers(b).unwrap(), [1, 1, 0]);
    let cut = k
        .section_area(b, Point3::new(0.0, 0.0, 5.0), Vector3::z())
        .unwrap();
    near(cut, 300.0 - 9.0 * PI);
    let bend = k.curvatures_at(b, &at[2..]).unwrap()[0].unwrap();
    assert!(bend[0].abs() < 1e-9 && (bend[1] + 1.0 / 3.0).abs() < 1e-9);
    let met = k.interference(a, rod).unwrap();
    near(met.volume, 90.0 * PI);
    assert!(met.gap == 0.0);
    // The centre and inertia of a box less a rod's, by the parallel axis theorem.
    let m = k.mass_properties(b).unwrap();
    let (v, r) = (3000.0, 90.0 * PI);
    near(m.center_of_mass.x, (v * 10.0 - r * 8.0) / (v - r));
    let mesh = k.tessellate(b, Tessellation::default()).unwrap();
    assert_eq!(mesh.edges.len(), k.edges(b).unwrap().len());
}

#[test]
fn a_body_from_a_file_is_sent_when_it_is_first_used() {
    with!(k: "read_step", "fillet", "difference");
    let mut native = DefaultKernel::new();
    let a = block(&mut native, (0.0, 0.0), (20.0, 15.0), 10.0);
    let file = native.export_step(&[a]).unwrap();
    let b = k.import_step(&file).unwrap()[0];
    let saved = k.write_body(b).unwrap();
    let c = k.read_body(&saved).unwrap();
    for b in [b, c] {
        let e = edge_at(&k, b, [0.0, 0.0, 5.0]);
        let f = k.fillet(b, &[e], 2.0).unwrap().bodies[0];
        near(volume(&k, f), 3000.0 - ROUND * 4.0 * 10.0);
    }
}

#[test]
fn forks_work_side_by_side_and_come_back() {
    with!(k: "extrude", "difference");
    let a = block(&mut k, (0.0, 0.0), (20.0, 15.0), 10.0);
    let forks: Vec<_> = std::thread::scope(|s| {
        let threads: Vec<_> = (0..4)
            .map(|i| {
                let mut fork = k.fork();
                s.spawn(move || {
                    let tool = block(&mut fork, (3.0 * i as f64, 0.0), (1.0, 1.0), 10.0);
                    let r = fork.boolean(BoolOp::Subtract, a, &[tool]).unwrap();
                    (fork, r.bodies[0])
                })
            })
            .collect();
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    });
    for (fork, b) in forks {
        k.absorb(fork);
        near(volume(&k, b), 2990.0);
        let same = k.boolean(BoolOp::Intersect, a, &[b]).unwrap().bodies[0];
        near(volume(&k, same), 2990.0);
    }
}

#[test]
fn what_the_protocol_lacks_is_refused_not_made_another_way() {
    with!(k: "extrude", "fillet");
    let profile = top(vec![region(rect((0.0, 0.0), (20.0, 15.0), 1), vec![], 7)]);
    let refused = |r: Result<OpResult>| {
        assert!(matches!(r, Err(KernelError::Unsupported(_))), "{r:?}");
    };
    let up = Vector3::z_axis();
    let sheet = ExtrudeSpec {
        body: BodyKind::Surface,
        ..ExtrudeSpec::blind(up, 5.0)
    };
    refused(k.extrude_with(&profile, &sheet));
    let leaning = Unit::new_normalize(Vector3::new(0.1, 0.0, 1.0));
    refused(k.extrude_with(&profile, &ExtrudeSpec::blind(leaning, 5.0)));
    let wavy = Loop {
        curves: vec![
            line(p2(0.0, 0.0), p2(6.0, 0.0), 1),
            Curve2::Bezier {
                poles: [p2(6.0, 0.0), p2(6.0, 4.0), p2(0.0, 2.0), p2(0.0, 0.0)],
                source: Some(2),
            },
        ],
    };
    refused(k.extrude(&top(vec![region(wavy, vec![], 7)]), Extent::Blind(1.0)));
    let a = block(&mut k, (0.0, 0.0), (20.0, 15.0), 10.0);
    refused(k.simplify(a));
    let e = edge_at(&k, a, [0.0, 0.0, 5.0]);
    let by_width = FilletSpec {
        size: FilletSize::Width(2.0),
        ..FilletSpec::radius(2.0)
    };
    refused(k.fillet_with(a, &[e], &by_width));
    let nan = k.fillet(a, &[e], f64::NAN);
    assert!(
        matches!(nan, Err(KernelError::InvalidParameter(_))),
        "{nan:?}"
    );
    // What the kernel itself declines comes back as its error, and the session goes on.
    assert!(k.fillet(a, &[e], 500.0).is_err());
    near(volume(&k, a), 3000.0);
}

// An adapter that misbehaves.

fn script(text: &str) -> Vec<String> {
    ["sh", "-c", text].map(str::to_owned).to_vec()
}

const HELLO: &str = r#"{"ok":{"name":"script","version":"0","tolerance":1e-7,"configuration":"","protocol":"1.1.0","supports":["write_step","box","volume"]}}"#;

fn cube() -> Primitive {
    Primitive::Box {
        min: Point3::origin(),
        max: Point3::new(1.0, 1.0, 1.0),
    }
}

#[cfg(unix)]
#[test]
fn an_adapter_that_is_not_one_is_refused_at_the_start() {
    let none = ["no-such-program-here".to_owned()];
    assert!(ProtocolKernel::open(&none).is_err());
    assert!(ProtocolKernel::open(&[]).is_err());
    assert!(ProtocolKernel::open(&script("exit 0")).is_err());
    assert!(ProtocolKernel::open(&script("echo hello")).is_err());
    let later = HELLO.replace("1.1.0", "2.0.0");
    assert!(ProtocolKernel::open(&script(&format!("echo '{later}'; cat"))).is_err());
    let mute = HELLO.replace("\"write_step\",", "");
    let k = ProtocolKernel::open(&script(&format!("echo '{mute}'; cat")));
    assert!(matches!(k, Err(KernelError::Unsupported(_))), "{k:?}");
}

#[cfg(unix)]
#[test]
fn a_worker_that_hangs_dies_or_babbles_is_an_error() {
    let open = |rest: &str| {
        let text = format!("read -r l; echo '{HELLO}'; read -r l; {rest}");
        ProtocolKernel::open_within(&script(&text), Duration::from_millis(500)).unwrap()
    };
    let hung = open("exec sleep 60").primitive(&cube());
    assert!(
        matches!(hung, Err(KernelError::BudgetExhausted { .. })),
        "{hung:?}"
    );
    for rest in [
        "exit 3",
        "echo nonsense",
        "echo '{}'",
        r#"echo '{"ok":"a"}'"#,
        r#"echo '{"crash":"overflow"}'"#,
    ] {
        let r = open(rest).primitive(&cube());
        assert!(
            matches!(r, Err(KernelError::OperationFailed(_))),
            "{rest}: {r:?}"
        );
    }
    let declined = open(r#"echo '{"err":"no","kind":"invalid"}'"#).primitive(&cube());
    assert!(
        matches!(declined, Err(KernelError::InvalidParameter(_))),
        "{declined:?}"
    );
}

/// A solid whose file is not the solid the adapter measures is an error, not a part.
#[cfg(unix)]
#[test]
fn a_file_that_is_another_solid_is_refused() {
    let mut native = DefaultKernel::new();
    let b = native.primitive(&cube()).unwrap().bodies[0];
    let file = String::from_utf8(native.export_step(&[b]).unwrap()).unwrap();
    let reply = serde_json::json!({ "ok": file }).to_string();
    let dir = std::env::temp_dir().join(format!("cadrs-protocol-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("reply");
    std::fs::write(&path, reply + "\n").unwrap();
    let open = |volume: f64| {
        let text = format!(
            r#"while read -r l; do case "$l" in
                *hello*) echo '{HELLO}' ;;
                *write_step*) cat '{}' ;;
                *volume*) echo '{{"ok":{volume}}}' ;;
                *) echo '{{"ok":1}}' ;;
            esac; done"#,
            path.display()
        );
        ProtocolKernel::open(&script(&text)).unwrap()
    };
    let right = open(1.0).primitive(&cube());
    let wrong = open(1.001).primitive(&cube());
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(right.is_ok(), "{right:?}");
    assert!(
        matches!(wrong, Err(KernelError::InvalidResult { .. })),
        "{wrong:?}"
    );
}

/// A worker that dies takes its solids with it: the bodies made before are sent to the next one.
#[cfg(unix)]
#[test]
fn bodies_outlive_their_worker() {
    let Some(k) = adapter(&["extrude", "read_step", "difference"]) else {
        return;
    };
    drop(k);
    let line = std::env::var(ADAPTER_ENV).unwrap();
    // The adapter behind a pipe that closes after a few requests.
    let run = |requests: usize| {
        let text = format!(
            r#"i=0; while [ $i -lt {requests} ] && IFS= read -r l; do
                printf '%s\n' "$l"; i=$((i+1)); done | {line}"#
        );
        ProtocolKernel::open(&script(&text)).unwrap()
    };
    let mut k = run(16);
    let a = block(&mut k, (0.0, 0.0), (20.0, 15.0), 10.0);
    let mut failed = 0;
    let mut made = 0;
    for i in 0..8 {
        // (Each takes about eight requests: a worker lasts for one or two.)
        let profile = top(vec![region(
            rect((i as f64, 0.0), (1.0, 1.0), 1),
            vec![],
            7,
        )]);
        let tool = match k.extrude(&profile, Extent::Blind(10.0)) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("extrude: {e:?}");
                failed += 1;
                continue;
            }
        };
        match k.boolean(BoolOp::Subtract, a, &tool.bodies) {
            Ok(r) => {
                near(volume(&k, r.bodies[0]), 2990.0);
                made += 1;
            }
            Err(e) => {
                eprintln!("boolean: {e:?}");
                assert!(matches!(e, KernelError::OperationFailed(_)), "{e:?}");
                failed += 1;
            }
        }
    }
    assert!(failed > 0 && made > 0, "{failed} failed, {made} made");
}
