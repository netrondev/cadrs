//! What holds a point where it is, and letting go of it: the coincidences and alignments a snap
//! made while a shape was drawn, and the centre a circle shares with another shape. A size that
//! can't be typed because of one of them can be, once that one is let go ([`blocking`]).

use crate::constraint::Orient;
use crate::{
    ConstraintId, ConstraintOf, CurveId, CurveKind, CurveRef, Dimension, DimensionKind, PointId,
    PointRef, Sketch, SketchOp,
};

/// One thing that holds a point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    /// It lies on something, or level with it or straight above it.
    Constraint(ConstraintId),
    /// It is this round curve's centre and another shape's point too.
    Centre(CurveId),
}

/// What a point is held to, for words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeldTo {
    Origin,
    Axis,
    Curve,
    Point,
    /// Level with another point, or straight above it.
    InLine,
}

impl Hold {
    /// Whether it still holds something in `s`.
    pub fn alive(self, s: &Sketch) -> bool {
        match self {
            Hold::Constraint(k) => s.constraints.contains_key(k),
            Hold::Centre(c) => s.curves.contains_key(c),
        }
    }

    pub fn to(self, s: &Sketch) -> Option<HeldTo> {
        let Hold::Constraint(k) = self else {
            return Some(HeldTo::Point);
        };
        Some(match *s.constraints.get(k)? {
            ConstraintOf::Coincident(a, b) if a == PointRef::Origin || b == PointRef::Origin => {
                HeldTo::Origin
            }
            ConstraintOf::Coincident(..) => HeldTo::Point,
            ConstraintOf::PointOnCurve(_, CurveRef::Curve(_)) => HeldTo::Curve,
            ConstraintOf::PointOnCurve(..) => HeldTo::Axis,
            _ => HeldTo::InLine,
        })
    }

    /// The edit that lets go of it at `p`.
    pub fn release(self, p: PointId) -> SketchOp {
        match self {
            Hold::Constraint(k) => SketchOp::Delete {
                curves: vec![],
                points: vec![],
                dimensions: vec![],
                constraints: vec![k],
            },
            Hold::Centre(curve) => SketchOp::Detach { curve, point: p },
        }
    }
}

/// What holds `p`: not what a shape is made of (a rectangle's corners, a polygon's circle).
pub fn holds(s: &Sketch, p: PointId) -> Vec<Hold> {
    if s.references.points.contains(&p) {
        return Vec::new();
    }
    let at = PointRef::Point(p);
    let mut out: Vec<Hold> = s
        .constraints
        .iter()
        .filter(|(k, _)| !s.quiet.constraints.contains(k))
        .filter(|(_, c)| match **c {
            ConstraintOf::Coincident(a, b)
            | ConstraintOf::Horizontal(Orient::Points(a, b))
            | ConstraintOf::Vertical(Orient::Points(a, b)) => a == at || b == at,
            ConstraintOf::PointOnCurve(a, _) => a == at,
            _ => false,
        })
        .map(|(k, _)| Hold::Constraint(k))
        .collect();
    // A hole drawn on the middle of a plate has the plate's middle for its centre.
    let others = |c: CurveId| {
        s.curves_at(p).any(|o| o != c)
            || s.constraints
                .values()
                .any(|k| matches!(*k, ConstraintOf::Center(m, ..) if m == at))
    };
    out.extend(
        s.curves
            .iter()
            .filter(|(_, c)| matches!(c.kind, CurveKind::Circle { center, .. } if center == p))
            .map(|(k, _)| k)
            .filter(|c| others(*c))
            .map(Hold::Centre),
    );
    out
}

/// The points a dimension's size depends on: those it names, and its curves' own.
fn measured_points(s: &Sketch, kind: &DimensionKind) -> Vec<PointId> {
    let mut out = kind.points();
    for (c, _) in &s.curves {
        if kind.uses_curve(c) {
            out.extend(s.curve_points(c));
        }
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|p| seen.insert(*p));
    out
}

