//! The kernel's tolerance model: the distances under which two things are taken as one, named
//! once here and carried explicitly (in [`Tolerances`], held by the kernel session) instead of
//! as literals and globals.
//!
//! Lengths are in mm. Three levels, each ten times the one below:
//! - [`CONFUSION`] (1e-7): exact geometry. Two points closer are the same point; an entity's own
//!   tolerance ([`super::topo::Vertex::tol`], [`super::topo::Edge::tol`]) never goes below it
//!   (OCCT's `Precision::Confusion`).
//! - [`point`] (1e-6, [`POINT_DEFAULT`]; a session may set another): what an operation merges. A boolean pools vertices closer than this and
//!   puts edge ends on edges within it; intersections computed numerically land within it. A
//!   body's [`super::topo::Body::check`] accepts an edge end or a p-curve this far off when the
//!   entity's own tolerance is smaller.
//! - [`LOOP_GAP`] (1e-5): a p-curve fitted to an edge may miss the next coedge's start by this
//!   much (in model space, through the surface's metric), which `check` allows at a vertex of
//!   smaller tolerance.
//!
//! Above these, entities carry their own tolerance: a read file's or a healed body's vertices
//! and edges hold the gaps actually there ([`super::topo::Body::fit_tolerances`], as OCCT), and
//! operations take the larger of their own and the entities'.
//!
//! Models lie within [`SIZE`] of the origin: beyond it a double no longer resolves
//! [`CONFUSION`] (2⁻⁵² · 1e8 ≈ 2e-8 mm). Readers refuse files with geometry outside.
//!
//! A boolean whose first run leaves an open shell runs again at the [`Tolerances::retries`]
//! (1e-5, then 1e-4), as OCCT grows its tolerances; the result's entities record the tolerance
//! the run used.
//!
//! Below these, the round-off margins of exact computations are named by meaning, so a reader
//! sees which comparison is relative and which is absolute (all 1e-9 today, which keeps every
//! result as it was when they were literals):
//! - [`REL`]: relative, always scaled by what it compares (`REL * size`, `REL * (1.0 + |t|)`,
//!   a fraction of a span, `r * (1.0 - REL)`, a parameter fraction in [0, 1]);
//! - [`ANGULAR`]: directions and angles: unit vectors parallel (`1 − cos`, `|sin|`, `|u × v|`) or
//!   square (`|u · v|`), angles and spans in radians (`TAU - ANGULAR`);
//! - [`ROUNDOFF`]: absolute, for values of order one: lengths (mm) and parameters of exactly
//!   built geometry, far below [`CONFUSION`], and floors on sizes;
//! - [`TINY`]: the guard of a division or a normalisation against an exact zero, far below any
//!   meaningful value.
//!
//! - [`REL_TIGHT`] (1e-10): relative, a tenth of [`REL`]: fits and solves taken to near
//!   round-off, and the relative floor under an absolute tolerance for a model past 10 km.
//!
//! At the exact-geometry level (1e-7, [`CONFUSION`]'s), relative and as a step:
//! - [`REL_CONFUSION`]: [`CONFUSION`] as a fraction of the size, span or value it multiplies;
//! - [`DIFF_STEP_FINE`]: the step of a central or one-sided finite difference (about the cube
//!   root of a double's precision), relative to `1 + |t|` or a span.
//!
//! A thousandth of those (1e-12), for comparisons of values computed exactly (closed forms,
//! knots, parameters of analytic curves) where 1e-9 would merge distinct ones:
//! - [`REL_FINE`], [`ANGULAR_FINE`] and [`ROUNDOFF_FINE`]: as [`REL`], [`ANGULAR`] and
//!   [`ROUNDOFF`];
//! - [`DEGENERATE`]: a computed length, norm or denominator below which it is taken as zero (a
//!   vector with no direction, `try_normalize(DEGENERATE)`; a span or a denominator of nothing):
//!   values that cancel leave round-off of this order, far above [`TINY`].
//!
//! At a double's own resolution, for values computed in closed form and iterations run to the end:
//! - [`EXACT`] (1e-14): values equal but for round-off (knots, weights, parameters, an exact
//!   determinant), relative or for values of order one;
//! - [`STALL`] (1e-15): an iteration's step or bracket this small has gone as far as a double
//!   resolves.
//!
//! At the merge level (1e-6, [`POINT_DEFAULT`]'s), for what an operation takes as the same:
//! - [`point`]: absolute distances (mm);
//! - [`REL_POINT`]: a fraction of the size, span or parameter range it multiplies;
//! - [`ANGULAR_POINT`]: directions taken as parallel or square, angles (radians) taken as 0 or π;
//! - [`DIFF_STEP`]: the step of a finite difference, or of a nudge off a point into a face or
//!   along a curve (a parameter step, or a fraction of the span it multiplies).
//!
//! [`TANGENT`] (1e-3 rad) is where two faces or edges meet tangentially rather than at an
//! angle: a contact, not a crossing; a smooth joint, not a corner; faces too flat to round.

