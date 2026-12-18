import Mathlib

/-! A worked sweep in the plane, with a turn: the statements of `BRep/Orbit.lean`. -/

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

/-! The statements of `BRep/Orbit.lean`. -/

namespace Orbit

open Set Topology Filter Real

/-- The disc at the instant `t`: within the unit disc about the point at the angle `π t` on
the circle of radius `3 / 5` where the value is zero or less. -/
noncomputable def G (x : ℝ × ℝ) (t : ℝ) : ℝ :=
  (x.1 - 3 / 5 * cos (π * t)) ^ 2 + (x.2 - 3 / 5 * sin (π * t)) ^ 2 - 1

/-- The disc's circle at the start. -/
noncomputable def C₀ : Set (ℝ × ℝ) := {x | (x.1 - 3 / 5) ^ 2 + x.2 ^ 2 = 1}

/-- The disc's circle at the end. -/
noncomputable def C₁ : Set (ℝ × ℝ) := {x | (x.1 + 3 / 5) ^ 2 + x.2 ^ 2 = 1}

/-- The outer arc: the upper half of the circle of radius `8 / 5` about the origin. -/
noncomputable def arc : Set (ℝ × ℝ) := {x | x.1 ^ 2 + x.2 ^ 2 = 64 / 25 ∧ 0 ≤ x.2}

/-- The candidates: the disc's circle at the start, at the end, and the outer arc. -/
noncomputable def M : Set (ℝ × ℝ) := C₀ ∪ C₁ ∪ arc

/-- The cuts: the two ends of the outer arc, and the two points where the circles cross. -/
noncomputable def Cut : Set (ℝ × ℝ) := {(8 / 5, 0), (-(8 / 5), 0), (0, 4 / 5), (0, -(4 / 5))}

theorem mem_Cut_iff (x : ℝ × ℝ) :
    x ∈ Cut ↔ x = (8 / 5, 0) ∨ x = (-(8 / 5), 0) ∨ x = (0, 4 / 5) ∨ x = (0, -(4 / 5)) := by
  sorry

theorem G_eq (x : ℝ × ℝ) (t : ℝ) :
    G x t = x.1 ^ 2 + x.2 ^ 2 - 16 / 25 - 6 / 5 * (x.1 * cos (π * t) + x.2 * sin (π * t)) := by
  sorry

theorem continuous_G : Continuous (Function.uncurry G) := by
  sorry

theorem hasDerivAt_G (x : ℝ × ℝ) (t : ℝ) :
    HasDerivAt (G x) (6 * π / 5 * (x.1 * sin (π * t) - x.2 * cos (π * t))) t := by
  sorry

theorem deriv_G (x : ℝ × ℝ) :
    deriv (G x) = fun t => 6 * π / 5 * (x.1 * sin (π * t) - x.2 * cos (π * t)) := by
  sorry

theorem deriv_deriv_G (x : ℝ × ℝ) (t : ℝ) :
    deriv (deriv (G x)) t = 6 * π ^ 2 / 5 * (x.1 * cos (π * t) + x.2 * sin (π * t)) := by
  sorry

theorem mem_sweptI_iff (x : ℝ × ℝ) :
    x ∈ sweptI G ↔ ∃ t ∈ Icc (0 : ℝ) 1,
      (x.1 - 3 / 5 * cos (π * t)) ^ 2 + (x.2 - 3 / 5 * sin (π * t)) ^ 2 ≤ 1 := by
  sorry

/-- The sweep is a solid: the closure of its interior. -/
theorem regular : sweptI G ⊆ closure (interior (sweptI G)) := by
  sorry

/-- **The candidates are complete**: the boundary of the sweep lies on the two circles and
the outer arc. The arc the near side of the disc draws is not among them: there the second
derivative in time of the disc's distance is negative, and the contact condition asks that
it be not. -/
theorem frontier_subset_M : frontier (sweptI G) ⊆ M := by
  sorry

/-- The seven arcs. -/
inductive Piece
  | startLow
  | startUp
  | startBack
  | endLow
  | endUp
  | endBack
  | outer
  deriving DecidableEq

instance : Fintype Piece where
  elems := {.startLow, .startUp, .startBack, .endLow, .endUp, .endBack, .outer}
  complete i := by cases i <;> decide

