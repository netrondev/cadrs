import Mathlib

/-! Two cuts that lie along each other: the statements of `BRep/Shared.lean`. -/

namespace BRep

/-! The statements of `BRep/Shared.lean`. -/

open Set


section Cuts

variable {E : Type*}

/-- Two points one cut parts are parted by it and any other beside it. -/
theorem parted_of_parted [TopologicalSpace E] {D A B : Set E} {x y : E}
    (h : y ∉ connectedComponentIn (D \ A) x) : y ∉ connectedComponentIn (D \ (A ∪ B)) x := by
  sorry

/-- Two points joined within the face clear of a cut by more than `r` are joined with a second
cut laid within `r` of the first, and without it. -/
theorem joined_of_clear [PseudoEMetricSpace E] {D A B S : Set E} {r : ℝ} {x y : E}
    (hB : B ⊆ Metric.cthickening r A) (hS : IsPreconnected S) (hD : S ⊆ D)
    (hclear : Disjoint S (Metric.cthickening r A)) (hx : x ∈ S) (hy : y ∈ S) :
    y ∈ connectedComponentIn (D \ (A ∪ B)) x ∧ y ∈ connectedComponentIn (D \ A) x := by
  sorry

end Cuts

section Shell

variable {Piece Edge Edge' G : Type*} [AddCommMonoid G] [Fintype Edge] [DecidableEq Edge']

/-- What a piece runs along an edge, where `f` says which edges are taken as one. -/
def taken (f : Edge → Edge') (d : Piece → Edge → G) (p : Piece) (e' : Edge') : G :=
  ∑ e with f e = e', d p e

/-- **Taking edges as one opens nothing**: pieces that close about every edge close about every
edge after. -/
theorem closed_taken (f : Edge → Edge') {d : Piece → Edge → G} {s : Finset Piece}
    (h : ∀ e, ∑ p ∈ s, d p e = 0) (e' : Edge') : ∑ p ∈ s, taken f d p e' = 0 := by
  sorry

end Shell


end BRep