/// Exact geometry: points closer than this are one point (mm). See the module docs.
pub const CONFUSION: f64 = 1e-7;
/// The default merge distance of an operation (mm): [`point`] unless a session sets another.
/// See the module docs.
pub const POINT_DEFAULT: f64 = 1e-6;

/// [`POINT_DEFAULT`] by its old name, for code outside the kernel written when the merge
/// distance was a constant (the conformance adapters, as the tolerance cadrs declares): the
/// kernel itself reads [`point`], which a session may set to another.
pub const POINT: f64 = POINT_DEFAULT;

/// The merge distance set for the process ([`set_point`]); 0 for none.
static POINT_BITS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The merge distance of an operation (mm): [`POINT_DEFAULT`], or the one the kernel session
/// set ([`super::NativeKernel::set_tolerances`], e.g. [`Tolerances::parasolid`] to merge as
/// Parasolid does). One value for the process: every session and the kernel's worker threads
/// share it. See the module docs.
#[inline]
pub fn point() -> f64 {
    match POINT_BITS.load(std::sync::atomic::Ordering::Relaxed) {
        0 => POINT_DEFAULT,
        b => f64::from_bits(b),
    }
}

/// Sets [`point`] for the process (the default again for [`POINT_DEFAULT`]).
pub(crate) fn set_point(p: f64) {
    let b = if p == POINT_DEFAULT { 0 } else { p.to_bits() };
    POINT_BITS.store(b, std::sync::atomic::Ordering::Relaxed);
}
/// The largest gap between consecutive p-curves of a loop that is still closed (mm).
pub const LOOP_GAP: f64 = 1e-5;
/// The size box: coordinates and radii of a model stay within ±`SIZE` (mm, 100 km).
pub const SIZE: f64 = 1e8;

/// The relative round-off margin: a fraction of the size, span or value it is multiplied by.
/// See the module docs.
pub const REL: f64 = 1e-9;
/// The angular round-off margin (radians, or the dimensionless amount it makes for unit
/// vectors: `1 − cos`, `|sin|`). See the module docs.
pub const ANGULAR: f64 = 1e-9;
/// The absolute round-off margin for lengths (mm) and parameters of order one. See the module
/// docs.
pub const ROUNDOFF: f64 = 1e-9;
/// A tenth of [`REL`]: fits and solves to near round-off, relative. See the module docs.
pub const REL_TIGHT: f64 = 1e-10;
/// [`CONFUSION`] as a fraction of the size, span or value it multiplies. See the module docs.
pub const REL_CONFUSION: f64 = 1e-7;
/// The step of a central or one-sided finite difference, relative. See the module docs.
pub const DIFF_STEP_FINE: f64 = 1e-7;
/// The guard against dividing by (or normalising) an exact zero.
pub const TINY: f64 = 1e-300;

/// The fine relative round-off margin (a thousandth of [`REL`]). See the module docs.
pub const REL_FINE: f64 = 1e-12;
/// The fine angular round-off margin (a thousandth of [`ANGULAR`]). See the module docs.
pub const ANGULAR_FINE: f64 = 1e-12;
/// The fine absolute round-off margin (a thousandth of [`ROUNDOFF`]). See the module docs.
pub const ROUNDOFF_FINE: f64 = 1e-12;
/// A computed length, norm or denominator below this is zero: no direction, nothing to divide
/// by. See the module docs.
pub const DEGENERATE: f64 = 1e-12;

