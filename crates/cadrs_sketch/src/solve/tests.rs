use super::*;
use crate::constraint::{ConstraintKind, Fit, fit, rectangle_constraints};
use crate::{Curve, Dimension, SketchEntity, SketchOp};

fn v(x: f64, y: f64) -> Vec2 {
    Vec2::new(x, y)
}

fn line(s: &mut Sketch, a: Vec2, b: Vec2) -> (CurveId, PointId, PointId) {
    let pa = s.ensure_point(a);
    let pb = s.ensure_point(b);
    let c = s.curves.insert(Curve {
        kind: CurveKind::Line { a: pa, b: pb },
        construction: false,
    });
    (c, pa, pb)
}

fn circle(s: &mut Sketch, c: Vec2, r: f64) -> CurveId {
    let center = s.add_point(c);
    s.curves.insert(Curve {
        kind: CurveKind::Circle { center, radius: r },
        construction: false,
    })
}

fn arc(s: &mut Sketch, c: Vec2, a: Vec2, b: Vec2) -> CurveId {
    let center = s.ensure_point(c);
    let start = s.ensure_point(a);
    let end = s.ensure_point(b);
    s.curves.insert(Curve {
        kind: CurveKind::Arc { center, start, end },
        construction: false,
    })
}

/// A rectangle from the rectangle tool: its sides (bottom, right, top, left) and corners.
fn rect(s: &mut Sketch, a: Vec2, c: Vec2) -> ([CurveId; 4], [PointId; 4]) {
    let corners = [a, v(c.x, a.y), c, v(a.x, c.y)];
    SketchOp::Batch(vec![
        SketchOp::AddPolyline {
            points: corners.to_vec(),
            closed: true,
            construction: false,
            label: "Add rectangle",
        },
        SketchOp::AddConstraints(rectangle_constraints(corners)),
    ])
    .apply(s)
    .unwrap();
    let ids = corners.map(|p| s.point_at(p, 1e-9).unwrap());
    let side = |i: usize| {
        let (p, q) = (ids[i], ids[(i + 1) % 4]);
        s.curves
            .keys()
            .find(|k| {
                s.curve_ends(*k)
                    .is_some_and(|(x, y)| (x, y) == (p, q) || (x, y) == (q, p))
            })
            .unwrap()
    };
    ([side(0), side(1), side(2), side(3)], ids)
}

fn cref(c: CurveId) -> CurveRef {
    CurveRef::Curve(c)
}

fn pref(p: PointId) -> PointRef {
    PointRef::Point(p)
}

fn add(s: &mut Sketch, c: Constraint) {
    SketchOp::AddConstraint {
        constraints: vec![c],
        label: "test",
    }
    .apply(s)
    .unwrap();
}

fn max_residual(s: &Sketch) -> f64 {
    let sys = System::new(s, &HashSet::new());
    let all: Vec<usize> = (0..sys.eqs.len()).collect();
    sys.max_residual(&all)
}

// ---------------------------------------------------------------------------------------------
// Residuals and Jacobians

/// Every equation's Jacobian matches central finite differences.
fn check_jacobian(s: &Sketch) {
    let sys = System::new(s, &HashSet::new());
    assert!(!sys.eqs.is_empty());
    let vars: Vec<usize> = (0..sys.x.len()).collect();
    let all: Vec<usize> = (0..sys.eqs.len()).collect();
    let j = sys.jacobian(&vars, &all);
    let h = 1e-6;
    for (row, eq) in sys.eqs.iter().enumerate() {
        for &c in &vars {
            let mut xp = sys.x.clone();
            let mut xm = sys.x.clone();
            xp[c] += h;
            xm[c] -= h;
            let fd = (eq.residual(&xp) - eq.residual(&xm)) / (2.0 * h);
            assert!(
                (fd - j[(row, c)]).abs() < 1e-5 * (1.0 + fd.abs()),
                "{:?}: d/dx{c} analytic {} vs finite difference {fd}",
                eq.kind,
                j[(row, c)]
            );
        }
    }
}

#[test]
fn jacobians_match_finite_differences() {
    // A deliberately unsolved sketch with every kind of equation.
    let mut s = Sketch::new();
    let (l1, a1, b1) = line(&mut s, v(0.3, 0.1), v(10.0, 2.0));
    let (l2, a2, _) = line(&mut s, v(-3.0, 5.0), v(4.0, 11.0));
    let c1 = circle(&mut s, v(20.0, 3.0), 4.0);
    let c2 = circle(&mut s, v(31.0, 5.0), 6.5);
    let ar = arc(&mut s, v(-10.0, -10.0), v(-4.0, -9.0), v(-12.0, -3.5));
    let ar2 = arc(&mut s, v(5.0, -20.0), v(9.0, -19.0), v(3.0, -15.0));
    let lone = s.add_point(v(7.0, 7.5));
    use ConstraintOf as C;
    let cs = [
        C::Coincident(pref(lone), PointRef::Origin),
        C::Coincident(pref(lone), pref(a2)),
        C::PointOnCurve(pref(lone), cref(l1)),
        C::PointOnCurve(pref(lone), CurveRef::XAxis),
        C::PointOnCurve(pref(lone), cref(c1)),
        C::PointOnCurve(pref(lone), cref(ar)),
        C::Midpoint(pref(lone), cref(l2)),
        C::Midpoint(pref(lone), cref(ar2)),
        C::Horizontal(Orient::Line(cref(l1))),
        C::Vertical(Orient::Points(pref(a1), pref(b1))),
        C::Parallel(cref(l1), cref(l2)),
        C::Parallel(cref(l1), CurveRef::YAxis),
        C::Perpendicular(cref(l1), cref(l2)),
        C::Tangent(cref(l1), cref(c1)),
        C::Tangent(cref(ar), cref(l2)),
        C::Tangent(cref(c1), cref(c2)),
        C::Tangent(cref(ar), cref(ar2)),
        C::Tangent(cref(c2), cref(ar2)),
        C::Equal(cref(l1), cref(l2)),
        C::Equal(cref(c1), cref(ar)),
        C::Equal(cref(ar2), cref(ar)),
        C::Concentric(cref(c1), cref(ar)),
        C::SymmetricPoints(pref(lone), pref(b1), cref(l2)),
        C::SymmetricCurves(cref(c1), cref(c2), cref(l2)),
        C::SymmetricCurves(cref(ar), cref(ar2), cref(l1)),
        C::SymmetricCurves(cref(l1), cref(l2), CurveRef::YAxis),
        C::EqualOffset(cref(l1), cref(l2), cref(c1), cref(ar)),
        C::EqualOffset(cref(ar2), cref(ar), cref(l2), cref(l1)),
    ];
    for c in cs {
        s.constraints.insert(c);
    }
    for kind in [
        DimensionKind::Horizontal { a: a1, b: b1 },
        DimensionKind::Vertical { a: a1, b: b1 },
        DimensionKind::Aligned { a: a1, b: a2 },
        DimensionKind::Diameter { curve: c2 },
        DimensionKind::Radius { curve: ar },
        DimensionKind::ArcLength { curve: ar },
        DimensionKind::ArcAngle { curve: ar2 },
        DimensionKind::PointLine {
            p: pref(lone),
            line: cref(l1),
        },
        DimensionKind::PointLine {
            p: PointRef::Origin,
            line: cref(l2),
        },
        DimensionKind::PointLine {
            p: pref(a2),
            line: CurveRef::XAxis,
        },
        DimensionKind::Angle {
            a: cref(l1),
            b: cref(l2),
            flip_a: false,
            flip_b: false,
            ccw: None,
        },
        DimensionKind::Angle {
            a: cref(l1),
            b: cref(l2),
            flip_a: true,
            flip_b: false,
            ccw: None,
        },
        DimensionKind::Angle {
            a: cref(l2),
            b: CurveRef::YAxis,
            flip_a: false,
            flip_b: true,
            ccw: None,
        },
        DimensionKind::PointCircle {
            p: pref(lone),
            circle: c1,
            far: false,
        },
        DimensionKind::PointCircle {
            p: pref(a1),
            circle: ar,
            far: true,
        },
        DimensionKind::LineCircle {
            line: cref(l1),
            circle: c2,
            far: false,
        },
        DimensionKind::LineCircle {
            line: cref(l2),
            circle: ar2,
            far: true,
        },
        DimensionKind::CircleCircle {
            a: c1,
            b: ar2,
            far_a: false,
            far_b: true,
            axis: None,
        },
        DimensionKind::CircleCircle {
            a: ar,
            b: ar2,
            far_a: true,
            far_b: false,
            axis: None,
        },
        DimensionKind::Offset {
            source: l1,
            target: l2,
        },
        DimensionKind::Offset {
            source: ar,
            target: c2,
        },
    ] {
        s.dimensions.insert(Dimension {
            kind,
            value: 3.0,
            offset: 0.0,
            along: 0.0,
            driven: false,
        });
    }
    check_jacobian(&s);
    // Every constraint above made at least one equation.
    let sys = System::new(&s, &HashSet::new());
    for (k, _) in &s.constraints {
        assert!(sys.eqs.iter().any(|e| e.source == Source::Constraint(k)));
    }
    assert_eq!(
        sys.eqs.iter().filter(|e| e.kind == Kind::ArcEnd).count(),
        2,
        "one implicit equation per arc"
    );
}

#[test]
fn residuals_are_zero_on_satisfied_geometry() {
    let mut s = Sketch::new();
    let (l, ..) = line(&mut s, v(0.0, 3.0), v(10.0, 3.0));
    // Tangent to y = 3 and through the origin.
    let c = circle(&mut s, v(21f64.sqrt(), -2.0), 5.0);
    let a = arc(&mut s, v(0.0, 0.0), v(2.0, 0.0), v(0.0, 2.0));
    use ConstraintOf as C;
    s.constraints.insert(C::Horizontal(Orient::Line(cref(l))));
    s.constraints.insert(C::Tangent(cref(l), cref(c)));
    s.constraints.insert(C::Parallel(cref(l), CurveRef::XAxis));
    s.constraints
        .insert(C::Perpendicular(cref(l), CurveRef::YAxis));
    s.constraints
        .insert(C::PointOnCurve(PointRef::Origin, cref(c)));
    assert!(max_residual(&s) < 1e-12);
    let _ = a;
}

// ---------------------------------------------------------------------------------------------
// Solving

/// Sets a driving dimension of `kind` to `value` as the Dimension tool does.
fn set_dim(s: &mut Sketch, kind: DimensionKind, value: f64) {
    SketchOp::SetDimension {
        dimension: Dimension::new(kind, value, 20.0),
        moves: vec![],
        radii: vec![],
    }
    .apply(s)
    .unwrap();
}

#[test]
fn arc_angle_and_length_hold_short_and_long_arcs() {
    // #799: a quarter arc, and one sweeping 270° (past 180°, where the turn's sine changes
    // sign), each given an angle and then a length with its radius fixed.
    for (end, angle, length) in [(v(0.0, 10.0), 60.0, 20.0), (v(0.0, -10.0), 300.0, 40.0)] {
        let mut s = Sketch::new();
        let a = arc(&mut s, v(0.0, 0.0), v(10.0, 0.0), end);
        let CurveKind::Arc { center, start, .. } = s.curves[a].kind else {
            unreachable!()
        };
        add(
            &mut s,
            ConstraintOf::Coincident(pref(center), PointRef::Origin),
        );
        add(&mut s, ConstraintOf::FixPoint(pref(start)));
        set_dim(&mut s, DimensionKind::Radius { curve: a }, 10.0);
        set_dim(&mut s, DimensionKind::ArcAngle { curve: a }, angle);
        let g = s.arc_geom(a).unwrap();
        assert!((g.sweep.to_degrees() - angle).abs() < 1e-6, "{g:?}");
        assert!((g.radius - 10.0).abs() < 1e-6);
        assert_eq!(analyze(&s).dof, 0);

        // The length in place of the angle: the end moves along the circle to it.
        let angle_dim = s
            .dimensions
            .iter()
            .find(|(_, d)| matches!(d.kind, DimensionKind::ArcAngle { .. }))
            .unwrap()
            .0;
        s.dimensions.remove(angle_dim);
        set_dim(&mut s, DimensionKind::ArcLength { curve: a }, length);
        let g = s.arc_geom(a).unwrap();
        assert!((g.radius * g.sweep - length).abs() < 1e-6, "{g:?}");
        assert!((g.radius - 10.0).abs() < 1e-6);
        assert_eq!(analyze(&s).dof, 0);
    }
}

#[test]
fn an_arc_longer_than_its_circle_conflicts() {
    // R10 held: no arc of it is 70 long (a whole turn is 62.8), past where its ends meet.
    let mut s = Sketch::new();
    let a = arc(&mut s, v(0.0, 0.0), v(10.0, 0.0), v(0.0, 10.0));
    let CurveKind::Arc { center, start, .. } = s.curves[a].kind else {
        unreachable!()
    };
    add(
        &mut s,
        ConstraintOf::Coincident(pref(center), PointRef::Origin),
    );
    add(&mut s, ConstraintOf::FixPoint(pref(start)));
    set_dim(&mut s, DimensionKind::Radius { curve: a }, 10.0);
    set_dim(&mut s, DimensionKind::ArcLength { curve: a }, 70.0);
    assert!(!conflicts(&s).is_empty());
}

#[test]
fn arc_length_with_its_angle_sets_the_radius() {
    // The angle held, the length decides the radius: 90° and 10π give R20.
    let mut s = Sketch::new();
    let a = arc(&mut s, v(0.0, 0.0), v(12.0, 0.0), v(0.0, 12.0));
    let CurveKind::Arc { center, .. } = s.curves[a].kind else {
        unreachable!()
    };
    add(
        &mut s,
        ConstraintOf::Coincident(pref(center), PointRef::Origin),
    );
    set_dim(&mut s, DimensionKind::ArcAngle { curve: a }, 90.0);
    set_dim(
        &mut s,
        DimensionKind::ArcLength { curve: a },
        10.0 * std::f64::consts::PI,
    );
    let g = s.arc_geom(a).unwrap();
    assert!((g.radius - 20.0).abs() < 1e-6, "{g:?}");
    assert!((g.sweep.to_degrees() - 90.0).abs() < 1e-6, "{g:?}");
    // A radius on top of both over-defines the arc.
    let r = Dimension::new(DimensionKind::Radius { curve: a }, 20.0, 0.0);
    assert!(crate::dimension::over_defines(&s, &r));
}

