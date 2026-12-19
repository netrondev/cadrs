//! [`CadrtKernel`]: the [`Kernel`] trait answered by cadrt, a separate program.
//!
//! cadrt (github.com/rvdende/cadrt) is a B-rep kernel written in Rattle. cadrs shares no code with
//! it: it starts cadrt's `serve` program and speaks the protocol of cadrt's `docs/PROTOCOL.md`
//! over its standard input and output, one request per line. Bodies live in that process; a
//! [`BodyId`] is the handle it gave.
//!
//! The program is `$CADRT` when that is set, else `cadrt-serve` on the `PATH`. Operations the
//! protocol has no request for, and requests cadrt answers `no unsupported`, are
//! [`KernelError::Unsupported`].

use std::sync::{Arc, Mutex, MutexGuard};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use nalgebra::{Matrix3, Point2, Point3, Unit, Vector3};

use crate::*;

/// The protocol version this client speaks (`hello`'s reply).
const PROTOCOL: &str = "1";

struct Link {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Drop for Link {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A kernel session on a cadrt process. Its [`Self::fork`]s share the process, and so its
/// bodies; requests from several threads take turns.
pub struct CadrtKernel {
    link: Arc<Mutex<std::result::Result<Link, String>>>,
}

impl Default for CadrtKernel {
    fn default() -> Self {
        Self::new()
    }
}

impl CadrtKernel {
    /// Starts cadrt's `serve` program: `$CADRT`, or `cadrt-serve` on the `PATH`. A program that
    /// is missing or speaks another version of the protocol is reported by every operation, as
    /// [`KernelError::OperationFailed`].
    pub fn new() -> Self {
        Self::with_command(Command::new(std::env::var_os("CADRT").unwrap_or_else(|| "cadrt-serve".into())))
    }

    /// [`Self::new`] with the program, its arguments and its environment as `command` has them.
    pub fn with_command(mut command: Command) -> Self {
        let program = command.get_program().to_string_lossy().into_owned();
        let link = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| format!("cadrt ({program}) could not be started: {e}"))
            .and_then(|mut child| {
                let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
                    return Err("cadrt's standard input or output is missing".to_string());
                };
                Ok(Link { child, input, output: BufReader::new(output) })
            });
        let k = CadrtKernel { link: Arc::new(Mutex::new(link)) };
        let hello = k.ask("hello", "hello".to_string());
        let wanted = format!("cadrt {PROTOCOL}");
        match hello {
            Ok(r) if r.head == wanted => {}
            Ok(r) => k.fail(format!("cadrt says `{}`, not `{wanted}`", r.head)),
            Err(e) => k.fail(e.to_string()),
        }
        k
    }

    fn fail(&self, why: String) {
        *self.lock() = Err(why);
    }

    fn lock(&self) -> MutexGuard<'_, std::result::Result<Link, String>> {
        self.link.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// A session for another thread on the same process: the same bodies, and the bodies it
    /// makes are this session's too.
    pub fn fork(&self) -> CadrtKernel {
        CadrtKernel { link: Arc::clone(&self.link) }
    }

    /// Takes back what a [`Self::fork`] made: nothing to do, as they share the process.
    pub fn absorb(&mut self, fork: CadrtKernel) {
        drop(fork);
    }

    /// [`Kernel::joins`] (cadrt keeps no unions for a later Add, so every run is one run).
    pub fn joins_once(&mut self, a: BodyId, b: BodyId) -> Result<bool> {
        self.joins(a, b)
    }

    /// [`Kernel::overlaps`], like [`Self::joins_once`].
    pub fn overlaps_once(&mut self, a: BodyId, b: BodyId) -> Result<bool> {
        self.overlaps(a, b)
    }

    /// Whether cutting `b` from `a` takes any of it: whether they overlap.
    pub fn cut_reaches(&mut self, a: BodyId, b: BodyId) -> Result<bool> {
        self.overlaps(a, b)
    }

    /// [`Kernel::simplify`]; cadrt has no Fusion 360 way of merging faces of its own.
    pub fn simplify_as_fusion(&mut self, body: BodyId) -> Result<OpResult> {
        self.simplify(body)
    }

