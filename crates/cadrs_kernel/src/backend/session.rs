//! The kernel a program's session runs on when it may choose: the native one, or the adapter's
//! that `CADRS_KERNEL_ADAPTER` names ([`ADAPTER_ENV`]).

use std::sync::OnceLock;

use nalgebra::{Matrix3, Point3, Vector3};

use super::protocol::{ADAPTER_ENV, Adapter, ProtocolKernel};
use crate::exchange::{ExchangeFormat, ExportInstance, ImportedModel};
use crate::native::NativeKernel;
use crate::*;

/// The native kernel, or one behind an adapter: chosen once for the process, by
/// [`ADAPTER_ENV`].
pub enum SessionKernel {
    /// cadrs's own.
    Native(NativeKernel),
    /// The adapter's.
    Protocol(ProtocolKernel),
}

/// The adapter's kernel, started once: every session of the process works through it.
fn adapter() -> &'static Option<Result<ProtocolKernel>> {
    static ADAPTER: OnceLock<Option<Result<ProtocolKernel>>> = OnceLock::new();
    ADAPTER.get_or_init(ProtocolKernel::from_env)
}

impl SessionKernel {
    /// An empty session, or why the adapter [`ADAPTER_ENV`] names doesn't start.
    pub fn open() -> Result<Self> {
        Ok(match adapter() {
            None => Self::Native(NativeKernel::new()),
            Some(Ok(k)) => Self::Protocol(k.fork()),
            Some(Err(e)) => return Err(e.clone()),
        })
    }

    /// The adapter sessions work through, if [`ADAPTER_ENV`] names one (and it starts).
    pub fn adapter() -> Option<&'static Adapter> {
        adapter()
            .as_ref()?
            .as_ref()
            .ok()
            .map(ProtocolKernel::adapter)
    }

    /// [`Self::open`].
    ///
    /// # Panics
    ///
    /// When [`ADAPTER_ENV`] names an adapter that doesn't start. (A model built by another kernel
    /// than the one asked for would be worse. A program asks [`Self::open`] as it starts.)
    #[expect(
        clippy::new_without_default,
        reason = "it starts a process, and may panic"
    )]
    pub fn new() -> Self {
        Self::open().unwrap_or_else(|e| panic!("{ADAPTER_ENV}: {e}"))
    }

    /// See [`NativeKernel::fork`].
    pub fn fork(&self) -> Self {
        match self {
            Self::Native(k) => Self::Native(k.fork()),
            Self::Protocol(k) => Self::Protocol(k.fork()),
        }
    }

    /// See [`NativeKernel::absorb`].
    pub fn absorb(&mut self, fork: Self) {
        match (self, fork) {
            (Self::Native(k), Self::Native(f)) => k.absorb(f),
            (Self::Protocol(k), Self::Protocol(f)) => k.absorb(f),
            _ => unreachable!("a fork is of its session's kind"),
        }
    }

    /// See [`NativeKernel::joins_once`].
    pub fn joins_once(&mut self, a: BodyId, b: BodyId) -> Result<bool> {
        match self {
            Self::Native(k) => k.joins_once(a, b),
            Self::Protocol(k) => k.joins(a, b),
        }
    }

    /// See [`NativeKernel::overlaps_once`].
    pub fn overlaps_once(&mut self, a: BodyId, b: BodyId) -> Result<bool> {
        match self {
            Self::Native(k) => k.overlaps_once(a, b),
            Self::Protocol(k) => k.overlaps(a, b),
        }
    }

    /// See [`NativeKernel::simplify_as_fusion`].
    pub fn simplify_as_fusion(&mut self, body: BodyId) -> Result<OpResult> {
        match self {
            Self::Native(k) => k.simplify_as_fusion(body),
            Self::Protocol(k) => k.simplify(body),
        }
    }

    /// See [`NativeKernel::cut_reaches`].
    pub fn cut_reaches(&mut self, a: BodyId, b: BodyId) -> Result<bool> {
        match self {
            Self::Native(k) => k.cut_reaches(a, b),
            Self::Protocol(k) => k.overlaps(a, b),
        }
    }
}

macro_rules! forward {
    ($(fn $name:ident(&self $(, $a:ident: $t:ty)*) -> $r:ty;)*) => {$(
        fn $name(&self $(, $a: $t)*) -> $r {
            match self {
                Self::Native(k) => Kernel::$name(k $(, $a)*),
                Self::Protocol(k) => Kernel::$name(k $(, $a)*),
            }
        }
    )*};
}