#[test]
fn constrained_rectangle_converges_to_its_dimensions() {
    let mut s = Sketch::new();
    let (_, p) = rect(&mut s, v(3.1, 2.2), v(49.1, 33.2));
    add(
        &mut s,
        ConstraintOf::Coincident(pref(p[0]), PointRef::Origin),
    );
    for (kind, value) in [
        (DimensionKind::Horizontal { a: p[0], b: p[1] }, 50.0),
        (DimensionKind::Vertical { a: p[1], b: p[2] }, 30.0),
    ] {
        SketchOp::SetDimension {
            dimension: Dimension {
                kind,
                value,
                offset: 5.0,
                along: 0.0,
                driven: false,
            },
            moves: vec![],
            radii: vec![],
        }
        .apply(&mut s)
        .unwrap();
    }
    assert!(s.pos(p[0]).distance(v(0.0, 0.0)) < 1e-7);
    assert!(
        s.pos(p[2]).distance(v(50.0, 30.0)) < 1e-7,
        "{:?}",
        s.pos(p[2])
    );
    let a = analyze(&s);
    assert_eq!(a.dof, 0);
    assert!(a.fully_constrained());
    assert!(s.curves.keys().all(|k| a.curve(k) == Status::Full));
    assert!(s.points.keys().all(|k| a.point(k) == Status::Full));
}

#[test]
fn slot_converges() {
    // Two parallel lines joined by two tangent arcs, lines equal, one arc's radius set.
    let mut s = Sketch::new();
    let (top, t0, t1) = line(&mut s, v(0.0, 5.3), v(20.4, 4.6));
    let (bottom, b0, b1) = line(&mut s, v(0.2, -4.8), v(19.5, -5.1));
    let (pb1, pt1, pt0, pb0) = (s.pos(b1), s.pos(t1), s.pos(t0), s.pos(b0));
    let right = arc(&mut s, v(20.0, 0.0), pb1, pt1);
    let left = arc(&mut s, v(0.0, 0.0), pt0, pb0);
    use ConstraintOf as C;
    for c in [
        C::Horizontal(Orient::Line(cref(top))),
        C::Tangent(cref(top), cref(right)),
        C::Tangent(cref(bottom), cref(right)),
        C::Tangent(cref(top), cref(left)),
        C::Tangent(cref(bottom), cref(left)),
        C::Equal(cref(left), cref(right)),
    ] {
        s.constraints.insert(c);
    }
    s.dimensions.insert(Dimension {
        kind: DimensionKind::Radius { curve: right },
        value: 5.0,
        offset: 0.0,
        along: 0.0,
        driven: false,
    });
    let report = solve(&mut s);
    assert!(report.conflicting.is_empty(), "{report:?}");
    assert!(max_residual(&s) < 1e-8);
    let (ga, gb) = (s.arc_geom(left).unwrap(), s.arc_geom(right).unwrap());
    assert!((ga.radius - 5.0).abs() < 1e-7 && (gb.radius - 5.0).abs() < 1e-7);
    // The bottom line ended up parallel to the top.
    let d = s.pos(b1) - s.pos(b0);
    assert!(d.y.abs() < 1e-6 * d.length());
}

#[test]
fn tangent_chain_converges() {
    // Line, tangent arc, line: a hairpin drawn roughly, then solved.
    let mut s = Sketch::new();
    let (l1, _, e1) = line(&mut s, v(0.0, 0.0), v(10.0, 0.3));
    let pe1 = s.pos(e1);
    let a = arc(&mut s, v(10.2, 4.8), pe1, v(10.0, 10.1));
    let end = s.pos(s.curve_ends(a).unwrap().1);
    let (l2, ..) = line(&mut s, end, v(-0.5, 9.7));
    use ConstraintOf as C;
    s.constraints.insert(C::Tangent(cref(l1), cref(a)));
    s.constraints.insert(C::Tangent(cref(l2), cref(a)));
    s.constraints.insert(C::Horizontal(Orient::Line(cref(l1))));
    let report = solve(&mut s);
    assert!(report.conflicting.is_empty());
    assert!(max_residual(&s) < 1e-8);
    let g = s.arc_geom(a).unwrap();
    // The first line is horizontal and tangent: the center is straight above its end (a
    // tangency residual of 1e-10 mm still lets the touching point slide by ~1e-4 mm).
    let e = s.pos(e1);
    assert!((g.center.x - e.x).abs() < 1e-3, "{:?} {:?}", g.center, e);
    let _ = l2;
}

// ---------------------------------------------------------------------------------------------
// Conflicts

#[test]
fn horizontal_and_vertical_on_one_line_conflict() {
    let mut s = Sketch::new();
    let (l, ..) = line(&mut s, v(0.0, 0.0), v(10.0, 1.0));
    add(&mut s, ConstraintOf::Horizontal(Orient::Line(cref(l))));
    let before = s.clone();
    add(&mut s, ConstraintOf::Vertical(Orient::Line(cref(l))));
    let a = analyze(&s);
    assert_eq!(a.conflicting.len(), 1);
    let vert = s
        .constraints
        .iter()
        .find(|(_, c)| matches!(c, ConstraintOf::Vertical(_)))
        .unwrap()
        .0;
    assert_eq!(
        a.conflicting,
        vec![vert],
        "the newer constraint is the one not solved"
    );
    assert_eq!(a.curve(l), Status::Over);
    // The geometry still satisfies the horizontal.
    for p in s.points.keys() {
        assert!(s.pos(p).distance(before.pos(p)) < 1e-9);
    }
    // Deleting the offending constraint: back to normal.
    SketchOp::Delete {
        curves: vec![],
        points: vec![],
        dimensions: vec![],
        constraints: vec![vert],
    }
    .apply(&mut s)
    .unwrap();
    let a = analyze(&s);
    assert!(!a.has_conflicts());
    assert_eq!(a.curve(l), Status::Under);
}

#[test]
fn fix_and_coincident_conflict() {
    let mut s = Sketch::new();
    let (_, a, _) = line(&mut s, v(5.0, 5.0), v(10.0, 7.0));
    add(&mut s, ConstraintOf::FixPoint(pref(a)));
    add(&mut s, ConstraintOf::Coincident(pref(a), PointRef::Origin));
    assert_eq!(s.pos(a), v(5.0, 5.0), "a fixed point does not move");
    let r = analyze(&s);
    assert!(r.has_conflicts());
    assert_eq!(r.point(a), Status::Over);
}

#[test]
fn redundant_constraints_are_consistent_not_conflicting() {
    let mut s = Sketch::new();
    let ([bottom, _, top, _], _) = rect(&mut s, v(0.0, 0.0), v(10.0, 5.0));
    // Bottom is already horizontal (parallel to the horizontal top).
    add(&mut s, ConstraintOf::Horizontal(Orient::Line(cref(bottom))));
    let a = analyze(&s);
    assert!(!a.has_conflicts());
    assert_eq!(a.redundant.len(), 1);
    assert_eq!(a.dof, 4);
    let _ = top;
}

// ---------------------------------------------------------------------------------------------
// Degrees of freedom and status

#[test]
fn dof_counts() {
    let mut s = Sketch::new();
    line(&mut s, v(0.0, 0.0), v(10.0, 3.0));
    assert_eq!(analyze(&s).dof, 4, "free line");
    let mut s = Sketch::new();
    circle(&mut s, v(0.0, 0.0), 3.0);
    assert_eq!(analyze(&s).dof, 3, "free circle");
    let mut s = Sketch::new();
    arc(&mut s, v(0.0, 0.0), v(3.0, 0.0), v(0.0, 3.0));
    assert_eq!(analyze(&s).dof, 5, "free arc");
    let mut s = Sketch::new();
    let (_, p) = rect(&mut s, v(2.0, 1.0), v(10.0, 5.0));
    assert_eq!(
        analyze(&s).dof,
        4,
        "rectangle with its automatic constraints"
    );
    add(
        &mut s,
        ConstraintOf::Coincident(pref(p[0]), PointRef::Origin),
    );
    assert_eq!(analyze(&s).dof, 2);
    let mut s = Sketch::new();
    let (l, ..) = line(&mut s, v(1.0, 1.0), v(10.0, 3.0));
    add(&mut s, ConstraintOf::FixCurve(cref(l)));
    assert_eq!(analyze(&s).dof, 0, "a fixed line");
}

/// A rectangle placed on the origin: the edges on the axes are black, the others blue
/// (`screens/12a`).
#[test]
fn status_matches_onshape_after_placing_a_rectangle() {
    let mut s = Sketch::new();
    let ([bottom, right, top, left], p) = rect(&mut s, v(0.0, 0.0), v(49.1, 33.2));
    add(
        &mut s,
        ConstraintOf::Coincident(pref(p[0]), PointRef::Origin),
    );
    let a = analyze(&s);
    assert_eq!(a.curve(bottom), Status::Full);
    assert_eq!(a.curve(left), Status::Full);
    assert_eq!(a.curve(top), Status::Under);
    assert_eq!(a.curve(right), Status::Under);
    assert_eq!(a.point(p[0]), Status::Full);
    assert_eq!(a.point(p[1]), Status::Under);
    assert_eq!(a.point(p[2]), Status::Under);
}

// ---------------------------------------------------------------------------------------------
// Dragging

#[test]
fn dragging_a_corner_moves_as_little_as_possible() {
    let mut s = Sketch::new();
    let ([_, _, top, _], p) = rect(&mut s, v(0.0, 0.0), v(20.0, 10.0));
    let target = v(25.0, 14.0);
    assert!(drag(
        &mut s,
        &Drag::Points(vec![(p[2], target)]),
        &HashSet::new()
    ));
    assert!(s.pos(p[2]).distance(target) < 1e-8);
    // The opposite corner stays; the neighbours only slide.
    assert!(
        s.pos(p[0]).distance(v(0.0, 0.0)) < 1e-8,
        "{:?}",
        s.pos(p[0])
    );
    assert!(
        s.pos(p[1]).distance(v(25.0, 0.0)) < 1e-6,
        "{:?}",
        s.pos(p[1])
    );
    assert!(
        s.pos(p[3]).distance(v(0.0, 14.0)) < 1e-6,
        "{:?}",
        s.pos(p[3])
    );
    // The top stays horizontal.
    let (a, b) = s.curve_ends(top).unwrap();
    assert!((s.pos(a).y - s.pos(b).y).abs() < 1e-9);
}

/// M8 regression (perf_500/02): dragging a rectangle's corner out past the opposite side and
/// back must not leave the rectangle flipped or stretched. Each frame solves from the sketch as
/// it was when the drag began, so the result depends only on where the cursor is.
#[test]
fn dragging_out_and_back_restores_the_rectangle() {
    let mut s = Sketch::new();
    let (_, p) = rect(&mut s, v(120.0, 100.0), v(134.0, 110.0));
    let base = s.clone();
    let mut live = s.clone();
    let skip = HashSet::new();
    // The path of perf_500's last drags: out past the bottom edge, around, and back.
    let path: Vec<Vec2> = (0..=20)
        .map(|i| {
            let t = i as f64 / 20.0;
            v(134.0 + 26.0 * t, 110.0 - 20.0 * t)
        })
        .chain((0..=20).map(|i| {
            let t = i as f64 / 20.0;
            v(160.0 - 26.0 * t, 90.0 + 20.0 * t)
        }))
        .collect();
    for target in &path {
        drag_from(
            &base,
            &mut live,
            &Drag::Points(vec![(p[2], *target)]),
            &skip,
        );
    }
    for (i, q) in p.iter().enumerate() {
        assert!(
            live.pos(*q).distance(base.pos(*q)) < 1e-6,
            "corner {i} moved: {:?} -> {:?}",
            base.pos(*q),
            live.pos(*q)
        );
    }
    // A drag that stays on the right side follows the cursor exactly.
    let mut live = base.clone();
    assert!(drag_from(
        &base,
        &mut live,
        &Drag::Points(vec![(p[2], v(150.0, 120.0))]),
        &skip
    ));
    assert!(live.pos(p[2]).distance(v(150.0, 120.0)) < 1e-8);
    assert!(live.pos(p[0]).distance(v(120.0, 100.0)) < 1e-8);
}

/// #38: a drag is not stopped where a segment's length would pass through zero. Pulling a
/// rectangle's corner past the opposite corner turns the rectangle inside out (its width and
/// height change sign), still a rectangle, with the corner at the cursor.
#[test]
fn dragging_a_corner_past_the_opposite_corner_flips_the_rectangle() {
    let mut s = Sketch::new();
    let ([bottom, right, top, left], p) = rect(&mut s, v(120.0, 100.0), v(134.0, 110.0));
    let base = s.clone();
    let skip = HashSet::new();
    // Frame by frame, as the pointer moves: through the opposite side and on past the corner.
    let mut live = base.clone();
    for i in 0..=30 {
        let t = i as f64 / 30.0;
        let target = v(134.0 - 26.0 * t, 110.0 - 20.0 * t);
        drag_from(&base, &mut live, &Drag::Points(vec![(p[2], target)]), &skip);
    }
    let target = v(108.0, 90.0);
    assert!(
        live.pos(p[2]).distance(target) < 1e-6,
        "{:?}",
        live.pos(p[2])
    );
    assert!(
        live.pos(p[0]).distance(v(120.0, 100.0)) < 1e-6,
        "{:?}",
        live.pos(p[0])
    );
    assert!(
        live.pos(p[1]).distance(v(108.0, 100.0)) < 1e-6,
        "{:?}",
        live.pos(p[1])
    );
    assert!(
        live.pos(p[3]).distance(v(120.0, 90.0)) < 1e-6,
        "{:?}",
        live.pos(p[3])
    );
    for l in [bottom, top] {
        let (a, b) = live.curve_ends(l).unwrap();
        assert!((live.pos(a).y - live.pos(b).y).abs() < 1e-9);
    }
    for l in [left, right] {
        let (a, b) = live.curve_ends(l).unwrap();
        assert!((live.pos(a).x - live.pos(b).x).abs() < 1e-9);
    }
    // The same target in one jump, straight from the start.
    let mut live = base.clone();
    assert!(drag_from(
        &base,
        &mut live,
        &Drag::Points(vec![(p[2], target)]),
        &skip
    ));
    assert!(
        live.pos(p[2]).distance(target) < 1e-6,
        "{:?}",
        live.pos(p[2])
    );
    assert!(
        live.pos(p[1]).distance(v(108.0, 100.0)) < 1e-6,
        "{:?}",
        live.pos(p[1])
    );
    assert!(
        live.pos(p[3]).distance(v(120.0, 90.0)) < 1e-6,
        "{:?}",
        live.pos(p[3])
    );
    // Across one side only: the width changes sign, the height stays.
    let mut live = base.clone();
    assert!(drag_from(
        &base,
        &mut live,
        &Drag::Points(vec![(p[2], v(110.0, 112.0))]),
        &skip
    ));
    assert!(
        live.pos(p[1]).distance(v(110.0, 100.0)) < 1e-6,
        "{:?}",
        live.pos(p[1])
    );
    assert!(
        live.pos(p[3]).distance(v(120.0, 112.0)) < 1e-6,
        "{:?}",
        live.pos(p[3])
    );
}

