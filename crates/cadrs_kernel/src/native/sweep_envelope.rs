//! What makes each point of the boundary of a body's sweep under a rigid motion, exactly.
//!
//! A point of the boundary is touched by the body at some instant t, in one of four ways: by a
//! face where the motion starts (t = 0, the face trailing there) or stops (t = 1, leading); by
//! a face in between, where its own point there moves along it (g = n · w = 0, n the face's
//! outward normal and w the point's velocity in the body's frame: the face's contact, whose
//! locus over t is a sheet of the envelope); or by an edge whose two faces lead and trail
//! there. [`Env::maker`] finds which for a point near the boundary and moves the point onto
//! it: the nearest point of that maker's sheet.

// (Some of it is called only by the debugging switches and the tests.)
#![allow(dead_code)]

use super::math::*;
use super::mesh_distance::MeshDistance;
use super::sweep_tube::Motion;
use super::tol;
use super::topo::Body;
use std::f64::consts::TAU;

#[path = "sweep_band.rs"]
pub(crate) mod band;
#[path = "sweep_contact.rs"]
mod contact;
#[path = "sweep_cross.rs"]
mod cross;
#[path = "sweep_edges.rs"]
mod edges;
#[path = "sweep_keep.rs"]
pub(crate) mod keep;
#[path = "sweep_proved.rs"]
pub(crate) mod proved;
#[path = "sweep_replay.rs"]
mod replay;
#[path = "sweep_ring.rs"]
mod ring;
#[path = "sweep_spans.rs"]
mod spans;
#[path = "sweep_trim.rs"]
mod trim;

type M3 = nalgebra::Matrix3<f64>;

/// What touches a point of a sweep's boundary.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Maker {
    /// The face where the motion starts, at its (u, v).
    Start { face: usize, uv: P2 },
    /// The face where the motion stops, at its (u, v).
    End { face: usize, uv: P2 },
    /// The face's contact at t, at its (u, v).
    Face { face: usize, uv: P2, t: f64 },
    /// The edge's point of parameter s at t.
    Edge { edge: usize, s: f64, t: f64 },
}

/// How many instants the motion is sampled at for a point's nearest.
const SAMPLES: usize = 2048;
pub(crate) static COUNT: [std::sync::atomic::AtomicUsize; 9] =
    [const { std::sync::atomic::AtomicUsize::new(0) }; 9];
/// Adds the milliseconds since `since` to a counter.
fn spent(k: usize, since: web_time::Instant) {
    COUNT[k].fetch_add(
        since.elapsed().as_micros() as usize,
        std::sync::atomic::Ordering::Relaxed,
    );
}

/// How near a face's boundary a foot is not told within the face by its polygon (mm): twice
/// what [`Env`]'s polygons keep to their loops.
const RIM: f64 = 0.002;

/// The faces about a vertex in their tangent planes there: which of them a point near it is
/// by. (How far off that one the point is its own surface says: [`Env::height`].)
#[derive(Default)]
struct Fan {
    /// Each face's outward normal, the way out of the vertex along the edge its loop leaves
    /// by, the angle from there across the face to the edge its loop comes in by, and the
    /// face with the vertex in its (u, v).
    sectors: Vec<(V3, V3, f64, (usize, P2))>,
    /// Each edge's way out of the vertex, the edge and its parameter there.
    rays: Vec<(V3, usize, f64)>,
    /// The normals summed, each by its angle: the side of a point nearest the vertex itself
    /// (Bærentzen and Aanæs, "Signed distance computation using the angle weighted
    /// pseudonormal", 2005).
    apex: V3,
}

/// Every vertex's [`Fan`].
fn fans(b: &Body) -> Vec<Fan> {
    let mut fans: Vec<Fan> = (0..b.verts.len()).map(|_| Fan::default()).collect();
    for (fi, f) in b.faces.iter().enumerate() {
        for l in &f.loops {
            for (i, c) in l.iter().enumerate() {
                let prev = &l[(i + l.len() - 1) % l.len()];
                let (e, before) = (&b.edges[c.edge], &b.edges[prev.edge]);
                if e.degenerate || before.degenerate {
                    continue;
                }
                let (v, s) = if c.fwd {
                    (e.v[0], e.t[0])
                } else {
                    (e.v[1], e.t[1])
                };
                let came = if prev.fwd { before.t[1] } else { before.t[0] };
                let way = |edge: &super::topo::Edge, at: f64, fwd: bool| {
                    (edge.curve.d1(at).1 * if fwd { 1.0 } else { -1.0 }).try_normalize(tol::TINY)
                };
                let (Some(out), Some(back)) = (way(e, s, c.fwd), way(before, came, !prev.fwd))
                else {
                    continue;
                };
                let q = c.pc.point(s);
                let n = f.surf.normal(q.x, q.y) * if f.sense { 1.0 } else { -1.0 };
                let angle = out.cross(&back).dot(&n).atan2(out.dot(&back));
                let angle = if angle <= 0.0 { angle + TAU } else { angle };
                let fan = &mut fans[v];
                fan.sectors.push((n, out, angle, (fi, P2::new(q.x, q.y))));
                fan.rays.push((out, c.edge, s));
                fan.apex += n * angle;
            }
        }
    }
    fans
}

/// A body and its motion, prepared for [`Env::maker`].
pub(crate) struct Env<'a> {
    /// Its own number among the envelopes made, from one up.
    name: u64,
    b: &'a Body,
    motion: &'a Motion<'a>,
    md: MeshDistance,
    size: f64,
    /// How far the mesh may be off the body.
    defl: f64,
    /// How far the body's own edges and vertices may be off its faces, at least a ten
    /// millionth of its size: nearer than this two sheets are one, and a point is not inside.
    slack: f64,
    places: Vec<(M3, V3)>,
    edge_faces: super::topo::EdgeFaces,
    /// How far a point of the body's frame moves from one sample to the next, at most: its
    /// turn's part (times the point's distance from the origin) and its shift's.
    stride: (f64, f64),
    /// Each face's loops in its (u, v), to a thousandth of a millimetre.
    polys: Vec<Vec<Vec<P2>>>,
    /// The edges' regions of the contact set, the faces' curves on them and the contacts
    /// at the motion's ends, once made ([`Env::contact_made`]).
    #[allow(clippy::type_complexity)]
    edges_made: std::sync::OnceLock<(
        Vec<contact::EdgeLoop>,
        Vec<contact::LeadArc>,
        Vec<contact::TimeLink>,
    )>,
    /// Each edge's [`Env::shut`], once asked for.
    shut_made: std::sync::OnceLock<Vec<bool>>,
    /// How many cells the last contact set is without for another reason than being within
    /// the sweep: refused, of no extent, or a hole shut. Where there are none, an edge of the
    /// set with one cell is beside a contact the sweep covers.
    pub(super) unburied: std::sync::atomic::AtomicUsize,
    /// The faces' sheets fitted so far ([`contact::Fits`]).
    /// The box of each face's loops in its (u, v); None of a face with none.
    uv_boxes: Vec<Option<(P2, P2)>>,
    /// Each face's domain by those loops, made once.
    domains: Vec<super::uvdomain::KeptDomain>,
    /// Each edge's box, grown by the longest of 32 chords along it.
    edge_boxes: Vec<Bbox>,
    fans: Vec<Fan>,
}

impl<'a> Env<'a> {
    /// None for a body whose mesh doesn't close.
    pub(crate) fn new(b: &'a Body, motion: &'a Motion<'a>) -> Option<Self> {
        let size = b.bbox().diagonal().max(tol::point());
        let defl = tol::REL_POINT.sqrt() * size;
        let places: Vec<(M3, V3)> = (0..=SAMPLES)
            .map(|i| motion.place(i as f64 / SAMPLES as f64))
            .collect();
        let mut stride = (0.0f64, 0.0f64);
        for w in places.windows(2) {
            // (x ↦ Rᵀ(x − d): the turn's part by the matrices' difference, the shift's apart.)
            stride.0 = stride.0.max((w[1].0 - w[0].0).norm());
            stride.1 = stride
                .1
                .max((w[1].0.tr_mul(&w[1].1) - w[0].0.tr_mul(&w[0].1)).norm());
        }
        let polys: Vec<Vec<Vec<P2>>> = b
            .faces
            .iter()
            .map(|f| super::classify::face_polygons_coarse(b, f, 100.0))
            .collect();
        static NAMES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Some(Env {
            name: NAMES.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            b,
            motion,
            md: MeshDistance::new(b, defl)?,
            size,
            defl,
            slack: b
                .edges
                .iter()
                .map(|e| e.tol)
                .chain(b.verts.iter().map(|v| v.tol))
                .fold(tol::REL_CONFUSION * size, f64::max),
            stride,
            places,
            edge_faces: b.edge_faces(),
            edges_made: Default::default(),
            shut_made: Default::default(),
            unburied: Default::default(),
            uv_boxes: polys
                .iter()
                .map(|polys| {
                    let first = *polys.iter().flatten().next()?;
                    Some(
                        polys
                            .iter()
                            .flatten()
                            .fold((first, first), |(lo, hi), p| (lo.inf(p), hi.sup(p))),
                    )
                })
                .collect(),
            fans: fans(b),
            domains: b
                .faces
                .iter()
                .zip(&polys)
                .map(|(f, polys)| super::uvdomain::KeptDomain::new(&f.surf, polys))
                .collect(),
            polys,
            edge_boxes: b
                .edges
                .iter()
                .map(|e| {
                    let mut bb = Bbox::empty();
                    if e.degenerate {
                        return bb;
                    }
                    let at = |i: usize| e.curve.point(e.t[0] + (e.t[1] - e.t[0]) * i as f64 / 32.0);
                    let mut chord = 0.0f64;
                    for i in 0..=32 {
                        bb.add(&at(i));
                        if i > 0 {
                            chord = chord.max((at(i) - at(i - 1)).norm());
                        }
                    }
                    bb.grow(chord)
                })
                .collect(),
        })
    }

    /// Whether a maker's instant is one of the motion's: a sheet followed past its ends
    /// ([`Env::foot`]) is no boundary there.
    fn in_motion(m: &Maker) -> bool {
        match *m {
            Maker::Start { .. } | Maker::End { .. } => true,
            Maker::Face { t, .. } | Maker::Edge { t, .. } => (0.0..=1.0).contains(&t),
        }
    }

