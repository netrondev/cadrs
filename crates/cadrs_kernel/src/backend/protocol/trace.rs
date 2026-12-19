//! What an operation did to its inputs' faces, worked out from geometry: an adapter's reply says
//! nothing of it. Each rule follows from what the operation is defined to make (a boolean's
//! boundary is made of pieces of its operands'; a point of an extrusion's side maps back onto one
//! profile curve). A face no rule explains is left out of the history, never guessed at, and
//! cadrs then names it by its place.

use super::outline::Axes;
use crate::native::blend::FaceSrc;
use crate::native::boolean::interior_points_of_polys;
use crate::native::classify::{self, InFace};
use crate::native::kernel::{Entry, NativeKernel};
use crate::native::math::{P2, P3, V3};
use crate::native::profile::{self, Region2};
use crate::native::surface::Surface;
use crate::native::tol;
use crate::{BodyId, DistanceTarget, EdgeId, FaceId, History, InputFace, Kernel, Origin, Result};

/// The faces of a body, asked which of them holds a point.
struct Skin<'a> {
    entry: &'a Entry,
}

impl<'a> Skin<'a> {
    fn of(k: &'a NativeKernel, body: BodyId) -> Result<Self> {
        Ok(Self {
            entry: k.entry(body)?,
        })
    }

    fn len(&self) -> usize {
        self.entry.body.faces.len()
    }

    fn surf(&self, f: usize) -> &'a Surface {
        &self.entry.body.faces[f].surf
    }

    /// The outward normal of face `f` at (u, v).
    fn normal(&self, f: usize, uv: P2) -> V3 {
        let n = self.surf(f).normal(uv.x, uv.y);
        if self.entry.body.faces[f].sense {
            n
        } else {
            -n
        }
    }

    /// Points inside face `f`, each with the outward normal there, farthest from its boundary
    /// first.
    fn samples(&self, f: usize) -> Vec<(P3, V3)> {
        interior_points_of_polys(&self.entry.polys()[f])
            .into_iter()
            .map(|uv| (self.surf(f).eval(uv.x, uv.y), self.normal(f, uv)))
            .collect()
    }

    /// Whether face `f` holds `p` (its boundary counted in), to `reach`, and where on its
    /// surface.
    fn holds(&self, f: usize, p: &P3, reach: f64) -> Option<P2> {
        if !self.entry.face_boxes()[f].grow(reach).contains(p) {
            return None;
        }
        let s = self.surf(f);
        let (u, v) = s.project(p, None);
        let polys = &self.entry.polys()[f];
        ((s.eval(u, v) - p).norm() <= reach
            && classify::periodic_candidates(s, u, v, polys)
                .into_iter()
                // (`in_face` compares squared distances.)
                .any(|uv| classify::in_face(polys, s, uv, reach * reach) != InFace::Outside))
        .then(|| P2::new(u, v))
    }

    /// Whether face `f` lies in the plane of `a`.
    fn lies_in(&self, f: usize, a: &Axes, reach: f64) -> bool {
        let s = self.samples(f);
        !s.is_empty()
            && s.iter()
                .all(|(p, n)| a.local(p).z.abs() <= reach && n.cross(&a.z()).norm() < tol::TANGENT)
    }

    /// Whether face `f` runs through `p` with the normal `n` there, either way round.
    fn runs_through(&self, f: usize, (p, n): &(P3, V3), reach: f64) -> bool {
        self.holds(f, p, reach)
            .is_some_and(|uv| self.normal(f, uv).cross(n).norm() < tol::TANGENT)
    }
}

/// What is known of a result's faces so far.
pub(super) struct Trace {
    result: BodyId,
    inputs: Vec<BodyId>,
    /// For each face of the result, the input faces it continues.
    from: Vec<Vec<InputFace>>,
    generated: Vec<(FaceId, Origin)>,
}

impl Trace {
    /// A trace of `result` that knows nothing yet.
    pub fn new(k: &NativeKernel, inputs: &[BodyId], result: BodyId) -> Result<Self> {
        Ok(Self {
            result,
            inputs: inputs.to_vec(),
            from: vec![Vec::new(); Skin::of(k, result)?.len()],
            generated: Vec::new(),
        })
    }

