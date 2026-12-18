import Mathlib

/-! The trim in a kernel's terms: the statements of `BRep/Regular.lean`. -/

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

/-! The statements of `BRep/Regular.lean`. -/


open Set Topology Filter

section Chart

variable {X : Type*} [TopologicalSpace X] {S M U Up Um : Set X}

/-- **A sheet with one side is never boundary.** If the two sides of a window share a point,
as they do where a candidate surface ends in the open, no point of the candidates in the
window is on the solid's boundary. The parity rule drops such a surface by itself. -/
theorem TwoSided.disjoint_frontier_of_sides_meet (h : TwoSided M U Up Um) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hM : frontier S ⊆ M) {y : X} (hyp : y ∈ Up)
    (hym : y ∈ Um) : Disjoint (M ∩ U) (frontier S) := by
  sorry

/-- **A flattening chart gives a window.** Let a chart take a neighbourhood of `x` into
`Y × ℝ`, and let the candidates near `x` be the points the chart sends to height zero,
together with a closed set that does not hold `x`. Then `x` has a window whose two sides
are where the chart's height is above zero and below it. -/
theorem exists_twoSided_of_flattening {Y : Type*} [TopologicalSpace Y]
    [LocallyConnectedSpace Y] (e : OpenPartialHomeomorph X (Y × ℝ)) {K : Set X}
    (hK : IsClosed K) {x : X} (hx : x ∈ e.source) (hx0 : (e x).2 = 0) (hxK : x ∉ K)
    (hM : ∀ᶠ y in 𝓝 x, (y ∈ M ↔ (e y).2 = 0 ∨ y ∈ K)) :
    ∃ U, IsOpen U ∧ x ∈ U ∧
      TwoSided M U (U ∩ {y | 0 < (e y).2}) (U ∩ {y | (e y).2 < 0}) := by
  sorry

/-- **A flattening chart makes a sheet.** -/
theorem isSheetAt_of_flattening {Y : Type*} [TopologicalSpace Y] [LocallyConnectedSpace Y]
    (e : OpenPartialHomeomorph X (Y × ℝ)) {K : Set X} (hK : IsClosed K) {x : X}
    (hx : x ∈ e.source) (hx0 : (e x).2 = 0) (hxK : x ∉ K)
    (hM : ∀ᶠ y in 𝓝 x, (y ∈ M ↔ (e y).2 = 0 ∨ y ∈ K)) : IsSheetAt M x := by
  sorry

/-- **No boundary hides in the cuts.** Let the cut set have no interior, and let each of its
points have small neighbourhoods that the cuts do not disconnect (as a curve does not
disconnect a ball in space, nor a point a disc). Then every boundary point of a solid is a
limit of boundary points off the cuts: the whole boundary is the closure of what the trim
keeps. -/
theorem frontier_subset_closure_sdiff {C : Set X} (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hC : interior C = ∅)
    (hloc : ∀ x ∈ C, ∀ O ∈ 𝓝 x, ∃ N, IsOpen N ∧ x ∈ N ∧ N ⊆ O ∧ IsPreconnected (N \ C)) :
    frontier S ⊆ closure (frontier S \ C) := by
  sorry

/-- **The whole boundary from the kept pieces.** Where no boundary hides in the cuts, the
solid's boundary is the closure of the pieces the trim keeps. -/
theorem frontier_eq_closure_of_trim {C : Set X} {ι : Type*} {P : ι → Set X} {kept : Set ι}
    (h : frontier S \ C = ⋃ i ∈ kept, P i) (hthin : frontier S ⊆ closure (frontier S \ C)) :
    frontier S = closure (⋃ i ∈ kept, P i) := by
  sorry

/-- **The whole boundary, cut by cut.** If each cut point is a limit of kept pieces or is off
the boundary (strictly inside the solid, or outside it), the boundary is the closure of the
kept pieces. A cut that kept pieces come up to is so an edge of the result, and no other cut
is on it. -/
theorem frontier_eq_closure_of_cuts {C : Set X} {ι : Type*} {P : ι → Set X} {kept : Set ι}
    (h : frontier S \ C = ⋃ i ∈ kept, P i)
    (hC : ∀ x ∈ C, x ∈ closure (⋃ i ∈ kept, P i) ∨ x ∉ frontier S) :
    frontier S = closure (⋃ i ∈ kept, P i) := by
  sorry