    /// Where three sheets that all hold one vertex's path meet, within `reach` of x, with
    /// each's maker there. They are tangent or cross all along the path, so the point is
    /// where the path starts or ends (one of them a face at an end), where a face's contact
    /// reaches the vertex, or where two edges' sweeps are tangent (the vertex moving in their
    /// plane): the instant of those nearest the makers' own. None for makers of no common
    /// vertex.
    fn at_vertex(&self, ms: &[Maker], x: &P3, reach: f64) -> Option<(P3, Vec<Maker>)> {
        let verts = |m: &Maker| -> Vec<usize> {
            match *m {
                Maker::Edge { edge, .. } => self.b.edges[edge].v.to_vec(),
                Maker::Start { face, .. } | Maker::End { face, .. } | Maker::Face { face, .. } => {
                    self.b.faces[face]
                        .loops
                        .iter()
                        .flatten()
                        .flat_map(|c| self.b.edges[c.edge].v)
                        .collect()
                }
            }
        };
        let mut common = verts(&ms[0]);
        for m in &ms[1..] {
            let of = verts(m);
            common.retain(|v| of.contains(v));
        }
        common.sort_unstable();
        common.dedup();
        if common.is_empty() && crate::native::env_flag!("CADRS_SWEEP_VERTEX") {
            eprintln!(
                "    no vertex of {ms:?}: {:?}",
                ms.iter().map(verts).collect::<Vec<_>>()
            );
        }
        let mean = {
            let ts: Vec<f64> = ms
                .iter()
                .filter_map(|m| match *m {
                    Maker::Face { t, .. } | Maker::Edge { t, .. } => Some(t),
                    _ => None,
                })
                .collect();
            ts.iter().sum::<f64>() / ts.len().max(1) as f64
        };
        let mut best: Option<(f64, P3, Vec<Maker>)> = None;
        for v in common {
            let p = self.b.verts[v].p;
            // Each maker's own parameters at the vertex.
            let uv = |face: usize| {
                let (u, v) = self.b.faces[face].surf.project(&p, None);
                P2::new(u, v)
            };
            let s_of = |edge: usize| {
                let e = &self.b.edges[edge];
                if e.v[0] == v { e.t[0] } else { e.t[1] }
            };
            let dir = |edge: usize| self.b.edges[edge].curve.d1(s_of(edge)).1.normalize();
            let starts = ms.iter().any(|m| matches!(m, Maker::Start { .. }));
            let ends = ms.iter().any(|m| matches!(m, Maker::End { .. }));
            let mut instants: Vec<f64> = Vec::new();
            match (starts, ends) {
                (true, true) => continue,
                (true, false) => instants.push(0.0),
                (false, true) => instants.push(1.0),
                (false, false) => {
                    // The conditions' roots by secant from the makers' mean instant.
                    let mut conditions: Vec<Box<dyn Fn(f64) -> f64 + '_>> = Vec::new();
                    for m in ms {
                        if let Maker::Face { face, .. } = *m {
                            let at = uv(face);
                            conditions.push(Box::new(move |t| self.lead(face, at, t)));
                        }
                    }
                    let edges: Vec<usize> = ms
                        .iter()
                        .filter_map(|m| match *m {
                            Maker::Edge { edge, .. } => Some(edge),
                            _ => None,
                        })
                        .collect();
                    for (i, &a) in edges.iter().enumerate() {
                        for &z in &edges[i + 1..] {
                            let (da, dz) = (dir(a), dir(z));
                            let across = da.cross(&dz);
                            if across.norm() > tol::ANGULAR_POINT {
                                let across = across.normalize();
                                conditions.push(Box::new(move |t| self.speed(t, &p).dot(&across)));
                            }
                        }
                    }
                    let dt = 1.0 / SAMPLES as f64;
                    for f in &conditions {
                        let (mut a, mut z) = ((mean - dt).max(0.0), (mean + dt).min(1.0));
                        let (mut fa, mut fz) = (f(a), f(z));
                        for _ in 0..40 {
                            if (fz - fa).abs() <= f64::MIN_POSITIVE {
                                break;
                            }
                            let next = (z - fz * (z - a) / (fz - fa)).clamp(0.0, 1.0);
                            (a, fa) = (z, fz);
                            z = next;
                            fz = f(z);
                            if (z - a).abs() <= tol::REL_FINE {
                                instants.push(z);
                                break;
                            }
                        }
                    }
                }
            }
            if crate::native::env_flag!("CADRS_SWEEP_VERTEX") {
                eprintln!(
                    "    vertex {v} of {ms:?}: mean {mean:.4}, instants {instants:?}, off {:?}",
                    instants
                        .iter()
                        .map(|&t| {
                            let pl = self.motion.place(t);
                            (P3::from(pl.0 * p.coords + pl.1) - x).norm()
                        })
                        .collect::<Vec<_>>()
                );
            }
            for t in instants {
                let pl = self.motion.place(t);
                let w = P3::from(pl.0 * p.coords + pl.1);
                let off = (w - x).norm();
                if off > reach || best.as_ref().is_some_and(|b| b.0 <= off) {
                    continue;
                }
                let at = ms
                    .iter()
                    .map(|m| match *m {
                        Maker::Start { face, .. } => Maker::Start { face, uv: uv(face) },
                        Maker::End { face, .. } => Maker::End { face, uv: uv(face) },
                        Maker::Face { face, .. } => Maker::Face {
                            face,
                            uv: uv(face),
                            t,
                        },
                        Maker::Edge { edge, .. } => Maker::Edge {
                            edge,
                            s: s_of(edge),
                            t,
                        },
                    })
                    .collect();
                best = Some((off, w, at));
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// Where the path of a vertex two of three makers share (their sheets one surface across
    /// it, or creased along it) goes through the third's sheet, within `reach` of x, with
    /// each's maker there.
    fn path_through(&self, ms: &[Maker], x: &P3, reach: f64) -> Option<(P3, Vec<Maker>)> {
        let verts = |m: &Maker| -> Vec<usize> {
            match *m {
                Maker::Edge { edge, .. } => self.b.edges[edge].v.to_vec(),
                Maker::Face { face, .. } => self.b.faces[face]
                    .loops
                    .iter()
                    .flatten()
                    .flat_map(|c| self.b.edges[c.edge].v)
                    .collect(),
                Maker::Start { .. } | Maker::End { .. } => Vec::new(),
            }
        };
        let instant = |m: &Maker| match *m {
            Maker::Face { t, .. } | Maker::Edge { t, .. } => t,
            Maker::Start { .. } => 0.0,
            Maker::End { .. } => 1.0,
        };
        let mut best: Option<(f64, P3, Vec<Maker>)> = None;
        for k in 0..3 {
            let (i, j) = ((k + 1) % 3, (k + 2) % 3);
            let of = verts(&ms[j]);
            for v in verts(&ms[i]).into_iter().filter(|v| of.contains(v)) {
                let p = self.b.verts[v].p;
                let at = |t: f64| {
                    let pl = self.motion.place(t);
                    P3::from(pl.0 * p.coords + pl.1)
                };
                // How far the vertex is off the third's sheet at t, along the sheet's normal.
                let mut third = ms[k];
                let mut off = |t: f64| -> Option<f64> {
                    let w = at(t);
                    let (m, foot) = self.foot(&third, &w)?;
                    third = m;
                    Some((w - foot).dot(&self.normal(&m)))
                };
                let dt = 1.0 / SAMPLES as f64;
                let mean = 0.5 * (instant(&ms[i]) + instant(&ms[j]));
                let (mut a, mut z) = ((mean - dt).max(0.0), (mean + dt).min(1.0));
                let (Some(mut fa), Some(mut fz)) = (off(a), off(z)) else {
                    continue;
                };
                let mut root = None;
                for _ in 0..40 {
                    if fz.abs() <= tol::REL_FINE * self.size {
                        root = Some(z);
                        break;
                    }
                    if (fz - fa).abs() <= f64::MIN_POSITIVE {
                        break;
                    }
                    let next = (z - fz * (z - a) / (fz - fa)).clamp(0.0, 1.0);
                    (a, fa) = (z, fz);
                    z = next;
                    let Some(f) = off(z) else {
                        break;
                    };
                    fz = f;
                }
                let Some(t) = root else {
                    continue;
                };
                let w = at(t);
                let far = (w - x).norm();
                if far > reach || best.as_ref().is_some_and(|b| b.0 <= far) {
                    continue;
                }
                let Some((third, foot)) = self.foot(&third, &w) else {
                    continue;
                };
                if (foot - w).norm() > tol::REL_POINT * self.size {
                    continue;
                }
                let here = |m: &Maker| match *m {
                    Maker::Face { face, .. } => {
                        let (u, v) = self.b.faces[face].surf.project(&p, None);
                        Maker::Face {
                            face,
                            uv: P2::new(u, v),
                            t,
                        }
                    }
                    Maker::Edge { edge, .. } => {
                        let e = &self.b.edges[edge];
                        Maker::Edge {
                            edge,
                            s: if e.v[0] == v { e.t[0] } else { e.t[1] },
                            t,
                        }
                    }
                    other => other,
                };
                let mut made = vec![third; 3];
                made[i] = here(&ms[i]);
                made[j] = here(&ms[j]);
                best = Some((far, w, made));
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// No more than how far p is from an edge: from its box.
    fn edge_far(&self, edge: usize, p: &P3) -> f64 {
        let bb = &self.edge_boxes[edge];
        let d = |x: f64, lo: f64, hi: f64| (lo - x).max(x - hi).max(0.0);
        V3::new(
            d(p.x, bb.min.x, bb.max.x),
            d(p.y, bb.min.y, bb.max.y),
            d(p.z, bb.min.z, bb.max.z),
        )
        .norm()
    }

    /// x in the body's frame at a place.
    fn seat(pl: &(M3, V3), x: &P3) -> P3 {
        P3::from(pl.0.tr_mul(&(x.coords - pl.1)))
    }

    /// A point of the body's frame, its velocity in that frame at t.
    fn speed(&self, t: f64, p: &P3) -> V3 {
        self.jet1(t).rate(&p.coords)
    }

    /// The motion's place and rate at t ([`Motion::jet1`]): the one this thread made last
    /// for that t, where it has it. (A contact followed at one instant asks at every step.)
    fn jet1(&self, t: f64) -> super::sweep_tube::Jet {
        type Kept = Vec<(u64, u64, super::sweep_tube::Jet)>;
        thread_local! {
            static KEPT: std::cell::RefCell<Kept> = const { std::cell::RefCell::new(Vec::new()) };
        }
        const SLOTS: usize = 64;
        let bits = t.to_bits();
        let slot =
            (bits.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> (64 - SLOTS.trailing_zeros())) as usize;
        KEPT.with_borrow_mut(|kept| {
            if kept.is_empty() {
                // (No envelope has the name 0.)
                kept.resize(SLOTS, (0, 0, self.motion.jet1(t)));
            }
            let at = &mut kept[slot];
            if at.0 != self.name || at.1 != bits {
                *at = (self.name, bits, self.motion.jet1(t));
            }
            at.2
        })
    }

    /// The instants at which the body's mesh comes nearest x, each a dip of its distance over
    /// the motion no farther than `reach`: (distance, t), the nearest first.
    pub(crate) fn dips(&self, x: &P3, reach: f64) -> Vec<(f64, f64)> {
        self.dips_in(x, reach, &self.scan(x, reach, None))
    }

    /// How far a point of the swept frame moves in the body's from one sample to the next.
    fn step(&self, x: &P3) -> f64 {
        let mut was = Self::seat(&self.places[0], x);
        let mut most = tol::TINY;
        for place in &self.places[1..] {
            let p = Self::seat(place, x);
            most = most.max((p - was).norm());
            was = p;
        }
        most
    }

    /// The reach at which to scan x so that the scans of points within `near` of it, at
    /// `reach`, can go by its samples ([`Env::scan`]'s `under`).
    fn reach_over(&self, x: &P3, reach: f64, near: f64) -> f64 {
        reach + near + 2.0 * self.step(x)
    }

    /// The mesh's signed distance from x at each sample of the motion, infinite or a lower
    /// bound where it is farther than `reach` by two samples' movement. `under` is such a
    /// scan of a point `under.2` from x, made at reach `under.1`: where that one was far
    /// enough, this one is not measured.
    fn scan(&self, x: &P3, reach: f64, under: Option<(&[f64], f64, f64)>) -> Vec<f64> {
        let t0 = web_time::Instant::now();
        let v = self.scan_(x, reach, under);
        spent(5, t0);
        v
    }
    fn scan_(&self, x: &P3, reach: f64, under: Option<(&[f64], f64, f64)>) -> Vec<f64> {
        let step = self.step(x);
        let mut vals = vec![f64::INFINITY; self.places.len()];
        let mut i = 0;
        COUNT[0].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        while i < vals.len() {
            if let Some((of, _, apart)) = under {
                let bound = of[i] - apart;
                if bound > reach + 2.0 * step {
                    vals[i] = bound;
                    i += 1;
                    continue;
                }
            }
            COUNT[1].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let p = Self::seat(&self.places[i], x);
            // (Signed only where it is near: the sign of a far point is not asked.)
            if let Some(near) = self.md.nearest_under(&p, reach + 2.0 * step) {
                vals[i] = near.0;
                i += 1;
                continue;
            }
            let far = self.md.distance_under(&p, reach + 16.0 * step);
            // (The samples after a far one are no nearer than it less how far the point has
            // moved by then: they are bounded, not measured.)
            vals[i] = far;
            i += 1;
            while i < vals.len() {
                let bound = far - (Self::seat(&self.places[i], x) - p).norm();
                if bound <= reach + 2.0 * step {
                    break;
                }
                vals[i] = bound;
                i += 1;
            }
        }
        vals
    }

    /// [`Env::dips`] from x's [`Env::scan`] at `reach` or more.
    fn dips_in(&self, x: &P3, reach: f64, vals: &[f64]) -> Vec<(f64, f64)> {
        let t0 = web_time::Instant::now();
        let v = self.dips_in_(x, reach, vals);
        spent(6, t0);
        v
    }
    fn dips_in_(&self, x: &P3, reach: f64, vals: &[f64]) -> Vec<(f64, f64)> {
        let step = self.step(x);
        let n = vals.len();
        let f = |t: f64| self.md.distance(&Self::seat(&self.motion.place(t), x));
        let g = 0.5 * (5f64.sqrt() - 1.0);
        let mut out = Vec::new();
        // (A sample is compared with the nearest ones measured: one passed over is no less.)
        let mut before = f64::INFINITY;
        for i in 0..n {
            if !vals[i].is_finite() {
                continue;
            }
            let was = std::mem::replace(&mut before, vals[i]);
            let after = vals[i + 1..]
                .iter()
                .copied()
                .find(|v| v.is_finite())
                .unwrap_or(f64::INFINITY);
            if vals[i] > was || vals[i] >= after || vals[i] > reach + 2.0 * step {
                continue;
            }
            let dt = 1.0 / SAMPLES as f64;
            let (mut a, mut z) = (
                (i as f64 - 1.0).max(0.0) * dt,
                ((i + 1) as f64).min(SAMPLES as f64) * dt,
            );
            let (mut c, mut d) = (z - g * (z - a), a + g * (z - a));
            let (mut fc, mut fd) = (f(c), f(d));
            COUNT[2].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            for _ in 0..24 {
                if fc < fd {
                    (z, d, fd) = (d, c, fc);
                    c = z - g * (z - a);
                    fc = f(c);
                } else {
                    (a, c, fc) = (c, d, fd);
                    d = a + g * (z - a);
                    fd = f(d);
                }
            }
            let (v, t) = [(fc, c), (fd, d), (vals[i], i as f64 * dt)]
                .into_iter()
                .min_by(|p, q| p.0.total_cmp(&q.0))
                .unwrap_or((vals[i], i as f64 * dt));
            if v <= reach {
                out.push((v, t));
            }
        }
        out.sort_by(|p, q| p.0.total_cmp(&q.0));
        out
    }

    /// The face's outward normal at (u, v), in the body's frame.
    fn out(&self, face: usize, uv: P2) -> V3 {
        let f = &self.b.faces[face];
        f.surf.normal(uv.x, uv.y) * if f.sense { 1.0 } else { -1.0 }
    }

    /// g of a face at its (u, v) and t: how fast its point there moves outward.
    fn lead(&self, face: usize, uv: P2, t: f64) -> f64 {
        let p = self.b.faces[face].surf.eval(uv.x, uv.y);
        self.out(face, uv).dot(&self.speed(t, &p))
    }

    /// How open a face's contact at its (u, v) and t lies: the second derivative in t of how
    /// far out of the body the contact's point in space is, so negative where the instants
    /// beside t cover it (the papers' θ, arXiv 1305.7351 Theorem 39, the other way up).
    pub(crate) fn exposure(&self, face: usize, uv: P2, t: f64) -> Option<f64> {
        let d = self.b.faces[face].surf.d2(uv.x, uv.y);
        let n = self.out(face, uv);
        let j = self.motion.jet(t);
        // In the body's frame a point p moves by ω p + c; those two's rates in t.
        let (turn, shift) = (j.r[0].tr_mul(&j.r[1]), j.r[0].tr_mul(&j.d[1]));
        let turn_rate = j.r[1].tr_mul(&j.r[1]) + j.r[0].tr_mul(&j.r[2]);
        let shift_rate = j.r[1].tr_mul(&j.d[1]) + j.r[0].tr_mul(&j.d[2]);
        let w = turn * d[0] + shift;
        let (e, f, g) = (d[1].dot(&d[1]), d[1].dot(&d[2]), d[2].dot(&d[2]));
        let det = e * g - f * f;
        if det.abs() < tol::TINY {
            return None;
        }
        let (wu, wv) = (w.dot(&d[1]), w.dot(&d[2]));
        let (a, b) = ((g * wu - f * wv) / det, (e * wv - f * wu) / det);
        let bend = a * a * d[3].dot(&n) + 2.0 * a * b * d[4].dot(&n) + b * b * d[5].dot(&n);
        Some(-bend + n.dot(&(turn * w - turn_rate * d[0] - shift_rate)))
    }

    /// The way a maker's sheet faces at its point, in the world: a face's outward normal, or
    /// across an edge and its velocity (either way round).
    pub(crate) fn normal(&self, m: &Maker) -> V3 {
        match *m {
            Maker::Start { face, uv } => self.motion.place(0.0).0 * self.out(face, uv),
            Maker::End { face, uv } => self.motion.place(1.0).0 * self.out(face, uv),
            Maker::Face { face, uv, t } => self.motion.place(t).0 * self.out(face, uv),
            Maker::Edge { edge, s, t } => {
                let (p, d) = self.b.edges[edge].curve.d1(s);
                let j = self.motion.jet(t);
                (j.r[0] * d)
                    .cross(&(j.r[1] * p.coords + j.d[1]))
                    .try_normalize(tol::TINY)
                    .unwrap_or(V3::zeros())
            }
        }
    }

    /// Whether the face, touching x at t at its (u, v), has x outside it just before and just
    /// after: else the instants beside t cover x, and the contact is inside the sweep.
    fn touches_from_inside(&self, face: usize, x: &P3, uv: P2, t: f64) -> bool {
        let surf = &self.b.faces[face].surf;
        let dt = 1.0 / SAMPLES as f64;
        [t - dt, t + dt].iter().all(|&tt| {
            let p = Self::seat(&self.motion.place(tt), x);
            let (u, v) = surf.project(&p, Some((uv.x, uv.y)));
            (p - surf.eval(u, v)).dot(&self.out(face, P2::new(u, v))) >= -tol::REL * self.size
        })
    }

    /// The point of a face's envelope sheet nearest x, from (u, v, t): the face's point whose
    /// velocity lies along it and from which x lies along the normal.
    fn on_sheet(&self, face: usize, x: &P3, mut q: [f64; 3]) -> Option<([f64; 3], P3)> {
        let s = &self.b.faces[face].surf;
        let res = |q: &[f64; 3]| -> ([f64; 3], P3) {
            let (p, su, sv) = s.d1(q[0], q[1]);
            let j = self.motion.jet(q[2]);
            let w = j.r[0] * p.coords + j.d[0];
            let off = w - x.coords;
            let n = su.cross(&sv);
            let vel = j.r[0].tr_mul(&(j.r[1] * p.coords + j.d[1]));
            (
                [
                    n.dot(&vel) / n.norm().max(tol::TINY),
                    off.dot(&(j.r[0] * su)) / su.norm().max(tol::TINY),
                    off.dot(&(j.r[0] * sv)) / sv.norm().max(tol::TINY),
                ],
                P3::from(w),
            )
        };
        // (The unknowns' scales: a step of each that moves the point about as far.)
        let (_, su, sv) = s.d1(q[0], q[1]);
        let p0 = s.eval(q[0], q[1]);
        let scale = [
            1.0 / su.norm().max(tol::TINY),
            1.0 / sv.norm().max(tol::TINY),
            1.0 / self.speed(q[2], &p0).norm().max(tol::TINY),
        ];
        for _ in 0..40 {
            let (r, w) = res(&q);
            let speed = self
                .speed(q[2], &P3::from(s.eval(q[0], q[1]).coords))
                .norm();
            if r[0].abs() <= tol::REL * speed.max(tol::TINY)
                && r[1].abs().max(r[2].abs()) <= tol::REL_FINE * self.size
            {
                return Some((q, w));
            }
            let mut jac = M3::zeros();
            for k in 0..3 {
                let h = tol::DIFF_STEP * self.size * scale[k];
                let mut qq = q;
                qq[k] += h;
                let (rr, _) = res(&qq);
                for i in 0..3 {
                    jac[(i, k)] = (rr[i] - r[i]) / h;
                }
            }
            let step = jac.lu().solve(&V3::new(-r[0], -r[1], -r[2]))?;
            // (No farther than a tenth of the size at a time.)
            let far = (0..3).map(|k| step[k].abs() / scale[k]).fold(0.0, f64::max);
            let damp = (0.1 * self.size / far.max(tol::TINY)).min(1.0);
            for k in 0..3 {
                q[k] += damp * step[k];
            }
            if !q.iter().all(|v| v.is_finite()) {
                return None;
            }
        }
        None
    }

    /// The point of an edge's sweep nearest x, from (s, t).
    fn on_edge_sweep(&self, edge: usize, x: &P3, mut q: [f64; 2]) -> Option<([f64; 2], P3)> {
        let e = &self.b.edges[edge];
        let res = |q: &[f64; 2]| -> ([f64; 2], P3) {
            let (p, d) = e.curve.d1(q[0]);
            let j = self.motion.jet(q[1]);
            let w = j.r[0] * p.coords + j.d[0];
            let off = w - x.coords;
            let vel = j.r[1] * p.coords + j.d[1];
            (
                [
                    off.dot(&(j.r[0] * d)) / d.norm().max(tol::TINY),
                    off.dot(&vel) / vel.norm().max(tol::TINY),
                ],
                P3::from(w),
            )
        };
        let (p0, d0) = e.curve.d1(q[0]);
        let scale = [
            1.0 / d0.norm().max(tol::TINY),
            1.0 / self.speed(q[1], &p0).norm().max(tol::TINY),
        ];
        for _ in 0..40 {
            let (r, w) = res(&q);
            if r[0].abs().max(r[1].abs()) <= tol::REL_FINE * self.size {
                return Some((q, w));
            }
            let mut jac = nalgebra::Matrix2::<f64>::zeros();
            for k in 0..2 {
                let h = tol::DIFF_STEP * self.size * scale[k];
                let mut qq = q;
                qq[k] += h;
                let (rr, _) = res(&qq);
                for i in 0..2 {
                    jac[(i, k)] = (rr[i] - r[i]) / h;
                }
            }
            let step = jac.lu().solve(&nalgebra::Vector2::new(-r[0], -r[1]))?;
            let far = (0..2).map(|k| step[k].abs() / scale[k]).fold(0.0, f64::max);
            let damp = (0.1 * self.size / far.max(tol::TINY)).min(1.0);
            for k in 0..2 {
                q[k] += damp * step[k];
            }
            if !q.iter().all(|v| v.is_finite()) {
                return None;
            }
        }
        None
    }

    /// What makes the boundary at x (a point within `reach` of it), and the maker's own point
    /// nearest x; None when nothing of the body's comes that near as the boundary's maker would.
    pub(crate) fn maker(&self, x: &P3, reach: f64) -> Option<(Maker, P3)> {
        self.maker_from(x, reach, &[])
    }

    /// Whether a maker's sheet is the body's there: a face at an end within its bounds and
    /// trailing at the start or leading at the end; a contact within its face and the motion,
    /// touching from inside; an edge's sweep within the edge and the motion, one of its faces
    /// leading and the other trailing.
    pub(crate) fn valid(&self, m: &Maker) -> bool {
        let within = |face: usize, uv: P2| self.within_face(face, uv.x, uv.y);
        match *m {
            Maker::Start { face, uv } => within(face, uv) && self.lead(face, uv, 0.0) <= 0.0,
            Maker::End { face, uv } => within(face, uv) && self.lead(face, uv, 1.0) >= 0.0,
            Maker::Face { face, uv, t } => {
                t > 0.0
                    && t < 1.0
                    && within(face, uv)
                    && self.touches_from_inside(face, &self.point(m), uv, t)
            }
            Maker::Edge { edge, s, t } => {
                let e = &self.b.edges[edge];
                if s < e.t[0] || s > e.t[1] || !(0.0..=1.0).contains(&t) {
                    return false;
                }
                let pe = e.curve.point(s);
                let gs: Vec<f64> = self.edge_faces[edge]
                    .iter()
                    .map(|&fi| {
                        let (u, v) = self.b.faces[fi].surf.project(&pe, None);
                        self.lead(fi, P2::new(u, v), t)
                    })
                    .collect();
                gs.len() == 2 && gs[0] * gs[1] <= 0.0
            }
        }
    }

    /// [`Env::maker`], looking also where `seeds` (makers of points near x) say.
    pub(crate) fn maker_from(&self, x: &P3, reach: f64, seeds: &[Maker]) -> Option<(Maker, P3)> {
        // (One scan of the motion for x serves its candidates' points, all within reach.)
        let wide = self.reach_over(x, 4.0 * self.defl, reach + 2.0 * self.defl);
        let over = reach + 2.0 * self.defl;
        let vals = self.scan(x, wide.max(over), None);
        let t0 = web_time::Instant::now();
        let best = self.candidates_in(x, reach, seeds, &vals);
        spent(8, t0);
        // Of the sheets that pass here, the nearest whose point no instant covers.
        let kept: Vec<&(f64, Maker, P3)> = best
            .iter()
            .filter(|c| !self.buried_under(&c.2, Some((&vals, wide.max(over), (c.2 - x).norm()))))
            .collect();
        // (A sheet a seed is of before any other: a point between two sheets is of one of
        // them unless a third covers both there.)
        let seeded: Vec<&(f64, Maker, P3)> = kept
            .iter()
            .copied()
            .filter(|c| seeds.iter().any(|m| self.one_sheet(m, &c.1)))
            .collect();
        let kept = if seeded.is_empty() { kept } else { seeded };
        // (Sheets that lie on one another there: a face at an end before a contact's sheet
        // before an edge's sweep, then the lower index.)
        let nearest = kept.iter().map(|c| c.0).fold(f64::INFINITY, f64::min);
        let rank = |m: &Maker| match *m {
            Maker::Start { face, .. } => (0, face),
            Maker::End { face, .. } => (1, face),
            Maker::Face { face, .. } => (2, face),
            Maker::Edge { edge, .. } => (3, edge),
        };
        kept.into_iter()
            .filter(|c| c.0 <= nearest + self.slack)
            .min_by_key(|c| rank(&c.1))
            .map(|&(_, m, w)| (m, w))
    }

    /// The sheets that are the body's within `reach` of x, each with its distance, maker and
    /// point there, whether or not an instant covers the point.
    pub(crate) fn candidates(&self, x: &P3, reach: f64, seeds: &[Maker]) -> Vec<(f64, Maker, P3)> {
        let vals = self.scan(x, reach + 2.0 * self.defl, None);
        self.candidates_in(x, reach, seeds, &vals)
    }

    /// [`Env::candidates`] from x's [`Env::scan`] at `reach` and twice the mesh's error, or
    /// more.
    fn candidates_in(
        &self,
        x: &P3,
        reach: f64,
        seeds: &[Maker],
        vals: &[f64],
    ) -> Vec<(f64, Maker, P3)> {
        let reach = reach + 2.0 * self.defl;
        let ends = tol::REL_POINT;
        let mut best: Vec<(f64, Maker, P3)> = Vec::new();
        let take = |m: Maker, w: P3, best: &mut Vec<(f64, Maker, P3)>| {
            let d = (w - x).norm();
            if d <= reach {
                best.push((d, m, w));
            }
        };
        // Where to look: each dip's nearest face of the mesh, and each seed's own.
        type Start = (usize, f64, Option<(usize, f64)>);
        let mut starts: Vec<Start> = self
            .dips_in(x, reach, vals)
            .into_iter()
            .map(|(_, t)| {
                let p = Self::seat(&self.motion.place(t), x);
                (self.md.nearest(&p).1 as usize, t, None)
            })
            .collect();
        for m in seeds {
            starts.push(match *m {
                Maker::Start { face, .. } => (face, 0.0, None),
                Maker::End { face, .. } => (face, 1.0, None),
                Maker::Face { face, t, .. } => (face, t, None),
                Maker::Edge { edge, s, t } => (self.edge_faces[edge][0], t, Some((edge, s))),
            });
        }
        // (The faces across the edges near the point are looked at too, once: across a smooth
        // edge the contact is the next face's.)
        let mut k = 0;
        let first = starts.len();
        while k < starts.len() {
            let (face, t, seeded) = starts[k];
            k += 1;
            let p = Self::seat(&self.motion.place(t), x);
            let surf = &self.b.faces[face].surf;
            let (u, v) = surf.project(&p, None);
            let uv = P2::new(u, v);
            // The edges of the face that pass near the point, and the seed's.
            let mut near_edges: Vec<(usize, f64)> = self.b.faces[face]
                .loops
                .iter()
                .flatten()
                .filter(|c| !self.b.edges[c.edge].degenerate)
                .filter(|c| self.edge_far(c.edge, &p) <= reach + 4.0 * self.defl)
                .filter_map(|c| {
                    let e = &self.b.edges[c.edge];
                    let s = e.curve.closest(&p, e.t[0], e.t[1]);
                    ((e.curve.point(s) - p).norm() <= reach + 4.0 * self.defl)
                        .then_some((c.edge, s))
                })
                .collect();
            near_edges.extend(seeded);
            if k <= first {
                for &(edge, _) in &near_edges {
                    for &other in &self.edge_faces[edge] {
                        if !starts.iter().any(|s| s.0 == other && s.1 == t) {
                            starts.push((other, t, None));
                        }
                    }
                }
            }
            if t <= ends || t >= 1.0 - ends {
                // A face as the body has it at an end: trailing at the start, leading at the end.
                let t_end = if t <= ends { 0.0 } else { 1.0 };
                let g = self.lead(face, uv, t_end);
                let w = P3::from(
                    self.motion.place(t_end).0 * surf.eval(u, v).coords
                        + self.motion.place(t_end).1,
                );
                let on = self.within_face(face, u, v);
                if !on {
                } else if t_end == 0.0 && g <= 0.0 {
                    take(Maker::Start { face, uv }, w, &mut best);
                } else if t_end == 1.0 && g >= 0.0 {
                    take(Maker::End { face, uv }, w, &mut best);
                }
            }
            if let Some((q, w)) = self.on_sheet(face, x, [u, v, t])
                && q[2] > 0.0
                && q[2] < 1.0
                && self.within_face(face, q[0], q[1])
                && self.touches_from_inside(face, &w, P2::new(q[0], q[1]), q[2])
            {
                take(
                    Maker::Face {
                        face,
                        uv: P2::new(q[0], q[1]),
                        t: q[2],
                    },
                    w,
                    &mut best,
                );
            }
            for (edge, s) in near_edges {
                let e = &self.b.edges[edge];
                let Some((q, w)) = self.on_edge_sweep(edge, x, [s, t]) else {
                    continue;
                };
                if q[0] < e.t[0] || q[0] > e.t[1] || q[1] < 0.0 || q[1] > 1.0 {
                    continue;
                }
                // One of its faces leading there and the other trailing.
                let pe = e.curve.point(q[0]);
                let gs: Vec<f64> = self.edge_faces[edge]
                    .iter()
                    .map(|&fi| {
                        let (u, v) = self.b.faces[fi].surf.project(&pe, None);
                        self.lead(fi, P2::new(u, v), q[1])
                    })
                    .collect();
                if gs.len() == 2 && gs[0] * gs[1] <= 0.0 {
                    take(
                        Maker::Edge {
                            edge,
                            s: q[0],
                            t: q[1],
                        },
                        w,
                        &mut best,
                    );
                }
            }
        }
        best
    }

    /// How far p is out of a face's own surface, `uv` a point of it beside p. `flat` is how
    /// far it is out of the tangent plane there, which is off a curved face by the square of
    /// the way to p over twice its radius: at a fillet's edge more than the slack within a
    /// thousandth of a millimetre, and a crease of the sweep beside that edge was told held
    /// within the body.
    fn height(&self, face: usize, uv: &P2, p: &P3, flat: f64) -> f64 {
        let surf = &self.b.faces[face].surf;
        if matches!(surf, crate::native::Surface::Plane { .. }) {
            return flat;
        }
        let (u, v) = surf.project(p, Some((uv.x, uv.y)));
        let off = p - surf.eval(u, v);
        if off.norm() <= (p - surf.eval(uv.x, uv.y)).norm() {
            off.dot(&self.out(face, P2::new(u, v)))
        } else {
            flat
        }
    }

    /// How far p, `off` from the edge's point at s, is out of the body by the edge's two
    /// faces, negative within it: which of them it is by from their tangent planes there,
    /// how far off it from the face itself.
    fn wedge(&self, edge: usize, s: f64, off: &V3, p: &P3) -> Option<f64> {
        let along = self.b.edges[edge].curve.d1(s).1.try_normalize(tol::TINY)?;
        let mut sides = self.edge_faces[edge].iter().filter_map(|&f| {
            let o = self.b.faces[f]
                .loops
                .iter()
                .flatten()
                .find(|o| o.edge == edge)?;
            let q = o.pc.point(s);
            let q = P2::new(q.x, q.y);
            Some((self.out(f, q), o.fwd, (f, q)))
        });
        let ((na, fwd, at_a), (nb, _, at_b)) = (sides.next()?, sides.next()?);
        // (As `fillet::edge_convexity`: negative where the edge is convex.)
        let (first, second) = if fwd { (na, nb) } else { (nb, na) };
        let turn = (-second.cross(&along)).dot(&first);
        let a = self.height(at_a.0, &at_a.1, p, off.dot(&na));
        let z = self.height(at_b.0, &at_b.1, p, off.dot(&nb));
        // Whether the point is over each face (on its side of the edge), and how far it is
        // from the edge's line: its distance where it is over neither.
        let way = if fwd { along } else { -along };
        let over = [
            off.dot(&na.cross(&way)) >= 0.0,
            off.dot(&nb.cross(&way)) <= 0.0,
        ];
        let ridge = (off - along * off.dot(&along)).norm();
        // Over one face only, by that one: the other's surface goes on past the edge where the
        // face does not, and of two that barely turn there may come to either side of a point
        // of this one. Two planes say the same as both did (`lean/Sweep/Wedge.lean`,
        // `convex_over_one`, `hollow_over_one`); do not ask the other: a point on a face
        // beside a barely hollow edge was told as deep in the body as it is from the edge.
        Some(match over {
            [true, false] => a,
            [false, true] => z,
            // (Smooth there.)
            _ if turn.abs() <= tol::ANGULAR => 0.5 * (a + z),
            [false, false] => ridge.copysign(turn) * -1.0,
            [true, true] if turn < 0.0 => a.max(z),
            // (In a hollow edge's nook, or under the nearer face it is under.)
            [true, true] if a > 0.0 && z > 0.0 => a.min(z),
            [true, true] => [a, z]
                .into_iter()
                .filter(|far| *far <= 0.0)
                .fold(f64::NEG_INFINITY, f64::max),
        })
    }

    /// How far p is out of the body by the faces about vertex `v`. Where a point of one of
    /// their edges is nearer p than the vertex is, the nearest such point's edge alone says:
    /// the face p is over there holds p's foot, or an edge between the two would be nearer
    /// (`lean/Sweep/Wedge.lean`, `nearer_across`). Else the face whose corner p is over, or
    /// the vertex itself. (Do not take an edge for its tangent there: an arc of a hundredth
    /// of a millimetre is off it by more than the slack within a thousandth.)
    fn about_vertex(&self, v: usize, p: &P3) -> Option<f64> {
        let off = &(p - self.b.verts[v].p);
        let fan = &self.fans[v];
        if fan.sectors.is_empty() {
            return None;
        }
        let far = off.norm();
        let mut ridge: Option<(f64, usize, f64, V3)> = None;
        for (way, edge, s) in &fan.rays {
            if off.dot(way) <= 0.0 {
                continue;
            }
            let e = &self.b.edges[*edge];
            let speed = e.curve.d1(*s).1.norm().max(tol::TINY);
            let step = (off.dot(way) / speed).copysign(0.5 * (e.t[0] + e.t[1]) - s);
            let from = (s + step).clamp(e.t[0], e.t[1]);
            let s = e.curve.closest_polished(p, e.t[0], e.t[1], from);
            let off = p - e.curve.point(s);
            if off.norm() < ridge.map_or(far, |r| r.0) {
                ridge = Some((off.norm(), *edge, s, off));
            }
        }
        if let Some((_, edge, s, off)) = ridge
            && let Some(out) = self.wedge(edge, s, &off, p)
        {
            return Some(out);
        }
        let mut best = (far, far.copysign(off.dot(&fan.apex)));
        for (n, out, angle, (face, uv)) in &fan.sectors {
            let height = off.dot(n);
            let foot = off - n * height;
            let turn = out.cross(&foot).dot(n).atan2(out.dot(&foot));
            let turn = if turn < 0.0 { turn + TAU } else { turn };
            if turn <= *angle {
                let height = self.height(*face, uv, p, height);
                if height.abs() < best.0 {
                    best = (height.abs(), height);
                }
            }
        }
        Some(best.1)
    }

    /// Whether (u, v), shifted by whole periods, lies in a face of the body or on its
    /// boundary ([`super::uvdomain::FaceDomain::contains`]).
    pub(super) fn within_face(&self, face: usize, u: f64, v: f64) -> bool {
        self.face_holds(face, u, v, false)
    }

    /// [`Env::within_face`], or with `strict` within the face and off its boundary.
    pub(super) fn face_holds(&self, face: usize, u: f64, v: f64, strict: bool) -> bool {
        self.domains[face].contains(&self.b.faces[face].surf, &self.polys[face], u, v, strict)
    }

    /// A face's surface's nearest point to p, which the body's mesh has `far` away: found
    /// from the foot this thread found last on that face, where that is as near as the mesh
    /// says the surface is (a point walked through the body's frame moves little between
    /// two asks, and a search from nowhere costs ten times one from beside the answer);
    /// from nowhere otherwise.
    fn foot_near(&self, face: usize, p: &P3, far: f64) -> (f64, f64) {
        thread_local! {
            static LAST: std::cell::Cell<(u64, usize, f64, f64)> =
                const { std::cell::Cell::new((0, usize::MAX, 0.0, 0.0)) };
        }
        let surf = &self.b.faces[face].surf;
        let (name, of, u, v) = LAST.get();
        let near = (name == self.name && of == face)
            .then(|| surf.project(p, Some((u, v))))
            .filter(|&(u, v)| (p - surf.eval(u, v)).norm() <= far.abs() + self.defl);
        let (u, v) = near.unwrap_or_else(|| surf.project(p, None));
        LAST.set((self.name, face, u, v));
        (u, v)
    }

    /// What [`Env::outside`] goes by at w, for the debug lines.
    pub(super) fn outside_by(&self, t: f64, w: &P3, face: usize) -> String {
        let p = Self::seat(&self.motion.place(t), w);
        let (d, near, rim) = self.md.nearest(&p);
        let of = |f: usize| {
            let surf = &self.b.faces[f].surf;
            let (u, v) = surf.project(&p, None);
            let out = self.out(f, P2::new(u, v));
            let edge = self.b.faces[f]
                .loops
                .iter()
                .flatten()
                .map(|c| {
                    let e = &self.b.edges[c.edge];
                    let s = e.curve.closest(&p, e.t[0], e.t[1]);
                    ((e.curve.point(s) - p).norm(), c.edge)
                })
                .min_by(|a, z| a.0.total_cmp(&z.0));
            format!(
                "face {f}: {:.2e} off, within {}, its nearest edge {edge:.3?}, facing {out:.5?}",
                (p - surf.eval(u, v)).dot(&out),
                self.within_face(f, u, v)
            )
        };
        format!(
            "mesh {d:.2e} of face {near}, rim {rim:.2e}; {}; {}",
            of(near as usize),
            of(face)
        )
    }

    /// How far w lies outside the body at t (negative inside): by its mesh's distance, or
    /// within the mesh's error of its boundary by the nearest face's own surface.
    fn outside(&self, t: f64, w: &P3) -> f64 {
        COUNT[3].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let p = Self::seat(&self.motion.place(t), w);
        let (d, face, rim) = self.md.nearest(&p);
        if d.abs() > 4.0 * self.defl {
            return d;
        }
        let face = face as usize;
        if rim.is_infinite() {
            // (The nearest triangle touches no edge: the point is over its face's inside.)
            let surf = &self.b.faces[face].surf;
            let (u, v) = self.foot_near(face, &p, d);
            return (p - surf.eval(u, v)).dot(&self.out(face, P2::new(u, v)));
        }
        // (The mesh's nearest face is not always the body's near an edge: of that face and
        // those across its edges that pass here, the nearest whose foot is within it.)
        let at = |face: usize| {
            let surf = &self.b.faces[face].surf;
            let (u, v) = self.foot_near(face, &p, d);
            let out = self.out(face, P2::new(u, v));
            let off = p - surf.eval(u, v);
            let signed = off.dot(&out);
            // (A foot the point is not square over is the surface's own rim, short of it.)
            let square = (off - out * signed).norm() <= self.slack + 0.01 * off.norm();
            let within = square && self.within_face(face, u, v);
            (within, signed)
        };
        let own = at(face);
        if own.0 && own.1.abs() > 4.0 * self.defl {
            return own.1;
        }
        let mut best = own.0.then_some(own.1);
        let mut to_edge = f64::INFINITY;
        // The nearest edge: how far, and how far the point is out of the body by that edge's
        // faces' tangent planes (near an end of it, by all the faces' about the vertex).
        let mut ridge: Option<(f64, f64)> = None;
        for c in self.b.faces[face].loops.iter().flatten() {
            let e = &self.b.edges[c.edge];
            if e.degenerate {
                continue;
            }
            let far = self.edge_far(c.edge, &p);
            if far > 8.0 * self.defl {
                to_edge = to_edge.min(far);
                continue;
            }
            let s = e.curve.closest(&p, e.t[0], e.t[1]);
            let apart = (e.curve.point(s) - p).norm();
            to_edge = to_edge.min(apart);
            if apart > 8.0 * self.defl {
                continue;
            }
            if ridge.is_none_or(|r| apart < r.0) {
                let foot = e.curve.point(s);
                let reach = (2.0 * apart).max(RIM);
                let out =
                    e.v.iter()
                        .copied()
                        .find(|&v| (self.b.verts[v].p - foot).norm() <= reach)
                        .and_then(|v| self.about_vertex(v, &p))
                        .or_else(|| self.wedge(c.edge, s, &(p - foot), &p));
                if let Some(out) = out {
                    ridge = Some((apart, out));
                }
            }
            for &other in self.edge_faces[c.edge].iter().filter(|&&f| f != face) {
                let (within, dist) = at(other);
                if within && best.is_none_or(|b: f64| dist.abs() < b.abs()) {
                    best = Some(dist);
                }
            }
        }
        // Nearer an edge than a face's polygon tells a foot within it, or than any face the
        // point is over, the planes about the edge say: just past a sharp end's edge the
        // point is over a third face, under it, and outside.
        match (best, ridge) {
            (_, Some((apart, out))) if apart <= RIM || best.is_none_or(|b| apart < b.abs()) => out,
            (Some(b), _) => b,
            (None, _) if to_edge.is_finite() => to_edge,
            (None, _) => d,
        }
    }

    /// A sample of the motion at which the body's mesh holds w deeper than `depth` (`first`
    /// tried before the others): all within `depth`, less the mesh's error, of w is in the
    /// body then. None says nothing.
    pub(super) fn deep_at(&self, w: &P3, depth: f64, first: Option<usize>) -> Option<usize> {
        if let Some(k) = first.filter(|&k| self.md.deeper(&Self::seat(&self.places[k], w), depth)) {
            return Some(k);
        }
        let mut k = 0;
        while k < self.places.len() {
            let at = Self::seat(&self.places[k], w);
            let d = self.md.distance(&at);
            if d < -depth {
                return Some(k);
            }
            k = self.next_within(w, &at, k, d + depth);
        }
        None
    }

    /// The first sample after k at which w, seated at `at` at k, is `room` or farther from
    /// there in the body's frame (the next, at the least): at those between, what is
    /// `room` from the body's boundary at k is not past it
    /// (`lean/Sweep/Prune.lean`, `no_hold_within`), so the walk by these strides finds what
    /// the walk through every sample does (`stride_eq`). (The proofs are of exact numbers:
    /// the `tol::REL` taken off `room` is for rounding, and they do not cover it.)
    fn next_within(&self, w: &P3, at: &P3, k: usize, room: f64) -> usize {
        // (A sample on, w has moved no farther in the body's frame: so many are passed
        // over unseated.)
        let moved = (self.stride.0 * w.coords.norm() + self.stride.1).max(tol::TINY);
        let mut j = k + ((room / moved) as usize).max(1);
        let room = room * (1.0 - tol::REL);
        while j < self.places.len() && (Self::seat(&self.places[j], w) - at).norm() < room {
            j += 1;
        }
        j
    }

    /// Whether the body covers w at some instant: w is inside the sweep, not on its boundary.
    fn buried(&self, w: &P3) -> bool {
        self.buried_under(w, None)
    }

    /// [`Env::buried`], by the scan of a point near w ([`Env::scan`]'s `under`).
    fn buried_under(&self, w: &P3, under: Option<(&[f64], f64, f64)>) -> bool {
        let t0 = web_time::Instant::now();
        let v = self.buried_under_(w, under, None);
        spent(7, t0);
        v
    }

    /// [`Env::buried`] for a point the body touches at `own`: about that instant it is
    /// within the body only deeper than its sheet's fit.
    fn buried_apart(&self, w: &P3, own: f64) -> bool {
        self.buried_under_(w, None, Some(own))
    }
    /// How deep the body holds w within itself at its deepest instant, apart from `owns`,
    /// the instants at which it touches w: zero where no instant holds it. About an own
    /// instant only deeper than the sheet's fit counts. A crossing's point is a crease of
    /// the sweep where this is zero (`lean/Sweep/Basic.lean`, `crease`), and bounds nothing
    /// where it is not.
    pub(super) fn sunk(&self, w: &P3, owns: &[f64]) -> f64 {
        self.sunk_when(w, owns).0
    }

    /// A sample of the motion at which the body holds w within itself deeper than `need`,
    /// by its mesh: `first`, or with `walk` one found by a walk through the motion; and the
    /// sample at which it holds w deepest of those looked at. All within `need` of w is in
    /// the body at the first (`lean/Sweep/Prune.lean`, `HeldDeeper.of_standIn`,
    /// `subset_buried_of_heldDeeper`); the walk strides over the samples that cannot hold w
    /// so deep (`no_hold_near`). None says nothing.
    pub(super) fn held_deeper(
        &self,
        w: &P3,
        need: f64,
        first: Option<usize>,
        walk: bool,
    ) -> (Option<usize>, Option<usize>) {
        let depth = need + self.defl;
        let deep = |k: usize| self.md.deeper(&Self::seat(&self.places[k], w), depth);
        if let Some(k) = first.filter(|&k| k < self.places.len() && deep(k)) {
            return (Some(k), Some(k));
        }
        if !walk {
            return (None, None);
        }
        let (mut k, mut least) = (0, (0.0, None));
        while k < self.places.len() {
            let at = Self::seat(&self.places[k], w);
            let d = self.md.distance(&at);
            if d < -depth {
                return (Some(k), Some(k));
            }
            if d < least.0 {
                least = (d, Some(k));
            }
            k = self.next_within(w, &at, k, d + depth);
        }
        (None, least.1)
    }

    /// [`Env::sunk`] and the instant it is deepest at. `first` is asked first: one instant
    /// that holds w is enough, how deep it does so there is deep enough, and the rest of the
    /// motion is not looked through. (By the same limits as [`Env::sunk_when`]'s.)
    pub(super) fn sunk_from(&self, w: &P3, owns: &[f64], first: Option<f64>) -> (f64, Option<f64>) {
        if let Some(t) = first {
            let f = self.outside(t, w);
            if f < -4.0 * self.defl {
                return (-f - self.defl, Some(t));
            }
            if f < self.held_from(t, owns) {
                return (-f, Some(t));
            }
            if f < 2.0 * self.defl {
                let (f, at) = self.least_about(w, t, f);
                if f < self.held_from(at, owns) {
                    return (-f, Some(at));
                }
            }
        }
        self.sunk_when(w, owns)
    }

    /// [`Env::sunk`] and the instant it is deepest at.
    pub(super) fn sunk_when(&self, w: &P3, owns: &[f64]) -> (f64, Option<f64>) {
        let dt = 1.0 / SAMPLES as f64;
        let reach = 4.0 * self.defl;
        let dips = self.dips_in(w, reach, &self.scan(w, reach, None));
        // (Deeper than the mesh's error the mesh says how deep.)
        let by_mesh = dips
            .iter()
            .min_by(|p, q| p.0.total_cmp(&q.0))
            .filter(|d| -d.0 > 4.0 * self.defl);
        if let Some(&(d, t)) = by_mesh {
            return (-d - self.defl, Some(t));
        }
        let mut near: Vec<(f64, f64)> = dips
            .into_iter()
            .filter(|d| d.0 <= 2.0 * self.defl)
            .map(|(_, t)| (t, self.outside(t, w)))
            .collect();
        near.sort_by(|p, q| p.0.total_cmp(&q.0));
        // (Of dips within four samples of one another only the lowest: [`Env::buried`].)
        let lowest = |i: usize| {
            let beside =
                |j: usize| (near[j].0 - near[i].0).abs() <= 4.0 * dt && near[j].1 < near[i].1;
            !(i > 0 && beside(i - 1)) && !(i + 1 < near.len() && beside(i + 1))
        };
        let mut most = (0.0f64, None);
        for i in (0..near.len()).filter(|&i| lowest(i)) {
            let (t, first) = near[i];
            let (f0, at) = self.least_about(w, t, first);
            if f0 < self.held_from(at, owns) && -f0 > most.0 {
                most = (-f0, Some(at));
            }
        }
        most
    }

    /// How far out of the body w is when it is least so: below zero where an instant holds
    /// it, and no less than a few of the mesh's errors where it comes no nearer.
    pub(super) fn least_out(&self, w: &P3) -> f64 {
        let reach = 4.0 * self.defl;
        self.dips_in(w, reach, &self.scan(w, reach, None))
            .into_iter()
            .filter(|d| d.0 <= 2.0 * self.defl)
            .map(|(_, t)| self.least_about(w, t, self.outside(t, w)).0)
            .fold(self.defl, f64::min)
    }

    /// How far out of the body at t a point is told to be held by it, the body touching it at
    /// `owns`: the slack, and about those instants the sheet's fit as well.
    fn held_from(&self, t: f64, owns: &[f64]) -> f64 {
        let dt = 1.0 / SAMPLES as f64;
        let own = owns.iter().any(|o| (t - o).abs() <= 4.0 * dt);
        -(self.slack
            + if own {
                2.0 * tol::REL_CONFUSION * self.size
            } else {
                0.0
            })
    }

    /// How far w is out of the body where that is least about t, `first` at t, and the
    /// instant.
    fn least_about(&self, w: &P3, t: f64, first: f64) -> (f64, f64) {
        let dt = 1.0 / SAMPLES as f64;
        // The least of the faces' own distance about t: by a parabola
        // through three instants, four times over.
        let (lo, hi) = ((t - dt).max(0.0), (t + dt).min(1.0));
        let (mut h, mut at, mut f0) = (0.5 * dt, t, first);
        for _ in 0..4 {
            let (a, z) = ((at - h).max(lo), (at + h).min(hi));
            let (fa, fz) = (self.outside(a, w), self.outside(z, w));
            let (da, dz) = (a - at, z - at);
            let mut next = if fa < fz { a } else { z };
            if da < 0.0 && dz > 0.0 {
                let (sa, sz) = ((fa - f0) / da, (fz - f0) / dz);
                let curve = (sz - sa) / (dz - da);
                if curve > 0.0 {
                    next = (at + 0.5 * da - 0.5 * sa / curve).clamp(lo, hi);
                }
            }
            let fn_ = self.outside(next, w);
            (f0, at) = [(fa, a), (f0, at), (fz, z), (fn_, next)]
                .into_iter()
                .min_by(|p, q| p.0.total_cmp(&q.0))
                .unwrap_or((f0, at));
            h *= 0.25;
        }
        (f0, at)
    }

    fn buried_under_(&self, w: &P3, under: Option<(&[f64], f64, f64)>, own: Option<f64>) -> bool {
        COUNT[4].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let deep = -self.slack;
        let dt = 1.0 / SAMPLES as f64;
        let reach = 4.0 * self.defl;
        let dips = self.dips_in(w, reach, &self.scan(w, reach, under));
        // About the point's own instant the body is the sheet's fit off it at most: only
        // deeper than that and the slack is it within the body there. (Do not pass over
        // the instants about it instead: a body smaller than their movement is past the
        // point by then, and what covers it there is never seen.)
        let own_deep = -(self.slack + 2.0 * tol::REL_CONFUSION * self.size);
        let deep_at = |t: f64| match own {
            Some(own) if (t - own).abs() <= 4.0 * dt => own_deep,
            _ => deep,
        };
        if dips.iter().any(|d| d.0 < -4.0 * self.defl) {
            return true;
        }
        // (A dip the mesh has twice its error away is not on the body.)
        let mut near: Vec<(f64, f64)> = dips
            .into_iter()
            .filter(|d| d.0 <= 2.0 * self.defl)
            .map(|(_, t)| (t, self.outside(t, w)))
            .collect();
        if near.iter().any(|n| n.1 < deep_at(n.0)) {
            return true;
        }
        near.sort_by(|p, q| p.0.total_cmp(&q.0));
        // Where the body slides along the point the mesh dips over and over: of dips within
        // four samples of one another only the lowest by the faces' own distance is followed.
        let lowest = |i: usize| {
            let beside =
                |j: usize| (near[j].0 - near[i].0).abs() <= 4.0 * dt && near[j].1 < near[i].1;
            !(i > 0 && beside(i - 1)) && !(i + 1 < near.len() && beside(i + 1))
        };
        (0..near.len()).filter(|&i| lowest(i)).any(|i| {
            let (t, first) = near[i];
            // The least of the faces' own distance about the mesh's dip: by a parabola
            // through three instants, four times over.
            let (lo, hi) = ((t - dt).max(0.0), (t + dt).min(1.0));
            let mut h = 0.5 * dt;
            let mut at = t;
            let mut f0 = first;
            let deep = deep_at(t);
            for _ in 0..4 {
                if f0 < deep {
                    return true;
                }
                let (a, z) = ((at - h).max(lo), (at + h).min(hi));
                let (fa, fz) = (self.outside(a, w), self.outside(z, w));
                if fa.min(fz) < deep {
                    return true;
                }
                // (A dip between higher instants that stays half the slack clear is left.)
                if fa >= f0 && fz >= f0 && f0 > 0.5 * deep {
                    return false;
                }
                // (The parabola's lowest instant, or the lower end where it has none.)
                let (da, dz) = (a - at, z - at);
                let mut next = if fa < fz { a } else { z };
                if da < 0.0 && dz > 0.0 {
                    let (sa, sz) = ((fa - f0) / da, (fz - f0) / dz);
                    let curve = (sz - sa) / (dz - da);
                    if curve > 0.0 {
                        next = (at + 0.5 * da - 0.5 * sa / curve).clamp(lo, hi);
                    }
                }
                let fn_ = self.outside(next, w);
                let best = [(fa, a), (f0, at), (fz, z), (fn_, next)]
                    .into_iter()
                    .min_by(|p, q| p.0.total_cmp(&q.0))
                    .unwrap_or((f0, at));
                (f0, at) = best;
                h *= 0.25;
            }
            f0 < deep
        })
    }
}

impl Env<'_> {
    /// The point of a maker's sheet nearest x, from the maker's own parameters (whether the
    /// sheet bounds the sweep there is not asked).
    pub(crate) fn foot(&self, m: &Maker, x: &P3) -> Option<(Maker, P3)> {
        match *m {
            Maker::Start { face, uv } | Maker::End { face, uv } => {
                let t = if matches!(m, Maker::Start { .. }) {
                    0.0
                } else {
                    1.0
                };
                let pl = self.motion.place(t);
                let surf = &self.b.faces[face].surf;
                let (u, v) = surf.project(&Self::seat(&pl, x), Some((uv.x, uv.y)));
                let w = P3::from(pl.0 * surf.eval(u, v).coords + pl.1);
                let uv = P2::new(u, v);
                Some(if t == 0.0 {
                    (Maker::Start { face, uv }, w)
                } else {
                    (Maker::End { face, uv }, w)
                })
            }
            Maker::Face { face, uv, t } => {
                let (q, w) = self.on_sheet(face, x, [uv.x, uv.y, t])?;
                Some((
                    Maker::Face {
                        face,
                        uv: P2::new(q[0], q[1]),
                        t: q[2],
                    },
                    w,
                ))
            }
            Maker::Edge { edge, s, t } => {
                let (q, w) = self.on_edge_sweep(edge, x, [s, t])?;
                Some((
                    Maker::Edge {
                        edge,
                        s: q[0],
                        t: q[1],
                    },
                    w,
                ))
            }
        }
    }

    /// The point where two makers' sheets cross nearest x, with each's maker there: None where
    /// they are tangent (their normals within a millionth of a radian) or nothing is found.
    pub(crate) fn crossing(&self, a: &Maker, z: &Maker, x: &P3) -> Option<(Maker, Maker, P3)> {
        let (mut a, mut z, mut x) = (*a, *z, *x);
        for _ in 0..40 {
            let (ma, wa) = self.foot(&a, &x)?;
            let (mz, wz) = self.foot(&z, &x)?;
            (a, z) = (ma, mz);
            if (wa - wz).norm() <= tol::REL_FINE * self.size {
                return Some((a, z, nalgebra::center(&wa, &wz)));
            }
            let (na, nz) = (self.normal(&a), self.normal(&z));
            let c = na.dot(&nz);
            let det = 1.0 - c * c;
            if det < tol::ANGULAR_POINT * tol::ANGULAR_POINT {
                return None;
            }
            // (The point of both tangent planes nearest x.)
            let (ra, rz) = ((wa - x).dot(&na), (wz - x).dot(&nz));
            x += na * ((ra - c * rz) / det) + nz * ((rz - c * ra) / det);
        }
        None
    }

    /// Where two tangent sheets meet nearest x, across `dir` (the way along their curve):
    /// a contact's sheet and the sweep of an edge of its face (or the contact's sheet of the
    /// face across a smooth edge) meet where the face's contact runs off that edge; a
    /// contact's sheet and its face at an end meet along the contact then. Also an edge's
    /// sweep and a face of the edge at an end (along the edge then), and two edges' sweeps
    /// (along their shared vertex's path). None for any other pair.
    pub(crate) fn border(
        &self,
        a: &Maker,
        z: &Maker,
        x: &P3,
        dir: &V3,
    ) -> Option<(Maker, Maker, P3)> {
        let swap = |r: Option<(Maker, Maker, P3)>| r.map(|(p, q, w)| (q, p, w));
        match (*a, *z) {
            (Maker::Face { face, t, .. }, Maker::Edge { edge, s, .. }) => {
                if !self.edge_faces[edge].contains(&face) {
                    return None;
                }
                let e = &self.b.edges[edge];
                let surf = &self.b.faces[face].surf;
                let at = |q: [f64; 2]| {
                    let p = e.curve.point(q[0]);
                    let (u, v) = surf.project(&p, None);
                    let pl = self.motion.place(q[1]);
                    (P2::new(u, v), P3::from(pl.0 * p.coords + pl.1))
                };
                let speed = self.speed(t, &e.curve.point(s)).norm().max(tol::TINY);
                let q = self.newton2(
                    |q| {
                        let (uv, w) = at(q);
                        [self.lead(face, uv, q[1]) / speed, (w - x).dot(dir)]
                    },
                    [s, t],
                    [1.0 / e.curve.d1(s).1.norm().max(tol::TINY), 1.0 / speed],
                )?;
                if q[0] < e.t[0] || q[0] > e.t[1] || q[1] < 0.0 || q[1] > 1.0 {
                    return None;
                }
                let (uv, w) = at(q);
                Some((
                    Maker::Face { face, uv, t: q[1] },
                    Maker::Edge {
                        edge,
                        s: q[0],
                        t: q[1],
                    },
                    w,
                ))
            }
            (Maker::Edge { .. }, Maker::Face { .. }) => swap(self.border(z, a, x, dir)),
            (
                Maker::Face { face, uv, .. },
                Maker::Start { face: g, .. } | Maker::End { face: g, .. },
            ) if face == g => {
                let t = if matches!(z, Maker::Start { .. }) {
                    0.0
                } else {
                    1.0
                };
                let surf = &self.b.faces[face].surf;
                let pl = self.motion.place(t);
                let world = |q: [f64; 2]| P3::from(pl.0 * surf.eval(q[0], q[1]).coords + pl.1);
                let (p, su, sv) = surf.d1(uv.x, uv.y);
                let speed = self.speed(t, &p).norm().max(tol::TINY);
                let q = self.newton2(
                    |q| {
                        [
                            self.lead(face, P2::new(q[0], q[1]), t) / speed,
                            (world(q) - x).dot(dir),
                        ]
                    },
                    [uv.x, uv.y],
                    [
                        1.0 / su.norm().max(tol::TINY),
                        1.0 / sv.norm().max(tol::TINY),
                    ],
                )?;
                let uv = P2::new(q[0], q[1]);
                Some((
                    Maker::Face { face, uv, t },
                    if t == 0.0 {
                        Maker::Start { face, uv }
                    } else {
                        Maker::End { face, uv }
                    },
                    world(q),
                ))
            }
            (Maker::Start { .. } | Maker::End { .. }, Maker::Face { .. } | Maker::Edge { .. }) => {
                swap(self.border(z, a, x, dir))
            }
            (Maker::Edge { edge, s, .. }, Maker::Start { face, .. } | Maker::End { face, .. })
                if self.edge_faces[edge].contains(&face) =>
            {
                // The edge itself, where the motion starts or stops.
                let t = if matches!(z, Maker::Start { .. }) {
                    0.0
                } else {
                    1.0
                };
                let e = &self.b.edges[edge];
                let pl = self.motion.place(t);
                let world = |s: f64| P3::from(pl.0 * e.curve.point(s).coords + pl.1);
                let q = self.newton2(
                    |q| [q[0], (world(q[1]) - x).dot(dir)],
                    [0.0, s],
                    [1.0, 1.0 / e.curve.d1(s).1.norm().max(tol::TINY)],
                )?;
                if q[1] < e.t[0] || q[1] > e.t[1] {
                    return None;
                }
                let (u, v) = self.b.faces[face].surf.project(&e.curve.point(q[1]), None);
                let uv = P2::new(u, v);
                Some((
                    Maker::Edge { edge, s: q[1], t },
                    if t == 0.0 {
                        Maker::Start { face, uv }
                    } else {
                        Maker::End { face, uv }
                    },
                    world(q[1]),
                ))
            }
            (Maker::Edge { edge, t, .. }, Maker::Edge { edge: other, .. }) if edge != other => {
                // The path of the vertex the two edges share.
                let (e, o) = (&self.b.edges[edge], &self.b.edges[other]);
                let (ke, ko) = (0..2)
                    .flat_map(|i| (0..2).map(move |j| (i, j)))
                    .find(|&(i, j)| e.v[i] == o.v[j])?;
                let corner = self.b.verts[e.v[ke]].p;
                let world = |t: f64| {
                    let pl = self.motion.place(t);
                    P3::from(pl.0 * corner.coords + pl.1)
                };
                let speed = self.speed(t, &corner).norm().max(tol::TINY);
                let q = self.newton2(
                    |q| [q[0], (world(q[1]) - x).dot(dir)],
                    [0.0, t],
                    [1.0, 1.0 / speed],
                )?;
                if q[1] < 0.0 || q[1] > 1.0 {
                    return None;
                }
                Some((
                    Maker::Edge {
                        edge,
                        s: e.t[ke],
                        t: q[1],
                    },
                    Maker::Edge {
                        edge: other,
                        s: o.t[ko],
                        t: q[1],
                    },
                    world(q[1]),
                ))
            }
            (Maker::Face { face, .. }, Maker::Face { face: g, t, .. }) if face != g => {
                // (Across the edge the two faces share: as the first face's sheet and that
                // edge's sweep.)
                let edge = (0..self.b.edges.len()).find(|&e| {
                    let fs = &self.edge_faces[e];
                    fs.contains(&face) && fs.contains(&g)
                })?;
                let e = &self.b.edges[edge];
                let p = Self::seat(&self.motion.place(t), x);
                let s = e.curve.closest(&p, e.t[0], e.t[1]);
                let (ma, me, w) = self.border(a, &Maker::Edge { edge, s, t }, x, dir)?;
                let Maker::Edge { s, t, .. } = me else {
                    return None;
                };
                let (u, v) = self.b.faces[g].surf.project(&e.curve.point(s), None);
                Some((
                    ma,
                    Maker::Face {
                        face: g,
                        uv: P2::new(u, v),
                        t,
                    },
                    w,
                ))
            }
            _ => None,
        }
    }

    /// The root of two equations in two unknowns from `q` (`scale`: a step of each unknown
    /// that moves a point about a unit): by Newton with differences, to a millionth of a
    /// millionth of the size.
    fn newton2(
        &self,
        f: impl Fn([f64; 2]) -> [f64; 2],
        mut q: [f64; 2],
        scale: [f64; 2],
    ) -> Option<[f64; 2]> {
        for _ in 0..40 {
            let r = f(q);
            if r[0].abs() <= tol::REL && r[1].abs() <= tol::REL_FINE * self.size {
                return Some(q);
            }
            let mut jac = nalgebra::Matrix2::<f64>::zeros();
            for k in 0..2 {
                let h = tol::DIFF_STEP * self.size * scale[k];
                let mut qq = q;
                qq[k] += h;
                let rr = f(qq);
                for i in 0..2 {
                    jac[(i, k)] = (rr[i] - r[i]) / h;
                }
            }
            let step = jac.lu().solve(&nalgebra::Vector2::new(-r[0], -r[1]))?;
            let far = (0..2).map(|k| step[k].abs() / scale[k]).fold(0.0, f64::max);
            let damp = (0.1 * self.size / far.max(tol::TINY)).min(1.0);
            for k in 0..2 {
                q[k] += damp * step[k];
            }
            if !q.iter().all(|v| v.is_finite()) {
                return None;
            }
        }
        None
    }

    /// The instant at which a face's point at (u, v) is in contact, sought from `t`: where it
    /// moves along the face (g = 0).
    pub(crate) fn contact_instant(&self, face: usize, uv: P2, mut t: f64) -> Option<f64> {
        let p = self.b.faces[face].surf.eval(uv.x, uv.y);
        let h = tol::DIFF_STEP;
        for _ in 0..40 {
            let speed = self.speed(t, &p).norm().max(tol::TINY);
            let g = self.lead(face, uv, t);
            if g.abs() <= tol::REL * speed {
                return Some(t);
            }
            let dg = (self.lead(face, uv, t + h) - g) / h;
            let step = -g / dg;
            if !step.is_finite() {
                return None;
            }
            t += step.clamp(-0.05, 0.05);
        }
        None
    }

    /// g of a face and its change with u and with v, each over a unit of length along it.
    fn lead_slopes(&self, face: usize, uv: P2, t: f64) -> (f64, f64) {
        let (_, su, sv) = self.b.faces[face].surf.d1(uv.x, uv.y);
        let (hu, hv) = (
            tol::DIFF_STEP * self.size / su.norm().max(tol::TINY),
            tol::DIFF_STEP * self.size / sv.norm().max(tol::TINY),
        );
        let g = self.lead(face, uv, t);
        (
            (self.lead(face, P2::new(uv.x + hu, uv.y), t) - g) / (tol::DIFF_STEP * self.size),
            (self.lead(face, P2::new(uv.x, uv.y + hv), t) - g) / (tol::DIFF_STEP * self.size),
        )
    }

    /// A contact's sheet's parameters of a maker: its instant, and its face's u or v
    /// (`by_u`), the contact curve at each instant being followed by that one.
    pub(crate) fn sheet_uv(m: &Maker, by_u: bool) -> Option<P2> {
        match *m {
            Maker::Edge { s, t, .. } => Some(P2::new(s, t)),
            Maker::Face { uv, t, .. } => Some(P2::new(if by_u { uv.x } else { uv.y }, t)),
            _ => None,
        }
    }

    /// Whether a contact's sheet through `makers` is followed by its face's u (else by v):
    /// the one along which the contact curve runs less steeply.
    pub(crate) fn by_u(&self, makers: &[Maker]) -> bool {
        // (g changes least along the contact curve: with u where it runs along u.)
        let (mut gu, mut gv) = (0.0f64, 0.0f64);
        for m in makers {
            if let Maker::Face { face, uv, t } = *m {
                let (a, z) = self.lead_slopes(face, uv, t);
                gu = gu.max(a.abs() / a.hypot(z).max(tol::TINY));
                gv = gv.max(z.abs() / a.hypot(z).max(tol::TINY));
            }
        }
        gu < gv
    }

    /// A region's sheet as a surface over the box of its makers' parameters, within `fit`: an
    /// edge's sweep over (s, t); a contact's sheet over (w, t), w its face's u or v
    /// ([`Env::by_u`]) and the other found where the face's point is in contact then, sought
    /// from the nearest maker's. None for a face at an end (the body's own surface, placed)
    /// and where the sheet won't fit (a point of the box with no contact).
    pub(crate) fn sheet(&self, makers: &[Maker], fit: f64) -> Option<super::nurbs::NurbsSurface> {
        let by_u = self.by_u(makers);
        let mut lo = P2::new(f64::INFINITY, f64::INFINITY);
        let mut hi = P2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for q in makers.iter().filter_map(|m| Self::sheet_uv(m, by_u)) {
            lo = lo.inf(&q);
            hi = hi.sup(&q);
        }
        self.sheet_over(makers, by_u, lo, hi, fit)
    }

    /// The chart of a face's contact through `makers` over a box of (w, t), w its u or v.
    pub(crate) fn chart(
        &self,
        face: usize,
        makers: &[Maker],
        by_u: bool,
        lo: P2,
        hi: P2,
    ) -> super::sweep_sheet::Chart {
        let f = &self.b.faces[face];
        super::sweep_sheet::Chart::new(
            &f.surf,
            f.sense,
            by_u,
            (lo, hi),
            makers
                .iter()
                .filter_map(|m| match (*m, Self::sheet_uv(m, by_u)) {
                    (Maker::Face { uv, .. }, Some(q)) => Some((q, if by_u { uv.y } else { uv.x })),
                    _ => None,
                }),
            self.motion,
        )
    }

    /// [`Env::sheet`] over a given box of the sheet's parameters.
    pub(crate) fn sheet_over(
        &self,
        makers: &[Maker],
        by_u: bool,
        lo: P2,
        hi: P2,
        fit: f64,
    ) -> Option<super::nurbs::NurbsSurface> {
        self.sheet_asked(makers, by_u, lo, hi, fit, None)
    }

    /// [`Env::sheet_over`] of a contact asked for over a part of the box only (`ask`): the
    /// rest need have no contact.
    pub(crate) fn sheet_asked(
        &self,
        makers: &[Maker],
        by_u: bool,
        lo: P2,
        hi: P2,
        fit: f64,
        ask: Option<&(dyn Fn(f64, f64) -> super::sweep_pipe::Ask + Sync)>,
    ) -> Option<super::nurbs::NurbsSurface> {
        if !(lo.x < hi.x && lo.y < hi.y) {
            if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
                eprintln!(
                    "  sheet of {:?}: an empty box {lo:?}..{hi:?}, {} makers",
                    makers[0],
                    makers.len()
                );
            }
            return None;
        }
        let failed = std::sync::atomic::AtomicBool::new(false);
        let surface = match *makers.first()? {
            Maker::Edge { edge, .. } => {
                let e = &self.b.edges[edge];
                let point = |s: f64, t: f64| {
                    let pl = self.motion.place(t);
                    P3::from(pl.0 * e.curve.point(s).coords + pl.1)
                };
                super::sweep_pipe::fit_patch(&point, ((lo.x, hi.x), (lo.y, hi.y)), (8, 8), fit)
            }
            Maker::Face { face, .. } => {
                let chart = self.chart(face, makers, by_u, lo, hi);
                let found = |w: f64, t: f64| chart.point(self.motion, w, t);
                // (A point not found ends the fit: fitting on through points that are
                // not the surface's halves its sites to the last.)
                let sound = |w: f64, t: f64| {
                    let p = found(w, t);
                    if p.is_none() {
                        failed.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                    p
                };
                let [ku, kv] = super::sweep_pipe::knots_of(&self.b.faces[face].surf);
                let knots = if by_u { ku } else { kv };
                let must = |_: f64, _: f64| super::sweep_pipe::Ask::Must;
                super::sweep_pipe::fit_patch_sited(
                    match ask {
                        Some(_) => &found,
                        None => &sound,
                    },
                    ask.unwrap_or(&must),
                    ((lo.x, hi.x), (lo.y, hi.y)),
                    (8, 8),
                    (&knots, &[]),
                    fit,
                )
            }
            _ => None,
        };
        let bad = surface.is_none() || failed.load(std::sync::atomic::Ordering::Relaxed);
        if crate::native::env_flag!("CADRS_SWEEP_DEBUG") && (makers.len() > 100 || bad) {
            let ts: Vec<f64> = makers
                .iter()
                .filter_map(|m| match *m {
                    Maker::Face { t, .. } | Maker::Edge { t, .. } => Some(t),
                    _ => None,
                })
                .collect();
            eprintln!(
                "  sheet of {:?}: box {lo:?}..{hi:?}, t {:.4}..{:.4}, {} makers: fitted {}, a point without contact {}",
                makers[0],
                ts.iter().copied().fold(f64::INFINITY, f64::min),
                ts.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                makers.len(),
                surface.is_some(),
                failed.load(std::sync::atomic::Ordering::Relaxed)
            );
        }
        if crate::native::env_flag!("CADRS_SWEEP_DEBUG") && bad {
            eprintln!(
                "    by_u {by_u}, makers {:?}",
                &makers[..makers.len().min(12)]
            );
        }
        surface.filter(|_| !failed.load(std::sync::atomic::Ordering::Relaxed))
    }

    /// A maker's point in the world.
    pub(crate) fn point(&self, m: &Maker) -> P3 {
        let (p, t) = match *m {
            Maker::Start { face, uv } => (self.b.faces[face].surf.eval(uv.x, uv.y), 0.0),
            Maker::End { face, uv } => (self.b.faces[face].surf.eval(uv.x, uv.y), 1.0),
            Maker::Face { face, uv, t } => (self.b.faces[face].surf.eval(uv.x, uv.y), t),
            Maker::Edge { edge, s, t } => (self.b.edges[edge].curve.point(s), t),
        };
        let (r, d) = self.motion.place(t);
        P3::from(r * p.coords + d)
    }

    /// Where an edge's sweep pinches nearest (s, t): the edge runs along its own motion there,
    /// so the sheet's two passes that cross along a curve come together and the curve ends
    /// (a Whitney umbrella's point). None where none is found on the edge within the motion.
    pub(crate) fn pinch(&self, edge: usize, q: [f64; 2]) -> Option<([f64; 2], P3)> {
        let e = &self.b.edges[edge];
        // (The edge's direction across its velocity, both of unit length: nothing there.)
        let res = |q: &[f64; 2]| -> V3 {
            let (p, d) = e.curve.d1(q[0]);
            let j = self.motion.jet(q[1]);
            let vel = j.r[1] * p.coords + j.d[1];
            (j.r[0] * d)
                .normalize()
                .cross(&(vel / vel.norm().max(tol::TINY)))
        };
        let (p0, d0) = e.curve.d1(q[0]);
        let scale = [
            1.0 / d0.norm().max(tol::TINY),
            1.0 / self.speed(q[1], &p0).norm().max(tol::TINY),
        ];
        let mut q = q;
        for _ in 0..60 {
            let r = res(&q);
            if r.norm() <= tol::REL {
                if q[0] < e.t[0] || q[0] > e.t[1] || q[1] < 0.0 || q[1] > 1.0 {
                    return None;
                }
                let pl = self.motion.place(q[1]);
                return Some((q, P3::from(pl.0 * e.curve.point(q[0]).coords + pl.1)));
            }
            let mut jac = nalgebra::Matrix3x2::<f64>::zeros();
            for k in 0..2 {
                let h = tol::DIFF_STEP * self.size * scale[k];
                let mut qq = q;
                qq[k] += h;
                let rr = res(&qq);
                for i in 0..3 {
                    jac[(i, k)] = (rr[i] - r[i]) / h;
                }
            }
            let step = (jac.transpose() * jac)
                .lu()
                .solve(&(-(jac.transpose() * r)))?;
            let far = (0..2).map(|k| step[k].abs() / scale[k]).fold(0.0, f64::max);
            let damp = (0.1 * self.size / far.max(tol::TINY)).min(1.0);
            for k in 0..2 {
                q[k] += damp * step[k];
            }
        }
        None
    }

    /// Whether two makers are of one sheet: the same face or edge, and midway between their
    /// parameters a point no farther from midway between their points than twice their
    /// distance (the same face or edge passing again at another instant lies far from it).
    pub(crate) fn one_sheet(&self, a: &Maker, z: &Maker) -> bool {
        // (The same answer whichever is given first: the earlier one is sought from.)
        let at = |m: &Maker| match *m {
            Maker::Start { uv, .. } | Maker::End { uv, .. } => [0.0, uv.x, uv.y],
            Maker::Face { uv, t, .. } => [t, uv.x, uv.y],
            Maker::Edge { s, t, .. } => [t, s, 0.0],
        };
        let (a, z) = if at(a) <= at(z) { (a, z) } else { (z, a) };
        let mid = match (*a, *z) {
            (Maker::Start { face: f, .. }, Maker::Start { face: g, .. })
            | (Maker::End { face: f, .. }, Maker::End { face: g, .. }) => return f == g,
            (
                Maker::Face { face: f, uv, t },
                Maker::Face {
                    face: g,
                    uv: wv,
                    t: tz,
                },
            ) if f == g => Maker::Face {
                face: f,
                uv: nalgebra::center(&uv, &wv),
                t: 0.5 * (t + tz),
            },
            (
                Maker::Edge { edge: e, s, t },
                Maker::Edge {
                    edge: g,
                    s: sz,
                    t: tz,
                },
            ) if e == g => Maker::Edge {
                edge: e,
                s: 0.5 * (s + sz),
                t: 0.5 * (t + tz),
            },
            _ => return false,
        };
        let (pa, pz) = (self.point(a), self.point(z));
        let off = (self.point(&mid) - nalgebra::center(&pa, &pz)).norm();
        // (Midway between their parameters a point midway between theirs: one pass, cheaply.)
        if off <= 0.25 * (pa - pz).norm() {
            return true;
        }
        // Sought from the one's parameters, the sheet's point at the other's: on the same
        // pass it is found with the other's parameters (a contact's parameters are not a
        // box's, midway between two of them is no contact).
        if let Some((f, w)) = self.foot(a, &pz) {
            if (w - pz).norm() > tol::REL_POINT * self.size {
                return false;
            }
            let apart = match (f, *z) {
                (Maker::Face { uv, t, .. }, Maker::Face { uv: wv, t: tz, .. }) => {
                    ((uv - wv).norm() / self.size).max((t - tz).abs())
                }
                (Maker::Edge { s, t, .. }, Maker::Edge { s: sz, t: tz, .. }) => {
                    ((s - sz).abs() / self.size).max((t - tz).abs())
                }
                _ => f64::INFINITY,
            };
            return apart <= 0.001;
        }
        off <= 2.0 * (pa - pz).norm() + tol::REL * self.size
    }
}

/// A sweep's boundary in triangles, each corner on its maker's sheet (None where no maker was
/// found: the corner is where the mesh put it).
pub(crate) struct Net {
    pub pts: Vec<P3>,
    pub makers: Vec<Option<Maker>>,
    pub tris: Vec<[u32; 3]>,
}

impl Net {
    /// Writes the net with a round's step, number and count to beat, numbers by their bits.
    fn save(&self, file: &str, step: f64, round: usize, before: usize) {
        use std::fmt::Write;
        let bits = |x: f64| x.to_bits();
        let mut out = format!(
            "{} {round} {before} {} {}\n",
            bits(step),
            self.pts.len(),
            self.tris.len()
        );
        for (p, m) in self.pts.iter().zip(&self.makers) {
            let _ = write!(out, "{} {} {}", bits(p.x), bits(p.y), bits(p.z));
            let _ = match *m {
                None => writeln!(out, " n"),
                Some(Maker::Start { face, uv }) => {
                    writeln!(out, " s {face} {} {}", bits(uv.x), bits(uv.y))
                }
                Some(Maker::End { face, uv }) => {
                    writeln!(out, " e {face} {} {}", bits(uv.x), bits(uv.y))
                }
                Some(Maker::Face { face, uv, t }) => {
                    writeln!(out, " f {face} {} {} {}", bits(uv.x), bits(uv.y), bits(t))
                }
                Some(Maker::Edge { edge, s, t }) => {
                    writeln!(out, " d {edge} {} {}", bits(s), bits(t))
                }
            };
        }
        for t in &self.tris {
            let _ = writeln!(out, "{} {} {}", t[0], t[1], t[2]);
        }
        let _ = std::fs::write(file, out);
    }

    /// What [`Net::save`] wrote: the net, the step, the round and the count to beat.
    fn load(file: &str) -> Option<(Net, f64, usize, usize)> {
        let text = std::fs::read_to_string(file).ok()?;
        let mut lines = text.lines();
        let num = |w: Option<&str>| -> Option<f64> { Some(f64::from_bits(w?.parse().ok()?)) };
        let mut head = lines.next()?.split(' ');
        let step = num(head.next())?;
        let round: usize = head.next()?.parse().ok()?;
        let before: usize = head.next()?.parse().ok()?;
        let np: usize = head.next()?.parse().ok()?;
        let nt: usize = head.next()?.parse().ok()?;
        let (mut pts, mut makers) = (Vec::with_capacity(np), Vec::with_capacity(np));
        for _ in 0..np {
            let mut w = lines.next()?.split(' ');
            pts.push(P3::new(num(w.next())?, num(w.next())?, num(w.next())?));
            let kind = w.next()?;
            makers.push(if kind == "n" {
                None
            } else {
                let id: usize = w.next()?.parse().ok()?;
                let (a, z) = (num(w.next())?, num(w.next())?);
                Some(match kind {
                    "s" => Maker::Start {
                        face: id,
                        uv: P2::new(a, z),
                    },
                    "e" => Maker::End {
                        face: id,
                        uv: P2::new(a, z),
                    },
                    "f" => Maker::Face {
                        face: id,
                        uv: P2::new(a, z),
                        t: num(w.next())?,
                    },
                    _ => Maker::Edge {
                        edge: id,
                        s: a,
                        t: z,
                    },
                })
            });
        }
        let mut tris = Vec::with_capacity(nt);
        for _ in 0..nt {
            let mut w = lines.next()?.split(' ');
            tris.push([
                w.next()?.parse().ok()?,
                w.next()?.parse().ok()?,
                w.next()?.parse().ok()?,
            ]);
        }
        Some((Net { pts, makers, tris }, step, round, before))
    }

    /// The meshed sweep's triangles, each corner given its maker and moved onto it; `h`, the
    /// mesh's step, is how far a corner may lie from its maker's sheet.
    pub(crate) fn new(env: &Env, pts: Vec<P3>, tris: Vec<[u32; 3]>, h: f64) -> Net {
        use rayon::prelude::*;
        let found: Vec<Option<(Maker, P3)>> = pts.par_iter().map(|x| env.maker(x, h)).collect();
        if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
            eprintln!("  the body's slack {:.2e}", env.slack);
            let mut why = [0usize; 3];
            let mut shown = 0;
            for (x, _) in pts.iter().zip(&found).filter(|f| f.1.is_none()) {
                let dips = env.dips(x, h + 2.0 * env.defl);
                let all = env.candidates(x, h, &[]);
                let k = if dips.is_empty() {
                    0
                } else if all.is_empty() {
                    1
                } else {
                    2
                };
                why[k] += 1;
                if shown < 12 && k > 0 {
                    shown += 1;
                    if let Some(c) = all.iter().min_by(|p, q| p.0.total_cmp(&q.0)) {
                        let w = c.2;
                        let dt = 1.0 / SAMPLES as f64;
                        for (v, t) in env.dips(&w, 4.0 * env.defl) {
                            let scan: Vec<String> = (-4..=4)
                                .map(|i| {
                                    let tt = (t + 0.5 * i as f64 * dt).clamp(0.0, 1.0);
                                    let p = Env::seat(&env.motion.place(tt), &w);
                                    let n = env.md.nearest(&p);
                                    format!("{:.1e}/{:.1e}f{}", env.outside(tt, &w), n.0, n.1)
                                })
                                .collect();
                            eprintln!(
                                "    covered? {:?} at {:?}: dip {v:.2e}@{t:.5}: outside/mesh {scan:?}",
                                c.1,
                                w.coords.as_slice()
                            );
                        }
                    }
                    eprintln!(
                        "    no maker at {:?}: dips {:?}; sheets {:?}",
                        x.coords.as_slice(),
                        dips.iter()
                            .map(|d| format!("{:.3}@{:.4}", d.0, d.1))
                            .collect::<Vec<_>>(),
                        all.iter()
                            .map(|c| format!("{:?} {:.3}", c.1, c.0))
                            .collect::<Vec<_>>()
                    );
                }
            }
            eprintln!(
                "  corners without a maker: {} with no instant near, {} with no sheet, {} with sheets all covered",
                why[0], why[1], why[2]
            );
        }
        Net {
            pts: pts
                .iter()
                .zip(&found)
                .map(|(x, f)| f.map_or(*x, |f| f.1))
                .collect(),
            makers: found.iter().map(|f| f.map(|f| f.0)).collect(),
            tris,
        }
    }

    /// Every side whose ends lie on different sheets halved (its middle given its maker and
    /// moved onto it, the triangles on it divided), over and again until such sides are no
    /// longer than `fine` or `rounds` are done: how many sides longer than that are left.
    pub(crate) fn refine(&mut self, env: &Env, fine: f64, rounds: usize) -> usize {
        self.refine_near(env, fine, rounds, &[], 0.0)
    }

    /// [`Net::refine`] of the sides within `reach` of one of `near` alone (of all with none).
    pub(crate) fn refine_near(
        &mut self,
        env: &Env,
        fine: f64,
        rounds: usize,
        near: &[P3],
        reach: f64,
    ) -> usize {
        use rayon::prelude::*;
        use std::collections::{HashMap, HashSet};
        // (Sides whose middle has no maker: left as they are.)
        let mut dead: HashSet<(u32, u32)> = HashSet::new();
        let mut left = 0;
        for _ in 0..=rounds {
            // (Each side once, from its lower corner's triangle, before the costly question.)
            let mut sides: Vec<(u32, u32)> = self
                .tris
                .iter()
                .flat_map(|t| {
                    (0..3).map(move |k| (t[k].min(t[(k + 1) % 3]), t[k].max(t[(k + 1) % 3])))
                })
                .filter(|&(a, z)| {
                    let (a, z) = (a as usize, z as usize);
                    (self.pts[a] - self.pts[z]).norm() > fine
                        && (near.is_empty()
                            || near.iter().any(|c| (self.pts[a] - c).norm() <= reach))
                })
                .filter(|e| !dead.contains(e))
                .collect();
            sides.sort_unstable();
            sides.dedup();
            let sides: Vec<(u32, u32)> = sides
                .into_par_iter()
                .filter(
                    |&(a, z)| match (&self.makers[a as usize], &self.makers[z as usize]) {
                        (Some(ma), Some(mz)) => !env.one_sheet(ma, mz),
                        _ => true,
                    },
                )
                .collect();
            left = sides.len();
            if crate::native::env_flag!("CADRS_SWEEP_TRACE") {
                eprintln!("    refine at {fine:.4}: {left} sides, {} dead", dead.len());
            }
            if sides.is_empty() {
                break;
            }
            let mids: Vec<Option<(Maker, P3)>> = sides
                .par_iter()
                .map(|&(a, z)| {
                    let (pa, pz) = (self.pts[a as usize], self.pts[z as usize]);
                    let seeds: Vec<Maker> = [a, z]
                        .iter()
                        .filter_map(|&i| self.makers[i as usize])
                        .collect();
                    // (Midway, or nearer an end where neither sheet's nearest point to the
                    // middle is on the boundary: a ridge sharper than a right angle.)
                    [0.5, 0.25, 0.75, 0.125, 0.875].iter().find_map(|&l| {
                        env.maker_from(&(pa + (pz - pa) * l), 0.5 * (pa - pz).norm(), &seeds)
                    })
                })
                .collect();
            let mut at: HashMap<(u32, u32), u32> = HashMap::new();
            for (e, m) in sides.iter().zip(mids) {
                match m {
                    Some((maker, w)) => {
                        at.insert(*e, self.pts.len() as u32);
                        self.pts.push(w);
                        self.makers.push(Some(maker));
                    }
                    None => {
                        dead.insert(*e);
                    }
                }
            }
            if at.is_empty() {
                break;
            }
            let mut next: Vec<[u32; 3]> = Vec::with_capacity(self.tris.len() + 2 * at.len());
            for t in &self.tris {
                let mid: [Option<u32>; 3] = std::array::from_fn(|k| {
                    let (a, z) = (t[k], t[(k + 1) % 3]);
                    at.get(&(a.min(z), a.max(z))).copied()
                });
                match mid {
                    [None, None, None] => next.push(*t),
                    [Some(a), Some(b), Some(c)] => {
                        next.extend([[t[0], a, c], [a, t[1], b], [c, b, t[2]], [a, b, c]]);
                    }
                    _ => {
                        // (Turned so that side 0 is halved, and side 2 is not unless all are.)
                        let k = (0..3)
                            .find(|&k| mid[k].is_some() && mid[(k + 2) % 3].is_none())
                            .unwrap_or(0);
                        let (p, q, r) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
                        let (a, b) = (mid[k].unwrap_or(p), mid[(k + 1) % 3]);
                        match b {
                            None => next.extend([[p, a, r], [a, q, r]]),
                            Some(b) => next.extend([[p, a, r], [a, b, r], [a, q, b]]),
                        }
                    }
                }
            }
            self.tris = next;
        }
        if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
            eprintln!("  refine: {} sides whose middle has no maker", dead.len());
        }
        left
    }

    /// The corners of regions of fewer than `few` corners given a neighbouring region's sheet
    /// where one passes within `reach` of them on the boundary (a corner of the first mesh on
    /// the curve between two regions, which took a third sheet that only touches there): how
    /// many were.
    pub(crate) fn absorb(&mut self, env: &Env, few: usize, reach: f64) -> usize {
        use rayon::prelude::*;
        let (of, n) = self.regions(env);
        let mut sizes = vec![0usize; n];
        for r in of.iter().flatten() {
            sizes[*r as usize] += 1;
        }
        let small = |i: usize| of[i].is_some_and(|r| sizes[r as usize] < few);
        let mut around: std::collections::HashMap<usize, Vec<Maker>> = Default::default();
        for t in &self.tris {
            for k in 0..3 {
                let (a, z) = (t[k] as usize, t[(k + 1) % 3] as usize);
                for (i, j) in [(a, z), (z, a)] {
                    if small(i)
                        && !small(j)
                        && let Some(m) = self.makers[j]
                    {
                        around.entry(i).or_default().push(m);
                    }
                }
            }
        }
        let moved: Vec<(usize, Maker, P3)> = around
            .par_iter()
            .filter_map(|(&i, ms)| {
                let x = self.pts[i];
                ms.iter()
                    .filter_map(|m| env.foot(m, &x))
                    .filter(|(m, _)| Env::in_motion(m))
                    .filter(|(_, w)| (w - x).norm() <= reach && !env.buried(w))
                    .min_by(|p, q| (p.1 - x).norm().total_cmp(&(q.1 - x).norm()))
                    .map(|(m, w)| (i, m, w))
            })
            .collect();
        for &(i, m, w) in &moved {
            self.makers[i] = Some(m);
            self.pts[i] = w;
        }
        moved.len()
    }

    /// A corner without a maker given one sought from its neighbours' within `reach`, else a
    /// neighbour's sheet's nearest point whatever covers it (a few corners of a mesh are
    /// where no sheet is found: under an edge the mesh rounded off), over and again from the
    /// corners that have one: how many are left without.
    pub(crate) fn adopt(&mut self, env: &Env, reach: f64) -> usize {
        use rayon::prelude::*;
        for _ in 0..8 {
            let mut around: std::collections::HashMap<usize, Vec<Maker>> = Default::default();
            for t in &self.tris {
                for k in 0..3 {
                    let (a, z) = (t[k] as usize, t[(k + 1) % 3] as usize);
                    for (i, j) in [(a, z), (z, a)] {
                        if self.makers[i].is_none()
                            && let Some(m) = self.makers[j]
                        {
                            around.entry(i).or_default().push(m);
                        }
                    }
                }
            }
            if around.is_empty() {
                break;
            }
            let found: Vec<(usize, Maker, P3)> = around
                .par_iter()
                .filter_map(|(&i, ms)| {
                    let x = self.pts[i];
                    env.maker_from(&x, reach, ms)
                        .or_else(|| {
                            ms.iter()
                                .filter_map(|m| env.foot(m, &x))
                                .filter(|f| Env::in_motion(&f.0) && (f.1 - x).norm() <= reach)
                                .min_by(|p, q| (p.1 - x).norm().total_cmp(&(q.1 - x).norm()))
                        })
                        .map(|(m, w)| (i, m, w))
                })
                .collect();
            if found.is_empty() {
                break;
            }
            for (i, m, w) in found {
                self.makers[i] = Some(m);
                self.pts[i] = w;
            }
        }
        self.makers.iter().filter(|m| m.is_none()).count()
    }

    /// The regions of one sheet: each corner's (None for a corner without a maker), and how
    /// many there are.
    pub(crate) fn regions(&self, env: &Env) -> (Vec<Option<u32>>, usize) {
        self.regions_of(&self.joined(env))
    }

    /// The sides whose two corners are on one pass of one sheet ([`Env::one_sheet`]), each by
    /// its lower corner first.
    pub(crate) fn joined(&self, env: &Env) -> std::collections::HashSet<(u32, u32)> {
        use rayon::prelude::*;
        let mut sides: Vec<(u32, u32)> = self
            .tris
            .iter()
            .flat_map(|t| (0..3).map(move |k| (t[k].min(t[(k + 1) % 3]), t[k].max(t[(k + 1) % 3]))))
            .collect();
        sides.sort_unstable();
        sides.dedup();
        sides
            .into_par_iter()
            .filter(
                |&(a, z)| match (&self.makers[a as usize], &self.makers[z as usize]) {
                    (Some(ma), Some(mz)) => env.one_sheet(ma, mz),
                    _ => false,
                },
            )
            .collect()
    }

    /// [`Net::regions`] from the sides [`Net::joined`] gave.
    pub(crate) fn regions_of(
        &self,
        joined: &std::collections::HashSet<(u32, u32)>,
    ) -> (Vec<Option<u32>>, usize) {
        let mut parent: Vec<usize> = (0..self.pts.len()).collect();
        fn find(p: &mut [usize], mut i: usize) -> usize {
            while p[i] != i {
                p[i] = p[p[i]];
                i = p[i];
            }
            i
        }
        for t in &self.tris {
            for k in 0..3 {
                let (a, z) = (t[k] as usize, t[(k + 1) % 3] as usize);
                if joined.contains(&(a.min(z) as u32, a.max(z) as u32)) {
                    let (ra, rz) = (find(&mut parent, a), find(&mut parent, z));
                    parent[ra] = rz;
                }
            }
        }
        let mut ids: std::collections::HashMap<usize, u32> = Default::default();
        let of: Vec<Option<u32>> = (0..self.pts.len())
            .map(|i| {
                self.makers[i]?;
                let r = find(&mut parent, i);
                let n = ids.len() as u32;
                Some(*ids.entry(r).or_insert(n))
            })
            .collect();
        (of, ids.len())
    }
}

/// A curve between two regions: the sides it crosses, in order (each by its two corners),
/// the junctions it ends at (none: it closes on itself), and its two regions.
pub(crate) struct Chain {
    pub sides: Vec<(u32, u32)>,
    pub ends: Option<[usize; 2]>,
    pub regions: (u32, u32),
    /// The triangle it runs into across its first side.
    pub into: usize,
}

impl Net {
    /// The curves between sheets: `cut` says which sides cross from one sheet, or one pass of
    /// a sheet, to another. The junctions are the triangles of three such sides (three sheets
    /// meet) and of one (a curve between two passes of one region ends); the chains run
    /// between them, each side given from the corner on the chain's one hand to the corner on
    /// its other. `of` is each corner's region.
    pub(crate) fn chains(
        &self,
        of: &[Option<u32>],
        cut: &(dyn Fn(u32, u32) -> bool + Sync),
    ) -> (Vec<usize>, Vec<Chain>) {
        use std::collections::HashMap;
        let side = |a: u32, z: u32| (a.min(z), a.max(z));
        let sides_of = |ti: usize| -> Vec<(u32, u32)> {
            let t = &self.tris[ti];
            (0..3)
                .filter(|&k| cut(t[k], t[(k + 1) % 3]))
                .map(|k| side(t[k], t[(k + 1) % 3]))
                .collect()
        };
        let mut on: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
        let mut junctions: Vec<usize> = Vec::new();
        let mut junction_of: HashMap<usize, usize> = HashMap::new();
        for ti in 0..self.tris.len() {
            let m = sides_of(ti);
            for &e in &m {
                on.entry(e).or_default().push(ti);
            }
            if m.len() == 3 || m.len() == 1 {
                junction_of.insert(ti, junctions.len());
                junctions.push(ti);
            }
        }
        let regions = |e: (u32, u32)| {
            (
                of[e.0 as usize].unwrap_or(u32::MAX),
                of[e.1 as usize].unwrap_or(u32::MAX),
            )
        };
        // The next side, turned as the one before it: they share a corner, on one hand.
        let turned = |prev: (u32, u32), next: (u32, u32)| {
            let other = |c: u32| if next.0 == c { next.1 } else { next.0 };
            if next.0 == prev.0 || next.1 == prev.0 {
                (prev.0, other(prev.0))
            } else {
                (other(prev.1), prev.1)
            }
        };
        let mut seen: std::collections::HashSet<(u32, u32)> = Default::default();
        let mut chains = Vec::new();
        // From a side into the triangle `first`: on to a junction or back to the start.
        let walk =
            |start: (u32, u32), first: usize, seen: &mut std::collections::HashSet<(u32, u32)>| {
                let mut sides = vec![start];
                let (mut e, mut ti) = (start, first);
                loop {
                    if let Some(&j) = junction_of.get(&ti) {
                        return (sides, Some(j));
                    }
                    let Some(&next) = sides_of(ti).iter().find(|&&x| x != side(e.0, e.1)) else {
                        return (sides, None);
                    };
                    if next == side(start.0, start.1) || !seen.insert(next) {
                        return (sides, None);
                    }
                    let next_turned = turned(e, next);
                    sides.push(next_turned);
                    let Some(&tn) = on[&next].iter().find(|&&x| x != ti) else {
                        return (sides, None);
                    };
                    (e, ti) = (next_turned, tn);
                }
            };
        for (j, &tj) in junctions.iter().enumerate() {
            for e in sides_of(tj) {
                if !seen.insert(e) {
                    continue;
                }
                let Some(&tn) = on[&e].iter().find(|&&x| x != tj) else {
                    continue;
                };
                let (sides, end) = walk(e, tn, &mut seen);
                chains.push(Chain {
                    regions: regions(e),
                    sides,
                    ends: end.map(|z| [j, z]),
                    into: tn,
                });
            }
        }
        let mut rest: Vec<(u32, u32)> = on.keys().copied().collect();
        rest.sort_unstable();
        for e in rest {
            if !seen.insert(e) {
                continue;
            }
            let (sides, _) = walk(e, on[&e][0], &mut seen);
            chains.push(Chain {
                regions: regions(e),
                sides,
                ends: None,
                into: on[&e][0],
            });
        }
        (junctions, chains)
    }
}

/// A junction's point, on its triangle's three sheets where they cross within `reach` of its
/// middle (else the middle), with each of its three corners' maker there, and whether it is
/// on all three.
fn junction(env: &Env, net: &Net, ti: usize, reach: f64) -> ((P3, Vec<(u32, Maker)>), bool) {
    let found = junction_of_sheets(env, net, ti, reach);
    if found.1 {
        return found;
    }
    // Sheets that don't cross in a point: all of one vertex's path, perhaps.
    let t = net.tris[ti];
    let ms: Vec<Maker> = t.iter().filter_map(|&i| net.makers[i as usize]).collect();
    let middle = P3::from(t.iter().map(|&i| net.pts[i as usize].coords).sum::<V3>() / 3.0);
    if ms.len() == 3
        && let Some((w, at)) = env.at_vertex(&ms, &middle, 8.0 * reach)
    {
        if crate::native::env_flag!("CADRS_SWEEP_DEBUG") && (w - middle).norm() > 2.0 * reach {
            eprintln!(
                "    a junction at a vertex {:.2} of the side away: {at:?}",
                (w - middle).norm() / reach
            );
        }
        return ((w, t.iter().copied().zip(at).collect()), true);
    }
    if ms.len() == 3
        && let Some((w, at)) = env.path_through(&ms, &middle, reach)
    {
        return ((w, t.iter().copied().zip(at).collect()), true);
    }
    found
}

/// [`junction`] where the three sheets cross in a point, or an edge's sweep pinches.
fn junction_of_sheets(
    env: &Env,
    net: &Net,
    ti: usize,
    reach: f64,
) -> ((P3, Vec<(u32, Maker)>), bool) {
    let t = net.tris[ti];
    let ms: Vec<Maker> = t.iter().filter_map(|&i| net.makers[i as usize]).collect();
    let mut x = P3::from(t.iter().map(|&i| net.pts[i as usize].coords).sum::<V3>() / 3.0);
    let start = x;
    // A triangle with one side between two passes of an edge's sweep: the curve between them
    // ends where the sweep pinches, sought from the corner that is on both.
    if ms.len() == 3 {
        let cuts: Vec<usize> = (0..3)
            .filter(|&k| !env.one_sheet(&ms[k], &ms[(k + 1) % 3]))
            .collect();
        if let [k] = cuts[..]
            && let Maker::Edge { edge, s, t: at } = ms[(k + 2) % 3]
            && let Some((q, w)) = env.pinch(edge, [s, at])
        {
            let m = Maker::Edge {
                edge,
                s: q[0],
                t: q[1],
            };
            if crate::native::env_flag!("CADRS_SWEEP_TRACE") {
                eprintln!(
                    "    pinch of edge {edge} at {q:?}, {:.4} from its triangle",
                    (w - start).norm()
                );
            }
            if (w - start).norm() <= 8.0 * reach {
                return ((w, t.iter().map(|&i| (i, m)).collect()), true);
            }
        }
    }
    let mut feet: Vec<(Maker, P3)> = Vec::new();
    for _ in 0..40 {
        feet = ms.iter().filter_map(|m| env.foot(m, &x)).collect();
        if crate::native::env_flag!("CADRS_SWEEP_TRACE") {
            eprintln!(
                "    tri {ti} at {:?}: {:?}",
                x.coords.as_slice(),
                feet.iter()
                    .map(|f| (f.0, (f.1 - x).norm()))
                    .collect::<Vec<_>>()
            );
        }
        if feet.len() != 3 {
            break;
        }
        let ns: Vec<V3> = feet.iter().map(|f| env.normal(&f.0)).collect();
        let m = M3::from_rows(&[ns[0].transpose(), ns[1].transpose(), ns[2].transpose()]);
        let rhs = V3::new(
            (feet[0].1 - x).dot(&ns[0]),
            (feet[1].1 - x).dot(&ns[1]),
            (feet[2].1 - x).dot(&ns[2]),
        );
        if rhs.norm() <= tol::REL_FINE * env.size {
            break;
        }
        // (Three planes that don't meet in a point: two sheets tangent there.)
        let Some(step) = m.svd(true, true).solve(&rhs, tol::ANGULAR_POINT).ok() else {
            break;
        };
        x += step;
        if (x - start).norm() > reach {
            x = start;
            break;
        }
    }
    let met = |x: &P3, feet: &[(Maker, P3)]| {
        feet.len() == 3 && feet.iter().all(|f| (f.1 - x).norm() <= tol::REL * env.size)
    };
    // (A crossing past the motion's ends is of the sheets run on, not of the boundary.)
    let past = |m: &Maker| match *m {
        Maker::Face { t, .. } | Maker::Edge { t, .. } => !(-0.001..=1.001).contains(&t),
        _ => false,
    };
    let stray = met(&x, &feet) && feet.iter().any(|f| past(&f.0));
    if ms.len() == 3 && (stray || !met(&x, &feet)) {
        // Two of the sheets tangent: along their curve to the third sheet, from the
        // triangle's middle, for each two in turn.
        for k in 0..3 {
            let (ia, iz, ic) = (k, (k + 1) % 3, (k + 2) % 3);
            let p = |i: usize| net.pts[t[i] as usize];
            let Some(dir) = (nalgebra::center(&p(ia), &p(iz)) - p(ic)).try_normalize(tol::TINY)
            else {
                continue;
            };
            let (mut ma, mut mz, mut mc) = (ms[ia], ms[iz], ms[ic]);
            let mut y = start;
            let mut done = false;
            for _ in 0..40 {
                let Some((fa, fz, on)) = env
                    .border(&ma, &mz, &y, &dir)
                    .or_else(|| env.crossing(&ma, &mz, &y))
                else {
                    break;
                };
                let Some((fc, w)) = env.foot(&mc, &on) else {
                    break;
                };
                (ma, mz, mc) = (fa, fz, fc);
                if (w - on).norm() <= tol::REL * env.size {
                    y = on;
                    done = !stray || ![ma, mz, mc].iter().any(past);
                    break;
                }
                y = w;
                if (y - start).norm() > reach {
                    break;
                }
            }
            if done {
                x = y;
                feet = vec![(ms[0], y); 3];
                feet[ia].0 = ma;
                feet[iz].0 = mz;
                feet[ic].0 = mc;
                break;
            }
        }
    }
    if !met(&x, &feet) {
        // Neither: sheets that glance. The point nearest all three near the triangle's
        // middle, each sheet's maker at its nearest point.
        x = start;
        for _ in 0..20 {
            feet = ms.iter().filter_map(|m| env.foot(m, &x)).collect();
            if feet.len() != 3 {
                break;
            }
            let ns: Vec<V3> = feet.iter().map(|f| env.normal(&f.0)).collect();
            let m = M3::from_rows(&[ns[0].transpose(), ns[1].transpose(), ns[2].transpose()]);
            let rhs = V3::new(
                (feet[0].1 - x).dot(&ns[0]),
                (feet[1].1 - x).dot(&ns[1]),
                (feet[2].1 - x).dot(&ns[2]),
            );
            let Some(step) = m.svd(true, true).solve(&rhs, 0.1).ok() else {
                break;
            };
            if step.norm() <= tol::REL_FINE * env.size || (x + step - start).norm() > reach {
                break;
            }
            x += step;
        }
        feet = ms.iter().filter_map(|m| env.foot(m, &x)).collect();
        if feet.len() != 3 {
            x = start;
            feet = ms.iter().filter_map(|m| env.foot(m, &x)).collect();
        }
    }
    let ms: Vec<(u32, Maker)> = if feet.len() == 3 {
        t.iter().zip(&feet).map(|(&i, f)| (i, f.0)).collect()
    } else {
        t.iter()
            .filter_map(|&i| Some((i, net.makers[i as usize]?)))
            .collect()
    };
    let on = ms.len() == 3
        && ms
            .iter()
            .all(|m| (env.point(&m.1) - x).norm() <= tol::REL_POINT * env.size);
    ((x, ms), on)
}

/// The body with its loose edges put on their faces ([`edges::on_their_faces`]): an edge
/// 8e-4 mm off had a whole boat's sweep told no finer.
fn tight(b: &Body) -> Body {
    let began = web_time::Instant::now();
    let within = tol::REL_CONFUSION * b.bbox().diagonal();
    let mut b = b.clone();
    let (put, left) = edges::on_their_faces(&mut b, within);
    if crate::native::env_flag!("CADRS_SWEEP_DEBUG") && put + left > 0 {
        eprintln!(
            "  contact set: {put} loose edges put on their faces, {left} left as they are, in {:.1} s; the loosest edge is now {:.2e}, the loosest vertex {:.2e}",
            began.elapsed().as_secs_f64(),
            b.edges.iter().map(|e| e.tol).fold(0.0, f64::max),
            b.verts.iter().map(|v| v.tol).fold(0.0, f64::max)
        );
    }
    b
}

/// The body with no face closed on itself and each face's normal turning continuously in its
/// surface's parameters: a face's contact is followed over such a face only. With each of
/// its faces' face of `b`, and which piece of that face between its seams it is cut from.
fn conditioned(b: &Body) -> (Body, Vec<(usize, usize)>) {
    let began = web_time::Instant::now();
    let mut cut = b.clone();
    let halves = super::heal_split::split_closed(&mut cut).ok();
    let least = tol::REL_POINT * b.bbox().diagonal();
    let strips = halves
        .as_ref()
        .and_then(|_| super::heal_split::split_curvature(&mut cut, least).ok());
    let (closed, smooth) = (halves.is_some(), strips.is_some());
    let from: Vec<(usize, usize)> = match (&halves, &strips) {
        (Some(halves), Some(strips)) => strips.iter().map(|&h| (halves[h], h)).collect(),
        _ => (0..b.faces.len()).map(|f| (f, f)).collect(),
    };
    super::heal_split::unit_speed(&mut cut);
    // (The edges the cutting made, or cut: their curves in the faces are its own.)
    let within = tol::REL_CONFUSION * b.bbox().diagonal();
    edges::on_their_faces(&mut cut, within);
    if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
        eprintln!(
            "  contact set: the body's {} faces and {} edges cut into {} and {} (closed faces {closed}, curvature breaks {smooth}) in {:.1} s; the loosest edge {:.2e}, vertex {:.2e}",
            b.faces.len(),
            b.edges.len(),
            cut.faces.len(),
            cut.edges.len(),
            began.elapsed().as_secs_f64(),
            cut.edges.iter().map(|e| e.tol).fold(0.0, f64::max),
            cut.verts.iter().map(|v| v.tol).fold(0.0, f64::max)
        );
        // (The faces left narrower than a cut is made.)
        for f in 0..cut.faces.len() {
            let pts: Vec<P3> = cut.faces[f]
                .loops
                .iter()
                .flatten()
                .flat_map(|c| {
                    let e = &cut.edges[c.edge];
                    (0..=8).map(move |i| e.curve.point(e.t[0] + (e.t[1] - e.t[0]) * i as f64 / 8.0))
                })
                .collect();
            let lo = pts
                .iter()
                .fold(V3::repeat(f64::INFINITY), |m, p| m.inf(&p.coords));
            let hi = pts
                .iter()
                .fold(V3::repeat(f64::NEG_INFINITY), |m, p| m.sup(&p.coords));
            if (hi - lo).norm() < least {
                eprintln!("    face {f} is {:.3e} across", (hi - lo).norm());
            }
        }
    }
    if smooth {
        (cut, from)
    } else {
        let mut whole = b.clone();
        super::heal_split::unit_speed(&mut whole);
        (whole, from)
    }
}

impl Env<'_> {
    /// The body with each of `faces` cut along the lines of u and of v beside the points its
    /// contact crosses itself at ([`Env::beside_crossings`]), with each face's face of the
    /// first body as `from` gives them. None where no contact of them crosses itself, or no
    /// cut divides its face.
    fn cut_beside_crossings(
        &self,
        faces: &[usize],
        from: &[(usize, usize)],
    ) -> Option<(Body, Vec<(usize, usize)>)> {
        use super::heal_split::{Dir, split_face_iso};
        use rayon::prelude::*;
        let lines: Vec<(usize, (Vec<f64>, Vec<f64>))> = faces
            .par_iter()
            .map(|&f| (f, self.beside_crossings(f)))
            .filter(|(_, (us, vs))| !us.is_empty() || !vs.is_empty())
            .collect();
        let mut cut = self.b.clone();
        let mut from = from.to_vec();
        for (face, (us, vs)) in &lines {
            let strips = split_face_iso(&mut cut, *face, Dir::U, us).ok()?;
            let mut pieces = Vec::new();
            for strip in strips {
                pieces.extend(split_face_iso(&mut cut, strip, Dir::V, vs).ok()?);
            }
            from.resize(cut.faces.len(), from[*face]);
            if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
                eprintln!(
                    "  contact set: face {face} cut beside the points its contact crosses itself, at u {us:.5?} and v {vs:.5?}, into {pieces:?}"
                );
            }
        }
        if cut.faces.len() == self.b.faces.len() {
            return None;
        }
        super::heal_split::unit_speed(&mut cut);
        Some((cut, from))
    }