/-- The arcs as sets. -/
noncomputable def Q : Piece → Set (ℝ × ℝ)
  | .startLow => {x | (x.1 - 3 / 5) ^ 2 + x.2 ^ 2 = 1 ∧ 0 < x.1 ∧ x.2 < 0}
  | .startUp => {x | (x.1 - 3 / 5) ^ 2 + x.2 ^ 2 = 1 ∧ 0 < x.1 ∧ 0 < x.2}
  | .startBack => {x | (x.1 - 3 / 5) ^ 2 + x.2 ^ 2 = 1 ∧ x.1 < 0}
  | .endLow => {x | (x.1 + 3 / 5) ^ 2 + x.2 ^ 2 = 1 ∧ x.1 < 0 ∧ x.2 < 0}
  | .endUp => {x | (x.1 + 3 / 5) ^ 2 + x.2 ^ 2 = 1 ∧ x.1 < 0 ∧ 0 < x.2}
  | .endBack => {x | (x.1 + 3 / 5) ^ 2 + x.2 ^ 2 = 1 ∧ 0 < x.1}
  | .outer => {x | x.1 ^ 2 + x.2 ^ 2 = 64 / 25 ∧ 0 < x.2}

/-- Cut at the four points, the candidates are the seven arcs. -/
theorem cover : M \ Cut = ⋃ i, Q i := by
  sorry

/-- The arc of the circle of radius `R` about `(a, 0)` that is a graph over the first axis;
the sign `s` picks the upper or the lower one. -/
noncomputable def arcX (a R s v : ℝ) : ℝ × ℝ := (v, s * √(R ^ 2 - (v - a) ^ 2))

/-- The arc of the circle of radius `R` about `(a, 0)` that is a graph over the second axis;
the sign `s` picks the right or the left one. -/
noncomputable def arcY (a R s v : ℝ) : ℝ × ℝ := (a + s * √(R ^ 2 - v ^ 2), v)

theorem image_arcX (a R l u s : ℝ) (hs : s = 1 ∨ s = -1) (hl : a - R ≤ l) (hu : u ≤ a + R) :
    arcX a R s '' Ioo l u =
      {x : ℝ × ℝ | (x.1 - a) ^ 2 + x.2 ^ 2 = R ^ 2 ∧ l < x.1 ∧ x.1 < u ∧ 0 < s * x.2} := by
  sorry

theorem image_arcY (a R l u s : ℝ) (hs : s = 1 ∨ s = -1) (hl : -R ≤ l) (hu : u ≤ R) :
    arcY a R s '' Ioo l u =
      {x : ℝ × ℝ | (x.1 - a) ^ 2 + x.2 ^ 2 = R ^ 2 ∧ l < x.2 ∧ x.2 < u ∧ 0 < s * (x.1 - a)} := by
  sorry

/-- The patch each arc is drawn by. -/
noncomputable def σ : Piece → ℝ → ℝ × ℝ
  | .startLow => arcX (3 / 5) 1 (-1)
  | .startUp => arcX (3 / 5) 1 1
  | .startBack => arcY (3 / 5) 1 (-1)
  | .endLow => arcX (-(3 / 5)) 1 (-1)
  | .endUp => arcX (-(3 / 5)) 1 1
  | .endBack => arcY (-(3 / 5)) 1 1
  | .outer => arcX 0 (8 / 5) 1

/-- Where each arc's parameter starts. -/
noncomputable def lo : Piece → ℝ
  | .startLow => 0
  | .startUp => 0
  | .startBack => -(4 / 5)
  | .endLow => -(8 / 5)
  | .endUp => -(8 / 5)
  | .endBack => -(4 / 5)
  | .outer => -(8 / 5)

/-- Where each arc's parameter ends. -/
noncomputable def hi : Piece → ℝ
  | .startLow => 8 / 5
  | .startUp => 8 / 5
  | .startBack => 4 / 5
  | .endLow => 0
  | .endUp => 0
  | .endBack => 4 / 5
  | .outer => 8 / 5

/-- Each arc is its patch over the open stretch of its parameter. -/
theorem image_Ioo (i : Piece) : σ i '' Ioo (lo i) (hi i) = Q i := by
  sorry