    /// The trace of an operation that keeps pieces of its inputs' faces: a face of the result
    /// continues each input face it shares a point of its inside with. (Asked both ways: where
    /// two coplanar faces became one, its own points lie on one of them and the other's on it.)
    pub fn kept(k: &NativeKernel, inputs: &[BodyId], result: BodyId, reach: f64) -> Result<Self> {
        let mut t = Self::new(k, inputs, result)?;
        let out = Skin::of(k, result)?;
        let points: Vec<_> = (0..out.len()).map(|f| out.samples(f)).collect();
        for &body in inputs {
            let given = Skin::of(k, body)?;
            for g in 0..given.len() {
                let own = given.samples(g);
                let origin = InputFace {
                    body,
                    face: FaceId(g as u64),
                };
                for (f, from) in t.from.iter_mut().enumerate() {
                    let shared = points[f].iter().any(|p| given.runs_through(g, p, reach))
                        || own.iter().any(|p| out.runs_through(f, p, reach));
                    if shared && !from.contains(&origin) {
                        from.push(origin);
                    }
                }
            }
        }
        Ok(t)
    }

    /// The faces nothing explains yet.
    fn new_faces(&self) -> Vec<usize> {
        (0..self.from.len())
            .filter(|&f| {
                self.from[f].is_empty() && !self.generated.iter().any(|(g, _)| g.0 as usize == f)
            })
            .collect()
    }

    fn generate(&mut self, f: usize, o: Origin) {
        let one = (FaceId(f as u64), o);
        if !self.generated.contains(&one) {
            self.generated.push(one);
        }
    }

    /// The new faces of a blend of `edges` of `input` (every edge its chains run along). An
    /// edge's blend is the new face nearest the middle of the edge. A new face left over lies
    /// between the two faces of one of the edges (its blend cut in pieces) or at a corner,
    /// `FromVertex` of the blended vertex nearest it.
    pub fn blends(mut self, k: &NativeKernel, input: BodyId, edges: &[EdgeId]) -> Result<Self> {
        let result = self.result;
        let off = |p: P3, f: usize| -> Result<f64> {
            let face = DistanceTarget::Face(result, FaceId(f as u64));
            Ok(k.min_distance(&DistanceTarget::Point(p), &face)?.distance)
        };
        let nearest = |p: P3, among: &[usize]| -> Result<Option<usize>> {
            let mut best: Option<(f64, usize)> = None;
            for &f in among {
                let d = off(p, f)?;
                if best.is_none_or(|b| d < b.0) {
                    best = Some((d, f));
                }
            }
            Ok(best.map(|b| b.1))
        };
        let infos: Vec<_> = k
            .edges(input)?
            .into_iter()
            .filter(|e| edges.contains(&e.id))
            .collect();
        let new = self.new_faces();
        for e in &infos {
            if let Some(f) = nearest(e.mid, &new)? {
                self.generate(
                    f,
                    Origin::FromEdge {
                        body: input,
                        edge: e.id,
                    },
                );
            }
        }
        let corners: Vec<_> = k
            .vertices(input)?
            .into_iter()
            .filter(|v| v.edges.iter().any(|e| edges.contains(e)))
            .collect();
        let borders = k.edges(result)?;
        for f in self.new_faces() {
            let id = FaceId(f as u64);
            let beside: Vec<FaceId> = borders
                .iter()
                .filter(|e| e.faces.contains(&Some(id)))
                .flat_map(|e| e.faces.into_iter().flatten())
                .filter(|x| *x != id)
                .flat_map(|x| self.from[x.0 as usize].iter().map(|i| i.face))
                .collect();
            let between: Vec<_> = infos
                .iter()
                .filter(|e| {
                    e.faces
                        .iter()
                        .all(|x| x.is_some_and(|x| beside.contains(&x)))
                })
                .collect();
            let pair = |e: &crate::EdgeInfo| {
                let mut two = e.faces.map(|x| x.map(|x| x.0));
                two.sort_unstable();
                two
            };
            let mut best: Option<(f64, Origin)> = None;
            let mut offer = |d: f64, o: Origin| {
                if best.is_none_or(|b| d < b.0) {
                    best = Some((d, o));
                }
            };
            if between
                .first()
                .is_some_and(|a| between.iter().all(|b| pair(a) == pair(b)))
            {
                for e in between {
                    offer(
                        off(e.mid, f)?,
                        Origin::FromEdge {
                            body: input,
                            edge: e.id,
                        },
                    );
                }
            } else {
                for v in &corners {
                    offer(
                        off(v.point, f)?,
                        Origin::FromVertex {
                            body: input,
                            vertex: v.id,
                        },
                    );
                }
            }
            if let Some((_, o)) = best {
                self.generate(f, o);
            }
        }
        Ok(self)
    }

