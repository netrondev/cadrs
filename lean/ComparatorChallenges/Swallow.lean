import Mathlib

/-! A worked sweep whose envelope folds and crosses itself: the statements of `BRep/Swallow.lean`. -/

namespace BRep

/-! The definitions of `BRep/Family.lean`. -/

section


open Set Topology Filter

variable {X T : Type*} {F : X → T → ℝ}

/-- The union of the family: the points some member holds. -/
def swept (F : X → T → ℝ) : Set X := {x | ∃ t, F x t ≤ 0}

/-- The points some member holds strictly inside. -/
def buried (F : X → T → ℝ) : Set X := {x | ∃ t, F x t < 0}

/-- The points no member holds strictly inside and some member touches. -/
def shell (F : X → T → ℝ) : Set X := {x | (∀ t, 0 ≤ F x t) ∧ ∃ t, F x t = 0}

/-- The union of the members with parameters in `W` alone. -/
def sweptOn (F : X → T → ℝ) (W : Set T) : Set X := {x | ∃ t ∈ W, F x t ≤ 0}

variable [TopologicalSpace X] [TopologicalSpace T]


end

/-! The definitions of `BRep/Boolean.lean`. -/

section


open Set Topology Filter

variable {X : Type*} [TopologicalSpace X] {A B : Set X}


end

/-! The definitions of `BRep/Trim.lean`. -/

section


open Set Topology Filter

variable {X T : Type*} [TopologicalSpace X] [TopologicalSpace T] {F : X → T → ℝ}

/-- `x` is on a crease: no member holds it strictly inside, and a member other than `τ`
touches it. Two sheets of the union's boundary meet there. -/
def Crease (F : X → T → ℝ) (τ : T) (x : X) : Prop :=
  (∀ t, 0 ≤ F x t) ∧ ∃ t, t ≠ τ ∧ F x t = 0

/-- The contact at `x` with the member `τ` has not folded along `P`: at the points of `P`
near `x`, no member near `τ` holds the point strictly inside. -/
def Unfolded (F : X → T → ℝ) (P : Set X) (τ : T) (x : X) : Prop :=
  ∃ W ∈ 𝓝 τ, ∀ᶠ y in 𝓝[P] x, ∀ t ∈ W, 0 ≤ F y t

/-- The lobe of `τ` does not fill a neighbourhood of `x`: points as near `x` as wished are
held strictly away by every member near `τ`. -/
def Outward (F : X → T → ℝ) (τ : T) (x : X) : Prop :=
  ∃ W ∈ 𝓝 τ, ∃ᶠ y in 𝓝 x, ∀ t ∈ W, 0 < F y t


end

/-! The definitions of `BRep/Contact.lean`. -/

section


open Set Topology Filter

variable {X : Type*} [TopologicalSpace X] {G : X → ℝ → ℝ}

/-- The sweep over the instants `[0, 1]` of the solids `{x | G x t ≤ 0}`. -/
def sweptI (G : X → ℝ → ℝ) : Set X := {x | ∃ t ∈ Icc (0 : ℝ) 1, G x t ≤ 0}

/-- The family of a sweep, over the compact interval of its instants. -/
def onInterval (G : X → ℝ → ℝ) : X → Icc (0 : ℝ) 1 → ℝ := fun x t => G x t

/-- The contact condition at a point and an instant: the solid touches the point then.
Within the motion its distance from the point is level in time and the distance's second
derivative in time is not negative; at the start the distance is not falling; at the end it
is not rising. -/
def ContactAt (G : X → ℝ → ℝ) (x : X) (t : ℝ) : Prop :=
  G x t = 0 ∧ (t ∈ Ioo (0 : ℝ) 1 → deriv (G x) t = 0 ∧ 0 ≤ deriv (deriv (G x)) t) ∧
    (t = 0 → 0 ≤ deriv (G x) t) ∧ (t = 1 → deriv (G x) t ≤ 0)

/-- The candidate sheets of a sweep: the points that meet the contact condition at some
instant. -/
def contactSet (G : X → ℝ → ℝ) : Set X := {x | ∃ t ∈ Icc (0 : ℝ) 1, ContactAt G x t}

