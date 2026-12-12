/-
The count: in how many spans of time the body holds a point.

Time is divided into spans, each with its own sweep. A point clear of every span's sheets
is held in some number of them, and the sweep holds it exactly where that number is not
zero. Crossing one span's sheet, and no other's, changes the number by one: the sheet's
inner side is one more than its outer. So the sweep's boundary is the pieces with zero on
one side, and the number on one side of a cut tells the number on the other.
-/
module

public import Sweep.Trim

@[expose] public section

namespace Sweep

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
  rw [count, Finset.card_eq_zero, Finset.filter_eq_empty_iff]
  constructor
  · rintro h ⟨t, ht⟩
    have hmem : t ∈ ⋃ i, W i := by
      rw [hcover]
      exact mem_univ t
    obtain ⟨i, hi⟩ := mem_iUnion.mp hmem
    exact h (Finset.mem_univ i) ⟨t, hi, ht⟩
  · rintro h i - ⟨t, -, ht⟩
    exact h ⟨t, ht⟩

open Classical in
/-- **One more.** Two points of a connected set that meets the skin of no span but `j`
differ in count only by whether span `j` holds them: the one it holds counts one more. -/
theorem count_eq_add_one {ι : Type*} [Fintype ι] [TopologicalSpace E] [TopologicalSpace T]
    {g : E → T → ℝ} (hg : Continuous (Function.uncurry g)) {W : ι → Set T}
    (hW : ∀ i, IsCompact (W i)) {Q : Set E} (hQ : IsPreconnected Q) {j : ι}
    (hclear : ∀ i, i ≠ j → Disjoint Q (skin fun x (t : W i) => g x t)) {x y : E}
    (hx : x ∈ Q) (hy : y ∈ Q) (hxj : x ∉ sweptOn g (W j)) (hyj : y ∈ sweptOn g (W j)) :
    count g W y = count g W x + 1 := by
  have hsame : ∀ i, i ≠ j → (x ∈ sweptOn g (W i) ↔ y ∈ sweptOn g (W i)) := by
    intro i hi
    have : CompactSpace (W i) := isCompact_iff_compactSpace.mp (hW i)
    have hgi : Continuous (Function.uncurry fun x (t : W i) => g x t) :=
      hg.comp (continuous_fst.prodMk (continuous_subtype_val.comp continuous_snd))
    rw [sweptOn_eq_swept]
    rcases collar_subset hgi hQ (hclear i hi) with h | h
    · exact ⟨fun _ => buried_subset_swept _ (h hy), fun _ => buried_subset_swept _ (h hx)⟩
    · exact ⟨fun hx' => absurd hx' (h hx), fun hy' => absurd hy' (h hy)⟩
  have hset : (Finset.univ.filter fun i => y ∈ sweptOn g (W i)) =
      insert j (Finset.univ.filter fun i => x ∈ sweptOn g (W i)) := by
    ext i
    simp only [Finset.mem_filter, Finset.mem_univ, true_and, Finset.mem_insert]
    constructor
    · intro hi
      by_cases hij : i = j
      · exact Or.inl hij
      · exact Or.inr ((hsame i hij).mpr hi)
    · rintro (rfl | hi)
      · exact hyj
      · by_cases hij : i = j
        · rw [hij] at hi
          exact absurd hi hxj
        · exact (hsame i hij).mp hi
  rw [count, count, hset, Finset.card_insert_of_notMem]
  simp [hxj]

open Classical in
/-- Two points of a connected set that meets no span's skin count the same. -/
theorem count_eq_of_clear {ι : Type*} [Fintype ι] [TopologicalSpace E] [TopologicalSpace T]
    {g : E → T → ℝ} (hg : Continuous (Function.uncurry g)) {W : ι → Set T}
    (hW : ∀ i, IsCompact (W i)) {Q : Set E} (hQ : IsPreconnected Q)
    (hclear : ∀ i, Disjoint Q (skin fun x (t : W i) => g x t)) {x y : E} (hx : x ∈ Q)
    (hy : y ∈ Q) : count g W y = count g W x := by
  have hsame : ∀ i, (x ∈ sweptOn g (W i) ↔ y ∈ sweptOn g (W i)) := by
    intro i
    have : CompactSpace (W i) := isCompact_iff_compactSpace.mp (hW i)
    have hgi : Continuous (Function.uncurry fun x (t : W i) => g x t) :=
      hg.comp (continuous_fst.prodMk (continuous_subtype_val.comp continuous_snd))
    rw [sweptOn_eq_swept]
    rcases collar_subset hgi hQ (hclear i) with h | h
    · exact ⟨fun _ => buried_subset_swept _ (h hy), fun _ => buried_subset_swept _ (h hx)⟩
    · exact ⟨fun hx' => absurd hx' (h hx), fun hy' => absurd hy' (h hy)⟩
  rw [count, count]
  congr 1
  ext i
  simp only [Finset.mem_filter, Finset.mem_univ, true_and]
  exact (hsame i).symm

/-- **Beside what is within.** A point the body holds strictly within itself at one instant
has all the points about it in the sweep: each counts one at least, on every side of any
sheet through the point. So a piece of a sheet that runs along the edge of a contact left
out for being under the body at other instants is no boundary of the sweep there. -/
theorem within_of_beside_within [TopologicalSpace E] {g : E → T → ℝ} {e : E} {t : T}
    (hg : Continuous fun x => g x t) (h : g e t < 0) : ∀ᶠ x in nhds e, x ∈ swept g := by
  have hopen : IsOpen {x | g x t < 0} := isOpen_lt hg continuous_const
  filter_upwards [hopen.mem_nhds h] with x hx
  exact ⟨t, le_of_lt hx⟩

/-- Such a point is not on the sweep's boundary. -/
theorem not_frontier_of_within [TopologicalSpace E] {g : E → T → ℝ} {e : E} {t : T}
    (hg : Continuous fun x => g x t) (h : g e t < 0) : e ∉ frontier (swept g) := by
  intro hf
  exact hf.2 (mem_interior_iff_mem_nhds.mpr (within_of_beside_within hg h))

/-- Through a span of time over which a point's distance out of the body curves one way,
the body holds the point over one stretch at most. -/
theorem ordConnected_holds {h : ℝ → ℝ} {W : Set ℝ} (hW : ConvexOn ℝ W h) :
    ({t | t ∈ W ∧ h t ≤ 0}).OrdConnected :=
  (hW.convex_le 0).ordConnected

end Sweep
