//! A body as bytes and back, exactly ([`crate::Kernel::write_body`] / `read_body`): `cadrs_core`
//! caches built bodies this way and peers exchange them, and names index faces, edges and
//! vertices, so everything keeps its order and every number its bits.
//!
//! Layout (little-endian): the magic `CADRSNB1`, then the counts of vertices, edges, faces,
//! shells and solids (u32), then each list in order:
//! - vertex: x, y, z (f64);
//! - edge: curve, t0, t1, v0, v1 (u32), degenerate (u8);
//! - face: surface, sense (u8), loop count, per loop its coedge count and per coedge edge (u32),
//!   fwd (u8) and p-curve;
//! - shell: face count, faces (u32), closed (u8); solid: shell count, shells (u32);
//! - only when the body has wires or points (Phase 1b; bodies without them keep the layout
//!   before): the wire count, per wire its edge count and per edge the edge (u32) and its
//!   direction (u8); then the point count and the points' vertices (u32).
//!
//! A curve is a tag (0 line, 1 circle, 2 ellipse, 3 NURBS) and its fields; a surface a tag
//! (0 plane, 1 cylinder, 2 cone, 3 sphere, 4 torus, 5 revolution, 6 extrusion, 7 NURBS), a frame
//! (origin, x, y, z) where it has one, and its fields. NURBS store degree(s), knots and
//! homogeneous control points.

use std::sync::Arc;

use super::curve::Curve;
use super::math::*;
use super::nurbs::{H, NurbsCurve, NurbsSurface};
use super::rolling::{RollingBall, Toward};
use super::surface::Surface;
use super::topo::*;

const MAGIC: &[u8; 8] = b"CADRSNB1";
/// The same with a tolerance after each vertex and edge (written only when some entity has more
/// than [`TOL_MIN`], so exact bodies keep the first layout).
const MAGIC2: &[u8; 8] = b"CADRSNB2";

pub(super) struct W(pub(super) Vec<u8>);

impl W {
    pub(super) fn u8(&mut self, x: u8) {
        self.0.push(x);
    }
    pub(super) fn u32(&mut self, x: usize) {
        self.0.extend_from_slice(&(x as u32).to_le_bytes());
    }
    pub(super) fn f(&mut self, x: f64) {
        self.0.extend_from_slice(&x.to_le_bytes());
    }
    pub(super) fn fs(&mut self, x: &[f64]) {
        x.iter().for_each(|&x| self.f(x));
    }
    pub(super) fn p(&mut self, p: &P3) {
        self.f(p.x);
        self.f(p.y);
        self.f(p.z);
    }
    pub(super) fn v(&mut self, v: &V3) {
        self.f(v.x);
        self.f(v.y);
        self.f(v.z);
    }
    pub(super) fn h(&mut self, h: &H) {
        for k in 0..4 {
            self.f(h[k]);
        }
    }
    pub(super) fn frame(&mut self, f: &Frame) {
        self.p(&f.o);
        self.v(&f.x);
        self.v(&f.y);
        self.v(&f.z);
    }
    pub(super) fn knots(&mut self, k: &[f64]) {
        self.u32(k.len());
        for x in k {
            self.f(*x);
        }
    }
    pub(super) fn curve(&mut self, c: &Curve) {
        match c {
            Curve::Line { o, d } => {
                self.u8(0);
                self.p(o);
                self.v(d);
            }
            Curve::Circle { c, x, y, r } => {
                self.u8(1);
                self.p(c);
                self.v(x);
                self.v(y);
                self.f(*r);
            }
            Curve::Ellipse { c, x, y, a, b } => {
                self.u8(2);
                self.p(c);
                self.v(x);
                self.v(y);
                self.f(*a);
                self.f(*b);
            }
            Curve::Nurbs(n) => {
                self.u8(3);
                self.u32(n.degree);
                self.knots(&n.knots);
                self.u32(n.cps.len());
                for h in &n.cps {
                    self.h(h);
                }
            }
        }
    }
    pub(super) fn surface(&mut self, s: &Surface) {
        match s {
            Surface::Plane { f } => {
                self.u8(0);
                self.frame(f);
            }
            Surface::Cylinder { f, r } => {
                self.u8(1);
                self.frame(f);
                self.f(*r);
            }
            Surface::Cone { f, r, a } => {
                self.u8(2);
                self.frame(f);
                self.f(*r);
                self.f(*a);
            }
            Surface::Sphere { f, r } => {
                self.u8(3);
                self.frame(f);
                self.f(*r);
            }
            Surface::Torus { f, rmaj, rmin } => {
                self.u8(4);
                self.frame(f);
                self.f(*rmaj);
                self.f(*rmin);
            }
            Surface::Revolution { f, m } => {
                self.u8(5);
                self.frame(f);
                self.curve(m);
            }
            Surface::Extrusion { c, d } => {
                self.u8(6);
                self.curve(c);
                self.v(d);
            }
            Surface::Nurbs(n) => {
                self.u8(7);
                self.u32(n.du);
                self.u32(n.dv);
                self.knots(&n.ku);
                self.knots(&n.kv);
                self.u32(n.cps.len());
                self.u32(n.cps.first().map_or(0, |r| r.len()));
                for row in &n.cps {
                    for h in row {
                        self.h(h);
                    }
                }
            }
            // (Kept as its B-spline: a file has the sheet without its body and motion.)
            Surface::Swept(_) => self.surface(&s.as_spline(None)),
            Surface::RollingBall(b) => {
                self.u8(8);
                self.curve(b.spine());
                self.f(b.r());
                for to in b.to() {
                    match to {
                        Toward::Fixed(n) => {
                            self.u8(0);
                            self.v(n);
                        }
                        Toward::Axis { o, z, away } => {
                            self.u8(1);
                            self.p(o);
                            self.v(z);
                            self.u8(u8::from(*away));
                        }
                    }
                }
            }
        }
    }
}

