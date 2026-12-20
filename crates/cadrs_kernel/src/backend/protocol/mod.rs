//! Any B-rep kernel with a [brep-conformance] adapter as a backend: [`ProtocolKernel`] starts the
//! adapter, asks it over stdin and stdout for every solid it makes, and keeps a **mirror** of
//! each in a native session: the STEP file the adapter writes of it, read by cadrs's own reader.
//! The protocol has no ids, no history and no exact geometry but that file, so faces, edges,
//! display, distances and names come from the mirror, and a result's history is worked out from
//! geometry.
//!
//! What the protocol cannot express is [`KernelError::Unsupported`]: the native kernel never
//! stands in for the adapter's in making a solid. `docs/springcraft-backend-feasibility.md` maps
//! every method.
//!
//! Where kernels' conventions differ, the adapter's result follows the protocol's: a blend's
//! chain runs on through kinks up to 5°, a ball rides a rim where a face is narrower than it, a
//! shell's walls meet sharp.
//!
//! [brep-conformance]: https://github.com/springcraft-ai/brep-conformance

mod client;
mod operations;
mod outline;
mod trace;

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use rustc_hash::FxHashMap;
use serde_json::{Value, json};

pub use client::Adapter;
use client::{Failure, Held, Worker};

use crate::native::NativeKernel;
use crate::native::math::{Affine, P3};
use crate::native::tol;
use crate::{BodyClass, BodyId, EdgeId, FaceId, Kernel, KernelError, MassProperties, Result};

/// The environment variable that names the adapter's command ([`ProtocolKernel::from_env`]): the
/// program and its arguments separated by spaces, or a JSON list of strings where one holds a
/// space.
pub const ADAPTER_ENV: &str = "CADRS_KERNEL_ADAPTER";

/// A kernel behind a conformance adapter. See the [module](self).
pub struct ProtocolKernel {
    worker: Arc<Worker>,
    /// Each body as a native one; a body's id is its mirror's.
    mirror: NativeKernel,
    /// The adapter's solid for each body that has one. The others (read from a file, or whose
    /// worker died) are sent when an operation first needs them.
    held: Mutex<FxHashMap<BodyId, Arc<Held>>>,
    /// The mass properties the adapter gave.
    masses: Mutex<FxHashMap<BodyId, MassProperties>>,
}