theorem continuous_σ (i : Piece) : Continuous (σ i) := by
  sorry

/-- Each arc is connected. -/
theorem isPreconnected_Q (i : Piece) : IsPreconnected (Q i) := by
  sorry

/-- The circle of radius `R` about the point `(a, 0)`, as an equation. -/
def gc (a R : ℝ) (x : ℝ × ℝ) : ℝ := (x.1 - a) ^ 2 + x.2 ^ 2 - R ^ 2

/-- The first coordinate of the centre of the circle each arc lies on. -/
noncomputable def ctr : Piece → ℝ
  | .startLow => 3 / 5
  | .startUp => 3 / 5
  | .startBack => 3 / 5
  | .endLow => -(3 / 5)
  | .endUp => -(3 / 5)
  | .endBack => -(3 / 5)
  | .outer => 0

/-- The radius of the circle each arc lies on. -/
noncomputable def rad : Piece → ℝ
  | .startLow => 1
  | .startUp => 1
  | .startBack => 1
  | .endLow => 1
  | .endUp => 1
  | .endBack => 1
  | .outer => 8 / 5

/-- The equation of the circle each arc lies on. -/
noncomputable def g (i : Piece) : ℝ × ℝ → ℝ := gc (ctr i) (rad i)

/-- The other candidates, for each arc. -/
noncomputable def K : Piece → Set (ℝ × ℝ)
  | .startLow => C₁ ∪ arc
  | .startUp => C₁ ∪ arc
  | .startBack => C₁ ∪ arc
  | .endLow => C₀ ∪ arc
  | .endUp => C₀ ∪ arc
  | .endBack => C₀ ∪ arc
  | .outer => C₀ ∪ C₁

theorem isClosed_C₀ : IsClosed C₀ := by
  sorry

theorem isClosed_C₁ : IsClosed C₁ := by
  sorry

theorem isClosed_arc : IsClosed arc := by
  sorry

theorem isClosed_K (i : Piece) : IsClosed (K i) := by
  sorry

theorem rad_pos (i : Piece) : 0 < rad i := by
  sorry

theorem contDiff_gc (a R : ℝ) : ContDiff ℝ 1 (gc a R) := by
  sorry

/-- A circle's equation along a step out along its radius. -/
theorem gc_out (a R : ℝ) (x n : ℝ × ℝ) (h1 : n.1 = x.1 - a) (h2 : n.2 = x.2)
    (hx : gc a R x = 0) (s : ℝ) : gc a R (x + s • n) = ((1 + s) ^ 2 - 1) * R ^ 2 := by
  sorry

/-- A circle's equation along a step in along its radius. -/
theorem gc_in (a R : ℝ) (x n : ℝ × ℝ) (h1 : n.1 = x.1 - a) (h2 : n.2 = x.2)
    (hx : gc a R x = 0) (s : ℝ) : gc a R (x - s • n) = ((1 - s) ^ 2 - 1) * R ^ 2 := by
  sorry

/-- A circle's gradient is not zero on the circle. -/
theorem regular_gc (a R : ℝ) (hR : 0 < R) (x : ℝ × ℝ) (hx : gc a R x = 0) :
    ∃ g' : ℝ × ℝ →L[ℝ] ℝ, HasStrictFDerivAt (gc a R) g' x ∧ g' ≠ 0 := by
  sorry

theorem g_zero (i : Piece) : ∀ y ∈ Q i, g i y = 0 := by
  sorry

theorem regular_g (i : Piece) :
    ∀ y ∈ Q i, ∃ g' : ℝ × ℝ →L[ℝ] ℝ, HasStrictFDerivAt (g i) g' y ∧ g' ≠ 0 := by
  sorry

/-- No arc touches another candidate. -/
theorem off_K (i : Piece) : ∀ y ∈ Q i, y ∉ K i := by
  sorry

theorem gc_zero_iff₀ (z : ℝ × ℝ) : gc (3 / 5) 1 z = 0 ↔ z ∈ C₀ := by
  sorry

theorem gc_zero_iff₁ (z : ℝ × ℝ) : gc (-(3 / 5)) 1 z = 0 ↔ z ∈ C₁ := by
  sorry

