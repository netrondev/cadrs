//! [`Kernel`] for [`ProtocolKernel`]: each operation as the protocol's, each query from the
//! adapter or the mirror.

use std::f64::consts::{PI, TAU};

use nalgebra::{Matrix3, Point2, Point3, Unit, Vector3};
use serde_json::{Value, json};

use super::outline::{self, Axes};
use super::trace::{Place, Trace};
use super::{ProtocolKernel, lock, one, point, rows};
use crate::exchange::{ExchangeFormat, ExportInstance, ImportedModel};
use crate::native::curve::Curve;
use crate::native::math::{Affine, P2, P3, V3};
use crate::native::profile::{self, Region2, Src};
use crate::native::surface::Surface;
use crate::native::sweep::path;
use crate::native::tol;
use crate::*;

/// The faces and edges a blend is about.
type Pairs = (Vec<EdgeId>, Vec<f64>);

impl ProtocolKernel {
    fn one_body(&self, body: BodyId, history: History) -> OpResult {
        OpResult {
            bodies: vec![body],
            history,
        }
    }

    /// The result `body` with the history `trace` works out; the body released if it can't.
    fn traced(
        &mut self,
        body: BodyId,
        trace: impl FnOnce(&NativeSession) -> Result<Trace>,
    ) -> Result<OpResult> {
        match trace(&self.mirror).and_then(|t| t.history(&self.mirror)) {
            Ok(h) => {
                let r = self.one_body(body, h);
                self.mirror.carry_colors(&r);
                Ok(r)
            }
            Err(e) => {
                self.release(body);
                Err(e)
            }
        }
    }

    /// The operation `function` on `body`, its faces kept but for what `trace` explains.
    fn changed(
        &mut self,
        function: &'static str,
        body: BodyId,
        fields: Value,
        trace: impl FnOnce(&NativeSession, Trace) -> Result<Trace>,
    ) -> Result<OpResult> {
        let made = self.make(function, &[body], &|s| {
            let mut f = fields.clone();
            f["s"] = s[0].into();
            f
        })?;
        let reach = self.reach();
        self.traced(made, |k| trace(k, Trace::kept(k, &[body], made, reach)?))
    }

    /// A blend of the chains of `edges`.
    fn blended(
        &mut self,
        function: &'static str,
        body: BodyId,
        edges: &[EdgeId],
        fields: Value,
    ) -> Result<OpResult> {
        let mut all: Vec<EdgeId> = self.chains(body, edges)?.concat();
        all.sort_unstable_by_key(|e| e.0);
        all.dedup();
        self.changed(function, body, fields, |k, t| t.blends(k, body, &all))
    }

    fn edge_info(&self, body: BodyId, edge: EdgeId) -> Result<EdgeInfo> {
        self.mirror
            .edges(body)?
            .into_iter()
            .find(|e| e.id == edge)
            .ok_or_else(|| KernelError::InvalidParameter(format!("unknown {edge:?}")))
    }

    /// The edges' middles, which name them.
    fn edge_points(&self, body: BodyId, edges: &[EdgeId]) -> Result<Vec<[f64; 3]>> {
        edges
            .iter()
            .map(|e| Ok(outline::at(&self.edge_info(body, *e)?.mid)))
            .collect()
    }

    /// A blend of `edges` alone, where the adapter's run on along their chains: the same only
    /// where the chains hold no other edge.
    fn chains_within(&self, body: BodyId, edges: &[EdgeId]) -> Result<()> {
        let all = self.chains(body, edges)?;
        if all.iter().flatten().all(|e| edges.contains(e)) {
            Ok(())
        } else {
            Err(KernelError::Unsupported(
                "a blend that stops where its edge runs on smoothly",
            ))
        }
    }

    /// A fillet's section and size, where its other options ask for what the protocol's fillets
    /// do.
    fn plain_fillet(
        &self,
        body: BodyId,
        edges: &[EdgeId],
        spec: &FilletSpec,
    ) -> Result<(FilletProfile, FilletSize)> {
        let FilletSpec {
            size,
            allow_overflow,
            profile,
            propagate,
            ride_rims,
        } = *spec;
        if !allow_overflow {
            return Err(KernelError::Unsupported("a fillet with overflow off"));
        }
        if ride_rims {
            return Err(KernelError::Unsupported("a fillet that rides a face's rim"));
        }
        if !propagate {
            self.chains_within(body, edges)?;
        }
        Ok((profile, size))
    }

    /// Whether three of the `edges` or more meet at a corner.
    fn meet_at_a_corner(&self, body: BodyId, edges: &[EdgeId]) -> Result<bool> {
        let of_them = |v: &VertexInfo| v.edges.iter().filter(|e| edges.contains(e)).count();
        Ok(self.mirror.vertices(body)?.iter().any(|v| of_them(v) > 2))
    }

    /// One edge for each chain of `edges`, with the size `sizes` gives it: every edge of a chain
    /// must be there, at one size.
    fn one_a_chain(&self, body: BodyId, edges: &[EdgeId], sizes: &[f64]) -> Result<Pairs> {
        self.chains_within(body, edges)?;
        let size = |e: &EdgeId| edges.iter().zip(sizes).find(|x| x.0 == e).map(|x| *x.1);
        let mut out: Pairs = Default::default();
        let mut seen: Vec<EdgeId> = Vec::new();
        for (e, chain) in edges.iter().zip(self.chains(body, edges)?) {
            if seen.contains(e) {
                continue;
            }
            let own = size(e);
            if chain.iter().any(|c| size(c) != own) {
                return Err(KernelError::Unsupported(
                    "blends of different sizes along one smooth chain of edges",
                ));
            }
            seen.extend(chain);
            out.0.push(*e);
            out.1.extend(own);
        }
        Ok(out)
    }

    /// A body moved by `m`: the adapter moves its solid, and the mirror is moved with it, so the
    /// faces and edges keep their ids. (A body the adapter has not been sent yet is not sent for
    /// this: its mirror, moved, is what it will be sent. Nor is one whose motion the adapter
    /// doesn't make.)
    fn placed(
        &mut self,
        body: BodyId,
        m: &Affine,
        mirror: impl Fn(&mut NativeSession) -> Result<OpResult>,
    ) -> Result<OpResult> {
        let held = lock(&self.held).get(&body).cloned();
        let Some(held) = held.filter(|h| self.worker.holds(h)) else {
            return mirror(&mut self.mirror);
        };
        // A similarity is the protocol's `transform`.
        let square = m.m.transpose() * m.m;
        let scale2 = square.trace() / square.nrows() as f64;
        let similar = (square - Matrix3::identity() * scale2).norm() <= tol::REL * scale2;
        let function = if similar { "transform" } else { "affine" };
        let matrix = rows(m);
        let made = self.settled(|k| {
            let held = if k.worker.holds(&held) {
                held.clone()
            } else {
                k.solid(body)?
            };
            let fields = |s: &[u64]| json!({"s": s[0], "matrix": matrix});
            one(function, k.worker.make(function, &[&held], &fields)?)
        });
        let made = match made {
            Err(KernelError::Unsupported(_)) => return mirror(&mut self.mirror),
            made => made?,
        };
        let r = mirror(&mut self.mirror)?;
        let id = r.bodies[0];
        if let Err(e) = self.settled(|k| k.agree(id, &made, k.measure("volume", &made)?)) {
            self.mirror.release(id);
            return Err(e);
        }
        lock(&self.held).insert(id, std::sync::Arc::new(made));
        Ok(r)
    }

    /// The profile's regions, validated, for a solid (a thin wall's are the bands along its
    /// curves), and the flat faces drawn with them, as their mirrors outline them.
    fn solid_regions(
        &self,
        profile: &Profile,
        kind: BodyKind,
        faces: &[FaceInput],
    ) -> Result<Vec<Region2>> {
        let mut regions = match kind {
            BodyKind::Solid => profile::regions(profile)?,
            BodyKind::Thin { .. } if !faces.is_empty() => {
                return Err(KernelError::Unsupported("a thin feature along a face"));
            }
            BodyKind::Thin { left, right } => {
                profile::regions(&thin::thin_profile(profile, left, right)?)?
            }
            BodyKind::Surface => return Err(KernelError::Unsupported("a surface body")),
        };
        for input in faces {
            let face = crate::native::features::face_as_profile(&self.mirror, profile, input)?;
            regions.push(Region2 {
                outer: face.outer,
                holes: face.holes,
                source: input.source,
            });
        }
        if regions.is_empty() {
            return Err(KernelError::InvalidProfile("no regions".into()));
        }
        Ok(regions)
    }

    /// How far along `dir` from `o` an extrude's end lies.
    fn extrude_end(&self, end: ExtrudeEnd, o: &P3, dir: &V3, scene: &[BodyId]) -> Result<f64> {
        match end {
            ExtrudeEnd::Blind(d) => Ok(d),
            ExtrudeEnd::UpToVertex { point, offset } => Ok((point - o).dot(dir) - offset),
            ExtrudeEnd::ThroughAll => {
                let mut far = f64::NEG_INFINITY;
                for &b in scene {
                    far = far.max(self.mirror.extent_along(b, o, dir)?.1);
                }
                if far > 0.0 {
                    return Ok(far);
                }
                Err(KernelError::InvalidParameter(
                    "Through all: no part lies in the extrude direction".into(),
                ))
            }
            ExtrudeEnd::UpToFace { body, face, offset } => {
                let faces = self.mirror.faces(body)?;
                let plane = faces
                    .iter()
                    .find(|f| f.id == face)
                    .ok_or_else(|| KernelError::InvalidParameter(format!("unknown {face:?}")))?
                    .plane
                    .filter(|p| p.normal.cross(dir).norm() < tol::ANGULAR);
                match plane {
                    Some(p) => Ok((p.origin - o).dot(dir) - offset),
                    None => Err(KernelError::Unsupported(
                        "an extrude up to a face not square to it",
                    )),
                }
            }
            ExtrudeEnd::UpToNext { .. } | ExtrudeEnd::UpToPart { .. } => {
                Err(KernelError::Unsupported("an extrude up to a part"))
            }
        }
    }

