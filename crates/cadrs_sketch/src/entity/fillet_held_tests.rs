//! A fillet where something holds a side as a whole curve (issue #686).

use super::*;
use crate::projection::Projected;
use crate::solve::{analyze, conflicts};
use crate::{Link, SketchOp};

fn v(x: f64, y: f64) -> Vec2 {
    Vec2::new(x, y)
}

/// A line from (-57, -5) up to the corner (-60, 7), where an arc about (-50, -33) leaves to
/// the right, ending at (-25.26, -0.02). The line runs through the arc's centre.
fn arc_and_line(s: &mut Sketch) -> (PointId, CurveId, CurveId) {
    let (c, p) = (s.add_point(v(-50.0, -33.0)), s.add_point(v(-60.0, 7.0)));
    let r = 1700f64.sqrt();
    let e = s.add_point(v(-50.0 + r * 0.6, -33.0 + r * 0.8));
    let b = s.add_point(v(-57.0, -5.0));
    let line = s.curves.insert(Curve {
        kind: CurveKind::Line { a: b, b: p },
        construction: false,
    });
    let arc = s.curves.insert(Curve {
        kind: CurveKind::Arc {
            center: c,
            start: e,
            end: p,
        },
        construction: false,
    });
    (p, line, arc)
}

fn fix_points(s: &mut Sketch) {
    let points: Vec<PointId> = s.points.keys().collect();
    for p in points {
        s.add_constraint(ConstraintOf::FixPoint(PointRef::Point(p)));
    }
}

fn fillet_op(s: &mut Sketch, corner: PointId, radius: f64) -> CurveId {
    let before: Vec<CurveId> = s.curves.keys().collect();
    SketchOp::Fillet {
        corner,
        radius,
        equal_to: None,
    }
    .apply(s)
    .unwrap();
    s.curves.keys().find(|k| !before.contains(k)).unwrap()
}

/// The fillet is `radius` wide and touches the line and the arc's circle from inside.
fn assert_fillet(s: &Sketch, f: CurveId, line: CurveId, arc: CurveId, radius: f64) {
    assert!(conflicts(s).is_empty());
    let (g, ga) = (s.arc_geom(f).unwrap(), s.arc_geom(arc).unwrap());
    assert!((g.radius - radius).abs() < 1e-6, "{}", g.radius);
    assert!(g.sweep > 0.5 && g.sweep < PI, "{}", g.sweep);
    assert!((g.center.distance(ga.center) - (ga.radius - radius)).abs() < 1e-6);
    let (a, b) = s.curve_ends(line).unwrap();
    let (pa, pb) = (s.pos(a), s.pos(b));
    assert!(((pb - pa).normalize().cross(g.center - pa).abs() - radius).abs() < 1e-6);
}

#[test]
fn fillet_on_a_mirrored_arc_and_line() {
    let mut s = Sketch::new();
    let (p, line, arc) = arc_and_line(&mut s);
    fix_points(&mut s);
    SketchOp::Mirror {
        axis: CurveRef::YAxis,
        curves: vec![line, arc],
    }
    .apply(&mut s)
    .unwrap();
    assert_eq!(analyze(&s).dof, 0);
    let twin = s.point_at(v(60.0, 7.0), 1e-9).unwrap();
    let [(_, far1), (_, far2)] = fillet_corner(&s, twin).unwrap();
    let ends = [twin, far1, far2].map(|k| (k, s.pos(k)));

    let f = fillet_op(&mut s, p, 1.0);
    assert_fillet(&s, f, line, arc, 1.0);
    // The corner stays as the virtual sharp and the copies stay its mirror image.
    assert!(s.pos(p).distance(v(-60.0, 7.0)) < 1e-9);
    for (k, at) in ends {
        assert!(s.pos(k).distance(at) < 1e-9);
    }
    assert_eq!(analyze(&s).dof, 0);
    assert!(
        !s.constraints
            .values()
            .any(|c| matches!(c, ConstraintOf::SymmetricCurves(..)))
    );

    // A new radius, then the copies' corner.
    let id = s.dimensions.keys().next().unwrap();
    SketchOp::SetDimensionValue { id, value: 2.0 }
        .apply(&mut s)
        .unwrap();
    assert_fillet(&s, f, line, arc, 2.0);
    let [(c1, _), (c2, _)] = fillet_corner(&s, twin).unwrap();
    let (line2, arc2) = if s.arc_geom(c1).is_some() {
        (c2, c1)
    } else {
        (c1, c2)
    };
    let f2 = fillet_op(&mut s, twin, 1.0);
    assert_fillet(&s, f2, line2, arc2, 1.0);
    assert_fillet(&s, f, line, arc, 2.0);
    assert_eq!(analyze(&s).dof, 0);
}

#[test]
fn fillet_on_a_fixed_arc() {
    let mut s = Sketch::new();
    let (p, line, arc) = arc_and_line(&mut s);
    s.add_constraint(ConstraintOf::FixCurve(CurveRef::Curve(arc)));
    s.add_constraint(ConstraintOf::FixCurve(CurveRef::Curve(line)));
    assert_eq!(analyze(&s).dof, 0);
    let f = fillet_op(&mut s, p, 1.0);
    assert_fillet(&s, f, line, arc, 1.0);
    let id = s.dimensions.keys().next().unwrap();
    SketchOp::SetDimensionValue { id, value: 2.0 }
        .apply(&mut s)
        .unwrap();
    assert_fillet(&s, f, line, arc, 2.0);
    // Still where they were, and fully defined.
    assert!(s.pos(p).distance(v(-60.0, 7.0)) < 1e-9);
    let ga = s.arc_geom(arc).unwrap();
    assert!(
        ga.center.distance(v(-50.0, -33.0)) < 1e-9 && (ga.radius.powi(2) - 1700.0).abs() < 1e-6
    );
    assert_eq!(analyze(&s).dof, 0);
}

#[test]
fn fillet_refuses_a_used_arc() {
    let mut s = Sketch::new();
    let r = 1700f64.sqrt();
    let shape = Projected::Arc {
        center: v(-50.0, -33.0),
        start: v(-50.0 + r * 0.6, -33.0 + r * 0.8),
        end: v(-60.0, 7.0),
    };
    let link = Link::Curve {
        feature: uuid::Uuid::nil(),
        piece: 0,
    };
    SketchOp::Use {
        items: vec![(shape, link)],
    }
    .apply(&mut s)
    .unwrap();
    let p = s.point_at(v(-60.0, 7.0), 1e-9).unwrap();
    let b = s.add_point(v(-57.0, -5.0));
    s.curves.insert(Curve {
        kind: CurveKind::Line { a: b, b: p },
        construction: false,
    });
    assert!(fillet_geometry(&s, p, 1.0).is_some());
    let before = s.clone();
    let op = SketchOp::Fillet {
        corner: p,
        radius: 1.0,
        equal_to: None,
    };
    assert!(op.apply(&mut s).unwrap_err().contains("used curve"));
    assert!(s == before);
}
