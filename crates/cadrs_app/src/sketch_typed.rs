//! Typing a shape's size while it is drawn: after the first click, the shape's next value (a
//! rectangle's width, a circle's diameter, a line's length) shows in a box by the rubber band.
//!
//! - **Typing** a number starts editing the box (it opened without focus, so the tools' keys
//!   keep working until then).
//! - **Enter** or **Tab** takes the value: the shape keeps it while the mouse moves (the cursor
//!   is held where the shape has that size, on the side the mouse is), and the box moves on to
//!   the next value (the rectangle's height), focused, so Enter or Tab there takes the value it
//!   shows. Taking the last value places the shape, as a click there would.
//! - What is **being typed** holds the shape too, as soon as it is a size it can have: the shape
//!   shows it, and a click, or going on to something else ([`end_shape`]), keeps it. A size the
//!   shape can't have is told, not dropped.
//! - A **click** places the shape with the values typed so far and the mouse for the rest.
//! - **Esc** in a box forgets the values typed for the shape; the mouse sets them again.
//!
//! Values typed become the shape's driving dimensions (the same edit the quick-dimension boxes
//! made: [`crate::sketch_tools::quick_dim_op`]), in the undo step that adds the shape. A shape
//! placed by clicks alone gets none, and no boxes open after it.
//!
//! The values, per tool and stage ([`fields`]): Line: length (a tangent arc in the chain: its
//! radius); Corner and center-point rectangle: width, height (a square, with Alt: its side);
//! Aligned rectangle: the first side's length, then the width; Midpoint line: length; Circle:
//! diameter; 3-point arc: the radius, once its ends are placed; Tangent arc: radius;
//! Center-point arc: radius; 3-point circle: the diameter, once two points are placed; Ellipse:
//! the major axis, then the minor one (whole axes, as its dimensions give them); Polygon: the
//! diameter of its circle, then the number of sides. Splines, Bézier curves and text take none.

use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use cadrs_sketch::geom::{arc_through, tangent_arc};
use cadrs_ui::i18n::tr;
use cadrs_ui::{QuickDim, QuickDimBox, QuickDimCancel, QuickDimCommit, Theme};

use crate::sketch_tools::{
    DrawState, QuickDimFlow, QuickDimTarget, SVec2, SketchArea, SketchDraw, SketchScreen,
    ellipse_minor, rect_corners,
};
use crate::viewport::{ViewportArea, ViewportRect};

/// What a typed value sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    Length,
    Width,
    Height,
    Diameter,
    Radius,
    MajorAxis,
    MinorAxis,
    /// A polygon's side count.
    Sides,
}

/// The values typed for the shape being drawn.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Typed {
    /// One per value of the stages already placed (an aligned rectangle's first side): `None`
    /// where a click set it.
    done: Vec<Option<f64>>,
    /// The values typed in the stage being drawn, in [`fields`] order.
    pub current: Vec<f64>,
    /// What stands in the box of the next one, typed but not taken yet: the value, or why it
    /// can't be one.
    pub draft: Option<Result<f64, &'static str>>,
    /// What was typed for the stage's values from the open box's on, by [`fields`] index, when
    /// an earlier one was gone back to ([`go_back`]): each is in its box again when that opens.
    kept: Vec<Option<f64>>,
    /// Counts the stages and shapes, so a box belongs to one ([`TypedBox`]).
    generation: u32,
}

impl Typed {
    /// Nothing typed for this shape yet: its box opens without focus.
    pub fn is_empty(&self) -> bool {
        self.current.is_empty() && self.done.iter().all(Option::is_none)
    }

    /// The values that hold the stage being drawn: those taken, and the one being typed.
    pub fn held(&self) -> Vec<f64> {
        let draft = self.draft.and_then(Result::ok);
        let mut held: Vec<f64> = self.current.iter().copied().chain(draft).collect();
        // (What comes after one still to be typed has nothing to stand on.)
        if draft.is_some() {
            let after = self.kept.iter().skip(held.len()).map_while(|v| *v);
            held.extend(after);
        }
        held
    }

    /// Something was typed for this shape, taken or not.
    pub fn any(&self) -> bool {
        !self.is_empty() || self.draft.is_some()
    }

    /// The stage being drawn, with `fields` values, was placed.
    pub fn finish_stage(&mut self, fields: usize) {
        let held = self.held();
        for i in 0..fields {
            self.done.push(held.get(i).copied());
        }
        self.current.clear();
        self.kept.clear();
        self.draft = None;
        self.generation = self.generation.wrapping_add(1);
    }