/-- The crossings of the candidate sheets: the points that meet the contact condition at two
instants. A sheet that crosses itself is counted. -/
def crossingSet (G : X → ℝ → ℝ) : Set X :=
  {x | ∃ t ∈ Icc (0 : ℝ) 1, ∃ s ∈ Icc (0 : ℝ) 1, t ≠ s ∧ ContactAt G x t ∧ ContactAt G x s}

/-- The folds of the candidate sheets: the contacts within the motion at which the second
derivative in time of the solid's distance is zero. -/
def foldSet (G : X → ℝ → ℝ) : Set X :=
  {x | ∃ t ∈ Ioo (0 : ℝ) 1, ContactAt G x t ∧ deriv (deriv (G x)) t = 0}

/-- The rims of the caps: the contacts at the motion's start or end at which the solid's
distance is level in time, where a cap meets a sheet of the envelope. -/
def rimSet (G : X → ℝ → ℝ) : Set X :=
  {x | (ContactAt G x 0 ∧ deriv (G x) 0 = 0) ∨ (ContactAt G x 1 ∧ deriv (G x) 1 = 0)}


end

/-! The definitions of `BRep/Motion.lean`. -/

section


open Set Topology Filter

section Sweep

variable {E : Type*} [TopologicalSpace E] {B : Set E} {ψ : ℝ → E → E}

/-- The sweep of the solid `B` by a motion over the instants `[0, 1]`. `ψ t` takes a point
of space to where it sits in the solid's own frame at the instant `t`: the solid is at
`ψ t ⁻¹' B` then. Any maps will do, turning and sliding or not. -/
def sweep (B : Set E) (ψ : ℝ → E → E) : Set E := {x | ∃ t ∈ Icc (0 : ℝ) 1, ψ t x ∈ B}

end Sweep

section Lead

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] {φ : E → ℝ} {ψ : ℝ → E → E}

end Lead


end

/-! The definitions of `BRep/Sheet.lean`. -/

section


open Set Topology Filter

section Sheet

variable {X : Type*} [TopologicalSpace X] {S M U Up Um : Set X}

/-- `U` is a window in which the candidate set `M` is a single two-sided sheet: what is left
of `U` off `M` is two connected sides, and every point of `M` in `U` is a limit of both. -/
structure TwoSided (M U Up Um : Set X) : Prop where
  isOpen : IsOpen U
  split : U \ M = Up ∪ Um
  pos : IsPreconnected Up
  neg : IsPreconnected Um
  closure_pos : M ∩ U ⊆ closure Up
  closure_neg : M ∩ U ⊆ closure Um

/-- The candidate set `M` is a single two-sided sheet at `x`. -/
def IsSheetAt (M : Set X) (x : X) : Prop :=
  ∃ U Up Um : Set X, x ∈ U ∧ TwoSided M U Up Um

end Sheet

section Sweep

variable {E : Type*} [TopologicalSpace E] {B : Set E} {ψ : ℝ → E → E}

end Sweep

section Boolean

variable {X : Type*} [TopologicalSpace X] {A B : Set X}

end Boolean

section Regular

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [CompleteSpace V]
  [NormedAddCommGroup E] [NormedSpace ℝ E] {M : Set E}

end Regular


end

/-! The definitions of `BRep/Count.lean`. -/

section


open Set

variable {E T : Type*}

open Classical in
/-- In how many of the spans of time `W i` the body holds the point. Where each span holds
one stretch at most of the instants that hold the point, and no stretch runs from one span
into the next, this is the number of those stretches. -/
noncomputable def count {ι : Type*} [Fintype ι] (g : E → T → ℝ) (W : ι → Set T) (x : E) : ℕ :=
  (Finset.univ.filter fun i => x ∈ sweptOn g (W i)).card


end

/-! The definitions of `BRep/Regular.lean`. -/

section


open Set Topology Filter

section Chart

variable {X : Type*} [TopologicalSpace X] {S M U Up Um : Set X}

end Chart

section Normed

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E]

end Normed

section Implicit

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] [CompleteSpace E] {S M : Set E}

