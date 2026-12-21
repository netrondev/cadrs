//! The operator's jog: in VR a hand takes a machine's spindle with the grip and moves it, and
//! the slides follow, so that the tool, as the table sees it, goes where the hand goes. The
//! Machine Builder shows the jog as it happens and the wrist reads out the axes; letting go
//! moves the machine there in one undo step ("Jog machine").
//!
//! Only the slides move: the turns stay as they are, so the tool keeps its direction. With the
//! turns held, where the tool is over the table is an affine function of the slides' values (each
//! slide adds its travel along a direction its fixed turns give), so one unit step of each slide
//! gives its column exactly and the slides' values come from one linear solve, not a search.

use bevy::math::DVec3;
use bevy::prelude::*;
use cadrs_core::assembly::machine::Resolved;
use cadrs_core::assembly::mate::Dof;
use nalgebra::{DMatrix, DVector};

use super::input::{Systems, VrHand};
use super::{VrGizmos, VrStage, vr_on};
use crate::assembly::machine_builder::{Draft, MachineBuilder};

/// How near (m, in the room) a hand must be to the spindle's nose for the grip to take it and
/// not the room: about a controller's half-width, so a hand that touches the spindle has it.
pub const GRAB_REACH: f32 = 0.08;

/// The share of the largest column's length below which a slide is taken to not move the tool
/// in a way the others do not already (two slides along one line): the solve leaves that
/// direction alone. The columns are mm per mm, so this is a share of about one.
const SAME_WAY: f64 = 1e-9;

pub(super) fn build(app: &mut App) {
    app.add_systems(
        Update,
        (
            jog.in_set(Systems)
                .after(super::input::point)
                .before(super::input::grab),
            draw.after(Systems),
        )
            .run_if(vr_on),
    );
}

/// The hand holding the spindle.
#[derive(Component)]
pub struct Jogging;

/// A jog in hand: the hand, where it took the spindle (model mm), the axes' values then, the
/// slides, and the table's frame then (the hand's motion is read in it).
#[derive(Resource, Debug, Clone)]
pub struct VrJog {
    hand: Entity,
    from: DVec3,
    start: Vec<f64>,
    slides: Vec<usize>,
    table: cadrs_core::assembly::Pose,
    start_rel: DVec3,
    /// The axes as they now read: "X 120.000  Y 40.500  Z −12.000".
    pub readout: String,
    /// Where the spindle's nose is now (model mm).
    pub nose: Vec3,
}

/// Where the tool mount is over the table at the axis values `q` (the table's coordinates).
fn tool_over_table(r: &Resolved, q: &[f64]) -> Option<DVec3> {
    let (Some(tool), Some(table)) = r.mounts(q) else {
        return None;
    };
    Some(DVec3::from_array(
        tool.pose().then(&table.pose().inverse()).translation,
    ))
}

/// The values of the axes `q` with the slides moved so that `rel` (where the tool is over the
/// table) comes to `want`, or as near as the slides can take it (least squares). `rel` is affine
/// in the slides' values, so each slide's column is `rel` one unit along it, less `rel` where
/// it is.
pub fn slide_tool(
    rel: impl Fn(&[f64]) -> Option<DVec3>,
    q: &[f64],
    slides: &[usize],
    want: DVec3,
) -> Option<Vec<f64>> {
    if slides.is_empty() {
        return None;
    }
    let here = rel(q)?;
    let mut j = DMatrix::<f64>::zeros(3, slides.len());
    for (k, &i) in slides.iter().enumerate() {
        let mut step = q.to_vec();
        step[i] += 1.0;
        let c = rel(&step)? - here;
        j.set_column(k, &nalgebra::Vector3::new(c.x, c.y, c.z));
    }
    let e = want - here;
    let largest = j.column_iter().map(|c| c.norm()).fold(0.0, f64::max);
    let dq = j
        .svd(true, true)
        .solve(&DVector::from_vec(vec![e.x, e.y, e.z]), SAME_WAY * largest)
        .ok()?;
    let mut out = q.to_vec();
    for (k, &i) in slides.iter().enumerate() {
        out[i] += dq[k];
    }
    Some(out)
}

/// The axes as they read, with their names.
fn readout(draft: &Draft) -> String {
    let q = draft.values();
    draft
        .def
        .axes
        .iter()
        .zip(q)
        .map(|(a, v)| format!("{} {v:.3}", a.name))
        .collect::<Vec<_>>()
        .join("  ")
}