    /// The shape was placed: every value, in order (the last stage's has `fields`).
    pub fn take(&mut self, fields: usize) -> Vec<Option<f64>> {
        self.finish_stage(fields);
        std::mem::take(&mut self.done)
    }

    /// Forgets the values.
    pub fn clear(&mut self) {
        let generation = self.generation.wrapping_add(1);
        *self = Typed {
            generation,
            ..Typed::default()
        };
    }
}

/// The values the stage being drawn takes, in the order they are typed.
pub fn fields(state: DrawState, square: bool) -> &'static [Measure] {
    use Measure::*;
    match state {
        DrawState::Line { tangent: false, .. } => &[Length],
        DrawState::Line {
            tangent: true,
            prev: Some(_),
            ..
        } => &[Radius],
        DrawState::Rect { .. } if square => &[Width],
        DrawState::Rect { .. } => &[Width, Height],
        DrawState::Circle { .. } => &[Diameter],
        DrawState::Arc { end: Some(_), .. } => &[Radius],
        DrawState::TangentArc { .. } => &[Radius],
        DrawState::CenterArc { start: None, .. } => &[Radius],
        DrawState::MidLine { .. } | DrawState::Slot { .. } => &[Length],
        DrawState::AlignedRect { p1: None, .. } => &[Length],
        DrawState::AlignedRect { p1: Some(_), .. } => &[Width],
        DrawState::Ellipse { major: None, .. } => &[MajorAxis],
        DrawState::Ellipse { major: Some(_), .. } => &[MinorAxis],
        DrawState::Polygon { size: None, .. } => &[Diameter],
        DrawState::Polygon { size: Some(_), .. } => &[Sides],
        DrawState::Circle3 { p2: Some(_), .. } => &[Diameter],
        _ => &[],
    }
}

/// Which stage of which tool is being drawn (a box is for one).
fn stage(state: DrawState) -> u8 {
    match state {
        DrawState::Line { tangent: false, .. } => 1,
        DrawState::Line { tangent: true, .. } => 2,
        DrawState::Rect { .. } => 3,
        DrawState::Circle { .. } => 4,
        DrawState::Arc { .. } => 5,
        DrawState::TangentArc { .. } => 6,
        DrawState::CenterArc { .. } => 7,
        DrawState::MidLine { .. } => 8,
        DrawState::AlignedRect { p1: None, .. } => 9,
        DrawState::AlignedRect { .. } => 10,
        DrawState::Ellipse { major: None, .. } => 11,
        DrawState::Ellipse { .. } => 12,
        DrawState::Polygon { size: None, .. } => 13,
        DrawState::Polygon { .. } => 14,
        DrawState::Circle3 { .. } => 15,
        DrawState::Slot { .. } => 16,
        _ => 0,
    }
}

/// The unit vector from `from` towards `to` (+X when they meet).
fn toward(from: SVec2, to: SVec2) -> SVec2 {
    let d = to - from;
    if d.length() < 1e-12 {
        SVec2::new(1.0, 0.0)
    } else {
        d.normalize()
    }
}

/// -1 for a negative number, else 1.
fn sign(v: f64) -> f64 {
    if v < 0.0 { -1.0 } else { 1.0 }
}

/// The end of a tangent arc of radius `r` leaving `start` along `dir`, nearest the cursor.
fn tangent_end(start: SVec2, dir: SVec2, r: f64, cursor: SVec2) -> SVec2 {
    let n = dir.normalize().perp();
    let center = start + n * (r * sign((cursor - start).dot(n)));
    center + toward(center, cursor) * r
}

/// The point that bulges a 3-point arc from `start` to `end` to radius `r`, on the cursor's
/// side (the long way round when the cursor is farther from the chord than `r`). None when the
/// ends are farther apart than the diameter.
fn arc_bulge(start: SVec2, end: SVec2, r: f64, cursor: SVec2) -> Option<SVec2> {
    let half = start.distance(end) / 2.0;
    if r < half * (1.0 - 1e-9) {
        return None;
    }
    let h = (r * r - half * half).max(0.0).sqrt();
    let n = toward(start, end).perp();
    let m = (start + end) * 0.5;
    let off = (cursor - m).dot(n);
    let bulge = if off.abs() > r { r + h } else { r - h };
    Some(m + n * (bulge * sign(off)))
}