#[test]
fn dragging_a_constrained_point_projects() {
    // A point on a fixed horizontal line can only slide along it.
    let mut s = Sketch::new();
    let (l, a, b) = line(&mut s, v(0.0, 0.0), v(10.0, 0.0));
    add(&mut s, ConstraintOf::FixCurve(cref(l)));
    let (_, q, _) = line(&mut s, v(5.0, 0.0), v(5.0, 8.0));
    add(&mut s, ConstraintOf::PointOnCurve(pref(q), cref(l)));
    assert!(drag(
        &mut s,
        &Drag::Points(vec![(q, v(7.0, 3.0))]),
        &HashSet::new()
    ));
    assert!(s.pos(q).distance(v(7.0, 0.0)) < 1e-6, "{:?}", s.pos(q));
    // A fixed point does not move at all.
    let before = s.pos(a);
    drag(
        &mut s,
        &Drag::Points(vec![(a, v(-5.0, 4.0))]),
        &HashSet::new(),
    );
    assert_eq!(s.pos(a), before);
    let _ = b;
}

#[test]
fn dragging_a_circle_rim_changes_its_radius() {
    let mut s = Sketch::new();
    let c = circle(&mut s, v(0.0, 0.0), 5.0);
    assert!(drag(&mut s, &Drag::Rim(c, v(8.0, 0.0)), &HashSet::new()));
    let CurveKind::Circle { center, radius } = s.curves[c].kind else {
        unreachable!()
    };
    assert!(
        s.pos(center).distance(v(0.0, 0.0)) < 0.1,
        "{:?}",
        s.pos(center)
    );
    assert!((s.pos(center).distance(v(8.0, 0.0)) - radius).abs() < 1e-8);
    assert!(radius > 7.8);
}

#[test]
fn dragging_a_horizontal_line_keeps_it_horizontal() {
    let mut s = Sketch::new();
    let (l, a, b) = line(&mut s, v(0.0, 0.0), v(10.0, 0.0));
    add(&mut s, ConstraintOf::Horizontal(Orient::Line(cref(l))));
    assert!(drag(
        &mut s,
        &Drag::Points(vec![(b, v(12.0, 4.0))]),
        &HashSet::new()
    ));
    assert!((s.pos(a).y - s.pos(b).y).abs() < 1e-9);
    assert!(s.pos(b).distance(v(12.0, 4.0)) < 1e-8);
}

// ---------------------------------------------------------------------------------------------
// Constraint tools

#[test]
fn tools_fit_selections() {
    let mut s = Sketch::new();
    let ([bottom, right, top, left], p) = rect(&mut s, v(0.0, 0.0), v(20.0, 10.0));
    let c = circle(&mut s, v(40.0, 5.0), 3.0);
    let e = |x| SketchEntity::Curve(x);
    assert_eq!(
        fit(ConstraintKind::Horizontal, &s, &[e(bottom)]),
        Fit::Complete(vec![ConstraintOf::Horizontal(Orient::Line(cref(bottom)))])
    );
    assert_eq!(
        fit(ConstraintKind::Horizontal, &s, &[SketchEntity::Point(p[0])]),
        Fit::Partial
    );
    assert_eq!(fit(ConstraintKind::Parallel, &s, &[e(top)]), Fit::Partial);
    // Already there: done with, nothing to add.
    assert_eq!(
        fit(ConstraintKind::Parallel, &s, &[e(top), e(bottom)]),
        Fit::Satisfied
    );
    assert_eq!(
        fit(ConstraintKind::Perpendicular, &s, &[e(c), e(left)]),
        Fit::Invalid
    );
    assert!(matches!(
        fit(ConstraintKind::Tangent, &s, &[e(c), e(right)]),
        Fit::Complete(_)
    ));
    assert!(matches!(
        fit(
            ConstraintKind::Coincident,
            &s,
            &[SketchEntity::Point(p[0]), SketchEntity::Origin]
        ),
        Fit::Complete(_)
    ));
    assert!(matches!(
        fit(
            ConstraintKind::Midpoint,
            &s,
            &[e(bottom), SketchEntity::Origin]
        ),
        Fit::Complete(_)
    ));
    assert_eq!(
        fit(ConstraintKind::Fix, &s, &[SketchEntity::Origin]),
        Fit::Invalid
    );
}

#[test]
fn coincident_points_merge_once_solved() {
    let mut s = Sketch::new();
    let (_, _, b) = line(&mut s, v(0.0, 0.0), v(10.0, 0.0));
    let (_, c, _) = line(&mut s, v(12.0, 1.0), v(20.0, 5.0));
    add(&mut s, ConstraintOf::Coincident(pref(b), pref(c)));
    assert_eq!(s.points.len(), 3);
    assert_eq!(s.shared_points().len(), 1);
    assert!(s.constraints.is_empty());
    // Minimum movement: both ends met in the middle.
    let m = s.pos(s.shared_points()[0]);
    assert!(m.distance(v(11.0, 0.5)) < 1e-6, "{m:?}");
}

// ---------------------------------------------------------------------------------------------
// Performance

#[test]
fn five_hundred_entities_solve() {
    let mut s = Sketch::new();
    let mut corners = Vec::new();
    for i in 0..125 {
        let x = (i % 25) as f64 * 30.0;
        let y = (i / 25) as f64 * 30.0;
        let (_, p) = rect(&mut s, v(x, y), v(x + 20.0, y + 10.0));
        corners.push(p);
    }
    assert_eq!(s.curves.len(), 500);
    // Knock every rectangle out of shape, then solve.
    for p in &corners {
        let q = s.pos(p[2]);
        s.points[p[2]].pos = q + v(0.7, -0.4);
    }
    let t = std::time::Instant::now();
    let report = solve(&mut s);
    let solve_time = t.elapsed();
    assert!(report.conflicting.is_empty());
    assert!(max_residual(&s) < 1e-8);
    let t = std::time::Instant::now();
    let a = analyze(&s);
    let analyze_time = t.elapsed();
    assert_eq!(a.dof, 500);
    eprintln!("500 lines: solve {solve_time:?}, analyze {analyze_time:?}");
    // Generous, so debug builds pass too; release runs in a few milliseconds.
    assert!(solve_time.as_secs_f64() < 5.0);
}

// ---------------------------------------------------------------------------------------------
// Dimensions (M7)

/// A rectangle from the origin, like the rectangle tool draws it.
fn origin_rect(s: &mut Sketch) -> ([CurveId; 4], [PointId; 4]) {
    let (sides, p) = rect(s, v(0.0, 0.0), v(49.1, 33.2));
    add(s, ConstraintOf::Coincident(pref(p[0]), PointRef::Origin));
    (sides, p)
}

fn dim(s: &mut Sketch, kind: DimensionKind, value: f64) {
    SketchOp::SetDimension {
        dimension: Dimension::new(kind, value, 5.0),
        moves: vec![],
        radii: vec![],
    }
    .apply(s)
    .unwrap();
}

fn measured(s: &Sketch, kind: DimensionKind) -> f64 {
    crate::dimension::measure(s, kind).unwrap()
}

#[test]
fn new_dimension_residuals_hold_on_solved_geometry() {
    let mut s = Sketch::new();
    let (l1, ..) = line(&mut s, v(0.0, 0.0), v(10.0, 0.0));
    let (l2, ..) = line(&mut s, v(0.0, 0.0), v(5.0, 5.0));
    let p = s.add_point(v(3.0, 7.0));
    let pl = DimensionKind::PointLine {
        p: pref(p),
        line: cref(l1),
    };
    assert!((measured(&s, pl) - 7.0).abs() < 1e-12);
    let py = DimensionKind::PointLine {
        p: pref(p),
        line: CurveRef::YAxis,
    };
    assert!((measured(&s, py) - 3.0).abs() < 1e-12);
    let ang = |fa, fb| DimensionKind::Angle {
        a: cref(l1),
        b: cref(l2),
        flip_a: fa,
        flip_b: fb,
        ccw: None,
    };
    assert!((measured(&s, ang(false, false)) - 45.0).abs() < 1e-9);
    assert!((measured(&s, ang(true, false)) - 135.0).abs() < 1e-9);
    assert!((measured(&s, ang(true, true)) - 45.0).abs() < 1e-9);
    // The solver's residuals agree with the measured values.
    s.dimensions.insert(Dimension::new(pl, 7.0, 1.0));
    s.dimensions
        .insert(Dimension::new(ang(true, false), 135.0, 1.0));
    assert!(max_residual(&s) < 1e-9);
}

#[test]
fn angle_and_point_line_dimensions_drive_geometry() {
    let mut s = Sketch::new();
    let (l1, ..) = line(&mut s, v(0.0, 0.0), v(20.0, 0.0));
    let (l2, ..) = line(&mut s, v(0.0, 0.0), v(10.0, 12.0));
    add(&mut s, ConstraintOf::FixCurve(cref(l1)));
    let ang = DimensionKind::Angle {
        a: cref(l1),
        b: cref(l2),
        flip_a: false,
        flip_b: false,
        ccw: None,
    };
    dim(&mut s, ang, 30.0);
    assert!((measured(&s, ang) - 30.0).abs() < 1e-6);
    // A point held 8 mm from the line.
    let p = s.add_point(v(5.0, 3.0));
    dim(
        &mut s,
        DimensionKind::PointLine {
            p: pref(p),
            line: cref(l1),
        },
        8.0,
    );
    assert!((s.pos(p).y.abs() - 8.0).abs() < 1e-6, "{:?}", s.pos(p));
    assert!(conflicts(&s).is_empty());
}

#[test]
fn width_and_height_fully_constrain_a_rectangle_from_the_origin() {
    let mut s = Sketch::new();
    let (sides, p) = origin_rect(&mut s);
    assert_eq!(analyze(&s).dof, 2);
    // Width (the bottom line's length) and height (the right line's length), as the Dimension
    // tool makes them.
    let (b0, b1) = s.curve_ends(sides[0]).unwrap();
    dim(&mut s, DimensionKind::Aligned { a: b0, b: b1 }, 50.0);
    let (r0, r1) = s.curve_ends(sides[1]).unwrap();
    dim(&mut s, DimensionKind::Aligned { a: r0, b: r1 }, 30.0);
    assert!(
        s.pos(p[2]).distance(v(50.0, 30.0)) < 1e-6,
        "{:?}",
        s.pos(p[2])
    );
    let a = analyze(&s);
    assert_eq!(a.dof, 0);
    assert!(a.fully_constrained());
    assert!(s.curves.keys().all(|k| a.curve(k) == Status::Full));
    assert!(s.points.keys().all(|k| a.point(k) == Status::Full));
}

#[test]
fn an_extra_dimension_conflicts() {
    let mut s = Sketch::new();
    let (_, p) = origin_rect(&mut s);
    dim(&mut s, DimensionKind::Horizontal { a: p[0], b: p[1] }, 50.0);
    dim(&mut s, DimensionKind::Vertical { a: p[1], b: p[2] }, 30.0);
    // The diagonal at its current length over-defines the sketch: shown as conflicting.
    let diag = 50f64.hypot(30.0);
    dim(&mut s, DimensionKind::Aligned { a: p[0], b: p[2] }, diag);
    let id = s
        .dimensions
        .iter()
        .find(|(_, d)| matches!(d.kind, DimensionKind::Aligned { .. }))
        .unwrap()
        .0;
    let a = analyze(&s);
    assert_eq!(a.conflicting_dimensions, vec![id]);
    assert!(a.has_conflicts());
    assert_eq!(a.point(p[2]), Status::Over);
    // With another value it cannot hold: it is left unsolved and the rectangle keeps its size.
    SketchOp::SetDimensionValue { id, value: 70.0 }
        .apply(&mut s)
        .unwrap();
    assert_eq!(conflicts(&s), vec![Source::Dimension(id)]);
    assert!(s.pos(p[2]).distance(v(50.0, 30.0)) < 1e-6);
    // Deleting it recovers.
    SketchOp::Delete {
        curves: vec![],
        points: vec![],
        dimensions: vec![id],
        constraints: vec![],
    }
    .apply(&mut s)
    .unwrap();
    let a = analyze(&s);
    assert!(!a.has_conflicts());
    assert!(a.fully_constrained());
}

#[test]
fn editing_a_dimension_moves_the_geometry() {
    let mut s = Sketch::new();
    let (_, p) = origin_rect(&mut s);
    dim(&mut s, DimensionKind::Horizontal { a: p[0], b: p[1] }, 50.0);
    let id = s.dimensions.keys().next().unwrap();
    SketchOp::SetDimensionValue { id, value: 40.0 }
        .apply(&mut s)
        .unwrap();
    assert!((s.pos(p[1]).x - 40.0).abs() < 1e-6);
    // Invalid values are refused (a negative distance is the other side, #96, but 0 is none).
    assert!(
        SketchOp::SetDimensionValue { id, value: 0.0 }
            .apply(&mut s)
            .is_err()
    );
    // Moving the label changes nothing else.
    let before = s.clone();
    SketchOp::MoveDimensionLabel {
        id,
        offset: -12.0,
        along: 7.0,
    }
    .apply(&mut s)
    .unwrap();
    assert_eq!(s.dimensions[id].offset, -12.0);
    assert_eq!(s.dimensions[id].along, 7.0);
    assert!(
        s.points
            .iter()
            .all(|(k, pt)| pt.pos == before.points[k].pos)
    );
}