/-- **The image of a region under a map that is open inside it is a solid.** Let `Φ` carry
a set `A` of parameters that is the closure of its interior (a face's region and a stretch
of time, for a sweep), and let `Φ` take open sets inside `A` to open sets. Then the image is
the closure of its interior: no sheet or thread hangs off it. -/
theorem regular_image {Y : Type*} [TopologicalSpace Y] {Φ : Y → X} {A : Set Y}
    (hΦ : ContinuousOn Φ A) (hA : A ⊆ closure (interior A))
    (hopen : IsOpen (Φ '' interior A)) : Φ '' A ⊆ closure (interior (Φ '' A)) := by
  sorry

/-- **Zero on one side.** With time divided into spans, a point of the candidates in a window
is on the sweep's boundary exactly when, of a probe on each side, one is held in no span
and the other in some span. -/
theorem TwoSided.mem_frontier_iff_count {T ι : Type*} [Fintype ι] {g : X → T → ℝ}
    {W : ι → Set T} (hcover : ⋃ i, W i = univ) (h : TwoSided M U Up Um)
    (hS : IsClosed (swept g)) (hreg : swept g ⊆ closure (interior (swept g)))
    (hM : frontier (swept g) ⊆ M) {x yp ym : X} (hx : x ∈ M ∩ U) (hyp : yp ∈ Up)
    (hym : ym ∈ Um) :
    x ∈ frontier (swept g) ↔ (count g W yp = 0 ↔ count g W ym ≠ 0) := by
  sorry

end Chart

section Normed

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E]

/-- A ball less its centre is connected, in a space of two dimensions or more. -/
theorem isPreconnected_ball_sdiff_center (h : 1 < Module.rank ℝ E) (x : E) (ε : ℝ) :
    IsPreconnected (Metric.ball x ε \ {x}) := by
  sorry

/-- **Finitely many cut points hide no boundary**, in a space of two dimensions or more. -/
theorem frontier_subset_closure_sdiff_of_finite (h : 1 < Module.rank ℝ E) {S C : Set E}
    (hS : IsClosed S) (hreg : S ⊆ closure (interior S)) (hC : C.Finite) :
    frontier S ⊆ closure (frontier S \ C) := by
  sorry

end Normed

/-- **The image of a region under a regular map is a solid.** If `Φ` has an invertible
derivative at every point inside `A`, it is open there, so the image of `A` is the closure
of its interior. For a sweep, `A` is a face's region and a stretch of time, and the
condition is that the face is nowhere carried along itself. -/
theorem regular_image_of_hasStrictFDerivAt {E F : Type*} [NormedAddCommGroup E]
    [NormedSpace ℝ E] [NormedAddCommGroup F] [NormedSpace ℝ F] [CompleteSpace E] {Φ : E → F}
    {A : Set E} (hΦ : ContinuousOn Φ A) (hA : A ⊆ closure (interior A))
    (hd : ∀ a ∈ interior A, ∃ Φ' : E ≃L[ℝ] F, HasStrictFDerivAt Φ (Φ' : E →L[ℝ] F) a) :
    Φ '' A ⊆ closure (interior (Φ '' A)) := by
  sorry

section Implicit

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] [CompleteSpace E] {S M : Set E}