end Implicit

section Patch

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E] [FiniteDimensional ℝ V] [FiniteDimensional ℝ E]

/-- **An arrangement of patches.** The candidates as a kernel has them: patches `σ j` over
compact sets of parameters `D j`, and a cut set `C` that holds each patch's border, every
point on two patches, every point one patch passes twice, and every point where a patch is
not regular (its derivative `A j u` is not one to one). -/
structure Arrangement {ι : Type*} (σ : ι → V → E) (D : ι → Set V) (A : ι → V → V →L[ℝ] E)
    (C : Set E) : Prop where
  compact : ∀ j, IsCompact (D j)
  continuousOn : ∀ j, ContinuousOn (σ j) (D j)
  border : ∀ j, σ j '' (D j \ interior (D j)) ⊆ C
  cross : ∀ j k, j ≠ k → σ j '' D j ∩ σ k '' D k ⊆ C
  twice : ∀ j, ∀ u ∈ D j, ∀ w ∈ D j, u ≠ w → σ j u = σ j w → σ j u ∈ C
  regular : ∀ j, ∀ u ∈ D j, σ j u ∉ C →
    HasStrictFDerivAt (σ j) (A j u) u ∧ Function.Injective (A j u)

variable {ι : Type*} [Finite ι] {σ : ι → V → E} {D : ι → Set V} {A : ι → V → V →L[ℝ] E}
  {C : Set E} {S : Set E}

end Patch


end

/-! The definitions of `BRep/Extrude.lean`. -/

section


open Set Topology Filter MeasureTheory
open scoped Pointwise

section Extrude

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] {B : Set E} {v : E}

/-- The extrusion of `B` along `v`: every translate of `B` by a part of `v`. -/
def extrude (B : Set E) (v : E) : Set E := sweep B fun t x => x - t • v

end Extrude

section Prism

variable {P : Type*} [NormedAddCommGroup P] [NormedSpace ℝ P] {D : Set P} {h : ℝ}

/-- The shear that carries the right prism of height one to the prism along `(a, h)`, a
direction off the base plane (`h ≠ 0`). -/
noncomputable def shear (a : P) (h : ℝ) (hh : h ≠ 0) : P × ℝ ≃ₜ P × ℝ where
  toFun q := (q.1 + q.2 • a, q.2 * h)
  invFun q := (q.1 - (q.2 / h) • a, q.2 / h)
  left_inv q := by
    refine Prod.ext ?_ ?_
    · simp [mul_div_cancel_right₀ _ hh]
    · simp [mul_div_cancel_right₀ _ hh]
  right_inv q := by
    refine Prod.ext ?_ ?_
    · simp
    · simp [div_mul_cancel₀ _ hh]
  continuous_toFun := by fun_prop
  continuous_invFun := by fun_prop

end Prism

section Volume

variable {P : Type*} [MeasureSpace P]

end Volume


end

/-! The definitions of `BRep/Parametric.lean`. -/

section


open Set Topology Filter

variable {U E : Type*} [NormedAddCommGroup U] [NormedSpace ℝ U] [CompleteSpace U]
  [NormedAddCommGroup E] [NormedSpace ℝ E]

/-- The points of `M` where the map has no invertible derivative. -/
def criticalSet (Φ : U → E) (M : Set U) : Set U :=
  {p | p ∈ M ∧ ¬ ∃ Φ' : U ≃L[ℝ] E, HasStrictFDerivAt Φ (Φ' : U →L[ℝ] E) p}


end

/-! The definitions of `BRep/Assemble.lean`. -/

section


open Set Topology Filter MeasureTheory

/-- A face: a surface and the open region of its parameters that the face covers. -/
structure Face (V E : Type*) where
  surface : V → E
  region : Set V

/-- The points of a face: its surface over the closed region. -/
def Face.points {V E : Type*} [TopologicalSpace V] (f : Face V E) : Set E :=
  f.surface '' closure f.region

/-- The points inside a face, off its border. -/
def Face.inner {V E : Type*} (f : Face V E) : Set E := f.surface '' f.region