/-- Near a point of an arc the candidates are the arc's own circle and the others. -/
theorem near (i : Piece) : ∀ y ∈ Q i, ∀ᶠ z in 𝓝 y, (z ∈ M ↔ g i z = 0 ∨ z ∈ K i) := by
  sorry

/-- A point of each arc. -/
noncomputable def x₀ : Piece → ℝ × ℝ
  | .startLow => (3 / 5, -1)
  | .startUp => (3 / 5, 1)
  | .startBack => (-(2 / 5), 0)
  | .endLow => (-(3 / 5), -1)
  | .endUp => (-(3 / 5), 1)
  | .endBack => (2 / 5, 0)
  | .outer => (0, 8 / 5)

/-- The direction of the probes of each arc: out along the radius of its circle. -/
noncomputable def n (i : Piece) : ℝ × ℝ := ((x₀ i).1 - ctr i, (x₀ i).2)

theorem x₀_mem (i : Piece) : x₀ i ∈ Q i := by
  sorry

/-- Each arc's equation is above zero a small step out. -/
theorem g_pos (i : Piece) : ∀ᶠ s in 𝓝[>] (0 : ℝ), 0 < g i (x₀ i + s • n i) := by
  sorry

/-- Each arc's equation is below zero a small step in. -/
theorem g_neg (i : Piece) : ∀ᶠ s in 𝓝[>] (0 : ℝ), g i (x₀ i - s • n i) < 0 := by
  sorry

/-- The sweep holds every point of the disc at the start. -/
theorem mem_start {x : ℝ × ℝ} (h : (x.1 - 3 / 5) ^ 2 + x.2 ^ 2 ≤ 1) : x ∈ sweptI G := by
  sorry

/-- The sweep holds every point of the disc at the quarter turn. -/
theorem mem_mid {x : ℝ × ℝ} (h : x.1 ^ 2 + (x.2 - 3 / 5) ^ 2 ≤ 1) : x ∈ sweptI G := by
  sorry

/-- The sweep holds every point of the disc at the end. -/
theorem mem_end {x : ℝ × ℝ} (h : (x.1 + 3 / 5) ^ 2 + x.2 ^ 2 ≤ 1) : x ∈ sweptI G := by
  sorry

/-- The sweep holds no point lower than the disc ever reaches. -/
theorem notMem_below {x : ℝ × ℝ} (h : x.2 < -1) : x ∉ sweptI G := by
  sorry

/-- The sweep holds no point higher than the disc ever reaches. -/
theorem notMem_above {x : ℝ × ℝ} (h : 8 / 5 < x.2) : x ∉ sweptI G := by
  sorry

/-- The keep test of an arc: of its two probes, the sweep holds one and not the other. -/
def Kept (i : Piece) : Prop :=
  ∃ᶠ s in 𝓝[>] (0 : ℝ), (x₀ i + s • n i ∈ sweptI G ↔ x₀ i - s • n i ∉ sweptI G)

theorem kept_startLow : Kept .startLow := by
  sorry

theorem kept_endLow : Kept .endLow := by
  sorry

theorem kept_outer : Kept .outer := by
  sorry

theorem dropped_startUp : ¬ Kept .startUp := by
  sorry

theorem dropped_endUp : ¬ Kept .endUp := by
  sorry

theorem dropped_startBack : ¬ Kept .startBack := by
  sorry

theorem dropped_endBack : ¬ Kept .endBack := by
  sorry

/-- **The orbit, trimmed.** Off the four cut points, the boundary of the disc's sweep is
exactly the three arcs whose probes differ: the lower arc of the first circle, the lower arc
of the last, and the outer arc. The four arcs the sweep holds on both sides are dropped. -/
theorem frontier_trimmed :
    frontier (sweptI G) \ Cut = Q .startLow ∪ Q .endLow ∪ Q .outer := by
  sorry

theorem finite_Cut : Cut.Finite := by
  sorry

theorem one_lt_rank : 1 < Module.rank ℝ (ℝ × ℝ) := by
  sorry

/-- **The orbit's boundary, whole.** Four points hide no boundary in a plane, so the
boundary of the disc's sweep is the closure of the three kept arcs. -/
theorem frontier_eq :
    frontier (sweptI G) = closure (Q .startLow ∪ Q .endLow ∪ Q .outer) := by
  sorry