/// Takes the spindle when a grip closes near it, moves the slides while it is held, and puts
/// the machine there when it is let go.
fn jog(world: &mut World) {
    if let Some(j) = world.get_resource::<VrJog>().cloned() {
        hold(world, j);
        return;
    }
    let mut q = world.query::<(Entity, &VrHand, &Transform)>();
    let Some((hand, at)) = q
        .iter(world)
        .find(|(_, h, _)| h.tracked && h.rose(|b| b.squeeze))
        .map(|(e, _, t)| (e, t.translation))
    else {
        return;
    };
    // An assembly that is a machine (a cheap test before its draft is worked out).
    let Some(element) = world.get_resource::<crate::ActiveDocument>().and_then(|d| {
        let e = d.active_element()?;
        e.assembly_model()?.machine.as_ref()?;
        Some(e.id)
    }) else {
        return;
    };
    let Ok(draft) = crate::mcp_machine::machine_draft(world, element) else {
        return;
    };
    let Some(r) = draft.resolved.clone() else { return };
    let start = draft.values();
    let (Some(tool), Some(table)) = r.mounts(&start) else {
        return;
    };
    let stage = world.resource::<VrStage>().stage;
    let nose = Vec3::from_array(tool.origin.map(|x| x as f32));
    if stage.to_stage(nose).distance(at) > GRAB_REACH {
        return;
    }
    let slides: Vec<usize> = draft
        .def
        .axes
        .iter()
        .enumerate()
        .filter(|(_, a)| a.dof != Dof::Angle)
        .map(|(i, _)| i)
        .collect();
    let Some(start_rel) = tool_over_table(&r, &start) else {
        return;
    };
    if slides.is_empty() {
        return;
    }
    let readout = readout(&draft);
    world.entity_mut(hand).insert(Jogging);
    world.insert_resource(VrJog {
        hand,
        from: stage.to_world(at).as_dvec3(),
        start,
        slides,
        table: table.pose(),
        start_rel,
        readout,
        nose,
    });
    // The builder shows the jog (opening on the machine, as the jog_machine tool does).
    if world
        .get_resource::<MachineBuilder>()
        .is_none_or(|b| b.draft.element != element)
    {
        world.insert_resource(MachineBuilder::with_draft(draft));
    }
    if let Some(mut panel) = world.get_resource_mut::<crate::side_panel::SidePanel>() {
        *panel = crate::side_panel::SidePanel::MachineBuilder;
    }
}

/// A jog in hand: the slides follow the hand, or, let go, the machine goes there.
fn hold(world: &mut World, mut j: VrJog) {
    let held = world
        .get::<VrHand>(j.hand)
        .zip(world.get::<Transform>(j.hand))
        .filter(|(h, _)| h.tracked && h.buttons.squeeze)
        .map(|(_, t)| t.translation);
    let Some(at) = held else {
        let draft = world.get_resource::<MachineBuilder>().map(|b| b.draft.clone());
        if let Some(mut b) = world.get_resource_mut::<MachineBuilder>() {
            b.dragging = false;
        }
        world.remove_resource::<VrJog>();
        if let Ok(mut e) = world.get_entity_mut(j.hand) {
            e.remove::<Jogging>();
        }
        if let Some(draft) = draft
            && let Err(why) = crate::mcp_machine::commit_jog(world, &draft)
        {
            crate::linked::toast(world, why);
        }
        return;
    };
    let stage = world.resource::<VrStage>().stage;
    let moved = stage.to_world(at).as_dvec3() - j.from;
    let want = j.start_rel
        + DVec3::from_array(j.table.inverse().rotate(moved.to_array()));
    let Some(mut b) = world.get_resource_mut::<MachineBuilder>() else {
        return;
    };
    let Some(r) = b.draft.resolved.clone() else { return };
    let Some(q) = slide_tool(|q| tool_over_table(&r, q), &j.start, &j.slides, want) else {
        return;
    };
    // Within each slide's travel: the jog stops at the end of it.
    let values: Vec<(usize, f64)> = j
        .slides
        .iter()
        .map(|&i| {
            let v = match b.draft.axis_track(i).limits {
                Some((lo, hi)) => q[i].clamp(lo, hi),
                None => q[i],
            };
            (i, v)
        })
        .collect();
    b.jog_axes(&values, true);
    j.readout = readout(&b.draft);
    let now = b.draft.values();
    if let (Some(tool), _) = r.mounts(&now) {
        j.nose = Vec3::from_array(tool.origin.map(|x| x as f32));
    }
    world.insert_resource(j);
}