/// Values that differ by less than this (relative, or absolute for values of order one) are
/// equal but for round-off. See the module docs.
pub const EXACT: f64 = 1e-14;
/// An iteration whose step or bracket is under this (relative, or absolute for values of order
/// one) has converged as far as a double goes. See the module docs.
pub const STALL: f64 = 1e-15;

/// [`POINT_DEFAULT`] as a fraction of a size, span or range. See the module docs.
pub const REL_POINT: f64 = 1e-6;
/// Directions closer than this (radians, or `1 − cos`, `|sin|` for unit vectors) are the same at
/// the merge level. See the module docs.
pub const ANGULAR_POINT: f64 = 1e-6;
/// The step of a finite difference, or of a nudge off a point. See the module docs.
pub const DIFF_STEP: f64 = 1e-6;

/// Faces or edges meeting at an angle under this (radians, or the sine of it for unit vectors)
/// meet tangentially: a contact and not a crossing, a smooth joint and not a corner, too flat to
/// round. See the module docs.
pub const TANGENT: f64 = 1e-3;

/// Newton steps that polish a root of a squared-out polynomial (a ray's quartic against a torus
/// or a revolved conic) on the unsquared equation. Squaring leaves a root good to about the
/// square root of the rounding near a graze; each step doubles the digits, so three take it
/// from 1e-8 back to the rounding, and a step that does not help stops the polish sooner.
pub const ROOT_POLISH_STEPS: usize = 3;

/// Newton steps that bring a point onto a smooth curve from a guess near it: a rim chamfer's
/// contact on a face turned from a general curve, started from the face's tangent at the rim
/// the same distance out. Inside the root's basin each step doubles the digits, so a sixth of
/// this takes a guess good to a tenth down to the rounding; the bound only stops a solve that
/// wanders.
pub const CURVE_NEWTON_STEPS: usize = 32;

/// Points along a chamfered edge its curve's bend into a flat face is checked at against the
/// chamfer's distance (`fillet::chamfer_folds`): an edge is at most a quarter turn of a conic or
/// a span of a spline, whose curvature has one extreme inside it at most, and 32 steps put a
/// sample within a sixty-fourth of the edge of it.
pub const CHAMFER_FOLD_SAMPLES: usize = 32;

/// Samples along v of each iso-u curve a skinned loft's surface is checked at for folding back
/// (`loft_build::folds_along_v`): a fold between sections spans a good part of their spacing, so
/// a sixteenth of the spacing of the most sections a single span takes (nine) finds it.
pub const FOLD_SAMPLES_ALONG: usize = 128;

/// The iso-u curves a skinned loft's surface is checked along for folding: a fold of the whole
/// side (an overshoot of every section alike) shows on each, and eight cover a section's turn.
pub const FOLD_SAMPLES_ACROSS: usize = 8;

/// How closely a curve fitted through offset points follows the true offset (mm, relative to one
/// more than the distance): round-off, as the cubic through enough points reaches it.
pub const OFFSET_CURVE_FIT: f64 = ROUNDOFF;

/// The steps a fitted offset curve starts with, doubled until it holds [`OFFSET_CURVE_FIT`]: a
/// whole turn of a conic at this many holds it to about 1e-7 of its size, so most curves need
/// few doublings.
pub const OFFSET_CURVE_STEPS: usize = 64;

/// The steps a fitted offset curve stops doubling at: past them the cubic's error (the fourth
/// power of the step) is round-off for any curve that has an offset.
pub const OFFSET_CURVE_STEPS_MAX: usize = 1024;

/// A round of refinement that leaves more than this share of the last round's miss has no limit
/// to reach: where the curve bends smoothly a step halved leaves a sixteenth, at a kink a half,
/// and at a jump all of it; this is midway between the kink and the jump.
pub const REFINE_GAIN: f64 = 0.75;

/// The parts of a step between two fitted points the fit is looked at between: a cubic's miss
/// there is even about the middle (worst at it) and, where the steps beside it differ, odd
/// (nothing at the middle, worst near a quarter in).
pub const FIT_LOOKS: usize = 4;

/// How closely a B-spline fitted through a grid of offset points follows the true offset (mm):
/// a point of it is the offset's ([`CONFUSION`]), so faces that met at a corner, moved, still
/// meet there as exact ones would.
pub const OFFSET_SURFACE_FIT: f64 = CONFUSION;