#[test]
fn over_defining_dimensions_are_created_driven() {
    let mut s = Sketch::new();
    let (_, p) = origin_rect(&mut s);
    let diag = |s: &Sketch| {
        Dimension::new(
            DimensionKind::Aligned { a: p[0], b: p[2] },
            s.pos(p[0]).distance(s.pos(p[2])),
            5.0,
        )
    };
    // Under-defined: the diagonal is fine as a driving dimension.
    assert!(!crate::dimension::over_defines(&s, &diag(&s)));
    dim(&mut s, DimensionKind::Horizontal { a: p[0], b: p[1] }, 50.0);
    dim(&mut s, DimensionKind::Vertical { a: p[1], b: p[2] }, 30.0);
    let d = diag(&s);
    assert!(crate::dimension::over_defines(&s, &d));
    // Driven: measured, not solved, no conflict, not editable.
    let id = s.dimensions.insert(Dimension {
        driven: true,
        value: 1.0,
        ..d
    });
    assert!(!analyze(&s).has_conflicts());
    assert!(analyze(&s).fully_constrained());
    assert!(
        SketchOp::SetDimensionValue { id, value: 70.0 }
            .apply(&mut s)
            .is_err()
    );
    // Made driving, it over-defines the sketch: conflicting (red), with its measured value.
    SketchOp::SetDimensionDriven { id, driven: false }
        .apply(&mut s)
        .unwrap();
    assert!((s.dimensions[id].value - 50f64.hypot(30.0)).abs() < 1e-9);
    let a = analyze(&s);
    assert_eq!(a.conflicting_dimensions, vec![id]);
    // So are the width and height it conflicts with (the whole conflicting set).
    assert_eq!(
        a.involved_dimensions.len(),
        2,
        "{:?}",
        a.involved_dimensions
    );
    // The edges at its points are red too.
    let red = s
        .curves
        .keys()
        .filter(|k| a.curve(*k) == Status::Over)
        .count();
    assert_eq!(red, 4);
}

// ---------------------------------------------------------------------------------------------
// Bézier curves and Curvature (Final re-audit, S12.14)

fn bezier(s: &mut Sketch, p: [Vec2; 4]) -> CurveId {
    SketchOp::AddBezier {
        points: p.to_vec(),
        construction: false,
    }
    .apply(s)
    .unwrap();
    s.curves
        .iter()
        .find(|(_, c)| matches!(c.kind, CurveKind::Bezier { a, b, .. } if s.pos(a).distance(p[0]) < 1e-9 && s.pos(b).distance(p[3]) < 1e-9))
        .map(|(k, _)| k)
        .unwrap()
}

#[test]
fn curvature_joins_two_beziers_g2() {
    let mut s = Sketch::new();
    let a = bezier(
        &mut s,
        [v(0.0, 0.0), v(10.0, 0.0), v(20.0, 5.0), v(30.0, 10.0)],
    );
    // Drawn from the first's end, bending the other way and not tangent.
    let b = bezier(
        &mut s,
        [v(30.0, 10.0), v(40.0, 20.0), v(50.0, 18.0), v(60.0, 10.0)],
    );
    let sel = [SketchEntity::Curve(a), SketchEntity::Curve(b)];
    let Fit::Complete(cs) = fit(ConstraintKind::Curvature, &s, &sel) else {
        panic!("Curvature fits two joined Béziers")
    };
    SketchOp::AddConstraint {
        constraints: cs,
        label: "Add curvature",
    }
    .apply(&mut s)
    .unwrap();
    assert!(conflicts(&s).is_empty());
    let (ga, gb) = (s.bezier_geom(a).unwrap(), s.bezier_geom(b).unwrap());
    // One point, one tangent, one curvature where they meet.
    assert!(ga.point_at(1.0).distance(gb.point_at(0.0)) < 1e-9);
    let (ta, tb) = (
        ga.tangent_at(1.0).normalize(),
        gb.tangent_at(0.0).normalize(),
    );
    assert!(
        ta.cross(tb).abs() < 1e-7 && ta.dot(tb) > 0.0,
        "{ta:?} {tb:?}"
    );
    assert!(
        (ga.curvature_at(1.0) - gb.curvature_at(0.0)).abs() < 1e-7,
        "{} {}",
        ga.curvature_at(1.0),
        gb.curvature_at(0.0)
    );
    // The analysis counts it: two equations (G1, G2) off the 16 point coordinates (the shared
    // end counted once: 14).
    assert_eq!(analyze(&s).dof, 14 - 2);
}

#[test]
fn curvature_of_a_bezier_and_an_arc_is_one_over_r() {
    let mut s = Sketch::new();
    // A quarter arc of radius 10 counter-clockwise from (10, 0) to (0, 10); a Bézier leaves
    // its start going down, roughly tangent.
    let r = arc(&mut s, v(0.0, 0.0), v(10.0, 0.0), v(0.0, 10.0));
    let b = bezier(
        &mut s,
        [v(10.0, 0.0), v(10.5, -6.0), v(14.0, -12.0), v(20.0, -15.0)],
    );
    let sel = [SketchEntity::Curve(b), SketchEntity::Curve(r)];
    let Fit::Complete(cs) = fit(ConstraintKind::Curvature, &s, &sel) else {
        panic!()
    };
    SketchOp::AddConstraint {
        constraints: cs,
        label: "Add curvature",
    }
    .apply(&mut s)
    .unwrap();
    assert!(conflicts(&s).is_empty());
    let g = s.bezier_geom(b).unwrap();
    let arc = s.arc_geom(r).unwrap();
    // Run through the joint: the arc backwards (clockwise) into its start, then the Bézier.
    let t = g.tangent_at(0.0).normalize();
    assert!(t.cross(-arc.start_tangent()).abs() < 1e-7);
    assert!(
        (g.curvature_at(0.0) - (-1.0 / arc.radius)).abs() < 1e-7,
        "{} vs {}",
        g.curvature_at(0.0),
        -1.0 / arc.radius
    );
}

#[test]
fn tangent_and_curvature_need_a_shared_end() {
    let mut s = Sketch::new();
    let a = bezier(
        &mut s,
        [v(0.0, 0.0), v(10.0, 0.0), v(20.0, 5.0), v(30.0, 10.0)],
    );
    let (l, ..) = line(&mut s, v(40.0, 0.0), v(50.0, 0.0));
    let sel = [SketchEntity::Curve(a), SketchEntity::Curve(l)];
    assert_eq!(fit(ConstraintKind::Curvature, &s, &sel), Fit::Invalid);
    assert_eq!(fit(ConstraintKind::Tangent, &s, &sel), Fit::Invalid);
    // Joined to a line: G2 to a line flattens the Bézier's end (curvature 0).
    let (m, ..) = line(&mut s, v(30.0, 10.0), v(40.0, 30.0));
    let sel = [SketchEntity::Curve(a), SketchEntity::Curve(m)];
    let Fit::Complete(cs) = fit(ConstraintKind::Curvature, &s, &sel) else {
        panic!()
    };
    SketchOp::AddConstraint {
        constraints: cs,
        label: "Add curvature",
    }
    .apply(&mut s)
    .unwrap();
    assert!(conflicts(&s).is_empty());
    let g = s.bezier_geom(a).unwrap();
    assert!(g.curvature_at(1.0).abs() < 1e-7);
    // Two lines never take Curvature.
    let sel = [SketchEntity::Curve(l), SketchEntity::Curve(m)];
    assert_eq!(fit(ConstraintKind::Curvature, &s, &sel), Fit::Invalid);
}

#[test]
fn a_bezier_closes_a_region_with_its_exact_area() {
    // A Bézier from (0,0) up over to (20,0), closed by a line. With control points (0,0),
    // (0,10), (20,10), (20,0): y = 30 t(1 − t), x = 60t² − 40t³, so the area ∫ y dx =
    // 3600 ∫ t²(1 − t)² dt = 3600 / 30 = 120 exactly.
    let mut s = Sketch::new();
    let b = bezier(
        &mut s,
        [v(0.0, 0.0), v(0.0, 10.0), v(20.0, 10.0), v(20.0, 0.0)],
    );
    line(&mut s, v(20.0, 0.0), v(0.0, 0.0));
    let regions = crate::region::regions(&s);
    assert_eq!(regions.len(), 1);
    let g = s.bezier_geom(b).unwrap();
    let n = 20000;
    let pts: Vec<Vec2> = (0..=n).map(|i| g.point_at(i as f64 / n as f64)).collect();
    let poly = crate::geom::polygon_area(&pts).abs();
    assert!(
        (regions[0].area() - poly).abs() < 1e-5,
        "{} vs {}",
        regions[0].area(),
        poly
    );
    assert!(
        (regions[0].area() - 120.0).abs() < 1e-9,
        "{}",
        regions[0].area()
    );
}

#[test]
fn a_bezier_crossing_a_line_splits_regions() {
    let mut s = Sketch::new();
    rect(&mut s, v(0.0, 0.0), v(40.0, 20.0));
    // Across the rectangle, from its bottom side to its top side.
    bezier(
        &mut s,
        [v(10.0, -5.0), v(15.0, 10.0), v(25.0, 10.0), v(30.0, 25.0)],
    );
    let regions = crate::region::regions(&s);
    assert_eq!(regions.len(), 2, "{}", regions.len());
    let total: f64 = regions.iter().map(|r| r.area()).sum();
    assert!((total - 800.0).abs() < 1e-6, "{total}");
}

/// A Bézier curve through any number of control points (Onshape's, whose degree grows with
/// each one placed): `pts` from its start to its end.
fn bezier_n(s: &mut Sketch, pts: &[Vec2]) -> CurveId {
    SketchOp::AddBezier {
        points: pts.to_vec(),
        construction: false,
    }
    .apply(s)
    .unwrap();
    let last = pts[pts.len() - 1];
    s.curves
        .iter()
        .find(|(_, c)| matches!(c.kind, CurveKind::Bezier { a, b, .. } if s.pos(a).distance(pts[0]) < 1e-9 && s.pos(b).distance(last) < 1e-9))
        .map(|(k, _)| k)
        .unwrap()
}

#[test]
fn a_bezier_of_any_degree_keeps_all_its_control_points() {
    let mut s = Sketch::new();
    // A quintic: six control points, its own except its ends.
    let pts = [
        v(0.0, 0.0),
        v(5.0, 10.0),
        v(10.0, -5.0),
        v(15.0, 12.0),
        v(20.0, 3.0),
        v(25.0, 0.0),
    ];
    let b = bezier_n(&mut s, &pts);
    let ids = s.bezier_points(b).unwrap();
    assert_eq!(ids.len(), 6);
    assert_eq!(s.curve_points(b), ids);
    for (id, p) in ids.iter().zip(pts) {
        assert!(s.pos(*id).distance(p) < 1e-12);
    }
    let g = s.bezier_geom(b).unwrap();
    assert_eq!(g.degree(), 5);
    // The inner control points are handles, the ends are not.
    assert!(ids[1..5].iter().all(|p| s.bezier_handle(*p)));
    assert!(!s.bezier_handle(ids[0]) && !s.bezier_handle(ids[5]));
    // Its points are all the solver's: 12 coordinates free.
    assert_eq!(analyze(&s).dof, 12);
    // A quadratic: one control point, both `c1` and `c2`, listed once.
    let q = bezier_n(&mut s, &[v(0.0, 20.0), v(10.0, 30.0), v(20.0, 20.0)]);
    assert_eq!(s.curve_points(q).len(), 3);
    assert_eq!(analyze(&s).dof, 12 + 6);
    // A cubic is just its four, as it always was.
    let c = bezier(
        &mut s,
        [v(0.0, 40.0), v(5.0, 50.0), v(15.0, 50.0), v(20.0, 40.0)],
    );
    assert!(s.beziers.get(c).is_none());
    assert_eq!(s.curve_points(c).len(), 4);
    // Too few or too many control points is refused.
    for n in [2, 17] {
        let pts: Vec<Vec2> = (0..n).map(|i| v(i as f64, (i % 2) as f64)).collect();
        assert!(
            SketchOp::AddBezier {
                points: pts,
                construction: false
            }
            .apply(&mut s)
            .is_err()
        );
    }
    // Deleted, it takes its control points with it.
    let before = s.points.len();
    s.remove_curve(b);
    assert!(s.beziers.get(b).is_none());
    assert_eq!(s.points.len(), before - 6);
    // The sketch reads back from RON, control points and all.
    let back: Sketch = ron::from_str(&ron::to_string(&s).unwrap()).unwrap();
    assert!(back == s);
}

#[test]
fn a_cubic_bezier_op_reads_as_it_was_written() {
    // Documents written before Béziers had other degrees: a four-point array (a RON tuple).
    let old = "(type:\"add_bezier\",points:((x:0.0,y:0.0),(x:1.0,y:2.0),(x:3.0,y:2.0),(x:4.0,y:0.0)),construction:false)";
    let op: SketchOp = ron::from_str(old).unwrap();
    assert_eq!(ron::to_string(&op).unwrap(), old);
    let mut s = Sketch::new();
    op.apply(&mut s).unwrap();
    assert_eq!(s.curves.len(), 1);
    // Any other degree is a list.
    let op = SketchOp::AddBezier {
        points: vec![v(0.0, 0.0), v(1.0, 2.0), v(4.0, 0.0)],
        construction: false,
    };
    let text = ron::to_string(&op).unwrap();
    assert!(text.contains("points:["), "{text}");
    assert_eq!(ron::from_str::<SketchOp>(&text).unwrap(), op);
}

#[test]
fn a_quartic_bezier_closes_a_region_with_its_exact_area() {
    let mut s = Sketch::new();
    let b = bezier_n(
        &mut s,
        &[
            v(0.0, 0.0),
            v(-5.0, 10.0),
            v(10.0, 20.0),
            v(25.0, 10.0),
            v(20.0, 0.0),
        ],
    );
    line(&mut s, v(20.0, 0.0), v(0.0, 0.0));
    let regions = crate::region::regions(&s);
    assert_eq!(regions.len(), 1);
    let g = s.bezier_geom(b).unwrap();
    let n = 20000;
    let pts: Vec<Vec2> = (0..=n).map(|i| g.point_at(i as f64 / n as f64)).collect();
    let poly = crate::geom::polygon_area(&pts).abs();
    assert!(
        (regions[0].area() - poly).abs() < 1e-4,
        "{} vs {}",
        regions[0].area(),
        poly
    );
}