    /// The faces of an offset or a shell: each lies `distances[f]` out from input face `f`, or
    /// that far from an edge or a vertex the offset rounds (`rounded`).
    pub fn offset(
        mut self,
        k: &NativeKernel,
        input: BodyId,
        distances: &[f64],
        rounded: bool,
    ) -> Result<Self> {
        let (b, out) = (&k.entry(input)?.body, &k.entry(self.result)?.body);
        let sources =
            crate::native::offset::round::offset_sources(b, input, out, distances, rounded);
        for f in self.new_faces() {
            for s in &sources[f] {
                match *s {
                    FaceSrc::Input(g) => self.from[f].push(InputFace {
                        body: input,
                        face: FaceId(g as u64),
                    }),
                    FaceSrc::New(o) => self.generate(f, o),
                }
            }
        }
        Ok(self)
    }

    /// The faces `moved` of `input` made anew by an operation that takes a point of one to a
    /// point `rule` accepts: `rule(f, p, n)`, whether the moved face `f` runs through `p` with
    /// the normal `n`.
    pub fn moved(
        mut self,
        k: &NativeKernel,
        input: BodyId,
        moved: &[FaceId],
        rule: &dyn Fn(usize, &P3, &V3) -> bool,
    ) -> Result<Self> {
        let out = Skin::of(k, self.result)?;
        for f in self.new_faces() {
            let points = out.samples(f);
            for &face in moved {
                if !points.is_empty() && points.iter().all(|(p, n)| rule(face.0 as usize, p, n)) {
                    self.from[f].push(InputFace { body: input, face });
                }
            }
        }
        Ok(self)
    }

    /// The faces of a profile swept by a motion `back` undoes: it maps a point of the solid to
    /// every place of the profile that could have made it. The faces in the sections at the
    /// motion's two `ends` (none for one that closes) are its caps. Any other comes from the
    /// profile curves its points map back to, and from those whose middles it holds in the
    /// sections `between`, one for each piece of the path. (Asked both ways, as in
    /// [`Self::kept`].)
    pub fn swept(
        mut self,
        k: &NativeKernel,
        regions: &[Region2],
        ends: Option<[Axes; 2]>,
        between: &[(Option<u32>, Axes)],
        back: &dyn Fn(&P3) -> Vec<Place>,
        reach: f64,
    ) -> Result<Self> {
        let out = Skin::of(k, self.result)?;
        for (axes, end) in ends.iter().flatten().zip([End::Start, End::End]) {
            self.capped(&out, axes, regions, end, reach);
        }
        let new = self.new_faces();
        let mut sides: Vec<(usize, Option<u32>, Origin)> = Vec::new();
        for &f in &new {
            for q in out.samples(f).iter().flat_map(|(p, _)| back(p)) {
                let curves = curves_at(regions, &q.at, reach);
                sides.extend(curves.into_iter().map(|o| (f, q.segment, o)));
            }
        }
        for (segment, axes) in between {
            for (f, o) in sides_at(&out, &new, axes, regions, reach) {
                sides.push((f, *segment, o));
            }
        }
        for (f, segment, o) in sides {
            if let Some(segment) = segment {
                self.generate(f, Origin::PathSegment { segment });
            }
            self.generate(f, o);
        }
        Ok(self)
    }

    /// The new faces in the section `axes` at an end of a motion: the caps of the `regions`
    /// drawn there.
    fn capped(&mut self, out: &Skin, axes: &Axes, regions: &[Region2], end: End, reach: f64) {
        for f in self.new_faces() {
            if !out.lies_in(f, axes, reach) {
                continue;
            }
            let points: Vec<P2> = out
                .samples(f)
                .iter()
                .map(|(p, _)| axes.local(p).xy().into())
                .collect();
            for r in regions {
                let held = |q: &P2| out.holds(f, &axes.place(q), reach).is_some();
                if points.iter().any(|q| inside(r, q)) || insides(r).iter().any(held) {
                    self.generate(f, end.cap(r.source));
                }
            }
        }
    }

    /// The faces of a solid through sections whose walls between them no formula here gives: the
    /// first and last sections' planes (with the regions drawn in them, where known) and the
    /// faces that hold the first section's curves.
    pub fn through(
        mut self,
        k: &NativeKernel,
        first: (&Axes, &[Region2]),
        last: (&Axes, Option<&[Region2]>),
        reach: f64,
    ) -> Result<Self> {
        let out = Skin::of(k, self.result)?;
        self.capped(&out, first.0, first.1, End::Start, reach);
        match (last.1, first.1) {
            (Some(regions), _) => self.capped(&out, last.0, regions, End::End, reach),
            // (Where the end's section lies isn't known, but there is only one.)
            (None, [one]) => {
                self = self.lying_in(k, last.0, End::End.cap(one.source), reach)?;
            }
            (None, _) => {}
        }
        for (f, o) in sides_at(&out, &self.new_faces(), first.0, first.1, reach) {
            self.generate(f, o);
        }
        Ok(self)
    }