/// How near a face of an offset body lies to the fitted offset of the face it came from, as a
/// fraction of the body's size: the fits' error and the loose edges of a boolean on them, and far
/// less than the offset itself, so that no other face's is taken for it.
pub const OFFSET_FIT_SEEN: f64 = LOOP_GAP;

/// How far past its end a B-spline face or edge is continued for a corner a move carries over it
/// (`offset::reach`), as a multiple of the way the corner goes to first order: the way's second
/// order is less than its first while the move is less than the radii it goes round, and past
/// that the corner is gone.
pub const SLIDE_REACH: f64 = 2.0;

/// The steps each way of the grid a fitted offset surface starts with, before the intervals that
/// miss [`OFFSET_SURFACE_FIT`] are halved: a quarter turn at this many is held well within it.
pub const OFFSET_GRID_STEPS: usize = 32;

/// The steps along a rail (an edge its faces are tangent along) its moved points are first taken
/// at (`local::tangent_curve`), more between them where the cubic through them misses the moved
/// rail: a rail that turns no more than a quarter needs few more.
pub const RAIL_STEPS: usize = 24;

/// The steps along a rail its faces' distance from it is taken at (`local::rail_slack`): a fitted
/// blend is off its rail between the sections it goes through, a few of them to a short rail.
pub const RAIL_LOOKS: usize = 16;

/// The steps along an edge another may run on over that its distance from that one is taken at
/// (`unify::merge_edges`): two cubics a merge distance apart at this many places and one at
/// their joint are so between them.
pub const JOIN_STEPS: usize = 8;

/// The steps across a blend's section it is checked at for being an arc about the ball's centre
/// (`offset::canal`): a rational quadratic with the arc's ends and tangents is off the arc most
/// at its middle, and with four steps each half is seen inside too.
pub const CANAL_SECTION_STEPS: usize = 4;

/// How closely a loop's polygon follows it when testing which loop holds a point (a share of
/// the profile's size).
pub(crate) const POLY_REL: f64 = 1e-4;

/// How many times its tolerance a conformance adapter's geometry may be off by: the margin
/// `brep-conformance`'s contract gives every check and every point that names an edge or a face.
#[cfg(feature = "protocol")]
pub const ADAPTER_SLACK: f64 = 10.0;

/// How long a conformance adapter may take over one call (s): the protocol's own default limit,
/// after which the worker is taken as hung.
#[cfg(feature = "protocol")]
pub const ADAPTER_CALL_SECONDS: u64 = 120;

/// What a length that is absolute for a part of a millimetre or more is scaled by for a
/// smaller part: 1 from a millimetre up, the part's size in mm below. A nudge of 1e-5 mm, a
/// shortest edge of 1e-3 mm, a floor of 1e-7 are fixed for ordinary parts and shrink with a
/// part they would be a good share of. (A part under a quarter of a millimetre is worked on
/// at a larger size altogether; this is for the ones between.)
pub fn small(size: f64) -> f64 {
    if size.is_finite() && size > 0.0 {
        size.min(1.0)
    } else {
        1.0
    }
}

/// The largest gap [`Body::fit_tolerances`](super::topo::Body::fit_tolerances) records on a body
/// built from exact geometry, for a body of this size (mm).
pub fn fit_cap(size: f64) -> f64 {
    LOOP_GAP * (1.0 + size)
}

/// [`fit_cap`] for a body with fitted curves or surfaces (blends, splits along a traced curve),
/// whose gaps are the fits' own.
pub fn fit_cap_fitted(size: f64) -> f64 {
    1e-4 * (1.0 + size)
}