/// Where the cursor is held for the values typed so far (`vals`, in [`fields`] order): where
/// the shape has those sizes, on the side the cursor is. None while nothing typed holds it.
pub fn typed_point(state: DrawState, cursor: SVec2, vals: &[f64], square: bool) -> Option<SVec2> {
    let v = |i: usize| vals.get(i).copied();
    let along = |from: SVec2, len: f64| from + toward(from, cursor) * len;
    match state {
        DrawState::Line {
            start,
            tangent: false,
            ..
        } => v(0).map(|l| along(start, l)),
        DrawState::Line {
            start,
            tangent: true,
            prev: Some(dir),
            ..
        } => v(0).map(|r| tangent_end(start, dir, r, cursor)),
        DrawState::TangentArc { start, dir, .. } => {
            v(0).map(|r| tangent_end(start, dir, r, cursor))
        }
        DrawState::Rect { first, centered } => {
            if vals.is_empty() {
                return None;
            }
            let d = cursor - first;
            let k = if centered { 0.5 } else { 1.0 };
            let w = v(0);
            let h = if square { w } else { v(1) };
            Some(SVec2::new(
                w.map_or(cursor.x, |w| first.x + sign(d.x) * w * k),
                h.map_or(cursor.y, |h| first.y + sign(d.y) * h * k),
            ))
        }
        DrawState::Circle { center } => v(0).map(|d| along(center, d / 2.0)),
        DrawState::Arc {
            start,
            end: Some(end),
        } => v(0).and_then(|r| arc_bulge(start, end, r, cursor)),
        DrawState::CenterArc {
            center,
            start: None,
            ..
        } => v(0).map(|r| along(center, r)),
        DrawState::MidLine { mid } => v(0).map(|l| along(mid, l / 2.0)),
        DrawState::Slot { start } => v(0).map(|l| along(start, l)),
        DrawState::AlignedRect { p0, p1: None } => v(0).map(|l| along(p0, l)),
        DrawState::AlignedRect { p0, p1: Some(p1) } => v(0).map(|w| {
            let n = toward(p0, p1).perp();
            p1 + n * (w * sign((cursor - p0).dot(n)))
        }),
        DrawState::Ellipse {
            center,
            major: None,
            ..
        } => v(0).map(|a| along(center, a / 2.0)),
        DrawState::Ellipse {
            center,
            major: Some(major),
            ..
        } => v(0).map(|a| {
            let u = toward(center, major);
            center + u.perp() * (a / 2.0 * sign(u.cross(cursor - center)))
        }),
        DrawState::Polygon {
            center, size: None, ..
        } => v(0).map(|d| along(center, d / 2.0)),
        DrawState::Circle3 { p1, p2: Some(p2) } => v(0).and_then(|d| {
            // The circle through both points with that diameter whose center is on the
            // cursor's side: its point farthest out that way.
            let (r, half) = (d / 2.0, p1.distance(p2) / 2.0);
            if r < half * (1.0 - 1e-9) {
                return None;
            }
            let h = (r * r - half * half).max(0.0).sqrt();
            let n = toward(p1, p2).perp();
            let m = (p1 + p2) * 0.5;
            Some(m + n * ((h + r) * sign((cursor - m).dot(n))))
        }),
        _ => None,
    }
}

/// What `measure` is with the cursor at `cursor`: the value its box shows until typed in.
pub fn live_value(state: DrawState, cursor: SVec2, measure: Measure) -> Option<f64> {
    Some(match (state, measure) {
        (
            DrawState::Line {
                start,
                tangent: false,
                ..
            },
            _,
        ) => start.distance(cursor),
        (
            DrawState::Line {
                start,
                tangent: true,
                prev: Some(dir),
                ..
            }
            | DrawState::TangentArc { start, dir, .. },
            _,
        ) => tangent_arc(start, dir, cursor)?.radius,
        (DrawState::Rect { first, centered }, Measure::Width | Measure::Height) => {
            let c = rect_corners(first, cursor, centered);
            let size = c[2] - c[0];
            if measure == Measure::Width {
                size.x.abs()
            } else {
                size.y.abs()
            }
        }
        (DrawState::Circle { center }, _) => 2.0 * center.distance(cursor),
        (
            DrawState::Arc {
                start,
                end: Some(end),
            },
            _,
        ) => arc_through(start, end, cursor)?.radius,
        (DrawState::CenterArc { center, .. }, _) => center.distance(cursor),
        (DrawState::MidLine { mid }, _) => 2.0 * mid.distance(cursor),
        (DrawState::Slot { start }, _) => start.distance(cursor),
        (DrawState::AlignedRect { p0, p1: None }, _) => p0.distance(cursor),
        (DrawState::AlignedRect { p0, p1: Some(p1) }, _) => {
            (cursor - p0).dot(toward(p0, p1).perp()).abs()
        }
        (
            DrawState::Ellipse {
                center,
                major: None,
                ..
            },
            _,
        ) => 2.0 * center.distance(cursor),
        (
            DrawState::Ellipse {
                center,
                major: Some(major),
                ..
            },
            _,
        ) => 2.0 * ellipse_minor(center, major, cursor),
        (
            DrawState::Polygon {
                size: Some(_),
                sides,
                ..
            },
            _,
        ) => sides as f64,
        (DrawState::Polygon { center, .. }, _) => 2.0 * center.distance(cursor),
        (DrawState::Circle3 { p1, p2: Some(p2) }, _) => 2.0 * arc_through(p1, p2, cursor)?.radius,
        _ => return None,
    })
}