#[test]
fn curvature_joins_a_quintic_bezier_to_an_arc() {
    let mut s = Sketch::new();
    let r = arc(&mut s, v(0.0, 0.0), v(10.0, 0.0), v(0.0, 10.0));
    let b = bezier_n(
        &mut s,
        &[
            v(10.0, 0.0),
            v(10.5, -4.0),
            v(12.0, -8.0),
            v(15.0, -11.0),
            v(18.0, -13.0),
            v(22.0, -15.0),
        ],
    );
    let sel = [SketchEntity::Curve(b), SketchEntity::Curve(r)];
    let Fit::Complete(cs) = fit(ConstraintKind::Curvature, &s, &sel) else {
        panic!()
    };
    SketchOp::AddConstraint {
        constraints: cs,
        label: "Add curvature",
    }
    .apply(&mut s)
    .unwrap();
    assert!(conflicts(&s).is_empty());
    let g = s.bezier_geom(b).unwrap();
    let arc = s.arc_geom(r).unwrap();
    let t = g.tangent_at(0.0).normalize();
    assert!(t.cross(-arc.start_tangent()).abs() < 1e-7);
    // The degree-5 factor, ⅘, is what makes the curvature right.
    assert!(
        (g.curvature_at(0.0) - (-1.0 / arc.radius)).abs() < 1e-7,
        "{} vs {}",
        g.curvature_at(0.0),
        -1.0 / arc.radius
    );
}

#[test]
fn mirroring_and_pasting_a_quartic_bezier_copies_its_control_points() {
    let mut s = Sketch::new();
    let (axis, ..) = line(&mut s, v(0.0, -10.0), v(0.0, 10.0));
    let pts = [
        v(2.0, 0.0),
        v(4.0, 6.0),
        v(8.0, -3.0),
        v(10.0, 5.0),
        v(12.0, 0.0),
    ];
    let b = bezier_n(&mut s, &pts);
    let pairs = crate::edit::mirror(&mut s, CurveRef::Curve(axis), &[b]).unwrap();
    let copy = pairs[0].1;
    let g = s.bezier_geom(copy).unwrap();
    assert_eq!(g.degree(), 4);
    for (q, p) in g.poles().iter().zip(pts) {
        assert!(q.distance(v(-p.x, p.y)) < 1e-9, "{q:?} {p:?}");
    }
    assert!(conflicts(&s).is_empty());
    // Moving a control point of the original moves its image (Symmetric, pole for pole).
    let inner = s.bezier_points(b).unwrap()[2];
    s.points[inner].pos = v(8.0, -6.0);
    solve(&mut s);
    let g = s.bezier_geom(copy).unwrap();
    // (Across the mirror line where the solve left it: it is free too.)
    let CurveKind::Line { a, b: e } = s.curves[axis].kind else {
        panic!()
    };
    for (i, p) in s.bezier_points(b).unwrap().iter().enumerate() {
        let m = crate::geom::mirror_point(s.pos(*p), s.pos(a), s.pos(e));
        assert!(
            g.poles()[i].distance(m) < 1e-7,
            "{i}: {:?} vs {m:?}",
            g.poles()[i]
        );
    }
    assert!(
        s.pos(inner).distance(v(8.0, -3.0)) > 1.0,
        "the drag moved it"
    );
    // Pasted into another sketch, it is still a quartic.
    let mut t = Sketch::new();
    let new = crate::edit::paste(&mut t, &s, v(100.0, 0.0), &[]);
    let degrees: Vec<usize> = new
        .iter()
        .filter_map(|c| t.bezier_geom(*c))
        .map(|g| g.degree())
        .collect();
    assert_eq!(degrees, vec![4, 4]);
}

// ---------------------------------------------------------------------------------------------
// Ellipses (Final re-audit, S8): tangent lines and crossings

#[test]
fn a_line_tangent_to_an_ellipse() {
    let mut s = Sketch::new();
    SketchOp::AddEllipse {
        center: v(0.0, 0.0),
        major: v(30.0, 0.0),
        minor: 10.0,
        construction: false,
        axes: false,
    }
    .apply(&mut s)
    .unwrap();
    let e = s.curves.keys().next().unwrap();
    // A line above it, a little tilted, not touching.
    let (l, ..) = line(&mut s, v(-40.0, 14.0), v(40.0, 18.0));
    let sel = [SketchEntity::Curve(l), SketchEntity::Curve(e)];
    let Fit::Complete(cs) = fit(ConstraintKind::Tangent, &s, &sel) else {
        panic!("a line and an ellipse take Tangent")
    };
    SketchOp::AddConstraint {
        constraints: cs,
        label: "Add tangent",
    }
    .apply(&mut s)
    .unwrap();
    assert!(conflicts(&s).is_empty());
    let g = s.ellipse_geom(e).unwrap();
    let (a, b) = s.curve_ends(l).unwrap();
    let (pa, pb) = (s.pos(a), s.pos(b));
    // Tangent: the line's nearest approach to the ellipse is 0, and it doesn't cross it (the
    // implicit value is ≥ 0 along the line).
    let n = 4000;
    let mut min_d = f64::INFINITY;
    let mut min_imp = f64::INFINITY;
    for i in 0..=n {
        let p = pa.lerp(pb, i as f64 / n as f64);
        min_d = min_d.min(g.distance(p));
        min_imp = min_imp.min(g.implicit(p));
    }
    assert!(min_d < 1e-4, "{min_d}");
    assert!(min_imp > -1e-6, "{min_imp}");
}

#[test]
fn inference_finds_where_an_ellipse_crosses_a_line() {
    use crate::infer::{Shape, intersect};
    let g = crate::geom::EllipseGeom::new(v(0.0, 0.0), v(30.0, 0.0), 10.0);
    let seg = Shape::Segment(v(-50.0, 5.0), v(50.0, 5.0));
    let mut pts = intersect(&Shape::Ellipse(g), &seg);
    pts.sort_by(|p, q| p.x.total_cmp(&q.x));
    // x = ±30·√(1 − 0.25).
    let x = 30.0 * 0.75f64.sqrt();
    assert_eq!(pts.len(), 2);
    assert!(
        pts[0].distance(v(-x, 5.0)) < 1e-9 && pts[1].distance(v(x, 5.0)) < 1e-9,
        "{pts:?}"
    );
    // Only the existing part of a segment counts; and a circle crossing it.
    assert_eq!(intersect(&seg, &Shape::Ellipse(g)).len(), 2);
    assert_eq!(
        intersect(
            &Shape::Segment(v(0.0, 5.0), v(50.0, 5.0)),
            &Shape::Ellipse(g)
        )
        .len(),
        1
    );
    assert_eq!(
        intersect(
            &Shape::Ellipse(g),
            &Shape::Circle {
                center: v(30.0, 0.0),
                radius: 5.0
            }
        )
        .len(),
        2
    );
}

/// Ex2 step 2 (`intro-to-sketching/ex2-step2.png`): lines from the origin with H or V are black
/// (they can't leave their own line), even alone with a free end; the side line joined to the
/// base's free end stays blue (it can still slide along x).
#[test]
fn lines_from_the_origin_with_h_or_v_are_black() {
    for (dx, dy) in [(60.0, 0.0), (-60.0, 0.0), (0.0, 180.0), (0.0, -180.0)] {
        let mut u = Sketch::new();
        let (l, p0, _) = line(&mut u, v(0.0, 0.0), v(dx, dy));
        add(&mut u, ConstraintOf::Coincident(pref(p0), PointRef::Origin));
        let o = Orient::Line(cref(l));
        add(
            &mut u,
            if dx == 0.0 {
                ConstraintOf::Vertical(o)
            } else {
                ConstraintOf::Horizontal(o)
            },
        );
        assert_eq!(analyze(&u).curve(l), Status::Full, "({dx}, {dy})");
    }
    let mut s = Sketch::new();
    let (c, c0, _) = line(&mut s, v(0.0, 0.0), v(0.0, 180.0));
    add(&mut s, ConstraintOf::Coincident(pref(c0), PointRef::Origin));
    add(&mut s, ConstraintOf::Vertical(Orient::Line(cref(c))));
    // The base starts on the centre line's (shared) start point.
    let (b, ..) = line(&mut s, v(0.0, 0.0), v(-60.0, 0.0));
    add(&mut s, ConstraintOf::Horizontal(Orient::Line(cref(b))));
    let (side, ..) = line(&mut s, v(-60.0, 0.0), v(-60.0, 45.0));
    add(&mut s, ConstraintOf::Vertical(Orient::Line(cref(side))));
    let a = analyze(&s);
    assert_eq!(
        (a.curve(c), a.curve(b), a.curve(side)),
        (Status::Full, Status::Full, Status::Under)
    );
}

/// #96: a negative distance puts its point on the other side, and a positive one back; the
/// value keeps its sign while the solver holds the size.
#[test]
fn a_negative_distance_flips_its_point() {
    for kind in ["horizontal", "vertical", "aligned"] {
        let mut s = Sketch::new();
        let (_, a, b) = line(&mut s, v(5.0, 5.0), v(25.0, 15.0));
        add(&mut s, ConstraintOf::FixPoint(pref(a)));
        let k = match kind {
            "horizontal" => DimensionKind::Horizontal { a, b },
            "vertical" => DimensionKind::Vertical { a, b },
            _ => DimensionKind::Aligned { a, b },
        };
        dim(&mut s, k, 20.0);
        let id = s.dimensions.keys().next().unwrap();
        let side = |s: &Sketch| {
            let d = s.pos(b) - s.pos(a);
            match kind {
                "horizontal" => d.x,
                "vertical" => d.y,
                _ => d.x.signum() * d.length(),
            }
        };
        assert!(side(&s) > 0.0, "{kind}");
        SketchOp::SetDimensionValue { id, value: -12.0 }
            .apply(&mut s)
            .unwrap();
        assert_eq!(s.dimensions[id].value, -12.0);
        assert!((side(&s) + 12.0).abs() < 1e-6, "{kind}: {}", side(&s));
        assert!((measured(&s, k) - 12.0).abs() < 1e-6, "{kind}");
        assert!(!analyze(&s).has_conflicts(), "{kind}");
        // Larger, still on that side (no flip back), then positive again: back across.
        SketchOp::SetDimensionValue { id, value: -18.0 }
            .apply(&mut s)
            .unwrap();
        assert!((side(&s) + 18.0).abs() < 1e-6, "{kind}: {}", side(&s));
        SketchOp::SetDimensionValue { id, value: 7.0 }
            .apply(&mut s)
            .unwrap();
        assert!((side(&s) - 7.0).abs() < 1e-6, "{kind}: {}", side(&s));
    }
}

/// #96: a point-to-line distance turning negative puts the point across the line.
#[test]
fn a_negative_point_line_distance_crosses_the_line() {
    let mut s = Sketch::new();
    let (l, a, b) = line(&mut s, v(0.0, 0.0), v(40.0, 0.0));
    add(&mut s, ConstraintOf::FixPoint(pref(a)));
    add(&mut s, ConstraintOf::FixPoint(pref(b)));
    let p = s.add_point(v(10.0, 8.0));
    let k = DimensionKind::PointLine {
        p: pref(p),
        line: cref(l),
    };
    dim(&mut s, k, 8.0);
    let id = s.dimensions.keys().next().unwrap();
    SketchOp::SetDimensionValue { id, value: -5.0 }
        .apply(&mut s)
        .unwrap();
    assert!((s.pos(p).y + 5.0).abs() < 1e-6, "{:?}", s.pos(p));
}

/// #96: an angle dimension turns its line like a hinge: on round the way it turns, smoothly
/// through 180° and 360° and back below 0° (any value goes), past 180° with its arc and value
/// round the outside; its label dragged back between the rays measures the same rays the other
/// way round.
#[test]
fn an_angle_turns_its_line_like_a_hinge() {
    let mut s = Sketch::new();
    let (la, a0, _) = line(&mut s, v(0.0, 0.0), v(30.0, 0.0));
    let (lb, b0, _) = line(&mut s, v(0.0, 0.0), v(20.0, 20.0));
    assert_eq!(a0, b0, "the lines share their corner");
    add(&mut s, ConstraintOf::FixPoint(pref(a0)));
    add(&mut s, ConstraintOf::Horizontal(Orient::Line(cref(la))));
    let k = DimensionKind::Angle {
        a: cref(la),
        b: cref(lb),
        flip_a: false,
        flip_b: false,
        ccw: None,
    };
    dim(&mut s, k, 45.0);
    let id = s.dimensions.keys().next().unwrap();
    // Which way the second line points, and where `deg` (anticlockwise from +X) points.
    let dir = |s: &Sketch| (s.pos(lb_end(s, lb)) - v(0.0, 0.0)).normalize();
    let at = |deg: f64| v(deg.to_radians().cos(), deg.to_radians().sin());
    let set = |s: &mut Sketch, value: f64| {
        SketchOp::SetDimensionValue { id, value }.apply(s).unwrap();
        assert!(
            (dir(s) - at(value)).length() < 1e-6,
            "{value}: {:?}",
            dir(s)
        );
        assert!(!analyze(s).has_conflicts(), "{value}");
        let m = crate::dimension::measured_value(s, &s.dimensions[id]).unwrap();
        assert!((m - value).abs() < 1e-6, "{value}: measured {m}");
        // Swung round, not stretched.
        let l = s.line_length(lb).unwrap();
        assert!((l - 20.0 * 2f64.sqrt()).abs() < 1e-6, "{value}: length {l}");
    };
    // Two turns round in 10° steps, as a variable driving it would, then back past 0°.
    for i in 0..=72 {
        set(&mut s, 45.0 + i as f64 * 10.0);
    }
    for value in [180.0, 0.0, -30.0, -200.0, 270.0, 90.0, 400.0] {
        set(&mut s, value);
    }
    // 270°: a quarter turn the other side of the first line, the arc and value outside.
    set(&mut s, 270.0);
    assert!((dir(&s) - v(0.0, -1.0)).length() < 1e-6);
    let st = crate::dimension::LayoutStyle::new(10.0, (12.0, 6.0));
    let lay = crate::dimension::layout(&s, &s.dimensions[id], st).unwrap();
    assert!(!lay.arcs.is_empty());
    for g in &lay.arcs {
        let mid = g.point_at(g.start_angle + g.sweep / 2.0);
        assert_eq!(
            crate::dimension::angle_outside(&s, k, mid),
            Some(true),
            "{g:?}"
        );
    }
    assert_eq!(
        crate::dimension::angle_outside(&s, k, lay.label),
        Some(true)
    );
    // Measured between the rays again: the geometry stays, 90° the other way round (clockwise),
    // which it now turns.
    let before = s.clone();
    SketchOp::SetAngleOutside { id, outside: false }
        .apply(&mut s)
        .unwrap();
    assert!((s.dimensions[id].value - 90.0).abs() < 1e-9);
    assert!(
        s.pos(lb_end(&s, lb))
            .distance(before.pos(lb_end(&before, lb)))
            < 1e-6
    );
    assert_eq!(
        crate::dimension::angle_ccw(&s, s.dimensions[id].kind),
        Some(false)
    );
    SketchOp::SetDimensionValue { id, value: 180.0 }
        .apply(&mut s)
        .unwrap();
    assert!((dir(&s) - v(-1.0, 0.0)).length() < 1e-6, "{:?}", dir(&s));
    // A label outside the rays asks for the outside, one between them for the inside.
    SketchOp::SetDimensionValue { id, value: 60.0 }
        .apply(&mut s)
        .unwrap();
    let x = v(0.0, 0.0);
    let inside = x + (v(1.0, 0.0) + dir(&s)) * 5.0;
    assert_eq!(crate::dimension::angle_outside(&s, k, inside), Some(false));
    assert_eq!(
        crate::dimension::angle_outside(&s, k, x - (inside - x)),
        Some(true)
    );
}