impl std::fmt::Debug for ProtocolKernel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProtocolKernel")
            .field("worker", &self.worker)
            .finish_non_exhaustive()
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl ProtocolKernel {
    /// Starts the adapter `command` (the program, then its arguments). Every call may take the
    /// protocol's own time limit.
    pub fn open(command: &[String]) -> Result<Self> {
        Self::open_within(command, client::default_limit())
    }

    /// [`Self::open`] with a time limit for each call.
    pub fn open_within(command: &[String], limit: Duration) -> Result<Self> {
        let worker = Worker::open(command, limit)?;
        if !worker.offers("write_step") {
            return Err(KernelError::Unsupported(
                "an adapter without write_step, which cadrs reads its solids by,",
            ));
        }
        Ok(Self {
            worker: Arc::new(worker),
            mirror: NativeKernel::new(),
            held: Mutex::default(),
            masses: Mutex::default(),
        })
    }

    /// The kernel [`ADAPTER_ENV`] names, or `None` where it is unset or empty.
    pub fn from_env() -> Option<Result<Self>> {
        let line = std::env::var(ADAPTER_ENV).ok()?;
        let command = command_of(&line);
        (!matches!(&command, Ok(c) if c.is_empty())).then(|| Self::open(&command?))
    }

    /// What the adapter says of its kernel.
    pub fn adapter(&self) -> &Adapter {
        self.worker.adapter()
    }

    /// The native session that mirrors the adapter's solids, for queries on them.
    pub fn mirror(&self) -> &NativeKernel {
        &self.mirror
    }

    /// A session to run operations in on another thread, as [`NativeKernel::fork`]. It shares the
    /// adapter's worker, which answers one call at a time.
    pub fn fork(&self) -> Self {
        Self {
            worker: self.worker.clone(),
            mirror: self.mirror.fork(),
            held: Mutex::new(lock(&self.held).clone()),
            masses: Mutex::new(lock(&self.masses).clone()),
        }
    }

    /// Takes the bodies a [`Self::fork`] of this session made, as [`NativeKernel::absorb`].
    pub fn absorb(&mut self, fork: Self) {
        self.mirror.absorb(fork.mirror);
        let (held, masses) = (lock(&fork.held), lock(&fork.masses));
        let mirror = &self.mirror;
        let mine = |b: &BodyId| mirror.get(*b).is_ok();
        let mut to = lock(&self.held);
        for (b, h) in held.iter().filter(|(b, _)| mine(b)) {
            to.entry(*b).or_insert_with(|| h.clone());
        }
        let mut to = lock(&self.masses);
        for (b, m) in masses.iter().filter(|(b, _)| mine(b)) {
            to.entry(*b).or_insert(*m);
        }
    }

    /// How far the adapter's geometry may lie from what it should be (mm).
    fn reach(&self) -> f64 {
        tol::ADAPTER_SLACK * self.adapter().tolerance
    }

    // The adapter's solids.

    /// The adapter's solid of `body`, sent to it if it has none.
    fn solid(&self, body: BodyId) -> std::result::Result<Arc<Held>, Failure> {
        let known = lock(&self.held).get(&body).cloned();
        if let Some(h) = known.filter(|h| self.worker.holds(h)) {
            return Ok(h);
        }
        if self.mirror.body_class(body)? != BodyClass::Solid {
            return Err(KernelError::Unsupported("a body that is not a solid").into());
        }
        if !self.worker.offers("read_step") {
            return Err(KernelError::Unsupported(
                "a body the adapter did not make itself (it has no read_step)",
            )
            .into());
        }
        let file = self.mirror.export_step(&[body])?;
        let text = String::from_utf8(file).map_err(|e| KernelError::InvalidInput(e.to_string()))?;
        let made = self
            .worker
            .make("read_step", &[], &|_| json!({"text": text}))?;
        let held = Arc::new(one("read_step", made)?);
        self.agree(body, &held, self.measure("volume", &held)?)?;
        lock(&self.held).insert(body, held.clone());
        Ok(held)
    }

    /// Runs `f` again, once, where the worker died under it in another session's call.
    fn settled<T>(
        &mut self,
        mut f: impl FnMut(&mut Self) -> std::result::Result<T, Failure>,
    ) -> Result<T> {
        let lost = || KernelError::OperationFailed("the adapter keeps stopping".into());
        let first = f(self);
        match if matches!(first, Err(Failure::Stale)) {
            f(self)
        } else {
            first
        } {
            Ok(v) => Ok(v),
            Err(Failure::Kernel(e)) => Err(e),
            Err(Failure::Stale) => Err(lost()),
        }
    }

    /// The adapter's solids that `function` makes of `bodies`.
    fn ask_solids(
        &self,
        function: &'static str,
        bodies: &[BodyId],
        fields: &dyn Fn(&[u64]) -> Value,
    ) -> std::result::Result<Vec<Held>, Failure> {
        if !self.worker.offers(function) {
            return Err(KernelError::Unsupported(function).into());
        }
        let solids = bodies
            .iter()
            .map(|b| self.solid(*b))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let solids: Vec<&Held> = solids.iter().map(Arc::as_ref).collect();
        self.worker.make(function, &solids, fields)
    }

    /// The body `function` makes of `bodies`.
    fn make(
        &mut self,
        function: &'static str,
        bodies: &[BodyId],
        fields: &dyn Fn(&[u64]) -> Value,
    ) -> Result<BodyId> {
        self.settled(|k| {
            let made = k.ask_solids(function, bodies, fields)?;
            k.adopt(one(function, made)?)
        })
    }

    /// The union of the solids `function` makes, one of each request's fields.
    fn make_union(&mut self, function: &'static str, requests: &[Value]) -> Result<BodyId> {
        self.settled(|k| {
            let mut made = requests
                .iter()
                .map(|r| one(function, k.ask_solids(function, &[], &|_| r.clone())?))
                .collect::<std::result::Result<Vec<_>, Failure>>()?;
            if made.len() > 1 {
                let all: Vec<&Held> = made.iter().collect();
                let united = k
                    .worker
                    .make("union_all", &all, &|s| json!({"solids": s}))?;
                made = united;
            }
            k.adopt(one(function, made)?)
        })
    }

    /// A body of the adapter's solid: its STEP file read into the mirror, and held to what the
    /// adapter measures of it.
    fn adopt(&mut self, held: Held) -> std::result::Result<BodyId, Failure> {
        let volume = self.measure("volume", &held)?;
        if volume == Some(0.0) {
            return Err(KernelError::EmptyResult("the result is empty".into()).into());
        }
        let file = self
            .worker
            .call("write_step", &[&held], &|s| json!({"s": s[0]}))?;
        let text = file.as_str().unwrap_or_default();
        let parts = self.mirror.import_step(text.as_bytes())?;
        let body = match parts[..] {
            [] => return Err(misread("its file holds no solid").into()),
            [body] => body,
            _ => {
                let all = self.mirror.compound(&parts);
                for p in parts {
                    self.mirror.release(p);
                }
                all?.bodies[0]
            }
        };
        if let Err(e) = self
            .sound(body)
            .map_err(Failure::from)
            .and_then(|()| self.agree(body, &held, volume))
        {
            self.mirror.release(body);
            return Err(e);
        }
        lock(&self.held).insert(body, Arc::new(held));
        Ok(body)
    }

    /// Whether a mirror is a valid solid.
    fn sound(&self, body: BodyId) -> Result<()> {
        if self.mirror.body_class(body)? != BodyClass::Solid {
            return Err(misread("its file holds faces that close no solid"));
        }
        match self.mirror.get(body)?.check().first() {
            None => Ok(()),
            Some(why) => Err(misread(why)),
        }
    }

    /// Whether a body and the adapter's solid measure the same, to the bounds the protocol's
    /// contract holds a measured volume and area to.
    fn agree(
        &self,
        body: BodyId,
        held: &Held,
        volume: Option<f64>,
    ) -> std::result::Result<(), Failure> {
        let own = self.mirror.mass_properties(body)?;
        let off = |what: &str, theirs: f64, ours: f64, bound: f64| {
            // (Written so that a NaN disagrees.)
            if (theirs - ours).abs() <= bound {
                return Ok(());
            }
            Err(misread(&format!(
                "the adapter's {what} is {theirs}, the file's {ours}"
            )))
        };
        if let Some(v) = volume {
            let bound = self.reach() * own.surface_area + tol::REL * own.volume;
            off("volume", v, own.volume, bound)?;
        }
        if let Some(a) = self.measure("area", held)? {
            off(
                "area",
                a,
                own.surface_area,
                tol::REL_POINT * own.surface_area,
            )?;
        }
        Ok(())
    }

    /// A number `function` gives of a solid, where the adapter offers it.
    fn measure(
        &self,
        function: &'static str,
        held: &Held,
    ) -> std::result::Result<Option<f64>, Failure> {
        if !self.worker.offers(function) {
            return Ok(None);
        }
        let v = self
            .worker
            .call(function, &[held], &|s| json!({"s": s[0]}))?;
        match v.as_f64() {
            Some(x) => Ok(Some(x)),
            None => Err(KernelError::OperationFailed(format!("{function}: no number: {v}")).into()),
        }
    }

    /// The adapter's answer about `bodies`, or `None` where it doesn't offer `function` or holds
    /// no solid of one of them (or its worker stopped over the question): the mirror answers
    /// then.
    fn consult(
        &self,
        function: &'static str,
        bodies: &[BodyId],
        fields: &dyn Fn(&[u64]) -> Value,
    ) -> Result<Option<Value>> {
        if !self.worker.offers(function) {
            return Ok(None);
        }
        let solids: Option<Vec<Arc<Held>>> = {
            let held = lock(&self.held);
            bodies.iter().map(|b| held.get(b).cloned()).collect()
        };
        let Some(solids) = solids else {
            return Ok(None);
        };
        let solids: Vec<&Held> = solids.iter().map(Arc::as_ref).collect();
        match self.worker.call(function, &solids, fields) {
            Ok(v) => Ok(Some(v)),
            Err(Failure::Stale | Failure::Kernel(KernelError::Unsupported(_))) => Ok(None),
            Err(Failure::Kernel(_)) if !solids.iter().all(|h| self.worker.holds(h)) => Ok(None),
            Err(Failure::Kernel(e)) => Err(e),
        }
    }

    /// Gives `to` the adapter's solid of `from`, whose mirror it is a copy of.
    fn share(&self, from: BodyId, to: BodyId) {
        let mut held = lock(&self.held);
        if let Some(h) = held.get(&from).cloned() {
            held.insert(to, h);
        }
    }

    // Naming edges and faces by points.

    /// A point inside a face of a body.
    fn face_point(&self, body: BodyId, face: FaceId) -> Result<[f64; 3]> {
        let e = self.mirror.entry(body)?;
        let f = e
            .body
            .faces
            .get(face.0 as usize)
            .ok_or_else(|| KernelError::InvalidParameter(format!("unknown {face:?}")))?;
        let uv = crate::native::boolean::interior_of_polys(&e.polys()[face.0 as usize])
            .ok_or_else(|| KernelError::InvalidParameter(format!("{face:?} has no inside")))?;
        Ok(outline::at(&f.surf.eval(uv.x, uv.y)))
    }

    fn face_points(&self, body: BodyId, faces: &[FaceId]) -> Result<Vec<[f64; 3]>> {
        faces.iter().map(|f| self.face_point(body, *f)).collect()
    }

    /// The edges' tangent chains: the edges the adapter's blends of them run along.
    fn chains(&self, body: BodyId, edges: &[EdgeId]) -> Result<Vec<Vec<EdgeId>>> {
        edges
            .iter()
            .map(|e| self.mirror.tangent_chain(body, *e))
            .collect()
    }
}

