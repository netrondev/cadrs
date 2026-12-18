/-
A finite family: a Boolean union is the union of a family over finitely many parameters, so
what is proven of families is proven of Boolean unions.
-/
import BRep.Trim

namespace BRep

open Set Topology Filter

variable {X T : Type*} {F : X → T → ℝ}

/-- The union of a family is the union of its members. -/
theorem swept_eq_iUnion (F : X → T → ℝ) : swept F = ⋃ t, {x | F x t ≤ 0} := by
  ext x
  constructor
  · rintro ⟨t, ht⟩
    exact mem_iUnion.2 ⟨t, ht⟩
  · intro hx
    obtain ⟨t, ht⟩ := mem_iUnion.1 hx
    exact ⟨t, ht⟩

/-- Two solids given by functions make a family over the two truth values, whose union is
their Boolean union. -/
theorem swept_cond (φA φB : X → ℝ) :
    swept (fun x (b : Bool) => cond b (φB x) (φA x)) = {x | φA x ≤ 0} ∪ {x | φB x ≤ 0} := by
  ext x
  constructor
  · rintro ⟨b, hb⟩
    cases b
    · exact Or.inl hb
    · exact Or.inr hb
  · rintro (h | h)
    · exact ⟨false, h⟩
    · exact ⟨true, h⟩

variable [TopologicalSpace X] [TopologicalSpace T]

/-- A family over a discrete space of parameters is continuous when each member is. -/
theorem continuous_uncurry_of_discrete [DiscreteTopology T]
    (h : ∀ t, Continuous fun x => F x t) : Continuous (Function.uncurry F) :=
  continuous_prod_of_discrete_right.2 h

/-- **A Boolean union of finitely many solids, by the family's rule.** A boundary point of
the union is on the shell: no solid holds it strictly inside and one touches it. -/
theorem frontier_iUnion_sublevel_subset_shell [DiscreteTopology T] [Finite T]
    (h : ∀ t, Continuous fun x => F x t) :
    frontier (⋃ t, {x | F x t ≤ 0}) ⊆ shell F := by
  rw [← swept_eq_iUnion]
  exact frontier_swept_subset_shell (continuous_uncurry_of_discrete h)

end BRep
