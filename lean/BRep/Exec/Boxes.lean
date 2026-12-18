/-
The search by halving on boxes in the plane, in the form a program runs.

`BRep.search` with rational boxes for its boxes: a box that holds none of the points
sought is dropped, a box no wider than `eps` is kept, and any other is cut in two across
its longer side. It is the search of a patch of parameters, with points in place of the
bound that clears a patch.
Brought over from the kernel's own library (`cadrs/lean`, library `Sweep`) and restated on this
library's definitions.
-/
import BRep.Search

namespace BRep.Exec

/-- A box in the plane, by its low and high corners. -/
structure Box where
  lo : ℚ × ℚ
  hi : ℚ × ℚ

/-- Whether the box holds the point, its sides included. -/
def Box.holds (b : Box) (p : ℚ × ℚ) : Bool :=
  decide (b.lo.1 ≤ p.1) && decide (p.1 ≤ b.hi.1) && decide (b.lo.2 ≤ p.2) && decide (p.2 ≤ b.hi.2)

/-- Whether the box is no wider than `eps` either way. -/
def Box.small (eps : ℚ) (b : Box) : Bool :=
  decide (b.hi.1 - b.lo.1 ≤ eps) && decide (b.hi.2 - b.lo.2 ≤ eps)

/-- Across the longer side; across the first where they are equal. -/
def Box.halves (b : Box) : List Box :=
  if b.hi.2 - b.lo.2 ≤ b.hi.1 - b.lo.1 then
    let m := (b.lo.1 + b.hi.1) / 2
    [⟨b.lo, (m, b.hi.2)⟩, ⟨(m, b.lo.2), b.hi⟩]
  else
    let m := (b.lo.2 + b.hi.2) / 2
    [⟨b.lo, (b.hi.1, m)⟩, ⟨(b.lo.1, m), b.hi⟩]

/-- The boxes no wider than `eps`, or `fuel` halvings deep, that hold a point of `pts`. -/
def find (pts : List (ℚ × ℚ)) (eps : ℚ) (fuel : ℕ) (b : Box) : List Box :=
  search (fun b => !pts.any b.holds) (Box.small eps) Box.halves fuel b

theorem Box.holds_iff {b : Box} {p : ℚ × ℚ} :
    b.holds p = true ↔ b.lo.1 ≤ p.1 ∧ p.1 ≤ b.hi.1 ∧ b.lo.2 ≤ p.2 ∧ p.2 ≤ b.hi.2 := by
  simp [Box.holds, and_assoc]

/-- A box's halves hold all that the box does. -/
theorem Box.holds_halves {b : Box} {p : ℚ × ℚ} (h : b.holds p = true) :
    ∃ c ∈ b.halves, c.holds p = true := by
  rw [Box.holds_iff] at h
  unfold Box.halves
  split_ifs
  · rcases le_total p.1 ((b.lo.1 + b.hi.1) / 2) with hm | hm
    · exact ⟨_, List.mem_cons_self, Box.holds_iff.mpr ⟨h.1, hm, h.2.2⟩⟩
    · exact ⟨_, List.mem_cons_of_mem _ List.mem_cons_self,
        Box.holds_iff.mpr ⟨hm, h.2.1, h.2.2⟩⟩
  · rcases le_total p.2 ((b.lo.2 + b.hi.2) / 2) with hm | hm
    · exact ⟨_, List.mem_cons_self, Box.holds_iff.mpr ⟨h.1, h.2.1, h.2.2.1, hm⟩⟩
    · exact ⟨_, List.mem_cons_of_mem _ List.mem_cons_self,
        Box.holds_iff.mpr ⟨h.1, h.2.1, hm, h.2.2.2⟩⟩

/-- A box's halves hold only what the box does. -/
theorem Box.holds_of_halves {b c : Box} (hc : c ∈ b.halves) {p : ℚ × ℚ}
    (h : c.holds p = true) : b.holds p = true := by
  rw [Box.holds_iff] at h ⊢
  unfold Box.halves at hc
  split_ifs at hc
  · rcases List.mem_pair.mp hc with rfl | rfl
    · exact ⟨h.1, by linarith [h.1, h.2.1], h.2.2⟩
    · exact ⟨by linarith [h.1, h.2.1], h.2.1, h.2.2⟩
  · rcases List.mem_pair.mp hc with rfl | rfl
    · exact ⟨h.1, h.2.1, h.2.2.1, by linarith [h.2.2.1, h.2.2.2]⟩
    · exact ⟨h.1, h.2.1, by linarith [h.2.2.1, h.2.2.2], h.2.2.2⟩

/-- **The search on boxes loses nothing.** Every point sought that the box holds is in a
box the search keeps. -/
theorem find_complete (pts : List (ℚ × ℚ)) (eps : ℚ) (fuel : ℕ) (b : Box) :
    ∀ p ∈ pts, b.holds p = true → ∃ c ∈ find pts eps fuel b, c.holds p = true := by
  intro p hp hb
  have h := search_complete (clear := fun b => !pts.any b.holds) (small := Box.small eps)
    (split := Box.halves) (fun b : Box => {p | b.holds p = true}) {p | p ∈ pts} ?_ ?_ fuel b
    ⟨hb, hp⟩
  · obtain ⟨c, hc, hpc⟩ := Set.mem_iUnion₂.mp h
    exact ⟨c, hc, hpc⟩
  · intro b hclear
    rw [Set.disjoint_left]
    intro q hq hqpts
    simp only [Bool.not_eq_true', List.any_eq_false] at hclear
    exact hclear q hqpts hq
  · rintro b q ⟨hq, -⟩
    obtain ⟨c, hc, hqc⟩ := Box.holds_halves hq
    exact Set.mem_iUnion₂.mpr ⟨c, hc, hqc⟩

/-- The boxes the search keeps lie within the box it was given. -/
theorem find_subset (pts : List (ℚ × ℚ)) (eps : ℚ) (fuel : ℕ) (b : Box) :
    ∀ c ∈ find pts eps fuel b, ∀ p, c.holds p = true → b.holds p = true :=
  fun c hc _ hp =>
    search_subset (fun b : Box => {p | b.holds p = true})
      (fun _ _ hd _ hq => Box.holds_of_halves hd hq) fuel b c hc hp

end BRep.Exec
