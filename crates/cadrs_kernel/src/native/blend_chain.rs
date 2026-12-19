//! Blend tools along tangent chains of edges (a slope cut through a plate's rounded corners:
//! lines and ellipse arcs, the faces' angle changing along the chain).
//!
//! At each station along the chain the rolling ball (or the chamfer) touches the faces where
//! its contacts really are: a contact that falls off the edge's own face is found on the
//! tangent-continuous neighbour it moved onto (round a corner from a wall onto the corner's
//! cylinder). The tool is lofted through line–arc–line sections, its corner pushed out of the
//! body, and split where a contact crosses from one face to another (bisected), so each piece's
//! contact rails lie on one face each: the boolean then takes a rail where the blend face is
//! tangent to a face as the contact (`boolean::tangent_along_shared_edge`) instead of contouring
//! two tangent surfaces. The pieces are glued at their common sections.

use super::blend::{FaceSrc, SectionKind, Tool, along_face, edge_sides, out_dist};
use super::curve::Curve;
use super::features::Tagged;
use super::math::*;
use super::profile::{Piece, Src};
use super::tol;
use super::topo::*;
use crate::*;

/// How far a chamfer tool's face runs on past each contact, as a fraction of its width.
const CHAMFER_OVER: f64 = 0.125;

thread_local! {
    /// Whether this thread's chamfer tools end at their contacts ([`to_contacts`]).
    static TO_CONTACTS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Whether a chamfer section of this thread's ran on past its contacts ([`take_overran`]).
    static OVERRAN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `f` with this thread's chamfer tools ending at their contacts, their rails lofted along
/// the faces: the blend's second try, where the body has no room for a tool running on.
pub(super) fn to_contacts<T>(f: impl FnOnce() -> T) -> T {
    TO_CONTACTS.set(true);
    let out = f();
    TO_CONTACTS.set(false);
    out
}

/// Whether a chamfer section ran on past its contacts on this thread since last asked.
pub(super) fn take_overran() -> bool {
    OVERRAN.replace(false)
}

/// A station's section: its pieces in its plane and the faces its contacts lie on.
struct Station {
    s: f64,
    pieces: Vec<Piece>,
    plane: Plane,
    faces: [usize; 2],
}

/// The chain's geometry for sections.
struct Chain<'a> {
    b: &'a Body,
    chain: &'a [(usize, bool)],
    starts: Vec<f64>,
    lens: Vec<f64>,
    kind: &'a dyn Fn(f64) -> SectionKind,
    /// Each edge's own faces (the section's size follows their angle at the edge).
    sides: Vec<[(usize, bool); 2]>,
    convex: bool,
    polys: std::cell::RefCell<std::collections::HashMap<usize, std::sync::Arc<Vec<Vec<P2>>>>>,
}