    /// Prints how `solid`, the faces kept of the contact set `shell`, lies about the sweep's
    /// boundary by a grid of step `cell` ([`band::SweptBand::against`]).
    fn held_against_band(&self, cell: f64, shell: &Body, own: &[contact::Own], solid: &Body) {
        let t0 = web_time::Instant::now();
        let band = match self.band(cell) {
            Ok(band) => band,
            Err(e) => {
                eprintln!("  band: {e}");
                return;
            }
        };
        let made = t0.elapsed().as_secs_f64();
        let at = band.against(solid);
        // (A cell's share of the boundary: the band's area over its cells.)
        let each = band.area / band.cells.len().max(1) as f64;
        eprintln!(
            "  band of {cell} mm: {} cells, area {:.1}, volume {:.3}, in {made:.1} s; of the kept faces' {} points {} lie off it, {} faces mostly: {:?}",
            band.cells.len(),
            band.area,
            band.volume,
            at.points,
            at.off,
            at.faces_off.len(),
            at.faces_off
                .iter()
                .take(16)
                .map(|f| (f.0, f.1, f.2))
                .collect::<Vec<_>>()
        );
        // (Whose is the error: the body's least distance from a point of each such face,
        // over the whole motion. Near nothing, the band has no cell where the boundary is.)
        // (A cell's maker: the body's face or edge, and its chart.)
        let kind = |c: usize| match &own[c] {
            contact::Own::Edge(e) => format!("edge {e}"),
            contact::Own::Face(f) => format!("face {f} over u or v"),
            contact::Own::At(t, f) => format!("face {f} at {t}"),
            contact::Own::Solved { face, .. } => format!("face {face} over itself"),
            contact::Own::Chord { face, span, warp } => {
                format!("face {face} along a chord over {span:.4?}, warped {warp:?}")
            }
            contact::Own::Tilt(tilt) => format!("face {} over a plane", tilt.face),
        };
        for (fi, off, of, x) in at.faces_off.iter().take(16) {
            let (least, t, ..) = self.least(x, None);
            let from = shell
                .faces
                .iter()
                .position(|f| f.surf == solid.faces[*fi].surf)
                .map_or(String::new(), |c| format!(" (cell {c}: {})", kind(c)));
            eprintln!(
                "    kept face {fi}{from}: {off} of its {of} points off the band; at {x:.3?} the body's least distance is {least:.3e} (t {t:.5})"
            );
        }
        eprintln!(
            "  band of {cell} mm: {} of its cells have no kept face, about {:.1} mm² of {:.1}, in {} holes ({:.1} s)",
            at.bare,
            at.bare as f64 * each,
            band.area,
            at.holes.len(),
            t0.elapsed().as_secs_f64()
        );
        // The cells of the contact set whose sheet passes through a hole's middle.
        let polys: Vec<Option<Vec<Vec<P2>>>> = vec![None; shell.faces.len()];
        let polys = std::sync::Mutex::new(polys);
        for &(size, x, t) in at.holes.iter().take(24) {
            use rayon::prelude::*;
            let pass: Vec<(usize, f64, bool)> = (0..shell.faces.len())
                .into_par_iter()
                .filter_map(|fi| {
                    let f = &shell.faces[fi];
                    let (u, v) = f.surf.project(&x, None);
                    let off = (f.surf.eval(u, v) - x).norm();
                    if !(off <= cell) {
                        return None;
                    }
                    let poly = {
                        let mut all = polys.lock().ok()?;
                        all[fi]
                            .get_or_insert_with(|| {
                                super::classify::face_polygons_coarse(shell, f, 100.0)
                            })
                            .clone()
                    };
                    // (Whether the body covers the cell's point there at another instant.)
                    let w = f.surf.eval(u, v);
                    let under = self.buried_apart(&w, t.clamp(0.0, 1.0));
                    trim::within(&poly, &P2::new(u, v)).then_some((fi, off, under))
                })
                .collect();
            // (The body's face that touches there then: a refused contact has no cell.)
            let place = self.motion.place(t.clamp(0.0, 1.0));
            let seat = Self::seat(&place, &x);
            let (_, face, _) = self.md.nearest(&seat);
            eprintln!(
                "    a hole of {size} cells (about {:.1} mm²) about {x:.3?}, touched at t {t:.5} by the body's face {face}: cells passing there {:?}",
                size as f64 * each,
                pass.iter()
                    .map(|(fi, off, under)| format!(
                        "{fi} ({}, {off:.3} off, {} there)",
                        kind(*fi),
                        if *under { "covered" } else { "bare" }
                    ))
                    .collect::<Vec<_>>()
            );
            // (Where a bare cell about the hole comes under the sweep, eight ways out along
            // its sheet: how far, the instant the body is deepest over it just past there
            // and its face nearest then, and the other cells and kept faces that pass
            // there. A sheet that should cross the cell there is one of those, or none is.)
            for &(fi, _, under) in &pass {
                if under {
                    continue;
                }
                let f = &shell.faces[fi];
                let (u, v) = f.surf.project(&x, None);
                let (_, su, sv) = f.surf.d1(u, v);
                let at_t = t.clamp(0.0, 1.0);
                for k in 0..8 {
                    let turn = k as f64 * std::f64::consts::FRAC_PI_4;
                    let (Some(along), Some(across)) = (
                        su.try_normalize(tol::TINY),
                        su.cross(&sv).cross(&su).try_normalize(tol::TINY),
                    ) else {
                        continue;
                    };
                    let way = along * turn.cos() + across * turn.sin();
                    let on = |far: f64| {
                        let w = f.surf.eval(u, v) + way * far;
                        let (a, z) = f.surf.project(&w, Some((u, v)));
                        f.surf.eval(a, z)
                    };
                    let step = 0.25 * cell;
                    let Some(out) = (1..=64)
                        .map(|n| n as f64 * step)
                        .find(|&far| self.buried_apart(&on(far), at_t))
                    else {
                        eprintln!(
                            "      on cell {fi}, way {k}: bare as far as {:.1}",
                            64.0 * step
                        );
                        continue;
                    };
                    let (mut bare, mut covered) = (out - step, out);
                    for _ in 0..10 {
                        let mid = 0.5 * (bare + covered);
                        match self.buried_apart(&on(mid), at_t) {
                            true => covered = mid,
                            false => bare = mid,
                        }
                    }
                    let rim = on(covered);
                    let (deep, at, ..) = self.least(&on(covered + 0.1 * cell), None);
                    let seat = Self::seat(&self.motion.place(at), &rim);
                    let (_, face, _) = self.md.nearest(&seat);
                    let near = |body: &Body, own: bool| -> Vec<String> {
                        (0..body.faces.len())
                            .into_par_iter()
                            .filter_map(|c| {
                                let g = &body.faces[c];
                                if own && c == fi {
                                    return None;
                                }
                                let (a, z) = g.surf.project(&rim, None);
                                let off = (g.surf.eval(a, z) - rim).norm();
                                if !(off <= 0.05 * cell) {
                                    return None;
                                }
                                let poly = super::classify::face_polygons_coarse(body, g, 100.0);
                                let inside = trim::within(&poly, &P2::new(a, z));
                                Some(match own {
                                    true => {
                                        format!("{c} ({}, {off:.1e} off, within {inside})", kind(c))
                                    }
                                    false => format!("{c} ({off:.1e} off, within {inside})"),
                                })
                            })
                            .collect()
                    };
                    eprintln!(
                        "      on cell {fi}, way {k}: under the sweep from {covered:.3} out at {rim:.3?} ({deep:.3} at t {at:.5} under face {face}); cells there {:?}; kept faces there {:?}",
                        near(shell, true),
                        near(solid, false)
                    );
                }
            }
            // (What of the face touches: its inside, where its contact is the maker, or an
            // edge of it, whose sweep is.)
            let face = face as usize;
            let f = &self.b.faces[face];
            let (u, v) = f.surf.project(&seat, None);
            let foot = f.surf.eval(u, v);
            let uv = P2::new(u, v);
            let edge = f
                .loops
                .iter()
                .flatten()
                .map(|c| {
                    let e = &self.b.edges[c.edge];
                    let s = e.curve.closest(&foot, e.t[0], e.t[1]);
                    (c.edge, (e.curve.point(s) - foot).norm())
                })
                .min_by(|a, z| a.1.total_cmp(&z.1));
            eprintln!(
                "      the face there at ({u:.4}, {v:.4}), {:.3e} off: lead {:.3e}, exposure {:?}; its nearest edge {:?}",
                (foot - seat).norm(),
                self.lead(face, uv, t),
                self.exposure(face, uv, t),
                edge.map(|(e, off)| format!(
                    "{e}, {off:.3e} off, sharp {}, hollow {}, of faces {:?}",
                    self.sharp(e),
                    self.hollow(e),
                    &self.edge_faces[e]
                ))
            );
        }
    }
}