macro_rules! forward_mut {
    ($(fn $name:ident(&mut self $(, $a:ident: $t:ty)*) -> $r:ty;)*) => {$(
        fn $name(&mut self $(, $a: $t)*) -> $r {
            match self {
                Self::Native(k) => Kernel::$name(k $(, $a)*),
                Self::Protocol(k) => Kernel::$name(k $(, $a)*),
            }
        }
    )*};
}

// Every method of the trait, its defaults too (a kernel has its own of those): the test below
// finds one left out.
impl Kernel for SessionKernel {
    forward! {
        fn name(&self) -> &'static str;
        fn project_curve(&self, spec: &ProjectCurveSpec) -> Result<Vec<Bspline3>>;
        fn classify(&self, body: BodyId, point: Point3<f64>, tol: f64) -> Result<PointClass>;
        fn classify_many(&self, body: BodyId, points: &[Point3<f64>], tol: f64) -> Result<Vec<PointClass>>;
        fn boundary_normals(&self, body: BodyId, points: &[Point3<f64>], within: f64) -> Result<Vec<Option<Vector3<f64>>>>;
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
        fn mass_properties(&self, body: BodyId) -> Result<MassProperties>;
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
        fn curvatures_at(&self, body: BodyId, points: &[Point3<f64>]) -> Result<Vec<Option<[f64; 2]>>>;
        fn plane_section(&self, body: BodyId, origin: Point3<f64>, normal: Vector3<f64>, tolerance: f64) -> Result<Vec<Vec<Point3<f64>>>>;
        fn section_area(&self, body: BodyId, origin: Point3<f64>, normal: Vector3<f64>) -> Result<f64>;
        fn betti_numbers(&self, body: BodyId) -> Result<[u64; 3]>;
        fn vertices(&self, body: BodyId) -> Result<Vec<VertexInfo>>;
        fn adjacent_faces(&self, body: BodyId, face: FaceId) -> Result<Vec<FaceId>>;
        fn tangent_chain(&self, body: BodyId, edge: EdgeId) -> Result<Vec<EdgeId>>;
    }

