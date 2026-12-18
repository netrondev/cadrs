/-
A fold taken out of a shell.

Three sheets lie on one another: `A`, a strip `M` that runs back, and `B`. The strip doubles
a part `D` of `B`. Taking the strip and that part out leaves `A` and the rest of `B`, whose
edges are `B`'s and the strip's together, the one they shared gone. Here: the shell's boundary
is the same as before, so what was closed is closed still; and what is left is as near the old
sheets as twice the strip's depth.

The strip need not have been kept: what is closed is the three together.
-/
import Mathlib.Algebra.BigOperators.Group.Finset.Basic
import Mathlib.Topology.MetricSpace.HausdorffDistance

namespace BRep

open Finset

section Boundary

variable {Piece Edge G : Type*} [AddCommGroup G]

/-- The boundary of some pieces, each with its edges counted by the way it runs along them
(or mod 2): the sum of theirs. -/
def boundary (d : Piece → Edge → G) (s : Finset Piece) : Edge → G := ∑ p ∈ s, d p

/-- Pieces `b` and `m` made one piece `b'` that has both their edges: the boundary is the
same. An edge the two run along opposite ways is none of the new piece's. -/
theorem boundary_merge [DecidableEq Piece] {d : Piece → Edge → G} {s : Finset Piece}
    {b m b' : Piece} (hb : b ∉ s) (hm : m ∉ s) (hbm : b ≠ m) (hb' : b' ∉ s)
    (h : d b' = d b + d m) :
    boundary d (insert b' s) = boundary d (insert b (insert m s)) := by
  unfold boundary
  rw [sum_insert hb', sum_insert (by simp [hbm, hb]), sum_insert hm, h, add_assoc]

/-- So the shell is closed after if the three sheets closed it before, whether or not the
strip was one of the pieces kept. -/
theorem closed_merge [DecidableEq Piece] {d : Piece → Edge → G} {s : Finset Piece}
    {b m b' : Piece} (hb : b ∉ s) (hm : m ∉ s) (hbm : b ≠ m) (hb' : b' ∉ s)
    (h : d b' = d b + d m) (hc : boundary d (insert b (insert m s)) = 0) :
    boundary d (insert b' s) = 0 :=
  (boundary_merge hb hm hbm hb' h).trans hc

/-- The edge the strip shared with the sheet it is taken out of is gone from it. -/
theorem shared_gone {d : Piece → Edge → G} {b m b' : Piece} {e : Edge}
    (h : d b' = d b + d m) (he : d m e = -d b e) : d b' e = 0 := by
  rw [h, Pi.add_apply, he, add_neg_cancel]

end Boundary

section Near

variable {X : Type*} [PseudoMetricSpace X] {A R D M : Set X} {r s : ℝ}

omit [PseudoMetricSpace X] in
/-- What is left is part of what was there. -/
theorem left_subset : A ∪ R ⊆ A ∪ (R ∪ D) ∪ M := fun _ hx =>
  Or.inl (hx.imp id Or.inl)

/-- Every point of the old sheets is near what is left: one of the strip within its depth
under `A`, one of the part it doubled within that and its depth over the strip. -/
theorem old_near (hMA : ∀ x ∈ M, ∃ y ∈ A, dist x y ≤ r) (hDM : ∀ x ∈ D, ∃ y ∈ M, dist x y ≤ s)
    (hr : 0 ≤ r) (hs : 0 ≤ s) :
    ∀ x ∈ A ∪ (R ∪ D) ∪ M, ∃ y ∈ A ∪ R, dist x y ≤ s + r := by
  rintro x ((hx | hx | hx) | hx)
  · exact ⟨x, Or.inl hx, by rw [dist_self]; positivity⟩
  · exact ⟨x, Or.inr hx, by rw [dist_self]; positivity⟩
  · obtain ⟨y, hy, h⟩ := hDM x hx
    obtain ⟨z, hz, h'⟩ := hMA y hy
    exact ⟨z, Or.inl hz, (dist_triangle x y z).trans (add_le_add h h')⟩
  · obtain ⟨y, hy, h⟩ := hMA x hx
    exact ⟨y, Or.inl hy, by linarith⟩

/-- **A fold taken out moves the shell by no more than twice its depth.** -/
theorem hausdorffDist_fold_le (hMA : ∀ x ∈ M, ∃ y ∈ A, dist x y ≤ r)
    (hDM : ∀ x ∈ D, ∃ y ∈ M, dist x y ≤ r) (hr : 0 ≤ r) :
    Metric.hausdorffDist (A ∪ (R ∪ D) ∪ M) (A ∪ R) ≤ 2 * r := by
  refine Metric.hausdorffDist_le_of_mem_dist (by positivity) ?_ ?_
  · intro x hx
    obtain ⟨y, hy, h⟩ := old_near hMA hDM hr hr x hx
    exact ⟨y, hy, by linarith⟩
  · intro x hx
    exact ⟨x, left_subset hx, by rw [dist_self]; positivity⟩

end Near

end BRep