/// The swept solid of `b` by `steps`, exactly: its contact set ([`Env::contact_body`])
/// trimmed by its own crossings ([`Env::cut_by_crossings`]); an error says what could not
/// be made, or how what was made is not the sweep ([`Env::is_sweep`]).
pub(crate) fn swept_exact(
    b: &Body,
    steps: &[crate::RigidStep],
) -> Result<(Body, Vec<usize>), String> {
    swept_exact_(b, steps, false, &mut None)
}

/// [`swept_exact`], with what the count told of the trim's pieces (where the trim was made),
/// the count across each witnessed piece asked too ([`keep::Counted::rule`]).
pub(crate) fn swept_exact_counted(
    b: &Body,
    steps: &[crate::RigidStep],
) -> (Swept, Option<keep::Counted>) {
    let mut counted = None;
    let solid = swept_exact_(b, steps, true, &mut counted);
    (solid, counted)
}

/// An exact sweep's solid and the face of the body each of its faces continues, or what
/// could not be made.
type Swept = Result<(Body, Vec<usize>), String>;

fn swept_exact_(
    b: &Body,
    steps: &[crate::RigidStep],
    both: bool,
    told: &mut Option<keep::Counted>,
) -> Swept {
    let b = &tight(b);
    let motion = Motion::Steps(steps);
    let kept = std::env::var("CADRS_SWEEP_REPLAY").ok();
    if let Some(before) = kept.as_ref().and_then(|f| replay::Before::read(f, steps)) {
        let replay::Before {
            cut,
            from,
            shell,
            own,
            unburied,
        } = before?;
        let env = Env::new(&cut, &motion).ok_or("the body's mesh doesn't close")?;
        env.unburied
            .store(unburied, std::sync::atomic::Ordering::Relaxed);
        return env.from_contact(b, &from, &shell, &own, both, told);
    }
    let (cut, from) = conditioned(b);
    let env = Env::new(&cut, &motion).ok_or("the body's mesh doesn't close")?;
    // Each face cut beside the points its contact crosses itself at, before any sheet: where
    // none does, the body as it is.
    let all: Vec<usize> = (0..env.b.faces.len()).collect();
    let crossed = env.cut_beside_crossings(&all, &from);
    let env_cut;
    let (env, from) = match &crossed {
        Some((cut, from)) => {
            env_cut = Env::new(cut, &motion).ok_or("the body's mesh doesn't close")?;
            (&env_cut, from)
        }
        None => (&env, &from),
    };
    let (shell, own) = env.contact_body()?;
    if let Some(file) = &kept {
        let before = replay::Before {
            cut: env.b.clone(),
            from: from.clone(),
            shell,
            own,
            unburied: env.unburied.load(std::sync::atomic::Ordering::Relaxed),
        };
        before.write(file)?;
        return env.from_contact(b, from, &before.shell, &before.own, both, told);
    }
    env.from_contact(b, from, &shell, &own, both, told)
}