    /// Sends one request and reads its reply.
    fn ask(&self, op: &'static str, request: String) -> Result<Reply> {
        let mut guard = self.lock();
        let link = guard.as_mut().map_err(|why| KernelError::OperationFailed(why.clone()))?;
        let lost = |e: std::io::Error| KernelError::OperationFailed(format!("cadrt was lost: {e}"));
        writeln!(link.input, "{request}").map_err(lost)?;
        link.input.flush().map_err(lost)?;
        let mut head = String::new();
        if link.output.read_line(&mut head).map_err(lost)? == 0 {
            drop(guard);
            self.fail("cadrt stopped".to_string());
            return Err(KernelError::OperationFailed("cadrt stopped".to_string()));
        }
        let head = head.trim_end().to_string();
        if let Some(rest) = head.strip_prefix("no ") {
            let (kind, why) = rest.split_once(' ').unwrap_or((rest, ""));
            let why = why.to_string();
            return Err(match kind {
                "unsupported" => KernelError::Unsupported(op),
                "invalid" => KernelError::InvalidParameter(why),
                "failed" => KernelError::OperationFailed(why),
                _ => KernelError::InvalidInput(format!("cadrt refused the request {op}: {why}")),
            });
        }
        let Some(head) = head.strip_prefix("ok").map(|h| h.trim_start().to_string()) else {
            return Err(KernelError::OperationFailed(format!("cadrt answered `{head}`")));
        };
        Ok(Reply { head, lines: Vec::new() })
    }

    /// [`Self::ask`] for a reply of many lines (`ok N` and N lines).
    fn ask_lines(&self, op: &'static str, request: String) -> Result<Vec<String>> {
        let r = self.ask(op, request)?;
        let n: usize = r.head.parse().map_err(|_| garbled(op))?;
        let mut guard = self.lock();
        let link = guard.as_mut().map_err(|why| KernelError::OperationFailed(why.clone()))?;
        let mut rows = Vec::with_capacity(n);
        for _ in 0..n {
            let mut row = String::new();
            if link.output.read_line(&mut row).map_err(|e| KernelError::OperationFailed(e.to_string()))? == 0 {
                return Err(garbled(op));
            }
            rows.push(row.trim_end().to_string());
        }
        Ok(rows)
    }

    /// A request that makes one body.
    fn made(&self, op: &'static str, request: String) -> Result<OpResult> {
        let id = self.ask(op, request)?.head.parse().map_err(|_| garbled(op))?;
        Ok(OpResult { bodies: vec![BodyId(id)], history: History::default() })
    }
}

struct Reply {
    head: String,
    #[allow(dead_code)]
    lines: Vec<String>,
}

fn garbled(op: &'static str) -> KernelError {
    KernelError::OperationFailed(format!("cadrt's reply to {op} does not parse"))
}

/// The words of a request.
#[derive(Default)]
struct Words(String);

impl Words {
    fn op(op: &str) -> Words {
        Words(op.to_string())
    }
    fn word(mut self, w: impl std::fmt::Display) -> Words {
        self.0.push(' ');
        self.0.push_str(&w.to_string());
        self
    }
    fn real(self, x: f64) -> Words {
        self.word(format!("{:x}", x.to_bits()))
    }
    fn vector(self, v: &Vector3<f64>) -> Words {
        self.real(v.x).real(v.y).real(v.z)
    }
    fn point(self, p: &Point3<f64>) -> Words {
        self.vector(&p.coords)
    }
    fn frame(self, o: &Point3<f64>, z: &Vector3<f64>, x: &Vector3<f64>) -> Words {
        self.point(o).vector(z).vector(x)
    }
    fn body(self, b: BodyId) -> Words {
        self.word(b.0)
    }
    fn ints(self, ids: impl ExactSizeIterator<Item = u64>) -> Words {
        let mut w = self.word(ids.len());
        for i in ids {
            w = w.word(i);
        }
        w
    }
    fn affine(self, m: &Matrix3<f64>, t: &Vector3<f64>) -> Words {
        self.vector(&m.column(0).into()).vector(&m.column(1).into()).vector(&m.column(2).into()).vector(t)
    }
    fn wire(self, plane: &Plane, origin: &Point3<f64>, regions: &[Region]) -> Result<Words> {
        let loops: Vec<&Loop> = regions.iter().flat_map(|r| std::iter::once(&r.outer).chain(&r.holes)).collect();
        if loops.is_empty() {
            return Err(KernelError::InvalidProfile("the profile has no regions".to_string()));
        }
        let mut w = self.frame(origin, &plane.normal, &plane.x_dir).word(loops.len());
        for l in loops {
            w = w.word(l.curves.len());
            for c in &l.curves {
                w = piece(w, c)?;
            }
        }
        Ok(w)
    }
}