/// Whose rules the kernel follows where kernels legitimately differ, for comparing with another
/// kernel. One for the process, as [`point`] ([`super::NativeKernel::set_rules`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KernelRules {
    /// cadrs's own: merge at [`POINT_DEFAULT`]; a union unites solids that touch at all, as
    /// OCCT (and so CadQuery) does.
    #[default]
    Cadrs,
    /// Parasolid's (as SolidWorks has them, and Onshape underneath its own): merge at its linear
    /// precision, 1e-5 mm ([`Tolerances::parasolid`]); a union unites only the bodies that meet
    /// properly (share volume, or press a face together over more than the precision) and
    /// leaves the others as separate parts, as Onshape's union leaves ribs whose fillets meet a
    /// wall in a strip narrower than that.
    Parasolid,
    /// springrep's: the regularized set operation's result as it is, a manifold or not. Pieces
    /// that touch (at a point, along an edge) are one solid, its shell joined through the edge
    /// (used by four faces) or the vertex (by two fans of them) the contact makes, as Parasolid's
    /// general bodies have them. Tolerances as cadrs's.
    Springrep,
    /// Onshape's: Parasolid's (Onshape models with Parasolid), and where Onshape's own features
    /// do more than Parasolid's operations, as Onshape does it: a surface sweep round sharp
    /// corners of its path is one sheet, joined at the corners as a solid sweep is. The rules
    /// an import of Onshape documents follows.
    Onshape,
    /// Fusion's: cadrs's, merging at the precision of Fusion's modeller, 1e-6 of its
    /// centimetre, 1e-5 mm. Fusion's own geometry holds points apart by less (coordinates
    /// that went through single precision), which a boolean at cadrs's 1e-6 mm takes for
    /// slivers. The rules an import of Fusion designs follows.
    Fusion,
}

impl KernelRules {
    /// Whether Parasolid's rules hold: [`KernelRules::Parasolid`]'s and [`KernelRules::Onshape`]'s.
    pub fn parasolid(self) -> bool {
        matches!(self, KernelRules::Parasolid | KernelRules::Onshape)
    }

    /// The tolerances the rules run with.
    pub fn tolerances(self) -> Tolerances {
        if self.parasolid() || self == KernelRules::Fusion {
            Tolerances::parasolid()
        } else {
            Tolerances::default()
        }
    }
}

static RULES: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// The rules the process's operations follow ([`KernelRules`]).
pub fn rules() -> KernelRules {
    match RULES.load(std::sync::atomic::Ordering::Relaxed) {
        1 => KernelRules::Parasolid,
        2 => KernelRules::Springrep,
        3 => KernelRules::Onshape,
        4 => KernelRules::Fusion,
        _ => KernelRules::Cadrs,
    }
}

pub(crate) fn set_rules(r: KernelRules) {
    let v = match r {
        KernelRules::Cadrs => 0,
        KernelRules::Parasolid => 1,
        KernelRules::Springrep => 2,
        KernelRules::Onshape => 3,
        KernelRules::Fusion => 4,
    };
    RULES.store(v, std::sync::atomic::Ordering::Relaxed);
}

/// Follows `r` from now on, for the whole process: the kernel sessions made after this (each
/// rebuild's) run with its tolerances ([`KernelRules::tolerances`]). What a program that only
/// ever models by one kernel's rules (an importer) calls once at its start.
pub fn use_rules(r: KernelRules) {
    set_rules(r);
    set_point(r.tolerances().point);
}

/// The tolerances an operation runs with, carried by the kernel session
/// ([`super::NativeKernel::tolerances`]) and passed explicitly to the operations that take
/// them. `Default` is the model above.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tolerances {
    /// The merge distance of a boolean's first run ([`point`]).
    pub point: f64,
    /// The merge distances of the runs after a first that leaves an open shell, in order.
    pub retries: [f64; 2],
    /// The smallest tolerance an entity holds ([`CONFUSION`]).
    pub confusion: f64,
}

impl Default for Tolerances {
    fn default() -> Self {
        // (Written out: 10.0 * POINT isn't exactly 1e-5 in floating point.)
        Self {
            point: POINT_DEFAULT,
            retries: [LOOP_GAP, 1e-4],
            confusion: CONFUSION,
        }
    }
}

impl Tolerances {
    /// A session merging at `point` (mm) on its first run, its retries ten and a hundred times
    /// that, and entities holding no less than [`CONFUSION`] or a tenth of `point`, the smaller.
    /// Parasolid's (and so Onshape's) linear precision is 1e-8 m: [`Self::parasolid`].
    pub fn with_point(point: f64) -> Self {
        Self {
            point,
            retries: [point * 10.0, point * 100.0],
            confusion: CONFUSION.min(point * 0.1),
        }
    }

    /// Parasolid's linear precision, 1e-8 m = 1e-5 mm (Onshape's `TOLERANCE.zeroLength` in
    /// std's math.fs): points closer are one point there. For comparing with Onshape.
    pub fn parasolid() -> Self {
        Self::with_point(1e-5)
    }