impl Env<'_> {
    /// The swept solid from its contact set.
    fn from_contact(
        &self,
        b: &Body,
        from: &[(usize, usize)],
        shell: &Body,
        own: &[contact::Own],
        both: bool,
        told: &mut Option<keep::Counted>,
    ) -> Swept {
        let env = self;
        let (mut solid, cells, counted) = env.cut_by_crossings(shell, own, both)?;
        *told = Some(counted);
        let mut made = env.ends_whole(b, from, own, &cells, &mut solid);
        if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
            let (made, kept) = super::sweep_tube::jets_kept();
            eprintln!("  the motion's place asked of the sheets: {made} made, {kept} kept");
        }
        // (`CADRS_SWEEP_BAND=<mm>`: the kept faces held against the sweep by a grid of that
        // step, [`Env::band`]: the faces off its boundary, and the boundary no face lies on with
        // the cells of the contact set that pass there.)
        if let Some(cell) = std::env::var("CADRS_SWEEP_BAND")
            .ok()
            .and_then(|v| v.parse::<f64>().ok())
        {
            env.held_against_band(cell, &shell, &own, &solid);
        }
        // The faces on contacts fitted, not on the body's own surfaces (where it begins and ends).
        let on_fit: Vec<bool> = (0..solid.faces.len())
            .map(|i| {
                cells
                    .get(i)
                    .is_some_and(|&c| !matches!(own[c], contact::Own::At(..)))
            })
            .collect();
        let fitted = splined(&mut solid, &on_fit, &mut made);
        // (`CADRS_SWEEP_KEPT=<file>`: the kept faces as an open shell in a STEP file, checked or
        // not, to look at what does not close; less those a reader refuses for their size, as
        // two of the boat's with an edge fitted through a point that is no number.)
        if let Ok(file) = std::env::var("CADRS_SWEEP_KEPT") {
            let mut kept = solid.clone();
            kept.solids.clear();
            let far = |p: P3| !p.iter().all(|x| x.abs() <= tol::SIZE);
            let far_edge = |e: &super::topo::Edge| match &e.curve {
                super::curve::Curve::Nurbs(n) => n.cps.iter().any(|h| far(super::nurbs::dehom(h))),
                c => far(c.point(e.t[0])) || far(c.point(e.t[1])),
            };
            let faces: Vec<usize> = (0..kept.faces.len())
                .filter(|&f| {
                    let f = &kept.faces[f];
                    let far_surf = matches!(
                        &f.surf,
                        super::surface::Surface::Nurbs(n)
                            if n.cps.iter().flatten().any(|h| far(super::nurbs::dehom(h)))
                    );
                    !far_surf
                        && !f
                            .loops
                            .iter()
                            .flatten()
                            .any(|c| far_edge(&kept.edges[c.edge]))
                })
                .collect();
            if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
                eprintln!(
                    "  kept faces written to {file}: {} of {}",
                    faces.len(),
                    kept.faces.len()
                );
            }
            kept.shells = vec![super::topo::Shell {
                faces,
                closed: false,
            }];
            // (`CADRS_SWEEP_COLOURS=<step file>`: each kept face in the colour that file gives
            // the body's face that made it.)
            let colours: Vec<Option<super::step::Rgba>> = std::env::var("CADRS_SWEEP_COLOURS")
                .ok()
                .map(|from| {
                    let of = colours_from(&from, b);
                    made.iter().map(|&f| of.get(f).copied().flatten()).collect()
                })
                .unwrap_or_default();
            let step = super::step::write_colored("swept", &[(&kept, "swept")], &[&colours], &[]);
            let _ = std::fs::write(&file, step);
        }
        fitted?;
        env.is_sweep(&solid)?;
        Ok((solid, made))
    }
}

/// (`CADRS_SWEEP_COLOURS`: the colour a STEP file gives each face of `b`, by the file's face
/// nearest a point within it; none where the file can't be read or colours nothing there.)
fn colours_from(file: &str, b: &Body) -> Vec<Option<super::step::Rgba>> {
    use super::classify::face_polygons_coarse;
    use rayon::prelude::*;
    let Some(model) = std::fs::read(file)
        .ok()
        .and_then(|bytes| super::step::read(&bytes).ok())
    else {
        return Vec::new();
    };
    // The file's faces where they are placed, each with its outline and colour.
    let placed: Vec<(Body, Vec<Option<super::step::Rgba>>)> = model
        .occurrences
        .iter()
        .filter_map(|o| {
            let part = model.parts.get(o.part)?;
            Some((part.body.transformed(&o.placement), part.colors.clone()))
        })
        .collect();
    let theirs: Vec<Theirs> = placed
        .iter()
        .flat_map(|(body, colours)| {
            body.faces.iter().enumerate().map(move |(i, f)| {
                let outline = face_polygons_coarse(body, f, 100.0);
                // Its box: its outline's points and a grid over their (u, v) box, and a
                // tenth more.
                let first = outline
                    .iter()
                    .flatten()
                    .next()
                    .copied()
                    .unwrap_or(P2::origin());
                let (qlo, qhi) = outline
                    .iter()
                    .flatten()
                    .fold((first, first), |(lo, hi), q| (lo.inf(q), hi.sup(q)));
                let grid = (0..=8).flat_map(|i| {
                    (0..=8).map(move |j| {
                        P2::new(
                            qlo.x + (qhi.x - qlo.x) * i as f64 / 8.0,
                            qlo.y + (qhi.y - qlo.y) * j as f64 / 8.0,
                        )
                    })
                });
                let pts: Vec<P3> = outline
                    .iter()
                    .flatten()
                    .copied()
                    .chain(grid)
                    .map(|q| f.surf.eval(q.x, q.y))
                    .collect();
                let start = pts.first().copied().unwrap_or(P3::origin());
                let (lo, hi) = pts
                    .iter()
                    .fold((start, start), |(lo, hi), p| (lo.inf(p), hi.sup(p)));
                let pad = V3::repeat(0.1 * (hi - lo).norm() + tol::REL_POINT * b.bbox().diagonal());
                Theirs {
                    surf: &f.surf,
                    outline,
                    lo: lo - pad,
                    hi: hi + pad,
                    colour: colours.get(i).copied().flatten(),
                }
            })
        })
        .collect();
    let size = b.bbox().diagonal();
    b.faces
        .par_iter()
        .map(|f| {
            let polys = face_polygons_coarse(b, f, 100.0);
            let q = super::boolean::interior_points_of_polys(&polys)
                .first()
                .copied()?;
            let p = f.surf.eval(q.x, q.y);
            theirs
                .iter()
                .filter(|t| (0..3).all(|k| t.lo[k] <= p[k] && p[k] <= t.hi[k]))
                .filter_map(|t| {
                    let (u, v) = t.surf.project(&p, None);
                    let within =
                        super::uvdomain::FaceDomain::new(t.surf, &t.outline).contains(u, v, false);
                    within.then(|| ((t.surf.eval(u, v) - p).norm(), t.colour))
                })
                .min_by(|a, z| a.0.total_cmp(&z.0))
                // (A face of the file the point is not on says nothing of it.)
                .filter(|near| near.0 <= 100.0 * tol::REL_POINT * size)
                .and_then(|near| near.1)
        })
        .collect()
}

