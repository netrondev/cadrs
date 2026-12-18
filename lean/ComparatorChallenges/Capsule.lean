import Mathlib

/-! A worked sweep in space, with curved faces: the statements of `BRep/Capsule.lean`. -/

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

/-! The statements of `BRep/Capsule.lean`. -/

namespace Capsule

open Set Topology Filter

variable {P : Type*} [NormedAddCommGroup P] [InnerProductSpace ℝ P]

/-- The ball at the instant `t`: within the unit ball about the point at height `t` on the
axis where the value is zero or less. -/
def G (x : P × ℝ) (t : ℝ) : ℝ := ‖x.1‖ ^ 2 + (x.2 - t) ^ 2 - 1

/-- The sphere at the start. -/
def sphere₀ : Set (P × ℝ) := {x | ‖x.1‖ ^ 2 + x.2 ^ 2 = 1}

/-- The sphere at the end. -/
def sphere₁ : Set (P × ℝ) := {x | ‖x.1‖ ^ 2 + (x.2 - 1) ^ 2 = 1}

/-- The tube the equator draws. -/
def tube : Set (P × ℝ) := {x | ‖x.1‖ ^ 2 = 1 ∧ x.2 ∈ Icc (0 : ℝ) 1}

/-- The candidates. -/
def M : Set (P × ℝ) := sphere₀ ∪ sphere₁ ∪ tube

/-- The cuts: the circles where the tube leaves the two spheres, and the circle where the
spheres cross. -/
def C : Set (P × ℝ) :=
  {x | ‖x.1‖ ^ 2 = 1 ∧ x.2 = 0} ∪ {x | ‖x.1‖ ^ 2 = 1 ∧ x.2 = 1} ∪
    {x | ‖x.1‖ ^ 2 = 3 / 4 ∧ x.2 = 1 / 2}

/-- The seven pieces. -/
inductive Piece
  | startOuter
  | startBand
  | startInner
  | endInner
  | endBand
  | endOuter
  | side

/-- The pieces as sets. -/
def Q : Piece → Set (P × ℝ)
  | .startOuter => {x | ‖x.1‖ ^ 2 + x.2 ^ 2 = 1 ∧ x.2 < 0}
  | .startBand => {x | ‖x.1‖ ^ 2 + x.2 ^ 2 = 1 ∧ 0 < x.2 ∧ x.2 < 1 / 2}
  | .startInner => {x | ‖x.1‖ ^ 2 + x.2 ^ 2 = 1 ∧ 1 / 2 < x.2}
  | .endInner => {x | ‖x.1‖ ^ 2 + (x.2 - 1) ^ 2 = 1 ∧ x.2 < 1 / 2}
  | .endBand => {x | ‖x.1‖ ^ 2 + (x.2 - 1) ^ 2 = 1 ∧ 1 / 2 < x.2 ∧ x.2 < 1}
  | .endOuter => {x | ‖x.1‖ ^ 2 + (x.2 - 1) ^ 2 = 1 ∧ 1 < x.2}
  | .side => {x | ‖x.1‖ ^ 2 = 1 ∧ 0 < x.2 ∧ x.2 < 1}

omit [InnerProductSpace ℝ P] in
theorem continuous_G : Continuous (Function.uncurry (G (P := P))) := by
  sorry

omit [InnerProductSpace ℝ P] in
theorem hasDerivAt_G (x : P × ℝ) (t : ℝ) : HasDerivAt (G x) (-2 * (x.2 - t)) t := by
  sorry

omit [InnerProductSpace ℝ P] in
theorem deriv_G (x : P × ℝ) (t : ℝ) : deriv (G x) t = -2 * (x.2 - t) := by
  sorry

omit [InnerProductSpace ℝ P] in
theorem mem_sweptI_iff (x : P × ℝ) :
    x ∈ sweptI G ↔ ∃ t ∈ Icc (0 : ℝ) 1, ‖x.1‖ ^ 2 + (x.2 - t) ^ 2 ≤ 1 := by
  sorry

theorem norm_sq_smul (a : ℝ) (p : P) : ‖a • p‖ ^ 2 = a ^ 2 * ‖p‖ ^ 2 := by
  sorry