/// The spindle's nose, while a hand has it.
fn draw(jog: Option<Res<VrJog>>, stage: Res<VrStage>, mut gizmos: Gizmos<VrGizmos>) {
    let Some(j) = jog else { return };
    let radius = GRAB_REACH * stage.stage.scale / 4.0;
    gizmos.sphere(Isometry3d::from_translation(j.nose), radius, Color::srgb(1.0, 0.6, 0.1));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A gantry whose slides are skewed and scaled (slide 0 along x, slide 1 along x+y at two
    /// to one, slide 2 down z), and a turn at index 3 the jog leaves alone: the solve lands the
    /// tool on the point asked for and leaves the turn as it was.
    #[test]
    fn the_slides_take_the_tool_where_asked() {
        let rel = |q: &[f64]| {
            Some(
                DVec3::new(10.0, 20.0, 30.0)
                    + DVec3::X * q[0]
                    + DVec3::new(2.0, 2.0, 0.0) * q[1]
                    - DVec3::Z * q[2],
            )
        };
        let want = DVec3::new(-4.0, 7.5, 12.0);
        let q = slide_tool(rel, &[1.0, 2.0, 3.0, 45.0], &[0, 1, 2], want).unwrap();
        assert!((rel(&q).unwrap() - want).length() < 1e-9, "{q:?}");
        assert_eq!(q[3], 45.0);
    }

    /// Two slides along one line and none across: the tool goes as near as it can (the point
    /// asked for, dropped onto the line), and the two share the move rather than run apart.
    #[test]
    fn slides_along_one_line_go_as_near_as_they_can() {
        let rel = |q: &[f64]| Some(DVec3::X * (q[0] + q[1]));
        let q = slide_tool(rel, &[0.0, 0.0], &[0, 1], DVec3::new(6.0, 5.0, 0.0)).unwrap();
        assert!((q[0] + q[1] - 6.0).abs() < 1e-9, "{q:?}");
        assert!((q[0] - q[1]).abs() < 1e-9, "the least move shares it: {q:?}");
    }

    /// On the "CNC machines" sample's 5-axis mill: a hand closes on the spindle's nose, moves,
    /// and lets go. The machine is then where the tool, as the table sees it, moved as the hand
    /// did (read in the table's frame), the turns as they were, in one undo step.
    #[test]
    fn a_hand_on_the_spindle_jogs_the_machine() {
        use crate::ActiveDocument;
        use cadrs_core::samples::cnc_machines as cnc;
        let mut w = World::new();
        let mut doc = ActiveDocument::new(cnc::document().unwrap());
        doc.set_active(cnc::MILL_5);
        w.insert_resource(doc);
        w.insert_resource(crate::side_panel::SidePanel::default());
        w.insert_resource(VrStage::default());
        let stage = w.resource::<VrStage>().stage;
        let draft = crate::mcp_machine::machine_draft(&w, cnc::MILL_5).unwrap();
        let r = draft.resolved.clone().unwrap();
        let q0 = draft.values();
        let (tool, table) = r.mounts(&q0);
        let (tool, table) = (tool.unwrap(), table.unwrap());
        let nose = Vec3::from_array(tool.origin.map(|x| x as f32));
        let rel0 = tool_over_table(&r, &q0).unwrap();
        // Down and across, within every slide's travel from home.
        let moved = Vec3::new(-10.0, -5.0, -3.0);
        let mut hand = VrHand::new(super::super::input::Side::Right);
        hand.tracked = true;
        hand.buttons.squeeze = true;
        let h = w
            .spawn((hand, Transform::from_translation(stage.to_stage(nose))))
            .id();
        jog(&mut w);
        assert!(w.get::<Jogging>(h).is_some(), "the grip took the spindle");
        let mut held = w.get_mut::<VrHand>(h).unwrap();
        held.was = held.buttons;
        w.get_mut::<Transform>(h).unwrap().translation = stage.to_stage(nose + moved);
        jog(&mut w);
        assert_eq!(w.resource::<ActiveDocument>().history.undo_len(), 0, "a preview");
        w.get_mut::<VrHand>(h).unwrap().buttons.squeeze = false;
        jog(&mut w);
        assert!(w.get::<Jogging>(h).is_none() && w.get_resource::<VrJog>().is_none());
        assert_eq!(w.resource::<ActiveDocument>().history.undo_len(), 1);
        w.remove_resource::<MachineBuilder>();
        let after = crate::mcp_machine::machine_draft(&w, cnc::MILL_5).unwrap();
        let q1 = after.values();
        let want = rel0
            + DVec3::from_array(table.pose().inverse().rotate(moved.as_dvec3().to_array()));
        let got = tool_over_table(after.resolved.as_ref().unwrap(), &q1).unwrap();
        // (The hand's move went through the stage in f32.)
        assert!((got - want).length() < 1e-3, "{got} != {want}");
        for (i, a) in after.def.axes.iter().enumerate() {
            if a.dof == Dof::Angle {
                assert_eq!(q1[i], q0[i], "{} turned", a.name);
            }
        }
    }

    /// No slides: nothing to move.
    #[test]
    fn no_slides_no_jog() {
        assert!(slide_tool(|_| Some(DVec3::ZERO), &[0.0], &[], DVec3::X).is_none());
    }
}