/// The body as bytes.
pub fn write(b: &Body) -> Vec<u8> {
    let tols = b.verts.iter().any(|v| v.tol > TOL_MIN) || b.edges.iter().any(|e| e.tol > TOL_MIN);
    let mut w = W(if tols { MAGIC2 } else { MAGIC }.to_vec());
    for n in [
        b.verts.len(),
        b.edges.len(),
        b.faces.len(),
        b.shells.len(),
        b.solids.len(),
    ] {
        w.u32(n);
    }
    for v in &b.verts {
        w.p(&v.p);
        if tols {
            w.f(v.tol);
        }
    }
    for e in &b.edges {
        w.curve(&e.curve);
        w.f(e.t[0]);
        w.f(e.t[1]);
        w.u32(e.v[0]);
        w.u32(e.v[1]);
        w.u8(e.degenerate as u8);
        if tols {
            w.f(e.tol);
        }
    }
    for f in &b.faces {
        w.surface(&f.surf);
        w.u8(f.sense as u8);
        w.u32(f.loops.len());
        for l in &f.loops {
            w.u32(l.len());
            for c in l {
                w.u32(c.edge);
                w.u8(c.fwd as u8);
                w.curve(&c.pc);
            }
        }
    }
    for s in &b.shells {
        w.u32(s.faces.len());
        for &f in &s.faces {
            w.u32(f);
        }
        w.u8(s.closed as u8);
    }
    for s in &b.solids {
        w.u32(s.shells.len());
        for &x in &s.shells {
            w.u32(x);
        }
    }
    if !b.wires.is_empty() || !b.points.is_empty() {
        w.u32(b.wires.len());
        for wire in &b.wires {
            w.u32(wire.edges.len());
            for &(e, fwd) in &wire.edges {
                w.u32(e);
                w.u8(fwd as u8);
            }
        }
        w.u32(b.points.len());
        for &v in &b.points {
            w.u32(v);
        }
    }
    w.0
}

pub(super) struct Rd<'a> {
    pub(super) b: &'a [u8],
    pub(super) i: usize,
}

pub(super) type Res<T> = Result<T, String>;