    /// `regions` of `plane` swept along its normal from `from` to `to` (along `dir`, the normal
    /// or its opposite; `from < to`).
    fn prism(
        &mut self,
        plane: &Plane,
        regions: &[Region2],
        dir: V3,
        (from, to): (f64, f64),
    ) -> Result<OpResult> {
        if !(to > from) {
            return Err(KernelError::InvalidParameter(
                "the extrude's end is behind its start (try the opposite direction)".into(),
            ));
        }
        let n = plane.normal.into_inner();
        let up = dir.dot(&n) > 0.0;
        let low = if up { from } else { -to };
        let axes = Axes {
            o: plane.origin + n * low,
            x: plane.x_dir.into_inner(),
            y: plane.y_dir().into_inner(),
        };
        let height = to - from;
        let drawn: Vec<Region2> = regions
            .iter()
            .map(|r| outline::drawn(r, plane, &axes))
            .collect();
        let requests = drawn
            .iter()
            .map(|r| {
                Ok(json!({
                    "frame": axes.json(),
                    "profile": outline::profile_json(r, false)?,
                    "height": height,
                }))
            })
            .collect::<Result<Vec<_>>>()?;
        let made = self.make_union("extrude", &requests)?;
        let reach = self.reach();
        let section = |up: f64| Axes {
            o: axes.o + axes.z() * up,
            ..axes
        };
        let mut ends = [section(0.0), section(height)];
        if !up {
            ends.reverse();
        }
        self.traced(made, |k| {
            let back = |p: &P3| {
                let at = axes.local(p).xy().into();
                vec![Place { at, segment: None }]
            };
            let middle = [(None, section(0.5 * height))];
            Trace::new(k, &[], made)?.swept(k, &drawn, Some(ends), &middle, &back, reach)
        })
    }

    /// `regions` of `plane`, which holds `axis`, turned about it from `from` to `to` (radians)
    /// while rising `rise` a radian.
    fn turned(
        &mut self,
        function: &'static str,
        plane: &Plane,
        regions: &[Region2],
        axis: &Axis,
        (from, to): (f64, f64),
        rise: f64,
    ) -> Result<OpResult> {
        let (z, n) = (axis.dir.into_inner(), plane.normal.into_inner());
        if z.dot(&n).abs() > tol::ANGULAR
            || (axis.origin - plane.origin).dot(&n).abs() > tol::point()
        {
            return Err(KernelError::Unsupported(
                "a revolve about an axis off the sketch plane",
            ));
        }
        let angle = to - from;
        let whole = angle >= TAU - tol::ANGULAR && rise == 0.0;
        // Each region drawn out from the axis (x) and along it (y), on the side it lies on.
        let side = z.cross(&n).normalize();
        let mut drawn = Vec::new();
        let mut requests = Vec::new();
        for r in regions {
            let section = |x: V3| Axes {
                o: axis.origin,
                x,
                y: z,
            };
            let mut axes = section(side);
            let mut placed = outline::drawn(r, plane, &axes);
            // (The region's own point farthest from the axis says which side.)
            let far = |r: &Region2| {
                r.outer
                    .iter()
                    .flat_map(|p| [p.start().x, p.at(0.5).x])
                    .fold(0.0f64, |m, x| if x.abs() > m.abs() { x } else { m })
            };
            if far(&placed) < 0.0 {
                axes = section(-side);
                placed = outline::drawn(r, plane, &axes);
            }
            let start = nalgebra::Rotation3::from_axis_angle(&axis.dir, from) * axes.x;
            let frame = Axes {
                o: axis.origin,
                x: start,
                y: z.cross(&start),
            };
            let mut request = json!({
                "frame": frame.json(),
                "profile": outline::profile_json(&placed, true)?,
                "angle": if whole { TAU } else { angle },
            });
            if function == "screw" {
                request["rise"] = rise.into();
            }
            requests.push(request);
            drawn.push((frame, placed));
        }
        let made = self.make_union(function, &requests)?;
        let reach = self.reach();
        self.traced(made, |k| {
            let mut t = Trace::new(k, &[], made)?;
            for (frame, region) in &drawn {
                let back = |p: &P3| {
                    let q = frame.local(p);
                    let out = q.xy().norm();
                    // Every turn that could have carried the profile here.
                    let first = q.y.atan2(q.x).rem_euclid(TAU);
                    let turns = (angle / TAU).ceil() as usize;
                    let mut places = Vec::new();
                    for turn in 0..=turns {
                        // (A point on the starting plane may come out a hair under a turn.)
                        let phi = first + TAU * (turn as f64 - 1.0);
                        let slack = reach / out.max(reach);
                        if phi >= -slack && phi <= angle + slack {
                            places.push(Place {
                                at: P2::new(out, q.z - rise * phi),
                                segment: None,
                            });
                        }
                    }
                    places
                };
                // (The profile's y runs along the axis.)
                let section = |phi: f64| Axes {
                    o: frame.o + z * (rise * phi),
                    x: frame.x * phi.cos() + frame.y * phi.sin(),
                    y: z,
                };
                let ends = (!whole).then(|| [section(0.0), section(angle)]);
                let middle = [(None, section(0.5 * angle))];
                let regions = std::slice::from_ref(region);
                t = t.swept(k, regions, ends, &middle, &back, reach)?;
            }
            Ok(t)
        })
    }

    /// A sweep along one line or spline (`twist` in all), or along lines and arcs of one plane.
    fn piped(&mut self, profile: &Profile, spec: &SweepSpec, twist: f64) -> Result<OpResult> {
        let SweepSpec {
            body,
            path,
            control,
            faces,
            // (No path with a sharp corner gets past here.)
            corners: _,
        } = spec;
        if *control != SweepControl::None {
            return Err(KernelError::Unsupported("a sweep with a profile control"));
        }
        let regions = self.solid_regions(profile, *body, faces)?;
        let plane = &profile.plane;
        let n = plane.normal.into_inner();
        let (mut segs, _) = path::chain(path::path_segments(&self.mirror, path)?)?;
        let starts = |s: &path::Seg| {
            (s.start() - plane.origin).dot(&n).abs() <= tol::point()
                && s.dir(0.0).cross(&n).norm() <= tol::ANGULAR_POINT
        };
        if !starts(&segs[0]) {
            segs.reverse();
            segs.iter_mut().for_each(|s| *s = s.reversed());
        }
        if !starts(&segs[0]) {
            return Err(KernelError::Unsupported(
                "a sweep whose profile is not square to its path's start",
            ));
        }
        let z = segs[0].dir(0.0);
        let frame = |x: V3| Axes {
            o: segs[0].start(),
            x,
            y: z.cross(&x),
        };
        let smooth = segs
            .windows(2)
            .all(|w| w[0].dir(1.0).cross(&w[1].dir(0.0)).norm() <= tol::ANGULAR_POINT);
        if !smooth {
            return Err(KernelError::Unsupported("a sweep round a sharp corner"));
        }
        let round = |s: &path::Seg| matches!(s.c, Curve::Circle { .. });
        let straight = |s: &path::Seg| matches!(s.c, Curve::Line { .. });
        let reach = self.reach();
        if twist == 0.0 && segs.iter().all(|s| round(s) || straight(s)) {
            // Toward the first bend's centre; every bend must turn that way from there on.
            let centre = |s: &path::Seg| match s.c {
                Curve::Circle { c, .. } => Some((c - s.start()).normalize()),
                _ => None,
            };
            // (That way at the bend is that way at the start: nothing turns before it.)
            let toward = segs.iter().find_map(&centre);
            let axes = frame(toward.unwrap_or(plane.x_dir.into_inner()));
            let mut at = axes;
            let mut pieces: Vec<(Axes, Bend)> = Vec::new();
            let mut steps = Vec::new();
            for s in &segs {
                let bend = match (&s.c, centre(s)) {
                    (Curve::Circle { r, .. }, Some(x)) => {
                        if (x - at.x).norm() > tol::ANGULAR_POINT {
                            return Err(KernelError::Unsupported(
                                "a sweep whose bends turn different ways",
                            ));
                        }
                        let angle = s.t1 - s.t0;
                        steps.push(json!({"arc": {"radius": r, "angle": angle}}));
                        Bend {
                            radius: Some(*r),
                            run: angle,
                        }
                    }
                    _ => {
                        steps.push(json!({"line": s.length()}));
                        Bend {
                            radius: None,
                            run: s.length(),
                        }
                    }
                };
                pieces.push((at, bend));
                at = bend.after(bend.run, &at);
            }
            let drawn: Vec<Region2> = regions
                .iter()
                .map(|r| outline::drawn(r, plane, &axes))
                .collect();
            let requests = drawn
                .iter()
                .map(|r| {
                    let profile = outline::profile_json(r, false)?;
                    Ok(json!({"frame": axes.json(), "profile": profile, "path": steps}))
                })
                .collect::<Result<Vec<_>>>()?;
            let made = self.make_union("sweep", &requests)?;
            return self.traced(made, |k| {
                // (A path of one piece has no pieces to number.)
                let segment = |i: usize| (pieces.len() > 1).then_some(i as u32);
                let back = |p: &P3| {
                    let mut out = Vec::new();
                    for (i, (axes, bend)) in pieces.iter().enumerate() {
                        let (q, at, run) = bend.back(&axes.local(p));
                        if at >= -reach && at <= run + reach {
                            out.push(Place {
                                at: q,
                                segment: segment(i),
                            });
                        }
                    }
                    out
                };
                let middles: Vec<_> = pieces
                    .iter()
                    .enumerate()
                    .map(|(i, (axes, bend))| (segment(i), bend.after(0.5 * bend.run, axes)))
                    .collect();
                // (`at` is the frame the last piece ended in.)
                let ends = Some([axes, at]);
                Trace::new(k, &[], made)?.swept(k, &drawn, ends, &middles, &back, reach)
            });
        }
        let [s] = &segs[..] else {
            return Err(KernelError::Unsupported(
                "a sweep along splines joined to other curves",
            ));
        };
        let spline = match &s.c {
            Curve::Circle { .. } | Curve::Ellipse { .. } => {
                return Err(KernelError::Unsupported("a twisted sweep round an arc"));
            }
            c => c.to_nurbs(s.t0, s.t1).clamped(),
        };
        let spline = if s.rev { spline.reversed() } else { spline };
        if spline.is_rational() {
            return Err(KernelError::Unsupported("a sweep along a rational spline"));
        }
        let axes = frame(plane.x_dir.into_inner());
        let ctrl: Vec<[f64; 3]> = spline
            .cps
            .iter()
            .map(|h| outline::along(&axes.local(&crate::native::nurbs::dehom(h))))
            .collect();
        let path = json!({"degree": spline.degree, "knots": spline.knots, "ctrl": ctrl});
        let drawn: Vec<Region2> = regions
            .iter()
            .map(|r| outline::drawn(r, plane, &axes))
            .collect();
        let requests = drawn
            .iter()
            .map(|r| {
                let profile = outline::profile_json(r, false)?;
                Ok(json!({"frame": axes.json(), "profile": profile, "path": path, "twist": twist}))
            })
            .collect::<Result<Vec<_>>>()?;
        let made = self.make_union("sweep_path", &requests)?;
        // (How the profile stands at the end depends on the path's frame: the end's plane is
        // known, the outline in it is not.)
        let square = crate::native::math::Frame::from_z(s.end(), s.dir(1.0));
        let end = Axes {
            o: square.o,
            x: square.x,
            y: square.y,
        };
        self.traced(made, |k| {
            Trace::new(k, &[], made)?.through(k, (&axes, &drawn), (&end, None), reach)
        })
    }