impl Chain<'_> {
    fn edge_at(&self, s: f64) -> usize {
        let k = self.starts.iter().rposition(|&st| st <= s).unwrap_or(0);
        k.min(self.chain.len() - 1)
    }

    /// The parameter of chain edge `k` at position `s` (past its ends outside it).
    fn param(&self, k: usize, s: f64) -> f64 {
        let (e, fwd) = self.chain[k];
        let fr = (s - self.starts[k]) / self.lens[k].max(tol::TINY);
        let fr = if fwd { fr } else { 1.0 - fr };
        let [a, b] = self.b.edges[e].t;
        a + (b - a) * fr
    }

    /// How far along the chain position `s` is, by length. (Positions follow each edge's
    /// parameter, whose speed may jump from one edge to the next, where a surface lofted by them
    /// would wave.)
    fn along(&self, s: f64) -> f64 {
        let k = self.edge_at(s);
        let from = self.starts[k];
        let (a, t) = (self.param(k, from), self.param(k, s));
        let run = self.b.edges[self.chain[k].0]
            .curve
            .length(a.min(t), a.max(t));
        from + run.copysign(s - from)
    }

    fn polys(&self, fi: usize) -> std::sync::Arc<Vec<Vec<P2>>> {
        self.polys
            .borrow_mut()
            .entry(fi)
            .or_insert_with(|| {
                std::sync::Arc::new(super::classify::face_polygons(self.b, &self.b.faces[fi]))
            })
            .clone()
    }

    /// Whether `q` lies on face `fi`.
    fn on(&self, fi: usize, q: &P3) -> bool {
        let f = &self.b.faces[fi];
        let (u, v) = f.surf.project(q, None);
        if (f.surf.eval(u, v) - q).norm() > tol::point() {
            return false;
        }
        let ps = self.polys(fi);
        super::classify::periodic_candidates(&f.surf, u, v, &ps)
            .into_iter()
            .any(|uv| {
                super::classify::in_face(&ps, &f.surf, uv, tol::CONFUSION)
                    != super::classify::InFace::Outside
            })
    }

    /// The point `dist` from `p` across face `own` in the plane square to `t` (from direction
    /// `w`), continuing on face `next`'s surface past `own`'s boundary.
    fn walk(&self, own: usize, next: usize, p: &P3, t: &V3, w: &V3, dist: f64) -> P3 {
        if own == next {
            return along_face(&self.b.faces[own], p, t, w, dist);
        }
        let steps = 64;
        let h = dist / steps as f64;
        let (mut q, mut dir) = (*p, *w);
        let mut left = dist;
        let mut cur = own;
        let onto = |fi: usize, x: P3| -> P3 {
            let f = &self.b.faces[fi];
            let mut x = x;
            for _ in 0..4 {
                let (u, v) = f.surf.project(&x, None);
                x = f.surf.eval(u, v);
                x -= t * (x - p).dot(t);
            }
            x
        };
        while left > tol::ROUNDOFF_FINE {
            let step = h.min(left);
            let x = onto(cur, q + dir * step);
            let (x, used) = if cur == own && !self.on(own, &x) {
                // Where the step leaves the face (bisection); on from there on the next face.
                let (mut lo, mut hi) = (0.0, 1.0);
                for _ in 0..40 {
                    let m = (lo + hi) / 2.0;
                    if self.on(own, &onto(own, q + dir * (step * m))) {
                        lo = m
                    } else {
                        hi = m
                    }
                }
                cur = next;
                (onto(own, q + dir * (step * lo)), step * lo)
            } else {
                (x, step)
            };
            let d = x - q;
            // A shorter step (mm) has no direction worth taking.
            if d.norm() > tol::STALL {
                dir = d.normalize();
            }
            q = x;
            left -= used;
        }
        q
    }

    /// The line–arc–line (or line–line–line) section at chain position `s` with the contacts
    /// on `faces` (each with the side flag of the edge's own face it continues), and whether
    /// each contact lies on its face.
    fn section(&self, s: f64, faces: [(usize, bool); 2]) -> Result<(Vec<Piece>, Plane, [bool; 2])> {
        let b = self.b;
        let k = self.edge_at(s);
        let (e, fwd) = self.chain[k];
        let ed = &b.edges[e];
        let t = self.param(k, s);
        let p = ed.curve.point(t);
        let tan = ed.curve.tangent(t).normalize() * if fwd { 1.0 } else { -1.0 };
        let (f1, f2) = (&b.faces[faces[0].0], &b.faces[faces[1].0]);
        // The faces' outward normals at the corner and the directions into them square to the
        // edge (the surfaces continue past the faces' boundaries for the extensions).
        let dirs = |f: &Face, co_fwd: bool| -> (V3, V3) {
            let (u, v) = f.surf.project_extended(&p, None);
            let nrm = f.surf.normal(u, v) * if f.sense { 1.0 } else { -1.0 };
            let d = tan * if co_fwd == fwd { 1.0 } else { -1.0 };
            (nrm, nrm.cross(&d))
        };
        let (_, w1) = dirs(f1, faces[0].1);
        let (_, w2) = dirs(f2, faces[1].1);
        // The angle between the edge's own faces at the edge (continuous along the chain, where
        // the contacts' faces change as the contacts cross onto tangent neighbours).
        let own = self.sides[k];
        let (n1, _) = dirs(&b.faces[own[0].0], own[0].1);
        let (n2, _) = dirs(&b.faces[own[1].0], own[1].1);
        let phi = n1.dot(&n2).clamp(-1.0, 1.0).acos();
        enum Mid {
            Line,
            Arc(P3),
        }
        let (c1, c2, mid) = match (self.kind)(phi) {
            SectionKind::Circle { r } => {
                let x =
                    super::blend::ball_centre_in_plane(f1, f2, &p, &tan, &w1, &w2, r, self.convex)
                        .ok_or_else(|| KernelError::InvalidGeometry {
                            op: "blend",
                            why: "the blend's section degenerates along the edge".into(),
                        })?;
                let (_, _, q1) = out_dist(f1, &x);
                let (_, _, q2) = out_dist(f2, &x);
                (q1, q2, Mid::Arc(x))
            }
            SectionKind::Chamfer { d1, d2 } => {
                // Along the edge's own face, onto the contact's face where the walk leaves it
                // (so neighbouring sections agree where the contact changes face).
                let (_, o1) = dirs(&b.faces[own[0].0], own[0].1);
                let (_, o2) = dirs(&b.faces[own[1].0], own[1].1);
                (
                    self.walk(own[0].0, faces[0].0, &p, &tan, &o1, d1),
                    self.walk(own[1].0, faces[1].0, &p, &tan, &o2, d2),
                    Mid::Line,
                )
            }
            _ => return Err(KernelError::InvalidParameter(
                "Conic, curvature and asymmetric fillets work on straight edges between flat faces"
                    .into(),
            )),
        };
        // Faces tangent at the edge (or a failed solve) give no section, not a NaN one.
        let finite = |q: &P3| q.coords.iter().all(|x| x.is_finite());
        if !finite(&c1)
            || !finite(&c2)
            || (c1 - p).norm() < tol::DEGENERATE
            || (c2 - p).norm() < tol::DEGENERATE
        {
            return Err(KernelError::InvalidGeometry {
                op: "blend",
                why: "the blend's section degenerates along the edge".into(),
            });
        }
        let inside = [self.on(faces[0].0, &c1), self.on(faces[1].0, &c2)];
        // The section's plane: through the contacts and the corner.
        let nrm = (c1 - p).cross(&(c2 - p));
        if nrm.norm() < tol::DEGENERATE {
            return Err(KernelError::InvalidGeometry {
                op: "blend",
                why: "the blend's section degenerates along the edge".into(),
            });
        }
        let nrm = nrm.normalize();
        let xd = (c1 - p).normalize();
        let plane = Plane {
            origin: p,
            x_dir: nalgebra::Unit::new_normalize(xd),
            normal: nalgebra::Unit::new_normalize(nrm),
        };
        let yd = plane.y_dir().into_inner();
        let to2 = |q: &P3| nalgebra::Point2::new((q - p).dot(&xd), (q - p).dot(&yd));
        let (q1, q2) = (to2(&c1), to2(&c2));
        let bis = (q1.coords.normalize() + q2.coords.normalize()).normalize();
        let size = q1.coords.norm().max(q2.coords.norm());
        // The corner pushed out of the body, so the tool's straight sides cross the faces.
        let pc = nalgebra::Point2::origin() - bis * (size * 0.5 + 1e-3);
        let ball = match mid {
            Mid::Arc(x) => Some(x),
            Mid::Line => None,
        };
        let (midc, q1, q2) = match mid {
            // A chamfer's line runs on past both contacts, so its face crosses the body's faces
            // there and no edge of the tool lies along them: a lofted rail only keeps near its
            // face, which the boolean would have to merge it onto.
            Mid::Line => {
                let to_contacts = TO_CONTACTS.get();
                OVERRAN.set(OVERRAN.get() || !to_contacts);
                let over = (q1 - q2) * if to_contacts { 0.0 } else { CHAMFER_OVER };
                let (q1, q2) = (q1 + over, q2 - over);
                (
                    Curve2::Line {
                        a: q1,
                        b: q2,
                        source: Some(1),
                    },
                    q1,
                    q2,
                )
            }
            Mid::Arc(center) => {
                let arc = arc_about(to2(&center), q1, q2);
                let (s0, s1) = (arc.start(), arc.end());
                (arc, s0, s1)
            }
        };
        let curves = [
            Curve2::Line {
                a: pc,
                b: q1,
                source: Some(0),
            },
            midc,
            Curve2::Line {
                a: q2,
                b: pc,
                source: Some(2),
            },
        ];
        let mut pieces = curves
            .iter()
            .enumerate()
            .map(|(i, c)| {
                super::profile::piece_of(
                    c,
                    Src::Curve {
                        region: 0,
                        curve: i as u64,
                    },
                )
            })
            .collect::<Result<Vec<_>>>()?;
        if let Some(x) = ball {
            let to3 = |q: &P3| P3::new((q - p).dot(&xd), (q - p).dot(&yd), (q - p).dot(&nrm));
            if let Some(arc) = rolled_arc(to3(&x), to3(&c1), to3(&c2), pieces[1].src) {
                pieces[1] = arc;
            }
        }
        Ok((pieces, plane, inside))
    }
}