fn piece(w: Words, c: &Curve2) -> Result<Words> {
    let at = |w: Words, p: &Point2<f64>| w.real(p.x).real(p.y);
    Ok(match c {
        Curve2::Line { a, b, .. } => at(at(w.word("L"), a), b),
        Curve2::Arc { center, radius, start_angle, sweep, .. } => {
            at(w.word("A"), center).real(*radius).real(*start_angle).real(*sweep)
        }
        Curve2::Circle { center, radius, .. } => {
            at(w.word("A"), center).real(*radius).real(0.0).real(std::f64::consts::TAU)
        }
        Curve2::Ellipse { center, major_radius, minor_radius, rotation, .. } if *rotation == 0.0 => {
            at(w.word("E"), center).real(*major_radius).real(*minor_radius).real(0.0).real(std::f64::consts::TAU)
        }
        Curve2::EllipseArc { center, major_radius, minor_radius, rotation, start, sweep, .. } if *rotation == 0.0 => {
            at(w.word("E"), center).real(*major_radius).real(*minor_radius).real(*start).real(*sweep)
        }
        _ => return Err(KernelError::Unsupported("profile curves other than lines, arcs and unturned ellipses")),
    })
}

/// A unit vector square to `d`.
fn square_to(d: &Vector3<f64>) -> Vector3<f64> {
    let least = if d.x.abs() <= d.y.abs() && d.x.abs() <= d.z.abs() {
        Vector3::x()
    } else if d.y.abs() <= d.z.abs() {
        Vector3::y()
    } else {
        Vector3::z()
    };
    d.cross(&least).normalize()
}

fn reals(row: &str, op: &'static str) -> Result<Vec<f64>> {
    row.split(' ')
        .map(|w| u64::from_str_radix(w, 16).map(f64::from_bits).map_err(|_| garbled(op)))
        .collect()
}

fn point(x: &[f64]) -> Point3<f64> {
    Point3::new(x[0], x[1], x[2])
}

fn vector(x: &[f64]) -> Vector3<f64> {
    Vector3::new(x[0], x[1], x[2])
}

fn kind_and_reals<'a>(row: &'a str, op: &'static str, count: usize) -> Result<(&'a str, Vec<f64>, Vec<&'a str>)> {
    let mut words = row.split(' ');
    let kind = words.next().ok_or_else(|| garbled(op))?;
    let rest: Vec<&str> = words.collect();
    if rest.len() < count {
        return Err(garbled(op));
    }
    let x = reals(&rest[..count].join(" "), op)?;
    Ok((kind, x, rest[count..].to_vec()))
}