/// Where a value's box goes (sketch mm): by the side, radius or diameter it sets.
fn anchor(state: DrawState, cursor: SVec2, measure: Measure) -> SVec2 {
    let mid = |a: SVec2| (a + cursor) * 0.5;
    match state {
        DrawState::Rect { first, centered } => {
            let c = rect_corners(first, cursor, centered);
            if measure == Measure::Height {
                (c[1] + c[2]) * 0.5
            } else {
                (c[0] + c[1]) * 0.5
            }
        }
        DrawState::Line { start, .. } | DrawState::Slot { start } => mid(start),
        DrawState::Circle { center }
        | DrawState::CenterArc { center, .. }
        | DrawState::Ellipse { center, .. }
        | DrawState::Polygon {
            center, size: None, ..
        } => mid(center),
        DrawState::MidLine { mid: m } => mid(m),
        DrawState::AlignedRect { p0, p1: None } => mid(p0),
        DrawState::AlignedRect { p1: Some(p1), .. } => mid(p1),
        _ => cursor,
    }
}

/// The value a box shows: a length in the workspace units, or a count.
fn value_text(measure: Measure, v: f64, units: &cadrs_sketch::units::Units) -> String {
    if measure == Measure::Sides {
        format!("{}", v.round() as i64)
    } else {
        // (A hand's point is no finer than what a dimension shows: "20", not "19.99999".)
        if cadrs_sketch::hit::coarse_pointer() {
            units.value(v, cadrs_sketch::units::Quantity::Length)
        } else {
            units.live(v)
        }
    }
}