/-- The sweep is a solid: the closure of its interior. -/
theorem regular : sweptI (G (P := P)) ⊆ closure (interior (sweptI G)) := by
  sorry

omit [InnerProductSpace ℝ P] in
/-- **The candidates are complete**: the boundary of the sweep lies on the two spheres and
the tube, by the contact conditions. -/
theorem frontier_subset_M : frontier (sweptI (G (P := P))) ⊆ M := by
  sorry

omit [InnerProductSpace ℝ P] in
/-- Cut along the three circles, the candidates are the seven pieces. -/
theorem cover : (M : Set (P × ℝ)) \ C = ⋃ i, Q i := by
  sorry

omit [InnerProductSpace ℝ P] in
theorem setOf_norm_sq_lt (a : ℝ) : {p : P | ‖p‖ ^ 2 < a} = Metric.ball 0 (√a) := by
  sorry

/-- The part of a unit sphere above a level is connected. -/
theorem isPreconnected_cap_above (c h : ℝ) (hh : 0 ≤ h) :
    IsPreconnected {x : P × ℝ | ‖x.1‖ ^ 2 + (x.2 - c) ^ 2 = 1 ∧ c + h < x.2} := by
  sorry

/-- The part of a unit sphere below a level is connected. -/
theorem isPreconnected_cap_below (c h : ℝ) (hh : 0 ≤ h) :
    IsPreconnected {x : P × ℝ | ‖x.1‖ ^ 2 + (x.2 - c) ^ 2 = 1 ∧ x.2 < c - h} := by
  sorry

/-- A band of a unit sphere between two levels, short of its poles, is connected, in a space
of three dimensions or more. -/
theorem isPreconnected_band (hP : 1 < Module.rank ℝ P) (c a b : ℝ) (ha : -1 ≤ a)
    (hb : b ≤ 1) :
    IsPreconnected
      {x : P × ℝ | ‖x.1‖ ^ 2 + (x.2 - c) ^ 2 = 1 ∧ c + a < x.2 ∧ x.2 < c + b} := by
  sorry

/-- Each piece is connected. -/
theorem isPreconnected_Q (hP : 1 < Module.rank ℝ P) (i : Piece) :
    IsPreconnected (Q (P := P) i) := by
  sorry

/-- The unit sphere about the point at height `c` on the axis, as an equation. -/
def gs (c : ℝ) (x : P × ℝ) : ℝ := ‖x.1‖ ^ 2 + (x.2 - c) ^ 2 - 1

/-- The tube, as an equation. -/
def gt (x : P × ℝ) : ℝ := ‖x.1‖ ^ 2 - 1

/-- The equation of the surface each piece lies on. -/
def g : Piece → P × ℝ → ℝ
  | .startOuter => gs 0
  | .startBand => gs 0
  | .startInner => gs 0
  | .endInner => gs 1
  | .endBand => gs 1
  | .endOuter => gs 1
  | .side => gt

/-- The other candidates, for each piece. -/
def K : Piece → Set (P × ℝ)
  | .startOuter => sphere₁ ∪ tube
  | .startBand => sphere₁ ∪ tube
  | .startInner => sphere₁ ∪ tube
  | .endInner => sphere₀ ∪ tube
  | .endBand => sphere₀ ∪ tube
  | .endOuter => sphere₀ ∪ tube
  | .side => sphere₀ ∪ sphere₁

omit [InnerProductSpace ℝ P] in
theorem isClosed_sphere₀ : IsClosed (sphere₀ : Set (P × ℝ)) := by
  sorry

omit [InnerProductSpace ℝ P] in
theorem isClosed_sphere₁ : IsClosed (sphere₁ : Set (P × ℝ)) := by
  sorry

omit [InnerProductSpace ℝ P] in
theorem isClosed_tube : IsClosed (tube : Set (P × ℝ)) := by
  sorry

omit [InnerProductSpace ℝ P] in
theorem isClosed_K (i : Piece) : IsClosed (K (P := P) i) := by
  sorry

theorem contDiff_gs (c : ℝ) : ContDiff ℝ 1 (gs (P := P) c) := by
  sorry

