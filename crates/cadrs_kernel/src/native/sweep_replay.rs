//! `CADRS_SWEEP_REPLAY=<file>`: a contact set and its crossings' starts written out the first
//! time and read back after, bit for bit, so that a run goes on from the trim: on the boat the
//! stages before it are nine tenths of the time. For looking at the trim only: the file says
//! nothing of the body, the motion or the code it is of.

use super::super::bodyio::{Rd, Res, W};
use super::super::surface::Surface;
use super::super::topo::Body;
use super::contact::Own;
use super::cross::Start;
use super::*;

/// What the stages before the trim leave it.
pub(super) struct Before {
    /// The body as it was cut for its contacts, and the face and edge each face of it is of.
    pub cut: Body,
    pub from: Vec<(usize, usize)>,
    pub shell: Body,
    pub own: Vec<Own>,
    pub unburied: usize,
}

fn body(w: &mut W, b: &Body) {
    let bytes = super::super::bodyio::write(b);
    w.u32(bytes.len());
    w.0.extend(bytes);
}

fn body_of(r: &mut Rd) -> Res<Body> {
    let n = r.u32()?;
    super::super::bodyio::read(r.take(n)?)
}

fn own(w: &mut W, o: &Own) {
    match o {
        Own::Edge(e) => {
            w.u8(0);
            w.u32(*e);
        }
        Own::Face(f) => {
            w.u8(1);
            w.u32(*f);
        }
        Own::At(t, f) => {
            w.u8(2);
            w.f(*t);
            w.u32(*f);
        }
        Own::Solved { face, seeds, span } => {
            w.u8(3);
            w.u32(*face);
            w.u32(seeds.len());
            for (q, t) in seeds {
                w.fs(&[q.x, q.y, *t]);
            }
            w.fs(&[span.x, span.y]);
        }
        Own::Chord { face, span, warp } => {
            w.u8(4);
            w.u32(*face);
            w.fs(span);
            w.u8(warp[0] as u8);
            w.u8(warp[1] as u8);
        }
        Own::Tilt(t) => {
            w.u8(5);
            t.write(w);
        }
    }
}

fn own_of(r: &mut Rd) -> Res<Own> {
    Ok(match r.u8()? {
        0 => Own::Edge(r.u32()?),
        1 => Own::Face(r.u32()?),
        2 => Own::At(r.f()?, r.u32()?),
        3 => {
            let face = r.u32()?;
            let n = r.u32()?;
            let seeds = (0..n)
                .map(|_| Ok((P2::new(r.f()?, r.f()?), r.f()?)))
                .collect::<Res<_>>()?;
            let span = V2::new(r.f()?, r.f()?);
            Own::Solved { face, seeds, span }
        }
        4 => Own::Chord {
            face: r.u32()?,
            span: [r.f()?, r.f()?],
            warp: [r.bool()?, r.bool()?],
        },
        5 => Own::Tilt(Box::new(super::contact::tilt::Tilt::read(r)?)),
        k => return Err(format!("unknown maker {k}")),
    })
}

impl Before {
    pub(super) fn write(&self, file: &str) -> Result<(), String> {
        let mut w = W(Vec::new());
        body(&mut w, &self.cut);
        w.u32(self.from.len());
        for &(f, e) in &self.from {
            w.u32(f);
            w.u32(e);
        }
        // (A body's bytes have a sheet of the sweep as its B-spline: those by themselves.)
        let mut plain = self.shell.clone();
        for f in &mut plain.faces {
            if matches!(f.surf, Surface::Swept(_)) {
                f.surf = Surface::Plane {
                    f: super::super::math::Frame {
                        o: P3::origin(),
                        x: V3::x(),
                        y: V3::y(),
                        z: V3::z(),
                    },
                };
            }
        }
        body(&mut w, &plain);
        for f in &self.shell.faces {
            match &f.surf {
                Surface::Swept(s) => {
                    w.u8(1);
                    s.write(&mut w);
                }
                _ => w.u8(0),
            }
        }
        w.u32(self.own.len());
        for o in &self.own {
            own(&mut w, o);
        }
        w.u32(self.unburied);
        std::fs::write(file, w.0).map_err(|e| format!("{file}: {e}"))
    }

    pub(super) fn read(file: &str, steps: &[crate::RigidStep]) -> Option<Res<Self>> {
        let bytes = std::fs::read(file).ok()?;
        let steps: std::sync::Arc<[crate::RigidStep]> = steps.into();
        let mut r = Rd { b: &bytes, i: 0 };
        Some((|| {
            let cut = body_of(&mut r)?;
            let n = r.u32()?;
            let from = (0..n)
                .map(|_| Ok((r.u32()?, r.u32()?)))
                .collect::<Res<_>>()?;
            let mut shell = body_of(&mut r)?;
            for f in &mut shell.faces {
                if r.bool()? {
                    let s = super::super::sweep_sheet::Swept::read(&mut r, &steps)?;
                    f.surf = Surface::Swept(std::sync::Arc::new(s));
                }
            }
            let n = r.u32()?;
            let own = (0..n).map(|_| own_of(&mut r)).collect::<Res<_>>()?;
            Ok(Self {
                cut,
                from,
                shell,
                own,
                unburied: r.u32()?,
            })
        })())
    }
}

pub(super) fn write_starts(file: &str, starts: &[Vec<Start>]) -> Result<(), String> {
    let mut w = W(Vec::new());
    w.u32(starts.len());
    for s in starts {
        w.u32(s.len());
        for (at, g, qf, qg, p) in s {
            w.u32(*g);
            w.fs(&[at.x, at.y, qf.x, qf.y, qg.x, qg.y, p.x, p.y, p.z]);
        }
    }
    std::fs::write(file, w.0).map_err(|e| format!("{file}: {e}"))
}

pub(super) fn read_starts(file: &str) -> Option<Vec<Vec<Start>>> {
    let bytes = std::fs::read(file).ok()?;
    let mut r = Rd { b: &bytes, i: 0 };
    let mut read = || -> Res<Vec<Vec<Start>>> {
        (0..r.u32()?)
            .map(|_| {
                (0..r.u32()?)
                    .map(|_| {
                        let g = r.u32()?;
                        let at = P2::new(r.f()?, r.f()?);
                        let qf = P2::new(r.f()?, r.f()?);
                        let qg = P2::new(r.f()?, r.f()?);
                        Ok((at, g, qf, qg, P3::new(r.f()?, r.f()?, r.f()?)))
                    })
                    .collect()
            })
            .collect()
    };
    read().ok()
}