/// The quick dimensions the values typed for a shape set, once it is placed: `targets` in the
/// order of its values (`typed`, from [`Typed::take`]), each added to the shape's undo step.
pub(crate) fn apply_typed(
    world: &mut World,
    targets: Vec<QuickDimTarget>,
    typed: Vec<Option<f64>>,
) {
    let onto = world
        .get_resource::<crate::ActiveDocument>()
        .and_then(|d| d.history.last_step());
    for (t, v) in targets.into_iter().zip(typed) {
        let Some(v) = v else {
            continue;
        };
        if crate::sketch_tools::apply_quick_dim(world, t, v)
            && let Some(onto) = onto
            && let Some(mut doc) = world.get_resource_mut::<crate::ActiveDocument>()
        {
            doc.join_last(onto);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The box

/// The box of the value being drawn.
#[derive(Resource, Debug, Default)]
pub struct TypedBox {
    pub open: Option<OpenTyped>,
}

#[derive(Debug, Clone, Copy)]
pub struct OpenTyped {
    pub entity: Entity,
    /// The shape's generation, its stage and which of the stage's values.
    key: (u32, u8, usize),
    measure: Measure,
    /// It opened without focus (nothing typed for the shape yet): a typed digit starts it.
    pub passive: bool,
}

impl OpenTyped {
    /// What it sets.
    pub fn measure(&self) -> Measure {
        self.measure
    }

    /// Which of its stage's values it is.
    pub fn field(&self) -> usize {
        self.key.2
    }
}

/// Where the live label of the value being typed would be (screen px; `sketch_draw` leaves
/// the label out and puts it here): the box goes there.
#[derive(Resource, Debug, Default)]
pub struct TypedLabelAt(pub Option<Vec2>);

/// Marks a typed value's box.
#[derive(Component)]
struct TypedDimBox;

/// Opens, updates, moves and closes the box of the value being drawn.
pub(crate) fn sync_typed_box(world: &mut World) {
    let (state, square, cursor) = {
        let draw = world.resource::<SketchDraw>();
        (draw.state, draw.square, draw.cursor)
    };
    if !state.is_drawing() && world.resource::<SketchDraw>().typed.any() {
        world.resource_mut::<SketchDraw>().typed.clear();
    }
    let draw = world.resource::<SketchDraw>();
    let fs = fields(state, square);
    let idx = draw.typed.current.len();
    let passive = draw.typed.is_empty();
    let key = (draw.typed.generation, stage(state), idx);
    let map = world.resource::<SketchScreen>().active;
    let want = match (cursor, map) {
        (Some(c), Some(m)) if idx < fs.len() => Some((c, m, fs[idx])),
        _ => None,
    };
    let open = world.resource::<TypedBox>().open;
    if let Some(o) = open
        && want.is_none_or(|_| o.key != key)
    {
        close(world, o.entity);
    }
    let Some((cursor, map, measure)) = want else {
        return;
    };
    let units = world.resource::<crate::WorkspaceUnits>().0;
    let shown = live_value(state, cursor, measure).map(|v| value_text(measure, v, &units));
    let entity = match world.resource::<TypedBox>().open {
        Some(o) => {
            if let Some(text) = &shown {
                cadrs_ui::quick_dim_set_rest_value(world, o.entity, text);
            }
            o.entity
        }
        None => {
            let theme = world.resource::<Theme>().clone();
            let mut q = world.query_filtered::<Entity, With<ViewportArea>>();
            let viewport = q.iter(world).next();
            let Some(area) = world
                .resource::<SketchArea>()
                .host(viewport, world.resource::<ViewportRect>())
                .0
            else {
                return;
            };
            let unit = if measure == Measure::Sides {
                String::new()
            } else {
                units.length.symbol().to_string()
            };
            let entity = world
                .spawn((
                    TypedDimBox,
                    QuickDim::new("typed-dim", shown.unwrap_or_default())
                        .unit(unit)
                        .passive(passive)
                        .tab_commits(true)
                        .build(&theme),
                    Visibility::Hidden,
                    ZIndex(5),
                ))
                .insert(ChildOf(area))
                .id();
            world.resource_mut::<TypedBox>().open = Some(OpenTyped {
                entity,
                key,
                measure,
                passive,
            });
            // (Typed before, and gone back to: as it was, all selected for another.)
            let mut typed = world.resource_mut::<SketchDraw>();
            let kept = typed.typed.kept.get_mut(idx).and_then(Option::take);
            if let Some(v) = kept {
                typed.typed.draft = Some(Ok(v));
                cadrs_ui::quick_dim_start_typing(world, entity, &value_text(measure, v, &units));
                cadrs_ui::quick_dim_start_editing(world, entity);
            }
            entity
        }
    };
    // In place of its live label; else beside what it measures, a little above it.
    let center = world
        .resource::<TypedLabelAt>()
        .0
        .unwrap_or_else(|| map.to_screen(anchor(state, cursor, measure)) + Vec2::new(0.0, -22.0));
    let rect = world
        .resource::<SketchArea>()
        .rect(world.resource::<ViewportRect>());
    let Some(computed) = world.get::<ComputedNode>(entity) else {
        return;
    };
    let size = computed.size() * computed.inverse_scale_factor();
    if size.x <= 0.0 {
        return;
    }
    let local = center - rect.0.min - size / 2.0;
    let (left, top) = (Val::Px(local.x.round()), Val::Px(local.y.round()));
    if let Some(mut node) = world.get_mut::<Node>(entity)
        && (node.left != left || node.top != top)
    {
        node.left = left;
        node.top = top;
    }
    if let Some(mut vis) = world.get_mut::<Visibility>(entity) {
        vis.set_if_neq(Visibility::Inherited);
    }
}

/// Despawns the box, giving up the keyboard's focus if it had it.
fn close(world: &mut World, entity: Entity) {
    world.resource_mut::<TypedBox>().open = None;
    let focused = world.resource::<InputFocus>().get();
    let inside = focused.is_some_and(|f| {
        f == entity
            || world
                .get::<ChildOf>(f)
                .is_some_and(|c| c.parent() == entity)
    });
    if inside {
        world.resource_mut::<InputFocus>().clear();
    }
    if let Ok(e) = world.get_entity_mut(entity) {
        e.despawn();
    }
}

/// The box this event came from, if it is the typed value's.
fn typed_box_of(world: &World, field: Entity) -> Option<OpenTyped> {
    let parent = world.get::<ChildOf>(field)?.parent();
    world.get::<TypedDimBox>(parent)?;
    world
        .resource::<TypedBox>()
        .open
        .filter(|o| o.entity == parent)
}

fn consume_keys(world: &mut World) {
    let frame = world.resource::<bevy::diagnostic::FrameCount>().0;
    world.resource_mut::<QuickDimFlow>().consumed_frame = Some(frame);
}

/// The value `text` gives the open box, or why it can't be one.
fn read(world: &World, open: &OpenTyped, text: &str) -> Result<f64, &'static str> {
    let units = world.resource::<crate::WorkspaceUnits>().0;
    if open.measure == Measure::Sides {
        let sides = cadrs_sketch::entity::MIN_SIDES..=cadrs_sketch::entity::MAX_SIDES;
        return text
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|n| sides.contains(n))
            .map(f64::from)
            .ok_or("sketch-typed-sides");
    }
    let value = units
        .parse_length(text)
        .ok_or("sketch-typed-not-a-number")?;
    if value <= 0.0 {
        return Err("sketch-typed-not-a-size");
    }
    // (A 3-point arc's radius must reach across its ends.)
    let d = world.resource::<SketchDraw>();
    let vals: Vec<f64> = d.typed.current.iter().copied().chain([value]).collect();
    if d.cursor
        .is_some_and(|c| typed_point(d.state, c, &vals, d.square).is_none())
    {
        return Err("sketch-typed-no-reach");
    }
    Ok(value)
}

/// What stands typed in the open box holds the shape as it will when it is taken.
pub(crate) fn read_draft(world: &mut World) {
    let draft = world.resource::<TypedBox>().open.and_then(|open| {
        let text = cadrs_ui::quick_dim_typed_text(world, open.entity)?;
        // (All of it erased, to type another.)
        (!text.trim().is_empty()).then(|| read(world, &open, &text))
    });
    if world.resource::<SketchDraw>().typed.draft != draft {
        world.resource_mut::<SketchDraw>().typed.draft = draft;
    }
}

/// Takes `value` for the open box, which closes, and if `all` what was typed for those after it
/// before it was gone back to. True when the stage has all of its values.
fn take(world: &mut World, open: &OpenTyped, value: f64, all: bool) -> bool {
    close(world, open.entity);
    let mut draw = world.resource_mut::<SketchDraw>();
    draw.typed.draft = None;
    draw.typed.current.push(value);
    if all {
        let typed = &mut draw.typed;
        let from = typed.current.len();
        typed
            .current
            .extend(typed.kept.iter().skip(from).map_while(|v| *v));
    }
    if let (DrawState::Polygon { sides, .. }, Measure::Sides) = (&mut draw.state, open.measure) {
        *sides = value as u32;
    }
    draw.typed.current.len() >= fields(draw.state, draw.square).len()
}

/// Enter or Tab: takes the value, and places the shape when it was the last.
pub(crate) fn on_typed_commit(ev: On<QuickDimCommit>, mut commands: Commands) {
    let (field, text, done) = (ev.entity, ev.value.clone(), !ev.tab);
    commands.queue(move |world: &mut World| {
        let Some(open) = typed_box_of(world, field) else {
            return;
        };
        // (What was typed stays in the box, and holds the line once it goes somewhere.)
        if unaimed(world) {
            crate::refusal::note(world, tr("sketch-typed-aim"));
            return;
        }
        match read(world, &open, &text) {
            Ok(value) => {
                consume_keys(world);
                if take(world, &open, value, done) {
                    crate::sketch_tools::place_typed(world);
                }
            }
            // Not a value the shape can take: the box stays open.
            Err(why) => crate::refusal::refuse(world, tr(why)),
        }
    });
}

/// The next line of a chain has no direction yet ([`SketchDraw::unaimed`]).
fn unaimed(world: &World) -> bool {
    let d = world.resource::<SketchDraw>();
    d.unaimed && matches!(d.state, DrawState::Line { .. })
}

/// What became of the shape being drawn when the user went on to something else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ended {
    /// Nothing typed or placed was at stake.
    Nothing,
    /// It is in the sketch, as typed.
    Placed,
    /// It can't be as it stands; the user has been told why.
    Refused,
}