theorem contDiff_gt : ContDiff ℝ 1 (gt (P := P)) := by
  sorry

theorem norm_sq_add_smul (p : P) (s : ℝ) : ‖p + s • p‖ ^ 2 = (1 + s) ^ 2 * ‖p‖ ^ 2 := by
  sorry

theorem norm_sq_sub_smul (p : P) (s : ℝ) : ‖p - s • p‖ ^ 2 = (1 - s) ^ 2 * ‖p‖ ^ 2 := by
  sorry

/-- A sphere's equation along a step out along its radius. -/
theorem gs_out (c : ℝ) (x n : P × ℝ) (h1 : n.1 = x.1) (h2 : n.2 = x.2 - c)
    (hx : gs c x = 0) (s : ℝ) : gs c (x + s • n) = (1 + s) ^ 2 - 1 := by
  sorry

/-- A sphere's equation along a step in along its radius. -/
theorem gs_in (c : ℝ) (x n : P × ℝ) (h1 : n.1 = x.1) (h2 : n.2 = x.2 - c)
    (hx : gs c x = 0) (s : ℝ) : gs c (x - s • n) = (1 - s) ^ 2 - 1 := by
  sorry

/-- The tube's equation along a step out from the axis. -/
theorem gt_out (x n : P × ℝ) (h1 : n.1 = x.1) (hx : gt x = 0) (s : ℝ) :
    gt (x + s • n) = (1 + s) ^ 2 - 1 := by
  sorry

/-- The tube's equation along a step in toward the axis. -/
theorem gt_in (x n : P × ℝ) (h1 : n.1 = x.1) (hx : gt x = 0) (s : ℝ) :
    gt (x - s • n) = (1 - s) ^ 2 - 1 := by
  sorry

/-- A sphere's gradient is not zero on the sphere. -/
theorem regular_gs (c : ℝ) (x : P × ℝ) (hx : gs c x = 0) :
    ∃ g' : P × ℝ →L[ℝ] ℝ, HasStrictFDerivAt (gs c) g' x ∧ g' ≠ 0 := by
  sorry

/-- The tube's gradient is not zero on the tube. -/
theorem regular_gt (x : P × ℝ) (hx : gt x = 0) :
    ∃ g' : P × ℝ →L[ℝ] ℝ, HasStrictFDerivAt gt g' x ∧ g' ≠ 0 := by
  sorry

omit [InnerProductSpace ℝ P] in
theorem g_zero (i : Piece) : ∀ y ∈ Q (P := P) i, g i y = 0 := by
  sorry

theorem regular_g (i : Piece) :
    ∀ y ∈ Q (P := P) i, ∃ g' : P × ℝ →L[ℝ] ℝ, HasStrictFDerivAt (g i) g' y ∧ g' ≠ 0 := by
  sorry

omit [InnerProductSpace ℝ P] in
/-- No piece touches another candidate. -/
theorem off_K (i : Piece) : ∀ y ∈ Q (P := P) i, y ∉ K i := by
  sorry

omit [InnerProductSpace ℝ P] in
theorem gs_zero_iff₀ (z : P × ℝ) : gs 0 z = 0 ↔ z ∈ (sphere₀ : Set (P × ℝ)) := by
  sorry

omit [InnerProductSpace ℝ P] in
theorem gs_zero_iff₁ (z : P × ℝ) : gs 1 z = 0 ↔ z ∈ (sphere₁ : Set (P × ℝ)) := by
  sorry

omit [InnerProductSpace ℝ P] in
/-- Near a point of a piece the candidates are the piece's own surface and the others. -/
theorem near (i : Piece) :
    ∀ y ∈ Q (P := P) i, ∀ᶠ z in 𝓝 y, (z ∈ (M : Set (P × ℝ)) ↔ g i z = 0 ∨ z ∈ K i) := by
  sorry

/-- A point of each piece, given a unit vector `e` across the axis. -/
noncomputable def x₀ (e : P) : Piece → P × ℝ
  | .startOuter => (0, -1)
  | .startBand => ((12 / 13 : ℝ) • e, 5 / 13)
  | .startInner => (0, 1)
  | .endInner => (0, 0)
  | .endBand => ((12 / 13 : ℝ) • e, 8 / 13)
  | .endOuter => (0, 2)
  | .side => (e, 1 / 2)