fn lb_end(s: &Sketch, l: CurveId) -> PointId {
    s.curve_ends(l).unwrap().1
}

/// #96: making a dimension driving again keeps the side it measured: a negative distance
/// stays negative (an angle outside: `driven_and_expression_angles_keep_their_side`).
#[test]
fn driving_again_keeps_the_side() {
    let mut s = Sketch::new();
    let (_, a, b) = line(&mut s, v(0.0, 0.0), v(10.0, 0.0));
    add(&mut s, ConstraintOf::FixPoint(pref(a)));
    let k = DimensionKind::Horizontal { a, b };
    dim(&mut s, k, 10.0);
    let id = s.dimensions.keys().next().unwrap();
    SketchOp::SetDimensionValue { id, value: -10.0 }
        .apply(&mut s)
        .unwrap();
    for driven in [true, false] {
        SketchOp::SetDimensionDriven { id, driven }
            .apply(&mut s)
            .unwrap();
    }
    assert!((s.dimensions[id].value + 10.0).abs() < 1e-6);
    assert!((s.pos(b).x + 10.0).abs() < 1e-6);
}

/// #96: a negative distance to a plane axis puts the point across the axis; a negative first
/// dimension (which scales the sketch) flips and scales by its size.
#[test]
fn negative_to_an_axis_and_a_negative_first_dimension() {
    let mut s = Sketch::new();
    let p = s.add_point(v(10.0, 8.0));
    let k = DimensionKind::PointLine {
        p: pref(p),
        line: CurveRef::XAxis,
    };
    dim(&mut s, k, 8.0);
    let id = s.dimensions.keys().next().unwrap();
    SketchOp::SetDimensionValue { id, value: -5.0 }
        .apply(&mut s)
        .unwrap();
    assert!((s.pos(p).y + 5.0).abs() < 1e-6, "{:?}", s.pos(p));
    // A free line's first dimension typed -40: scaled to 40 long, its end on the other side.
    let mut s = Sketch::new();
    let (_, a, b) = line(&mut s, v(5.0, 0.0), v(25.0, 0.0));
    let k = DimensionKind::Horizontal { a, b };
    dim(&mut s, k, 20.0);
    let id = s.dimensions.keys().next().unwrap();
    crate::edit::set_value_op(&s, id, -40.0, true)
        .apply(&mut s)
        .unwrap();
    assert_eq!(s.dimensions[id].value, -40.0);
    assert!(
        ((s.pos(b) - s.pos(a)).x + 40.0).abs() < 1e-6,
        "{:?}",
        s.pos(b)
    );
    // A dimension made with a negative value puts its point on the other side at once.
    let mut s = Sketch::new();
    let (_, a, b) = line(&mut s, v(0.0, 0.0), v(30.0, 0.0));
    add(&mut s, ConstraintOf::FixPoint(pref(a)));
    dim(&mut s, DimensionKind::Aligned { a, b }, -30.0);
    assert!((s.pos(b).x + 30.0).abs() < 1e-6, "{:?}", s.pos(b));
}

/// #96: a driven dimension shows its value on its side, and an angle a variable sets keeps its
/// side (its expression would set it back).
#[test]
fn driven_and_expression_angles_keep_their_side() {
    let mut s = Sketch::new();
    let (la, _, _) = line(&mut s, v(0.0, 0.0), v(30.0, 0.0));
    let (lb, _, _) = line(&mut s, v(0.0, 0.0), v(0.0, 20.0));
    let k = DimensionKind::Angle {
        a: cref(la),
        b: cref(lb),
        flip_a: false,
        flip_b: false,
        ccw: None,
    };
    dim(&mut s, k, 270.0);
    let id = s.dimensions.keys().next().unwrap();
    SketchOp::SetDimensionDriven { id, driven: true }
        .apply(&mut s)
        .unwrap();
    let d = s.dimensions[id];
    assert!((crate::dimension::measured_value(&s, &d).unwrap() - 270.0).abs() < 1e-6);
    SketchOp::SetDimensionDriven { id, driven: false }
        .apply(&mut s)
        .unwrap();
    assert!((s.dimensions[id].value - 270.0).abs() < 1e-6);
    s.expressions.push((id, "#a".into()));
    assert!(
        SketchOp::SetAngleOutside { id, outside: false }
            .apply(&mut s)
            .is_err()
    );
}

/// #96: a negative angle turns its line back past the first, its arc the short way back, and
/// its label dragged outside measures the same lines the long way on; a negative length that
/// turns the first line round takes the line hinged on it round too, and one that turns the
/// second line round keeps the angle (taken along the line's other way).
#[test]
fn a_negative_angle_and_hinges_on_a_line_turned_round() {
    let mut s = Sketch::new();
    let (la, a0, a1) = line(&mut s, v(0.0, 0.0), v(30.0, 0.0));
    let (lb, b0, b1) = line(&mut s, v(0.0, 0.0), v(20.0, 20.0));
    assert_eq!(a0, b0, "the lines share their corner");
    add(&mut s, ConstraintOf::FixPoint(pref(a0)));
    add(&mut s, ConstraintOf::Horizontal(Orient::Line(cref(la))));
    let k = DimensionKind::Angle {
        a: cref(la),
        b: cref(lb),
        flip_a: false,
        flip_b: false,
        ccw: None,
    };
    dim(&mut s, k, 45.0);
    dim(&mut s, DimensionKind::Aligned { a: a0, b: a1 }, 30.0);
    let find = |s: &Sketch, k: DimensionKind| {
        s.dimensions
            .iter()
            .find(|(_, d)| d.kind.same(&k))
            .unwrap()
            .0
    };
    let (id, len) = (
        find(&s, k),
        find(&s, DimensionKind::Aligned { a: a0, b: a1 }),
    );
    let dir = |s: &Sketch, l: CurveId| {
        let (p, q) = s.curve_ends(l).unwrap();
        (s.pos(q) - s.pos(p)).normalize()
    };
    let at = |deg: f64| v(deg.to_radians().cos(), deg.to_radians().sin());
    let sweep = |s: &Sketch| crate::dimension::angle_sweep(s, &s.dimensions[id]).unwrap();
    SketchOp::SetDimensionValue { id, value: -30.0 }
        .apply(&mut s)
        .unwrap();
    assert!(
        (dir(&s, lb) - at(-30.0)).length() < 1e-6,
        "{:?}",
        dir(&s, lb)
    );
    assert!((sweep(&s) + 30.0).abs() < 1e-6, "{}", sweep(&s));
    // Outside: 330° the long way on, still anticlockwise, the lines as they were.
    SketchOp::SetAngleOutside { id, outside: true }
        .apply(&mut s)
        .unwrap();
    assert!((s.dimensions[id].value - 330.0).abs() < 1e-9);
    assert_eq!(
        crate::dimension::angle_ccw(&s, s.dimensions[id].kind),
        Some(true)
    );
    assert!((sweep(&s) - 330.0).abs() < 1e-6, "{}", sweep(&s));
    assert!(
        (dir(&s, lb) - at(-30.0)).length() < 1e-6,
        "{:?}",
        dir(&s, lb)
    );
    // The first line turned round: the second swings round with it, 330° on from it still.
    let long = s.line_length(lb).unwrap();
    SketchOp::SetDimensionValue {
        id: len,
        value: -30.0,
    }
    .apply(&mut s)
    .unwrap();
    assert!(
        (dir(&s, la) - v(-1.0, 0.0)).length() < 1e-6,
        "{:?}",
        dir(&s, la)
    );
    assert!(
        (dir(&s, lb) - at(150.0)).length() < 1e-6,
        "{:?}",
        dir(&s, lb)
    );
    assert!((s.line_length(lb).unwrap() - long).abs() < 1e-6);
    let m = crate::dimension::measured_value(&s, &s.dimensions[id]).unwrap();
    assert!((m - 330.0).abs() < 1e-6, "{m}");
    // The second line turned round by its own length: it stays turned, the angle holding.
    let kb = DimensionKind::Aligned { a: b0, b: b1 };
    dim(&mut s, kb, long);
    let lid = find(&s, kb);
    SketchOp::SetDimensionValue {
        id: lid,
        value: -long,
    }
    .apply(&mut s)
    .unwrap();
    assert!(
        (dir(&s, lb) - at(-30.0)).length() < 1e-6,
        "{:?}",
        dir(&s, lb)
    );
    assert!(
        (dir(&s, la) - v(-1.0, 0.0)).length() < 1e-6,
        "{:?}",
        dir(&s, la)
    );
    let m = crate::dimension::measured_value(&s, &s.dimensions[id]).unwrap();
    assert!((m - 330.0).abs() < 1e-6, "{m}");
    assert!(!analyze(&s).has_conflicts());
}

/// presso df64's foot sketch (Sketch 6): a 130 mm circle whose centre is the top end of a
/// vertical construction line from the origin, and two lines from points on it level with its
/// centre down to a fixed ellipse (the leg's edge, used), tangent to it there. Dragging the
/// centre anywhere off the axis can't put it at the cursor: it follows as near as it can (up
/// and down the axis, level with the cursor), the lines with it, frame after frame without a
/// jump (it went to wherever projecting the constraints back from the cursor landed, a line
/// flipping to the ellipse's other tangent).
#[test]
fn a_drag_the_constraints_cant_reach_follows_as_near_as_they_let_it() {
    let mut s = Sketch::new();
    let (yc, top) = (-13.502607321446826, 57.33074843455763);
    SketchOp::AddEllipse {
        center: v(0.0, yc),
        major: v(0.0, top),
        minor: 65.0,
        construction: true,
        axes: false,
    }
    .apply(&mut s)
    .unwrap();
    let ellipse = s
        .curves
        .iter()
        .find(|(_, c)| matches!(c.kind, CurveKind::Ellipse { .. }))
        .map(|(k, _)| k)
        .unwrap();
    s.add_constraint(ConstraintOf::FixCurve(CurveRef::Curve(ellipse)));
    let (axis, o, c) = line(&mut s, v(0.0, 0.0), v(0.0, 245.0));
    s.curves[axis].construction = true;
    s.add_constraint(ConstraintOf::Coincident(
        PointRef::Point(o),
        PointRef::Origin,
    ));
    s.add_constraint(ConstraintOf::Vertical(Orient::Line(CurveRef::Curve(axis))));
    let round = s.curves.insert(Curve {
        kind: CurveKind::Circle {
            center: c,
            radius: 65.0,
        },
        construction: false,
    });
    s.dimensions.insert(Dimension {
        kind: DimensionKind::Diameter { curve: round },
        value: 130.0,
        offset: 0.0,
        along: 0.0,
        driven: false,
    });
    let mut sides = Vec::new();
    for x in [65.0, -65.0] {
        let (l, a, b) = line(&mut s, v(x, 245.0), v(x, yc));
        s.add_constraint(ConstraintOf::PointOnCurve(
            PointRef::Point(a),
            CurveRef::Curve(round),
        ));
        s.add_constraint(ConstraintOf::Horizontal(Orient::Points(
            PointRef::Point(a),
            PointRef::Point(c),
        )));
        s.add_constraint(ConstraintOf::PointOnCurve(
            PointRef::Point(b),
            CurveRef::Curve(ellipse),
        ));
        s.add_constraint(ConstraintOf::Tangent(
            CurveRef::Curve(ellipse),
            CurveRef::Curve(l),
        ));
        sides.push((a, b, x));
    }
    let skip = HashSet::new();
    let base = s.clone();
    let mut live = s.clone();
    // The cursor wanders off the axis while it goes up and back down.
    let mut last = live.pos(c);
    for i in 0..=60 {
        let t = i as f64 / 60.0;
        let cursor = v(
            40.0 * (t * 9.0).sin(),
            245.0 + 60.0 * (t * std::f64::consts::PI).sin(),
        );
        assert!(
            drag_from(&base, &mut live, &Drag::Points(vec![(c, cursor)]), &skip),
            "frame {i}"
        );
        let at = live.pos(c);
        // On the axis, level with the cursor.
        assert!(
            at.x.abs() < 1e-6 && (at.y - cursor.y).abs() < 1e-6,
            "{i}: {at:?} for {cursor:?}"
        );
        // No jump: it moved no more than the cursor did up or down.
        assert!((at.y - last.y).abs() < 10.0, "{i}: {last:?} -> {at:?}");
        last = at;
        // The lines kept to the minor axis's ends, vertical.
        for (a, b, x) in &sides {
            assert!(
                live.pos(*a).distance(v(*x, at.y)) < 1e-6,
                "{i}: {:?}",
                live.pos(*a)
            );
            assert!(
                live.pos(*b).distance(v(*x, yc)) < 1e-4,
                "{i}: {:?}",
                live.pos(*b)
            );
        }
    }
}

