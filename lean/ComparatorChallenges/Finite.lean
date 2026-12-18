import Mathlib

/-! Booleans as finite families: the statements of `BRep/Finite.lean`. -/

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

/-! The statements of `BRep/Finite.lean`. -/


open Set Topology Filter

variable {X T : Type*} {F : X → T → ℝ}

/-- The union of a family is the union of its members. -/
theorem swept_eq_iUnion (F : X → T → ℝ) : swept F = ⋃ t, {x | F x t ≤ 0} := by
  sorry

/-- Two solids given by functions make a family over the two truth values, whose union is
their Boolean union. -/
theorem swept_cond (φA φB : X → ℝ) :
    swept (fun x (b : Bool) => cond b (φB x) (φA x)) = {x | φA x ≤ 0} ∪ {x | φB x ≤ 0} := by
  sorry

variable [TopologicalSpace X] [TopologicalSpace T]

/-- A family over a discrete space of parameters is continuous when each member is. -/
theorem continuous_uncurry_of_discrete [DiscreteTopology T]
    (h : ∀ t, Continuous fun x => F x t) : Continuous (Function.uncurry F) := by
  sorry

/-- **A Boolean union of finitely many solids, by the family's rule.** A boundary point of
the union is on the shell: no solid holds it strictly inside and one touches it. -/
theorem frontier_iUnion_sublevel_subset_shell [DiscreteTopology T] [Finite T]
    (h : ∀ t, Continuous fun x => F x t) :
    frontier (⋃ t, {x | F x t ≤ 0}) ⊆ shell F := by
  sorry


end BRep