/-- A function with a positive derivative at a zero is positive just after it. -/
theorem eventually_pos_right_of_deriv_pos {h : ℝ → ℝ} {a h' : ℝ} (hd : HasDerivAt h h' a)
    (h0 : h a = 0) (hpos : 0 < h') : ∀ᶠ s in 𝓝[>] a, 0 < h s := by
  sorry

/-- A statement that holds for every small step holds for arbitrarily small steps. -/
theorem frequently_of_forall_small {p : ℝ → Prop} {δ : ℝ} (hδ : 0 < δ)
    (h : ∀ s, 0 < s → s < δ → p s) : ∃ᶠ s in 𝓝[>] (0 : ℝ), p s := by
  sorry

/-- A statement that fails for every small step does not hold for arbitrarily small steps. -/
theorem not_frequently_of_forall_small {p : ℝ → Prop} {δ : ℝ} (hδ : 0 < δ)
    (h : ∀ s, 0 < s → s < δ → ¬ p s) : ¬ ∃ᶠ s in 𝓝[>] (0 : ℝ), p s := by
  sorry

/-- A statement that holds for every small step holds for all steps small enough. -/
theorem eventually_of_forall_small {p : ℝ → Prop} {δ : ℝ} (hδ : 0 < δ)
    (h : ∀ s, 0 < s → s < δ → p s) : ∀ᶠ s in 𝓝[>] (0 : ℝ), p s := by
  sorry

/-- **A regular point of an equation has a window.** Let the candidates near `x` be the zero
set of a function `g`, together with a closed set that does not hold `x`. If the gradient of
`g` at `x` is not zero, `x` has a window whose two sides are where `g` is above zero and
below it. -/
theorem exists_twoSided_of_implicit {K : Set E} {g : E → ℝ} {g' : E →L[ℝ] ℝ} {x : E}
    (hg : HasStrictFDerivAt g g' x) (hg' : g' ≠ 0) (hgx : g x = 0) (hK : IsClosed K)
    (hxK : x ∉ K) (hM : ∀ᶠ y in 𝓝 x, (y ∈ M ↔ g y = 0 ∨ y ∈ K)) :
    ∃ U, IsOpen U ∧ x ∈ U ∧ TwoSided M U (U ∩ {y | 0 < g y}) (U ∩ {y | g y < 0}) := by
  sorry

/-- **A regular point of an equation is on a sheet.** -/
theorem isSheetAt_of_implicit {K : Set E} {g : E → ℝ} {g' : E →L[ℝ] ℝ} {x : E}
    (hg : HasStrictFDerivAt g g' x) (hg' : g' ≠ 0) (hgx : g x = 0) (hK : IsClosed K)
    (hxK : x ∉ K) (hM : ∀ᶠ y in 𝓝 x, (y ∈ M ↔ g y = 0 ∨ y ∈ K)) : IsSheetAt M x := by
  sorry

/-- **Probes across a regular point.** With the candidates as in the last theorem, let two
points come to `x`, one where `g` is above zero and one where it is below. Once they are
near enough, `x` is on the solid's boundary exactly when one of them is in the solid and the
other is not. -/
theorem eventually_mem_frontier_iff_probes {α : Type*} {l : Filter α} {K : Set E}
    {g : E → ℝ} {g' : E →L[ℝ] ℝ} {x : E} (hS : IsClosed S) (hreg : S ⊆ closure (interior S))
    (hfr : frontier S ⊆ M) (hg : HasStrictFDerivAt g g' x) (hg' : g' ≠ 0) (hgx : g x = 0)
    (hK : IsClosed K) (hxK : x ∉ K) (hM : ∀ᶠ y in 𝓝 x, (y ∈ M ↔ g y = 0 ∨ y ∈ K))
    {yp ym : α → E} (hyp : Tendsto yp l (𝓝 x)) (hym : Tendsto ym l (𝓝 x))
    (hgp : ∀ᶠ s in l, 0 < g (yp s)) (hgm : ∀ᶠ s in l, g (ym s) < 0) :
    ∀ᶠ s in l, (x ∈ frontier S ↔ (yp s ∈ S ↔ ym s ∉ S)) := by
  sorry

omit [CompleteSpace E] in
/-- A step along a direction comes back to its start. -/
theorem tendsto_step (x n : E) : Tendsto (fun s : ℝ => x + s • n) (𝓝[>] 0) (𝓝 x) := by
  sorry

omit [CompleteSpace E] in
/-- A step back along a direction comes back to its start. -/
theorem tendsto_step_back (x n : E) : Tendsto (fun s : ℝ => x - s • n) (𝓝[>] 0) (𝓝 x) := by
  sorry

omit [CompleteSpace E] in
/-- The derivative of a function along a line through a point. -/
theorem hasDerivAt_along {g : E → ℝ} {g' : E →L[ℝ] ℝ} {x : E} (hg : HasFDerivAt g g' x)
    (n : E) : HasDerivAt (fun s : ℝ => g (x + s • n)) (g' n) 0 := by
  sorry

omit [CompleteSpace E] in
/-- **A gradient that is not zero, without computing it.** If `g` is zero at `x` and grows
at least in proportion to the step along some direction `n`, its derivative along `n` is
above zero. -/
theorem fderiv_pos_of_growth {g : E → ℝ} {g' : E →L[ℝ] ℝ} {x n : E} (hg : HasFDerivAt g g' x)
    (hgx : g x = 0) {c : ℝ} (hc : 0 < c)
    (hgrow : ∀ᶠ s in 𝓝[>] (0 : ℝ), c * s ≤ g (x + s • n)) : 0 < g' n := by
  sorry

omit [CompleteSpace E] in
/-- A smooth function that grows along some direction from a zero has, there, a strict
derivative that is not zero. -/
theorem exists_hasStrictFDerivAt_ne_zero {g : E → ℝ} {x n : E} (hg : ContDiffAt ℝ 1 g x)
    (hgx : g x = 0) {c : ℝ} (hc : 0 < c)
    (hgrow : ∀ᶠ s in 𝓝[>] (0 : ℝ), c * s ≤ g (x + s • n)) :
    ∃ g' : E →L[ℝ] ℝ, HasStrictFDerivAt g g' x ∧ g' ≠ 0 := by
  sorry

/-- A point the solid holds strictly inside at some instant is inside the sweep. -/
theorem mem_interior_sweptI {X : Type*} [TopologicalSpace X] {G : X → ℝ → ℝ}
    (hG : Continuous (Function.uncurry G)) {x : X} {t : ℝ} (ht : t ∈ Icc (0 : ℝ) 1)
    (h : G x t < 0) : x ∈ interior (sweptI G) := by
  sorry

/-- **A sweep is a solid.** If every point the solid holds at an instant is a limit of
points it holds strictly inside at that instant, the sweep is the closure of its interior:
it has no sheet or thread hanging off it. -/
theorem regular_sweptI {X : Type*} [TopologicalSpace X] {G : X → ℝ → ℝ}
    (hG : Continuous (Function.uncurry G))
    (h : ∀ x, ∀ t ∈ Icc (0 : ℝ) 1, G x t ≤ 0 → x ∈ closure {y | G y t < 0}) :
    sweptI G ⊆ closure (interior (sweptI G)) := by
  sorry

/-- **The trim by equations.** The candidates are cut into connected pieces. Each piece
lies on the zero set of its own function `g i`, whose gradient is nowhere zero on the piece,
and near each of its points the candidates are that zero set and a closed set `K i` (the
other candidates) that misses the piece. Give each piece a point `x i` and a direction
`n i` along which `g i` rises. Then off the cuts the boundary is exactly the pieces for
which, of the two probes a small step from `x i` along `n i` and against it, the solid holds
one and not the other. -/
theorem trim_by_equations (hS : IsClosed S) (hreg : S ⊆ closure (interior S))
    (hfr : frontier S ⊆ M) {ι : Type*} (C : Set E) (P : ι → Set E)
    (hcover : M \ C = ⋃ i, P i) (hP : ∀ i, IsPreconnected (P i)) (g : ι → E → ℝ)
    (K : ι → Set E) (hK : ∀ i, IsClosed (K i))
    (hd : ∀ i, ∀ y ∈ P i, ∃ g' : E →L[ℝ] ℝ, HasStrictFDerivAt (g i) g' y ∧ g' ≠ 0)
    (hzero : ∀ i, ∀ y ∈ P i, g i y = 0) (hoff : ∀ i, ∀ y ∈ P i, y ∉ K i)
    (hloc : ∀ i, ∀ y ∈ P i, ∀ᶠ z in 𝓝 y, (z ∈ M ↔ g i z = 0 ∨ z ∈ K i))
    (x n : ι → E) (hx : ∀ i, x i ∈ P i)
    (hpos : ∀ i, ∀ᶠ s in 𝓝[>] (0 : ℝ), 0 < g i (x i + s • n i))
    (hneg : ∀ i, ∀ᶠ s in 𝓝[>] (0 : ℝ), g i (x i - s • n i) < 0) :
    frontier S \ C =
      ⋃ i ∈ {i | ∃ᶠ s in 𝓝[>] (0 : ℝ), (x i + s • n i ∈ S ↔ x i - s • n i ∉ S)}, P i := by
  sorry

end Implicit

section Patch

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E] [FiniteDimensional ℝ V] [FiniteDimensional ℝ E]

omit [FiniteDimensional ℝ E] in
/-- A linear map into a space of one more dimension misses some direction. -/
theorem exists_off_tangent (A : V →L[ℝ] E)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) : ∃ ν : E, ∀ w, A w ≠ ν := by
  sorry

/-- **A regular patch thickens.** A patch whose derivative at a point is one to one, in a
space of one more dimension than its parameters, with a direction `ν` off its tangent plane:
the map `(u, s) ↦ σ u + s • ν` has an invertible derivative there. -/
theorem hasStrictFDerivAt_thickening {σ : V → E} {A : V →L[ℝ] E} {u₀ : V} {ν : E}
    (hσ : HasStrictFDerivAt σ A u₀) (hinj : Function.Injective A) (hν : ∀ w, A w ≠ ν)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) :
    ∃ Ψ' : (V × ℝ) ≃L[ℝ] E,
      HasStrictFDerivAt (fun p : V × ℝ => σ p.1 + p.2 • ν) (Ψ' : V × ℝ →L[ℝ] E)
        (u₀, 0) := by
  sorry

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

/-- **The window on an arrangement.** At a point of a patch off the cuts, with `ν` a
direction off the patch's tangent plane, the points `σ j u' + s • ν` for `u'` near `u` and
`s` small make up a window, with `s` above zero and below it for its two sides. -/
theorem Arrangement.exists_twoSided (hA : Arrangement σ D A C)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) {j : ι} {u : V} (hu : u ∈ D j)
    (huC : σ j u ∉ C) {ν : E} (hν : ∀ w, A j u w ≠ ν) :
    ∃ ρ r : ℝ, 0 < ρ ∧ 0 < r ∧
      TwoSided (⋃ k, σ k '' D k)
        ((fun p : V × ℝ => σ j p.1 + p.2 • ν) '' (Metric.ball u ρ ×ˢ Ioo (-r) r))
        ((fun p : V × ℝ => σ j p.1 + p.2 • ν) '' (Metric.ball u ρ ×ˢ Ioo (0 : ℝ) r))
        ((fun p : V × ℝ => σ j p.1 + p.2 • ν) '' (Metric.ball u ρ ×ˢ Ioo (-r) (0 : ℝ))) := by
  sorry

/-- An arrangement is a single sheet at every point off its cuts. -/
theorem Arrangement.isSheetAt (hA : Arrangement σ D A C)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) {j : ι} {u : V} (hu : u ∈ D j)
    (huC : σ j u ∉ C) : IsSheetAt (⋃ k, σ k '' D k) (σ j u) := by
  sorry

/-- **One decision per face.** The image of a connected region of a patch's parameters that
misses the cuts is wholly on the solid's boundary or wholly off it. -/
theorem Arrangement.face_subset_frontier_or_disjoint (hA : Arrangement σ D A C)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k) {j : ι}
    {R : Set V} (hR : IsPreconnected R) (hRsub : R ⊆ D j \ σ j ⁻¹' C) :
    σ j '' R ⊆ frontier S ∨ Disjoint (σ j '' R) (frontier S) := by
  sorry

/-- **The boundary as trimmed faces.** Let the candidates of a solid be an arrangement of
patches, and cut each patch's parameters, off the cuts, into connected regions `Q j a`. Then
off the cuts the solid's boundary is exactly the faces `σ j '' Q j a` that have a point on
it. -/
theorem Arrangement.trim (hA : Arrangement σ D A C)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k) {κ : Type*}
    (Q : ι → κ → Set V) (hQ : ∀ j, D j \ σ j ⁻¹' C = ⋃ a, Q j a)
    (hQc : ∀ j a, IsPreconnected (Q j a)) :
    frontier S \ C =
      ⋃ p ∈ {p : ι × κ | ∃ u ∈ Q p.1 p.2, σ p.1 u ∈ frontier S}, σ p.1 '' Q p.1 p.2 := by
  sorry

/-- **The boundary as trimmed faces, decided by probes.** Give each region a point `u p` of
its own and a direction `ν p` off the patch's tangent plane there. Then off the cuts the
boundary is exactly the faces for which, of the two probes a small step from the face along
`ν p` and against it, the solid holds one and not the other. -/
theorem Arrangement.trim_probes (hA : Arrangement σ D A C)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k) {κ : Type*}
    (Q : ι → κ → Set V) (hQ : ∀ j, D j \ σ j ⁻¹' C = ⋃ a, Q j a)
    (hQc : ∀ j a, IsPreconnected (Q j a)) (u : ι × κ → V) (ν : ι × κ → E)
    (hu : ∀ p, u p ∈ Q p.1 p.2) (hν : ∀ p w, A p.1 (u p) w ≠ ν p) :
    frontier S \ C =
      ⋃ p ∈ {p : ι × κ | ∃ᶠ s in 𝓝[>] (0 : ℝ),
        (σ p.1 (u p) + s • ν p ∈ S ↔ σ p.1 (u p) - s • ν p ∉ S)}, σ p.1 '' Q p.1 p.2 := by
  sorry

omit [Finite ι] [FiniteDimensional ℝ V] [FiniteDimensional ℝ E] in
/-- A face's closure is the surface over the closure of its region. -/
theorem Arrangement.closure_face (hA : Arrangement σ D A C) {j : ι} {R : Set V}
    (hR : R ⊆ D j) : closure (σ j '' R) = σ j '' closure R := by
  sorry

end Patch


end BRep