/-- A direction points out of `S` at a point: a small step along it leaves `S`, and a small
step against it goes strictly inside. -/
def PointsOut {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] (S : Set E) (x ν : E) :
    Prop :=
  ∀ᶠ s in 𝓝[>] (0 : ℝ), x + s • ν ∉ S ∧ x - s • ν ∈ interior S

/-- **A boundary representation** of the solid `S`, with its edges in the set `C`. There are
finitely many faces, and their points make up the solid's boundary. Each face is a surface
over a connected open region with compact closure, continuous up to the border, one to one
and regular inside. Borders lie in `C` and the insides of faces off it; the insides of two
faces share no point. Through every point inside a face, every direction off the tangent
plane leads out of the solid one way and into it the other. -/
structure IsBRep {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
    [NormedSpace ℝ E] (faces : Set (Face V E)) (C S : Set E) : Prop where
  finite : faces.Finite
  frontier_eq : frontier S = ⋃ f ∈ faces, f.points
  isOpen : ∀ f ∈ faces, IsOpen f.region
  connected : ∀ f ∈ faces, IsConnected f.region
  compact : ∀ f ∈ faces, IsCompact (closure f.region)
  continuousOn : ∀ f ∈ faces, ContinuousOn f.surface (closure f.region)
  injOn : ∀ f ∈ faces, InjOn f.surface f.region
  regular : ∀ f ∈ faces, ∀ u ∈ f.region, ∃ A : V →L[ℝ] E,
    HasStrictFDerivAt f.surface A u ∧ Function.Injective A
  border : ∀ f ∈ faces, f.surface '' (closure f.region \ f.region) ⊆ C
  inner_off : ∀ f ∈ faces, Disjoint f.inner C
  apart : ∀ f ∈ faces, ∀ g ∈ faces, f ≠ g → Disjoint f.inner g.inner
  sided : ∀ f ∈ faces, ∀ u ∈ f.region, ∀ A : V →L[ℝ] E, HasStrictFDerivAt f.surface A u →
    ∀ ν : E, (∀ w, A w ≠ ν) → PointsOut S (f.surface u) ν ∨ PointsOut S (f.surface u) (-ν)

section Meaning

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E] {faces : Set (Face V E)} {C S : Set E}

end Meaning

section Step

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] {S M : Set E}

end Step

section Assemble

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E] [FiniteDimensional ℝ V] [FiniteDimensional ℝ E]
  {ι κ : Type*} [Finite ι] {σ : ι → V → E} {D : ι → Set V} {A : ι → V → V →L[ℝ] E}
  {C S : Set E}

/-- The faces the trim has to decide: each patch over each of its regions. -/
def faceOf (σ : ι → V → E) (Q : ι → κ → Set V) (p : ι × κ) : Face V E := ⟨σ p.1, Q p.1 p.2⟩

variable [MeasurableSpace V] [BorelSpace V] (μ : Measure V) [μ.IsAddHaarMeasure]

/-- The candidate sheets of a sweep. A face `τ` over `K` is carried by the motion `M`: the
face at the start, the face at the end, the tracks of its border, and its envelope. -/
noncomputable def sweepSheets {U : Type*} [NormedAddCommGroup U] [NormedSpace ℝ U] (M : ℝ → E → E)
    (τ : U → E) (K : Set U) : Set E :=
  (fun p : U × ℝ => M p.2 (τ p.1)) '' (K ×ˢ ({0} : Set ℝ)) ∪
    (fun p : U × ℝ => M p.2 (τ p.1)) '' (K ×ˢ ({1} : Set ℝ)) ∪
    (fun p : U × ℝ => M p.2 (τ p.1)) '' (frontier K ×ˢ Icc (0 : ℝ) 1) ∪
    (fun p : U × ℝ => M p.2 (τ p.1)) ''
      criticalSet (fun p : U × ℝ => M p.2 (τ p.1)) (K ×ˢ Icc (0 : ℝ) 1)

end Assemble


end

/-! The definitions of `BRep/SweepTrim.lean`. -/

section


open Set Topology Filter

section General

variable {X : Type*} [TopologicalSpace X] {G : X → ℝ → ℝ}

end General

section Outward

