import Mathlib

/-! The count: the statements of `BRep/Count.lean`. -/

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

/-! The statements of `BRep/Count.lean`. -/


open Set

variable {E T : Type*}

open Classical in
/-- In how many of the spans of time `W i` the body holds the point. Where each span holds
one stretch at most of the instants that hold the point, and no stretch runs from one span
into the next, this is the number of those stretches. -/
noncomputable def count {ι : Type*} [Fintype ι] (g : E → T → ℝ) (W : ι → Set T) (x : E) : ℕ :=
  (Finset.univ.filter fun i => x ∈ sweptOn g (W i)).card

open Classical in
/-- **Zero is outside.** Where the spans make up all of time, the count is zero exactly
clear of the sweep. -/
theorem count_eq_zero_iff {ι : Type*} [Fintype ι] {g : E → T → ℝ} {W : ι → Set T}
    (hcover : ⋃ i, W i = univ) {x : E} : count g W x = 0 ↔ x ∉ swept g := by
  sorry

open Classical in
/-- **One more.** Two points of a connected set that meets the shell of no span but `j`
differ in count only by whether span `j` holds them: the one it holds counts one more. -/
theorem count_eq_add_one {ι : Type*} [Fintype ι] [TopologicalSpace E] [TopologicalSpace T]
    {g : E → T → ℝ} (hg : Continuous (Function.uncurry g)) {W : ι → Set T}
    (hW : ∀ i, IsCompact (W i)) {Q : Set E} (hQ : IsPreconnected Q) {j : ι}
    (hclear : ∀ i, i ≠ j → Disjoint Q (shell fun x (t : W i) => g x t)) {x y : E}
    (hx : x ∈ Q) (hy : y ∈ Q) (hxj : x ∉ sweptOn g (W j)) (hyj : y ∈ sweptOn g (W j)) :
    count g W y = count g W x + 1 := by
  sorry

open Classical in
/-- Two points of a connected set that meets no span's shell count the same. -/
theorem count_eq_of_clear {ι : Type*} [Fintype ι] [TopologicalSpace E] [TopologicalSpace T]
    {g : E → T → ℝ} (hg : Continuous (Function.uncurry g)) {W : ι → Set T}
    (hW : ∀ i, IsCompact (W i)) {Q : Set E} (hQ : IsPreconnected Q)
    (hclear : ∀ i, Disjoint Q (shell fun x (t : W i) => g x t)) {x y : E} (hx : x ∈ Q)
    (hy : y ∈ Q) : count g W y = count g W x := by
  sorry

/-- Through a span of time over which a point's distance out of the body curves one way,
the body holds the point over one stretch at most. -/
theorem ordConnected_holds {h : ℝ → ℝ} {W : Set ℝ} (hW : ConvexOn ℝ W h) :
    ({t | t ∈ W ∧ h t ≤ 0}).OrdConnected := by
  sorry


end BRep
