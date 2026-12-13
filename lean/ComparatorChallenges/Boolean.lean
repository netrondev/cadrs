import Mathlib

/-! Booleans: the statements of `BRep/Boolean.lean`. -/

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

/-! The statements of `BRep/Boolean.lean`. -/


open Set Topology Filter

variable {X : Type*} [TopologicalSpace X] {A B : Set X}

/-- A boundary point of a union of closed solids is a boundary point of one of them that the
other does not hold in its interior. -/
theorem frontier_union_subset_of_closed (hA : IsClosed A) (hB : IsClosed B) :
    frontier (A ∪ B) ⊆ (frontier A \ interior B) ∪ (frontier B \ interior A) := by
  sorry

/-- A boundary point of one solid that the other does not hold at all is a boundary point of
the union. -/
theorem frontier_diff_subset_frontier_union (hB : IsClosed B) :
    frontier A \ B ⊆ frontier (A ∪ B) := by
  sorry

/-- Off the two solids' common boundary the union's boundary is exactly: the part of each
boundary outside the other solid. -/
theorem frontier_union_diff_common (hA : IsClosed A) (hB : IsClosed B) :
    frontier (A ∪ B) \ (frontier A ∩ frontier B) = (frontier A \ B) ∪ (frontier B \ A) := by
  sorry

/-- A boundary point of an intersection of closed solids is a boundary point of one of them
that the other holds. -/
theorem frontier_inter_subset_of_closed (hA : IsClosed A) (hB : IsClosed B) :
    frontier (A ∩ B) ⊆ (frontier A ∩ B) ∪ (frontier B ∩ A) := by
  sorry

/-- A boundary point of one solid in the other's interior is a boundary point of the
intersection. -/
theorem frontier_inter_interior_subset_frontier_inter :
    frontier A ∩ interior B ⊆ frontier (A ∩ B) := by
  sorry

/-- A boundary point of a difference of closed solids is a boundary point of the first that
the second does not hold in its interior, or a boundary point of the second that the first
holds. -/
theorem frontier_closure_diff_subset (hA : IsClosed A) (hB : IsClosed B) :
    frontier (closure (A \ B)) ⊆ (frontier A \ interior B) ∪ (frontier B ∩ A) := by
  sorry

/-- A boundary point of the first solid that the second does not hold is a boundary point of
the difference. -/
theorem frontier_diff_subset_frontier_closure_diff (hA : IsClosed A) (hB : IsClosed B) :
    frontier A \ B ⊆ frontier (closure (A \ B)) := by
  sorry

/-- A boundary point of the second solid in the first's interior is a boundary point of the
difference, where the second solid is the closure of its interior. A solid that is not (a
sheet, a wire) cuts nothing out. -/
theorem frontier_inter_interior_subset_frontier_closure_diff (hB : IsClosed B)
    (hreg : B ⊆ closure (interior B)) :
    frontier B ∩ interior A ⊆ frontier (closure (A \ B)) := by
  sorry

/-- A connected piece of anything that does not meet a solid's boundary lies wholly in the
solid's interior or wholly outside the solid. -/
theorem piece_subset_interior_or_disjoint_closure {P : Set X} (hP : IsPreconnected P)
    (h : Disjoint P (frontier B)) : P ⊆ interior B ∨ Disjoint P (closure B) := by
  sorry

/-- **Union, by pieces.** Cut `A`'s boundary along `B`'s into connected pieces. The pieces on
the union's boundary are those with a point outside `B`: one point of a piece tells for all
of it. -/
theorem union_kept_pieces {ι : Type*} (hB : IsClosed B) (P : ι → Set X)
    (hP : ∀ i, IsPreconnected (P i)) (hcover : frontier A \ frontier B = ⋃ i, P i) :
    frontier (A ∪ B) ∩ (frontier A \ frontier B) = ⋃ i ∈ {i | ∃ x ∈ P i, x ∉ B}, P i := by
  sorry

/-- **Intersection, by pieces.** Cut `A`'s boundary along `B`'s into connected pieces. The
pieces on the intersection's boundary are those with a point in `B`. -/
theorem inter_kept_pieces {ι : Type*} (hA : IsClosed A) (hB : IsClosed B) (P : ι → Set X)
    (hP : ∀ i, IsPreconnected (P i)) (hcover : frontier A \ frontier B = ⋃ i, P i) :
    frontier (A ∩ B) ∩ (frontier A \ frontier B) = ⋃ i ∈ {i | ∃ x ∈ P i, x ∈ B}, P i := by
  sorry

/-- **Difference, by pieces, the first solid's faces.** Cut `A`'s boundary along `B`'s into
connected pieces. The pieces on the difference's boundary are those with a point outside
`B`. -/
theorem diff_kept_pieces {ι : Type*} (hA : IsClosed A) (hB : IsClosed B) (P : ι → Set X)
    (hP : ∀ i, IsPreconnected (P i)) (hcover : frontier A \ frontier B = ⋃ i, P i) :
    frontier (closure (A \ B)) ∩ (frontier A \ frontier B) =
      ⋃ i ∈ {i | ∃ x ∈ P i, x ∉ B}, P i := by
  sorry