variable {E T : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] [TopologicalSpace T]
  {F : E → T → ℝ}

end Outward

section Smooth

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] {G : E → ℝ → ℝ}

/-- Where a candidate sheet has no normal: the contacts at which the solid's distance has no
slope in space. -/
def flatSet (G : E → ℝ → ℝ) : Set E :=
  {x | ∃ t ∈ Icc (0 : ℝ) 1, ContactAt G x t ∧ fderiv ℝ (fun y => G y t) x = 0}

end Smooth


end

/-! The statements of `BRep/Swallow.lean`. -/

namespace Swallow

open Set Topology Filter

/-- The time `t` at the instant `s` of `[0, 1]`. -/
def time (s : ℝ) : ℝ := 4 * s - 2

/-- How far a point is above the line of the time `t`, up to the line's slant. -/
def above (p : ℝ × ℝ) (t : ℝ) : ℝ := t ^ 4 - 2 * t ^ 2 + p.1 * t + p.2

/-- The moving half-plane. -/
def G (p : ℝ × ℝ) (s : ℝ) : ℝ := above p (time s)

/-- **The motion is rigid.** At each instant the solid is the half-plane `x sin a + y cos a ≤ h`
for some angle `a` and some `h`: a turned and shifted copy of one half-plane. -/
theorem rigid (s : ℝ) : ∃ a h : ℝ,
    {p | G p s ≤ 0} = {p : ℝ × ℝ | p.1 * Real.sin a + p.2 * Real.cos a ≤ h} := by
  sorry

theorem hasDerivAt_time (s : ℝ) : HasDerivAt time 4 s := by
  sorry

theorem hasDerivAt_G (p : ℝ × ℝ) (s : ℝ) :
    HasDerivAt (G p) (4 * (4 * time s ^ 3 - 4 * time s + p.1)) s := by
  sorry

theorem deriv_G (p : ℝ × ℝ) : deriv (G p) = fun s => 4 * (4 * time s ^ 3 - 4 * time s + p.1) := by
  sorry

theorem hasDerivAt_deriv_G (p : ℝ × ℝ) (s : ℝ) :
    HasDerivAt (deriv (G p)) (16 * (12 * time s ^ 2 - 4)) s := by
  sorry

theorem deriv2_G (p : ℝ × ℝ) (s : ℝ) : deriv (deriv (G p)) s = 16 * (12 * time s ^ 2 - 4) := by
  sorry

theorem continuous_G : Continuous (Function.uncurry G) := by
  sorry

/-- The slope of the solid's distance in space. -/
theorem hasFDerivAt_G (p : ℝ × ℝ) (s : ℝ) : HasFDerivAt (fun q => G q s)
    (time s • ContinuousLinearMap.fst ℝ ℝ ℝ + ContinuousLinearMap.snd ℝ ℝ ℝ) p := by
  sorry

theorem fderiv_G (p : ℝ × ℝ) (s : ℝ) : fderiv ℝ (fun q => G q s) p =
    time s • ContinuousLinearMap.fst ℝ ℝ ℝ + ContinuousLinearMap.snd ℝ ℝ ℝ := by
  sorry

/-- The envelope curve. -/
def curve (t : ℝ) : ℝ × ℝ := (4 * t - 4 * t ^ 3, 3 * t ^ 4 - 2 * t ^ 2)

theorem continuous_curve : Continuous curve := by
  sorry

/-- The five cut points: the crossing, the two cusps, and the two points where the line at
the start and the line at the end leave the curve. -/
noncomputable def C : Set (ℝ × ℝ) :=
  {(0, 1), curve (√3)⁻¹, curve (-(√3)⁻¹), (24, 40), (-24, 40)}

/-- The pieces: the line at the start, the arm it leads to, the flap past the crossing, and
the same from the end. -/
inductive Piece
  | start | armStart | flapStart | flapEnd | armEnd | finish