/// The user's filleted outline (test_shell, Part Studio 2, Sketch 2): dragging the fillet's
/// center keeps its radius and stretches and turns the lines, rather than shrinking the fillet
/// to nothing and turning it inside out; the far corners stay put.
#[test]
fn dragging_a_fillet_center_keeps_its_radius() {
    let mut s = Sketch::new();
    let p = [
        v(43.991991237810595, 9.200850388828526),
        v(48.91638522787889, 9.168571410737757),
        v(64.3472799519772, 6.485757158725679),
        v(50.3061101937421, 12.461565963684604),
        v(46.920413830174724, 14.377024899803205),
        v(65.63724834512426, 12.461565963684604),
        v(65.63724834512426, 6.485757158725679),
        v(64.02239863436182, 5.237369965270501),
    ];
    let [p1, p2, p4, p5, p6, p7, p8, p9] = p;
    let (l1, ..) = line(&mut s, p1, p2);
    let (l2, ..) = line(&mut s, p2, p9);
    let (l3, ..) = line(&mut s, p8, p7);
    let (l4, ..) = line(&mut s, p7, p5);
    let (l5, ..) = line(&mut s, p5, p6);
    let (l6, ..) = line(&mut s, p6, p1);
    let a = arc(&mut s, p4, p9, p8);
    let _ = l1;
    for c in [
        Constraint::Perpendicular(CurveRef::Curve(l6), CurveRef::Curve(l5)),
        Constraint::Vertical(Orient::Line(CurveRef::Curve(l3))),
        Constraint::Perpendicular(CurveRef::Curve(l4), CurveRef::Curve(l3)),
        Constraint::Tangent(CurveRef::Curve(a), CurveRef::Curve(l2)),
        Constraint::Tangent(CurveRef::Curve(a), CurveRef::Curve(l3)),
    ] {
        s.constraints.insert(c);
    }
    let r0 = s.arc_geom(a).unwrap().radius;
    let center = s.point_at(p4, 1e-9).unwrap();
    let far = s.point_at(p1, 1e-9).unwrap();
    let base = s.clone();
    // Down and to the right, well past the fillet's own size; far out; up into the shape.
    for d in [v(4.0, -3.0), v(15.0, -8.0), v(-3.0, 2.0)] {
        let to = p4 + d;
        let mut live = base.clone();
        assert!(drag_from(
            &base,
            &mut live,
            &Drag::Points(vec![(center, to)]),
            &HashSet::new()
        ));
        assert!(live.pos(center).distance(to) < 1e-6);
        let g = live.arc_geom(a).unwrap();
        assert!(
            (g.radius - r0).abs() < 1e-6,
            "{d:?}: radius {} (was {r0})",
            g.radius
        );
        assert!(
            live.pos(far).distance(p1) < 0.5,
            "{d:?}: far corner moved to {:?}",
            live.pos(far)
        );
        assert!(analyze(&live).conflicting.is_empty());
    }
}

/// #205: a formula of constants is kept as typed until a new value replaces it; one naming a
/// variable stays, for the document to evaluate again.
#[test]
fn a_new_value_drops_a_formula_of_constants_but_not_one_of_variables() {
    let mut s = Sketch::new();
    let (sides, _) = origin_rect(&mut s);
    let (b0, b1) = s.curve_ends(sides[0]).unwrap();
    dim(&mut s, DimensionKind::Aligned { a: b0, b: b1 }, 50.0);
    let id = s.dimensions.keys().next().unwrap();
    let expr = |e: &str| SketchOp::SetDimensionExpr {
        id,
        expr: Some(e.into()),
    };
    expr("100/2").apply(&mut s).unwrap();
    assert_eq!(s.expression(id), Some("100/2"));
    SketchOp::SetDimensionValue { id, value: 60.0 }
        .apply(&mut s)
        .unwrap();
    assert_eq!(s.expression(id), None);
    // A new value and its formula together, as the value editor sets them.
    SketchOp::Batch(vec![
        SketchOp::SetDimensionValue { id, value: 70.0 },
        expr("140/2"),
    ])
    .apply(&mut s)
    .unwrap();
    assert_eq!(s.expression(id), Some("140/2"));
    expr("#w + 10").apply(&mut s).unwrap();
    SketchOp::SetDimensionValue { id, value: 80.0 }
        .apply(&mut s)
        .unwrap();
    assert_eq!(s.expression(id), Some("#w + 10"));
    assert_eq!(s.variable_expression(id), Some("#w + 10"));
    // Driven, a dimension measures: a formula of constants goes, one of variables waits.
    let driven = |driven| SketchOp::SetDimensionDriven { id, driven };
    driven(true).apply(&mut s).unwrap();
    assert_eq!(s.expression(id), Some("#w + 10"));
    driven(false).apply(&mut s).unwrap();
    expr("100/2").apply(&mut s).unwrap();
    assert_eq!(s.variable_expression(id), None);
    driven(true).apply(&mut s).unwrap();
    assert_eq!(s.expression(id), None);
}

// ---------------------------------------------------------------------------------------------
// More selections for Midpoint, Equal and Symmetric (#798)

/// Applies what a tool makes of a selection (it must fit).
fn apply_fit(s: &mut Sketch, kind: ConstraintKind, sel: &[SketchEntity]) -> Vec<Constraint> {
    let Fit::Complete(cs) = fit(kind, s, sel) else {
        panic!("{kind:?} fits {sel:?}: {:?}", fit(kind, s, sel))
    };
    add_all(s, &cs);
    cs
}

fn add_all(s: &mut Sketch, cs: &[Constraint]) {
    SketchOp::AddConstraint {
        constraints: cs.to_vec(),
        label: "test",
    }
    .apply(s)
    .unwrap();
}

fn ellipse(s: &mut Sketch, center: Vec2, major: Vec2, minor: f64) -> CurveId {
    SketchOp::AddEllipse {
        center,
        major,
        minor,
        construction: false,
        axes: false,
    }
    .apply(s)
    .unwrap();
    s.curves.keys().last().unwrap()
}

/// An elliptical arc centred at `c`, lying flat with half-axes `a` and `b`, from its major
/// point a quarter turn round.
fn ellipse_arc(s: &mut Sketch, c: Vec2, a: f64, b: f64) -> CurveId {
    let center = s.add_point(c);
    let major = s.add_point(c + v(a, 0.0));
    let start = s.add_point(c + v(a, 0.0));
    let end = s.add_point(c + v(0.0, b));
    s.curves.insert(Curve {
        kind: CurveKind::EllipseArc {
            center,
            major,
            minor: b,
            start,
            end,
        },
        construction: false,
    })
}

/// The ellipse's half-axes: major, minor.
fn half_axes(s: &Sketch, e: CurveId) -> (f64, f64) {
    let CurveKind::Ellipse {
        center,
        major,
        minor,
    } = s.curves[e].kind
    else {
        panic!("an ellipse")
    };
    (s.pos(center).distance(s.pos(major)), minor)
}

/// A point and an arc take Midpoint: the point goes halfway along the arc (on it, equally far
/// from both ends), not to the middle of its chord. A full circle has no middle.
#[test]
fn midpoint_of_an_arc() {
    let mut s = Sketch::new();
    // A quarter arc round (0, 0), radius 10, from (10, 0) to (0, 10).
    let ar = arc(&mut s, v(0.0, 0.0), v(10.0, 0.0), v(0.0, 10.0));
    let p = s.add_point(v(3.0, 2.0));
    let cs = apply_fit(
        &mut s,
        ConstraintKind::Midpoint,
        &[SketchEntity::Point(p), SketchEntity::Curve(ar)],
    );
    assert_eq!(cs, vec![ConstraintOf::Midpoint(pref(p), cref(ar))]);
    assert!(conflicts(&s).is_empty());
    let mid = s.curve_mid(ar).unwrap();
    assert!(s.pos(p).distance(mid) < 1e-6, "{:?} vs {mid:?}", s.pos(p));
    let g = s.arc_geom(ar).unwrap();
    assert!(
        (s.pos(p).distance(g.center) - g.radius).abs() < 1e-6,
        "on the arc"
    );
    // The arc first works too.
    let q = s.add_point(v(-4.0, -4.0));
    assert!(matches!(
        fit(
            ConstraintKind::Midpoint,
            &s,
            &[SketchEntity::Curve(ar), SketchEntity::Point(q)]
        ),
        Fit::Complete(_)
    ));
    let c = circle(&mut s, v(40.0, 0.0), 5.0);
    assert_eq!(
        fit(
            ConstraintKind::Midpoint,
            &s,
            &[SketchEntity::Point(q), SketchEntity::Curve(c)]
        ),
        Fit::Invalid
    );
    check_jacobian(&s);
}

/// The point goes to the arc's middle even from right by the point opposite it (as far from
/// both ends, but on the rest of the circle), and on an arc of more than half a turn.
#[test]
fn midpoint_of_an_arc_is_one_sided() {
    // (arc center, start, end, where the point starts)
    let cases = [
        // A quarter arc; the point just off the opposite point (−7.07, −7.07).
        (v(0.0, 0.0), v(10.0, 0.0), v(0.0, 10.0), v(-7.5, -6.5)),
        // Three quarters, from (10, 0) round through (−10, 0) to (0, −10): its middle is at
        // 135°, the point starts near −45°.
        (v(0.0, 0.0), v(10.0, 0.0), v(0.0, -10.0), v(6.0, -8.0)),
    ];
    for (c, a, b, start) in cases {
        let mut s = Sketch::new();
        let ar = arc(&mut s, c, a, b);
        let p = s.add_point(start);
        let want = s.curve_mid(ar).unwrap();
        // The arc held, so only the point can move.
        s.add_constraint(ConstraintOf::FixCurve(cref(ar)));
        apply_fit(
            &mut s,
            ConstraintKind::Midpoint,
            &[SketchEntity::Point(p), SketchEntity::Curve(ar)],
        );
        assert!(conflicts(&s).is_empty());
        assert!(s.pos(p).distance(want) < 1e-6, "{:?} vs {want:?}", s.pos(p));
        check_jacobian(&s);
    }
}

/// Applies what a constraint tool does with `sel` ([`crate::constraint::fit_op`]).
fn apply_tool(s: &mut Sketch, kind: ConstraintKind, sel: &[SketchEntity]) -> crate::SketchOp {
    let crate::constraint::FitOp::Complete(op) = crate::constraint::fit_op(kind, s, sel, |_| None)
    else {
        panic!("{kind:?} takes {sel:?}");
    };
    op.apply(s).unwrap();
    *op
}

/// Horizontal and Vertical of a point and a line align the point with the line's middle: a
/// point held there by an ordinary Midpoint, added or used again, in the one edit.
#[test]
fn a_point_aligns_with_a_lines_middle() {
    use crate::constraint::{FitOp, fit_op};
    for (kind, line_first) in [
        (ConstraintKind::Horizontal, false),
        (ConstraintKind::Vertical, false),
        (ConstraintKind::Horizontal, true),
    ] {
        let mut s = Sketch::new();
        let (l, a, b) = line(&mut s, v(0.0, 0.0), v(20.0, 12.0));
        let p = s.add_point(v(40.0, 3.0));
        let mut sel = vec![SketchEntity::Point(p), SketchEntity::Curve(l)];
        if line_first {
            sel.reverse();
        }
        apply_tool(&mut s, kind, &sel);
        assert_eq!(s.points.len(), 4, "one point added, at the middle");
        assert_eq!(s.constraints.len(), 2, "its Midpoint, and the alignment");
        let Some(PointRef::Point(m)) = s.held_midpoint(l) else {
            panic!("a point is held at the middle");
        };
        let off = |s: &Sketch, p: PointId| {
            let d = s.pos(p) - s.pos(a).midpoint(s.pos(b));
            if kind == ConstraintKind::Horizontal {
                d.y
            } else {
                d.x
            }
        };
        assert!(off(&s, p).abs() < 1e-9);
        assert!(s.pos(m).distance(s.pos(a).midpoint(s.pos(b))) < 1e-9);
        assert!(conflicts(&s).is_empty());
        // It stays level with the middle when the line changes.
        let moved = s.pos(b) + v(6.0, 30.0);
        crate::SketchOp::SetGeometry {
            points: vec![(b, moved)],
            radii: vec![],
        }
        .apply(&mut s)
        .unwrap();
        assert!(off(&s, p).abs() < 1e-9);
        // The same picks again have nothing to add; another point uses the same middle.
        assert_eq!(fit_op(kind, &s, &sel, |_| None), FitOp::Satisfied);
        let q = s.add_point(v(-30.0, -8.0));
        apply_tool(
            &mut s,
            kind,
            &[SketchEntity::Point(q), SketchEntity::Curve(l)],
        );
        assert_eq!(s.points.len(), 5, "no second middle");
        assert_eq!(s.constraints.len(), 3);
        assert!(off(&s, q).abs() < 1e-9);
        // The two constraints are separate: without the alignment, the point stays in the middle.
        let k = s
            .constraints
            .iter()
            .find(|(_, c)| c.uses_point(q))
            .map(|(k, _)| k)
            .unwrap();
        s.constraints.remove(k);
        assert_eq!(s.held_midpoint(l), Some(pref(m)));
    }
}

/// What has no middle to align with, and what reads as before.
#[test]
fn middles_are_only_for_a_point_and_a_line() {
    use crate::constraint::{FitOp, fit_op};
    let mut s = Sketch::new();
    let (l, a, _) = line(&mut s, v(0.0, 0.0), v(20.0, 12.0));
    let (m, ..) = line(&mut s, v(0.0, 30.0), v(20.0, 36.0));
    let c = circle(&mut s, v(60.0, 0.0), 5.0);
    let p = s.add_point(v(40.0, 3.0));
    let at =
        |s: &Sketch, sel: &[SketchEntity]| fit_op(ConstraintKind::Horizontal, s, sel, |_| None);
    use SketchEntity as E;
    // Lines alone are made horizontal, each of them.
    let FitOp::Complete(op) = at(&s, &[E::Curve(l), E::Curve(m)]) else {
        panic!()
    };
    assert!(matches!(
        *op,
        crate::SketchOp::AddConstraint { ref constraints, .. }
            if *constraints == [l, m].map(|c| ConstraintOf::Horizontal(Orient::Line(cref(c))))
    ));
    // A line's own end, an axis and a circle have no middle to take.
    for sel in [
        [E::Point(a), E::Curve(l)],
        [E::Point(p), E::XAxis],
        [E::Point(p), E::Curve(c)],
    ] {
        assert_eq!(at(&s, &sel), FitOp::Invalid, "{sel:?}");
    }
    // The origin is a point.
    apply_tool(&mut s, ConstraintKind::Vertical, &[E::Origin, E::Curve(l)]);
    assert!(s.curve_mid(l).unwrap().x.abs() < 1e-9);
}