/-- The direction of the probes of each piece: out along the radius of the piece's sphere,
or out from the axis for the tube. -/
noncomputable def n (e : P) : Piece → P × ℝ
  | .startOuter => (0, -1 - 0)
  | .startBand => ((12 / 13 : ℝ) • e, 5 / 13 - 0)
  | .startInner => (0, 1 - 0)
  | .endInner => (0, 0 - 1)
  | .endBand => ((12 / 13 : ℝ) • e, 8 / 13 - 1)
  | .endOuter => (0, 2 - 1)
  | .side => (e, 0)

theorem norm_sq_e {e : P} (he : ‖e‖ = 1) : ‖(12 / 13 : ℝ) • e‖ ^ 2 = 144 / 169 := by
  sorry

theorem x₀_mem {e : P} (he : ‖e‖ = 1) (i : Piece) : x₀ e i ∈ Q i := by
  sorry

/-- Each piece's equation is above zero a small step out. -/
theorem g_pos {e : P} (he : ‖e‖ = 1) (i : Piece) :
    ∀ᶠ s in 𝓝[>] (0 : ℝ), 0 < g i (x₀ e i + s • n e i) := by
  sorry

/-- Each piece's equation is below zero a small step in. -/
theorem g_neg {e : P} (he : ‖e‖ = 1) (i : Piece) :
    ∀ᶠ s in 𝓝[>] (0 : ℝ), g i (x₀ e i - s • n e i) < 0 := by
  sorry

/-- The keep test of a piece: of its two probes, the sweep holds one and not the other. -/
def Kept (e : P) (i : Piece) : Prop :=
  ∃ᶠ s in 𝓝[>] (0 : ℝ), (x₀ e i + s • n e i ∈ sweptI G ↔ x₀ e i - s • n e i ∉ sweptI G)

theorem kept_startOuter (e : P) : Kept e .startOuter := by
  sorry

theorem kept_endOuter (e : P) : Kept e .endOuter := by
  sorry

theorem kept_side {e : P} (he : ‖e‖ = 1) : Kept e .side := by
  sorry

theorem dropped_startBand {e : P} (he : ‖e‖ = 1) : ¬ Kept e .startBand := by
  sorry

theorem dropped_endBand {e : P} (he : ‖e‖ = 1) : ¬ Kept e .endBand := by
  sorry

theorem dropped_startInner (e : P) : ¬ Kept e .startInner := by
  sorry

theorem dropped_endInner (e : P) : ¬ Kept e .endInner := by
  sorry

variable [CompleteSpace P]

/-- **The capsule, trimmed.** Off the three circles, the boundary of the ball's sweep is
exactly the three pieces whose probes differ: the outer cap of the first sphere, the outer
cap of the last, and the tube between. The four pieces the sweep holds on both sides, the
inner caps and the bands, are dropped. -/
theorem frontier_trimmed (hP : 1 < Module.rank ℝ P) :
    frontier (sweptI (G (P := P))) \ C = Q .startOuter ∪ Q .endOuter ∪ Q .side := by
  sorry

omit [CompleteSpace P] [InnerProductSpace ℝ P] in
/-- The tube, ends and all, is the closure of the piece of it between the circles. -/
theorem tube_subset_closure_side : (tube : Set (P × ℝ)) ⊆ closure (Q .side) := by
  sorry

/-- **The capsule's boundary, whole.** The boundary of the ball's sweep is the outer half of
the first sphere, the outer half of the last, and the tube between them. The two circles
where the tube meets the spheres are on it, as limits of the kept tube; the circle where the
spheres cross is not, for the ball holds it strictly inside midway. -/
theorem frontier_eq (hP : 1 < Module.rank ℝ P) :
    frontier (sweptI (G (P := P))) =
      {x | ‖x.1‖ ^ 2 + x.2 ^ 2 = 1 ∧ x.2 ≤ 0} ∪
        {x | ‖x.1‖ ^ 2 + (x.2 - 1) ^ 2 = 1 ∧ 1 ≤ x.2} ∪ tube := by
  sorry

end Capsule

end BRep