/// The user goes on to something else while a shape is drawn (another tool, Extrude, the
/// sketch's end). Sizes typed for it are never dropped: the shape is placed as it shows, or it
/// is said what is wrong with them. A spline keeps the points placed. A shape nothing was typed
/// for is only following the pointer, and goes.
pub(crate) fn end_shape(world: &mut World) -> Ended {
    if !world.contains_resource::<SketchDraw>() || !world.contains_resource::<TypedBox>() {
        return Ended::Nothing;
    }
    read_draft(world);
    let (state, typed, hand) = {
        let d = world.resource::<SketchDraw>();
        (d.state, d.typed.clone(), d.hand)
    };
    // (A hand's polygon is all there once its size is: the sides shown stay what they are.)
    let whole = hand && matches!(state, DrawState::Polygon { size: Some(_), .. });
    if matches!(state, DrawState::Spline { .. } | DrawState::Bezier { .. }) {
        crate::sketch_tools::finish_spline_world(world);
        return Ended::Placed;
    }
    if !state.is_drawing() || !(typed.any() || whole) {
        return Ended::Nothing;
    }
    if unaimed(world) {
        crate::refusal::refuse(world, tr("sketch-typed-aim"));
        return Ended::Refused;
    }
    match (world.resource::<TypedBox>().open, typed.draft) {
        (_, Some(Err(why))) => {
            crate::refusal::refuse(world, tr(why));
            return Ended::Refused;
        }
        (Some(open), Some(Ok(value))) => {
            take(world, &open, value, true);
        }
        (Some(open), None) => close(world, open.entity),
        (None, _) => {}
    }
    // (A shape has at most two stages that take values: an ellipse's axes.)
    for _ in 0..2 {
        crate::sketch_tools::place_typed(world);
        let d = world.resource::<SketchDraw>();
        // (After a line the chain goes on, with nothing typed for its next one.)
        if !d.state.is_drawing() || !d.typed.any() {
            return Ended::Placed;
        }
    }
    crate::refusal::refuse(world, tr("sketch-typed-unfinished"));
    Ended::Refused
}