impl<'a> Rd<'a> {
    pub(super) fn take(&mut self, n: usize) -> Res<&'a [u8]> {
        let s = self
            .b
            .get(self.i..self.i + n)
            .ok_or("the body data is cut short")?;
        self.i += n;
        Ok(s)
    }
    pub(super) fn u8(&mut self) -> Res<u8> {
        Ok(self.take(1)?[0])
    }
    pub(super) fn bool(&mut self) -> Res<bool> {
        Ok(self.u8()? != 0)
    }
    pub(super) fn u32(&mut self) -> Res<usize> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    }
    /// A count, checked against the bytes left (each item at least `min` bytes).
    pub(super) fn count(&mut self, min: usize) -> Res<usize> {
        let n = self.u32()?;
        if n.saturating_mul(min) > self.b.len() - self.i {
            return Err("a count runs past the end of the body data".into());
        }
        Ok(n)
    }
    pub(super) fn f(&mut self) -> Res<f64> {
        let b = self.take(8)?;
        Ok(f64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }
    pub(super) fn p(&mut self) -> Res<P3> {
        Ok(P3::new(self.f()?, self.f()?, self.f()?))
    }
    pub(super) fn v(&mut self) -> Res<V3> {
        Ok(V3::new(self.f()?, self.f()?, self.f()?))
    }
    pub(super) fn h(&mut self) -> Res<H> {
        Ok(H::new(self.f()?, self.f()?, self.f()?, self.f()?))
    }
    pub(super) fn frame(&mut self) -> Res<Frame> {
        Ok(Frame {
            o: self.p()?,
            x: self.v()?,
            y: self.v()?,
            z: self.v()?,
        })
    }
    pub(super) fn knots(&mut self) -> Res<Vec<f64>> {
        let n = self.count(8)?;
        (0..n).map(|_| self.f()).collect()
    }
    pub(super) fn curve(&mut self) -> Res<Curve> {
        Ok(match self.u8()? {
            0 => Curve::Line {
                o: self.p()?,
                d: self.v()?,
            },
            1 => Curve::Circle {
                c: self.p()?,
                x: self.v()?,
                y: self.v()?,
                r: self.f()?,
            },
            2 => Curve::Ellipse {
                c: self.p()?,
                x: self.v()?,
                y: self.v()?,
                a: self.f()?,
                b: self.f()?,
            },
            3 => {
                let degree = self.u32()?;
                let knots = self.knots()?;
                let n = self.count(32)?;
                let cps = (0..n).map(|_| self.h()).collect::<Res<Vec<_>>>()?;
                Curve::Nurbs(Arc::new(
                    NurbsCurve::new(degree, knots, cps)
                        .map_err(|e| format!("a NURBS curve: {}", e.message()))?,
                ))
            }
            t => return Err(format!("unknown curve tag {t}")),
        })
    }
    pub(super) fn surface(&mut self) -> Res<Surface> {
        Ok(match self.u8()? {
            0 => Surface::Plane { f: self.frame()? },
            1 => Surface::Cylinder {
                f: self.frame()?,
                r: self.f()?,
            },
            2 => Surface::Cone {
                f: self.frame()?,
                r: self.f()?,
                a: self.f()?,
            },
            3 => Surface::Sphere {
                f: self.frame()?,
                r: self.f()?,
            },
            4 => Surface::Torus {
                f: self.frame()?,
                rmaj: self.f()?,
                rmin: self.f()?,
            },
            5 => Surface::Revolution {
                f: self.frame()?,
                m: self.curve()?,
            },
            6 => Surface::Extrusion {
                c: self.curve()?,
                d: self.v()?,
            },
            7 => {
                let (du, dv) = (self.u32()?, self.u32()?);
                let (ku, kv) = (self.knots()?, self.knots()?);
                let (nu, nv) = (self.count(1)?, self.count(1)?);
                if nu.saturating_mul(nv).saturating_mul(32) > self.b.len() - self.i {
                    return Err("a NURBS surface runs past the end of the body data".into());
                }
                let mut cps = Vec::with_capacity(nu);
                for _ in 0..nu {
                    cps.push((0..nv).map(|_| self.h()).collect::<Res<Vec<_>>>()?);
                }
                Surface::Nurbs(Arc::new(
                    NurbsSurface::new(du, dv, ku, kv, cps)
                        .map_err(|e| format!("a NURBS surface: {}", e.message()))?,
                ))
            }
            8 => {
                let (spine, r) = (self.curve()?, self.f()?);
                let mut to = || -> Res<Toward> {
                    Ok(match self.u8()? {
                        0 => Toward::Fixed(self.v()?),
                        1 => Toward::Axis {
                            o: self.p()?,
                            z: self.v()?,
                            away: self.u8()? != 0,
                        },
                        k => return Err(format!("unknown rolling-ball contact kind {k}")),
                    })
                };
                let to = [to()?, to()?];
                Surface::RollingBall(Arc::new(
                    RollingBall::read(spine, to, r).map_err(String::from)?,
                ))
            }
            t => return Err(format!("unknown surface tag {t}")),
        })
    }
}

