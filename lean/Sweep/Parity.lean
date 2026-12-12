/-
How many of the pieces about an edge are boundary: always an even number.

Going once round an edge the count changes by one across each piece and comes back to where
it began. A piece is boundary where the count on its low side is zero, so it is boundary
exactly where the way round goes into or out of the outside. What goes in comes out, so the
boundary pieces about an edge are even in number. Pieces known to be buried may be left out
of the reckoning, which makes the last undecided piece about an edge follow from the others
with no measurement, however close the sheets lie.
-/
module

public import Sweep.Count

@[expose] public section

namespace Sweep

open Finset

/-- Going along wedges whose counts change by one each time, the number of pieces with zero on
their low side is even exactly where the way begins and ends on the same side of the solid's
boundary. -/
theorem even_boundary_iff {w : ℕ → ℕ} {n : ℕ}
    (hw : ∀ i < n, w (i + 1) = w i + 1 ∨ w i = w (i + 1) + 1) :
    Even ((range n).filter fun i => min (w i) (w (i + 1)) = 0).card ↔ (w 0 = 0 ↔ w n = 0) := by
  induction n with
  | zero => simp
  | succ n ih =>
    have ih' := ih fun i hi => hw i (Nat.lt_succ_of_lt hi)
    have hn := hw n (Nat.lt_succ_self n)
    rw [range_add_one, filter_insert]
    by_cases h : min (w n) (w (n + 1)) = 0
    · rw [ite_eq_left h, card_insert_of_notMem (by simp), Nat.even_add_one, ih']
      have : w n = 0 ↔ ¬ w (n + 1) = 0 := by omega
      tauto
    · rw [ite_eq_right h, ih']
      have : w n = 0 ↔ w (n + 1) = 0 := by omega
      tauto

/-- **The boundary pieces about an edge are even in number.** -/
theorem even_boundary {w : ℕ → ℕ} {n : ℕ}
    (hw : ∀ i < n, w (i + 1) = w i + 1 ∨ w i = w (i + 1) + 1) (hclose : w n = w 0) :
    Even ((range n).filter fun i => min (w i) (w (i + 1)) = 0).card :=
  (even_boundary_iff hw).mpr (by rw [hclose])

/-- The same over some of the pieces, where every piece left out is buried. -/
theorem even_boundary_of_buried {w : ℕ → ℕ} {n : ℕ} {P : Finset ℕ}
    (hw : ∀ i < n, w (i + 1) = w i + 1 ∨ w i = w (i + 1) + 1) (hclose : w n = w 0)
    (hP : P ⊆ range n) (hout : ∀ i < n, i ∉ P → min (w i) (w (i + 1)) ≠ 0) :
    Even (P.filter fun i => min (w i) (w (i + 1)) = 0).card := by
  have h : (P.filter fun i => min (w i) (w (i + 1)) = 0) =
      (range n).filter fun i => min (w i) (w (i + 1)) = 0 := by
    ext i
    simp only [mem_filter]
    constructor
    · rintro ⟨hi, h0⟩
      exact ⟨hP hi, h0⟩
    · rintro ⟨hi, h0⟩
      refine ⟨by_contra fun hn => hout i (mem_range.mp hi) hn h0, h0⟩
  rw [h]
  exact even_boundary hw hclose

/-- **The last piece follows.** Where every piece left out is buried, a piece is boundary
exactly where an odd number of the others is. -/
theorem boundary_iff_odd_others {w : ℕ → ℕ} {n k : ℕ} {P : Finset ℕ}
    (hw : ∀ i < n, w (i + 1) = w i + 1 ∨ w i = w (i + 1) + 1) (hclose : w n = w 0)
    (hP : P ⊆ range n) (hout : ∀ i < n, i ∉ P → min (w i) (w (i + 1)) ≠ 0) (hk : k ∈ P) :
    min (w k) (w (k + 1)) = 0 ↔
      Odd ((P.erase k).filter fun i => min (w i) (w (i + 1)) = 0).card := by
  have h := even_boundary_of_buried hw hclose hP hout
  rw [← insert_erase hk, filter_insert] at h
  by_cases h0 : min (w k) (w (k + 1)) = 0
  · rw [ite_eq_left h0, card_insert_of_notMem (by simp), Nat.even_add_one, Nat.not_even_iff_odd] at h
    exact iff_of_true h0 h
  · rw [ite_eq_right h0] at h
    exact iff_of_false h0 (Nat.not_odd_iff_even.mpr h)

/-- A piece alone about an edge, every other there being buried, is buried too. -/
theorem buried_of_alone {w : ℕ → ℕ} {n k : ℕ}
    (hw : ∀ i < n, w (i + 1) = w i + 1 ∨ w i = w (i + 1) + 1) (hclose : w n = w 0)
    (hk : k < n) (hout : ∀ i < n, i ≠ k → min (w i) (w (i + 1)) ≠ 0) :
    min (w k) (w (k + 1)) ≠ 0 := by
  have h := boundary_iff_odd_others (P := {k}) hw hclose (by simpa using hk)
    (fun i hi hn => hout i hi (by simpa using hn)) (mem_singleton_self k)
  simpa using h

/-- **Even about an edge, in space.** Points `p 0`, `p 1`, and so on stand one in each wedge
round an edge, and the way from each to the next crosses the sheet of one span of time and
meets no other's. If the way round ends where it began, an even number of the sheets crossed
has the outside of the sweep on one side. -/
theorem even_boundary_count {E T ι : Type*} [Fintype ι] [TopologicalSpace E] [TopologicalSpace T]
    {g : E → T → ℝ} (hg : Continuous (Function.uncurry g)) {W : ι → Set T}
    (hW : ∀ i, IsCompact (W i)) {n : ℕ} {p : ℕ → E} {j : ℕ → ι} {Q : ℕ → Set E}
    (hQ : ∀ i < n, IsPreconnected (Q i))
    (hclear : ∀ i < n, ∀ k, k ≠ j i → Disjoint (Q i) (skin fun x (t : W k) => g x t))
    (hp : ∀ i < n, p i ∈ Q i ∧ p (i + 1) ∈ Q i)
    (hcross : ∀ i < n, ¬ (p i ∈ sweptOn g (W (j i)) ↔ p (i + 1) ∈ sweptOn g (W (j i))))
    (hclose : p n = p 0) :
    Even ((range n).filter fun i =>
      min (count g W (p i)) (count g W (p (i + 1))) = 0).card := by
  refine even_boundary (w := fun i => count g W (p i)) (fun i hi => ?_) (by simp only [hclose])
  by_cases h : p i ∈ sweptOn g (W (j i))
  · have h' : p (i + 1) ∉ sweptOn g (W (j i)) := fun h' => hcross i hi (iff_of_true h h')
    exact Or.inr (count_eq_add_one hg hW (hQ i hi) (hclear i hi) (hp i hi).2 (hp i hi).1 h' h)
  · have h' : p (i + 1) ∈ sweptOn g (W (j i)) :=
      by_contra fun h' => hcross i hi (iff_of_false h h')
    exact Or.inl (count_eq_add_one hg hW (hQ i hi) (hclear i hi) (hp i hi).1 (hp i hi).2 h h')

end Sweep
