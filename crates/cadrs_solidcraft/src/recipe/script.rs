//! SolidCraft command scripts (`solidcraft-cli run`'s `{"commands": [{command, params}]}`)
//! replayed through the document commands, as the recipes are.
//!
//! These are the scripts the Dutchman stress corpus
//! (<https://github.com/dutchman-cad/stress-corpus>, `scripts.py`) writes for its items. A
//! command with a recipe operation of the same meaning is handed to the recipe translation; the
//! others (the primitives, moves, picks by point) are built here.

use serde_json::json;

use cadrs_core::applied::ChamferType;
use cadrs_core::commands::DeleteFeature as Delete;
use cadrs_core::direct_edit::{DirectEditFeature, DirectEditKind};
use cadrs_core::document::OriginAxis;
use cadrs_core::thread::{ThreadEnd, ThreadFeature};
use cadrs_core::transform::{TransformFeature, TransformType};

use super::*;

/// The commands [`Recipe::from_script`] replays.
pub const SCRIPT_COMMANDS: &[&str] = &[
    "sketch.create",
    "sketch.circle.center",
    "sketch.arc.center_point",
    "sketch.rectangle.two_point",
    "sketch.spline.fit_point",
    "sketch.finish",
    "solid.box",
    "solid.cylinder",
    "solid.cone",
    "solid.sphere",
    "solid.torus",
    "solid.extrude",
    "solid.revolve",
    "solid.sweep",
    "solid.loft",
    "solid.fillet",
    "solid.chamfer",
    "solid.shell",
    "solid.draft",
    "solid.offset_face",
    "solid.combine",
    "solid.split_body",
    "solid.move",
    "solid.mirror",
    "solid.pattern.rectangular",
    "solid.pattern.circular",
    "solid.pattern.path",
    "solid.thread",
];

/// The sketch being drawn between `sketch.create` and `sketch.finish`, as a recipe sketch's
/// entities.
struct Open {
    name: String,
    plane: Value,
    entities: Vec<Value>,
}

fn at(stop: Stop, command: &str) -> Stop {
    match stop {
        Stop::Unsupported(w) => Stop::Unsupported(format!("{w} @ {command}")),
        Stop::Failed(w) => Stop::Failed(format!("{w} @ {command}")),
    }
}