/// What alone keeps `d` from being set ([`crate::dimension::over_defines`]) at a point it
/// measures: with it let go, the size is free. `None` if it takes more than one, or if the size
/// follows from the shapes themselves.
pub fn blocking(s: &Sketch, d: &Dimension) -> Option<(PointId, Hold)> {
    measured_points(s, &d.kind)
        .into_iter()
        .flat_map(|p| holds(s, p).into_iter().map(move |h| (p, h)))
        .find(|(p, h)| {
            let mut trial = s.clone();
            let Some(kind) = let_go(&mut trial, *p, *h, d.kind) else {
                return false;
            };
            !crate::dimension::over_defines(&trial, &Dimension { kind, ..*d })
        })
}

/// Lets go of `h` at `p`; the dimension `kind`, of what now moves by itself.
fn let_go(s: &mut Sketch, p: PointId, h: Hold, kind: DimensionKind) -> Option<DimensionKind> {
    match h {
        Hold::Constraint(k) => {
            s.constraints.remove(k)?;
            Some(kind)
        }
        Hold::Centre(c) => {
            let own = s.detach(c, p)?;
            kind.map_ids(|q| Some(if q == p { own } else { q }), Some)
        }
    }
}

/// The edit that lets go of `h` at `p` and sets the dimension `id`, which only measured until
/// then, at the size it has.
pub fn release_for(
    s: &Sketch,
    id: crate::DimensionId,
    p: PointId,
    h: Hold,
) -> Option<(SketchOp, DimensionKind)> {
    let d = *s.dimensions.get(id)?;
    let value = crate::dimension::measured_value(s, &d)?;
    let kind = let_go(&mut s.clone(), p, h, d.kind)?;
    let ops = vec![
        SketchOp::Delete {
            curves: vec![],
            points: vec![],
            dimensions: vec![id],
            constraints: vec![],
        },
        h.release(p),
        SketchOp::SetDimension {
            dimension: Dimension {
                kind,
                value,
                driven: false,
                ..d
            },
            moves: vec![],
            radii: vec![],
        },
    ];
    Some((SketchOp::Batch(ops), kind))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Vec2;
    use crate::constraint::Constraint;

    /// A plate of 80 by 50 about its middle on the origin, and a hole at `hole`.
    fn plate(hole: Vec2) -> (Sketch, PointId, CurveId) {
        let mut s = Sketch::new();
        let (w, h) = (40.0, 25.0);
        SketchOp::AddCenterRectangle {
            center: Vec2::ZERO,
            corners: [
                Vec2::new(-w, -h),
                Vec2::new(w, -h),
                Vec2::new(w, h),
                Vec2::new(-w, h),
            ],
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        // (Drawn as the app draws it: its sides level and upright, 80 and 50 typed.)
        let sides: Vec<(CurveId, PointId, PointId)> = s
            .curves
            .keys()
            .filter_map(|c| s.curve_ends(c).map(|(a, b)| (c, a, b)))
            .collect();
        for (i, (c, a, b)) in sides.into_iter().enumerate() {
            let line = Orient::Line(CurveRef::Curve(c));
            let level = s.pos(a).y == s.pos(b).y;
            s.add_constraint(if level {
                ConstraintOf::Horizontal(line)
            } else {
                ConstraintOf::Vertical(line)
            });
            if i < 2 {
                let long = s.pos(a).distance(s.pos(b));
                s.dimensions
                    .insert(Dimension::new(DimensionKind::Aligned { a, b }, long, 5.0));
            }
        }
        let middle = s.point_at(Vec2::ZERO, 1e-9).unwrap();
        s.add_constraint(Constraint::Coincident(
            PointRef::Point(middle),
            PointRef::Origin,
        ));
        SketchOp::AddCircle {
            center: hole,
            radius: 5.0,
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        let at = s.point_at(hole, 1e-9).unwrap();
        let bottom = s
            .curves
            .keys()
            .find(|c| {
                s.curve_ends(*c)
                    .is_some_and(|(a, b)| s.pos(a).y == -h && s.pos(b).y == -h)
            })
            .unwrap();
        (s, at, bottom)
    }

    fn to_bottom(p: PointId, line: CurveId) -> Dimension {
        Dimension::new(
            DimensionKind::PointLine {
                p: PointRef::Point(p),
                line: CurveRef::Curve(line),
            },
            15.0,
            5.0,
        )
    }

    /// Sets the released dimension to 15 and says where the hole's centre then is.
    fn height_at_15(s: &mut Sketch, p: PointId, bottom: CurveId, h: Hold) -> Vec2 {
        let d = Dimension {
            driven: true,
            ..to_bottom(p, bottom)
        };
        let id = s.dimensions.insert(d);
        let (op, kind) = release_for(s, id, p, h).unwrap();
        op.apply(s).unwrap();
        let (id, d) = s.dimensions.iter().find(|(_, x)| x.kind == kind).unwrap();
        assert!(!d.driven && (d.value - 25.0).abs() < 1e-6, "{d:?}");
        SketchOp::SetDimensionValue { id, value: 15.0 }
            .apply(s)
            .unwrap();
        let circle = s
            .curves
            .values()
            .find_map(|c| match c.kind {
                CurveKind::Circle { center, .. } => Some(center),
                _ => None,
            })
            .unwrap();
        let middle = s
            .constraints
            .values()
            .find_map(|c| match *c {
                ConstraintOf::Center(PointRef::Point(m), ..) => Some(s.pos(m)),
                _ => None,
            })
            .unwrap();
        assert!(middle.length() < 1e-6, "the plate stays: {middle:?}");
        s.pos(circle)
    }

    /// A hole whose centre a snap put on the plate's axis: that is what keeps its height from
    /// being set, and with it let go the height is what is typed.
    #[test]
    fn a_hole_on_the_axis_is_let_go_for_its_height() {
        let (mut s, hole, bottom) = plate(Vec2::new(-25.0, 0.0));
        s.add_constraint(Constraint::PointOnCurve(
            PointRef::Point(hole),
            CurveRef::XAxis,
        ));
        let d = to_bottom(hole, bottom);
        assert!(crate::dimension::over_defines(&s, &d));
        let (p, h) = blocking(&s, &d).unwrap();
        assert_eq!((p, h.to(&s)), (hole, Some(HeldTo::Axis)));
        let at = height_at_15(&mut s, p, bottom, h);
        assert!((at.y + 10.0).abs() < 1e-6, "{at:?}");
    }

    /// A hole drawn on the plate's middle shares that point: the hole goes, the plate stays.
    #[test]
    fn a_hole_on_the_middle_is_let_go_and_the_plate_stays() {
        let (mut s, hole, bottom) = plate(Vec2::ZERO);
        let d = to_bottom(hole, bottom);
        assert!(crate::dimension::over_defines(&s, &d));
        let (p, h) = blocking(&s, &d).unwrap();
        assert!(matches!(h, Hold::Centre(_)), "{h:?}");
        let at = height_at_15(&mut s, p, bottom, h);
        assert!((at.y + 10.0).abs() < 1e-6, "{at:?}");
    }

    /// A size that follows from other sizes is held by no snap.
    #[test]
    fn a_size_that_follows_from_the_shape_is_not_offered() {
        let (s, ..) = plate(Vec2::new(-25.0, 3.0));
        let top = s
            .curves
            .keys()
            .find(|c| {
                s.curve_ends(*c)
                    .is_some_and(|(a, b)| s.pos(a).y == 25.0 && s.pos(b).y == 25.0)
            })
            .unwrap();
        let (a, b) = s.curve_ends(top).unwrap();
        let d = Dimension::new(DimensionKind::Aligned { a, b }, 80.0, 5.0);
        assert!(crate::dimension::over_defines(&s, &d));
        assert_eq!(blocking(&s, &d), None);
    }
}
