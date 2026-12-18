import Mathlib

/-! The union of a family of solids: the statements of `BRep/Family.lean`. -/

namespace BRep

/-! The statements of `BRep/Family.lean`. -/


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

theorem buried_subset_swept : buried F ⊆ swept F := by
  sorry

theorem shell_subset_swept : shell F ⊆ swept F := by
  sorry

theorem disjoint_buried_shell : Disjoint (buried F) (shell F) := by
  sorry

/-- A point of the union is buried or on the shell. -/
theorem swept_eq_buried_union_shell : swept F = buried F ∪ shell F := by
  sorry

/-- Outside the union every member is strictly away. -/
theorem compl_swept : (swept F)ᶜ = {x | ∀ t, 0 < F x t} := by
  sorry

theorem not_mem_buried_iff {x : X} : x ∉ buried F ↔ ∀ t, 0 ≤ F x t := by
  sorry

theorem sweptOn_univ : sweptOn F univ = swept F := by
  sorry

theorem sweptOn_iUnion {ι : Type*} (W : ι → Set T) :
    sweptOn F (⋃ i, W i) = ⋃ i, sweptOn F (W i) := by
  sorry

variable [TopologicalSpace X] [TopologicalSpace T]

/-- The buried points are open. -/
theorem isOpen_buried (hF : Continuous (Function.uncurry F)) : IsOpen (buried F) := by
  sorry

/-- Over a compact space of parameters the union is closed. -/
theorem isClosed_swept [CompactSpace T] (hF : Continuous (Function.uncurry F)) :
    IsClosed (swept F) := by
  sorry

/-- A buried point is inside the union. -/
theorem buried_subset_interior_swept (hF : Continuous (Function.uncurry F)) :
    buried F ⊆ interior (swept F) := by
  sorry

/-- **The boundary lies on the shell.** At a point of the union's boundary no member holds
the point strictly inside, and some member touches it. -/
theorem frontier_swept_subset_shell [CompactSpace T] (hF : Continuous (Function.uncurry F)) :
    frontier (swept F) ⊆ shell F := by
  sorry

/-- The boundary is the part of the shell that points outside the union come up to. -/
theorem frontier_swept_eq [CompactSpace T] (hF : Continuous (Function.uncurry F)) :
    frontier (swept F) = shell F ∩ closure (swept F)ᶜ := by
  sorry

/-- A boundary point of a closed union of sets is a boundary point of a member that holds
it. -/
theorem frontier_iUnion_subset_of_isClosed {ι : Type*} {A : ι → Set X}
    (h : IsClosed (⋃ i, A i)) : frontier (⋃ i, A i) ⊆ ⋃ i, (A i ∩ frontier (A i)) := by
  sorry

/-- Whether a point is on a set's boundary is told by the set near the point. -/
theorem mem_frontier_iff_of_eventuallyEq {A B : Set X} {x : X}
    (h : ∀ᶠ y in 𝓝 x, (y ∈ A ↔ y ∈ B)) : x ∈ frontier A ↔ x ∈ frontier B := by
  sorry


end BRep