/// A number, or a quantity as text ("3 deg", "1.0 mm"): its value.
fn qty(v: &Value) -> R<f64> {
    match v {
        Value::Number(n) => Ok(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(s) => s
            .split_whitespace()
            .next()
            .and_then(|t| t.parse().ok())
            .map_or_else(|| unsupported(format!("quantity `{s}`")), Ok),
        _ => unsupported("a missing number"),
    }
}

fn point(v: &Value) -> R<V3> {
    v3(v).map_or_else(|| unsupported(format!("point {v}")), Ok)
}

fn to2(f: &Frame, w: V3) -> Vec2 {
    let d = sub(w, f.o);
    Vec2::new(dot(d, f.x), dot(d, f.y))
}

fn points_of(v: &Value) -> R<Vec<V3>> {
    v.as_array().into_iter().flatten().map(point).collect()
}

fn picks(v: &Value) -> Value {
    Value::Array(
        v.as_array()
            .into_iter()
            .flatten()
            .map(|p| json!({ "point": p }))
            .collect(),
    )
}

fn length(pts: &[V3]) -> f64 {
    pts.windows(2).map(|w| norm(sub(w[1], w[0]))).sum()
}

/// How far along the polyline (as a length) its point nearest `p` is.
fn along(pts: &[V3], p: V3) -> f64 {
    let (mut best, mut at, mut run) = (f64::INFINITY, 0.0, 0.0);
    for w in pts.windows(2) {
        let d = sub(w[1], w[0]);
        let l = norm(d);
        let t = (dot(sub(p, w[0]), d) / dot(d, d).max(1e-300)).clamp(0.0, 1.0);
        let gap = norm(sub(p, add(w[0], scale(d, t))));
        if gap < best {
            (best, at) = (gap, run + t * l);
        }
        run += l;
    }
    at
}

impl Recipe {
    /// A command script replayed: its commands in order.
    pub fn from_script(script: &Value) -> Result<Self, Stop> {
        let mut r = Self::new();
        let mut open = None;
        for c in script["commands"].as_array().into_iter().flatten() {
            let name = c["command"].as_str().unwrap_or("");
            r.command(name, &c["params"], &mut open)
                .map_err(|s| at(s, name))?;
        }
        Ok(r)
    }

    fn parts_now(&self) -> Vec<Part> {
        cadrs_core::rebuild::build(&self.features_now())
            .parts
            .clone()
    }

    /// The operation and the bodies it acts on (`operation`, `targets`).
    fn scope(&self, p: &Value) -> R<(BooleanOp, Vec<PartId>)> {
        let targets = p["targets"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|t| self.body(t))
            .collect::<R<_>>()?;
        Ok((Self::op_of(p)?, targets))
    }

    /// Names the body a command made (`body_name`), once it has built.
    fn made(&mut self, p: &Value, id: FeatureId, before: &[PartId]) -> R<()> {
        let parts = self.parts(id)?;
        if let Some(n) = p["body_name"].as_str()
            && let Some(fresh) = parts.iter().find(|x| !before.contains(&x.id))
        {
            self.bodies.insert(n.to_string(), fresh.id);
        }
        Ok(())
    }

    /// Draws in a sketch; the curves it added.
    fn draw(&mut self, sketch: FeatureId, op: SketchOp) -> R<Vec<CurveId>> {
        let before = self.geometry(sketch);
        self.exec(&EditSketch {
            element: self.el,
            feature: sketch,
            op,
        })?;
        Ok(self
            .geometry(sketch)
            .curves
            .keys()
            .filter(|k| !before.curves.contains_key(*k))
            .collect())
    }

    fn new_sketch(&mut self, plane: PlaneRef) -> R<FeatureId> {
        let id = FeatureId::new();
        self.exec(&AddSketch {
            element: self.el,
            feature: id,
            plane: Some(plane),
        })?;
        Ok(id)
    }

    fn all_regions(&self, sketch: FeatureId) -> R<Vec<RegionRef>> {
        let rs: Vec<RegionRef> = regions(&self.geometry(sketch))
            .iter()
            .map(|r| RegionRef::new(sketch, r))
            .collect();
        if rs.is_empty() {
            return failed("the sketch closes no region");
        }
        Ok(rs)
    }

    fn sketch_named(&self, v: &Value) -> R<FeatureId> {
        let n = v.as_str().unwrap_or("");
        self.sketches
            .get(n)
            .map(|s| s.id)
            .map_or_else(|| unsupported(format!("sketch `{n}`")), Ok)
    }

    fn add_extrude(&mut self, p: &Value, e: ExtrudeFeature) -> R<FeatureId> {
        let before = self.ids();
        let id = FeatureId::new();
        self.exec(&AddExtrude {
            element: self.el,
            feature: id,
            extrude: ExtrudeFeature::default(),
        })?;
        self.exec(&SetExtrude {
            element: self.el,
            feature: id,
            extrude: e,
            label: "Extrude".into(),
        })?;
        self.made(p, id, &before)?;
        Ok(id)
    }

    fn add_revolve(&mut self, p: &Value, r: RevolveFeature) -> R<FeatureId> {
        let before = self.ids();
        let id = FeatureId::new();
        self.exec(&AddRevolve {
            element: self.el,
            feature: id,
            revolve: RevolveFeature::default(),
        })?;
        self.exec(&SetRevolve {
            element: self.el,
            feature: id,
            revolve: r,
            label: "Revolve".into(),
        })?;
        self.made(p, id, &before)?;
        Ok(id)
    }

    /// A primitive with straight sides: a sketch at `o` square to `dir`, extruded `depth` along it.
    fn prism(
        &mut self,
        p: &Value,
        o: V3,
        dir: V3,
        depth: f64,
        outline: impl FnOnce(&Frame) -> SketchOp,
    ) -> R<FeatureId> {
        let (plane, frame) = self.cadrs_plane(o, dir)?;
        let sketch = self.new_sketch(plane)?;
        self.draw(sketch, outline(&frame))?;
        let (op, merge_scope) = self.scope(p)?;
        self.add_extrude(
            p,
            ExtrudeFeature {
                regions: self.all_regions(sketch)?,
                op,
                merge_scope,
                merge_scope_set: op != BooleanOp::New,
                depth,
                depth_expr: format!("{depth} mm"),
                flip: dot(dir, frame.n) < 0.0,
                ..ExtrudeFeature::default()
            },
        )
    }

    /// A primitive of revolution about the vertical through `on_axis`: a half section drawn in
    /// the vertical plane through it (u along X from the axis, v along Z from `on_axis`), turned
    /// a full turn. `section` returns the line it drew along the axis, if it drew one.
    fn turned(
        &mut self,
        p: &Value,
        on_axis: V3,
        section: impl FnOnce(&mut Self, FeatureId, Vec2) -> R<Option<CurveId>>,
    ) -> R<FeatureId> {
        let (plane, frame) = self.cadrs_plane(on_axis, [0.0, 1.0, 0.0])?;
        let sketch = self.new_sketch(plane)?;
        let c = to2(&frame, on_axis);
        let curve = match section(self, sketch, c)? {
            Some(axis) => axis,
            None => self.draw(
                sketch,
                SketchOp::AddPolyline {
                    points: vec![Vec2::new(c.x, c.y - 1.0), Vec2::new(c.x, c.y + 1.0)],
                    closed: false,
                    construction: true,
                    label: "Add line",
                },
            )?[0],
        };
        let (op, merge_scope) = self.scope(p)?;
        self.add_revolve(
            p,
            RevolveFeature {
                regions: self.all_regions(sketch)?,
                op,
                merge_scope,
                merge_scope_set: op != BooleanOp::New,
                axis: Some(AxisRef::SketchCurve { sketch, curve }),
                kind: RevolveType::Full,
                angle: 360.0,
                angle_expr: "360 deg".into(),
                ..RevolveFeature::default()
            },
        )
    }

    /// The axis through `o` along `d`, and whether `d` runs against it: an origin axis, or the
    /// axis of a construction circle drawn about it.
    fn axis_ref(&mut self, o: V3, d: V3) -> R<(AxisRef, bool)> {
        let d = unit(d);
        for (k, origin_axis) in OriginAxis::ALL.into_iter().enumerate() {
            if d[k].abs() < 1.0 - 1e-9 {
                continue;
            }
            let mut off = o;
            off[k] = 0.0;
            if norm(off) < 1e-9 {
                return Ok((AxisRef::Origin(origin_axis), d[k] < 0.0));
            }
            let mut n = [0.0; 3];
            n[k] = 1.0;
            let (plane, frame) = self.cadrs_plane([0.0; 3], n)?;
            let sketch = self.new_sketch(plane)?;
            let curve = self.draw(
                sketch,
                SketchOp::AddCircle {
                    center: to2(&frame, o),
                    radius: 1.0,
                    construction: true,
                },
            )?[0];
            return Ok((
                AxisRef::SketchCurve { sketch, curve },
                dot(d, frame.n) < 0.0,
            ));
        }
        unsupported("an axis off the world axes")
    }

    /// Adds the feature each way round (`make(flip)`) and keeps the one that builds with the
    /// lower `score`.
    fn better(
        &mut self,
        base: &str,
        make: impl Fn(bool) -> FeatureKind,
        score: impl Fn(&[Part]) -> f64,
    ) -> R<FeatureId> {
        let mut tried: Vec<R<f64>> = Vec::new();
        for flip in [false, true] {
            let id = self.add(base, make(flip))?;
            tried.push(self.parts(id).map(|parts| score(&parts)));
            self.exec(&Delete {
                element: self.el,
                feature: id,
                label: format!("Delete {base}"),
            })?;
        }
        let flip = match (&tried[0], &tried[1]) {
            (Ok(a), Ok(b)) => b < a,
            (Err(_), Ok(_)) => true,
            _ => false,
        };
        self.add(base, make(flip))
    }

    fn sketch_command(&mut self, kind: &str, p: &Value, open: &mut Option<Open>) -> R<()> {
        if kind == "create" {
            *open = Some(Open {
                name: p["name"].as_str().unwrap_or("").to_string(),
                plane: p["plane"].clone(),
                entities: Vec::new(),
            });
            return Ok(());
        }
        let Some(s) = open.as_mut() else {
            return failed("no sketch is open");
        };
        let id = match p["id"].as_str() {
            Some(id) => id.to_string(),
            None => format!("e{}", s.entities.len()),
        };
        let xy = |v: &Value| v2(v).map_or_else(|| unsupported(format!("sketch point {v}")), Ok);
        match kind {
            "circle.center" => s.entities.push(json!({
                "id": id, "type": "circle", "center": p["center"], "radius": p["radius"],
            })),
            // Counter-clockwise from its start to its end.
            "arc.center_point" => {
                let (c, a, b) = (xy(&p["center"])?, xy(&p["start"])?, xy(&p["end"])?);
                let angle = |q: [f64; 2]| (q[1] - c[1]).atan2(q[0] - c[0]);
                let sweep = (angle(b) - angle(a)).rem_euclid(std::f64::consts::TAU);
                s.entities.push(json!({
                    "id": id, "type": "arc_center_start_sweep", "center": c, "start": a,
                    "sweep_deg": sweep.to_degrees(),
                }));
            }
            "rectangle.two_point" => {
                let (a, b) = (xy(&p["p0"])?, xy(&p["p1"])?);
                let corners = [a, [b[0], a[1]], b, [a[0], b[1]]];
                for k in 0..4 {
                    s.entities.push(json!({
                        "id": format!("{id}.{k}"), "type": "line",
                        "start": corners[k], "end": corners[(k + 1) % 4],
                    }));
                }
            }
            "spline.fit_point" => s.entities.push(json!({
                "id": id, "type": "spline", "points": p["points"], "periodic": p["periodic"],
            })),
            "finish" => {
                let s = open.take().unwrap();
                return self.sketch(&json!({
                    "name": s.name, "plane": s.plane, "entities": s.entities,
                }));
            }
            other => return unsupported(format!("`sketch.{other}`")),
        }
        Ok(())
    }

    fn command(&mut self, cmd: &str, p: &Value, open: &mut Option<Open>) -> R<()> {
        if let Some(kind) = cmd.strip_prefix("sketch.") {
            return self.sketch_command(kind, p, open);
        }
        let num = |k: &str| qty(&p[k]);
        let id = match cmd {
            "solid.box" => {
                let c = point(&p["corner"])?;
                let (l, w, h) = (num("length")?, num("width")?, num("height")?);
                self.prism(p, c, [0.0, 0.0, 1.0], h, |f| {
                    let a = to2(f, c);
                    SketchOp::AddPolyline {
                        points: vec![
                            a,
                            Vec2::new(a.x + l, a.y),
                            Vec2::new(a.x + l, a.y + w),
                            Vec2::new(a.x, a.y + w),
                        ],
                        closed: true,
                        construction: false,
                        label: "Add rectangle",
                    }
                })?
            }
            "solid.cylinder" => {
                let base = point(&p["base"])?;
                let dir = match p["axis"].as_str().unwrap_or("Z") {
                    "X" => [1.0, 0.0, 0.0],
                    "Y" => [0.0, 1.0, 0.0],
                    "Z" => [0.0, 0.0, 1.0],
                    other => return unsupported(format!("cylinder axis `{other}`")),
                };
                let r = num("radius")?;
                self.prism(p, base, dir, num("height")?, |f| SketchOp::AddCircle {
                    center: to2(f, base),
                    radius: r,
                    construction: false,
                })?
            }
            "solid.cone" => {
                let (r, top, h) = (num("radius")?, num("top_radius")?, num("height")?);
                self.turned(p, point(&p["base"])?, |me, sketch, c| {
                    let mut side = vec![c, Vec2::new(c.x + r, c.y)];
                    if top > 1e-12 {
                        side.push(Vec2::new(c.x + top, c.y + h));
                    }
                    let tip = Vec2::new(c.x, c.y + h);
                    side.push(tip);
                    me.draw(
                        sketch,
                        SketchOp::AddPolyline {
                            points: side,
                            closed: false,
                            construction: false,
                            label: "Add line",
                        },
                    )?;
                    let axis = me.draw(
                        sketch,
                        SketchOp::AddPolyline {
                            points: vec![tip, c],
                            closed: false,
                            construction: false,
                            label: "Add line",
                        },
                    )?;
                    Ok(axis.first().copied())
                })?
            }
            "solid.sphere" => {
                let r = num("radius")?;
                self.turned(p, point(&p["center"])?, |me, sketch, c| {
                    let (south, north) = (Vec2::new(c.x, c.y - r), Vec2::new(c.x, c.y + r));
                    me.draw(
                        sketch,
                        SketchOp::AddArc {
                            center: c,
                            start: south,
                            end: north,
                            construction: false,
                        },
                    )?;
                    let axis = me.draw(
                        sketch,
                        SketchOp::AddPolyline {
                            points: vec![north, south],
                            closed: false,
                            construction: false,
                            label: "Add line",
                        },
                    )?;
                    Ok(axis.first().copied())
                })?
            }
            "solid.torus" => {
                let (major, minor) = (num("major")?, num("minor")?);
                self.turned(p, point(&p["center"])?, |me, sketch, c| {
                    me.draw(
                        sketch,
                        SketchOp::AddCircle {
                            center: Vec2::new(c.x + major, c.y),
                            radius: minor,
                            construction: false,
                        },
                    )?;
                    Ok(None)
                })?
            }
            "solid.extrude" => {
                let sketch = self.sketch_named(&p["sketch"])?;
                let (op, merge_scope) = self.scope(p)?;
                let depth = num("distance")?;
                self.add_extrude(
                    p,
                    ExtrudeFeature {
                        regions: self.all_regions(sketch)?,
                        op,
                        merge_scope,
                        merge_scope_set: op != BooleanOp::New,
                        depth,
                        depth_expr: format!("{depth} mm"),
                        flip: self.against(sketch),
                        ..ExtrudeFeature::default()
                    },
                )?
            }
            "solid.revolve" => {
                let sketch = self.sketch_named(&p["sketch"])?;
                let a = &p["axis"];
                let (axis, reversed) = self.axis_ref(
                    a.get("origin").and_then(v3).unwrap_or([0.0; 3]),
                    point(&a["dir"])?,
                )?;
                let angle = num("angle")?;
                let full = (angle - 360.0).abs() < 1e-9;
                if reversed && !full {
                    return unsupported("a part turn about a reversed axis");
                }
                let (op, merge_scope) = self.scope(p)?;
                self.add_revolve(
                    p,
                    RevolveFeature {
                        regions: self.all_regions(sketch)?,
                        op,
                        merge_scope,
                        merge_scope_set: op != BooleanOp::New,
                        axis: Some(axis),
                        kind: if full {
                            RevolveType::Full
                        } else {
                            RevolveType::Blind
                        },
                        angle,
                        angle_expr: format!("{angle} deg"),
                        ..RevolveFeature::default()
                    },
                )?
            }
            "solid.sweep" => {
                let profile = self.sketch_named(&p["sketch"])?;
                let path = self.sketch_named(&p["path_sketch"])?;
                let (op, merge_scope) = self.scope(p)?;
                let before = self.ids();
                let id = self.add(
                    "Sweep",
                    FeatureKind::Sweep(SweepFeature {
                        regions: self.all_regions(profile)?,
                        path: vec![PathRef::Sketch(path)],
                        op,
                        merge_scope,
                        ..SweepFeature::default()
                    }),
                )?;
                self.made(p, id, &before)?;
                id
            }
            "solid.loft" => {
                let mut profiles = Vec::new();
                for s in p["sections"].as_array().into_iter().flatten() {
                    let sketch = self.sketch_named(&s["sketch"])?;
                    profiles.push(LoftProfile::Regions {
                        sketch,
                        regions: self.all_regions(sketch)?,
                    });
                }
                let (op, merge_scope) = self.scope(p)?;
                let before = self.ids();
                let id = self.add(
                    "Loft",
                    FeatureKind::Loft(LoftFeature {
                        profiles,
                        op,
                        merge_scope,
                        ..LoftFeature::default()
                    }),
                )?;
                self.made(p, id, &before)?;
                id
            }
            "solid.fillet" if p["type"].as_str() == Some("variable") => self.variable_fillet(p)?,
            // A pick names one edge of SolidCraft's; cadrs may have that edge in several
            // pieces, so the round follows the tangent chain.
            "solid.fillet" => {
                return self.feature(&json!({
                    "op": "fillet", "name": p["name"], "edges": picks(&p["edges"]),
                    "radius": p["radius"], "tangent_chain": true,
                }));
            }
            "solid.chamfer" if p.get("distance2").is_some() => self.two_distance_chamfer(p)?,
            "solid.chamfer" => {
                return self.feature(&json!({
                    "op": "chamfer", "name": p["name"], "type": "equal_distance",
                    "edges": picks(&p["edges"]), "distance": p["distance"],
                    "tangent_chain": true,
                }));
            }
            // No face removed: a closed void inside.
            "solid.shell" if p["faces"].as_array().is_none_or(Vec::is_empty) => {
                let t = num("thickness")?;
                self.add(
                    "Shell",
                    FeatureKind::Shell(ShellFeature {
                        faces: Vec::new(),
                        hollow: true,
                        parts: vec![self.body(&p["body"])?],
                        thickness: t,
                        thickness_expr: format!("{t} mm"),
                        ..ShellFeature::default()
                    }),
                )?
            }
            "solid.shell" => {
                return self.feature(&json!({
                    "op": "shell", "name": p["name"], "faces_removed": picks(&p["faces"]),
                    "inside_thickness": p["thickness"],
                }));
            }
            "solid.draft" => {
                let neutral = MirrorPlane::Plane(self.plane_ref(&p["neutral"])?);
                let faces = self.faces_of(&picks(&p["faces"]))?;
                let a = num("angle")?;
                // The sides lean in from the neutral plane: the way round that takes material.
                self.better(
                    "Draft",
                    |flip| {
                        FeatureKind::Draft(DraftFeature {
                            neutral: Some(neutral),
                            faces: faces.clone(),
                            angle: a,
                            angle_expr: format!("{a} deg"),
                            flip,
                            ..DraftFeature::default()
                        })
                    },
                    |parts| crate::oracle::measure(parts, crate::Pick::Solids).volume,
                )?
            }
            "solid.offset_face" => {
                let d = num("distance")?;
                self.add(
                    "Move face",
                    FeatureKind::DirectEdit(DirectEditFeature {
                        kind: DirectEditKind::MoveFace,
                        faces: self.faces_of(&picks(&p["faces"]))?,
                        distance: d,
                        distance_expr: format!("{d} mm"),
                    }),
                )?
            }
            "solid.combine" => {
                let before = self.ids();
                self.feature(&json!({
                    "op": "combine", "name": p["name"], "operation": p["operation"],
                    "target": p["target"], "tools": p["tools"],
                }))?;
                // The joined body keeps the target's name, whichever part it is now.
                let now = self.ids();
                if let (Some(n), Some(fresh)) = (
                    p["target"].as_str(),
                    now.iter().find(|x| !before.contains(x)),
                ) && !now.contains(&self.body(&p["target"])?)
                {
                    self.bodies.insert(n.to_string(), *fresh);
                }
                return Ok(());
            }
            "solid.split_body" => {
                let name = p["body"].as_str().unwrap_or("").to_string();
                let body = self.body(&p["body"])?;
                let pl = &p["plane"];
                let (plane, _) = self.cadrs_plane(point(&pl["origin"])?, point(&pl["normal"])?)?;
                let before = self.ids();
                let id = self.add(
                    "Split",
                    FeatureKind::Split(SplitFeature {
                        parts: vec![body],
                        tool: Some(SplitToolRef::Plane(plane)),
                        ..SplitFeature::default()
                    }),
                )?;
                // SolidCraft's names: the body's own, then "<name> (1)", …
                let now: Vec<PartId> = self.parts(id)?.iter().map(|x| x.id).collect();
                let mut pieces: Vec<PartId> = now
                    .iter()
                    .filter(|x| !before.contains(x))
                    .copied()
                    .collect();
                if !now.contains(&body) && !pieces.is_empty() {
                    self.bodies.insert(name.clone(), pieces.remove(0));
                }
                for (k, piece) in pieces.into_iter().enumerate() {
                    self.bodies.insert(format!("{name} ({})", k + 1), piece);
                }
                id
            }
            "solid.move" => {
                let parts = p["bodies"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|b| self.body(b))
                    .collect::<R<Vec<_>>>()?;
                let t = match p.get("translate") {
                    Some(by) => {
                        let by = point(by)?;
                        TransformFeature {
                            transform_type: TransformType::TranslateXyz,
                            parts,
                            dx: by[0],
                            dx_expr: format!("{} mm", by[0]),
                            dy: by[1],
                            dy_expr: format!("{} mm", by[1]),
                            dz: by[2],
                            dz_expr: format!("{} mm", by[2]),
                            ..TransformFeature::default()
                        }
                    }
                    None => {
                        let (axis, reversed) = self.axis_ref(
                            p.get("origin").and_then(v3).unwrap_or([0.0; 3]),
                            point(&p["axis"])?,
                        )?;
                        let angle = num("angle")?;
                        TransformFeature {
                            transform_type: TransformType::Rotate,
                            parts,
                            axis: Some(axis),
                            angle,
                            angle_expr: format!("{angle} deg"),
                            flip: reversed,
                            ..TransformFeature::default()
                        }
                    }
                };
                self.add("Transform", FeatureKind::Transform(t))?
            }
            "solid.mirror" => {
                return self.feature(&json!({
                    "op": "mirror", "name": p["name"], "features": p["features"],
                    "plane": p["plane"],
                }));
            }
            "solid.pattern.rectangular" => {
                return self.feature(&json!({
                    "op": "rectangular_pattern", "name": p["name"], "features": p["features"],
                    "direction1": {
                        "axis": p["dir1"], "count": p["count1"], "spacing": p["spacing1"],
                    },
                }));
            }
            "solid.pattern.circular" => {
                let (o, d) = match &p["axis"] {
                    Value::String(s) => (
                        [0.0; 3],
                        match s.as_str() {
                            "X" => [1.0, 0.0, 0.0],
                            "Y" => [0.0, 1.0, 0.0],
                            "Z" => [0.0, 0.0, 1.0],
                            other => return unsupported(format!("pattern axis `{other}`")),
                        },
                    ),
                    a => (
                        a.get("origin").and_then(v3).unwrap_or([0.0; 3]),
                        point(&a["dir"])?,
                    ),
                };
                let (axis, _) = self.axis_ref(o, d)?;
                let angle = num("angle")?;
                if (angle - 360.0).abs() > 1e-9 {
                    return unsupported("a circular pattern over part of a turn");
                }
                let mut pattern = PatternFeature::new(PatternKind::Circular);
                pattern.pattern_type = PatternType::Feature;
                pattern.features = self.feature_list(&p["features"])?;
                pattern.axis = Some(axis);
                pattern.first.count = p["count"].as_u64().unwrap_or(1) as u32;
                pattern.angle = angle;
                pattern.angle_expr = format!("{angle} deg");
                pattern.equal_spacing = true;
                self.add("Pattern", FeatureKind::Pattern(pattern))?
            }
            // `distance` spans the first instance to the last.
            "solid.pattern.path" => {
                let count = p["count"].as_u64().unwrap_or(1);
                let spacing = num("distance")? / (count.max(2) - 1) as f64;
                return self.feature(&json!({
                    "op": "path_pattern", "name": p["name"], "features": p["features"],
                    "path": { "sketch": p["path_sketch"], "curves": p["path"] },
                    "count": count, "spacing": spacing,
                }));
            }
            "solid.thread" => self.thread(p)?,
            other => return unsupported(format!("`{other}`")),
        };
        self.parts(id)?;
        if let Some(n) = p["name"].as_str() {
            self.features.insert(n.to_string(), id);
        }
        Ok(())
    }

    /// A chamfer of two distances: `distance` along the face of each edge that faces up most,
    /// `distance2` along the other (SolidCraft's order).
    fn two_distance_chamfer(&mut self, p: &Value) -> R<FeatureId> {
        let parts = self.parts_now();
        let at = points_of(&p["edges"])?;
        let entities = at
            .iter()
            .map(|q| self.edge(&parts, *q).map(EdgeOrFace::Edge))
            .collect::<R<Vec<_>>>()?;
        let (d1, d2) = (qty(&p["distance"])?, qty(&p["distance2"])?);
        // Where each edge's chamfer ends on its side face: below the pick by `distance2` when
        // its flat face faces up, above it by `distance` when that faces down.
        let mut ends = Vec::new();
        for (q, e) in at.iter().zip(&entities) {
            let EdgeOrFace::Edge(e) = e else { continue };
            let Some(part) = parts.iter().find(|x| x.id == e.part) else {
                continue;
            };
            let up = part
                .solid
                .edges
                .iter()
                .find(|x| x.name == e.edge)
                .into_iter()
                .flat_map(|x| x.name.faces.iter())
                .filter_map(|n| part.solid.face(n)?.plane)
                .map(|pl| unit(cross(pl.u, pl.v))[2])
                .find(|z| z.abs() > 1.0 - 1e-9);
            match up {
                Some(z) if z > 0.0 => ends.push([q[0], q[1], q[2] - d2]),
                Some(_) => ends.push([q[0], q[1], q[2] + d1]),
                None => {}
            }
        }
        self.better(
            "Chamfer",
            |flip| {
                FeatureKind::Chamfer(ChamferFeature {
                    entities: entities.clone(),
                    kind: ChamferType::TwoDistances,
                    distance: d1,
                    distance_expr: format!("{d1} mm"),
                    distance2: d2,
                    distance2_expr: format!("{d2} mm"),
                    flip,
                    ..ChamferFeature::default()
                })
            },
            |parts| {
                ends.iter()
                    .map(|q| {
                        parts
                            .iter()
                            .flat_map(|x| x.solid.edges.iter())
                            .map(|e| e.distance(*q))
                            .fold(f64::INFINITY, f64::min)
                    })
                    .sum()
            },
        )
    }

    /// A fillet whose radius runs along its loop of edges: `radius` at `start`, each `mid`
    /// `[fraction of the loop, radius]` on the way, `radius2` back at the end, straight between.
    fn variable_fillet(&mut self, p: &Value) -> R<FeatureId> {
        let parts = self.parts_now();
        let mut edges = Vec::new();
        for q in points_of(&p["edges"])? {
            let e = self.edge(&parts, q)?;
            let part = parts.iter().find(|x| x.id == e.part).unwrap();
            let pts = part
                .solid
                .edges
                .iter()
                .find(|x| x.name == e.edge)
                .unwrap()
                .points
                .clone();
            if edges
                .iter()
                .all(|(x, _): &(EdgeRef, Vec<V3>)| x.edge != e.edge)
            {
                edges.push((e, pts));
            }
        }
        let (r1, r2) = (qty(&p["radius"])?, qty(&p["radius2"])?);
        let mut law = vec![(0.0, r1)];
        for m in p["mid"].as_array().into_iter().flatten() {
            law.push((qty(&m[0])?, qty(&m[1])?));
        }
        law.push((1.0, r2));
        let radius = |u: f64| {
            let k = law
                .windows(2)
                .position(|w| u <= w[1].0)
                .unwrap_or(law.len() - 2);
            let ((u0, a), (u1, b)) = (law[k], law[k + 1]);
            a + (b - a) * ((u - u0) / (u1 - u0).max(1e-300)).clamp(0.0, 1.0)
        };
        // The loop from `start`: the edge it is on first, then each edge that carries on from
        // the last one's end, turned to run the same way.
        let start = p.get("start").and_then(v3).unwrap_or(edges[0].1[0]);
        let first = (0..edges.len())
            .min_by(|a, b| {
                let gap = |k: &usize| {
                    edges[*k]
                        .1
                        .windows(2)
                        .map(|w| point_segment(start, w[0], w[1]))
                        .fold(f64::INFINITY, f64::min)
                };
                gap(a).total_cmp(&gap(b))
            })
            .unwrap();
        let mut chain = vec![(first, false)];
        let mut end = *edges[first].1.last().unwrap();
        while chain.len() < edges.len() {
            let next = (0..edges.len())
                .filter(|k| chain.iter().all(|(c, _)| c != k))
                .find_map(|k| {
                    let (a, b) = (edges[k].1[0], *edges[k].1.last().unwrap());
                    if norm(sub(a, end)) < 1e-6 {
                        Some((k, false, b))
                    } else if norm(sub(b, end)) < 1e-6 {
                        Some((k, true, a))
                    } else {
                        None
                    }
                });
            let Some((k, turned, far)) = next else {
                return unsupported("a variable fillet of edges that don't form one loop");
            };
            chain.push((k, turned));
            end = far;
        }
        let total: f64 = edges.iter().map(|(_, pts)| length(pts)).sum();
        let from = along(&edges[first].1, start);
        let mut x = FilletFeature {
            entities: edges.iter().map(|(e, _)| EdgeOrFace::Edge(*e)).collect(),
            size: r1,
            size_expr: format!("{r1} mm"),
            variable: true,
            smooth_transition: false,
            ..FilletFeature::default()
        };
        let mut run = -from;
        for (k, turned) in chain {
            let (e, pts) = &edges[k];
            let l = length(pts);
            // A place on this edge (a length from its own start) as a fraction of the loop.
            let u = |s: f64| {
                let s = if turned { l - s } else { s };
                ((run + s) / total).rem_euclid(1.0)
            };
            let mut at_vertex = |s: f64, me: &Self| {
                let q = if s == 0.0 {
                    pts[0]
                } else {
                    *pts.last().unwrap()
                };
                if let Ok(vertex) = me.vertex(&parts, q)
                    && x.vertices.iter().all(|v| v.vertex.vertex != vertex.vertex)
                {
                    let radius = radius(u(s));
                    x.vertices.push(VertexRadius {
                        vertex,
                        radius,
                        expr: format!("{radius} mm"),
                    });
                }
            };
            at_vertex(0.0, self);
            at_vertex(l, self);
            // The law's corners that fall inside this edge.
            for (lu, radius) in &law {
                let s = (lu * total - run).rem_euclid(total);
                let s = if turned { l - s } else { s };
                if s > 1e-9 * l && s < l * (1.0 - 1e-9) {
                    x.edge_points.push(EdgePoint {
                        edge: *e,
                        location: s / l,
                        radius: *radius,
                        expr: format!("{radius} mm"),
                    });
                }
            }
            run += l;
        }
        self.add("Fillet", FeatureKind::Fillet(x))
    }

    /// A modelled thread on the cylinder picked at `face`: from the circular edge at `from`
    /// over `length`, else from the cylinder's upper end over all of it.
    fn thread(&mut self, p: &Value) -> R<FeatureId> {
        if p["modeled"].as_bool() == Some(false) {
            return unsupported("a cosmetic thread");
        }
        let name = p["designation"].as_str().unwrap_or("");
        let sizes = name
            .strip_prefix('M')
            .and_then(|s| s.split_once('x'))
            .and_then(|(d, pitch)| Some((d.parse::<f64>().ok()?, pitch.parse::<f64>().ok()?)));
        let Some((diameter, pitch)) = sizes else {
            return unsupported(format!("thread `{name}`"));
        };
        let parts = self.parts_now();
        let pick = point(&p["face"])?;
        let (edge, end, length) = match p.get("from") {
            Some(from) => (
                self.edge(&parts, point(from)?)?,
                ThreadEnd::Blind,
                qty(&p["length"])?,
            ),
            None => {
                let top = parts
                    .iter()
                    .flat_map(|part| part.solid.edges.iter().map(move |e| (part, e)))
                    .filter(|(_, e)| {
                        e.circle.is_some_and(|c| {
                            (c.radius - diameter / 2.0).abs() < 1e-6
                                && c.normal[2].abs() > 1.0 - 1e-9
                                && (norm([pick[0] - c.center[0], pick[1] - c.center[1], 0.0])
                                    - c.radius)
                                    .abs()
                                    < 1e-6
                        })
                    })
                    .max_by(|a, b| a.1.points[0][2].total_cmp(&b.1.points[0][2]));
                let Some((part, e)) = top else {
                    return failed(format!("no end of the cylinder at {pick:?}"));
                };
                (
                    EdgeRef {
                        part: part.id,
                        edge: e.name,
                        seed: e.points[0],
                    },
                    ThreadEnd::Full,
                    0.0,
                )
            }
        };
        self.add(
            "Thread",
            FeatureKind::Thread(ThreadFeature {
                edge: Some(edge),
                size: format!("M{diameter}"),
                pitch: name.to_string(),
                end,
                length,
                length_expr: format!("{length} mm"),
                custom: true,
                diameter,
                diameter_expr: format!("{diameter} mm"),
                custom_pitch: pitch,
                custom_pitch_expr: format!("{pitch} mm"),
                ..ThreadFeature::default()
            }),
        )
    }
}

fn point_segment(p: V3, a: V3, b: V3) -> f64 {
    let d = sub(b, a);
    let t = (dot(sub(p, a), d) / dot(d, d).max(1e-300)).clamp(0.0, 1.0);
    norm(sub(p, add(a, scale(d, t))))
}