noncomputable def P : Piece → Set (ℝ × ℝ)
  | .start => (fun x : ℝ => ((x, 2 * x - 8) : ℝ × ℝ)) '' Ioi 24
  | .armStart => curve '' Ioo (-2) (-1)
  | .flapStart => curve '' Ioo (-1) (-(√3)⁻¹)
  | .flapEnd => curve '' Ioo (√3)⁻¹ 1
  | .armEnd => curve '' Ioo 1 2
  | .finish => (fun x : ℝ => ((x, -2 * x - 8) : ℝ × ℝ)) '' Iio (-24)

/-- The time at which the solid touches a point of the curve, from the point. -/
noncomputable def when (p : ℝ × ℝ) : ℝ :=
  p.1 * (1 + 3 * p.2) / (4 - 4 * p.2 - 9 * p.1 ^ 2 / 4)

noncomputable def τ : Piece → ℝ × ℝ → Icc (0 : ℝ) 1
  | .start, _ => ⟨0, by norm_num⟩
  | .finish, _ => ⟨1, by norm_num⟩
  | _, p => projIcc 0 1 zero_le_one ((when p + 2) / 4)

theorem cusp_pos : 0 < (√3 : ℝ)⁻¹ := by
  sorry

theorem cusp_sq : ((√3 : ℝ)⁻¹) ^ 2 = 1 / 3 := by
  sorry

theorem cusp_lt : (√3 : ℝ)⁻¹ < 1 := by
  sorry

/-- The times of a piece of the curve keep clear of the crossing and the cusps. -/
theorem when_denom (t : ℝ) : 4 - 4 * (curve t).2 - 9 * (curve t).1 ^ 2 / 4 =
    -4 * ((t ^ 2 - 1) * (3 * t ^ 2 - 1) ^ 2) := by
  sorry

theorem when_curve {t : ℝ} (h1 : t ^ 2 ≠ 1) (h2 : 3 * t ^ 2 ≠ 1) : when (curve t) = t := by
  sorry

theorem continuousAt_when {t : ℝ} (h1 : t ^ 2 ≠ 1) (h2 : 3 * t ^ 2 ≠ 1) :
    ContinuousAt when (curve t) := by
  sorry

theorem contact_curve {s : ℝ} (hs : s ∈ Ioo (0 : ℝ) 1) (h : 1 ≤ 3 * time s ^ 2) :
    ContactAt G (curve (time s)) s := by
  sorry

/-- A contact inside the motion is a point of the curve, at or past a cusp. -/
theorem curve_of_contact {p : ℝ × ℝ} {s : ℝ} (hs : s ∈ Ioo (0 : ℝ) 1) (h : ContactAt G p s) :
    p = curve (time s) ∧ 1 ≤ 3 * time s ^ 2 := by
  sorry

theorem contact_start {p : ℝ × ℝ} (h : ContactAt G p 0) : p.2 = 2 * p.1 - 8 ∧ 24 ≤ p.1 := by
  sorry

theorem contact_end {p : ℝ × ℝ} (h : ContactAt G p 1) : p.2 = -2 * p.1 - 8 ∧ p.1 ≤ -24 := by
  sorry

/-- The curve stays within the ends' reach during the motion. -/
theorem curve_fst_lt {t : ℝ} (h1 : -2 < t) (h2 : t < 2) : -24 < (curve t).1 ∧ (curve t).1 < 24 := by
  sorry

/-- **The curve crosses itself once.** Two contacts past the cusps at one point are the two
at (0, 1). -/
theorem curve_twice {a b : ℝ} (hab : a ≠ b) (ha : 1 ≤ 3 * a ^ 2) (hb : 1 ≤ 3 * b ^ 2)
    (h : curve a = curve b) : curve a = (0, 1) := by
  sorry

theorem time_mem {s : ℝ} (hs : s ∈ Ioo (0 : ℝ) 1) : -2 < time s ∧ time s < 2 := by
  sorry

theorem time_inj {a b : ℝ} (h : time a = time b) : a = b := by
  sorry

/-- Every instant is the start, the end, or inside. -/
theorem instant {s : ℝ} (hs : s ∈ Icc (0 : ℝ) 1) : s = 0 ∨ s = 1 ∨ s ∈ Ioo (0 : ℝ) 1 := by
  sorry