    forward_mut! {
        fn extrude(&mut self, profile: &Profile, extent: Extent) -> Result<OpResult>;
        fn extrude_with(&mut self, profile: &Profile, spec: &ExtrudeSpec) -> Result<OpResult>;
        fn revolve(&mut self, profile: &Profile, axis: Axis, angle: f64) -> Result<OpResult>;
        fn revolve_with(&mut self, profile: &Profile, spec: &RevolveSpec) -> Result<OpResult>;
        fn sweep_with(&mut self, profile: &Profile, spec: &SweepSpec) -> Result<OpResult>;
        fn screw(&mut self, profile: &Profile, spec: &ScrewSpec) -> Result<OpResult>;
        fn slab(&mut self, spec: &SlabSpec) -> Result<OpResult>;
        fn primitive(&mut self, p: &Primitive) -> Result<OpResult>;
        fn sweep_solid(&mut self, body: BodyId, motion: &SolidMotion) -> Result<OpResult>;
        fn cut_swept(&mut self, target: BodyId, tool: BodyId, motion: &SolidMotion) -> Result<OpResult>;
        fn cut_swept_exact(&mut self, target: BodyId, tool: BodyId, motion: &SolidMotion) -> Result<OpResult>;
        fn cut_swept_indexed(&mut self, target: BodyId, tool: BodyId, motion: &SolidMotion, copies: usize) -> Result<OpResult>;
        fn subtract_turned(&mut self, target: BodyId, tool: BodyId, axis: Axis, count: usize) -> Result<OpResult>;
        fn path_length(&mut self, path: &[PathCurve]) -> Result<f64>;
        fn sweep_with_law(&mut self, profile: &Profile, spec: &SweepSpec, law: &SweepLaw) -> Result<OpResult>;
        fn sweep_sections(&mut self, profile: &Profile, spec: &SweepSpec, sections: &[Profile]) -> Result<OpResult>;
        fn sweep_auxiliary(&mut self, profile: &Profile, spec: &SweepSpec, sections: &[Profile], aux: &[PathCurve], curvilinear: bool) -> Result<OpResult>;
        fn sweep_chain(&mut self, pieces: &[(Profile, SweepSpec, SweepLaw)]) -> Result<OpResult>;
        fn loft_with(&mut self, spec: &LoftSpec) -> Result<OpResult>;
        fn loft_guided(&mut self, spec: &LoftSpec, guides: &[Vec<PathCurve>]) -> Result<OpResult>;
        fn loft_path(&mut self, spec: &LoftSpec, path: &[PathCurve]) -> Result<OpResult>;
        fn loft_curves(&mut self, spec: &CurveLoftSpec) -> Result<OpResult>;
        fn face_blend(&mut self, spec: &FaceBlendSpec) -> Result<OpResult>;
        fn sweep_curves(&mut self, spec: &CurveSweepSpec) -> Result<OpResult>;
        fn extrude_curves(&mut self, curves: &[PathCurve], direction: Vector3<f64>, from: f64, to: f64, source: u64) -> Result<OpResult>;
        fn extrude_faces(&mut self, body: BodyId, faces: &[FaceId], direction: Vector3<f64>, from: f64, to: f64, source: u64) -> Result<OpResult>;
        fn evolved(&mut self, spine: &[PathCurve], profile: &[Region]) -> Result<OpResult>;
        fn split(&mut self, body: BodyId, tool: &SplitTool, source: u64) -> Result<OpResult>;
        fn split_faces(&mut self, body: BodyId, faces: &[FaceId], tool: &SplitTool) -> Result<OpResult>; // Combining and editing bodies. /// Unites, subtracts or intersects `tools` with `target` (Onshape's Add, Remove and /// Intersect), giving one body (it may hold several solids: [`Kernel::split_solids`]). /// /// Faces of the inputs that meet within the run tolerance are merged (coplanar and /// coincident faces included). Errors: `EmptyResult` when nothing is left (an Intersect of /// bodies that don't meet, a Subtract that removes everything), `OpenResult` or /// `BooleanFailed` when the pieces don't close into a valid solid, `BudgetExhausted` for /// inputs too complex for the boolean's work budget; `BooleanFailed` too for a result whose /// faces the boolean's own check finds crossing one another (returned all the same, and /// counted by `native::take_invalid_results`, only under `CADRS_BOOL_LENIENT`). History: every result /// face is `modified` from the input face it is a piece of (target or tool) -> ();
        fn boolean(&mut self, op: BoolOp, target: BodyId, tools: &[BodyId]) -> Result<OpResult>;
        fn cells(&mut self, bodies: &[BodyId], select: &[(usize, bool)]) -> Result<Vec<BodyId>>;
        fn transform(&mut self, body: BodyId, transform: &Transform) -> Result<OpResult>;
        fn transform_motion(&mut self, body: BodyId, motion: &Motion) -> Result<OpResult>;
        fn scale(&mut self, body: BodyId, center: Point3<f64>, factor: f64) -> Result<OpResult>;
        fn transform_affine(&mut self, body: BodyId, m: Matrix3<f64>, t: Vector3<f64>) -> Result<OpResult>;
        fn scale_axes(&mut self, body: BodyId, center: Point3<f64>, factors: Vector3<f64>) -> Result<OpResult>;
        fn face_tool(&mut self, body: BodyId, faces: &[FaceId], source: u64) -> Result<OpResult>;
        fn fillet(&mut self, body: BodyId, edges: &[EdgeId], radius: f64) -> Result<OpResult>;
        fn chamfer(&mut self, body: BodyId, edges: &[EdgeId], spec: ChamferSpec) -> Result<OpResult>;
        fn chamfer_distances(&mut self, body: BodyId, edges: &[EdgeId], distances: &[f64], overflow: bool) -> Result<OpResult>;
        fn shell(&mut self, body: BodyId, remove: &[FaceId], thickness: f64) -> Result<OpResult>;
        fn delete_faces(&mut self, body: BodyId, faces: &[FaceId]) -> Result<OpResult>;
        fn simplify(&mut self, body: BodyId) -> Result<OpResult>;
        fn heal(&mut self, body: BodyId, ops: &[HealOp]) -> Result<OpResult>;
        fn fillet_with(&mut self, body: BodyId, edges: &[EdgeId], spec: &FilletSpec) -> Result<OpResult>;
        fn full_round(&mut self, body: BodyId, side1: FaceId, center: FaceId, side2: FaceId) -> Result<OpResult>;
        fn chamfer_with(&mut self, body: BodyId, edges: &[EdgeId], opts: &ChamferOpts) -> Result<OpResult>;
        fn shell_with(&mut self, body: BodyId, spec: &ShellSpec) -> Result<OpResult>;
        fn draft(&mut self, body: BodyId, spec: &DraftSpec) -> Result<OpResult>;
        fn offset(&mut self, body: BodyId, spec: &OffsetSpec) -> Result<OpResult>;
        fn offset_meshed(&mut self, body: BodyId, distance: f64) -> Result<OpResult>;
        fn replace_faces(&mut self, body: BodyId, faces: &[FaceReplacement]) -> Result<OpResult>;
        fn move_faces(&mut self, body: BodyId, faces: &[FaceId], motion: &Motion) -> Result<OpResult>;
        fn wrap_sheet(&mut self, spec: &WrapSheetSpec) -> Result<OpResult>;
        fn dome(&mut self, body: BodyId, spec: &DomeSpec) -> Result<OpResult>;
        fn fillet_variable(&mut self, body: BodyId, laws: &[FilletLaw], allow_overflow: bool) -> Result<OpResult>;
        fn fillet_variable_smooth(&mut self, body: BodyId, laws: &[FilletLaw], slopes: &[Vec<f64>], allow_overflow: bool) -> Result<OpResult>;
        fn chamfer_variable(&mut self, body: BodyId, laws: &[ChamferLaw]) -> Result<OpResult>;
        fn fillet_partial(&mut self, body: BodyId, edge: EdgeId, spec: &FilletSpec, from: f64, to: f64) -> Result<OpResult>;
        fn fillet_smooth(&mut self, body: BodyId, edges: &[EdgeId], spec: &FilletSpec, setback: f64) -> Result<OpResult>;
        fn fillet_setback(&mut self, body: BodyId, edges: &[EdgeId], spec: &FilletSpec, setback: f64) -> Result<OpResult>;
        fn fillet_faces(&mut self, body: BodyId, face_a: FaceId, face_b: FaceId, radius: f64) -> Result<OpResult>;
        fn split_solids(&mut self, body: BodyId) -> Result<Vec<OpResult>>;
        fn split_imported(&mut self, body: BodyId) -> Result<Vec<OpResult>>;
        fn compound(&mut self, bodies: &[BodyId]) -> Result<OpResult>;
        fn copy_faces(&mut self, body: BodyId, faces: &[FaceId]) -> Result<OpResult>;
        fn import_step(&mut self, bytes: &[u8]) -> Result<Vec<BodyId>>;
        fn mesh_solid(&mut self, triangles: &[[Point3<f64>; 3]], tol: f64) -> Result<BodyId>;
        fn mesh_sheet(&mut self, triangles: &[[Point3<f64>; 3]], tol: f64) -> Result<BodyId>;
        fn thicken_surfaces(&mut self, spec: &ThickenSpec) -> Result<OpResult>;
        fn fill(&mut self, spec: &FillSpec) -> Result<OpResult>;
        fn curve_patches(&mut self, spec: &CurvePatchesSpec) -> Result<OpResult>;
        fn sew_solid(&mut self, bodies: &[BodyId], tol: f64) -> Result<OpResult>;
        fn sew_step(&mut self, bytes: &[u8], tol: f64) -> Result<OpResult>;
        fn sew_sheets(&mut self, bodies: &[BodyId], tol: f64) -> Result<OpResult>;
        fn release(&mut self, body: BodyId) -> ();
        fn read_body(&mut self, bytes: &[u8]) -> Result<BodyId>;
        fn create_wire(&mut self, curves: &[PathCurve]) -> Result<OpResult>;
        fn create_points(&mut self, points: &[Point3<f64>]) -> Result<OpResult>;
        fn sweep_body(&mut self, body: BodyId, sweep: &BodySweep) -> Result<OpResult>;
        fn cylindrical_box(&mut self, spec: &CylindricalBox) -> Result<OpResult>;
        fn joins(&mut self, a: BodyId, b: BodyId) -> Result<bool>;
        fn overlaps(&mut self, a: BodyId, b: BodyId) -> Result<bool>;
        fn set_face_colors(&mut self, body: BodyId, colors: Vec<Option<[u8; 4]>>) -> ();
        fn import_model(&mut self, format: ExchangeFormat, bytes: &[u8]) -> Result<ImportedModel>;
        fn import_model_with(&mut self, format: ExchangeFormat, bytes: &[u8], progress: &(dyn Fn(f64) -> bool + Sync)) -> Result<ImportedModel>;
        fn interference(&mut self, a: BodyId, b: BodyId) -> Result<Interference>;
        fn face_from_surface(&mut self, body: BodyId, face: FaceId, domain: Option<UvRect>) -> Result<OpResult>;
        fn bspline_face(&mut self, surface: &BsplineSurface, domain: Option<UvRect>) -> Result<OpResult>;
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    /// The methods declared from `start` to the first line `end` after it.
    fn methods<'a>(text: &'a str, start: &str, end: &str) -> BTreeSet<&'a str> {
        let (_, rest) = text.split_once(start).expect("the start");
        let (inside, _) = rest.split_once(end).expect("the end");
        let named = |l: &'a str| l.trim_start().strip_prefix("fn ")?.split('(').next();
        inside.lines().filter_map(named).collect()
    }

    #[test]
    fn every_method_of_the_trait_is_forwarded() {
        let asked = methods(include_str!("../lib.rs"), "pub trait Kernel", "\n}");
        let given = methods(
            include_str!("session.rs"),
            "impl Kernel for SessionKernel",
            "\n}",
        );
        assert!(asked.len() > 1);
        assert_eq!(asked, given);
    }
}