/// Goes back to the stage's first value, to change it; what was typed for the others waits.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub(crate) fn go_back(world: &mut World) {
    let Some(open) = world.resource::<TypedBox>().open.filter(|o| o.field() > 0) else {
        return;
    };
    read_draft(world);
    close(world, open.entity);
    let mut draw = world.resource_mut::<SketchDraw>();
    let typed = &mut draw.typed;
    let mut kept: Vec<Option<f64>> = typed.current.drain(..).map(Some).collect();
    kept.push(typed.draft.take().and_then(Result::ok));
    typed.kept = kept;
}

/// Empties the open box: it shows the pointer's size again. The values taken before it stay.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub(crate) fn clear_box(world: &mut World) {
    if let Some(open) = world.resource::<TypedBox>().open {
        close(world, open.entity);
        world.resource_mut::<SketchDraw>().typed.draft = None;
    }
}

/// Esc: forgets the values typed for the shape (the mouse sets them again).
pub(crate) fn on_typed_cancel(ev: On<QuickDimCancel>, mut commands: Commands) {
    let field = ev.entity;
    commands.queue(move |world: &mut World| {
        let Some(open) = typed_box_of(world, field) else {
            return;
        };
        consume_keys(world);
        close(world, open.entity);
        world.resource_mut::<SketchDraw>().typed.clear();
    });
}