/// A face of the colours' file ([`colours_from`]): its surface, its outline in (u, v), the
/// box it lies in and its colour.
struct Theirs<'a> {
    surf: &'a super::surface::Surface,
    outline: Vec<Vec<P2>>,
    lo: P3,
    hi: P3,
    colour: Option<super::step::Rgba>,
}

impl Env<'_> {
    /// The faces of the body at the motion's two ends on the body's own surfaces again, and
    /// those of one face that the conditioning cut apart joined where both are kept: a
    /// fillet is one face there, not the strips its knots cut it into. `raw` is the body as
    /// given, `from` each conditioned face's face of it and its piece between seams, `cells`
    /// each face of `solid`'s cell. Returns each face's face of `raw`; none where the cells
    /// are not known.
    fn ends_whole(
        &self,
        raw: &Body,
        from: &[(usize, usize)],
        own: &[contact::Own],
        cells: &[usize],
        solid: &mut Body,
    ) -> Vec<usize> {
        use super::unify::merge_faces;
        if cells.len() != solid.faces.len() {
            return Vec::new();
        }
        let made = |o: &contact::Own| match o {
            contact::Own::Edge(e) => self.edge_faces[*e][0],
            contact::Own::Face(f) | contact::Own::At(_, f) => *f,
            contact::Own::Chord { face, .. } | contact::Own::Solved { face, .. } => *face,
            contact::Own::Tilt(tilt) => tilt.face,
        };
        let of: Vec<usize> = cells.iter().map(|&c| from[made(&own[c])].0).collect();
        // Each face of the body at an end: (at the motion's end, its piece between seams).
        let ends: Vec<Option<(bool, usize)>> = cells
            .iter()
            .map(|&c| match &own[c] {
                contact::Own::At(t, f) => Some((*t > 0.5, from[*f].1)),
                _ => None,
            })
            .collect();
        let mut joined = solid.clone();
        for (i, &c) in cells.iter().enumerate() {
            let contact::Own::At(t, f) = &own[c] else {
                continue;
            };
            // (A face whose surface the conditioning left as it was has its curves on it.)
            if self.b.faces[*f].surf == raw.faces[from[*f].0].surf {
                continue;
            }
            let pl = self.motion.place(*t);
            let surf = raw.faces[from[*f].0]
                .surf
                .transformed(&super::math::Affine { m: pl.0, t: pl.1 });
            let curves: Vec<Vec<super::curve::Curve>> = joined.faces[i]
                .loops
                .iter()
                .map(|l| {
                    l.iter()
                        .map(|c| {
                            let e = &joined.edges[c.edge];
                            let mid = e.curve.point(0.5 * (e.t[0] + e.t[1]));
                            let (u, v) = surf.project(&mid, None);
                            super::pcurve::pcurve(
                                &surf,
                                &e.curve,
                                e.t[0],
                                e.t[1],
                                Some(P2::new(u, v)),
                            )
                        })
                        .collect()
                })
                .collect();
            // (On a surface closed on itself a curve along the seam may be fitted a period
            // away: the face then stays on its own stretch, and is not joined.)
            let end = |l: usize, k: usize, last: bool| {
                let c = &joined.faces[i].loops[l][k];
                let q = curves[l][k].point(joined.edges[c.edge].t[(c.fwd == last) as usize]);
                P2::new(q.x, q.y)
            };
            let round: [f64; 2] = match &surf {
                super::surface::Surface::Nurbs(n) => {
                    let (u, v) = n.range();
                    [u.1 - u.0, v.1 - v.0]
                }
                s => [s.u_periodic(), s.v_periodic()].map(|p| if p { TAU } else { f64::MAX }),
            };
            let closes = (0..curves.len()).all(|l| {
                (0..curves[l].len()).all(|k| {
                    let gap = end(l, k, true) - end(l, (k + 1) % curves[l].len(), false);
                    gap.x.abs() < 0.25 * round[0] && gap.y.abs() < 0.25 * round[1]
                })
            });
            if !closes {
                continue;
            }
            let face = &mut joined.faces[i];
            face.surf = surf;
            for (c, pc) in face
                .loops
                .iter_mut()
                .flatten()
                .zip(curves.into_iter().flatten())
            {
                c.pc = pc;
            }
        }
        let lists: Vec<Vec<(usize, usize)>> = of.iter().map(|&f| vec![(f, 0)]).collect();
        // (Not `unify_faces`: it joins coincident lines over all the body first.)
        let lists = merge_faces(&mut joined, lists, &|f, g| {
            ends[f].is_some() && ends[f] == ends[g]
        });
        // (Joined only where the body is as sound after: what closed still closes.)
        joined.shells.clear();
        joined.solids.clear();
        let closes = super::boolean::assemble_shells(&mut joined).is_ok();
        if (closes || solid.solids.is_empty()) && joined.check().len() <= solid.check().len() {
            if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
                eprintln!(
                    "  the body's faces at the motion's ends: {} faces for {}",
                    joined.faces.len(),
                    solid.faces.len()
                );
            }
            *solid = joined;
            return lists.iter().map(|l| l[0].0).collect();
        }
        of
    }
}

/// Every face on a sweep's sheet ([`Surface::Swept`]) given the sheet's B-spline over the
/// face's own extent, on the same parameters: what a file can keep.
/// How many of its sheet's fits a kept face's B-spline is fitted to.
const LOOSE: f64 = 4.0;
/// How many fits more it may move when refitted ([`super::nurbs::NurbsSurface::refitted`]).
/// With [`LOOSE`], half the trim's vertex tolerance of sixteen fits; the edges' tolerances
/// then cover what their curves miss the face by. (The side of the simple shapes: 19% less
/// STEP, its volume one ten millionth more.)
const THIN: f64 = 4.0;

/// A face's B-spline as it is kept: one, or the face cut along lines of its parameters into
/// tiles with one each, where those take fewer control points together. (A face with a narrow
/// bend aslant of its parameters takes a fine grid all over; its tiles only along the bend.)
#[derive(Clone)]
enum Laid {
    One(super::nurbs::NurbsSurface),
    Cut(super::heal_split::Dir, f64, Box<[Laid; 2]>),
}

/// No tile of a face takes more control points than this.
const TILE: usize = 400;
/// What a cut adds to a file, in control points: an edge, its two ends and a face.
const CUT: usize = 48;
/// A face on this many control points or fewer is not cut: there is little to gain.
const WHOLE: usize = 5 * CUT;

/// A face's outline in its surface's (u, v), each curve in as many pieces as keep them near
/// it, and how far it bulges past them.
fn outline(f: &super::topo::Face, edges: &[super::topo::Edge]) -> (Vec<Vec<P2>>, V2) {
    let ends = |c: &super::topo::Coedge| {
        let t = edges[c.edge].t;
        if c.fwd { (t[0], t[1]) } else { (t[1], t[0]) }
    };
    let at = |c: &super::topo::Coedge, t: f64| c.pc.point(t).xy();
    let (lo, hi) = f.loops.iter().flatten().fold(
        (
            P2::new(f64::INFINITY, f64::INFINITY),
            P2::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
        ),
        |(lo, hi), c| {
            let (a, z) = ends(c);
            (0..=8).fold((lo, hi), |(lo, hi), k| {
                let q = at(c, a + (z - a) * k as f64 / 8.0);
                (lo.inf(&q), hi.sup(&q))
            })
        },
    );
    // A thousandth of the face, and no curve in more than 8 · 2⁵ pieces.
    let near = (hi - lo) * tol::TANGENT;
    let mut bulge = V2::zeros();
    let mut loops = Vec::with_capacity(f.loops.len());
    for l in &f.loops {
        let mut line: Vec<P2> = Vec::new();
        for (i, c) in l.iter().enumerate() {
            let (a, z) = ends(c);
            let mut parts: Vec<(f64, f64, usize)> = (0..8)
                .rev()
                .map(|k| {
                    let s = |k: usize| a + (z - a) * k as f64 / 8.0;
                    (s(k), s(k + 1), 5)
                })
                .collect();
            while let Some((s, e, deep)) = parts.pop() {
                let (p, q) = (at(c, s), at(c, e));
                // (At its quarters too: a piece with a turn in it may pass its own middle.)
                let off = [0.25, 0.5, 0.75].iter().fold(V2::zeros(), |off, x| {
                    off.sup(&(at(c, s + (e - s) * x) - (p + (q - p) * *x)).abs())
                });
                if deep > 0 && (off.x > near.x || off.y > near.y) {
                    let m = 0.5 * (s + e);
                    parts.push((m, e, deep - 1));
                    parts.push((s, m, deep - 1));
                } else {
                    // (Twice what is seen at those.)
                    bulge = bulge.sup(&(off * 2.0));
                    line.push(p);
                }
            }
            // (And how far its end is from where the next begins.)
            let next = &l[(i + 1) % l.len()];
            bulge = bulge.sup(&(at(c, z) - at(next, ends(next).0)).abs());
        }
        loops.push(line);
    }
    (loops, bulge)
}

/// A face's B-spline `n` on few control points, within `tol` of itself: all of it, or over
/// the face alone, or that in tiles, whichever takes fewest.
fn laid(
    n: &super::nurbs::NurbsSurface,
    f: &super::topo::Face,
    edges: &[super::topo::Edge],
    tol: f64,
) -> Laid {
    let all = n.refitted(tol);
    let most = all.cps.len() * all.cps[0].len();
    let (loops, bulge) = outline(f, edges);
    tiles(n, &loops, bulge, tol, most, 0).map_or(Laid::One(all), |(_, laid)| laid)
}

/// A face of outline `loops` in the fewest control points found, under `most`, and their
/// number: whole, or halved and each half the same again.
fn tiles(
    n: &super::nurbs::NurbsSurface,
    loops: &[Vec<P2>],
    bulge: V2,
    tol: f64,
    most: usize,
    deep: u32,
) -> Option<(usize, Laid)> {
    use super::heal_split::Dir;
    /// How often a face is halved: where it bends most its tiles are this much shorter.
    const DEEP: u32 = 14;
    let whole = n.refitted_over(loops, bulge, tol, most.min(TILE));
    let mut found = whole.map(|one| (one.cps.len() * one.cps[0].len(), Laid::One(one)));
    let least = found.as_ref().map_or(most, |f| f.0);
    if least <= WHOLE || deep == DEEP {
        return found;
    }
    let (lo, hi) = loops.iter().flatten().fold(
        (
            P2::new(f64::INFINITY, f64::INFINITY),
            P2::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
        ),
        |(lo, hi), q| (lo.inf(q), hi.sup(q)),
    );
    // Halved the way its fit is the finer, or the surface itself where there is none, at the
    // middle one of the surface's knots, which are closest where it bends; at the middle
    // where it has none within.
    let within = |d: usize| -> Vec<f64> {
        let knots = if d == 0 { &n.ku } else { &n.kv };
        let mut k: Vec<f64> = knots
            .iter()
            .copied()
            .filter(|x| *x > lo[d] && *x < hi[d])
            .collect();
        k.dedup();
        k
    };
    let knots = [within(0), within(1)];
    let fine = match &found {
        Some((_, Laid::One(one))) => [one.cps.len(), one.cps[0].len()],
        _ => [knots[0].len(), knots[1].len()],
    };
    let part = |d: usize| {
        let k = if d == 0 { &n.ku } else { &n.kv };
        (hi[d] - lo[d]) / (k[k.len() - 1] - k[0])
    };
    let mut d = usize::from(fine[1] > fine[0] || (fine[1] == fine[0] && part(1) > part(0)));
    if knots[d].is_empty() && !knots[1 - d].is_empty() {
        d = 1 - d;
    }
    let at = match knots[d].len() {
        0 => 0.5 * (lo[d] + hi[d]),
        k => knots[d][k / 2],
    };
    let half = |low: bool| -> Vec<Vec<P2>> {
        let on = |p: &P2| if low { p[d] <= at } else { p[d] >= at };
        loops
            .iter()
            .map(|l| {
                let mut out = Vec::with_capacity(l.len() + 2);
                for (a, b) in l.iter().zip(l.iter().cycle().skip(1)) {
                    if on(a) {
                        out.push(*a);
                    }
                    if on(a) != on(b) {
                        let mut q = a + (b - a) * ((at - a[d]) / (b[d] - a[d]));
                        q[d] = at;
                        out.push(q);
                    }
                }
                out
            })
            .filter(|l| l.len() > 2)
            .collect()
    };
    // (Each half within what the whole takes, less the cut and the half before it.)
    let cut = (|| {
        let low = tiles(n, &half(true), bulge, tol, least - CUT, deep + 1)?;
        let left = least.checked_sub(CUT + low.0)?;
        let high = tiles(n, &half(false), bulge, tol, left, deep + 1)?;
        let dir = if d == 0 { Dir::U } else { Dir::V };
        let size = low.0 + high.0 + CUT;
        Some((size, Laid::Cut(dir, at, Box::new([low.1, high.1]))))
    })();
    if cut.as_ref().is_some_and(|c| c.0 < least) {
        found = cut;
    }
    found
}

/// Face `i` cut as `laid` says, its surface the B-spline `n` until then: each face it becomes
/// with its own, in `out`.
fn cut_up(
    solid: &mut Body,
    i: usize,
    n: &std::sync::Arc<super::nurbs::NurbsSurface>,
    laid: Laid,
    tol: f64,
    out: &mut Vec<(usize, super::nurbs::NurbsSurface)>,
) {
    use super::heal_split::{Dir, split_face_iso};
    let (dir, at, halves) = match laid {
        Laid::One(one) => return out.push((i, one)),
        Laid::Cut(dir, at, halves) => (dir, at, *halves),
    };
    solid.faces[i].surf = super::surface::Surface::Nurbs(n.clone());
    let faces = split_face_iso(solid, i, dir, &[at]).unwrap_or_else(|_| vec![i]);
    if faces.len() < 2 {
        // (The cut made no sound division: the face whole.)
        return out.push((i, n.refitted(tol)));
    }
    let d = usize::from(dir == Dir::V);
    let [low, high] = halves;
    let (mut lows, mut highs) = (Vec::new(), Vec::new());
    for f in faces {
        let (loops, _) = outline(&solid.faces[f], &solid.edges);
        let far = loops
            .iter()
            .flatten()
            .map(|q| q[d] - at)
            .max_by(|a, b| a.abs().total_cmp(&b.abs()));
        if far.is_some_and(|x| x < 0.0) {
            &mut lows
        } else {
            &mut highs
        }
        .push(f);
    }
    for (faces, laid) in [(lows, low), (highs, high)] {
        for f in faces {
            cut_up(solid, f, n, laid.clone(), tol, out);
        }
    }
}

fn splined(solid: &mut Body, on_fit: &[bool], made: &mut Vec<usize>) -> Result<(), String> {
    use super::surface::Surface;
    use rayon::prelude::*;
    let began = web_time::Instant::now();
    // What every contact of the set is fitted within.
    let fit = solid.faces.iter().find_map(|f| match &f.surf {
        Surface::Swept(s) => Some(s.fit()),
        _ => None,
    });
    // (A face to cut up comes with the B-spline it is cut on.)
    type Source = Option<(std::sync::Arc<super::nurbs::NurbsSurface>, f64)>;
    type Fit = (usize, Option<Surface>, Option<Laid>, Source);
    let over = |i: usize, n: std::sync::Arc<super::nurbs::NurbsSurface>, f, edges, tol| -> Fit {
        match laid(&n, f, edges, tol) {
            Laid::One(one) => (
                i,
                Some(Surface::Nurbs(std::sync::Arc::new(one))),
                None,
                None,
            ),
            cut => (i, None, Some(cut), Some((n, tol))),
        }
    };
    let found: Vec<Fit> = solid
        .faces
        .par_iter()
        .enumerate()
        .filter_map(|(i, f)| {
            // (A contact kept as a B-spline is within a fit of it already: moved by what a
            // sheet's may be off in all, less that one.)
            if let (Surface::Nurbs(n), true, Some(fit)) = (&f.surf, on_fit[i], fit) {
                let tol = (LOOSE + THIN - 1.0) * fit;
                return Some(over(i, n.clone(), f, &solid.edges, tol));
            }
            let Surface::Swept(sheet) = &f.surf else {
                return None;
            };
            let mut uvs = f.loops.iter().flatten().flat_map(|c| {
                let e = &solid.edges[c.edge];
                (0..=16).map(move |k| c.pc.point(e.t[0] + (e.t[1] - e.t[0]) * k as f64 / 16.0))
            });
            let first = uvs.next()?;
            let (lo, hi) = uvs.fold((first, first), |(lo, hi), q| (lo.inf(&q), hi.sup(&q)));
            // (Past the face by a fiftieth of its extent, within the sheet's own box: a
            // curve in (u, v) bulges between the points it is looked at.)
            let ((u0, u1), (v0, v1)) = (sheet.u_range(), sheet.param_box().1);
            let pad = (hi - lo) * 0.02;
            let u = ((lo.x - pad.x).max(u0), (hi.x + pad.x).min(u1));
            let v = ((lo.y - pad.y).max(v0), (hi.y + pad.y).min(v1));
            // (Where that fits none, the B-spline the contact was first given: within the
            // fit of it all over its cell, so over the face. The sheet's own points may be
            // another contact's there: the boat has two that jump half a metre.)
            // (At [`LOOSE`] fits, then thinned by [`THIN`] more: the fit adds sites by whole
            // rows and columns where any point of them misses, more than most of the face
            // needs.)
            match sheet.fitted(u, v, LOOSE * sheet.fit()) {
                Some(n) => {
                    let n = std::sync::Arc::new(n);
                    Some(over(i, n, f, &solid.edges, THIN * sheet.fit()))
                }
                None => Some((i, sheet.first_spline().cloned(), None, None)),
            }
        })
        .collect();
    let told = began.elapsed().as_secs_f64();
    let mut fits: Vec<(usize, Option<Surface>)> = Vec::with_capacity(found.len());
    for (i, one, cut, source) in found {
        let (Some(cut), Some((n, tol))) = (cut, source) else {
            fits.push((i, one));
            continue;
        };
        let mut tiles = Vec::new();
        cut_up(solid, i, &n, cut, tol, &mut tiles);
        // (A tile is of the body's face its whole was.)
        if let Some(&of) = made.get(i) {
            made.resize(solid.faces.len(), of);
        }
        let tile = |(i, n)| (i, Some(Surface::Nurbs(std::sync::Arc::new(n))));
        fits.extend(tiles.into_iter().map(tile));
    }
    let cut = began.elapsed().as_secs_f64();
    let n = fits.len();
    // Control points to the decimal step under a sixty-fourth of the fit: a surface or a curve
    // moves no farther than they do (`net_move_le`), and a file has no digits to keep past it.
    let steps = fit.map(|f| 10f64.powi(-(f / 64.0).log10().floor() as i32));
    let short = |h: &mut super::nurbs::H| {
        if let (Some(k), true) = (steps, h.w == 1.0) {
            h.iter_mut().take(3).for_each(|x| *x = (*x * k).round() / k);
        }
    };
    if let (Some(k), Some(fit)) = (steps, fit) {
        let mut on_sheets = vec![false; solid.edges.len()];
        for (i, _) in &fits {
            for c in solid.faces[*i].loops.iter().flatten() {
                on_sheets[c.edge] = true;
            }
        }
        // Their edges too, on as few points as [`THIN`] fits allow, and then in few digits:
        // rounded first, no shorter curve would follow the rounding.
        solid
            .edges
            .par_iter_mut()
            .zip(on_sheets)
            .filter(|(e, on)| *on && !e.degenerate)
            .for_each(|(e, _)| {
                let super::curve::Curve::Nurbs(c) = &mut e.curve else {
                    return;
                };
                if c.is_rational() {
                    return;
                }
                let (mut thin, moved) = c
                    .refitted(THIN * fit)
                    .unwrap_or_else(|| ((**c).clone(), 0.0));
                // (The ends are the vertices' own points.)
                let last = thin.cps.len() - 1;
                thin.cps[1..last].iter_mut().for_each(short);
                *c = std::sync::Arc::new(thin);
                // (A coordinate is rounded by half a step at most.)
                e.tol += moved + 1.0 / k;
            });
    }
    let joined = began.elapsed().as_secs_f64();
    let mut on = vec![false; solid.faces.len()];
    for (i, fit) in fits {
        solid.faces[i].surf = fit.ok_or_else(|| format!("face {i}'s sheet has no B-spline"))?;
        if let Surface::Nurbs(n) = &mut solid.faces[i].surf {
            let n = std::sync::Arc::make_mut(n);
            n.cps.iter_mut().flatten().for_each(short);
        }
        on[i] = true;
    }
    // An edge's tolerance covers its faces' curves along it, on the B-spline too; and its
    // ends' tolerances what the curves miss them by: the face's, and the edge's own, which
    // along a cut is the face's and not the corner's.
    let strays: Vec<(usize, f64, [f64; 2])> = solid
        .faces
        .par_iter()
        .zip(&on)
        .filter(|(_, on)| **on)
        .flat_map_iter(|(f, _)| f.loops.iter().flatten().map(move |c| (f, c)))
        .filter(|(_, c)| !solid.edges[c.edge].degenerate)
        .map(|(f, c)| {
            let (e, surf) = (&solid.edges[c.edge], &f.surf);
            // (How far a B-spline is off what it was fitted to rises and falls in each of
            // its spans: looked at in each, not only about the worst of a few points.)
            let spans = match surf {
                Surface::Nurbs(n) => n.ku.len() + n.kv.len(),
                _ => 0,
            };
            let stray = (0..=2 * spans)
                .map(|k| {
                    let t = e.t[0] + (e.t[1] - e.t[0]) * k as f64 / (2 * spans).max(1) as f64;
                    let q = c.pc.point(t);
                    (surf.eval(q.x, q.y) - e.curve.point(t)).norm()
                })
                .fold(super::topo::pcurve_gap_sampled(e, &c.pc, surf), f64::max)
                .max(super::topo::pcurve_gap(e, &c.pc, surf));
            let ends = super::topo::pcurve_ends(e, &c.pc, surf);
            let off = [0, 1].map(|k| {
                let v = solid.verts[e.v[k]].p;
                (ends[k] - v).norm().max((e.point(e.t[k]) - v).norm())
            });
            (c.edge, stray, off)
        })
        .collect();
    for (e, stray, off) in strays {
        let e = &mut solid.edges[e];
        e.tol = e.tol.max(stray);
        for (v, off) in e.v.into_iter().zip(off) {
            let v = &mut solid.verts[v];
            v.tol = v.tol.max(off);
        }
    }
    if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
        eprintln!(
            "  the solid's {n} faces on sheets fitted in {:.1} s ({told:.1} s to fit, cut up by {cut:.1} s, edges by {joined:.1} s)",
            began.elapsed().as_secs_f64()
        );
    }
    Ok(())
}

impl Env<'_> {
    /// Whether `solid` is the sweep as far as is checked: a valid solid no smaller than the
    /// body, with no face under the sweep (of the points just out of a face's own, the body
    /// covers no more than half at any instant).
    fn is_sweep(&self, solid: &Body) -> Result<(), String> {
        use rayon::prelude::*;
        let problems = solid.check();
        if let Some(problem) = problems.first() {
            if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
                eprintln!("  the solid has {} problems:", problems.len());
                for p in problems.iter().take(40) {
                    eprintln!("    {p}");
                }
                // (Every face a problem names, and those of every edge one names: its loops'
                // edges, each with the face across it.)
                let mut uses: std::collections::HashMap<usize, Vec<usize>> = Default::default();
                for (i, f) in solid.faces.iter().enumerate() {
                    for c in f.loops.iter().flatten() {
                        uses.entry(c.edge).or_default().push(i);
                    }
                }
                let number = |p: &str, of: &str| {
                    p.strip_prefix(of)
                        .and_then(|r| r.split(|c: char| !c.is_ascii_digit()).next())
                        .and_then(|n| n.parse::<usize>().ok())
                };
                let mut named: Vec<usize> = Vec::new();
                for p in problems.iter().take(40) {
                    named.extend(number(p, "face "));
                    if let Some(e) = number(p, "edge ") {
                        eprintln!(
                            "      edge {e}: of faces {:?}, from {:.6?} to {:.6?}, its vertices at {:.6?} {:.6?} of tolerance {:.2e} {:.2e}, its own {:.2e}",
                            uses.get(&e),
                            solid.edges[e].curve.point(solid.edges[e].t[0]),
                            solid.edges[e].curve.point(solid.edges[e].t[1]),
                            solid.verts[solid.edges[e].v[0]].p,
                            solid.verts[solid.edges[e].v[1]].p,
                            solid.verts[solid.edges[e].v[0]].tol,
                            solid.verts[solid.edges[e].v[1]].tol,
                            solid.edges[e].tol
                        );
                    }
                }
                named.sort_unstable();
                named.dedup();
                for i in named.into_iter().filter(|&i| i < solid.faces.len()) {
                    eprintln!(
                        "      face {i}: {:?}, sense {}, over {:?}",
                        solid.faces[i].surf.kind(),
                        solid.faces[i].sense,
                        solid.faces[i].surf.param_box()
                    );
                    for e in solid.check_face_domain(i) {
                        eprintln!("      {e}");
                    }
                    for (li, l) in solid.faces[i].loops.iter().enumerate() {
                        for (k, c) in l.iter().enumerate() {
                            let e = &solid.edges[c.edge];
                            let (a, z) = if c.fwd {
                                (e.t[0], e.t[1])
                            } else {
                                (e.t[1], e.t[0])
                            };
                            let (qa, qm, qz) =
                                (c.pc.point(a), c.pc.point(0.5 * (a + z)), c.pc.point(z));
                            eprintln!(
                                "      face {i} loop {li} {k}: edge {} with {:?} from ({:.6}, {:.6}) by ({:.6}, {:.6}) to ({:.6}, {:.6}), {:.4?} to {:.4?}, tolerance {:.2e}",
                                c.edge,
                                uses[&c.edge]
                                    .iter()
                                    .filter(|g| **g != i)
                                    .collect::<Vec<_>>(),
                                qa.x,
                                qa.y,
                                qm.x,
                                qm.y,
                                qz.x,
                                qz.y,
                                e.curve.point(a),
                                e.curve.point(z),
                                e.tol
                            );
                            if !matches!(c.pc, super::curve::Curve::Line { .. }) {
                                let at: Vec<String> = (0..=16)
                                    .map(|k| c.pc.point(a + (z - a) * k as f64 / 16.0))
                                    .map(|q| format!("({:.7}, {:.7})", q.x, q.y))
                                    .collect();
                                eprintln!("        its curve there: {}", at.join(" "));
                            }
                        }
                    }
                }
            }
            return Err(format!("its faces make no valid solid: {problem}"));
        }
        let (volume, least) = (
            super::mass::body_volume(solid),
            super::mass::body_volume(self.b),
        );
        if !(volume >= least * (1.0 - tol::REL_POINT)) {
            return Err(format!("its volume {volume} is under the body's {least}"));
        }
        // (A curve that leaves its face between two of its points makes any volume.)
        let mut reach = Bbox::empty();
        let home = self.b.bbox();
        for place in &self.places {
            for k in 0..8 {
                let pick = |i: usize, lo: f64, hi: f64| if k >> i & 1 == 0 { lo } else { hi };
                let corner = P3::new(
                    pick(0, home.min.x, home.max.x),
                    pick(1, home.min.y, home.max.y),
                    pick(2, home.min.z, home.max.z),
                );
                reach.add(&P3::from(place.0 * corner.coords + place.1));
            }
        }
        let most = (reach.max - reach.min).iter().product::<f64>();
        if !(volume <= most) && crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
            let terms = super::mass::faces_volume_terms(solid, &reach.center().coords);
            let mut by: Vec<usize> = (0..terms.len()).collect();
            by.sort_by(|a, b| terms[*b].abs().total_cmp(&terms[*a].abs()));
            for &i in by.iter().take(6) {
                let f = &solid.faces[i];
                let bb = solid.face_bbox(i);
                eprintln!(
                    "    face {i} adds {:.4e} to the volume: {} loops of {:?} coedges, box {:.3?} to {:.3?}",
                    terms[i],
                    f.loops.len(),
                    f.loops.iter().map(|l| l.len()).collect::<Vec<_>>(),
                    bb.min,
                    bb.max
                );
            }
        }
        if !(volume <= most) {
            return Err(format!("its volume {volume} is over its box's {most}"));
        }
        let off = 4.0 * tol::REL_CONFUSION * self.size;
        let debug = crate::native::env_flag!("CADRS_SWEEP_DEBUG");
        let under: Vec<usize> = solid
            .faces
            .par_iter()
            .enumerate()
            .filter_map(|(fi, f)| {
                let polys = super::classify::face_polygons_coarse(solid, f, 100.0);
                let points = super::boolean::interior_points_of_polys(&polys);
                let out_of = |q: &P2| {
                    let n = f.surf.normal(q.x, q.y);
                    f.surf.eval(q.x, q.y) + if f.sense { n } else { -n } * off
                };
                let covered = points
                    .iter()
                    .take(5)
                    .filter(|q| self.buried(&out_of(q)))
                    .count();
                // (A part of a face under the sweep, a lens two sheets close between two of
                // their crossings, is held deeper than the mesh's error at any point of it.)
                let deep = off + 4.0 * self.defl + self.slack;
                let held = points
                    .iter()
                    .take(16)
                    .find(|q| self.deep_at(&out_of(q), deep, None).is_some());
                if let Some(q) = held.filter(|_| debug) {
                    eprintln!(
                        "  the sweep's face {fi}: a point just out of it at {:.4?} is held deeper than {deep:.2e}",
                        out_of(q)
                    );
                }
                let is = 2 * covered > points.len().min(5) || held.is_some();
                if is && debug {
                    let w = out_of(&points[0]);
                    let reach = 4.0 * self.defl;
                    eprintln!(
                        "  the sweep's face {fi}: {covered} of {} points just out of it are covered; the first, {:.6} {:.6} {:.6}, dips by the mesh, at, by the faces: {:?}",
                        points.len().min(5),
                        w.x,
                        w.y,
                        w.z,
                        self.dips_in(&w, reach, &self.scan(&w, reach, None))
                            .iter()
                            .map(|d| {
                                format!("{:.2e} {:.5} {:.2e}", d.0, d.1, self.outside(d.1, &w))
                            })
                            .collect::<Vec<_>>()
                    );
                }
                is.then_some(fi)
            })
            .collect();
        match under.first() {
            Some(fi) => Err(format!(
                "its face {fi} lies under the sweep ({} do)",
                under.len()
            )),
            None => Ok(()),
        }
    }
}