/-- The seven arcs do not meet. -/
theorem piece_unique {i j : Piece} {x : ℝ × ℝ} (hi : x ∈ Q i) (hj : x ∈ Q j) : i = j := by
  sorry

/-- The two ends of every patch are cut points. -/
theorem ends_mem_Cut (i : Piece) : σ i (lo i) ∈ Cut ∧ σ i (hi i) ∈ Cut := by
  sorry

theorem lo_lt_hi (i : Piece) : lo i < hi i := by
  sorry

theorem notMem_Cut {i : Piece} {v : ℝ} (hv : v ∈ Ioo (lo i) (hi i)) : σ i v ∉ Cut := by
  sorry

/-- A parameter whose point is no cut is strictly between the patch's ends. -/
theorem mem_Ioo_of_notMem_Cut {i : Piece} {v : ℝ} (hv : v ∈ Icc (lo i) (hi i))
    (hC : σ i v ∉ Cut) : v ∈ Ioo (lo i) (hi i) := by
  sorry

/-- The parameter of a patch, read off its point: the first coordinate, or for the two back
arcs the second. -/
noncomputable def back : Piece → ℝ × ℝ →L[ℝ] ℝ
  | .startBack => ContinuousLinearMap.snd ℝ ℝ ℝ
  | .endBack => ContinuousLinearMap.snd ℝ ℝ ℝ
  | _ => ContinuousLinearMap.fst ℝ ℝ ℝ

theorem back_σ (i : Piece) (v : ℝ) : back i (σ i v) = v := by
  sorry

theorem contDiffAt_arcX {a R s v : ℝ} (h : R ^ 2 - (v - a) ^ 2 ≠ 0) :
    ContDiffAt ℝ 1 (arcX a R s) v := by
  sorry

theorem contDiffAt_arcY {a R s v : ℝ} (h : R ^ 2 - v ^ 2 ≠ 0) :
    ContDiffAt ℝ 1 (arcY a R s) v := by
  sorry

theorem contDiffAt_σ {i : Piece} {v : ℝ} (hv : v ∈ Ioo (lo i) (hi i)) :
    ContDiffAt ℝ 1 (σ i) v := by
  sorry

/-- **The candidates are an arrangement.** The seven patches, each over a closed stretch of
its parameter, with the four cut points, meet every condition of `Arrangement`. -/
theorem arrangement : Arrangement σ (fun i => Icc (lo i) (hi i))
    (fun i v => fderiv ℝ (σ i) v) Cut := by
  sorry

/-- A piece's parameter at its probed point. -/
noncomputable def u₀ (i : Piece) : ℝ := back i (x₀ i)

theorem u₀_spec (i : Piece) : u₀ i ∈ Ioo (lo i) (hi i) ∧ σ i (u₀ i) = x₀ i := by
  sorry

/-- The probes' direction leaves the arc: along the arc's own parameter it does not move. -/
theorem n_off (i : Piece) (w : ℝ) : fderiv ℝ (σ i) (u₀ i) w ≠ n i := by
  sorry

/-- Every candidate point of the boundary is on one of the seven closed arcs. -/
theorem candidates : frontier (sweptI G) ⊆ ⋃ i, σ i '' Icc (lo i) (hi i) := by
  sorry

/-- The three faces: the lower arc of the first circle, the lower arc of the last, and the
outer arc, each over the open stretch of its parameter. -/
noncomputable def faces : Set (Face ℝ (ℝ × ℝ)) :=
  {⟨arcX (3 / 5) 1 (-1), Ioo 0 (8 / 5)⟩, ⟨arcX (-(3 / 5)) 1 (-1), Ioo (-(8 / 5)) 0⟩,
    ⟨arcX 0 (8 / 5) 1, Ioo (-(8 / 5)) (8 / 5)⟩}

/-- **The orbit's boundary representation.** The boundary of the disc's sweep is exactly
three faces, each an explicit surface over an explicit region of its parameter. The seven
candidates come from the contact conditions, and each is kept or dropped by its two probes;
the boundary itself is not used. -/
theorem isBRep : IsBRep faces Cut (sweptI G) := by
  sorry

end Orbit

end BRep