/// The box is the one at rest waiting for a first digit.
pub fn passive_box(typed: &TypedBox, q: &Query<&QuickDimBox>) -> Option<Entity> {
    typed
        .open
        .filter(|o| o.passive)
        .map(|o| o.entity)
        .filter(|e| q.get(*e).is_ok_and(|b| !b.editing))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close_to(a: SVec2, b: SVec2) -> bool {
        a.distance(b) < 1e-9
    }

    /// A rectangle's width is held on the cursor's side; its height follows the cursor until
    /// typed too.
    #[test]
    fn rectangle_width_then_height() {
        let state = DrawState::Rect {
            first: SVec2::new(10.0, 10.0),
            centered: false,
        };
        assert_eq!(fields(state, false), &[Measure::Width, Measure::Height]);
        let cursor = SVec2::new(-3.0, 25.0);
        let p = typed_point(state, cursor, &[40.0], false).unwrap();
        assert!(close_to(p, SVec2::new(-30.0, 25.0)));
        let p = typed_point(state, cursor, &[40.0, 20.0], false).unwrap();
        assert!(close_to(p, SVec2::new(-30.0, 30.0)));
        assert!((live_value(state, p, Measure::Width).unwrap() - 40.0).abs() < 1e-9);
        assert!((live_value(state, p, Measure::Height).unwrap() - 20.0).abs() < 1e-9);
        // A square takes one value, its side.
        assert_eq!(fields(state, true), &[Measure::Width]);
        let p = typed_point(state, cursor, &[40.0], true).unwrap();
        assert!(close_to(p, SVec2::new(-30.0, 50.0)));
        // Centered: the value is the whole width, about the center.
        let centered = DrawState::Rect {
            first: SVec2::ZERO,
            centered: true,
        };
        let p = typed_point(centered, SVec2::new(1.0, 1.0), &[40.0, 10.0], false).unwrap();
        assert!(close_to(p, SVec2::new(20.0, 5.0)));
    }

    /// Lengths, radii and diameters are taken along the cursor's direction.
    #[test]
    fn values_along_the_cursor() {
        let cursor = SVec2::new(3.0, 4.0);
        let line = DrawState::Line {
            start: SVec2::ZERO,
            prev: None,
            from: None,
            tangent: false,
        };
        assert!(close_to(
            typed_point(line, cursor, &[10.0], false).unwrap(),
            SVec2::new(6.0, 8.0)
        ));
        let circle = DrawState::Circle {
            center: SVec2::ZERO,
        };
        let p = typed_point(circle, cursor, &[10.0], false).unwrap();
        assert!((live_value(circle, p, Measure::Diameter).unwrap() - 10.0).abs() < 1e-9);
        let mid = DrawState::MidLine { mid: SVec2::ZERO };
        let p = typed_point(mid, cursor, &[10.0], false).unwrap();
        assert!((live_value(mid, p, Measure::Length).unwrap() - 10.0).abs() < 1e-9);
        // Nothing typed holds nothing.
        assert!(typed_point(line, cursor, &[], false).is_none());
    }

    /// The second stages: an aligned rectangle's width square to its first side, an ellipse's
    /// minor radius, a 3-point arc's radius (refused when its ends are farther apart than the
    /// diameter).
    #[test]
    fn second_stages() {
        let aligned = DrawState::AlignedRect {
            p0: SVec2::ZERO,
            p1: Some(SVec2::new(10.0, 0.0)),
        };
        let p = typed_point(aligned, SVec2::new(4.0, -3.0), &[7.0], false).unwrap();
        assert!(close_to(p, SVec2::new(10.0, -7.0)));
        let ellipse = DrawState::Ellipse {
            center: SVec2::ZERO,
            major: Some(SVec2::new(20.0, 0.0)),
            axes: false,
        };
        let p = typed_point(ellipse, SVec2::new(5.0, 2.0), &[12.0], false).unwrap();
        assert!((ellipse_minor(SVec2::ZERO, SVec2::new(20.0, 0.0), p) - 6.0).abs() < 1e-9);
        let arc = DrawState::Arc {
            start: SVec2::new(-10.0, 0.0),
            end: Some(SVec2::new(10.0, 0.0)),
        };
        let p = typed_point(arc, SVec2::new(0.0, 3.0), &[25.0], false).unwrap();
        assert!(p.y > 0.0);
        assert!((live_value(arc, p, Measure::Radius).unwrap() - 25.0).abs() < 1e-6);
        assert!(typed_point(arc, SVec2::new(0.0, 3.0), &[5.0], false).is_none());
        // A tangent arc's radius, on the cursor's side.
        let tangent = DrawState::TangentArc {
            start: SVec2::ZERO,
            dir: SVec2::new(1.0, 0.0),
            curve: Default::default(),
        };
        let p = typed_point(tangent, SVec2::new(5.0, 5.0), &[8.0], false).unwrap();
        assert!((live_value(tangent, p, Measure::Radius).unwrap() - 8.0).abs() < 1e-6);
        // A 3-point circle through (-10, 0) and (10, 0) with Ø50, on the cursor's side; a
        // diameter shorter than the chord holds nothing.
        let circle3 = DrawState::Circle3 {
            p1: SVec2::new(-10.0, 0.0),
            p2: Some(SVec2::new(10.0, 0.0)),
        };
        let p = typed_point(circle3, SVec2::new(2.0, -4.0), &[50.0], false).unwrap();
        assert!(p.y < 0.0);
        assert!((live_value(circle3, p, Measure::Diameter).unwrap() - 50.0).abs() < 1e-6);
        assert!(typed_point(circle3, SVec2::new(2.0, -4.0), &[15.0], false).is_none());
    }

    /// Values typed per stage come out in order, `None` where a click set one.
    #[test]
    fn stages_keep_their_values() {
        let mut t = Typed::default();
        assert!(t.is_empty());
        t.finish_stage(1); // the first side clicked
        assert!(t.is_empty());
        t.current.push(12.0);
        assert!(!t.is_empty());
        assert_eq!(t.take(1), vec![None, Some(12.0)]);
        assert!(t.is_empty());
    }

    /// What is being typed holds the shape as a value taken does, and goes with its stage; what
    /// can't be a size holds nothing but is known to be there.
    #[test]
    fn a_draft_holds_the_shape() {
        let mut t = Typed::default();
        t.current.push(80.0);
        t.draft = Some(Ok(50.0));
        assert_eq!(t.held(), vec![80.0, 50.0]);
        assert_eq!(t.take(2), vec![Some(80.0), Some(50.0)]);
        assert!(!t.any());
        t.draft = Some(Err("sketch-typed-not-a-size"));
        assert!(t.held().is_empty() && t.any());
        t.clear();
        assert!(!t.any());
    }
}