/// A point lying at a line's middle by chance is held there by the alignment; one another
/// constraint already puts there (a center-point rectangle's center, on its diagonal) is used as
/// it is, so nothing is over-defined.
#[test]
fn a_point_already_at_the_middle_is_used() {
    use SketchEntity as E;
    let mut s = Sketch::new();
    let (l, ..) = line(&mut s, v(0.0, 0.0), v(20.0, 12.0));
    let m = s.add_point(v(10.0, 6.0));
    let p = s.add_point(v(40.0, 3.0));
    apply_tool(
        &mut s,
        ConstraintKind::Horizontal,
        &[E::Point(p), E::Curve(l)],
    );
    assert_eq!(s.held_midpoint(l), Some(pref(m)));
    assert_eq!(s.points.len(), 4);

    let mut s = Sketch::new();
    let (l, a, b) = line(&mut s, v(0.0, 0.0), v(20.0, 12.0));
    let m = s.add_point(v(10.0, 6.0));
    s.add_constraint(ConstraintOf::Center(pref(m), pref(a), pref(b)));
    let p = s.add_point(v(40.0, 3.0));
    apply_tool(
        &mut s,
        ConstraintKind::Horizontal,
        &[E::Point(p), E::Curve(l)],
    );
    assert_eq!((s.points.len(), s.constraints.len()), (4, 2));
    assert!((s.pos(m).y - s.pos(p).y).abs() < 1e-9);
    assert!(analyze(&s).redundant.is_empty());
}

/// Midpoint of two lines: they cross at their middles. The first stays, the second moves without
/// turning or changing its length.
#[test]
fn midpoint_of_two_lines() {
    use crate::constraint::{FitOp, fit_op};
    let mut s = Sketch::new();
    let (l, a, b) = line(&mut s, v(0.0, 0.0), v(20.0, 12.0));
    let (m, c, d) = line(&mut s, v(50.0, 0.0), v(44.0, 30.0));
    let (first, along) = ((s.pos(a), s.pos(b)), s.pos(d) - s.pos(c));
    let sel = [SketchEntity::Curve(l), SketchEntity::Curve(m)];
    assert_eq!(
        fit_op(ConstraintKind::Midpoint, &s, &sel[..1], |_| None),
        FitOp::Partial
    );
    let before = analyze(&s).dof;
    apply_tool(&mut s, ConstraintKind::Midpoint, &sel);
    assert!(conflicts(&s).is_empty());
    assert!(s.curve_mid(l).unwrap().distance(s.curve_mid(m).unwrap()) < 1e-9);
    assert!(s.pos(a).distance(first.0) < 1e-9 && s.pos(b).distance(first.1) < 1e-9);
    assert!((s.pos(d) - s.pos(c)).distance(along) < 1e-6);
    // The crossing is fixed in both, so the pair loses two degrees of freedom.
    assert_eq!(analyze(&s).dof, before - 2);
    assert_eq!(
        fit_op(ConstraintKind::Midpoint, &s, &sel, |_| None),
        FitOp::Satisfied
    );
    // Two sides of a corner can't cross at their middles; a line and an axis have only one.
    let (e, _, f) = line(&mut s, v(0.0, 60.0), v(20.0, 60.0));
    let g = s.add_point(v(20.0, 90.0));
    let h = s.curves.insert(Curve {
        kind: CurveKind::Line { a: f, b: g },
        construction: false,
    });
    for sel in [
        [SketchEntity::Curve(e), SketchEntity::Curve(h)],
        [SketchEntity::Curve(e), SketchEntity::XAxis],
    ] {
        assert_eq!(
            fit_op(ConstraintKind::Midpoint, &s, &sel, |_| None),
            FitOp::Invalid
        );
    }
}

/// Equal takes two or more ellipses: each is made alike the first in both half-axes. A list
/// must be all of one kind.
#[test]
fn equal_ellipses() {
    let mut s = Sketch::new();
    let e1 = ellipse(&mut s, v(0.0, 0.0), v(30.0, 0.0), 10.0);
    let e2 = ellipse(&mut s, v(80.0, 0.0), v(80.0, 22.0), 14.0);
    let e3 = ellipse(&mut s, v(0.0, 80.0), v(25.0, 95.0), 6.0);
    let sel = [e1, e2, e3].map(SketchEntity::Curve);
    let cs = apply_fit(&mut s, ConstraintKind::Equal, &sel);
    assert_eq!(
        cs,
        vec![
            ConstraintOf::Equal(cref(e1), cref(e2)),
            ConstraintOf::Equal(cref(e1), cref(e3)),
        ]
    );
    assert!(conflicts(&s).is_empty());
    let (a1, b1) = half_axes(&s, e1);
    for e in [e2, e3] {
        let (a, b) = half_axes(&s, e);
        assert!(
            (a - a1).abs() < 1e-6 && (b - b1).abs() < 1e-6,
            "{a}, {b} vs {a1}, {b1}"
        );
    }
    // Only sizes are made equal: each keeps its tilt.
    for (e, tilt) in [(e1, 0.0), (e2, 90f64.to_radians()), (e3, 15f64.atan2(25.0))] {
        let CurveKind::Ellipse { center, major, .. } = s.curves[e].kind else {
            unreachable!()
        };
        let d = s.pos(major) - s.pos(center);
        assert!((d.y.atan2(d.x) - tilt).abs() < 1e-6, "{e:?}");
    }
    check_jacobian(&s);
    // Elliptical arcs: with each other and with a whole ellipse. The second arc is larger.
    let arc1 = ellipse_arc(&mut s, v(0.0, -120.0), 20.0, 8.0);
    let arc2 = ellipse_arc(&mut s, v(80.0, -120.0), 28.0, 4.0);
    let cs = apply_fit(
        &mut s,
        ConstraintKind::Equal,
        &[arc1, arc2, e1].map(SketchEntity::Curve),
    );
    assert_eq!(cs.len(), 2);
    assert!(conflicts(&s).is_empty());
    let axes = |k| {
        let (CurveKind::EllipseArc {
            center,
            major,
            minor,
            ..
        }
        | CurveKind::Ellipse {
            center,
            major,
            minor,
        }) = s.curves[k].kind
        else {
            unreachable!()
        };
        (s.pos(center).distance(s.pos(major)), minor)
    };
    for k in [arc2, e1] {
        let ((a, b), (a1, b1)) = (axes(k), axes(arc1));
        assert!((a - a1).abs() < 1e-6 && (b - b1).abs() < 1e-6, "{k:?}");
    }
    // An ellipse and a circle, or a line, are not alike.
    let c = circle(&mut s, v(0.0, -50.0), 5.0);
    let (l, ..) = line(&mut s, v(50.0, -50.0), v(60.0, -50.0));
    for other in [c, l] {
        assert_eq!(
            fit(
                ConstraintKind::Equal,
                &s,
                &[SketchEntity::Curve(e1), SketchEntity::Curve(other)]
            ),
            Fit::Invalid
        );
    }
}

/// Symmetric takes its axis line in any position among the three picks; while picking, one or
/// two picks that can still become a symmetry wait for the rest.
#[test]
fn symmetric_in_any_pick_order() {
    use crate::constraint::symmetric_axis;
    let pt = SketchEntity::Point;
    let cv = SketchEntity::Curve;
    let mut s = Sketch::new();
    let (axis, ..) = line(&mut s, v(0.0, -20.0), v(0.0, 20.0));
    let a = s.add_point(v(-7.0, 3.0));
    let b = s.add_point(v(5.0, 4.0));
    let c1 = circle(&mut s, v(-10.0, -10.0), 3.0);
    let c2 = circle(&mut s, v(12.0, -9.0), 4.0);
    let want_points = Fit::Complete(vec![ConstraintOf::SymmetricPoints(
        pref(a),
        pref(b),
        cref(axis),
    )]);
    for (sel, i) in [
        ([cv(axis), pt(a), pt(b)], 0),
        ([pt(a), cv(axis), pt(b)], 1),
        ([pt(a), pt(b), cv(axis)], 2),
    ] {
        assert_eq!(fit(ConstraintKind::Symmetric, &s, &sel), want_points);
        assert_eq!(symmetric_axis(&s, &sel), Some(i));
    }
    // Two curves, the axis last.
    assert_eq!(
        fit(ConstraintKind::Symmetric, &s, &[cv(c1), cv(c2), cv(axis)]),
        Fit::Complete(vec![ConstraintOf::SymmetricCurves(
            cref(c1),
            cref(c2),
            cref(axis)
        )])
    );
    // Waiting for the rest: a pair without its axis, an axis with half a pair.
    for sel in [
        &[pt(a)][..],
        &[cv(c1)],
        &[pt(a), pt(b)],
        &[cv(c1), cv(c2)],
        &[pt(a), cv(axis)],
        &[cv(c1), cv(axis)],
    ] {
        assert_eq!(
            fit(ConstraintKind::Symmetric, &s, sel),
            Fit::Partial,
            "{sel:?}"
        );
    }
    // An ellipse never pairs: refused from the first pick.
    let el = ellipse(&mut s, v(60.0, 60.0), v(70.0, 60.0), 4.0);
    assert_eq!(fit(ConstraintKind::Symmetric, &s, &[cv(el)]), Fit::Invalid);
    assert_eq!(
        fit(ConstraintKind::Symmetric, &s, &[cv(axis), cv(el)]),
        Fit::Invalid
    );
    // A point and a circle never pair, whichever is the axis.
    assert_eq!(
        fit(ConstraintKind::Symmetric, &s, &[pt(a), cv(c1)]),
        Fit::Invalid
    );
    assert_eq!(
        fit(ConstraintKind::Symmetric, &s, &[pt(a), cv(c1), cv(axis)]),
        Fit::Invalid
    );
    // Three lines: the construction line among them is the axis, wherever it is; with none (or
    // the first one a construction line, as an axis the tool kept), the first.
    let (l1, ..) = line(&mut s, v(-5.0, 0.0), v(-15.0, 10.0));
    let (l2, ..) = line(&mut s, v(5.0, 0.0), v(15.0, 10.0));
    assert_eq!(symmetric_axis(&s, &[cv(axis), cv(l1), cv(l2)]), Some(0));
    assert_eq!(symmetric_axis(&s, &[cv(l1), cv(l2), cv(axis)]), Some(0));
    s.curves[axis].construction = true;
    assert_eq!(symmetric_axis(&s, &[cv(l1), cv(l2), cv(axis)]), Some(2));
    assert_eq!(symmetric_axis(&s, &[cv(l1), cv(axis), cv(l2)]), Some(1));
    let cs = apply_fit(
        &mut s,
        ConstraintKind::Symmetric,
        &[cv(l1), cv(l2), cv(axis)],
    );
    assert_eq!(
        cs,
        vec![ConstraintOf::SymmetricCurves(
            cref(l1),
            cref(l2),
            cref(axis)
        )]
    );
    assert!(conflicts(&s).is_empty());
    // Two construction lines (none first): no one construction line, so the first pick.
    s.curves[l1].construction = true;
    assert_eq!(symmetric_axis(&s, &[cv(l2), cv(l1), cv(axis)]), Some(0));
    // A construction line first (an axis the tool kept) stays the axis.
    assert_eq!(symmetric_axis(&s, &[cv(l1), cv(l2), cv(axis)]), Some(0));
    // An ordinary line first with one construction line after it: the construction line (so
    // an ordinary axis kept for a pair with a construction line in it gives way).
    s.curves[l1].construction = false;
    assert_eq!(symmetric_axis(&s, &[cv(l1), cv(axis), cv(l2)]), Some(1));
}

/// A part vertex not used yet is a point: with it among the picks, the axis is the one line.
#[test]
fn symmetric_axis_with_unused_part_vertices() {
    use crate::constraint::symmetric_axis;
    use crate::{FaceName, FaceOrigin, Link, VertexName};
    let vertex = |i: u64| Link::Vertex {
        feature: uuid::Uuid::nil(),
        vertex: VertexName {
            faces: [i, i + 1, i + 2].map(|curve| {
                FaceName::new(uuid::Uuid::nil(), FaceOrigin::Side { region: 1, curve })
            }),
            index: 0,
        },
    };
    let mut s = Sketch::new();
    let (axis, ..) = line(&mut s, v(0.0, -20.0), v(0.0, 20.0));
    let p = s.add_point(v(5.0, 5.0));
    let (va, vb) = (SketchEntity::Link(vertex(1)), SketchEntity::Link(vertex(4)));
    let ax = SketchEntity::Curve(axis);
    assert_eq!(symmetric_axis(&s, &[va, vb, ax]), Some(2));
    assert_eq!(
        symmetric_axis(&s, &[va, ax, SketchEntity::Point(p)]),
        Some(1)
    );
    assert_eq!(symmetric_axis(&s, &[ax, va, vb]), Some(0));
    assert_eq!(symmetric_axis(&s, &[va, vb]), None);
}

/// A circle through the origin, dragged by its centre along any path right across the origin:
/// it is through the origin all the way, as large as its centre is far from it, and never
/// left at nothing.
#[test]
fn a_circle_through_the_origin_is_dragged_across_it() {
    for off in [0.0, 1e-7, 0.01, 0.2] {
        let mut base = Sketch::new();
        let center = base.add_point(Vec2::new(-10.0, 0.0));
        let c = base.curves.insert(crate::Curve {
            kind: CurveKind::Circle {
                center,
                radius: 10.0,
            },
            construction: false,
        });
        base.constraints.insert(ConstraintOf::PointOnCurve(
            PointRef::Origin,
            CurveRef::Curve(c),
        ));
        let mut live = base.clone();
        for i in 1..=20 {
            let to = Vec2::new(-10.0 + f64::from(i), off * f64::from(i));
            drag_from(
                &base,
                &mut live,
                &Drag::Points(vec![(center, to)]),
                &HashSet::new(),
            );
            let CurveKind::Circle { radius, .. } = live.curves[c].kind else {
                unreachable!()
            };
            let at = live.pos(center);
            assert!((radius - at.distance(Vec2::ZERO)).abs() < 1e-6, "{off} {i}");
            // (Where the centre would be on the origin itself, the circle waits as it was.)
            let to = if to == Vec2::ZERO {
                Vec2::new(-1.0, 0.0)
            } else {
                to
            };
            assert!(at.distance(to) < 1e-6, "{off} {i}: {at:?} for {to:?}");
        }
    }
}