/// The arc a ball centred at `c` touches what it rolls out along, between its contacts `q1` and
/// `q2`, in the coordinates of a section's plane (the contacts in it, at height 0): about the
/// ball's centre, in the plane through it and both contacts, which is square to the way the
/// centre goes. The section's own plane, through the contacts and the edge, holds the centre
/// only where the edge runs alongside that way; where they lean apart (the rim of a hole off a
/// ball's axis) an arc in the section's plane lies inside the blend by about half the lean
/// squared times the radius. None where the centre is in the section's plane, or the contacts
/// opposite each other.
fn rolled_arc(c: P3, q1: P3, q2: P3, src: Src) -> Option<Piece> {
    let (a, z) = (q1 - c, q2 - c);
    let r = 0.5 * (a.norm() + z.norm());
    if c.z.abs() <= tol::ROUNDOFF * (1.0 + r) {
        return None;
    }
    let x = a.try_normalize(tol::DEGENERATE)?;
    let y = (z - x * z.dot(&x)).try_normalize(tol::TANGENT * r)?;
    Some(Piece {
        c: Curve::Circle { c, x, y, r },
        t0: 0.0,
        t1: z.dot(&y).atan2(z.dot(&x)),
        rev: false,
        src,
        more: vec![],
    })
}

/// A section as an end of its tool has it, flat: a [`rolled_arc`] through the same contacts in
/// the section's plane.
fn flat(pieces: &[Piece]) -> Result<Vec<Piece>> {
    let flat = |x: &Piece| match &x.c {
        Curve::Circle { c, .. } if c.z != 0.0 => {
            let to2 = |q: P3| nalgebra::Point2::new(q.x, q.y);
            let ends = [x.c.point(x.t0), x.c.point(x.t1)].map(to2);
            super::profile::piece_of(&arc_about(to2(*c), ends[0], ends[1]), x.src)
        }
        _ => Ok(x.clone()),
    };
    pieces.iter().map(flat).collect()
}

