import Mathlib

/-! A worked Boolean with a crease: the statements of `BRep/Corner.lean`. -/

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

/-! The definitions of `BRep/Finite.lean`. -/

section


open Set Topology Filter

variable {X T : Type*} {F : X → T → ℝ}

variable [TopologicalSpace X] [TopologicalSpace T]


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

/-! The statements of `BRep/Corner.lean`. -/

namespace Corner

open Set Topology Filter

/-- Two half-planes: left of the second axis for `false`, below the first axis for `true`. -/
def F (p : ℝ × ℝ) (b : Bool) : ℝ := cond b p.2 p.1

/-- The four half-lines the two axes are cut into at the origin. -/
inductive Arm
  | up
  | down
  | right
  | left

/-- The pieces: the two halves of each half-plane's boundary. -/
def P : Arm → Set (ℝ × ℝ)
  | .up => {p | p.1 = 0 ∧ 0 < p.2}
  | .down => {p | p.1 = 0 ∧ p.2 < 0}
  | .right => {p | p.2 = 0 ∧ 0 < p.1}
  | .left => {p | p.2 = 0 ∧ p.1 < 0}

/-- The half-plane each piece is the boundary of. -/
def τ : Arm → ℝ × ℝ → Bool
  | .up, _ => false
  | .down, _ => false
  | .right, _ => true
  | .left, _ => true

theorem continuous_F : Continuous (Function.uncurry F) := by
  sorry

theorem swept_eq : swept F = {p | p.1 ≤ 0 ∨ p.2 ≤ 0} := by
  sorry

theorem isPreconnected_P (i : Arm) : IsPreconnected (P i) := by
  sorry

/-- Each piece lies on the boundary of its half-plane. -/
theorem touch (i : Arm) : ∀ p ∈ P i, F p (τ i p) = 0 := by
  sorry

/-- No piece meets the crease: the other half-plane touches no point of it. -/
theorem not_crease (i : Arm) : ∀ p ∈ P i, ¬ Crease F (τ i p) p := by
  sorry

/-- Along a piece the piece's own half-plane holds no point strictly inside. -/
theorem unfolded (i : Arm) : ∀ p ∈ P i, Unfolded F (P i) (τ i p) p := by
  sorry

/-- Each piece has an outside: a step off it leaves its own half-plane. -/
theorem outward (i : Arm) : ∀ p ∈ P i, (∀ t, 0 ≤ F p t) → Outward F (τ i p) p := by
  sorry

/-- **The trim of regular pieces, applied to a Boolean union with a crease.** Off the
origin, the boundary of the union of the two half-planes is the upper half of the second
axis and the right half of the first: the two pieces with a point that neither half-plane
holds strictly inside. -/
theorem frontier_by_trim :
    frontier (swept F) \ {((0 : ℝ), (0 : ℝ))} = P .up ∪ P .right := by
  sorry

/-- The candidates: the two axes, whole. -/
def M : Set (ℝ × ℝ) := {p | p.1 = 0 ∨ p.2 = 0}

theorem compl_swept : (swept F)ᶜ = Ioi (0 : ℝ) ×ˢ Ioi (0 : ℝ) := by
  sorry

/-- The union's boundary, found directly: its points with neither coordinate negative. -/
theorem frontier_eq : frontier (swept F) = swept F ∩ Ici (0 : ℝ) ×ˢ Ici (0 : ℝ) := by
  sorry

/-- The union is the closure of its interior. -/
theorem regular : swept F ⊆ closure (interior (swept F)) := by
  sorry

theorem frontier_subset_M : frontier (swept F) ⊆ M := by
  sorry

/-- Cut at the origin, the two axes are the four half-lines. -/
theorem cover : M \ {((0 : ℝ), (0 : ℝ))} = ⋃ i, P i := by
  sorry

/-- The first axis is a single sheet along any stretch that misses the origin. -/
theorem sheet_first {W : Set ℝ} (hW : IsPreconnected W) (hWo : IsOpen W) (h0 : (0 : ℝ) ∉ W)
    {a : ℝ} (ha : a ∈ W) : IsSheetAt M (a, (0 : ℝ)) := by
  sorry

/-- The second axis is a single sheet along any stretch that misses the origin. -/
theorem sheet_second {W : Set ℝ} (hW : IsPreconnected W) (hWo : IsOpen W) (h0 : (0 : ℝ) ∉ W)
    {b : ℝ} (hb : b ∈ W) : IsSheetAt M ((0 : ℝ), b) := by
  sorry

/-- Off the origin the two axes are everywhere a single sheet. -/
theorem isSheetAt_M : ∀ p ∈ M \ {((0 : ℝ), (0 : ℝ))}, IsSheetAt M p := by
  sorry

theorem mem_swept_iff (p : ℝ × ℝ) : p ∈ swept F ↔ p.1 ≤ 0 ∨ p.2 ≤ 0 := by
  sorry

/-- The function whose zero set each half-line lies on: the first coordinate for the two on
the second axis, the second coordinate for the two on the first. -/
def g : Arm → ℝ × ℝ → ℝ
  | .up => Prod.fst
  | .down => Prod.fst
  | .right => Prod.snd
  | .left => Prod.snd

/-- The other candidate, for each half-line: the axis it is not on. -/
def K : Arm → Set (ℝ × ℝ)
  | .up => {p | p.2 = 0}
  | .down => {p | p.2 = 0}
  | .right => {p | p.1 = 0}
  | .left => {p | p.1 = 0}

/-- A point of each half-line. -/
def x₀ : Arm → ℝ × ℝ
  | .up => (0, 1)
  | .down => (0, -1)
  | .right => (1, 0)
  | .left => (-1, 0)

/-- A direction across each half-line. -/
def n : Arm → ℝ × ℝ
  | .up => (1, 0)
  | .down => (1, 0)
  | .right => (0, 1)
  | .left => (0, 1)

theorem isClosed_K (i : Arm) : IsClosed (K i) := by
  sorry

theorem fst_ne_zero : ContinuousLinearMap.fst ℝ ℝ ℝ ≠ 0 := by
  sorry

theorem snd_ne_zero : ContinuousLinearMap.snd ℝ ℝ ℝ ≠ 0 := by
  sorry

theorem regular_g (i : Arm) (y : ℝ × ℝ) :
    ∃ g' : ℝ × ℝ →L[ℝ] ℝ, HasStrictFDerivAt (g i) g' y ∧ g' ≠ 0 := by
  sorry

theorem mem_M_iff (i : Arm) (z : ℝ × ℝ) : z ∈ M ↔ g i z = 0 ∨ z ∈ K i := by
  sorry

/-- **The trim by equations, applied to the same union.** The candidates are the two axes
whole; the one cut is the origin, where they cross. Each half-line is kept or dropped by two
probes, a small step to either side of one of its points, and nothing is used of the union
but whether it holds a probe. The two half-lines whose probes differ are kept; the other
two, which lie inside the union, are dropped. -/
theorem frontier_by_sheets :
    frontier (swept F) \ {((0 : ℝ), (0 : ℝ))} = P .up ∪ P .right := by
  sorry

end Corner

end BRep