/// The swept solid of `b` by `steps` from its makers' regions (the module's docs), the sides
/// between sheets halved down to `fine` of the meshed sweep's step; an error says what
/// could not be made.
pub(crate) fn swept_body(b: &Body, steps: &[crate::RigidStep], fine: f64) -> Result<Body, String> {
    use super::curve::Curve;
    use super::nurbs::NurbsCurve;
    use super::surface::Surface;
    use super::topo::{Coedge, Face};
    use rayon::prelude::*;
    use std::sync::Arc;
    let b = &tight(b);
    let motion = Motion::Steps(steps);
    let (cut, _) = conditioned(b);
    let b = &cut;
    let env = Env::new(b, &motion).ok_or("the body's mesh doesn't close")?;
    let place = |t: f64| super::sweep_solid::rigid_at(steps, t);
    if let Ok(v) = std::env::var("CADRS_SWEEP_PROBE") {
        let q: Vec<f64> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        let (w, t) = (P3::new(q[0], q[1], q[2]), q[3]);
        let p = Env::seat(&env.motion.place(t), &w);
        let near = env.md.nearest(&p);
        eprintln!(
            "probe: seated {:?}, mesh {near:?}, outside {}",
            p.coords.as_slice(),
            env.outside(t, &w)
        );
        let face = near.1 as usize;
        let mut faces = vec![face];
        for c in b.faces[face].loops.iter().flatten() {
            let e = &b.edges[c.edge];
            let s = e.curve.closest(&p, e.t[0], e.t[1]);
            let apart = (e.curve.point(s) - p).norm();
            if apart < 1.0 {
                eprintln!(
                    "  edge {} at {s:.4} is {apart:.4} away, faces {:?}, tol {:.2e}",
                    c.edge, &env.edge_faces[c.edge], e.tol
                );
                faces.extend(env.edge_faces[c.edge].iter().copied());
            }
        }
        faces.sort_unstable();
        faces.dedup();
        for f in faces {
            let surf = &b.faces[f].surf;
            let (u, v) = surf.project(&p, None);
            let (at, su, sv) = surf.d1(u, v);
            let within = env.within_face(f, u, v);
            eprintln!(
                "  face {f} ({}, sense {}): foot ({u:.4}, {v:.4}) {:?} within {within}, normal {:?}, out {:?}, signed {:.5}, box {:?}",
                format!("{surf:?}").chars().take(14).collect::<String>(),
                b.faces[f].sense,
                at.coords.as_slice(),
                su.cross(&sv).normalize().as_slice(),
                env.out(f, P2::new(u, v)).as_slice(),
                (p - at).dot(&env.out(f, P2::new(u, v))),
                surf.param_box(),
            );
        }
        return Err("probed".into());
    }
    if crate::native::env_flag!("CADRS_SWEEP_CONTACT") {
        // (Cut beside its crossings, as [`swept_exact_`] has it.)
        let all: Vec<usize> = (0..env.b.faces.len()).collect();
        let from: Vec<(usize, usize)> = all.iter().map(|&f| (f, f)).collect();
        let crossed = env.cut_beside_crossings(&all, &from);
        let env_cut = match &crossed {
            Some((cut, _)) => Env::new(cut, &env.motion),
            None => None,
        };
        let env = env_cut.as_ref().unwrap_or(&env);
        match std::env::var("CADRS_SWEEP_CONTACT").as_deref() {
            Ok("body") => return env.contact_body().map(|c| c.0),
            Ok("trim" | "pieces") => return env.trimmed(&env.contact_body()?.0),
            Ok("cut" | "cutpieces") => {
                let (shell, own) = env.contact_body()?;
                return env.cut_by_crossings(&shell, &own, false).map(|c| c.0);
            }
            _ => {}
        }
        env.report_contact();
        return Err("the contact set reported".into());
    }
    let clock = web_time::Instant::now();
    let lap = |what: &str| {
        if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
            eprintln!(
                "  {what} by {:.1} s; dips, samples, minima, outside, buried; us in scan, dips, buried, candidates {:?}",
                clock.elapsed().as_secs_f64(),
                COUNT
                    .iter()
                    .map(|c| c.load(std::sync::atomic::Ordering::Relaxed))
                    .collect::<Vec<_>>()
            );
        }
    };
    let (pts, tris, h) =
        super::sweep_solid::meshed_triangles(b, &place).ok_or("the body's mesh doesn't close")?;
    lap("meshed");
    // `CADRS_SWEEP_NET=<file>` keeps the net as each round starts and starts from the file
    // where there is one: the last stages again without the rounds before them.
    let keep = std::env::var("CADRS_SWEEP_NET").ok();
    let kept = keep.as_deref().and_then(Net::load);
    let resumed = kept.is_some();
    let (mut net, mut step, mut round, mut before) = match kept {
        Some(k) => k,
        None => {
            let mut net = Net::new(&env, pts, tris, h);
            lap("makers");
            net.adopt(&env, 2.0 * h);
            lap("adopted");
            net.refine(&env, fine * h, 14);
            lap("refined");
            for _ in 0..3 {
                if net.absorb(&env, 4, 0.5 * fine * h) == 0 {
                    break;
                }
            }
            (net, fine * h, 0, usize::MAX)
        }
    };
    let reach = 4.0 * fine * h + h;
    let (of, n, junctions, chains, corners, met) = {
        loop {
            if let (Some(file), false) = (keep.as_deref(), resumed) {
                net.save(file, step, round, before);
            }
            let joined = net.joined(&env);
            let (of, n) = net.regions_of(&joined);
            if of.iter().any(|r| r.is_none()) {
                return Err("a corner of the boundary has no maker".into());
            }
            let cut = |a: u32, z: u32| !joined.contains(&(a.min(z), a.max(z)));
            lap("regions");
            let (junctions, chains) = net.chains(&of, &cut);
            lap("chains");
            // (A curve between two passes of one region that ends: a strip under the sides'
            // length too.)
            let tip = |ti: usize| {
                let t = net.tris[ti];
                (0..3).filter(|&k| cut(t[k], t[(k + 1) % 3])).count() == 1
            };
            let found: Vec<(At, bool)> = junctions
                .par_iter()
                .map(|&ti| {
                    let (at, on) = junction(&env, &net, ti, reach);
                    (at, on)
                })
                .collect();
            if crate::native::env_flag!("CADRS_SWEEP_TRACE") {
                for &ti in junctions.iter().filter(|&&ti| tip(ti)).take(8) {
                    let t = net.tris[ti];
                    for k in 0..3 {
                        let (a, z) = (t[k], t[(k + 1) % 3]);
                        if cut(a, z)
                            && let (Some(ma), Some(mz)) =
                                (net.makers[a as usize], net.makers[z as usize])
                        {
                            let (pa, pz) = (net.pts[a as usize], net.pts[z as usize]);
                            eprintln!(
                                "    end in {:?}: {ma:?} | {mz:?}, {:.4} apart; each on the other's pass: {:?} {:?}; buried {:?} {:?}; normals {:.4}",
                                of[a as usize],
                                (pa - pz).norm(),
                                env.foot(&mz, &pa).map(|f| (f.1 - pa).norm()),
                                env.foot(&ma, &pz).map(|f| (f.1 - pz).norm()),
                                env.foot(&mz, &pa).map(|f| env.buried(&f.1)),
                                env.foot(&ma, &pz).map(|f| env.buried(&f.1)),
                                env.normal(&ma).dot(&env.normal(&mz)),
                            );
                        }
                    }
                }
            }
            // A junction not on its three sheets is a feature under the sides' length: the
            // sides about it halved further.
            let off: Vec<P3> = found.iter().filter(|f| !f.1).map(|f| f.0.0).collect();
            if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
                lap("junctions");
                eprintln!(
                    "  round {round}: {} regions, {} junctions, {} not on their sheets, {} of them curves' ends",
                    n,
                    found.len(),
                    off.len(),
                    junctions.iter().filter(|&&ti| tip(ti)).count()
                );
            }
            if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
                let mut sizes = vec![0usize; n];
                let mut kinds: Vec<u8> = vec![0; n];
                for (i, r) in of.iter().enumerate() {
                    if let (Some(r), Some(m)) = (r, net.makers[i]) {
                        sizes[*r as usize] += 1;
                        kinds[*r as usize] = match m {
                            Maker::Start { .. } => 0,
                            Maker::End { .. } => 1,
                            Maker::Face { .. } => 2,
                            Maker::Edge { .. } => 3,
                        };
                    }
                }
                for (k, name) in ["start", "end", "face", "edge"].iter().enumerate() {
                    let of_kind: Vec<usize> = (0..n)
                        .filter(|&r| kinds[r] == k as u8)
                        .map(|r| sizes[r])
                        .collect();
                    let under = |m: usize| of_kind.iter().filter(|&&c| c <= m).count();
                    eprintln!(
                        "    {name}: {} regions, of 1 corner {}, to 3 {}, to 10 {}, to 100 {}, corners {}",
                        of_kind.len(),
                        under(1),
                        under(3),
                        under(10),
                        under(100),
                        of_kind.iter().sum::<usize>()
                    );
                }
                let mut ids: std::collections::HashMap<(u8, usize), usize> = Default::default();
                for m in net.makers.iter().flatten() {
                    let key = match *m {
                        Maker::Start { face, .. } => (0, face),
                        Maker::End { face, .. } => (1, face),
                        Maker::Face { face, .. } => (2, face),
                        Maker::Edge { edge, .. } => (3, edge),
                    };
                    *ids.entry(key).or_default() += 1;
                }
                eprintln!(
                    "    {} corners, {} triangles, side {:.3}; makers of {} faces, {} edges; the body has {} faces, {} edges",
                    net.pts.len(),
                    net.tris.len(),
                    reach,
                    ids.keys().filter(|k| k.0 == 2).count(),
                    ids.keys().filter(|k| k.0 == 3).count(),
                    b.faces.len(),
                    b.edges.len()
                );
                let brief = |m: &Maker| match *m {
                    Maker::Start { face, .. } => format!("S{face}"),
                    Maker::End { face, .. } => format!("E{face}"),
                    Maker::Face { face, t, .. } => format!("F{face}@{t:.4}"),
                    Maker::Edge { edge, s, t } => format!("e{edge}:{s:.3}@{t:.4}"),
                };
                let mut kinds: std::collections::BTreeMap<String, usize> = Default::default();
                for (k, (&ti, f)) in junctions.iter().zip(&found).filter(|p| !p.1.1).enumerate() {
                    let t = net.tris[ti];
                    let ms: Vec<Maker> = t.iter().filter_map(|&i| net.makers[i as usize]).collect();
                    let mut kind: Vec<char> = ms
                        .iter()
                        .map(|m| brief(m).chars().next().unwrap_or('?'))
                        .collect();
                    kind.sort_unstable();
                    *kinds.entry(kind.into_iter().collect()).or_default() += 1;
                    if k < 14 {
                        let side = (0..3)
                            .map(|k| {
                                (net.pts[t[k] as usize] - net.pts[t[(k + 1) % 3] as usize]).norm()
                            })
                            .fold(0.0, f64::max);
                        let off: Vec<String> = ms
                            .iter()
                            .map(|m| {
                                env.foot(m, &f.0.0).map_or("none".into(), |g| {
                                    format!("{:.1e}", (g.1 - f.0.0).norm())
                                })
                            })
                            .collect();
                        eprintln!(
                            "    off: {:?}, side {side:.3}, moved {:.3}, from its sheets {off:?}",
                            ms.iter().map(brief).collect::<Vec<_>>(),
                            (f.0.0
                                - (net.pts[t[0] as usize].coords
                                    + net.pts[t[1] as usize].coords
                                    + net.pts[t[2] as usize].coords)
                                    .scale(1.0 / 3.0))
                            .coords
                            .norm()
                        );
                    }
                }
                eprintln!("    off junctions by their makers' kinds: {kinds:?}");
                if crate::native::env_flag!("CADRS_SWEEP_STOP") {
                    return Err("stopped after a round".into());
                }
            }
            // (A count that no longer falls: sheets that glance, as near as they get there.)
            if off.is_empty() || round == 6 || (round >= 2 && off.len() >= before) {
                let met: Vec<bool> = found.iter().map(|f| f.1).collect();
                let corners: Vec<At> = found.into_iter().map(|f| f.0).collect();
                break (of, n, junctions, chains, corners, met);
            }
            before = off.len();
            round += 1;
            if round <= 4 {
                step *= 0.5;
            }
            net.refine_near(&env, step, 3, &off, 4.0 * step);
            lap("refined about the junctions");
            net.absorb(&env, 4, 0.5 * step);
            lap("absorbed");
        }
    };
    let maker = |i: u32| net.makers[i as usize];
    // A chain from one curve's end to another is a piece of a curve the mesh lost the rest
    // of (the solid between the two passes thinner than its sides): the curve is the chain
    // that reaches its end from a junction, filled in from there.
    let ends_only: Vec<bool> = {
        let tip = |j: usize| {
            let t = net.tris[junctions[j]];
            (0..3)
                .filter(|&k| match (maker(t[k]), maker(t[(k + 1) % 3])) {
                    (Some(p), Some(q)) => !env.one_sheet(&p, &q),
                    _ => true,
                })
                .count()
                == 1
        };
        chains
            .iter()
            .map(|c| c.ends.is_some_and(|e| tip(e[0]) && tip(e[1])))
            .collect()
    };
    // A point of a curve with its makers: a junction's by corner, a chain's by hand (0, 1).
    type At = (P3, Vec<(u32, Maker)>);
    // A maker found at x that is the pass of its sheet `reference` is on (a sheet passes a
    // point as often as it crosses itself): itself, or the one sought from `reference`.
    let same_pass = |reference: &Maker, got: Maker, x: &P3, within: f64| -> Option<Maker> {
        if env.one_sheet(reference, &got) {
            return Some(got);
        }
        env.foot(reference, x)
            .filter(|f| (f.1 - x).norm() <= within && env.one_sheet(reference, &f.0))
            .map(|f| f.0)
    };
    let tiny = tol::REL_POINT * env.size;
    // Junctions within a tenth of a side of one another are one vertex: the first of them.
    let mut same: Vec<usize> = Vec::with_capacity(corners.len());
    for j in 0..corners.len() {
        let near = |k: usize| (corners[k].0 - corners[j].0).norm() <= 0.1 * fine * h;
        let first = (0..j)
            .find(|&k| near(k) || near(same[k]))
            .map_or(j, |k| same[k]);
        same.push(first);
    }
    // A chain's end: its junction's vertex, with the makers of its end side's two corners
    // there.
    let at_end = |j: usize, side: (u32, u32)| -> At {
        let c = &corners[j];
        let x = corners[same[j]].0;
        let pick = |i: u32| {
            let m = c.1.iter().find(|q| q.0 == i).map(|q| q.1).or(maker(i))?;
            if same[j] == j {
                return Some(m);
            }
            // (A foot off the vertex, or past the motion's ends, is of the sheet run on.)
            let near = |f: &(Maker, P3)| {
                (f.1 - x).norm() <= tiny
                    && match f.0 {
                        Maker::Face { t, .. } | Maker::Edge { t, .. } => {
                            (-0.001..=1.001).contains(&t)
                        }
                        _ => true,
                    }
            };
            Some(env.foot(&m, &x).filter(near).map_or(m, |f| f.0))
        };
        (
            x,
            [(0, pick(side.0)), (1, pick(side.1))]
                .into_iter()
                .filter_map(|(k, m)| Some((k, m?)))
                .collect(),
        )
    };
    // The two sheets' point nearest `mid`, each on the pass `ma`, `mz` is on: where they
    // join tangent (`tangent`), or where they cross.
    let meet = |tangent: bool, ma: &Maker, mz: &Maker, mid: &P3, dir: Option<V3>, reach: f64| {
        let near = |r: &(Maker, Maker, P3)| (r.2 - mid).norm() <= reach;
        let passes = |(fa, fz, x): (Maker, Maker, P3)| {
            Some((
                same_pass(ma, fa, &x, tiny)?,
                same_pass(mz, fz, &x, tiny)?,
                x,
            ))
        };
        if tangent {
            dir.and_then(|dir| env.border(ma, mz, mid, &dir))
                .filter(near)
                .and_then(passes)
        } else {
            // (Sheets run on past the motion's ends cross where there is no boundary.)
            let within = |m: &Maker| match *m {
                Maker::Face { t, .. } | Maker::Edge { t, .. } => (-0.001..=1.001).contains(&t),
                _ => true,
            };
            env.crossing(ma, mz, mid)
                .filter(near)
                .and_then(passes)
                .filter(|r| within(&r.0) && within(&r.1))
        }
    };
    // Each chain's points: on both its sheets at each side, between its junctions' points,
    // and whether its sheets join tangent along it.
    let (mut chain_points, tangents): (Vec<Vec<At>>, Vec<bool>) = chains
        .par_iter()
        .map(|c| {
            let mut out: Vec<At> = Vec::with_capacity(c.sides.len() + 2);
            if let Some([j, _]) = c.ends {
                out.push(at_end(j, c.sides[0]));
            }
            type Met = (Maker, Maker, P3);
            type Found = (P3, Option<Met>, Option<Met>);
            let mut both: Vec<Found> = Vec::with_capacity(c.sides.len());
            for &(a, z) in &c.sides {
                let (Some(ma), Some(mz)) = (maker(a), maker(z)) else {
                    continue;
                };
                let (pa, pz) = (net.pts[a as usize], net.pts[z as usize]);
                let mid = nalgebra::center(&pa, &pz);
                let dir = env.normal(&ma).cross(&(pz - pa)).try_normalize(tol::TINY);
                let reach = 2.0 * (pz - pa).norm();
                both.push((
                    mid,
                    meet(true, &ma, &mz, &mid, dir, reach),
                    meet(false, &ma, &mz, &mid, dir, reach),
                ));
            }
            // Two sheets that join tangent along one curve may cross along another near it (a
            // contact's sheet and its face at an end; an edge's sweep and the edge's face):
            // the chain is the one its sides' middles lie nearer, taken at every side (a
            // side with no such point is passed over).
            let score = |pick: &dyn Fn(&Found) -> Option<&Met>| {
                let (mut n, mut sum) = (0usize, 0.0);
                for f in &both {
                    if let Some(r) = pick(f) {
                        n += 1;
                        sum += (r.2 - f.0).norm();
                    }
                }
                (n, if n > 0 { sum / n as f64 } else { f64::INFINITY })
            };
            let (by_border, by_crossing) = (score(&|f| f.1.as_ref()), score(&|f| f.2.as_ref()));
            let tangent = if by_border.0 * 2 < by_crossing.0 {
                false
            } else if by_crossing.0 * 2 < by_border.0 {
                true
            } else {
                by_border.1 <= by_crossing.1
            };
            for f in both {
                if let Some((fa, fz, x)) = if tangent { f.1 } else { f.2 } {
                    out.push((x, vec![(0, fa), (1, fz)]));
                }
            }
            match c.ends {
                Some([_, j]) => out.push(at_end(j, c.sides[c.sides.len() - 1])),
                None => {
                    if let Some(first) = out.first().cloned() {
                        out.push(first);
                    }
                }
            }
            // An end's makers, each the pass its neighbour along the curve is on.
            let n = out.len();
            if c.ends.is_some() && n > 2 {
                for (end, by) in [(0, 1), (n - 1, n - 2)] {
                    let by = out[by].1.clone();
                    let x = out[end].0;
                    for m in out[end].1.iter_mut() {
                        if let Some(q) = by.iter().find(|q| q.0 == m.0) {
                            let within = (env.point(&m.1) - x).norm().max(tiny);
                            if let Some(f) = same_pass(&q.1, m.1, &x, 2.0 * within) {
                                m.1 = f;
                            }
                        }
                    }
                }
            }
            // A point the curve would turn back at is not between its ends (two sheets cross
            // on past the junction their curve ends at): dropped.
            for _ in 0..out.len() {
                let Some(k) = (1..out.len().saturating_sub(1))
                    .find(|&k| (out[k].0 - out[k - 1].0).dot(&(out[k + 1].0 - out[k].0)) < 0.0)
                else {
                    break;
                };
                // (Of the two at the turn, the one farther from the chord of the others.)
                let far =
                    |k: usize| (out[k].0 - out[k - 1].0).norm() + (out[k + 1].0 - out[k].0).norm();
                let drop = if k + 2 < out.len() && far(k + 1) > far(k) {
                    k + 1
                } else {
                    k
                };
                out.remove(drop);
            }
            // A stretch with no points halved, each new point sought from its start's makers.
            for _ in 0..6 {
                let mut filled: Vec<At> = Vec::with_capacity(out.len());
                let mut added = false;
                for k in 0..out.len() {
                    filled.push(out[k].clone());
                    let Some(next) = out.get(k + 1) else {
                        continue;
                    };
                    let gap = (next.0 - out[k].0).norm();
                    if gap <= 2.0 * fine * h {
                        continue;
                    }
                    let seed = |r: u32| out[k].1.iter().find(|q| q.0 == r).map(|q| q.1);
                    let (Some(ma), Some(mz)) = (seed(0), seed(1)) else {
                        continue;
                    };
                    let mid = nalgebra::center(&out[k].0, &next.0);
                    let dir = (next.0 - out[k].0).try_normalize(tol::TINY);
                    if let Some((fa, fz, x)) = meet(tangent, &ma, &mz, &mid, dir, 0.5 * gap) {
                        filled.push((x, vec![(0, fa), (1, fz)]));
                        added = true;
                    }
                }
                out = filled;
                if !added {
                    break;
                }
            }
            // (Points closer than a tenth of a side dropped, but for the ends.)
            let mut kept: Vec<At> = Vec::with_capacity(out.len());
            let last = out.len().saturating_sub(1);
            for (i, p) in out.into_iter().enumerate() {
                let close = |k: &At| (k.0 - p.0).norm() <= 0.1 * fine * h;
                if i == last && kept.len() > 1 {
                    if kept.last().is_some_and(close) {
                        kept.pop();
                    }
                    kept.push(p);
                } else if i == last {
                    if kept.last().is_none_or(|k| (k.0 - p.0).norm() > tiny) {
                        kept.push(p);
                    }
                } else if !kept.last().is_some_and(close) {
                    kept.push(p);
                }
            }
            (kept, tangent)
        })
        .unzip();
    lap("curves' points");
    let chord = |pts: &[At]| -> Vec<f64> {
        let mut params = vec![0.0];
        for w in pts.windows(2) {
            params.push(params[params.len() - 1] + (w[1].0 - w[0].0).norm());
        }
        params
    };
    let mut round = 0;
    loop {
        let mut out = Body::default();
        let mut verts: Vec<usize> = Vec::with_capacity(corners.len());
        for (j, c) in corners.iter().enumerate() {
            let v = if same[j] == j {
                out.add_vertex(c.0)
            } else {
                verts[same[j]]
            };
            verts.push(v);
        }
        // Each chain's edge (none for one whose ends are at one point).
        let mut edges: Vec<Option<usize>> = Vec::with_capacity(chains.len());
        for (ci, (c, pts)) in chains.iter().zip(&chain_points).enumerate() {
            // (A chain out from a vertex and back within a few sides of it is no curve: about a
            // junction of sheets two of which are tangent, which of the two bounds the sweep is
            // within the tolerance either way, and the mesh's regions there are slivers.)
            let lobe = c.ends.is_some_and(|e| same[e[0]] == same[e[1]])
                && pts
                    .iter()
                    .all(|p| (p.0 - pts[0].0).norm() <= 4.0 * fine * h);
            if pts.len() < 2 || ends_only[ci] || lobe {
                edges.push(None);
                continue;
            }
            let params = chord(pts);
            let xs: Vec<P3> = pts.iter().map(|p| p.0).collect();
            let curve = NurbsCurve::interpolate(&xs, &params, 3.min(xs.len() - 1), None, None);
            let (v0, v1) = match c.ends {
                Some([a, z]) => (verts[a], verts[z]),
                None => {
                    let v = out.add_vertex(xs[0]);
                    (v, v)
                }
            };
            edges.push(Some(out.add_edge(
                Curve::Nurbs(Arc::new(curve)),
                0.0,
                params[params.len() - 1],
                v0,
                v1,
            )));
        }
        // Each region's makers, and the chains about it with the hand it is on.
        let mut makers_of: Vec<Vec<Maker>> = vec![Vec::new(); n];
        for (i, m) in net.makers.iter().enumerate() {
            if let (Some(m), Some(r)) = (m, of[i]) {
                makers_of[r as usize].push(*m);
            }
        }
        let mut chains_of: Vec<Vec<(usize, u32)>> = vec![Vec::new(); n];
        for (ci, c) in chains.iter().enumerate() {
            for (hand, r) in [(0, c.regions.0), (1, c.regions.1)] {
                if (r as usize) < n && !ends_only[ci] {
                    chains_of[r as usize].push((ci, hand));
                }
            }
        }
        // A junction's corners that no cut side parts are one piece: each corner's first such.
        let piece = |j: usize, corner: u32| -> u32 {
            let t = net.tris[junctions[j]];
            let joined = |a: u32, z: u32| match (maker(a), maker(z)) {
                (Some(p), Some(q)) => env.one_sheet(&p, &q),
                _ => false,
            };
            let mut of = t;
            for _ in 0..2 {
                for k in 0..3 {
                    let (a, z) = (k, (k + 1) % 3);
                    if joined(t[a], t[z]) {
                        let low = of[a].min(of[z]);
                        (of[a], of[z]) = (low, low);
                    }
                }
            }
            t.iter()
                .position(|&c| c == corner)
                .map_or(corner, |k| of[k])
        };
        let fit = tol::REL_CONFUSION * env.size;
        type Made = (Option<Face>, Vec<(usize, usize)>);
        let faces: Vec<Result<Made, String>> = (0..n)
            .into_par_iter()
            .map(|r| {
                // (A region with no curve about it is one of those slivers.)
                if chains_of[r].iter().all(|&(ci, _)| edges[ci].is_none()) {
                    return Ok((None, Vec::new()));
                }
                let ms = &makers_of[r];
                let first = *ms.first().ok_or("a region without corners")?;
                let by_u = env.by_u(ms);
                // A maker's parameters on this region's sheet: a face at an end is at 0 or 1
                // on its own contact's sheet.
                let param = |m: &Maker| -> Option<P2> {
                    match (first, *m) {
                        (
                            Maker::Start { .. } | Maker::End { .. },
                            Maker::Start { uv, .. } | Maker::End { uv, .. },
                        ) => Some(uv),
                        (Maker::Face { face, .. }, Maker::Start { face: g, uv }) if g == face => {
                            Env::sheet_uv(&Maker::Face { face, uv, t: 0.0 }, by_u)
                        }
                        (Maker::Face { face, .. }, Maker::End { face: g, uv }) if g == face => {
                            Env::sheet_uv(&Maker::Face { face, uv, t: 1.0 }, by_u)
                        }
                        (Maker::Face { face, .. }, Maker::Face { face: g, .. }) if g == face => {
                            Env::sheet_uv(m, by_u)
                        }
                        (Maker::Edge { edge, .. }, Maker::Edge { edge: d, .. }) if d == edge => {
                            Env::sheet_uv(m, by_u)
                        }
                        _ => None,
                    }
                };
                // The parameters on this region's sheet of a chain's point, on a hand of it.
                let mine =
                    |p: &At, hand: u32| p.1.iter().find(|q| q.0 == hand).and_then(|q| param(&q.1));
                if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
                    let own = ms.iter().filter(|m| param(m).is_none()).count();
                    let strays: Vec<Maker> = chains_of[r]
                        .iter()
                        .flat_map(|&(ci, hand)| {
                            chain_points[ci]
                                .iter()
                                .filter_map(move |p| p.1.iter().find(|q| q.0 == hand).map(|q| q.1))
                        })
                        .filter(|m| param(m).is_none())
                        .collect();
                    if own + strays.len() > 0 {
                        eprintln!(
                            "    region {r} of {first:?}: {own} of its {} makers and {} of its curves' points are other sheets': {:?}",
                            ms.len(),
                            strays.len(),
                            &strays[..strays.len().min(4)]
                        );
                    }
                }
                let mut lo = P2::new(f64::INFINITY, f64::INFINITY);
                let mut hi = P2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
                for q in ms.iter().filter_map(param).chain(chains_of[r].iter().flat_map(|&(ci, hand)| {
                    chain_points[ci].iter().filter_map(move |p| mine(p, hand))
                })) {
                    lo = lo.inf(&q);
                    hi = hi.sup(&q);
                }
                let pad = (hi - lo) * 0.01;
                let (lo, hi) = (lo - pad, hi + pad);
                let (surf, sense) = match first {
                    Maker::Start { face, .. } | Maker::End { face, .. } => {
                        let t = if matches!(first, Maker::Start { .. }) {
                            0.0
                        } else {
                            1.0
                        };
                        let (rot, d) = motion.place(t);
                        (
                            b.faces[face].surf.transformed(&Affine { m: rot, t: d }),
                            b.faces[face].sense,
                        )
                    }
                    _ => {
                        let s = env.sheet_over(ms, by_u, lo, hi, fit).ok_or_else(|| {
                            if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
                                for &(ci, hand) in &chains_of[r] {
                                    let qs: Vec<P2> = chain_points[ci]
                                        .iter()
                                        .filter_map(|p| mine(p, hand))
                                        .collect();
                                    let other = chain_points[ci].first().and_then(|p| {
                                        p.1.iter().find(|q| q.0 != hand).map(|q| q.1)
                                    });
                                    for j in chains[ci].ends.into_iter().flatten() {
                                        eprintln!(
                                            "      junction {j}: on its sheets {}, one with {}, makers {:?}",
                                            met[j],
                                            same[j],
                                            corners[j].1.iter().map(|q| q.1).collect::<Vec<_>>()
                                        );
                                    }
                                    eprintln!(
                                        "    region {r} chain {ci} (regions {:?}, {} sides, ends {:?}): {} points, first {:?}, last {:?}, across {other:?}",
                                        chains[ci].regions,
                                        chains[ci].sides.len(),
                                        chains[ci].ends,
                                        qs.len(),
                                        qs.first(),
                                        qs.last(),
                                    );
                                }
                            }
                            format!("the sheet of {first:?} won't fit")
                        })?;
                        let surf = Surface::Nurbs(Arc::new(s));
                        // Facing as the body does there: a face's outward normal, an edge's two
                        // faces' between them.
                        let q = param(&first).unwrap_or(P2::origin());
                        let (_, su, sv) = surf.d1(q.x, q.y);
                        let outward = match first {
                            Maker::Edge { edge, s, t } => {
                                let pe = b.edges[edge].curve.point(s);
                                motion.place(t).0
                                    * env.edge_faces[edge]
                                        .iter()
                                        .map(|&fi| {
                                            let (u, v) = b.faces[fi].surf.project(&pe, None);
                                            env.out(fi, P2::new(u, v))
                                        })
                                        .sum::<V3>()
                            }
                            _ => env.normal(&first),
                        };
                        (surf, su.cross(&sv).dot(&outward) > 0.0)
                    }
                };
                // The chains about it, each the way that keeps the region on its left seen from
                // outside (by the mesh: across its first side into the next triangle, whose
                // corners run anticlockwise), joined at the junctions' corners into loops.
                let ways: Vec<(usize, u32, bool)> = chains_of[r]
                    .iter()
                    .map(|&(ci, hand)| {
                        let (a, z) = chains[ci].sides[0];
                        let (a, z) = if hand == 0 { (a, z) } else { (z, a) };
                        let t = net.tris[chains[ci].into].map(|i| net.pts[i as usize]);
                        let normal = (t[1] - t[0]).cross(&(t[2] - t[0]));
                        let (pa, pz) = (net.pts[a as usize], net.pts[z as usize]);
                        let along = (t[0].coords + t[1].coords + t[2].coords) / 3.0
                            - nalgebra::center(&pa, &pz).coords;
                        (ci, hand, normal.cross(&along).dot(&(pa - pz)) > 0.0)
                    })
                    .collect();
                let key = |&(ci, hand, fwd): &(usize, u32, bool), start: bool| {
                    let c = &chains[ci];
                    c.ends.map(|e| {
                        let first = start == fwd;
                        let (j, side) = if first {
                            (e[0], c.sides[0])
                        } else {
                            (e[1], c.sides[c.sides.len() - 1])
                        };
                        (j, piece(j, if hand == 0 { side.0 } else { side.1 }))
                    })
                };
                let mut used = vec![false; ways.len()];
                let mut loops: Vec<Vec<(usize, u32, bool)>> = Vec::new();
                for i in 0..ways.len() {
                    if used[i] {
                        continue;
                    }
                    used[i] = true;
                    let mut lp = vec![ways[i]];
                    let begun = key(&ways[i], true);
                    let mut at = key(&ways[i], false);
                    while at.is_some() && at != begun {
                        let Some(k) = (0..ways.len()).find(|&k| !used[k] && key(&ways[k], true) == at)
                        else {
                            if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
                                for w in &ways {
                                    let t = |j: usize| {
                                        let t = net.tris[junctions[j]];
                                        (0..3)
                                            .filter(|&k| match (maker(t[k]), maker(t[(k + 1) % 3])) {
                                                (Some(p), Some(q)) => !env.one_sheet(&p, &q),
                                                _ => true,
                                            })
                                            .count()
                                    };
                                    eprintln!(
                                        "    region {r} chain {} hand {} fwd {}: {:?} -> {:?}, {} sides, regions {:?}, ends' cut sides {:?}",
                                        w.0,
                                        w.1,
                                        w.2,
                                        key(w, true),
                                        key(w, false),
                                        chains[w.0].sides.len(),
                                        chains[w.0].regions,
                                        chains[w.0].ends.map(|e| [t(e[0]), t(e[1])]),
                                    );
                                }
                                eprintln!("    stopped at {at:?}");
                            }
                            return Err(format!("the loops of {first:?} don't close"));
                        };
                        used[k] = true;
                        lp.push(ways[k]);
                        at = key(&ways[k], false);
                    }
                    lp.retain(|w| edges[w.0].is_some());
                    if !lp.is_empty() {
                        loops.push(lp);
                    }
                }
                if loops.is_empty() {
                    return Err(format!("{first:?} has no boundary"));
                }
                // (The widest loop is the outer one.)
                let width = |lp: &Vec<(usize, u32, bool)>| {
                    let mut bb = Bbox::empty();
                    for &(ci, ..) in lp {
                        for p in &chain_points[ci] {
                            bb.add(&p.0);
                        }
                    }
                    bb.diagonal()
                };
                loops.sort_by(|p, q| width(q).total_cmp(&width(p)));
                let mut face = Face {
                    surf,
                    sense,
                    loops: Vec::new(),
                };
                // The stretches of its curves whose p-curve leaves the edge between two points.
                let mut loose: Vec<(usize, usize)> = Vec::new();
                for lp in loops {
                    let mut coedges = Vec::new();
                    for (ci, hand, fwd) in lp {
                        let ps = &chain_points[ci];
                        let params = chord(ps);
                        let uvs: Vec<P3> = ps
                            .iter()
                            .map(|p| mine(p, hand).map(|q| P3::new(q.x, q.y, 0.0)))
                            .collect::<Option<_>>()
                            .ok_or_else(|| format!("a curve of {first:?} has a point not on it"))?;
                        let pc =
                            NurbsCurve::interpolate(&uvs, &params, 3.min(uvs.len() - 1), None, None);
                        if crate::native::env_flag!("CADRS_SWEEP_TRACE") {
                            let mid = uvs[uvs.len() / 2];
                            eprintln!(
                                "    face of region {r} ({}) coedge {}: chain {ci} hand {hand} fwd {fwd}, {} points, regions {:?}, uv {:.4?} .. {:.4?} .. {:.4?}",
                                match first { Maker::Start { face, .. } => format!("start {face}"), Maker::End { face, .. } => format!("end {face}"), Maker::Face { face, .. } => format!("face {face}"), Maker::Edge { edge, .. } => format!("edge {edge}") },
                                coedges.len(),
                                ps.len(),
                                chains[ci].regions,
                                (uvs[0].x, uvs[0].y),
                                (mid.x, mid.y),
                                (uvs[uvs.len() - 1].x, uvs[uvs.len() - 1].y)
                            );
                        }
                        let edge = edges[ci].ok_or("a chain without an edge")?;
                        for k in 0..ps.len() - 1 {
                            let tm = 0.5 * (params[k] + params[k + 1]);
                            let q = pc.point(tm);
                            let on = face.surf.eval(q.x, q.y);
                            let off = (on - out.edges[edge].curve.point(tm)).norm();
                            if off > 2.0 * fit {
                                loose.push((ci, k));
                                if crate::native::env_flag!("CADRS_SWEEP_TRACE") && off > 100.0 * fit {
                                    eprintln!(
                                        "    round {round} region {r} chain {ci} (edge {edge}, regions {:?}, hand {hand}) stretch {k} of {}: off {off:.2e}, {:.4} long, {:?} -> {:?}",
                                        chains[ci].regions,
                                        ps.len() - 1,
                                        (ps[k + 1].0 - ps[k].0).norm(),
                                        ps[k].1.iter().find(|q| q.0 == hand).map(|q| q.1),
                                        ps[k + 1].1.iter().find(|q| q.0 == hand).map(|q| q.1),
                                    );
                                }
                            }
                        }
                        coedges.push(Coedge {
                            edge,
                            fwd,
                            pc: Curve::Nurbs(Arc::new(pc)),
                        });
                    }
                    face.loops.push(coedges);
                }
                Ok((Some(face), loose))
            })
            .collect();
        let mut loose: Vec<(usize, usize)> = Vec::new();
        for f in faces {
            let (f, l) = f?;
            out.faces.extend(f);
            loose.extend(l);
        }
        loose.sort_unstable();
        loose.dedup();
        if loose.is_empty() || round == 3 {
            if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
                eprintln!(
                    "  {} stretches of curves left loose after {round} rounds",
                    loose.len()
                );
            }
            super::boolean::assemble_shells(&mut out).map_err(|e| e.to_string())?;
            out.fit_tolerances_searched(fine * h);
            return Ok(out);
        }
        round += 1;
        // A point more on each such stretch, midway.
        let mut added = 0;
        for &(ci, k) in loose.iter().rev() {
            let ps = &chain_points[ci];
            let seed = |r: u32| ps[k].1.iter().find(|q| q.0 == r).map(|q| q.1);
            let (Some(ma), Some(mz)) = (seed(0), seed(1)) else {
                continue;
            };
            let gap = (ps[k + 1].0 - ps[k].0).norm();
            let mid = nalgebra::center(&ps[k].0, &ps[k + 1].0);
            let dir = (ps[k + 1].0 - ps[k].0).try_normalize(tol::TINY);
            if let Some((fa, fz, x)) = meet(tangents[ci], &ma, &mz, &mid, dir, 0.5 * gap)
                && (x - ps[k].0).norm() > 0.25 * gap
                && (x - ps[k + 1].0).norm() > 0.25 * gap
            {
                chain_points[ci].insert(k + 1, (x, vec![(0, fa), (1, fz)]));
                added += 1;
            }
        }
        if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
            let mut by: std::collections::BTreeMap<usize, usize> = Default::default();
            for l in &loose {
                *by.entry(l.0).or_default() += 1;
            }
            eprintln!(
                "  round {round}: {} loose stretches, {added} points added; by chain {by:?}",
                loose.len()
            );
        }
        if added == 0 {
            round = 3;
        }
    }
}