/// The short arc from `q1` to `q2` about `c` (as far from either as from the other, to the
/// contacts' round-off or the lean of the ball's centre from the section's plane).
fn arc_about(
    c: nalgebra::Point2<f64>,
    q1: nalgebra::Point2<f64>,
    q2: nalgebra::Point2<f64>,
) -> Curve2 {
    let a1 = (q1.y - c.y).atan2(q1.x - c.x);
    let a2 = (q2.y - c.y).atan2(q2.x - c.x);
    let mut sweep = a2 - a1;
    while sweep > PI {
        sweep -= TAU;
    }
    while sweep < -PI {
        sweep += TAU;
    }
    Curve2::Arc {
        center: c,
        radius: ((q1 - c).norm() + (q2 - c).norm()) * 0.5,
        start_angle: a1,
        sweep,
        source: Some(1),
    }
}

/// A section's contact on each face and its corner on the edge.
fn contacts_of(pieces: &[Piece], plane: &Plane) -> [P3; 3] {
    let w =
        |q: P3| plane.origin + plane.x_dir.into_inner() * q.x + plane.y_dir().into_inner() * q.y;
    let end = |x: &Piece| x.c.point(if x.rev { x.t0 } else { x.t1 });
    let start = |x: &Piece| x.c.point(if x.rev { x.t1 } else { x.t0 });
    [w(end(&pieces[0])), w(start(&pieces[2])), plane.origin]
}

