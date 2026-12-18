//! A studio's features on parts it places from other tabs: what a feature takes is built where
//! the instance's constraints put it, the features then work on it as on the studio's own parts,
//! and everything that shows or counts the studio has the result once. Volumes and centroids are
//! those of boxes moved and cut by hand.
#![cfg(feature = "brep")]

use std::collections::HashMap;
use std::sync::Arc;

use cadrs_core::applied::{EdgeOrFace, FilletFeature, HoleFeature, HolePoint};
use cadrs_core::assembly::bom;
use cadrs_core::assembly::commands::{DeleteInstances, InsertInstance, SetInstancesHidden};
use cadrs_core::assembly::{self, Instance, InstanceId, InstanceSource, Pose, placed};
use cadrs_core::commands::{
    AddElement, AddExtrude, AddFeature, AddSketch, DeleteFeature, EditSketch, NewElementKind,
    RenamePart, SetExtrude, SetFeature,
};
use cadrs_core::document::{
    AxisRef, BooleanFeature, BooleanKind, BooleanOp, DeletePartFeature, Document, EdgeRef,
    ExtrudeFeature, FeatureKind,
};
use cadrs_core::rebuild::{self, Build};
use cadrs_core::transform::{TransformFeature, TransformType};
use cadrs_core::{ElementId, Feature, FeatureId, History, Part, PartId, samples};
use cadrs_sketch::{PlaneRef, SketchOp, Vec2};

/// The box in the source studio: 20 × 10 × 5, a corner on the origin.
const BOX: [f64; 3] = [20.0, 10.0, 5.0];
const VOLUME: f64 = BOX[0] * BOX[1] * BOX[2];
const HOST: ElementId = ElementId::from_u128(0x91ace);
const A: InstanceId = InstanceId::from_u128(0x91ace_a);
const B: InstanceId = InstanceId::from_u128(0x91ace_b);

#[track_caller]
fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-6 * b.abs().max(1.0), "got {a}, not {b}");
}

#[track_caller]
fn close3(a: [f64; 3], b: [f64; 3]) {
    for i in 0..3 {
        assert!((a[i] - b[i]).abs() <= 1e-6, "got {a:?}, not {b:?}");
    }
}

fn centroid(p: &Part) -> [f64; 3] {
    let c = p.mass.unwrap().center_of_mass;
    [c.x, c.y, c.z]
}

fn volume(p: &Part) -> f64 {
    p.mass.unwrap().volume
}

/// The middle of the box placed at `pose`.
fn middle(pose: &Pose) -> [f64; 3] {
    pose.apply(BOX.map(|x| x / 2.0))
}