    /// The face a two-size chamfer of `edge` takes its first size on.
    fn first_face(&self, body: BodyId, edge: EdgeId, opts: &ChamferOpts) -> Result<[FaceId; 2]> {
        let [Some(a), Some(b)] = self.edge_info(body, edge)?.faces else {
            return Err(KernelError::InvalidParameter(format!(
                "{edge:?} is not between two faces"
            )));
        };
        let named = [a, b].map(|f| opts.first_on.contains(&f));
        let flip = match named {
            [true, false] => false,
            [false, true] => true,
            _ => opts.flip != opts.flipped.contains(&edge),
        };
        Ok(if flip { [b, a] } else { [a, b] })
    }

    /// Whether a distance from `edge` means the same along each face beside it (`measure`) as in
    /// a straight line, which is how the protocol takes it.
    fn straight_measure(
        &self,
        body: BodyId,
        edge: EdgeId,
        measure: ChamferMeasure,
    ) -> Result<bool> {
        if measure == ChamferMeasure::Straight {
            return Ok(true);
        }
        let e = self.edge_info(body, edge)?;
        let kinds = self.mirror.face_kinds(body)?;
        Ok(e.faces.iter().flatten().all(|f| match kinds[f.0 as usize] {
            SurfaceKind::Plane => true,
            // (Along a rod's own edge it goes round; across its rim it runs straight.)
            SurfaceKind::Cylinder => e.curve == CurveKind::Circle,
            SurfaceKind::Cone => {
                e.curve == CurveKind::Circle && measure == ChamferMeasure::Tangent
                    || measure == ChamferMeasure::Offset
            }
            _ => measure == ChamferMeasure::Offset,
        }))
    }

    /// Where the contacts of a ball of `radius` lie from the edges, where that is one distance:
    /// between planes, at one angle.
    fn contact_setback(&self, body: BodyId, edges: &[EdgeId], radius: f64) -> Result<f64> {
        let kinds = self.mirror.face_kinds(body)?;
        let b = &self.mirror.entry(body)?.body;
        let mut setback: Option<f64> = None;
        for e in self.chains(body, edges)?.into_iter().flatten() {
            let flat = self
                .edge_info(body, e)?
                .faces
                .iter()
                .flatten()
                .all(|f| kinds[f.0 as usize] == SurfaceKind::Plane);
            let angle = crate::native::fillet::chamfer_angle(b, e.0 as usize).filter(|_| flat);
            let at = angle.map(|a| radius / (0.5 * a).tan());
            let same = |x: f64| setback.is_none_or(|s: f64| (s - x).abs() <= tol::REL * (s + x));
            match at.filter(|x| same(*x)) {
                Some(x) => setback = Some(x),
                None => {
                    return Err(KernelError::Unsupported(
                        "a conic fillet by radius, but between planes at one angle",
                    ));
                }
            }
        }
        setback.ok_or_else(|| KernelError::InvalidParameter("No edges to fillet".into()))
    }
}

type NativeSession = crate::native::NativeKernel;

/// One piece of a swept path: a straight run, or a bend toward its start frame's x.
#[derive(Debug, Clone, Copy)]
struct Bend {
    /// The bend's radius (None: straight).
    radius: Option<f64>,
    /// Its length, or its angle.
    run: f64,
}

impl Bend {
    /// The frame `run` along it (or `run` round it) from its start's, `a`.
    fn after(&self, run: f64, a: &Axes) -> Axes {
        let z = a.z();
        match self.radius {
            None => Axes {
                o: a.o + z * run,
                ..*a
            },
            Some(r) => {
                // (z turns toward x about y.)
                let (sin, cos) = run.sin_cos();
                let x = a.x * cos - z * sin;
                Axes {
                    o: a.o + a.x * r - x * r,
                    x,
                    y: a.y,
                }
            }
        }
    }

    /// The place of the profile that made the point `q` (in the start frame's coordinates), how
    /// far along the path, and the whole of it there (both as lengths at the point's own
    /// distance from the bend's axis).
    fn back(&self, q: &V3) -> (P2, f64, f64) {
        match self.radius {
            None => (P2::new(q.x, q.y), q.z, self.run),
            Some(r) => {
                let (out, up) = (r - q.x, q.z);
                let from_axis = out.hypot(up);
                let turned = up.atan2(out);
                // (The half turn before the start is taken as before it, not after the end.)
                let before = 0.5 * (self.run - TAU);
                let turned = if turned < before {
                    turned + TAU
                } else {
                    turned
                };
                (
                    P2::new(r - from_axis, q.y),
                    turned * from_axis,
                    self.run * from_axis,
                )
            }
        }
    }
}

/// The frame with `z` up at `o`.
fn upright(o: &P3, z: &V3) -> Axes {
    let f = crate::native::math::Frame::from_z(*o, *z);
    Axes {
        o: f.o,
        x: f.x,
        y: f.y,
    }
}

/// Operations the protocol has no function for.
macro_rules! unsupported {
    ($($what:literal: fn $name:ident($($a:ident: $t:ty),* $(,)?) -> $r:ty;)*) => {$(
        fn $name(&mut self, $($a: $t),*) -> $r {
            let _ = ($($a,)*);
            Err(KernelError::Unsupported($what))
        }
    )*};
}

/// Queries the mirror answers: they name faces and edges, or are asked too often for a round
/// trip.
macro_rules! from_mirror {
    ($(fn $name:ident(&self $(, $a:ident: $t:ty)* $(,)?) -> $r:ty;)*) => {$(
        fn $name(&self $(, $a: $t)*) -> $r {
            Kernel::$name(&self.mirror $(, $a)*)
        }
    )*};
}

/// Readers of files: the mirror reads, and the adapter is sent a solid when an operation first
/// needs it.
macro_rules! into_mirror {
    ($(fn $name:ident(&mut self $(, $a:ident: $t:ty)* $(,)?) -> $r:ty;)*) => {$(
        fn $name(&mut self $(, $a: $t)*) -> $r {
            Kernel::$name(&mut self.mirror $(, $a)*)
        }
    )*};
}