/// How a meshed sweep's boundary divides by its makers.
#[derive(Debug)]
pub(crate) struct Survey {
    /// The mesh's corners, and those a maker was found for.
    pub corners: usize,
    pub made: usize,
    /// The farthest a corner lay from its maker's point.
    pub worst: f64,
    /// The regions of one sheet ([`Net::regions`]): the start's faces, the end's, the contacts'
    /// sheets, the edges' sweeps; and those of fewer than four corners.
    pub regions: [usize; 4],
    pub small: usize,
    /// The sides between sheets left longer than asked.
    pub coarse: usize,
    /// The triangles of three regions, the curves between regions, those of them that close
    /// on themselves, and vertices less edges plus faces.
    pub junctions: usize,
    pub chains: usize,
    pub closed: usize,
    pub euler: i64,
}

/// The makers of the corners of the meshed sweep of `b` by `steps`, its sides between sheets
/// halved down to `fine` of the mesh's step.
pub(crate) fn survey(b: &Body, steps: &[crate::RigidStep], fine: f64) -> Option<Survey> {
    let motion = Motion::Steps(steps);
    let env = Env::new(b, &motion)?;
    let place = |t: f64| super::sweep_solid::rigid_at(steps, t);
    let (pts, tris, h) = super::sweep_solid::meshed_triangles(b, &place)?;
    let first = pts.clone();
    let mut net = Net::new(&env, pts, tris, h);
    let worst = first
        .iter()
        .zip(&net.pts)
        .map(|(a, z)| (a - z).norm())
        .fold(0.0, f64::max);
    let coarse = net.refine(&env, fine * h, 40);
    if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
        let mut pairs: std::collections::HashMap<String, (usize, String)> = Default::default();
        for t in &net.tris {
            for k in 0..3 {
                let (a, z) = (t[k] as usize, t[(k + 1) % 3] as usize);
                if let (Some(ma), Some(mz)) = (&net.makers[a], &net.makers[z])
                    && !env.one_sheet(ma, mz)
                    && a < z
                {
                    let name = |m: &Maker| match *m {
                        Maker::Start { face, .. } => format!("start {face}"),
                        Maker::End { face, .. } => format!("end {face}"),
                        Maker::Face { face, .. } => format!("face {face}"),
                        Maker::Edge { edge, .. } => format!("edge {edge}"),
                    };
                    if name(ma) != name(mz) {
                        continue;
                    }
                    let (pa, pz) = (net.pts[a], net.pts[z]);
                    if pairs.len() < 6 {
                        eprintln!(
                            "  same {ma:?} | {mz:?}: apart {:.2e}, normals {:?} {:?}",
                            (pa - pz).norm(),
                            env.normal(ma),
                            env.normal(mz)
                        );
                    }
                    let e = pairs
                        .entry(format!("{} | {}", name(ma), name(mz)))
                        .or_insert((
                            0,
                            format!(
                                "{ma:?} at {:?} | {mz:?} at {:?}; turn {:.3}",
                                net.pts[a],
                                net.pts[z],
                                env.normal(ma).cross(&env.normal(mz)).norm()
                            ),
                        ));
                    e.0 += 1;
                }
            }
        }
        let mut pairs: Vec<_> = pairs.into_iter().collect();
        pairs.sort_by_key(|p| std::cmp::Reverse(p.1.0));
        for (k, (n, eg)) in pairs.iter().take(8) {
            eprintln!("  mixed {n}: {k}: {eg}");
        }
    }
    for _ in 0..3 {
        let absorbed = net.absorb(&env, 4, 0.5 * fine * h);
        if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
            eprintln!("  absorbed {absorbed} corners of small regions");
        }
        if absorbed == 0 {
            break;
        }
    }
    let (of, n) = net.regions(&env);
    let mut sizes = vec![0usize; n];
    let mut kinds = vec![0usize; n];
    for (i, r) in of.iter().enumerate() {
        let (Some(r), Some(m)) = (r, &net.makers[i]) else {
            continue;
        };
        sizes[*r as usize] += 1;
        kinds[*r as usize] = match m {
            Maker::Start { .. } => 0,
            Maker::End { .. } => 1,
            Maker::Face { .. } => 2,
            Maker::Edge { .. } => 3,
        };
    }
    if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
        let name = |m: &Maker| match *m {
            Maker::Start { face, .. } => format!("start {face}"),
            Maker::End { face, .. } => format!("end {face}"),
            Maker::Face { face, .. } => format!("face {face}"),
            Maker::Edge { edge, .. } => format!("edge {edge}"),
        };
        let mut around: Vec<std::collections::BTreeSet<String>> = vec![Default::default(); n];
        let mut eg: Vec<Option<usize>> = vec![None; n];
        for t in &net.tris {
            for k in 0..3 {
                let (a, z) = (t[k] as usize, t[(k + 1) % 3] as usize);
                if let (Some(ra), Some(rz), Some(mz)) = (of[a], of[z], &net.makers[z])
                    && ra != rz
                {
                    around[ra as usize].insert(name(mz));
                    eg[ra as usize] = Some(a);
                }
            }
        }
        let mut tally: std::collections::BTreeMap<String, (usize, String)> = Default::default();
        for r in 0..n {
            if sizes[r] < 4
                && let Some(i) = eg[r]
            {
                let m = net.makers[i].as_ref().map(|m| {
                    (
                        name(m),
                        format!("{m:?} at {:?}, normal {:?}", net.pts[i], env.normal(m)),
                    )
                });
                if let Some((nm, full)) = m {
                    tally
                        .entry(format!("{nm} among {:?}", around[r]))
                        .or_insert((0, full))
                        .0 += 1;
                }
            }
        }
        for (k, (c, full)) in tally.iter().take(14) {
            eprintln!("  small {c}: {k}: {full}");
        }
    }
    let mut regions = [0; 4];
    for &k in &kinds {
        regions[k] += 1;
    }
    let (junctions, chains) = net.chains(&of, &|a, z| of[a as usize] != of[z as usize]);
    if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
        use rayon::prelude::*;
        let t0 = web_time::Instant::now();
        let mut by_region: Vec<Vec<Maker>> = vec![Vec::new(); n];
        for (i, r) in of.iter().enumerate() {
            if let (Some(r), Some(m)) = (r, net.makers[i]) {
                by_region[*r as usize].push(m);
            }
        }
        let fitted: Vec<(u8, usize, bool, usize)> = by_region
            .par_iter()
            .filter(|ms| matches!(ms.first(), Some(Maker::Face { .. } | Maker::Edge { .. })))
            .map(|ms| {
                let s = env.sheet(ms, tol::REL_CONFUSION * env.size);
                (
                    matches!(ms[0], Maker::Edge { .. }) as u8,
                    ms.len(),
                    s.is_some(),
                    s.map_or(0, |s| s.cps.len()),
                )
            })
            .collect();
        for kind in [0u8, 1] {
            let of_kind: Vec<_> = fitted.iter().filter(|f| f.0 == kind).collect();
            eprintln!(
                "  sheets of {}: {} of {} fitted ({} poles in all); not fitted, by corners: {:?}",
                if kind == 0 { "contacts" } else { "edges" },
                of_kind.iter().filter(|f| f.2).count(),
                of_kind.len(),
                of_kind.iter().map(|f| f.3).sum::<usize>(),
                of_kind
                    .iter()
                    .filter(|f| !f.2)
                    .map(|f| f.1)
                    .collect::<Vec<_>>()
            );
        }
        eprintln!("  sheets in {:.1} s", t0.elapsed().as_secs_f64());
        let sides: Vec<(u32, u32)> = chains
            .iter()
            .flat_map(|c| c.sides.iter().copied())
            .collect();
        let found: Vec<Option<f64>> = sides
            .par_iter()
            .map(|&(a, z)| {
                let (a, z) = (a as usize, z as usize);
                let mid = nalgebra::center(&net.pts[a], &net.pts[z]);
                let (ma, mz) = (net.makers[a]?, net.makers[z]?);
                let side = net.pts[z] - net.pts[a];
                let dir = env.normal(&ma).cross(&side).try_normalize(tol::TINY)?;
                let (_, _, x) = env
                    .border(&ma, &mz, &mid, &dir)
                    .filter(|r| (r.2 - mid).norm() <= 2.0 * side.norm())
                    .or_else(|| env.crossing(&ma, &mz, &mid))?;
                Some((x - mid).norm() / side.norm().max(tol::TINY))
            })
            .collect();
        let mut lost: std::collections::BTreeMap<String, usize> = Default::default();
        for (&(a, z), f) in sides.iter().zip(&found) {
            if f.is_none() {
                let name = |m: Option<Maker>| match m {
                    Some(Maker::Start { face, .. }) => format!("start {face}"),
                    Some(Maker::End { face, .. }) => format!("end {face}"),
                    Some(Maker::Face { face, .. }) => format!("face {face}"),
                    Some(Maker::Edge { edge, .. }) => format!("edge {edge}"),
                    None => "none".into(),
                };
                let (na, nz) = (name(net.makers[a as usize]), name(net.makers[z as usize]));
                *lost
                    .entry(format!("{} | {}", na.clone().min(nz.clone()), na.max(nz)))
                    .or_default() += 1;
            }
        }
        eprintln!("  lost: {lost:?}");
        for e in 0..b.edges.len() {
            eprintln!("  edge {e}: faces {:?}", &env.edge_faces[e]);
        }
        let far = found.iter().flatten().filter(|d| **d > 2.0).count();
        eprintln!(
            "  crossings: {} of {} sides found, {} of them farther than twice the side's length",
            found.iter().flatten().count(),
            sides.len(),
            far
        );
    }
    let closed = chains.iter().filter(|c| c.ends.is_none()).count();
    Some(Survey {
        junctions: junctions.len(),
        chains: chains.len(),
        closed,
        // (Vertices less edges plus faces, a closed chain an edge with a vertex of its own:
        // 2 for one solid without a hole through it.)
        euler: junctions.len() as i64 + closed as i64 - chains.len() as i64 + n as i64,
        corners: net.pts.len(),
        made: net.makers.iter().flatten().count(),
        worst,
        regions,
        small: sizes.iter().filter(|&&n| n < 4).count(),
        coarse,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Axis, Kernel, RigidStep};

    /// A block turned about a skew axis: the body made of its makers' regions is sound, and
    /// fills what the sweep by faces does.
    #[test]
    #[ignore = "slow"]
    fn a_skew_turned_block_by_makers() {
        let mut k = super::super::kernel::NativeKernel::default();
        let id = k
            .primitive(&crate::Primitive::Box {
                min: P3::origin(),
                max: P3::new(10.0, 6.0, 4.0),
            })
            .unwrap()
            .bodies[0];
        let b = k.get(id).unwrap().clone();
        let axis = Axis::new(P3::new(3.0, -8.0, 1.0), V3::new(0.3, 0.2, 1.0));
        let steps = [RigidStep::turn(axis, 0.0, 1.2)];
        let by_faces = k
            .sweep_solid(id, &crate::SolidMotion::rigid(steps.to_vec()))
            .unwrap()
            .bodies[0];
        let exact = super::super::mass::body_volume(k.get(by_faces).unwrap());
        let solid = swept_body(&b, &steps, 0.25).unwrap();
        assert_eq!(solid.check(), Vec::<String>::new());
        assert_eq!(solid.faces.len(), 17);
        let volume = super::super::mass::body_volume(&solid);
        assert!(
            (volume - exact).abs() < tol::REL_POINT * exact,
            "{volume} for {exact}"
        );
    }

    /// A block turned about two skew axes in turn, which the sweeps by faces and by leading
    /// polygons refuse: the body made of its makers' regions is sound, and fills what the
    /// meshed sweep does within the mesh's own error.
    #[test]
    #[ignore = "slow"]
    fn a_block_turned_about_two_skew_axes_by_makers() {
        let mut k = super::super::kernel::NativeKernel::default();
        let id = k
            .primitive(&crate::Primitive::Box {
                min: P3::origin(),
                max: P3::new(10.0, 6.0, 4.0),
            })
            .unwrap()
            .bodies[0];
        let b = k.get(id).unwrap().clone();
        let steps = [
            RigidStep::turn(
                Axis::new(P3::new(3.0, -8.0, 1.0), V3::new(0.3, 0.2, 1.0)),
                0.0,
                1.2,
            ),
            RigidStep::turn(
                Axis::new(P3::new(5.0, 3.0, 2.0), V3::new(1.0, 0.1, 0.0)),
                0.0,
                0.9,
            ),
        ];
        let solid = swept_body(&b, &steps, 0.25).unwrap();
        assert_eq!(solid.check(), Vec::<String>::new());
        // (The meshed sweep's 849.40, from inside its surface.)
        let volume = super::super::mass::body_volume(&solid);
        assert!((849.4..850.4).contains(&volume), "{volume}");
    }

    /// line over the axis, its far upright edge sweeps, and its ends' faces close it.
    #[test]
    fn a_turned_blocks_boundary_names_its_makers() {
        let mut k = super::super::kernel::NativeKernel::default();
        let id = k
            .primitive(&crate::Primitive::Box {
                min: P3::origin(),
                max: P3::new(10.0, 6.0, 4.0),
            })
            .unwrap();
        let b = k.get(id.bodies[0]).unwrap().clone();
        let bb = b.bbox();
        // The axis through the middle of the block's length, 20 before its near side.
        let mid = 0.5 * (bb.min.x + bb.max.x);
        let axis = Axis::new(P3::new(mid, bb.min.y - 20.0, 0.0), V3::z());
        let steps = [RigidStep::turn(axis, 0.0, 1.0)];
        let motion = Motion::Steps(&steps);
        let env = Env::new(&b, &motion).unwrap();
        let at = |t: f64, p: P3| {
            let (r, d) = motion.place(t);
            P3::from(r * p.coords + d)
        };
        let zm = 0.5 * (bb.min.z + bb.max.z);
        let near = tol::REL * 30.0;
        // The near side (y least) touches along the line over the axis: the far side's line
        // is inside what its corners sweep.
        let x = at(0.4, P3::new(mid, bb.min.y, zm));
        let (m, w) = env.maker(&(x + V3::new(0.001, 0.002, 0.0)), 0.01).unwrap();
        let Maker::Face { face, t, .. } = m else {
            panic!("{m:?}");
        };
        assert!(
            (env.out(face, P2::new(0.0, 0.0)) + V3::y()).norm() < near,
            "{face}"
        );
        assert!(
            ((w - axis.origin).xy().norm() - 20.0).abs() < near,
            "{w:?} at {t}"
        );
        // The far corner's upright edge sweeps the outermost cylinder.
        let x = at(0.6, P3::new(bb.max.x, bb.max.y, zm));
        let (m, w) = env.maker(&(x + V3::new(0.0, 0.001, 0.001)), 0.01).unwrap();
        let Maker::Edge { t, .. } = m else {
            panic!("{m:?}");
        };
        assert!((t - 0.6).abs() < 0.001, "{t}");
        assert!(
            ((w - axis.origin).xy().norm() - 5f64.hypot(26.0)).abs() < near,
            "{w:?}"
        );
        // Where it starts, its trailing side; where it stops, its leading one.
        let (m, _) = env
            .maker(&P3::new(bb.max.x, bb.min.y + 2.0, zm), 0.01)
            .unwrap();
        assert!(matches!(m, Maker::Start { .. }), "{m:?}");
        let (m, _) = env
            .maker(&at(1.0, P3::new(bb.min.x, bb.min.y + 2.0, zm)), 0.01)
            .unwrap();
        assert!(matches!(m, Maker::End { .. }), "{m:?}");
    }
}