/// The command a line names.
fn command_of(line: &str) -> Result<Vec<String>> {
    if line.trim_start().starts_with('[') {
        return serde_json::from_str(line)
            .map_err(|e| KernelError::InvalidParameter(format!("{ADAPTER_ENV}: {e}")));
    }
    Ok(line.split_whitespace().map(str::to_owned).collect())
}

fn misread(why: &str) -> KernelError {
    KernelError::InvalidResult {
        op: "adapter",
        why: format!("the adapter's solid could not be read back: {why}"),
    }
}

fn one(function: &str, made: Vec<Held>) -> std::result::Result<Held, Failure> {
    match <[Held; 1]>::try_from(made) {
        Ok([h]) => Ok(h),
        Err(all) => Err(KernelError::OperationFailed(format!(
            "{function}: the adapter made {} solids",
            all.len()
        ))
        .into()),
    }
}

/// The rows `[M | t]` of a map.
fn rows(m: &Affine) -> Value {
    json!([0, 1, 2].map(|i| [m.m[(i, 0)], m.m[(i, 1)], m.m[(i, 2)], m.t[i]]))
}

fn point(v: &Value) -> Option<P3> {
    let c: Vec<f64> = v.as_array()?.iter().filter_map(Value::as_f64).collect();
    matches!(c[..], [_, _, _]).then(|| P3::new(c[0], c[1], c[2]))
}