    /// The tolerances for a model of this size (its box's diagonal, mm): the defaults for a
    /// millimetre and more, to the bit; below that the merge distance and the retries shrink
    /// with the model ([`small`]), down to the smallest tolerance an entity holds, so that a
    /// retry is never a good share of the part.
    pub fn for_model(diagonal: f64) -> Self {
        let by = small(diagonal);
        let d = Self::default();
        let at_least = |x: f64| (x * by).max(d.confusion);
        Self {
            point: at_least(d.point),
            retries: [at_least(d.retries[0]), at_least(d.retries[1])],
            confusion: d.confusion,
        }
    }

    /// Checks that the tolerances are usable: finite, positive and growing
    /// (`confusion <= point <= retries`).
    pub fn validate(&self) -> crate::Result<()> {
        let all = [self.confusion, self.point, self.retries[0], self.retries[1]];
        if all.iter().any(|t| !t.is_finite() || *t <= 0.0) || all.windows(2).any(|w| w[1] < w[0]) {
            return Err(crate::KernelError::InvalidParameter(format!(
                "tolerances must be positive and growing: {self:?}"
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The process's merge distance is one for every session: a test that sets it holds this,
    /// and so does one that reads it (else one test's value shows in the other).
    static GLOBAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// The defaults are the documented levels, and the constants the kernel used before
    /// (`topo::TOL_MIN`, `boolean::vtol()`, the boolean's retries) are these.
    #[test]
    fn defaults_are_the_model() {
        let _g = GLOBAL.lock().unwrap_or_else(|e| e.into_inner());
        let t = Tolerances::default();
        assert_eq!(
            (t.confusion, t.point, t.retries),
            (1e-7, 1e-6, [1e-5, 1e-4])
        );
        assert_eq!(super::super::topo::TOL_MIN, CONFUSION);
        assert_eq!(super::super::boolean::vtol(), POINT_DEFAULT);
        assert!(t.validate().is_ok());
        // The named round-off margins are the literals they replaced, bit for bit.
        assert_eq!([REL, ANGULAR, ROUNDOFF], [1e-9; 3]);
        assert_eq!(
            [REL_FINE, ANGULAR_FINE, ROUNDOFF_FINE, DEGENERATE],
            [1e-12; 4]
        );
        assert_eq!([EXACT, STALL], [1e-14, 1e-15]);
        assert_eq!(
            [REL_TIGHT, REL_CONFUSION, DIFF_STEP_FINE],
            [1e-10, 1e-7, 1e-7]
        );
        assert_eq!(
            [POINT_DEFAULT, REL_POINT, ANGULAR_POINT, DIFF_STEP],
            [1e-6; 4]
        );
        assert!(
            Tolerances {
                point: f64::NAN,
                ..t
            }
            .validate()
            .is_err()
        );
        assert!(Tolerances { point: 1e-3, ..t }.validate().is_err());
        assert!(
            Tolerances {
                confusion: 0.0,
                ..t
            }
            .validate()
            .is_err()
        );
    }

    /// The session holds its tolerances, refusing unusable ones.
    #[test]
    fn session_tolerances() {
        let _g = GLOBAL.lock().unwrap_or_else(|e| e.into_inner());
        let mut k = super::super::NativeKernel::new();
        assert_eq!(k.tolerances(), Tolerances::default());
        assert!(
            k.set_tolerances(Tolerances {
                point: -1.0,
                ..Tolerances::default()
            })
            .is_err()
        );
        assert_eq!(k.tolerances(), Tolerances::default());
        k.set_tolerances(Tolerances {
            point: 2e-6,
            ..Tolerances::default()
        })
        .unwrap();
        assert_eq!(k.tolerances().point, 2e-6);
        // (the process's default again for the other tests)
        k.set_tolerances(Tolerances::default()).unwrap();
    }

    #[test]
    fn fit_caps_grow_with_the_part_and_a_fit_s_is_ten_times_an_exact_one_s() {
        for size in [0.5, 10.0, 1000.0] {
            assert!(fit_cap(size) >= LOOP_GAP && fit_cap(size) < fit_cap(2.0 * size));
            assert!((fit_cap_fitted(size) / fit_cap(size) - 10.0).abs() < 1e-12);
        }
    }
}