impl Kernel for ProtocolKernel {
    fn name(&self) -> &'static str {
        "protocol"
    }

    fn extrude(&mut self, profile: &Profile, extent: Extent) -> Result<OpResult> {
        let regions = self.solid_regions(profile, BodyKind::Solid, &[])?;
        let n = profile.plane.normal.into_inner();
        let (dir, span) = match extent {
            Extent::Blind(d) => (n * d.signum(), (0.0, d.abs())),
            Extent::Symmetric(d) => (n, (-0.5 * d, 0.5 * d)),
            Extent::TwoSided { forward, backward } => (n, (-backward, forward)),
        };
        self.prism(&profile.plane, &regions, dir, span)
    }

    fn extrude_with(&mut self, profile: &Profile, spec: &ExtrudeSpec) -> Result<OpResult> {
        // (Every spec is taken apart in full, so that an option added to one is an error here,
        // not an option passed over.)
        let ExtrudeSpec {
            body,
            direction,
            start_offset,
            end,
            symmetric,
            second,
            scene,
            faces,
        } = spec;
        let regions = self.solid_regions(profile, *body, faces)?;
        let d = direction.into_inner();
        if d.cross(&profile.plane.normal).norm() > tol::ANGULAR {
            return Err(KernelError::Unsupported("an oblique extrude"));
        }
        let o = profile.plane.origin + d * *start_offset;
        let (forward, backward) = if *symmetric {
            match *end {
                ExtrudeEnd::Blind(t) => (0.5 * t, 0.5 * t),
                ExtrudeEnd::ThroughAll => {
                    // Both ways as far as the farthest part on either side.
                    let far = |dir: &V3| self.extrude_end(*end, &o, dir, scene);
                    let f = match (far(&d), far(&-d)) {
                        (Ok(a), Ok(b)) => a.max(b),
                        (a, b) => a.or(b)?,
                    };
                    (f, f)
                }
                _ => {
                    return Err(KernelError::InvalidParameter(
                        "Symmetric works with Blind and Through all".into(),
                    ));
                }
            }
        } else {
            let forward = self.extrude_end(*end, &o, &d, scene)?;
            let backward = second
                .map(|e| self.extrude_end(e, &o, &-d, scene))
                .transpose()?;
            (forward, backward.unwrap_or(0.0))
        };
        let s = *start_offset;
        self.prism(&profile.plane, &regions, d, (s - backward, s + forward))
    }

    fn revolve(&mut self, profile: &Profile, axis: Axis, angle: f64) -> Result<OpResult> {
        self.revolve_with(profile, &RevolveSpec::solid(axis, Some(angle)))
    }

    fn revolve_with(&mut self, profile: &Profile, spec: &RevolveSpec) -> Result<OpResult> {
        let RevolveSpec {
            body,
            axis,
            full,
            end,
            symmetric,
            second,
            // (Asked only by ends this refuses.)
            scene: _,
            faces,
        } = spec;
        let regions = self.solid_regions(profile, *body, faces)?;
        let turn = |e: RevolveEnd| match e {
            RevolveEnd::Angle(a) => Ok(a),
            _ => Err(KernelError::Unsupported("a revolve up to a face or part")),
        };
        let span = if *full {
            (0.0, TAU)
        } else if *symmetric {
            let half = 0.5 * turn(*end)?.abs();
            (-half, half)
        } else {
            let a = turn(*end)?;
            let b = second.map(turn).transpose()?.map_or(0.0, |b| -b);
            (a.min(b), a.max(b))
        };
        self.turned("revolve", &profile.plane, &regions, axis, span, 0.0)
    }

    fn screw(&mut self, profile: &Profile, spec: &ScrewSpec) -> Result<OpResult> {
        let regions = self.solid_regions(profile, BodyKind::Solid, &[])?;
        let span = (0.0, spec.angle);
        self.turned(
            "screw",
            &profile.plane,
            &regions,
            &spec.axis,
            span,
            spec.rise,
        )
    }

    fn slab(&mut self, spec: &SlabSpec) -> Result<OpResult> {
        let axes = Axes {
            o: spec.origin,
            x: spec.x.into_inner(),
            y: spec.y.into_inner(),
        };
        let fields = json!({
            "frame": axes.json(),
            "size": spec.size,
            "knots_u": spec.knots_u,
            "knots_v": spec.knots_v,
            "heights": spec.heights,
        });
        let made = self.make("slab", &[], &|_| fields.clone())?;
        Ok(self.one_body(made, History::default()))
    }

    fn primitive(&mut self, p: &Primitive) -> Result<OpResult> {
        let (function, fields) = match *p {
            Primitive::Box { min, max } => {
                let frame = upright(&min, &V3::z());
                let frame = Axes {
                    x: V3::x(),
                    y: V3::y(),
                    ..frame
                };
                let size = outline::along(&(max - min));
                ("box", json!({"frame": frame.json(), "size": size}))
            }
            Primitive::Cylinder {
                base,
                axis,
                radius,
                height,
            } => (
                "cylinder",
                json!({"frame": upright(&base, &axis).json(), "radius": radius, "height": height}),
            ),
            Primitive::Cone {
                base,
                axis,
                base_radius,
                top_radius,
                height,
            } => (
                "cone",
                json!({
                    "frame": upright(&base, &axis).json(),
                    "bottom": base_radius,
                    "top": top_radius,
                    "height": height,
                }),
            ),
            Primitive::Sphere {
                center,
                radius,
                axis,
                seam,
            } => {
                let f = crate::native::math::Frame::from_xz(center, *seam, *axis);
                let frame = Axes {
                    o: f.o,
                    x: f.x,
                    y: f.y,
                };
                ("sphere", json!({"frame": frame.json(), "radius": radius}))
            }
            Primitive::Torus {
                center,
                axis,
                major,
                minor,
                spindle,
            } => {
                if minor > major && spindle == Spindle::Solid {
                    return Err(KernelError::Unsupported(
                        "a torus whose tube crosses its axis",
                    ));
                }
                let frame = upright(&center, &axis).json();
                (
                    "torus",
                    json!({"frame": frame, "major": major, "minor": minor}),
                )
            }
        };
        let made = self.make(function, &[], &|_| fields.clone())?;
        Ok(self.one_body(made, History::default()))
    }

    fn sweep_with(&mut self, profile: &Profile, spec: &SweepSpec) -> Result<OpResult> {
        self.piped(profile, spec, 0.0)
    }

    fn sweep_with_law(
        &mut self,
        profile: &Profile,
        spec: &SweepSpec,
        law: &SweepLaw,
    ) -> Result<OpResult> {
        let SweepLaw {
            twist,
            scale,
            // (Only of a sweep that scales.)
            spiral: _,
        } = *law;
        if scale != 1.0 {
            return Err(KernelError::Unsupported("a sweep that scales"));
        }
        self.piped(profile, spec, twist)
    }

    fn path_length(&mut self, path: &[PathCurve]) -> Result<f64> {
        self.mirror.path_length(path)
    }

    fn loft_with(&mut self, spec: &LoftSpec) -> Result<OpResult> {
        let LoftSpec {
            body,
            sections,
            start,
            end,
            source,
        } = spec;
        if [start, end]
            .iter()
            .any(|e| e.condition != LoftCondition::Default)
        {
            return Err(KernelError::Unsupported("a loft with an end condition"));
        }
        if *body != BodyKind::Solid {
            return Err(KernelError::Unsupported("a loft that is not a solid"));
        }
        let profiles = sections
            .iter()
            .map(|s| match s {
                LoftSection::Profile(p) if p.regions.len() == 1 => Ok(p),
                _ => Err(KernelError::Unsupported(
                    "a loft through anything but profiles of one region",
                )),
            })
            .collect::<Result<Vec<_>>>()?;
        let [first, .., last] = profiles[..] else {
            return Err(KernelError::InvalidParameter(
                "A loft needs at least two sections".into(),
            ));
        };
        let n = first.plane.normal.into_inner();
        if profiles
            .iter()
            .any(|p| p.plane.normal.cross(&n).norm() > tol::ANGULAR)
        {
            return Err(KernelError::Unsupported(
                "a loft through sections in planes not parallel",
            ));
        }
        // Up from the first section to the last.
        let o = first.plane.origin;
        let up = (last.plane.origin - o).dot(&n) >= 0.0;
        let y = first.plane.y_dir().into_inner();
        let axes = Axes {
            o,
            x: first.plane.x_dir.into_inner(),
            y: if up { y } else { -y },
        };
        let z = axes.z();
        let mut regions = Vec::new();
        for p in &profiles {
            let region = profile::regions(p)?.remove(0);
            regions.push(outline::drawn(&region, &p.plane, &axes));
        }
        let heights: Vec<f64> = profiles
            .iter()
            .map(|p| (p.plane.origin - o).dot(&z))
            .collect();
        let drawn = regions
            .iter()
            .map(|s| outline::profile_json(s, false))
            .collect::<Result<Vec<_>>>()?;
        let fields = json!({"frame": axes.json(), "profiles": drawn, "heights": heights});
        let made = self.make("loft_through", &[], &|_| fields.clone())?;
        let reach = self.reach();
        // Its faces are named for the loft's own region.
        for s in &mut regions {
            s.source = *source;
            for p in s.outer.iter_mut().chain(s.holes.iter_mut().flatten()) {
                if let Src::Curve { region, .. } = &mut p.src {
                    *region = *source;
                }
            }
        }
        let end = Axes {
            o: o + z * heights[heights.len() - 1],
            ..axes
        };
        let (a, b) = (&regions[..1], &regions[regions.len() - 1..]);
        self.traced(made, |k| {
            Trace::new(k, &[], made)?.through(k, (&axes, a), (&end, Some(b)), reach)
        })
    }

    fn cylindrical_box(&mut self, spec: &CylindricalBox) -> Result<OpResult> {
        let (ri, ro, l) = (spec.inner_radius, spec.outer_radius, spec.length);
        if !(ri > 0.0 && ro > ri && l > 0.0 && spec.end_angle > spec.start_angle) {
            return Err(KernelError::InvalidParameter(
                "A cylindrical box needs a length, an inside radius and an angle above zero, and \
                 its outside radius above its inside one"
                    .into(),
            ));
        }
        let z = spec.frame.normal.into_inner();
        let (sin, cos) = spec.start_angle.sin_cos();
        let radial = spec.frame.x_dir.into_inner() * cos + spec.frame.y_dir().into_inner() * sin;
        let plane = Plane {
            origin: spec.frame.origin,
            x_dir: Unit::new_normalize(radial),
            normal: Unit::new_normalize(radial.cross(&z)),
        };
        let corners = [(ri, 0.0), (ro, 0.0), (ro, l), (ri, l)].map(|(x, y)| Point2::new(x, y));
        let sides = corners.iter().zip(corners.iter().cycle().skip(1));
        let curves = sides
            .map(|(a, b)| Curve2::Line {
                a: *a,
                b: *b,
                source: None,
            })
            .collect();
        let section = Region {
            outer: Loop { curves },
            holes: Vec::new(),
            source: Some(0),
        };
        let axis = Axis {
            origin: spec.frame.origin,
            dir: spec.frame.normal,
        };
        let angle = (spec.end_angle - spec.start_angle).min(TAU);
        self.revolve(&Profile::new(plane, vec![section]), axis, angle)
    }

    fn split(&mut self, body: BodyId, tool: &SplitTool, source: u64) -> Result<OpResult> {
        let SplitTool::Plane(plane) = tool else {
            return Err(KernelError::Unsupported("a split by anything but a plane"));
        };
        let (o, n) = (plane.origin, plane.normal.into_inner());
        let sides = self.settled(|k| {
            let fields = |s: &[u64]| {
                json!({"s": s[0], "origin": outline::at(&o), "normal": outline::along(&n)})
            };
            let mut sides = Vec::new();
            for h in k.ask_solids("split", &[body], &fields)? {
                match k.adopt(h) {
                    Ok(side) => sides.push(side),
                    Err(super::Failure::Kernel(KernelError::EmptyResult(_))) => {}
                    Err(e) => {
                        sides.drain(..).for_each(|s| k.release(s));
                        return Err(e);
                    }
                }
            }
            Ok(sides)
        })?;
        let both = match sides[..] {
            [_, _] => self.mirror.compound(&sides),
            _ => Err(KernelError::InvalidParameter(
                "The split tool doesn't cross the part".into(),
            )),
        };
        for s in sides {
            self.release(s);
        }
        let made = both?.bodies[0];
        let reach = self.reach();
        let frame = upright(&o, &n);
        self.traced(made, |k| {
            let t = Trace::kept(k, &[body], made, reach)?;
            t.lying_in(k, &frame, Origin::StartCap { region: source }, reach)
        })
    }

    fn boolean(&mut self, op: BoolOp, target: BodyId, tools: &[BodyId]) -> Result<OpResult> {
        let bodies: Vec<BodyId> = std::iter::once(target)
            .chain(tools.iter().copied())
            .collect();
        let pair = |s: &[u64]| json!({"a": s[0], "b": s[1]});
        let made = match (op, tools) {
            (_, []) => {
                return Err(KernelError::InvalidParameter(
                    "A boolean needs at least one tool".into(),
                ));
            }
            (BoolOp::Union, [_]) => self.make("union", &bodies, &pair),
            (BoolOp::Union, _) => self.make("union_all", &bodies, &|s| json!({"solids": s})),
            (BoolOp::Subtract, [_]) => self.make("difference", &bodies, &pair),
            (BoolOp::Subtract, _) => self.make(
                "difference_all",
                &bodies,
                &|s| json!({"target": s[0], "tools": s[1..]}),
            ),
            (BoolOp::Intersect, [_]) => self.make("intersection", &bodies, &pair),
            // What they all share.
            (BoolOp::Intersect, [first, rest @ ..]) => self.settled(|k| {
                let met = k.ask_solids("intersection", &[target, *first], &pair)?;
                let mut common = one("intersection", met)?;
                for tool in rest {
                    let tool = k.solid(*tool)?;
                    let met = k.worker.make("intersection", &[&common, &tool], &pair)?;
                    common = one("intersection", met)?;
                }
                k.adopt(common)
            }),
        }?;
        let reach = self.reach();
        self.traced(made, |k| Trace::kept(k, &bodies, made, reach))
    }

    fn overlaps(&mut self, a: BodyId, b: BodyId) -> Result<bool> {
        match self.boolean(BoolOp::Intersect, a, &[b]) {
            Ok(r) => {
                r.bodies.into_iter().for_each(|b| self.release(b));
                Ok(true)
            }
            Err(KernelError::EmptyResult(_)) => Ok(false),
            Err(e) => Err(e),
        }
    }

    fn transform(&mut self, body: BodyId, transform: &Transform) -> Result<OpResult> {
        let m = Motion::from_isometry(transform);
        let m = Affine {
            m: m.linear,
            t: m.translation,
        };
        self.placed(body, &m, |k| k.transform(body, transform))
    }

    fn transform_motion(&mut self, body: BodyId, motion: &Motion) -> Result<OpResult> {
        let m = Affine {
            m: motion.linear,
            t: motion.translation,
        };
        self.placed(body, &m, |k| k.transform_motion(body, motion))
    }

    fn scale(&mut self, body: BodyId, center: Point3<f64>, factor: f64) -> Result<OpResult> {
        let m = Affine {
            m: Matrix3::identity() * factor,
            t: center.coords * (1.0 - factor),
        };
        self.placed(body, &m, |k| k.scale(body, center, factor))
    }

    fn transform_affine(
        &mut self,
        body: BodyId,
        m: Matrix3<f64>,
        t: Vector3<f64>,
    ) -> Result<OpResult> {
        let map = Affine { m, t };
        self.placed(body, &map, |k| k.transform_affine(body, m, t))
    }

    fn fillet(&mut self, body: BodyId, edges: &[EdgeId], radius: f64) -> Result<OpResult> {
        self.fillet_with(body, edges, &FilletSpec::radius(radius))
    }

    fn fillet_with(
        &mut self,
        body: BodyId,
        edges: &[EdgeId],
        spec: &FilletSpec,
    ) -> Result<OpResult> {
        let (profile, size) = self.plain_fillet(body, edges, spec)?;
        let at = self.edge_points(body, edges)?;
        let (function, fields) = match (profile, size) {
            (FilletProfile::Circular, FilletSize::Radius(r)) => {
                ("fillet", json!({"edges": at, "radius": r}))
            }
            (FilletProfile::Conic { rho }, FilletSize::Setback(d)) => (
                "fillet_conic",
                json!({"edges": at, "setback": d, "rho": rho}),
            ),
            (FilletProfile::Conic { rho }, FilletSize::Radius(r)) => {
                let d = self.contact_setback(body, edges, r)?;
                (
                    "fillet_conic",
                    json!({"edges": at, "setback": d, "rho": rho}),
                )
            }
            (FilletProfile::Thumbweight { center: Some(c) }, FilletSize::Radius(r)) => {
                ("fillet_g2", json!({"edges": at, "offset": r, "center": c}))
            }
            _ => return Err(KernelError::Unsupported("this fillet's size or section")),
        };
        self.blended(function, body, edges, fields)
    }

    fn fillet_variable(
        &mut self,
        body: BodyId,
        laws: &[FilletLaw],
        allow_overflow: bool,
    ) -> Result<OpResult> {
        if !allow_overflow {
            return Err(KernelError::Unsupported("a fillet with overflow off"));
        }
        let edges: Vec<EdgeId> = laws.iter().map(|l| l.edge).collect();
        let constant = |l: &FilletLaw| {
            let r = l.radii.first()?.1;
            l.radii.iter().all(|x| x.1 == r).then_some(r)
        };
        if let Some(radii) = laws.iter().map(constant).collect::<Option<Vec<f64>>>() {
            let (edges, radii) = self.one_a_chain(body, &edges, &radii)?;
            let at = self.edge_points(body, &edges)?;
            return self.blended(
                "fillet_radii",
                body,
                &edges,
                json!({"edges": at, "radii": radii}),
            );
        }
        let [law] = laws else {
            return Err(KernelError::Unsupported(
                "variable fillets of several edges",
            ));
        };
        self.chains_within(body, &edges)?;
        let e = self.edge_info(body, law.edge)?;
        // (Fractions of a line's or a circle's parameter are fractions of its length.)
        let even = law.by_length || matches!(e.curve, CurveKind::Line | CurveKind::Circle);
        let mut ends = law.radii.clone();
        ends.sort_by(|a, b| a.0.total_cmp(&b.0));
        let ([(0.0, from), (1.0, to)], true) = (&ends[..], even) else {
            return Err(KernelError::Unsupported(
                "a variable fillet that is not linear along its edge",
            ));
        };
        let fields = json!({
            "edge": outline::at(&e.mid),
            "from": outline::at(&e.start),
            "r_from": from,
            "r_to": to,
        });
        self.blended("fillet_variable", body, &edges, fields)
    }

    fn fillet_setback(
        &mut self,
        body: BodyId,
        edges: &[EdgeId],
        spec: &FilletSpec,
        setback: f64,
    ) -> Result<OpResult> {
        let (profile, size) = self.plain_fillet(body, edges, spec)?;
        let function = match profile {
            FilletProfile::Circular => "fillet_setback",
            FilletProfile::Thumbweight { center: None } => "fillet_setback_g2",
            _ => return Err(KernelError::Unsupported("this set-back fillet's section")),
        };
        let FilletSize::Radius(radius) = size else {
            return Err(KernelError::Unsupported("a set-back fillet by width"));
        };
        let at = self.edge_points(body, edges)?;
        let fields = json!({"edges": at, "radius": radius, "setback": setback});
        self.blended(function, body, edges, fields)
    }

    fn fillet_faces(
        &mut self,
        body: BodyId,
        face_a: FaceId,
        face_b: FaceId,
        radius: f64,
    ) -> Result<OpResult> {
        let fields = json!({
            "face_a": self.face_point(body, face_a)?,
            "face_b": self.face_point(body, face_b)?,
            "radius": radius,
        });
        let between = self.edges_between(body, &[face_a], &[face_b])?;
        self.changed("fillet_faces", body, fields, |k, t| {
            t.blends(k, body, &between)
        })
    }

    fn full_round(
        &mut self,
        body: BodyId,
        side1: FaceId,
        center: FaceId,
        side2: FaceId,
    ) -> Result<OpResult> {
        let fields = json!({
            "side_a": self.face_point(body, side1)?,
            "middle": self.face_point(body, center)?,
            "side_b": self.face_point(body, side2)?,
        });
        let between = self.edges_between(body, &[center], &[side1, side2])?;
        self.changed("full_round", body, fields, |k, t| {
            t.blends(k, body, &between)
        })
    }

    fn chamfer(&mut self, body: BodyId, edges: &[EdgeId], spec: ChamferSpec) -> Result<OpResult> {
        self.chamfer_with(body, edges, &ChamferOpts::new(spec))
    }

    fn chamfer_with(
        &mut self,
        body: BodyId,
        edges: &[EdgeId],
        opts: &ChamferOpts,
    ) -> Result<OpResult> {
        let ChamferOpts {
            spec,
            measurement,
            // (Which face is first: `first_face`.)
            flip: _,
            flipped: _,
            first_on: _,
            corners,
            // (On or off, the protocol leaves a chamfer wider than its face to the kernel.)
            overflow: _,
            propagate,
        } = opts;
        if !propagate {
            self.chains_within(body, edges)?;
        }
        let chains = self.chains(body, edges)?;
        let all = chains.concat();
        for e in &all {
            if !self.straight_measure(body, *e, *measurement)? {
                return Err(KernelError::Unsupported(
                    "a chamfer measured round a curved face",
                ));
            }
        }
        // (Chamfers made at once may close a corner of three at a point or flat; made one after
        // another, at a point.)
        let corner = self.meet_at_a_corner(body, &all)?;
        if corner && *corners == ChamferCorners::Flat {
            return Err(KernelError::Unsupported("a chamfer's flattened corners"));
        }
        if let (ChamferSpec::EqualDistance(d), false) = (spec, corner) {
            let at = self.edge_points(body, edges)?;
            return self.blended("chamfer", body, edges, json!({"edges": at, "distance": d}));
        }
        // One chain at a time, each cut from what the last left (the edges' middles and the
        // faces' insides are named as they were before the first).
        let mut cuts: Vec<(&'static str, Value)> = Vec::new();
        let mut seen: Vec<EdgeId> = Vec::new();
        for (e, chain) in edges.iter().zip(&chains) {
            if seen.contains(e) {
                continue;
            }
            seen.extend(chain);
            let at = outline::at(&self.edge_info(body, *e)?.mid);
            let (d1, d2) = match *spec {
                ChamferSpec::EqualDistance(d) => {
                    cuts.push(("chamfer", json!({"edges": [at], "distance": d})));
                    continue;
                }
                ChamferSpec::TwoDistances(a, b) => (a, b),
                ChamferSpec::DistanceAngle { distance, angle } => {
                    // The section's triangle: its angles are the edge's, the given one and what
                    // is left of a half turn.
                    let b = &self.mirror.entry(body)?.body;
                    let edge = crate::native::fillet::chamfer_angle(b, e.0 as usize).ok_or(
                        KernelError::Unsupported(
                            "a chamfer by angle where the faces' angle varies",
                        ),
                    )?;
                    let rest = PI - angle - edge;
                    if !(rest > 0.0) {
                        return Err(KernelError::AngleTooWide {
                            op: "chamfer",
                            why: "The chamfer's angle is too wide to reach the other face".into(),
                        });
                    }
                    (distance, distance * angle.sin() / rest.sin())
                }
            };
            let [first, _] = self.first_face(body, *e, opts)?;
            let face = self.face_point(body, first)?;
            cuts.push((
                "chamfer_two",
                json!({"edge": at, "face": face, "d1": d1, "d2": d2}),
            ));
        }
        let made = self.settled(|k| {
            let mut last: Option<super::Held> = None;
            for (function, cut) in &cuts {
                let fields = |s: &[u64]| {
                    let mut f = cut.clone();
                    f["s"] = s[0].into();
                    f
                };
                let next = match &last {
                    None => k.ask_solids(function, &[body], &fields)?,
                    Some(h) => k.worker.make(function, &[h], &fields)?,
                };
                last = Some(one(function, next)?);
            }
            let none = || KernelError::InvalidParameter("No edges to chamfer".into());
            k.adopt(last.ok_or_else(none)?)
        })?;
        let reach = self.reach();
        self.traced(made, |k| {
            Trace::kept(k, &[body], made, reach)?.blends(k, body, &seen)
        })
    }

    fn chamfer_distances(
        &mut self,
        body: BodyId,
        edges: &[EdgeId],
        distances: &[f64],
        _overflow: bool,
    ) -> Result<OpResult> {
        if edges.len() != distances.len() {
            return Err(KernelError::InvalidParameter(
                "A chamfer needs a distance for each edge".into(),
            ));
        }
        for e in edges {
            if !self.straight_measure(body, *e, ChamferMeasure::Offset)? {
                return Err(KernelError::Unsupported(
                    "a chamfer measured round a curved face",
                ));
            }
        }
        let (edges, distances) = self.one_a_chain(body, edges, distances)?;
        let at = self.edge_points(body, &edges)?;
        let fields = json!({"edges": at, "distances": distances});
        self.blended("chamfer_distances", body, &edges, fields)
    }

    fn shell(&mut self, body: BodyId, remove: &[FaceId], thickness: f64) -> Result<OpResult> {
        let spec = ShellSpec {
            remove: remove.to_vec(),
            thickness,
            outward: false,
            hollow: false,
            sharp: false,
            nothing_hollowed: NothingHollowed::default(),
        };
        self.shell_with(body, &spec)
    }

    fn shell_with(&mut self, body: BodyId, spec: &ShellSpec) -> Result<OpResult> {
        let ShellSpec {
            remove,
            thickness,
            outward,
            hollow,
            sharp,
            // (A wall that leaves no cavity is refused, as the protocol has it.)
            nothing_hollowed: _,
        } = spec;
        if *outward {
            return Err(KernelError::Unsupported("a shell whose walls grow outward"));
        }
        let open: &[FaceId] = if *hollow { &[] } else { remove };
        if open.is_empty() && !hollow {
            return Err(KernelError::InvalidParameter(
                "A shell needs a face to open, or to be hollow".into(),
            ));
        }
        // The protocol's cavity has a sharp corner inside each concave edge between two walls.
        let walls = |e: &EdgeInfo| e.faces.iter().flatten().all(|f| !open.contains(f));
        let b = &self.mirror.entry(body)?.body;
        let concave =
            |e: &EdgeInfo| crate::native::fillet::edge_convexity(b, e.id.0 as usize) == Some(false);
        if !sharp
            && self
                .mirror
                .edges(body)?
                .iter()
                .any(|e| walls(e) && concave(e))
        {
            return Err(KernelError::Unsupported(
                "a shell rounded inside a concave edge",
            ));
        }
        let fields = json!({"open": self.face_points(body, open)?, "thickness": thickness});
        // Every wall's face again, a thickness in.
        let mut moved = vec![-thickness; self.mirror.face_count(body)?];
        open.iter().for_each(|f| moved[f.0 as usize] = f64::NAN);
        self.changed("shell", body, fields, |k, t| {
            t.offset(k, body, &moved, false)
        })
    }

    fn delete_faces(&mut self, body: BodyId, faces: &[FaceId]) -> Result<OpResult> {
        let fields = json!({"faces": self.face_points(body, faces)?});
        self.changed("delete_faces", body, fields, |_, t| Ok(t))
    }

    fn move_faces(&mut self, body: BodyId, faces: &[FaceId], motion: &Motion) -> Result<OpResult> {
        if motion.is_reflection() {
            return Err(KernelError::Unsupported("moving faces by a reflection"));
        }
        let m = Affine {
            m: motion.linear,
            t: motion.translation,
        };
        let fields = json!({"faces": self.face_points(body, faces)?, "matrix": rows(&m)});
        let (back, reach) = (motion.inverse(), self.reach());
        self.changed("move_faces", body, fields, |k, t| {
            let b = &k.entry(body)?.body;
            t.moved(k, body, faces, &|f, p, n| {
                on_surface(&b.faces[f].surf, &back.point(p), &back.vector(n), reach)
            })
        })
    }

    fn draft(&mut self, body: BodyId, spec: &DraftSpec) -> Result<OpResult> {
        let DraftSpec {
            faces,
            angle,
            pull,
            neutral,
            neutral_normal,
            tangent_propagation,
        } = spec;
        let pull = pull.into_inner();
        if neutral_normal.is_some_and(|n| n.cross(&pull).norm() > tol::ANGULAR) {
            return Err(KernelError::Unsupported(
                "a draft about a plane not square to its pull",
            ));
        }
        // The faces tangent to a picked one, and to those.
        let mut faces = faces.clone();
        if *tangent_propagation {
            let edges = self.mirror.edges(body)?;
            let mut at = 0;
            while let Some(&f) = faces.get(at) {
                let beside = edges
                    .iter()
                    .filter(|e| e.smooth && e.faces.contains(&Some(f)));
                for g in beside.flat_map(|e| e.faces).flatten() {
                    if !faces.contains(&g) {
                        faces.push(g);
                    }
                }
                at += 1;
            }
        }
        // Leaning out along the pull is leaning in against it.
        let toward = if *angle < 0.0 { -pull } else { pull };
        let fields = json!({
            "faces": self.face_points(body, &faces)?,
            "origin": outline::at(neutral),
            "pull": outline::along(&toward),
            "angle": angle.abs(),
        });
        let reach = self.reach();
        self.changed("draft", body, fields, |k, t| {
            let b = &k.entry(body)?.body;
            t.moved(k, body, &faces, &|f, p, n| {
                // A drafted face still holds its line on the neutral plane.
                let Surface::Plane { f: plane } = &b.faces[f].surf else {
                    return false;
                };
                let across = plane.z.cross(&pull);
                let Some(line) = across.try_normalize(tol::ANGULAR) else {
                    return false;
                };
                // (A point of the face's plane at the neutral plane's height.)
                let up = pull - plane.z * pull.dot(&plane.z);
                let on = plane.o + up * ((neutral - plane.o).dot(&pull) / up.norm_squared());
                (on - p).dot(n).abs() <= reach && line.dot(n).abs() < tol::ANGULAR_POINT
            })
        })
    }

    fn offset(&mut self, body: BodyId, spec: &OffsetSpec) -> Result<OpResult> {
        let OffsetSpec {
            distance,
            faces: own,
            sharp,
        } = spec;
        let n = self.mirror.face_count(body)?;
        let mut moved = vec![*distance; n];
        for (f, d) in own {
            *moved
                .get_mut(f.0 as usize)
                .ok_or_else(|| KernelError::InvalidParameter(format!("unknown {f:?}")))? = *d;
        }
        if !sharp {
            if !own.is_empty() || !(*distance > 0.0) {
                return Err(KernelError::Unsupported(
                    "a rounded offset but outward by one distance",
                ));
            }
            let d = *distance;
            let made = self.make("offset", &[body], &|s| json!({"s": s[0], "distance": d}))?;
            return self.traced(made, |k| {
                Trace::new(k, &[body], made)?.offset(k, body, &moved, true)
            });
        }
        let faces: Vec<FaceId> = (0..n)
            .filter(|&f| moved[f] != 0.0)
            .map(|f| FaceId(f as u64))
            .collect();
        let Some(d) = faces.first().map(|f| moved[f.0 as usize]) else {
            return Err(KernelError::InvalidParameter(
                "The offset must not be zero".into(),
            ));
        };
        if faces.iter().any(|f| moved[f.0 as usize] != d) {
            return Err(KernelError::Unsupported("an offset by several distances"));
        }
        let fields = json!({"faces": self.face_points(body, &faces)?, "distance": d});
        let still = |x: &mut f64| {
            if *x == 0.0 {
                *x = f64::NAN;
            }
        };
        moved.iter_mut().for_each(still);
        self.changed("offset_faces", body, fields, |k, t| {
            t.offset(k, body, &moved, false)
        })
    }

    fn thicken_surfaces(&mut self, spec: &ThickenSpec) -> Result<OpResult> {
        let ThickenSpec {
            bodies,
            faces: picked,
            profiles,
            along,
            against,
            sharp,
            source,
        } = spec;
        let one_solid = picked.windows(2).all(|w| w[0].body == w[1].body);
        let (Some(first), true, true, true) = (
            picked.first(),
            one_solid,
            bodies.is_empty(),
            profiles.is_empty(),
        ) else {
            return Err(KernelError::Unsupported(
                "thickening anything but faces of one solid",
            ));
        };
        if picked.len() > 1 && !sharp {
            return Err(KernelError::Unsupported(
                "thickening several faces with rounded joints",
            ));
        }
        let body = first.body;
        let faces: Vec<FaceId> = picked.iter().map(|f| f.face).collect();
        let at = self.face_points(body, &faces)?;
        let sides: Vec<f64> = [*along, -against]
            .into_iter()
            .filter(|d| *d != 0.0)
            .collect();
        let made = self.settled(|k| {
            let mut made = Vec::new();
            for d in &sides {
                let fields = |s: &[u64]| json!({"s": s[0], "faces": at, "thickness": d});
                made.push(one("thicken", k.ask_solids("thicken", &[body], &fields)?)?);
            }
            if let [a, b] = &made[..] {
                let pair = |s: &[u64]| json!({"a": s[0], "b": s[1]});
                made = k.worker.make("union", &[a, b], &pair)?;
            }
            k.adopt(one("thicken", made)?)
        })?;
        self.traced(made, |k| Ok(Trace::new(k, &[], made)?.by_place(*source)))
    }

    fn split_solids(&mut self, body: BodyId) -> Result<Vec<OpResult>> {
        let pieces = self.mirror.split_solids(body)?;
        if let [whole] = &pieces[..] {
            self.share(body, whole.bodies[0]);
        }
        Ok(pieces)
    }

    fn split_imported(&mut self, body: BodyId) -> Result<Vec<OpResult>> {
        let pieces = self.mirror.split_imported(body)?;
        if let [whole] = &pieces[..] {
            self.share(body, whole.bodies[0]);
        }
        Ok(pieces)
    }

    fn compound(&mut self, bodies: &[BodyId]) -> Result<OpResult> {
        let r = self.mirror.compound(bodies)?;
        if let [only] = bodies {
            self.share(*only, r.bodies[0]);
        }
        Ok(r)
    }

    fn sew_step(&mut self, bytes: &[u8], tol: f64) -> Result<OpResult> {
        let text =
            std::str::from_utf8(bytes).map_err(|e| KernelError::InvalidInput(e.to_string()))?;
        let made = self.make("sew", &[], &|_| json!({"text": text, "tolerance": tol}))?;
        Ok(self.one_body(made, History::default()))
    }

    fn release(&mut self, body: BodyId) {
        lock(&self.held).remove(&body);
        lock(&self.masses).remove(&body);
        self.mirror.release(body);
    }

    fn set_face_colors(&mut self, body: BodyId, colors: Vec<Option<[u8; 4]>>) {
        self.mirror.set_face_colors(body, colors);
    }

    into_mirror! {
        // (A wire and a point body hold the curves and the points they are given: there is
        // nothing for a kernel to make, and no operation here takes one for a solid.)
        fn create_wire(&mut self, curves: &[PathCurve]) -> Result<OpResult>;
        fn create_points(&mut self, points: &[Point3<f64>]) -> Result<OpResult>;
        fn import_step(&mut self, bytes: &[u8]) -> Result<Vec<BodyId>>;
        fn mesh_solid(&mut self, triangles: &[[Point3<f64>; 3]], tol: f64) -> Result<BodyId>;
        fn read_body(&mut self, bytes: &[u8]) -> Result<BodyId>;
        fn import_model_with(
            &mut self,
            format: ExchangeFormat,
            bytes: &[u8],
            progress: &(dyn Fn(f64) -> bool + Sync),
        ) -> Result<ImportedModel>;
    }

    unsupported! {
        "a guided loft": fn loft_guided(spec: &LoftSpec, guides: &[Vec<PathCurve>]) -> Result<OpResult>;
        "a loft along a path": fn loft_path(spec: &LoftSpec, path: &[PathCurve]) -> Result<OpResult>;
        "a loft through curves": fn loft_curves(spec: &CurveLoftSpec) -> Result<OpResult>;
        "a face blend": fn face_blend(spec: &FaceBlendSpec) -> Result<OpResult>;
        "a sweep of curves": fn sweep_curves(spec: &CurveSweepSpec) -> Result<OpResult>;
        "an evolved solid": fn evolved(spine: &[PathCurve], profile: &[Region]) -> Result<OpResult>;
        "splitting faces": fn split_faces(body: BodyId, faces: &[FaceId], tool: &SplitTool) -> Result<OpResult>;
        "the cells between bodies": fn cells(bodies: &[BodyId], select: &[(usize, bool)]) -> Result<Vec<BodyId>>;
        "a solid from faces": fn face_tool(body: BodyId, faces: &[FaceId], source: u64) -> Result<OpResult>;
        "simplifying a body": fn simplify(body: BodyId) -> Result<OpResult>;
        "healing a body": fn heal(body: BodyId, ops: &[HealOp]) -> Result<OpResult>;
        "replacing faces": fn replace_faces(body: BodyId, faces: &[FaceReplacement]) -> Result<OpResult>;
        "a variable chamfer": fn chamfer_variable(body: BodyId, laws: &[ChamferLaw]) -> Result<OpResult>;
        "a partial fillet": fn fillet_partial(body: BodyId, edge: EdgeId, spec: &FilletSpec, from: f64, to: f64) -> Result<OpResult>;
        "a fillet with smooth corners": fn fillet_smooth(body: BodyId, edges: &[EdgeId], spec: &FilletSpec, setback: f64) -> Result<OpResult>;
        "a surface body": fn mesh_sheet(triangles: &[[Point3<f64>; 3]], tol: f64) -> Result<BodyId>;
        "filling curves": fn fill(spec: &FillSpec) -> Result<OpResult>;
        "patches between curves": fn curve_patches(spec: &CurvePatchesSpec) -> Result<OpResult>;
        "sewing bodies": fn sew_solid(bodies: &[BodyId], tol: f64) -> Result<OpResult>;
        "sewing sheets": fn sew_sheets(bodies: &[BodyId], tol: f64) -> Result<OpResult>;
        "sweeping a body": fn sweep_body(body: BodyId, sweep: &BodySweep) -> Result<OpResult>;
        "a face from a surface": fn face_from_surface(body: BodyId, face: FaceId, domain: Option<UvRect>) -> Result<OpResult>;
        "a spline face": fn bspline_face(surface: &BsplineSurface, domain: Option<UvRect>) -> Result<OpResult>;
    }

    fn mass_properties(&self, body: BodyId) -> Result<MassProperties> {
        if let Some(m) = lock(&self.masses).get(&body) {
            return Ok(*m);
        }
        let mut m = self.mirror.mass_properties(body)?;
        let s = |s: &[u64]| json!({"s": s[0]});
        if let Some(v) = self
            .consult("volume", &[body], &s)?
            .and_then(|v| v.as_f64())
        {
            m.volume = v;
        }
        if let Some(a) = self.consult("area", &[body], &s)?.and_then(|v| v.as_f64()) {
            m.surface_area = a;
        }
        if let Some(c) = self
            .consult("centroid", &[body], &s)?
            .as_ref()
            .and_then(point)
        {
            m.center_of_mass = c;
        }
        if let Some(i) = self.consult("inertia", &[body], &s)? {
            let row = |r: usize| point(&i[r]).map(|p| p.coords.transpose());
            if let (Some(a), Some(b), Some(c)) = (row(0), row(1), row(2)) {
                m.inertia = Matrix3::from_rows(&[a, b, c]);
            }
        }
        lock(&self.masses).insert(body, m);
        Ok(m)
    }

    fn classify(&self, body: BodyId, point: Point3<f64>, tol: f64) -> Result<PointClass> {
        Ok(self.classify_many(body, &[point], tol)?[0])
    }

    fn classify_many(
        &self,
        body: BodyId,
        points: &[Point3<f64>],
        tol: f64,
    ) -> Result<Vec<PointClass>> {
        // The adapter takes a point as on the boundary within its own ε, and may to ten times it.
        let eps = tol::CONFUSION;
        let answer = if (eps..=tol::ADAPTER_SLACK * eps).contains(&tol) {
            self.consult("classify", &[body], &|s| {
                let at: Vec<_> = points.iter().map(outline::at).collect();
                json!({"s": s[0], "points": at})
            })?
        } else {
            None
        };
        let place = |v: &Value| match v.as_str()? {
            "in" => Some(PointClass::Inside),
            "on" => Some(PointClass::OnBoundary),
            "out" => Some(PointClass::Outside),
            _ => None,
        };
        let places = answer.and_then(|a| a.as_array()?.iter().map(place).collect());
        match places.filter(|p: &Vec<_>| p.len() == points.len()) {
            Some(p) => Ok(p),
            None => self.mirror.classify_many(body, points, tol),
        }
    }

    fn curvatures_at(&self, body: BodyId, points: &[Point3<f64>]) -> Result<Vec<Option<[f64; 2]>>> {
        let answer = self.consult("curvature", &[body], &|s| {
            let at: Vec<_> = points.iter().map(outline::at).collect();
            json!({"s": s[0], "points": at})
        })?;
        let pair = |v: &Value| {
            if v.is_null() {
                return Some(None);
            }
            Some(Some([v[0].as_f64()?, v[1].as_f64()?]))
        };
        let all = answer.and_then(|a| a.as_array()?.iter().map(pair).collect());
        match all.filter(|p: &Vec<_>| p.len() == points.len()) {
            Some(p) => Ok(p),
            None => self.mirror.curvatures_at(body, points),
        }
    }

    fn section_area(&self, body: BodyId, origin: Point3<f64>, normal: Vector3<f64>) -> Result<f64> {
        let answer = self.consult("section_area", &[body], &|s| {
            json!({"s": s[0], "origin": outline::at(&origin), "normal": outline::along(&normal)})
        })?;
        match answer.and_then(|a| a.as_f64()) {
            Some(a) => Ok(a),
            None => self.mirror.section_area(body, origin, normal),
        }
    }

    fn betti_numbers(&self, body: BodyId) -> Result<[u64; 3]> {
        let answer = self.consult("betti", &[body], &|s| json!({"s": s[0]}))?;
        let three = answer.and_then(|a| Some([a[0].as_u64()?, a[1].as_u64()?, a[2].as_u64()?]));
        match three {
            Some(b) => Ok(b),
            None => self.mirror.betti_numbers(body),
        }
    }

    fn interference(&mut self, a: BodyId, b: BodyId) -> Result<Interference> {
        let answer = self.consult("interference", &[a, b], &|s| json!({"a": s[0], "b": s[1]}))?;
        let both = answer.and_then(|v| Some((v["volume"].as_f64()?, v["gap"].as_f64()?)));
        match both {
            Some((volume, gap)) => Ok(Interference { volume, gap }),
            None => self.mirror.interference(a, b),
        }
    }

    from_mirror! {
        fn boundary_normals(&self, body: BodyId, points: &[Point3<f64>], within: f64) -> Result<Vec<Option<Vector3<f64>>>>;
        fn plane_section(&self, body: BodyId, origin: Point3<f64>, normal: Vector3<f64>, tolerance: f64) -> Result<Vec<Vec<Point3<f64>>>>;
        fn project_curve(&self, spec: &ProjectCurveSpec) -> Result<Vec<Bspline3>>;
        fn face_normals_at(&self, body: BodyId, face: FaceId, points: &[Point3<f64>]) -> Result<Vec<Vector3<f64>>>;
        fn edge_bspline(&self, body: BodyId, edge: EdgeId) -> Result<Bspline3>;
        fn write_body(&self, body: BodyId) -> Result<Vec<u8>>;
        fn body_class(&self, body: BodyId) -> Result<BodyClass>;
        fn faces(&self, body: BodyId) -> Result<Vec<FaceInfo>>;
        fn face_kinds(&self, body: BodyId) -> Result<Vec<SurfaceKind>>;
        fn edges(&self, body: BodyId) -> Result<Vec<EdgeInfo>>;
        fn edges_light(&self, body: BodyId) -> Result<Vec<EdgeInfo>>;
        fn face_count(&self, body: BodyId) -> Result<usize>;
        fn edges_shown(&self, body: BodyId, short: f64) -> Result<Vec<EdgeInfo>>;
        fn vertices(&self, body: BodyId) -> Result<Vec<VertexInfo>>;
        fn adjacent_faces(&self, body: BodyId, face: FaceId) -> Result<Vec<FaceId>>;
        fn tangent_chain(&self, body: BodyId, edge: EdgeId) -> Result<Vec<EdgeId>>;
        fn tessellate(&self, body: BodyId, quality: Tessellation) -> Result<TriMesh>;
        fn tessellate_quality(&self, body: BodyId, quality: Tessellation, mode: TessQuality) -> Result<TriMesh>;
        fn solid_count(&self, body: BodyId) -> Result<usize>;
        fn max_tolerance(&self, body: BodyId) -> Result<f64>;
        fn bounding_box(&self, body: BodyId) -> Result<Aabb>;
        fn size_hint(&self, body: BodyId) -> Result<f64>;
        fn ray_hits(&self, body: BodyId, origin: Point3<f64>, dir: Vector3<f64>) -> Result<Vec<RayHit>>;
        fn export_brep(&self, bodies: &[BodyId]) -> Result<Vec<u8>>;
        fn face_colors(&self, body: BodyId) -> Vec<Option<[u8; 4]>>;
        fn export_step(&self, bodies: &[BodyId]) -> Result<Vec<u8>>;
        fn export_model(&self, format: ExchangeFormat, name: &str, parts: &[(BodyId, String)], instances: &[ExportInstance]) -> Result<Vec<u8>>;
        fn project(&self, bodies: &[BodyId], frame: &ViewFrame, opts: &ProjectOptions) -> Result<Projection>;
        fn silhouettes(&self, body: BodyId, view: &SilhouetteView, tolerance: f64) -> Result<Vec<SilhouetteCurve>>;
        fn min_distance(&self, a: &DistanceTarget, b: &DistanceTarget) -> Result<DistanceResult>;
        fn max_distance(&self, a: &DistanceTarget, b: &DistanceTarget) -> Result<DistanceResult>;
    }
}

impl ProtocolKernel {
    /// The edges between a face of `a` and a face of `b`; where they share none, the edges of
    /// either (the blend takes the faces between them away).
    fn edges_between(&self, body: BodyId, a: &[FaceId], b: &[FaceId]) -> Result<Vec<EdgeId>> {
        let edges = self.mirror.edges(body)?;
        let has = |e: &EdgeInfo, of: &[FaceId]| e.faces.iter().flatten().any(|f| of.contains(f));
        let pick = |keep: &dyn Fn(&EdgeInfo) -> bool| -> Vec<EdgeId> {
            edges.iter().filter(|e| keep(e)).map(|e| e.id).collect()
        };
        let shared = pick(&|e| has(e, a) && has(e, b));
        Ok(if shared.is_empty() {
            pick(&|e| has(e, a) || has(e, b))
        } else {
            shared
        })
    }
}

/// Whether `s` runs through `p` with the normal `n` there, either way round.
fn on_surface(s: &Surface, p: &P3, n: &V3, reach: f64) -> bool {
    let (u, v) = s.project(p, None);
    (s.eval(u, v) - p).norm() <= reach && s.normal(u, v).cross(n).norm() < tol::TANGENT
}