impl Kernel for CadrtKernel {
    fn name(&self) -> &'static str {
        "cadrt"
    }

    fn extrude(&mut self, profile: &Profile, extent: Extent) -> Result<OpResult> {
        let n = profile.plane.normal.into_inner();
        let (back, depth) = match extent {
            Extent::Blind(d) if d < 0.0 => (-d, -d),
            Extent::Blind(d) => (0.0, d),
            Extent::Symmetric(d) => (d / 2.0, d),
            Extent::TwoSided { forward, backward } => (backward, forward + backward),
        };
        let start = profile.plane.origin - n * back;
        let w = Words::op("extrude").wire(&profile.plane, &start, &profile.regions)?.vector(&(n * depth));
        self.made("extrude", w.0)
    }

    fn revolve(&mut self, profile: &Profile, axis: Axis, angle: f64) -> Result<OpResult> {
        let z = axis.dir.into_inner();
        let w = Words::op("revolve")
            .wire(&profile.plane, &profile.plane.origin, &profile.regions)?
            .frame(&axis.origin, &z, &square_to(&z))
            .real(angle);
        self.made("revolve", w.0)
    }

    fn screw(&mut self, profile: &Profile, spec: &ScrewSpec) -> Result<OpResult> {
        let z = spec.axis.dir.into_inner();
        let w = Words::op("screw")
            .wire(&profile.plane, &profile.plane.origin, &profile.regions)?
            .frame(&spec.axis.origin, &z, &square_to(&z))
            .real(spec.rise)
            .real(spec.angle);
        self.made("screw", w.0)
    }

    fn primitive(&mut self, p: &Primitive) -> Result<OpResult> {
        let w = match p {
            Primitive::Box { min, max } => {
                let s = max - min;
                Words::op("block").frame(min, &Vector3::z(), &Vector3::x()).real(s.x).real(s.y).real(s.z)
            }
            Primitive::Cylinder { base, axis, radius, height } => {
                Words::op("cylinder").frame(base, axis, &square_to(axis)).real(*radius).real(*height)
            }
            Primitive::Cone { base, axis, base_radius, top_radius, height } => Words::op("cone")
                .frame(base, axis, &square_to(axis))
                .real(*base_radius)
                .real(*top_radius)
                .real(*height),
            Primitive::Sphere { center, radius, axis, seam } => {
                Words::op("ball").frame(center, axis, seam).real(*radius)
            }
            Primitive::Torus { center, axis, major, minor, spindle } => {
                if minor > major && *spindle == Spindle::Refuse {
                    return Err(KernelError::InvalidParameter(
                        "a torus whose tube is wider than its ring crosses itself".to_string(),
                    ));
                }
                Words::op("torus").frame(center, axis, &square_to(axis)).real(*major).real(*minor)
            }
        };
        self.made("primitive", w.0)
    }

    fn boolean(&mut self, op: BoolOp, target: BodyId, tools: &[BodyId]) -> Result<OpResult> {
        let all = std::iter::once(target).chain(tools.iter().copied()).map(|b| b.0).collect::<Vec<_>>();
        let w = match op {
            BoolOp::Union => Words::op("join").ints(all.into_iter()),
            BoolOp::Intersect => Words::op("common").ints(all.into_iter()),
            BoolOp::Subtract => Words::op("cut").body(target).ints(tools.iter().map(|b| b.0)),
        };
        self.made("boolean", w.0)
    }

    fn transform(&mut self, body: BodyId, transform: &Transform) -> Result<OpResult> {
        let m = transform.rotation.to_rotation_matrix().into_inner();
        self.transform_affine(body, m, transform.translation.vector)
    }

    fn scale(&mut self, body: BodyId, center: Point3<f64>, factor: f64) -> Result<OpResult> {
        self.transform_affine(body, Matrix3::identity() * factor, center.coords * (1.0 - factor))
    }

    fn transform_affine(&mut self, body: BodyId, m: Matrix3<f64>, t: Vector3<f64>) -> Result<OpResult> {
        self.made("transform", Words::op("moved").body(body).affine(&m, &t).0)
    }

    fn fillet(&mut self, body: BodyId, edges: &[EdgeId], radius: f64) -> Result<OpResult> {
        let w = Words::op("fillet").body(body).real(radius).ints(edges.iter().map(|e| e.0));
        self.made("fillet", w.0)
    }

    fn chamfer(&mut self, body: BodyId, edges: &[EdgeId], spec: ChamferSpec) -> Result<OpResult> {
        let (a, b) = match spec {
            ChamferSpec::EqualDistance(d) => (d, d),
            ChamferSpec::TwoDistances(a, b) => (a, b),
            ChamferSpec::DistanceAngle { .. } => return Err(KernelError::Unsupported("a chamfer by a distance and an angle")),
        };
        let widths: Vec<(f64, f64)> = vec![(a, b); edges.len()];
        self.bevel(body, edges, &widths)
    }

    fn chamfer_distances(
        &mut self,
        body: BodyId,
        edges: &[EdgeId],
        distances: &[f64],
        overflow: bool,
    ) -> Result<OpResult> {
        let _ = overflow;
        if distances.len() != edges.len() {
            return Err(KernelError::InvalidParameter("a distance for each edge".to_string()));
        }
        let widths: Vec<(f64, f64)> = distances.iter().map(|&d| (d, d)).collect();
        self.bevel(body, edges, &widths)
    }

    fn shell(&mut self, body: BodyId, remove: &[FaceId], thickness: f64) -> Result<OpResult> {
        let w = Words::op("shell")
            .body(body)
            .real(thickness.abs())
            .word(u8::from(thickness < 0.0))
            .word(0)
            .ints(remove.iter().map(|f| f.0));
        self.made("shell", w.0)
    }

    fn delete_faces(&mut self, body: BodyId, faces: &[FaceId]) -> Result<OpResult> {
        self.made("delete_faces", Words::op("delete").body(body).ints(faces.iter().map(|f| f.0)).0)
    }

    fn draft(&mut self, body: BodyId, spec: &DraftSpec) -> Result<OpResult> {
        let w = Words::op("draft")
            .body(body)
            .real(spec.angle)
            .vector(&spec.pull)
            .point(&spec.neutral)
            .ints(spec.faces.iter().map(|f| f.0));
        self.made("draft", w.0)
    }

    fn offset(&mut self, body: BodyId, spec: &OffsetSpec) -> Result<OpResult> {
        if !spec.faces.is_empty() {
            return Err(KernelError::Unsupported("faces offset by distances of their own"));
        }
        if spec.distance == 0.0 {
            return Err(KernelError::InvalidParameter("an offset of nought".to_string()));
        }
        let op = if spec.distance > 0.0 { "grow" } else { "shrink" };
        let w = Words::op(op).body(body).real(spec.distance.abs()).word(u8::from(spec.sharp));
        self.made("offset", w.0)
    }

    fn release(&mut self, body: BodyId) {
        let _ = self.ask("release", Words::op("free").body(body).0);
    }

    fn faces(&self, body: BodyId) -> Result<Vec<FaceInfo>> {
        let rows = self.ask_lines("faces", Words::op("faces").body(body).0)?;
        rows.iter()
            .enumerate()
            .map(|(i, row)| {
                let (kind, x, _) = kind_and_reals(row, "faces", 17)?;
                let (lo, hi) = (point(&x[1..4]), point(&x[4..7]));
                let (o, z, xd, size) = (point(&x[7..10]), vector(&x[10..13]), vector(&x[13..16]), x[16]);
                let axis = Some(Axis { origin: o, dir: Unit::new_normalize(z) });
                let (kind, plane, axis, radius) = match kind {
                    "plane" => (
                        SurfaceKind::Plane,
                        Some(Plane { origin: o, x_dir: Unit::new_normalize(xd), normal: Unit::new_normalize(z) }),
                        None,
                        None,
                    ),
                    "cylinder" => (SurfaceKind::Cylinder, None, axis, Some(size)),
                    "cone" => (SurfaceKind::Cone, None, axis, None),
                    "sphere" => (SurfaceKind::Sphere, None, axis, Some(size)),
                    "torus" => (SurfaceKind::Torus, None, axis, Some(size)),
                    _ => (SurfaceKind::Other, None, None, None),
                };
                Ok(FaceInfo {
                    id: FaceId(i as u64),
                    kind,
                    plane,
                    area: x[0],
                    center: nalgebra::center(&lo, &hi),
                    axis,
                    radius,
                    fillet_radius: None,
                })
            })
            .collect()
    }

    fn edges(&self, body: BodyId) -> Result<Vec<EdgeInfo>> {
        let rows = self.ask_lines("edges", Words::op("edges").body(body).0)?;
        rows.iter()
            .enumerate()
            .map(|(i, row)| {
                let (kind, x, rest) = kind_and_reals(row, "edges", 9)?;
                let face = |k: usize| -> Result<FaceId> {
                    rest.get(k).and_then(|w| w.parse().ok()).map(FaceId).ok_or_else(|| garbled("edges"))
                };
                let (start, mid, end) = (point(&x[0..3]), point(&x[3..6]), point(&x[6..9]));
                let curve = match kind {
                    "line" => CurveKind::Line,
                    "circle" => CurveKind::Circle,
                    "ellipse" => CurveKind::Ellipse,
                    _ => CurveKind::Other,
                };
                let line = curve == CurveKind::Line;
                let along = (end - start).try_normalize(0.0).unwrap_or_else(Vector3::zeros);
                Ok(EdgeInfo {
                    id: EdgeId(i as u64),
                    faces: [Some(face(0)?), Some(face(1)?)],
                    length: if line { (end - start).norm() } else { 0.0 },
                    curve,
                    start,
                    end,
                    mid,
                    start_tangent: if line { along } else { Vector3::zeros() },
                    end_tangent: if line { along } else { Vector3::zeros() },
                    circle: None,
                    ellipse: None,
                    smooth: false,
                })
            })
            .collect()
    }

    fn mass_properties(&self, body: BodyId) -> Result<MassProperties> {
        let r = self.ask("mass_properties", Words::op("mass").body(body).0)?;
        let x = reals(&r.head, "mass_properties")?;
        if x.len() != 14 {
            return Err(garbled("mass_properties"));
        }
        Ok(MassProperties {
            surface_area: x[0],
            volume: x[1],
            center_of_mass: point(&x[2..5]),
            inertia: Matrix3::from_row_slice(&x[5..14]),
            length: 0.0,
        })
    }

    fn bounding_box(&self, body: BodyId) -> Result<Aabb> {
        let r = self.ask("bounding_box", Words::op("bounds").body(body).0)?;
        let x = reals(&r.head, "bounding_box")?;
        if x.len() != 6 {
            return Err(garbled("bounding_box"));
        }
        Ok(Aabb { min: point(&x[0..3]), max: point(&x[3..6]) })
    }

    fn export_step(&self, bodies: &[BodyId]) -> Result<Vec<u8>> {
        let [body] = bodies else {
            return Err(KernelError::Unsupported("STEP files of more than one body"));
        };
        let rows = self.ask_lines("export_step", Words::op("step").body(*body).word("part").0)?;
        let mut text = rows.join("\n");
        text.push('\n');
        Ok(text.into_bytes())
    }

    fn solid_count(&self, body: BodyId) -> Result<usize> {
        self.faces(body).map(|f| usize::from(!f.is_empty()))
    }

    fn tessellate(&self, body: BodyId, quality: Tessellation) -> Result<TriMesh> {
        let _ = (body, quality);
        Err(KernelError::Unsupported("tessellation"))
    }

    fn tessellate_quality(&self, body: BodyId, quality: Tessellation, mode: TessQuality) -> Result<TriMesh> {
        let _ = mode;
        self.tessellate(body, quality)
    }

    #[allow(unused_variables)]
    fn sweep_with(&mut self, profile: &Profile, spec: &SweepSpec) -> Result<OpResult> {
        Err(KernelError::Unsupported("sweep_with"))
    }

    #[allow(unused_variables)]
    fn slab(&mut self, spec: &SlabSpec) -> Result<OpResult> {
        Err(KernelError::Unsupported("slab"))
    }

    #[allow(unused_variables)]
    fn loft_with(&mut self, spec: &LoftSpec) -> Result<OpResult> {
        Err(KernelError::Unsupported("loft_with"))
    }

    #[allow(unused_variables)]
    fn loft_guided(&mut self, spec: &LoftSpec, guides: &[Vec<PathCurve>]) -> Result<OpResult> {
        Err(KernelError::Unsupported("loft_guided"))
    }

    #[allow(unused_variables)]
    fn loft_path(&mut self, spec: &LoftSpec, path: &[PathCurve]) -> Result<OpResult> {
        Err(KernelError::Unsupported("loft_path"))
    }

    #[allow(unused_variables)]
    fn loft_curves(&mut self, spec: &CurveLoftSpec) -> Result<OpResult> {
        Err(KernelError::Unsupported("loft_curves"))
    }

    #[allow(unused_variables)]
    fn project_curve(&self, spec: &ProjectCurveSpec) -> Result<Vec<Bspline3>> {
        Err(KernelError::Unsupported("project_curve"))
    }

    #[allow(unused_variables)]
    fn face_blend(&mut self, spec: &FaceBlendSpec) -> Result<OpResult> {
        Err(KernelError::Unsupported("face_blend"))
    }

    #[allow(unused_variables)]
    fn sweep_curves(&mut self, spec: &CurveSweepSpec) -> Result<OpResult> {
        Err(KernelError::Unsupported("sweep_curves"))
    }

    #[allow(unused_variables)]
    fn evolved(&mut self, spine: &[PathCurve], profile: &[Region]) -> Result<OpResult> {
        Err(KernelError::Unsupported("evolved"))
    }

    #[allow(unused_variables)]
    fn split(&mut self, body: BodyId, tool: &SplitTool, source: u64) -> Result<OpResult> {
        Err(KernelError::Unsupported("split"))
    }

    #[allow(unused_variables)]
    fn split_faces(&mut self, body: BodyId, faces: &[FaceId], tool: &SplitTool) -> Result<OpResult> {
        Err(KernelError::Unsupported("split_faces"))
    }

    #[allow(unused_variables)]
    fn cells(&mut self, bodies: &[BodyId], select: &[(usize, bool)]) -> Result<Vec<BodyId>> {
        Err(KernelError::Unsupported("cells"))
    }

    #[allow(unused_variables)]
    fn face_tool(&mut self, body: BodyId, faces: &[FaceId], source: u64) -> Result<OpResult> {
        Err(KernelError::Unsupported("face_tool"))
    }

    #[allow(unused_variables)]
    fn classify(&self, body: BodyId, point: Point3<f64>, tol: f64) -> Result<PointClass> {
        Err(KernelError::Unsupported("classify"))
    }

    #[allow(unused_variables)]
    fn simplify(&mut self, body: BodyId) -> Result<OpResult> {
        Err(KernelError::Unsupported("simplify"))
    }

    #[allow(unused_variables)]
    fn heal(&mut self, body: BodyId, ops: &[HealOp]) -> Result<OpResult> {
        Err(KernelError::Unsupported("heal"))
    }

    #[allow(unused_variables)]
    fn full_round(&mut self, body: BodyId, side1: FaceId, center: FaceId, side2: FaceId) -> Result<OpResult> {
        Err(KernelError::Unsupported("full_round"))
    }

    #[allow(unused_variables)]
    fn replace_faces(&mut self, body: BodyId, faces: &[FaceReplacement]) -> Result<OpResult> {
        Err(KernelError::Unsupported("replace_faces"))
    }

    #[allow(unused_variables)]
    fn fillet_variable(&mut self, body: BodyId, laws: &[FilletLaw], allow_overflow: bool) -> Result<OpResult> {
        Err(KernelError::Unsupported("fillet_variable"))
    }

    #[allow(unused_variables)]
    fn chamfer_variable(&mut self, body: BodyId, laws: &[ChamferLaw]) -> Result<OpResult> {
        Err(KernelError::Unsupported("chamfer_variable"))
    }

    #[allow(unused_variables)]
    fn fillet_partial(&mut self, body: BodyId, edge: EdgeId, spec: &FilletSpec, from: f64, to: f64) -> Result<OpResult> {
        Err(KernelError::Unsupported("fillet_partial"))
    }

    #[allow(unused_variables)]
    fn fillet_smooth(&mut self, body: BodyId, edges: &[EdgeId], spec: &FilletSpec, setback: f64) -> Result<OpResult> {
        Err(KernelError::Unsupported("fillet_smooth"))
    }

    #[allow(unused_variables)]
    fn face_normals_at(&self, body: BodyId, face: FaceId, points: &[Point3<f64>]) -> Result<Vec<Vector3<f64>>> {
        Err(KernelError::Unsupported("face_normals_at"))
    }

    #[allow(unused_variables)]
    fn split_solids(&mut self, body: BodyId) -> Result<Vec<OpResult>> {
        Err(KernelError::Unsupported("split_solids"))
    }

    #[allow(unused_variables)]
    fn compound(&mut self, bodies: &[BodyId]) -> Result<OpResult> {
        Err(KernelError::Unsupported("compound"))
    }

    #[allow(unused_variables)]
    fn import_step(&mut self, bytes: &[u8]) -> Result<Vec<BodyId>> {
        Err(KernelError::Unsupported("import_step"))
    }

    #[allow(unused_variables)]
    fn mesh_solid(&mut self, triangles: &[[Point3<f64>; 3]], tol: f64) -> Result<BodyId> {
        Err(KernelError::Unsupported("mesh_solid"))
    }

    #[allow(unused_variables)]
    fn mesh_sheet(&mut self, triangles: &[[Point3<f64>; 3]], tol: f64) -> Result<BodyId> {
        Err(KernelError::Unsupported("mesh_sheet"))
    }

    #[allow(unused_variables)]
    fn thicken_surfaces(&mut self, spec: &ThickenSpec) -> Result<OpResult> {
        Err(KernelError::Unsupported("thicken_surfaces"))
    }

    #[allow(unused_variables)]
    fn fill(&mut self, spec: &FillSpec) -> Result<OpResult> {
        Err(KernelError::Unsupported("fill"))
    }

    #[allow(unused_variables)]
    fn curve_patches(&mut self, spec: &CurvePatchesSpec) -> Result<OpResult> {
        Err(KernelError::Unsupported("curve_patches"))
    }

    #[allow(unused_variables)]
    fn sew_solid(&mut self, bodies: &[BodyId], tol: f64) -> Result<OpResult> {
        Err(KernelError::Unsupported("sew_solid"))
    }

    #[allow(unused_variables)]
    fn sew_step(&mut self, bytes: &[u8], tol: f64) -> Result<OpResult> {
        Err(KernelError::Unsupported("sew_step"))
    }

    #[allow(unused_variables)]
    fn sew_sheets(&mut self, bodies: &[BodyId], tol: f64) -> Result<OpResult> {
        Err(KernelError::Unsupported("sew_sheets"))
    }

    #[allow(unused_variables)]
    fn write_body(&self, body: BodyId) -> Result<Vec<u8>> {
        Err(KernelError::Unsupported("write_body"))
    }

    #[allow(unused_variables)]
    fn read_body(&mut self, bytes: &[u8]) -> Result<BodyId> {
        Err(KernelError::Unsupported("read_body"))
    }

    #[allow(unused_variables)]
    fn body_class(&self, body: BodyId) -> Result<BodyClass> {
        Err(KernelError::Unsupported("body_class"))
    }

    #[allow(unused_variables)]
    fn create_wire(&mut self, curves: &[PathCurve]) -> Result<OpResult> {
        Err(KernelError::Unsupported("create_wire"))
    }

    #[allow(unused_variables)]
    fn create_points(&mut self, points: &[Point3<f64>]) -> Result<OpResult> {
        Err(KernelError::Unsupported("create_points"))
    }

    #[allow(unused_variables)]
    fn sweep_body(&mut self, body: BodyId, sweep: &BodySweep) -> Result<OpResult> {
        Err(KernelError::Unsupported("sweep_body"))
    }

    #[allow(unused_variables)]
    fn cylindrical_box(&mut self, spec: &CylindricalBox) -> Result<OpResult> {
        Err(KernelError::Unsupported("cylindrical_box"))
    }

    #[allow(unused_variables)]
    fn max_tolerance(&self, body: BodyId) -> Result<f64> {
        Err(KernelError::Unsupported("max_tolerance"))
    }

    #[allow(unused_variables)]
    fn ray_hits(&self, body: BodyId, origin: Point3<f64>, dir: Vector3<f64>) -> Result<Vec<RayHit>> {
        Err(KernelError::Unsupported("ray_hits"))
    }

    #[allow(unused_variables)]
    fn import_model_with(&mut self, format: exchange::ExchangeFormat, bytes: &[u8], progress: &(dyn Fn(f64) -> bool + Sync)) -> Result<exchange::ImportedModel> {
        Err(KernelError::Unsupported("import_model_with"))
    }

    #[allow(unused_variables)]
    fn export_model(&self, format: exchange::ExchangeFormat, name: &str, parts: &[(BodyId, String)], instances: &[exchange::ExportInstance]) -> Result<Vec<u8>> {
        Err(KernelError::Unsupported("export_model"))
    }

    #[allow(unused_variables)]
    fn project(&self, bodies: &[BodyId], frame: &ViewFrame, opts: &ProjectOptions) -> Result<Projection> {
        Err(KernelError::Unsupported("project"))
    }

    #[allow(unused_variables)]
    fn silhouettes(&self, body: BodyId, view: &SilhouetteView, tolerance: f64) -> Result<Vec<SilhouetteCurve>> {
        Err(KernelError::Unsupported("silhouettes"))
    }

    #[allow(unused_variables)]
    fn min_distance(&self, a: &DistanceTarget, b: &DistanceTarget) -> Result<DistanceResult> {
        Err(KernelError::Unsupported("min_distance"))
    }

    #[allow(unused_variables)]
    fn max_distance(&self, a: &DistanceTarget, b: &DistanceTarget) -> Result<DistanceResult> {
        Err(KernelError::Unsupported("max_distance"))
    }

    #[allow(unused_variables)]
    fn face_from_surface(&mut self, body: BodyId, face: FaceId, domain: Option<UvRect>) -> Result<OpResult> {
        Err(KernelError::Unsupported("face_from_surface"))
    }

    #[allow(unused_variables)]
    fn bspline_face(&mut self, surface: &BsplineSurface, domain: Option<UvRect>) -> Result<OpResult> {
        Err(KernelError::Unsupported("bspline_face"))
    }
}

impl CadrtKernel {
    /// Chamfers with widths `(on the edge's first face, on its second)` for each edge.
    fn bevel(&mut self, body: BodyId, edges: &[EdgeId], widths: &[(f64, f64)]) -> Result<OpResult> {
        let all = self.edges(body)?;
        let mut w = Words::op("chamfer").body(body).word(1).word(edges.len());
        for (e, &(a, b)) in edges.iter().zip(widths) {
            let info = all.get(e.0 as usize).ok_or_else(|| KernelError::InvalidParameter(format!("no edge {}", e.0)))?;
            let first = info.faces[0].map_or(0, |f| f.0);
            w = w.word(e.0).word(first).real(a).real(b).real(a).real(b);
        }
        self.made("chamfer", w.0)
    }
}