/// A body from bytes written by [`write()`].
pub fn read(bytes: &[u8]) -> Result<Body, String> {
    if bytes.len() < 28 || (&bytes[..8] != MAGIC && &bytes[..8] != MAGIC2) {
        return Err("not a native kernel body".into());
    }
    let mut r = Rd { b: bytes, i: 8 };
    let (nv, ne, nf, ns, nso) = (
        r.count(24)?,
        r.count(30)?,
        r.count(6)?,
        r.count(5)?,
        r.count(4)?,
    );
    let mut b = Body::default();
    let tols = &bytes[..8] == MAGIC2;
    for _ in 0..nv {
        let p = r.p()?;
        let tol = if tols { r.f()? } else { TOL_MIN };
        b.verts.push(Vertex { p, tol });
    }
    for _ in 0..ne {
        let curve = r.curve()?;
        let t = [r.f()?, r.f()?];
        let v = [r.u32()?, r.u32()?];
        if v[0] >= nv || v[1] >= nv {
            return Err("an edge's vertex is out of range".into());
        }
        let degenerate = r.bool()?;
        let tol = if tols { r.f()? } else { TOL_MIN };
        b.edges.push(Edge {
            curve,
            t,
            v,
            degenerate,
            tol,
        });
    }
    for _ in 0..nf {
        let surf = r.surface()?;
        let sense = r.bool()?;
        let nl = r.count(4)?;
        let mut loops = Vec::with_capacity(nl);
        for _ in 0..nl {
            let nc = r.count(6)?;
            let mut l = Vec::with_capacity(nc);
            for _ in 0..nc {
                let edge = r.u32()?;
                if edge >= ne {
                    return Err("a coedge's edge is out of range".into());
                }
                l.push(Coedge {
                    edge,
                    fwd: r.bool()?,
                    pc: r.curve()?,
                });
            }
            loops.push(l);
        }
        b.faces.push(Face { surf, sense, loops });
    }
    for _ in 0..ns {
        let n = r.count(4)?;
        let faces = (0..n).map(|_| r.u32()).collect::<Res<Vec<_>>>()?;
        if faces.iter().any(|&f| f >= nf) {
            return Err("a shell's face is out of range".into());
        }
        b.shells.push(Shell {
            faces,
            closed: r.bool()?,
        });
    }
    for _ in 0..nso {
        let n = r.count(4)?;
        let shells = (0..n).map(|_| r.u32()).collect::<Res<Vec<_>>>()?;
        if shells.iter().any(|&s| s >= ns) {
            return Err("a solid's shell is out of range".into());
        }
        b.solids.push(Solid { shells });
    }
    if r.i < bytes.len() {
        // Wires and points.
        for _ in 0..r.count(4)? {
            let n = r.count(5)?;
            let mut wire = Wire::default();
            for _ in 0..n {
                let e = r.u32()?;
                if e >= ne {
                    return Err("a wire's edge is out of range".into());
                }
                wire.edges.push((e, r.bool()?));
            }
            b.wires.push(wire);
        }
        for _ in 0..r.count(4)? {
            let v = r.u32()?;
            if v >= nv {
                return Err("a point's vertex is out of range".into());
            }
            b.points.push(v);
        }
    }
    if r.i != bytes.len() {
        return Err("trailing bytes after the body".into());
    }
    if let Some(why) = b.check_refs().into_iter().next() {
        return Err(why);
    }
    Ok(b)
}