/-- Two contacts at one point are the crossing. -/
theorem crossing_subset : crossingSet G ⊆ C := by
  sorry

theorem cusp_cases {t : ℝ} (h : 3 * t ^ 2 = 1) : t = (√3)⁻¹ ∨ t = -(√3)⁻¹ := by
  sorry

theorem folds_subset : foldSet G ⊆ C := by
  sorry

theorem rims_subset : rimSet G ⊆ C := by
  sorry

theorem flats_empty : flatSet G = ∅ := by
  sorry

/-- Every contact off the cuts is in one of the six pieces. -/
theorem cover : contactSet G \ C ⊆ ⋃ i, P i := by
  sorry

theorem isPreconnected_P (i : Piece) : IsPreconnected (P i) := by
  sorry

/-- The times of the four pieces of the curve. -/
def Clear (t : ℝ) : Prop := -2 < t ∧ t < 2 ∧ 1 < 3 * t ^ 2 ∧ t ^ 2 ≠ 1

theorem clear_of_piece {t : ℝ} (h : t ∈ Ioo (-2 : ℝ) (-1) ∨ t ∈ Ioo (-1 : ℝ) (-(√3)⁻¹) ∨
    t ∈ Ioo (√3 : ℝ)⁻¹ 1 ∨ t ∈ Ioo (1 : ℝ) 2) : Clear t := by
  sorry

theorem curve_notMem_C {t : ℝ} (h : Clear t) : curve t ∉ C := by
  sorry

theorem line_notMem_C {p : ℝ × ℝ} (h : 24 < |p.1|) : p ∉ C := by
  sorry

theorem disjoint_P (i : Piece) : Disjoint (P i) C := by
  sorry

/-- On a piece of the curve the instant of contact is read from the point, and varies
continuously. -/
theorem arc_instant {t : ℝ} (h : Clear t) :
    ContinuousAt (fun p => projIcc (0 : ℝ) 1 zero_le_one ((when p + 2) / 4)) (curve t) ∧
      ContactAt G (curve t) (projIcc (0 : ℝ) 1 zero_le_one ((when (curve t) + 2) / 4)) := by
  sorry

theorem continuousOn_τ (i : Piece) : ContinuousOn (τ i) (P i) := by
  sorry

theorem contact_P (i : Piece) : ∀ p ∈ P i, ContactAt G p (τ i p) := by
  sorry

/-- The pieces the trim keeps. -/
def Kept (i : Piece) : Prop := i ≠ .flapStart ∧ i ≠ .flapEnd

/-- From a point of the curve the distance to the line of another time factors. -/
theorem above_curve (t u : ℝ) :
    above (curve t) u = (u - t) ^ 2 * ((u + t) ^ 2 + 2 * (t ^ 2 - 1)) := by
  sorry

theorem arm_out {t : ℝ} (h : 1 ≤ t ^ 2) (u : ℝ) : 0 ≤ above (curve t) u := by
  sorry

/-- A point of a flap is strictly inside the solid at the other flap's time. -/
theorem flap_in {t : ℝ} (h0 : t ≠ 0) (h : t ^ 2 < 1) : above (curve t) (-t) < 0 := by
  sorry

/-- **Which pieces one point keeps.** -/
theorem kept_iff (i : Piece) :
    (∃ p ∈ P i, ∀ s ∈ Icc (0 : ℝ) 1, 0 ≤ G p s) ↔ Kept i := by
  sorry

/-- **The trim of a folded, self-crossing envelope.** Off the five cut points the sweep's
boundary is exactly four of the six pieces: the flaps past the crossing are dropped. -/
theorem frontier_trimmed : frontier (sweptI G) \ C = ⋃ i ∈ {i | Kept i}, P i := by
  sorry

theorem regular : sweptI G ⊆ closure (interior (sweptI G)) := by
  sorry

/-- **The whole boundary.** It is the closure of the four kept pieces: the line at the
start, the arm down to the crossing, the other arm, and the line at the end. -/
theorem frontier_eq : frontier (sweptI G) =
    closure (P .start ∪ P .armStart ∪ P .armEnd ∪ P .finish) := by
  sorry

end Swallow

end BRep