/// A quarter turn about Z, then `t`.
fn turned(t: [f64; 3]) -> Pose {
    Pose {
        rotation: [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        translation: t,
    }
}

struct Doc {
    d: Document,
    h: History,
    source: ElementId,
    /// The box's extrude in the source studio.
    block: FeatureId,
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> SketchOp {
    let v = Vec2::new;
    SketchOp::AddPolyline {
        points: vec![v(x0, y0), v(x1, y0), v(x1, y1), v(x0, y1)],
        closed: true,
        construction: false,
        label: "Add rectangle",
    }
}

impl Doc {
    /// The box in one studio and an empty studio after it.
    fn new() -> Self {
        let d = Document::new("Placed");
        let source = d.elements[0].id;
        let mut out = Self {
            d,
            h: History::default(),
            source,
            block: FeatureId::new(),
        };
        out.block = out.slab(source, [0.0, 0.0], [BOX[0], BOX[1]], BOX[2]);
        out.run(&AddElement {
            id: HOST,
            kind: NewElementKind::PartStudio,
            name: Some("Host".into()),
            after: None,
        });
        out
    }

    /// [`Doc::new`] with the box placed in the host, fixed, as Insert does.
    fn placed(pose: Pose) -> Self {
        let mut out = Self::new();
        out.insert(A, pose);
        out
    }

    #[track_caller]
    fn run(&mut self, c: &dyn cadrs_core::Command) {
        self.h.execute(&mut self.d, c).unwrap();
    }

    fn insert(&mut self, id: InstanceId, pose: Pose) {
        let mut instance = Instance::new(
            id,
            InstanceSource::Part {
                element: self.source,
                part: PartId::new(self.block, 0),
            },
            pose,
        );
        instance.fixed = true;
        self.run(&InsertInstance {
            element: HOST,
            instance,
        });
    }

    fn sketch(&mut self, element: ElementId, ops: Vec<SketchOp>) -> FeatureId {
        let feature = FeatureId::new();
        self.run(&AddSketch {
            element,
            feature,
            plane: Some(PlaneRef::Top),
        });
        for op in ops {
            self.run(&EditSketch {
                element,
                feature,
                op,
            });
        }
        feature
    }

    /// An extrude of a rectangle on Top, `h` high.
    fn slab(&mut self, element: ElementId, lo: [f64; 2], hi: [f64; 2], h: f64) -> FeatureId {
        self.slab_as(element, lo, hi, h, BooleanOp::New, Vec::new())
    }

    fn slab_as(
        &mut self,
        element: ElementId,
        lo: [f64; 2],
        hi: [f64; 2],
        h: f64,
        op: BooleanOp,
        merge_scope: Vec<PartId>,
    ) -> FeatureId {
        let s = self.sketch(element, vec![rect(lo[0], lo[1], hi[0], hi[1])]);
        let g = (self.d.element(element).unwrap().feature(s).unwrap())
            .sketch()
            .unwrap()
            .geometry
            .clone();
        let seed = Vec2::new((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0);
        let extrude = ExtrudeFeature {
            op,
            merge_scope,
            ..samples::extrude_of(samples::region_refs(s, &g, &[seed]), h)
        };
        let feature = FeatureId::new();
        self.run(&AddExtrude {
            element,
            feature,
            extrude: ExtrudeFeature::default(),
        });
        self.run(&SetExtrude {
            element,
            feature,
            extrude,
            label: "Extrude".into(),
        });
        feature
    }

    fn add(&mut self, kind: FeatureKind) -> FeatureId {
        let feature = FeatureId::new();
        self.run(&AddFeature {
            element: HOST,
            feature,
            base_name: "Feature".into(),
            kind,
        });
        feature
    }

    fn shift(&mut self, parts: Vec<PartId>, by: [f64; 3]) -> FeatureId {
        self.add(FeatureKind::Transform(shifted(parts, by)))
    }

    /// Half a turn about the host's sketch line from (`x`, 0) to (`x`, 10).
    fn half_turn(&mut self, parts: Vec<PartId>, x: f64) -> FeatureId {
        let sketch = self.sketch(
            HOST,
            vec![SketchOp::AddPolyline {
                points: vec![Vec2::new(x, 0.0), Vec2::new(x, 10.0)],
                closed: false,
                construction: false,
                label: "Add line",
            }],
        );
        let curve = (self.d.element(HOST).unwrap().feature(sketch).unwrap())
            .sketch()
            .unwrap()
            .geometry
            .curves
            .keys()
            .next()
            .unwrap();
        self.add(FeatureKind::Transform(TransformFeature {
            transform_type: TransformType::Rotate,
            parts,
            axis: Some(AxisRef::SketchCurve { sketch, curve }),
            angle: 180.0,
            angle_expr: "180 deg".into(),
            ..Default::default()
        }))
    }

    fn features(&self, element: ElementId) -> Vec<Feature> {
        (self.d.element(element).unwrap())
            .active_part_features()
            .to_vec()
    }

    /// Each studio's rebuild.
    fn builds(&self) -> HashMap<ElementId, Arc<Build>> {
        (self.d.elements.iter())
            .map(|e| (e.id, rebuild::build(&self.features(e.id))))
            .collect()
    }

    /// What the host shows: its own parts, then those it only places.
    #[track_caller]
    fn shown(&self) -> Vec<Part> {
        let b = self.builds();
        assert!(b[&HOST].errors.is_empty(), "{:?}", b[&HOST].errors);
        let el = self.d.element(HOST).unwrap();
        assembly::studio_parts(&self.d, el, |e| b.get(&e).cloned()).0
    }

    /// The one part the host shows.
    #[track_caller]
    fn only(&self) -> Part {
        let mut parts = self.shown();
        assert_eq!(parts.len(), 1, "{:?}", names(&parts));
        parts.remove(0)
    }

    fn pose(&self, i: InstanceId) -> Pose {
        let el = self.d.element(HOST).unwrap();
        el.assembly_model().unwrap().instance(i).unwrap().pose
    }
}

fn names(parts: &[Part]) -> Vec<&str> {
    parts.iter().map(|p| p.name.as_str()).collect()
}

fn shifted(parts: Vec<PartId>, by: [f64; 3]) -> TransformFeature {
    let mm = |x: f64| format!("{x} mm");
    TransformFeature {
        transform_type: TransformType::TranslateXyz,
        parts,
        dx: by[0],
        dx_expr: mm(by[0]),
        dy: by[1],
        dy_expr: mm(by[1]),
        dz: by[2],
        dz_expr: mm(by[2]),
        ..Default::default()
    }
}

#[test]
fn a_placed_part_turns_about_a_sketch_line() {
    for pose in [Pose::IDENTITY, turned([30.0, 4.0, 7.0])] {
        let mut d = Doc::placed(pose);
        d.half_turn(vec![A.part_id()], -2.0);
        let p = d.only();
        // Half a turn about the line x = −2 of Top: x ↦ −4 − x, z ↦ −z.
        let [x, y, z] = middle(&pose);
        close3(centroid(&p), [-4.0 - x, y, -z]);
        close(volume(&p), VOLUME);
        assert_eq!(p.id, A.part_id());
        assert_eq!(p.name, "Part 1 <1>");
    }
}

#[test]
fn a_placed_part_translates_and_its_fix_stays() {
    let pose = turned([30.0, 4.0, 7.0]);
    let mut d = Doc::placed(pose);
    d.shift(vec![A.part_id()], [1.0, 2.0, 3.0]);
    let [x, y, z] = middle(&pose);
    close3(centroid(&d.only()), [x + 1.0, y + 2.0, z + 3.0]);
    // The Fix places the instance and the Transform moves the part from there.
    let el = d.d.element(HOST).unwrap();
    let i = el.assembly_model().unwrap().instance(A).unwrap();
    assert!(i.fixed);
    assert_eq!(i.pose, pose);
}

#[test]
fn undo_and_deleting_the_feature_leave_the_part_placed() {
    let mut d = Doc::placed(Pose::translation([30.0, 0.0, 0.0]));
    let before = d.d.clone();
    let f = d.shift(vec![A.part_id()], [0.0, 0.0, 50.0]);
    let after = d.d.clone();
    d.h.undo(&mut d.d).unwrap();
    assert_eq!(d.d.elements, before.elements);
    close3(centroid(&d.only()), middle(&d.pose(A)));
    d.h.redo(&mut d.d).unwrap();
    assert_eq!(d.d.elements, after.elements);
    d.run(&DeleteFeature {
        element: HOST,
        feature: f,
        label: "Delete".into(),
    });
    assert_eq!(d.d.elements, before.elements);
}

#[test]
fn a_hole_and_a_cut_go_through_a_placed_part() {
    let pose = Pose::translation([30.0, 0.0, 0.0]);
    // A pocket 4 × 6 through its 5 mm.
    let mut d = Doc::placed(pose);
    d.slab_as(
        HOST,
        [32.0, 2.0],
        [36.0, 8.0],
        BOX[2],
        BooleanOp::Remove,
        vec![A.part_id()],
    );
    close(volume(&d.only()), VOLUME - 4.0 * 6.0 * BOX[2]);

    // A hole at a sketch's circle centre, the part as its merge scope.
    let mut d = Doc::placed(pose);
    let sketch = d.sketch(
        HOST,
        vec![SketchOp::AddPoint {
            pos: Vec2::new(40.0, 5.0),
        }],
    );
    let point = (d.d.element(HOST).unwrap().feature(sketch).unwrap())
        .sketch()
        .unwrap()
        .geometry
        .points
        .keys()
        .next()
        .unwrap();
    let mut hole = HoleFeature {
        points: vec![HolePoint { sketch, point }],
        merge_scope: vec![A.part_id()],
        flip: true,
        ..Default::default()
    };
    hole.spec.end = cadrs_core::hole::HoleEnd::ThroughAll;
    let diameter = hole.spec.diameter.value;
    d.add(FeatureKind::Hole(hole));
    let p = d.only();
    let drilled = std::f64::consts::PI * diameter * diameter / 4.0 * BOX[2];
    close(volume(&p), VOLUME - drilled);
}

#[test]
fn an_edge_picked_on_the_instance_fillets() {
    let pose = turned([30.0, 4.0, 7.0]);
    let mut d = Doc::placed(pose);
    // As the pick has it: the part only placed, its edges named as in its own studio.
    let p = d.only();
    let e = (p.solid.edges.iter())
        .position(|e| {
            let [a, b] = [e.points[0], e.points[e.points.len() - 1]];
            (a[2] - b[2]).abs() > BOX[2] / 2.0
        })
        .expect("an upright edge");
    let r = 2.0;
    d.add(FeatureKind::Fillet(FilletFeature {
        entities: vec![EdgeOrFace::Edge(EdgeRef {
            part: p.id,
            edge: p.solid.edges[e].name,
            seed: p.solid.edges[e].points[0],
        })],
        size: r,
        size_expr: "2 mm".into(),
        ..Default::default()
    }));
    let off = r * r * (1.0 - std::f64::consts::FRAC_PI_4) * BOX[2];
    close(volume(&d.only()), VOLUME - off);
}

/// A document saved before the rebuild made placed parts has nothing of them in its entries:
/// opening it (which brings the entries in step) is enough for its Transform to find the part.
#[test]
fn a_document_saved_before_finds_the_part_on_opening() {
    let mut d = Doc::placed(Pose::IDENTITY);
    d.shift(vec![A.part_id()], [0.0, 0.0, 4.0]);
    let now = d.d.clone();
    let el = d.d.element_mut(HOST).unwrap();
    for f in el.features_mut().unwrap() {
        if let FeatureKind::Placed(p) = &mut f.kind {
            p.bodies.clear();
        }
    }
    for i in &mut el.assembly.instances {
        i.worked = false;
    }
    assert_eq!(rebuild::build(&d.features(HOST)).errors.len(), 1);
    placed::sync(&mut d.d);
    assert_eq!(d.d, now);
    close(centroid(&d.only())[2], BOX[2] / 2.0 + 4.0);
}

/// A sketch on the instance's face, cut into the part: both follow the instance.
#[test]
fn a_sketch_on_a_placed_parts_face_follows_it() {
    let mut d = Doc::placed(Pose::translation([30.0, 0.0, 7.0]));
    let p = d.only();
    let top = (p.solid.faces.iter())
        .find(|f| f.plane.is_some_and(|q| q.normal()[2] > 0.9))
        .unwrap()
        .name;
    let el = d.d.element(HOST).unwrap();
    let plane = placed::face_plane(&d.d, el, el.features(), A, top).unwrap();
    let sketch = FeatureId::new();
    d.run(&AddSketch {
        element: HOST,
        feature: sketch,
        plane: Some(plane),
    });
    let height = |d: &Doc| {
        let el = d.d.element(HOST).unwrap();
        let f = el.feature(sketch).unwrap();
        f.sketch().unwrap().plane.unwrap().frame().origin[2]
    };
    close(height(&d), 7.0 + BOX[2]);
    d.run(&assembly::commands::MoveInstances {
        element: HOST,
        poses: vec![(A, Pose::translation([30.0, 0.0, 11.0]))],
        label: "Move".into(),
    });
    close(height(&d), 11.0 + BOX[2]);
    d.h.undo(&mut d.d).unwrap();
    close(height(&d), 7.0 + BOX[2]);
    let f = d.features(HOST);
    let i = f.iter().position(|f| f.id == sketch).unwrap();
    assert!(!cadrs_core::parts::sketch_face_lost(&f, i));
    assert_eq!(
        cadrs_core::feature_list::parents(&f, sketch),
        [placed::entry_id(A)]
    );
}

#[test]
fn booleans_take_placed_parts_and_own_parts_together() {
    // Two of the box overlapping by half, and a part of the studio's own across them.
    let half = BOX[0] / 2.0;
    let make = |op: BooleanKind| {
        let mut d = Doc::placed(Pose::IDENTITY);
        d.insert(B, Pose::translation([half, 0.0, 0.0]));
        d.add(FeatureKind::Boolean(match op {
            BooleanKind::Subtract => BooleanFeature {
                op,
                tools: vec![B.part_id()],
                targets: vec![A.part_id()],
                ..Default::default()
            },
            _ => BooleanFeature {
                op,
                tools: vec![A.part_id(), B.part_id()],
                ..Default::default()
            },
        }));
        volume(&d.only())
    };
    let (or, and) = (make(BooleanKind::Union), make(BooleanKind::Intersect));
    close(or + and, 2.0 * VOLUME);
    close(make(BooleanKind::Subtract) + and, VOLUME);

    let mut d = Doc::placed(Pose::IDENTITY);
    let own = d.slab(HOST, [15.0, 0.0], [25.0, 10.0], 5.0);
    d.add(FeatureKind::Boolean(BooleanFeature {
        op: BooleanKind::Union,
        tools: vec![PartId::new(own, 0), A.part_id()],
        ..Default::default()
    }));
    close(volume(&d.only()), VOLUME + 5.0 * 10.0 * 5.0);
}

#[test]
fn one_of_two_instances_is_worked_on_alone() {
    let (a, b) = (Pose::IDENTITY, Pose::translation([0.0, 50.0, 0.0]));
    let mut d = Doc::placed(a);
    d.insert(B, b);
    d.shift(vec![B.part_id()], [0.0, 0.0, 9.0]);
    let parts = d.shown();
    assert_eq!(parts.len(), 2);
    let at = |i: InstanceId| centroid(parts.iter().find(|p| p.id == i.part_id()).unwrap());
    close3(at(A), middle(&a));
    let [x, y, z] = middle(&b);
    close3(at(B), [x, y, z + 9.0]);
    // Deleting a placed part takes it out, the other stays.
    d.add(FeatureKind::DeletePart(DeletePartFeature {
        parts: vec![B.part_id()],
    }));
    assert_eq!(d.only().id, A.part_id());
}

#[test]
fn the_part_follows_its_studio_and_its_constraints() {
    let mut d = Doc::placed(Pose::IDENTITY);
    d.shift(vec![A.part_id()], [0.0, 0.0, 9.0]);
    let mut e = match &d
        .d
        .element(d.source)
        .unwrap()
        .feature(d.block)
        .unwrap()
        .kind
    {
        FeatureKind::Extrude(e) => e.clone(),
        _ => unreachable!(),
    };
    e.depth = 2.0 * BOX[2];
    e.depth_expr = "10 mm".into();
    d.run(&SetExtrude {
        element: d.source,
        feature: d.block,
        extrude: e,
        label: "Depth".into(),
    });
    close(volume(&d.only()), 2.0 * VOLUME);
    d.run(&RenamePart {
        element: d.source,
        part: PartId::new(d.block, 0),
        name: "Foil".into(),
    });
    assert_eq!(d.only().name, "Foil <1>");
    d.run(&assembly::commands::MoveInstances {
        element: HOST,
        poses: vec![(A, Pose::translation([7.0, 0.0, 0.0]))],
        label: "Move".into(),
    });
    close3(centroid(&d.only()), [17.0, 5.0, 14.0]);
}

#[test]
fn a_studio_placed_in_another_brings_the_worked_part_once() {
    let mut d = Doc::placed(Pose::IDENTITY);
    d.insert(B, Pose::translation([0.0, 50.0, 0.0]));
    d.shift(vec![A.part_id()], [0.0, 0.0, 9.0]);
    let count = |d: &Doc| {
        let b = d.builds();
        let t = bom::compute(&d.d, HOST, &Default::default(), &Default::default(), |e| {
            b.get(&e).cloned()
        });
        t.unwrap().total_quantity
    };
    assert_eq!(count(&d), 2);

    let top = ElementId::from_u128(0x91ace_7);
    let sub = InstanceId::from_u128(0x91ace_5);
    d.run(&AddElement {
        id: top,
        kind: NewElementKind::PartStudio,
        name: Some("Top".into()),
        after: None,
    });
    d.run(&InsertInstance {
        element: top,
        instance: Instance::new(
            sub,
            InstanceSource::Assembly { element: HOST },
            Pose::translation([100.0, 0.0, 0.0]),
        ),
    });
    let b = d.builds();
    let el = d.d.element(top).unwrap();
    let parts = assembly::studio_parts(&d.d, el, |e| b.get(&e).cloned()).0;
    let mut at: Vec<[f64; 3]> = parts.iter().map(centroid).collect();
    at.sort_by(|a, b| a[1].total_cmp(&b[1]));
    assert_eq!(at.len(), 2, "{:?}", names(&parts));
    close3(at[0], [110.0, 5.0, 11.5]);
    close3(at[1], [110.0, 55.0, 2.5]);
}

/// A constraint picked on the part after the features holds to it where they leave it.
#[test]
fn a_constraint_on_the_worked_part_is_where_the_features_leave_it() {
    let mut d = Doc::placed(Pose::IDENTITY);
    d.insert(B, Pose::translation([0.0, 50.0, 0.0]));
    d.shift(vec![A.part_id()], [0.0, 0.0, 9.0]);
    d.run(&assembly::commands::GroundOwnParts {
        element: HOST,
        parts: vec![A.part_id()],
    });
    let b = d.builds();
    let asm = d.d.element(HOST).unwrap().assembly_model().unwrap();
    let solids = assembly::occurrence_solids(&d.d, asm, |e| b.get(&e).cloned());
    let top = |i: InstanceId| solids[&i].bounds().unwrap().1[2];
    close(
        top(assembly::structure::own_part_instance(A.part_id())),
        BOX[2] + 9.0,
    );
    // The instance itself, for the constraints that place it, is the part as it comes.
    close(top(A), BOX[2]);
    assert_eq!(d.shown().len(), 2);
}

#[test]
fn hiding_the_instance_hides_the_part_made_of_it() {
    let mut d = Doc::placed(Pose::IDENTITY);
    let hidden = |d: &Doc| {
        let el = d.d.element(HOST).unwrap();
        (el.part_props().iter()).any(|p| p.part == A.part_id() && p.hidden)
    };
    let set = |hidden| SetInstancesHidden {
        element: HOST,
        instances: vec![A],
        hidden,
    };
    d.run(&set(true));
    let f = d.shift(vec![A.part_id()], [0.0, 0.0, 9.0]);
    assert!(hidden(&d));
    d.run(&set(false));
    assert!(!hidden(&d));
    d.run(&set(true));
    assert!(hidden(&d));
    // And the part's own eye is the instance's.
    let instance = |d: &Doc| {
        let el = d.d.element(HOST).unwrap();
        el.assembly_model().unwrap().instance(A).unwrap().hidden
    };
    for hide in [false, true] {
        d.run(&cadrs_core::commands::SetPartsHidden {
            element: HOST,
            parts: vec![A.part_id()],
            hidden: hide,
        });
        assert_eq!(instance(&d), hide);
    }
    d.run(&DeleteFeature {
        element: HOST,
        feature: f,
        label: "Delete".into(),
    });
    assert!(instance(&d));
    assert!(!hidden(&d));
}

/// Two studios that work on a part of each other's: each builds, and neither holds the other
/// inside itself over and over.
#[test]
fn studios_that_work_on_each_others_parts_stay_finite() {
    let mut d = Doc::placed(Pose::IDENTITY);
    let own = d.slab(HOST, [0.0, 40.0], [10.0, 50.0], 4.0);
    d.shift(vec![A.part_id()], [0.0, 0.0, 9.0]);
    let source = d.source;
    let mut back = Instance::new(
        B,
        InstanceSource::Part {
            element: HOST,
            part: PartId::new(own, 0),
        },
        Pose::IDENTITY,
    );
    back.fixed = true;
    d.run(&InsertInstance {
        element: source,
        instance: back,
    });
    d.run(&AddFeature {
        element: source,
        feature: FeatureId::new(),
        base_name: "Transform".into(),
        kind: FeatureKind::Transform(shifted(vec![B.part_id()], [0.0, 0.0, 6.0])),
    });
    let settled = d.d.clone();
    placed::refresh(&mut d.d);
    assert_eq!(d.d, settled);
    let b = d.builds();
    for (el, id, want) in [(HOST, A, [10.0, 5.0, 11.5]), (source, B, [5.0, 45.0, 8.0])] {
        assert!(b[&el].errors.is_empty(), "{:?}", b[&el].errors);
        assert_eq!(b[&el].parts.len(), 2);
        close3(centroid(b[&el].part(id.part_id()).unwrap()), want);
    }
}

#[test]
fn a_feature_above_the_instance_says_so() {
    let mut d = Doc::placed(Pose::IDENTITY);
    d.shift(vec![A.part_id()], [0.0, 0.0, 9.0]);
    let mut f = d.features(HOST);
    f.reverse();
    let b = rebuild::build(&f);
    assert_eq!(b.errors.len(), 1);
    assert!(
        b.errors[0].1.contains("is below this feature"),
        "{:?}",
        b.errors
    );
}

#[test]
fn deleting_the_instance_takes_its_part() {
    let mut d = Doc::placed(Pose::IDENTITY);
    d.shift(vec![A.part_id()], [0.0, 0.0, 9.0]);
    d.run(&DeleteInstances {
        element: HOST,
        instances: vec![A],
    });
    let b = rebuild::build(&d.features(HOST));
    assert!(b.parts.is_empty());
    assert_eq!(b.errors.len(), 1, "the Transform has nothing to move");
}

/// A dialog's edit, not in the document yet, builds the part it takes.
#[test]
fn a_dialogs_edit_builds_what_it_takes() {
    let mut d = Doc::placed(Pose::IDENTITY);
    let f = d.shift(Vec::new(), [0.0, 0.0, 9.0]);
    let mut features = d.features(HOST);
    let i = features.iter().position(|x| x.id == f).unwrap();
    features[i].kind = FeatureKind::Transform(shifted(vec![A.part_id()], [0.0, 0.0, 9.0]));
    assert!(placed::built(&features).next().is_none());
    placed::with_bodies(&d.d, HOST, &mut features);
    assert_eq!(placed::built(&features).collect::<Vec<_>>(), [A]);
    let b = rebuild::build(&features);
    assert!(b.errors.is_empty(), "{:?}", b.errors);
    close3(centroid(&b.parts[0]), [10.0, 5.0, 11.5]);
    // And as it is accepted, the document's own is the same.
    d.run(&SetFeature {
        element: HOST,
        feature: f,
        kind: features[i].kind.clone(),
        label: "Edit".into(),
    });
    assert_eq!(d.features(HOST), features);
}