/-- **Difference, by pieces, the second solid's faces.** Cut `B`'s boundary along `A`'s into
connected pieces. The pieces on the difference's boundary are those with a point in `A`,
where `B` is the closure of its interior. -/
theorem diff_kept_pieces_of_second {ι : Type*} (hA : IsClosed A) (hB : IsClosed B)
    (hreg : B ⊆ closure (interior B)) (P : ι → Set X)
    (hP : ∀ i, IsPreconnected (P i)) (hcover : frontier B \ frontier A = ⋃ i, P i) :
    frontier (closure (A \ B)) ∩ (frontier B \ frontier A) =
      ⋃ i ∈ {i | ∃ x ∈ P i, x ∈ A}, P i := by
  sorry

/-- The union of two solids, each the closure of its interior, is the closure of its
interior. -/
theorem closure_interior_union (hA : IsClosed A) (hB : IsClosed B)
    (hrA : A ⊆ closure (interior A)) (hrB : B ⊆ closure (interior B)) :
    closure (interior (A ∪ B)) = A ∪ B := by
  sorry

/-- The difference of a solid that is the closure of its interior and a closed solid, closed
up, is the closure of its interior. -/
theorem closure_interior_closure_diff (hB : IsClosed B) (hrA : A ⊆ closure (interior A)) :
    closure (interior (closure (A \ B))) = closure (A \ B) := by
  sorry

/-- **The regularized intersection.** Off the two solids' common boundary, the closure of
the common interior has the boundary of the plain intersection, where each solid is the
closure of its interior. -/
theorem frontier_regularized_inter (hA : IsClosed A) (hB : IsClosed B)
    (hrA : A ⊆ closure (interior A)) (hrB : B ⊆ closure (interior B)) :
    frontier (closure (interior A ∩ interior B)) \ (frontier A ∩ frontier B) =
      frontier (A ∩ B) \ (frontier A ∩ frontier B) := by
  sorry

/-- **Regularized intersection, by pieces.** Cut `A`'s boundary along `B`'s into connected
pieces. The pieces on the boundary of the closure of the common interior are those with a
point in `B`, where each solid is the closure of its interior. -/
theorem regularized_inter_kept_pieces {ι : Type*} (hA : IsClosed A) (hB : IsClosed B)
    (hrA : A ⊆ closure (interior A)) (hrB : B ⊆ closure (interior B)) (P : ι → Set X)
    (hP : ∀ i, IsPreconnected (P i)) (hcover : frontier A \ frontier B = ⋃ i, P i) :
    frontier (closure (interior A ∩ interior B)) ∩ (frontier A \ frontier B) =
      ⋃ i ∈ {i | ∃ x ∈ P i, x ∈ B}, P i := by
  sorry

/-- Where the two solids agree near a point (their faces coincide and face the same way),
the union has the first solid's boundary there. -/
theorem mem_frontier_union_iff_of_same {x : X} (h : ∀ᶠ y in 𝓝 x, (y ∈ A ↔ y ∈ B)) :
    x ∈ frontier (A ∪ B) ↔ x ∈ frontier A := by
  sorry

/-- Where the two solids agree near a point, the intersection has the first solid's boundary
there. -/
theorem mem_frontier_inter_iff_of_same {x : X} (h : ∀ᶠ y in 𝓝 x, (y ∈ A ↔ y ∈ B)) :
    x ∈ frontier (A ∩ B) ↔ x ∈ frontier A := by
  sorry

/-- Where the two solids agree near a point, the difference has nothing there. -/
theorem notMem_closure_diff_of_same {x : X} (h : ∀ᶠ y in 𝓝 x, (y ∈ A ↔ y ∈ B)) :
    x ∉ closure (A \ B) := by
  sorry

/-- Where the two solids between them fill a neighbourhood of a point (their faces coincide
and face opposite ways), the union has no boundary there. -/
theorem notMem_frontier_union_of_cover {x : X} (h : ∀ᶠ y in 𝓝 x, y ∈ A ∪ B) :
    x ∉ frontier (A ∪ B) := by
  sorry

/-- Where the two solids' interiors do not meet near a point, the regularized intersection
has nothing there. -/
theorem notMem_closure_regularized_inter_of_opposite {x : X}
    (h : ∀ᶠ y in 𝓝 x, y ∉ interior A ∩ interior B) :
    x ∉ closure (interior A ∩ interior B) := by
  sorry

/-- Where the second solid holds no interior point of the first near a point, the difference
has the first solid's boundary there, the first being the closure of its interior. -/
theorem mem_frontier_closure_diff_iff_of_opposite (hA : IsClosed A)
    (hrA : A ⊆ closure (interior A)) {x : X} (h : ∀ᶠ y in 𝓝 x, y ∈ interior A → y ∉ B) :
    x ∈ frontier (closure (A \ B)) ↔ x ∈ frontier A := by
  sorry


end BRep