    /// The new faces in the plane of `axes`, made there: `origin`.
    pub fn lying_in(
        mut self,
        k: &NativeKernel,
        axes: &Axes,
        origin: Origin,
        reach: f64,
    ) -> Result<Self> {
        let out = Skin::of(k, self.result)?;
        for f in self.new_faces() {
            if out.lies_in(f, axes, reach) {
                self.generate(f, origin);
            }
        }
        Ok(self)
    }

    /// Every face of the result made by the operation, numbered by its place (as the native
    /// kernel names a thickened sheet's faces).
    pub fn by_place(mut self, region: u64) -> Self {
        for f in self.new_faces() {
            let curve = f as u64;
            self.generate(f, Origin::ProfileCurve { region, curve });
        }
        self
    }

    pub fn history(self, k: &NativeKernel) -> Result<History> {
        let mut h = History {
            generated: self.generated,
            ..History::default()
        };
        for (f, from) in self.from.iter().enumerate() {
            h.modified
                .extend(from.iter().map(|i| (FaceId(f as u64), *i)));
        }
        for &body in &self.inputs {
            for f in 0..k.face_count(body)? {
                let i = InputFace {
                    body,
                    face: FaceId(f as u64),
                };
                if !h.modified.iter().any(|(_, m)| *m == i) {
                    h.deleted.push(i);
                }
            }
        }
        Ok(h)
    }
}

/// An end of a sweep's motion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Start,
    End,
}

impl End {
    fn cap(self, region: u64) -> Origin {
        match self {
            Self::Start => Origin::StartCap { region },
            Self::End => Origin::EndCap { region },
        }
    }
}

/// Where a point of a swept solid was made.
#[derive(Debug, Clone, Copy)]
pub(super) struct Place {
    /// The place of the profile.
    pub at: P2,
    /// The piece of the path it was made on, for a path of several.
    pub segment: Option<u32>,
}

/// The region's curves.
fn pieces(r: &Region2) -> impl Iterator<Item = &profile::Piece> {
    std::iter::once(&r.outer).chain(&r.holes).flatten()
}

fn origins(piece: &profile::Piece) -> impl Iterator<Item = Origin> {
    std::iter::once(&piece.src)
        .chain(&piece.more)
        .map(profile::Src::origin)
}

/// The faces among `new` that hold the middles of the regions' curves in the section `axes`.
fn sides_at(
    out: &Skin,
    new: &[usize],
    axes: &Axes,
    regions: &[Region2],
    reach: f64,
) -> Vec<(usize, Origin)> {
    let mut sides = Vec::new();
    for piece in regions.iter().flat_map(pieces) {
        let p = axes.place(&piece.at(0.5));
        for &f in new {
            if out.holds(f, &p, reach).is_some() {
                sides.extend(origins(piece).map(|o| (f, o)));
            }
        }
    }
    sides
}

/// Whether the region holds `q`.
fn inside(r: &Region2, q: &P2) -> bool {
    profile::in_loop(&r.outer, q) && !r.holes.iter().any(|h| profile::in_loop(h, q))
}

/// Points inside the region.
fn insides(r: &Region2) -> Vec<P2> {
    let fine = profile::loop_area(&r.outer).abs().sqrt() * tol::POLY_REL;
    let polys: Vec<_> = std::iter::once(&r.outer)
        .chain(&r.holes)
        .map(|l| profile::loop_polygon(l, fine))
        .collect();
    let mut points = interior_points_of_polys(&polys);
    points.retain(|q| inside(r, q));
    points
}

/// The profile curves that run through the place `q`. (Not one that only ends there: where two
/// curves along one face meet, so may a third that leaves it.)
fn curves_at(regions: &[Region2], q: &P2, reach: f64) -> Vec<Origin> {
    let p = P3::new(q.x, q.y, 0.0);
    let mut out = Vec::new();
    for piece in regions.iter().flat_map(pieces) {
        let t = piece.c.closest(&p, piece.t0, piece.t1);
        let ends = [piece.start(), piece.end()];
        if (piece.c.point(t) - p).norm() <= reach && ends.iter().all(|e| (e - q).norm() > reach) {
            out.extend(origins(piece));
        }
    }
    out
}