/// One blend tool along a chain of edges (each run forwards or backwards). On each edge the
/// first face is the one whose loop runs along the chain (swapped when `swap`); `range` and
/// `extend` apply to the chain's ends.
pub fn chain_tool(
    b: &Body,
    input: BodyId,
    chain: &[(usize, bool)],
    kind: &dyn Fn(f64) -> SectionKind,
    swap: bool,
    range: (f64, f64),
    extend: (bool, bool),
) -> Result<Tool> {
    let mut sides: Vec<[(usize, bool); 2]> = Vec::new();
    for &(e, fwd) in chain {
        let [a, c] = edge_sides(b, e)?;
        let (mut s1, mut s2) = if a.1 == fwd { (a, c) } else { (c, a) };
        if swap {
            std::mem::swap(&mut s1, &mut s2);
        }
        sides.push([s1, s2]);
    }
    let lens: Vec<f64> = chain
        .iter()
        .map(|&(e, _)| b.edges[e].curve.length(b.edges[e].t[0], b.edges[e].t[1]))
        .collect();
    let len: f64 = lens.iter().sum();
    let mut acc = 0.0;
    let starts: Vec<f64> = lens
        .iter()
        .map(|l| {
            let s0 = acc;
            acc += l;
            s0
        })
        .collect();
    let e0 = chain[0].0;
    let convex = {
        let ed = &b.edges[e0];
        let tm = ed.mid_t();
        let f = |fi: usize, fwd: bool| -> Result<(V3, V3)> {
            let face = &b.faces[fi];
            let c = face
                .loops
                .iter()
                .flatten()
                .find(|c| c.edge == e0 && c.fwd == fwd)
                .ok_or_else(|| KernelError::InvalidGeometry {
                    op: "blend",
                    why: "the blended edge isn't on the face beside it".into(),
                })?;
            let uv = c.pc.point(tm);
            let n = face.surf.normal(uv.x, uv.y) * if face.sense { 1.0 } else { -1.0 };
            let d = ed.curve.tangent(tm).normalize() * if fwd { 1.0 } else { -1.0 };
            Ok((n, n.cross(&d)))
        };
        f(sides[0][0].0, sides[0][0].1)?;
        f(sides[0][1].0, sides[0][1].1)?;
        super::blend::sides_convex(b, e0, sides[0][0], sides[0][1], tm)
    };
    let ch = Chain {
        b,
        chain,
        starts: starts.clone(),
        lens: lens.clone(),
        kind,
        sides: sides.clone(),
        convex,
        polys: Default::default(),
    };
    // Tangent-continuous neighbours of a face (across edges where their normals agree).
    let ef = b.edge_faces();
    let neighbours = |fi: usize| -> Vec<usize> {
        let mut out = Vec::new();
        for c in b.faces[fi].loops.iter().flatten() {
            for &g in &ef[c.edge] {
                if g != fi && !out.contains(&g) {
                    let e = &b.edges[c.edge];
                    let m = e.point(e.mid_t());
                    let (fa, fb) = (&b.faces[fi], &b.faces[g]);
                    let (ua, va) = fa.surf.project(&m, None);
                    let (ub, vb) = fb.surf.project(&m, None);
                    let na = fa.surf.normal(ua, va) * if fa.sense { 1.0 } else { -1.0 };
                    let nb = fb.surf.normal(ub, vb) * if fb.sense { 1.0 } else { -1.0 };
                    if na.dot(&nb) > 1.0 - tol::ANGULAR {
                        out.push(g);
                    }
                }
            }
        }
        out
    };
    let size_guess0 = match kind(PI / 2.0) {
        SectionKind::Circle { r }
        | SectionKind::Conic { r, .. }
        | SectionKind::Curvature { r, .. }
        | SectionKind::Thumbweight { r, .. } => r,
        SectionKind::Chamfer { d1, d2 } => d1.max(d2),
        SectionKind::Asymmetric { r1, r2 } => r1.max(r2),
    };
    // The tool runs on past each end of the chain by two sizes and a bit (where the solid runs
    // on there too, the caller cuts it at the end face).
    let ext_len = size_guess0 * 2.125;
    let (ra, rb) = (range.0 * len, range.1 * len);
    let total_lo = ra - if extend.0 { ext_len } else { 0.0 };
    let total_hi = rb + if extend.1 { ext_len } else { 0.0 };
    // A station: the contacts on the faces they lie on (the edge's own, or the neighbour the
    // contact moved onto; outside the chain's ends, the faces they lie on at that end, run on).
    let within = |s: f64| (-tol::ROUNDOFF..=len + tol::ROUNDOFF).contains(&s);
    let station = |s: f64, prefer: Option<[usize; 2]>| -> Result<Station> {
        let k = ch.edge_at(s);
        let own = sides[k];
        let mut faces = [
            (prefer.map_or(own[0].0, |p| p[0]), own[0].1),
            (prefer.map_or(own[1].0, |p| p[1]), own[1].1),
        ];
        for _ in 0..4 {
            let (pieces, plane, inside) = ch.section(s, faces)?;
            if !within(s) || (inside[0] && inside[1]) {
                return Ok(Station {
                    s,
                    pieces,
                    plane,
                    faces: [faces[0].0, faces[1].0],
                });
            }
            let mut moved = false;
            for side in 0..2 {
                if inside[side] {
                    continue;
                }
                // The edge's own face first, then the tangent neighbours.
                let mut cands = vec![own[side].0];
                cands.extend(neighbours(faces[side].0));
                cands.extend(neighbours(own[side].0));
                // The one it touches nearest the edge: a face further round may hold a ball of
                // the same size too, at its far side.
                let mut nearest = f64::INFINITY;
                let from = faces;
                for g in cands {
                    if g == from[side].0 {
                        continue;
                    }
                    let mut f2 = from;
                    f2[side].0 = g;
                    if let Ok((pieces, plane, ins)) = ch.section(s, f2)
                        && ins[side]
                    {
                        let [q0, q1, corner] = contacts_of(&pieces, &plane);
                        let off = ([q0, q1][side] - corner).norm();
                        if off < nearest {
                            nearest = off;
                            faces = f2;
                            moved = true;
                        }
                    }
                }
            }
            if !moved {
                break;
            }
        }
        let (pieces, plane, _) = ch.section(s, faces)?;
        Ok(Station {
            s,
            pieces,
            plane,
            faces: [faces[0].0, faces[1].0],
        })
    };
    // Stations marched with an adaptive step (as OCCT's blend walking): a step is taken when
    // the edge's direction and each contact rail turn little enough over it that the lofted
    // rails stay on their faces within the boolean's tolerance. A cubic through sections a
    // chord c apart that turn by θ errs by about c·θ³/384: kept under 1e-7. Steps grow by 1.5
    // where the turn is well inside that, up to 1.5.
    const RAIL_TOL: f64 = tol::CONFUSION;
    let (max_step, min_step): (f64, f64) = (1.5, 1e-3);
    // The chain's vertices and its two ends (where the extensions start) are stations.
    let mut breaks: Vec<f64> = starts
        .iter()
        .skip(1)
        .copied()
        .chain([0.0, len])
        .filter(|&sj| sj > total_lo + tol::point() && sj < total_hi - tol::point())
        .collect();
    breaks.push(total_hi);
    breaks.sort_by(f64::total_cmp);
    let contacts = |st: &Station| contacts_of(&st.pieces, &st.plane);
    // The worst c·θ³ over the rails (and the edge's own points) between three stations.
    let bend = |a: &[P3; 3], b: &[P3; 3], c: &[P3; 3]| -> f64 {
        (0..3)
            .map(|i| {
                let (d0, d1) = (b[i] - a[i], c[i] - b[i]);
                let (l0, l1) = (d0.norm(), d1.norm());
                if l0 < tol::DEGENERATE || l1 < tol::DEGENERATE {
                    return 0.0;
                }
                let th = (d0.dot(&d1) / (l0 * l1)).clamp(-1.0, 1.0).acos();
                l1 * th.powi(3) / 384.0
            })
            .fold(0.0, f64::max)
    };
    // Past an end the tool runs on over the faces the contacts are on at that end: on the end
    // edge's own faces instead, where the contacts have moved off them, its section there would
    // be another than the blend's, and the step between the two stay on the solid as a sliver.
    // Only over faces that run on more along the edge than across it, though: round a small
    // round the contact would turn off the tool's way, and the edge's own faces take it.
    let normals = |st: &Station| -> [V3; 2] {
        let at = contacts_of(&st.pieces, &st.plane);
        [0, 1].map(|i| {
            let s = &b.faces[st.faces[i]].surf;
            let (u, v) = s.project(&at[i], None);
            s.normal(u, v)
        })
    };
    let past_end = |end: f64, far: f64| -> Result<Option<[usize; 2]>> {
        let at_end = station(end, None)?;
        let own = sides[ch.edge_at(end)].map(|x| x.0);
        let along = at_end.faces == own
            || station(far, Some(at_end.faces)).is_ok_and(|st| {
                let turn = normals(&at_end).into_iter().zip(normals(&st));
                turn.into_iter()
                    .all(|(n, m)| n.dot(&m) > std::f64::consts::FRAC_1_SQRT_2)
            });
        Ok(along.then_some(at_end.faces))
    };
    let before = if within(total_lo) {
        None
    } else {
        past_end(0.0, total_lo)?
    };
    let after = if within(total_hi) {
        None
    } else {
        past_end(len, total_hi)?
    };
    let first = station(total_lo, before)?;
    let mut stations: Vec<Station> = vec![first];
    let mut step = max_step;
    let mut bi = 0;
    // A bound on the march (a path that never settles fails instead of hanging): in stations
    // kept, and in sections solved (tried steps included). Counted, not timed, so the same
    // input always gets the same answer.
    const MAX_STATIONS: usize = 5000;
    const MAX_SECTIONS: usize = 4_000;
    let mut solved = 0usize;
    while stations.last().unwrap().s < total_hi - tol::ROUNDOFF {
        if solved > MAX_SECTIONS {
            return Err(KernelError::BudgetExhausted {
                stage: "sections",
                why: format!("the blend's path needs more than {MAX_SECTIONS} sections solved"),
            });
        }
        if stations.len() > MAX_STATIONS {
            return Err(KernelError::BudgetExhausted {
                stage: "sections",
                why: format!(
                    "the blend's path needs more than {MAX_STATIONS} sections (at {:.4} of [{total_lo:.3}, {total_hi:.3}], step {step:.2e})",
                    stations.last().unwrap().s
                ),
            });
        }
        let s0 = stations.last().unwrap().s;
        while breaks[bi] <= s0 + tol::ROUNDOFF {
            bi += 1;
        }
        let prev = within(s0)
            .then(|| stations.last().map(|x| x.faces))
            .flatten();
        // Even steps up to the next forced station (a short step next to long ones makes the
        // loft through the sections overshoot), their count `rem / step` rounded up less the
        // round-off that leaves it just over a whole number after an even step.
        let rem = breaks[bi] - s0;
        let mut h = rem / (rem / step * (1.0 - tol::REL)).ceil().max(1.0);
        loop {
            let s1 = s0 + h;
            solved += 1;
            let st = station(
                s1,
                if within(s1) {
                    prev
                } else if s1 < 0.0 {
                    before
                } else {
                    after
                },
            )?;
            // Against the station before the last (the turn of the rails at the last one), or
            // before there is one, the half step.
            let err = if stations.len() >= 2 {
                let n = stations.len();
                bend(
                    &contacts(&stations[n - 2]),
                    &contacts(&stations[n - 1]),
                    &contacts(&st),
                )
            } else {
                let mid = station(s0 + 0.5 * h, prev.or(before))?;
                bend(&contacts(&stations[0]), &contacts(&mid), &contacts(&st))
            };
            if err <= RAIL_TOL || h <= min_step {
                if err < RAIL_TOL / 4.0 {
                    step = (h * 1.5).min(max_step);
                } else {
                    step = h;
                }
                stations.push(st);
                break;
            }
            h *= 0.5;
        }
    }
    if crate::native::env_flag!("CADRS_BLEND_DEBUG") {
        let ss: Vec<String> = stations.iter().map(|st| format!("{:.3}", st.s)).collect();
        eprintln!(
            "chain stations ({} on [{total_lo:.3}, {total_hi:.3}], chain length {len:.3}, {solved} sections solved): {}",
            ss.len(),
            ss.join(" ")
        );
    }
    // Where the contacts change faces: a station there in both pieces (bisected).
    let mut groups: Vec<Vec<Station>> = vec![Vec::new()];
    for st in stations {
        let last = groups.last().unwrap().last().map(|x: &Station| x.faces);
        match last {
            // Past an end the contacts may be back on the end edge's own faces, a jump from where
            // they had moved to: a loft through it folds, so the extension is a piece of its own.
            Some(f)
                if f != st.faces
                    && within(st.s) != within(groups.last().unwrap().last().unwrap().s) =>
            {
                let end = if within(st.s) { 0.0 } else { len };
                let own = sides[ch.edge_at(end)];
                let at_end = |faces: [usize; 2]| -> Result<Station> {
                    let (pieces, plane, _) =
                        ch.section(end, [(faces[0], own[0].1), (faces[1], own[1].1)])?;
                    Ok(Station {
                        s: end,
                        pieces,
                        plane,
                        faces,
                    })
                };
                if within(st.s) {
                    groups.last_mut().unwrap().push(at_end(f)?);
                    groups.push(vec![st]);
                } else {
                    groups.push(vec![at_end(st.faces)?, st]);
                }
            }
            Some(f) if f != st.faces && within(st.s) => {
                let a = groups.last().unwrap().last().unwrap().s;
                let (mut lo, mut hi) = (a, st.s);
                let flags = |m: f64| {
                    let own = sides[ch.edge_at(m)];
                    (own[0].1, own[1].1)
                };
                for _ in 0..50 {
                    let m = 0.5 * (lo + hi);
                    let (g0, g1) = flags(m);
                    match ch.section(m, [(f[0], g0), (f[1], g1)]) {
                        Ok((_, _, ins)) if ins[0] && ins[1] => lo = m,
                        _ => hi = m,
                    }
                }
                let (g0, g1) = flags(lo);
                let (pa, pla, _) = ch.section(lo, [(f[0], g0), (f[1], g1)])?;
                let (pb, plb, _) = ch.section(lo, [(st.faces[0], g0), (st.faces[1], g1)])?;
                if crate::native::env_flag!("CADRS_BLEND_DEBUG") {
                    let ends = |ps: &[Piece], pl: &Plane| {
                        ps.iter()
                            .map(|x| {
                                let q = x.c.point(if x.rev { x.t1 } else { x.t0 });
                                pl.origin
                                    + pl.x_dir.into_inner() * q.x
                                    + pl.y_dir().into_inner() * q.y
                            })
                            .collect::<Vec<_>>()
                    };
                    let d: Vec<f64> = ends(&pa, &pla)
                        .iter()
                        .zip(ends(&pb, &plb))
                        .map(|(a, b)| (a - b).norm())
                        .collect();
                    eprintln!(
                        "chain tool: face change at s {lo:.6} (from {a:.4} to {:.4}, edge starts {:?}) {f:?} -> {:?}, section ends apart {d:?}, pa {:?}",
                        st.s,
                        ch.starts,
                        st.faces,
                        ends(&pa, &pla)
                    );
                }
                groups.last_mut().unwrap().push(Station {
                    s: lo,
                    pieces: pa.clone(),
                    plane: pla,
                    faces: f,
                });
                groups.push(vec![Station {
                    s: lo,
                    pieces: pa.clone(),
                    plane: pla,
                    faces: st.faces,
                }]);
                groups.last_mut().unwrap().push(st);
            }
            _ => groups.last_mut().unwrap().push(st),
        }
    }
    // A closed chain blended all round: its first and last pieces meet at the chain's start,
    // where an open tool would leave two caps face to face; on the same faces they are one
    // piece, the last's stations (less its end, the start's twin) run on into the first's.
    let end_vertex = |(e, fwd): (usize, bool), last: bool| b.edges[e].v[usize::from(fwd == last)];
    let closed = chain.len() > 1
        && end_vertex(chain[0], false) == end_vertex(chain[chain.len() - 1], true)
        && ra <= tol::ROUNDOFF
        && rb >= len - tol::ROUNDOFF
        && !extend.0
        && !extend.1;
    if closed
        && groups.len() > 1
        && groups[0].first().map(|x| x.faces)
            == groups.last().and_then(|g| g.last()).map(|x| x.faces)
    {
        let mut last = groups.pop().unwrap_or_default();
        last.pop();
        for st in &mut last {
            st.s -= len;
        }
        last.append(&mut groups[0]);
        groups[0] = last;
    }
    // Loft each piece (its sections as they are) and glue them.
    let mut tk = super::kernel::NativeKernel::new();
    let mut acc: Option<Tagged> = None;
    // Each piece's faces are named after the chain edge it runs along (a chamfer round a cut
    // fillet keeps a face per edge, with edges between them, as other systems show).
    let mut group_edges: Vec<usize> = Vec::new();
    for g in groups.iter() {
        let mid = g
            .first()
            .zip(g.last())
            .map_or(0.0, |(a, b)| 0.5 * (a.s + b.s));
        group_edges.push(chain[ch.edge_at(mid)].0);
        let region = group_edges.len() as u64;
        let mut secs: Vec<(Vec<Piece>, Plane)> = Vec::new();
        let mut at: Vec<f64> = Vec::new();
        let mut last_s = f64::NEG_INFINITY;
        for st in g {
            if st.s - last_s < tol::point() {
                continue;
            }
            last_s = st.s;
            // (A closed chain's last piece run on into its first lies a length back.)
            let back = if closed && st.s < 0.0 { len } else { 0.0 };
            at.push(ch.along(st.s + back) - back);
            secs.push((st.pieces.clone(), st.plane));
        }
        if secs.len() < 2 {
            continue;
        }
        // (Round a closed chain the last section is the first, and there are no ends.)
        let round = closed && groups.len() == 1;
        if let ([first, .., last], false) = (&mut secs[..], round) {
            (first.0, last.0) = (flat(&first.0)?, flat(&last.0)?);
        }
        let built = super::loft_build::loft_pieces(&tk, &secs, &at, region)?;
        let t = Tagged::from_built(built);
        acc = Some(match acc {
            None => t,
            Some(a) => match super::sweep::path::glue(&a, &t) {
                Some(gl) => gl,
                None => super::features::tagged_union(&a, &t)?,
            },
        });
    }
    let t = acc.ok_or_else(|| KernelError::InvalidGeometry {
        op: "blend",
        why: "the blend's tool is empty".into(),
    })?;
    if crate::native::env_flag!("CADRS_BLEND_DEBUG") {
        eprintln!(
            "chain tool: {} pieces {:?}, volume {}, check {:?}",
            groups.len(),
            groups
                .iter()
                .map(|g| (g.len(), g.first().map(|s| s.faces)))
                .collect::<Vec<_>>(),
            super::mass::body_mass(&t.body).volume,
            t.body.check()
        );
    }
    let lr = t.into_result(&mut tk);
    let body = (**tk.get(lr.bodies[0])?).clone();
    let mut src = vec![Vec::new(); body.faces.len()];
    for (f, o) in &lr.history.generated {
        if let Origin::ProfileCurve { region, curve } = o
            && *curve == unsourced_curve(0, 1)
        {
            let e = group_edges
                .get((*region as usize).wrapping_sub(1))
                .copied()
                .unwrap_or(e0);
            src[f.0 as usize].push(FaceSrc::New(Origin::FromEdge {
                body: input,
                edge: EdgeId(e as u64),
            }));
        }
    }
    let z = (P3::origin(), V3::zeros(), V3::zeros());
    Ok(Tool {
        body,
        src,
        convex,
        ends: [z, z],
    })
}
