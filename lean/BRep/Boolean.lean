/-
Boolean operations on closed solids: which points of the operands' boundaries are on the
result's boundary, and why one point settles a whole piece of a face.
-/
import BRep.Family

namespace BRep

open Set Topology Filter

variable {X : Type*} [TopologicalSpace X] {A B : Set X}

/-! ### Union -/

/-- A boundary point of a union of closed solids is a boundary point of one of them that the
other does not hold in its interior. -/
theorem frontier_union_subset_of_closed (hA : IsClosed A) (hB : IsClosed B) :
    frontier (A ∪ B) ⊆ (frontier A \ interior B) ∪ (frontier B \ interior A) := by
  intro x hx
  have hmem : x ∈ A ∪ B := by
    have h := frontier_subset_closure hx
    rwa [(hA.union hB).closure_eq] at h
  have hx' : x ∈ closure (A ∪ B) \ interior (A ∪ B) := hx
  have hint : x ∉ interior (A ∪ B) := hx'.2
  have hA' : x ∉ interior A := fun h => hint (interior_mono subset_union_left h)
  have hB' : x ∉ interior B := fun h => hint (interior_mono subset_union_right h)
  rcases hmem with h | h
  · exact Or.inl ⟨⟨subset_closure h, hA'⟩, hB'⟩
  · exact Or.inr ⟨⟨subset_closure h, hB'⟩, hA'⟩

/-- A boundary point of one solid that the other does not hold at all is a boundary point of
the union. -/
theorem frontier_diff_subset_frontier_union (hB : IsClosed B) :
    frontier A \ B ⊆ frontier (A ∪ B) := by
  rintro x ⟨hxA, hxB⟩
  have hxA' : x ∈ closure A \ interior A := hxA
  refine ⟨closure_mono subset_union_left hxA'.1, fun hint => hxA'.2 ?_⟩
  have hopen : IsOpen (interior (A ∪ B) ∩ Bᶜ) := isOpen_interior.inter hB.isOpen_compl
  have hsub : interior (A ∪ B) ∩ Bᶜ ⊆ A := by
    rintro y ⟨hy, hyB⟩
    rcases interior_subset hy with h | h
    · exact h
    · exact absurd h hyB
  exact interior_maximal hsub hopen ⟨hint, hxB⟩

/-- Off the two solids' common boundary the union's boundary is exactly: the part of each
boundary outside the other solid. -/
theorem frontier_union_diff_common (hA : IsClosed A) (hB : IsClosed B) :
    frontier (A ∪ B) \ (frontier A ∩ frontier B) = (frontier A \ B) ∪ (frontier B \ A) := by
  apply Subset.antisymm
  · rintro x ⟨hx, hcommon⟩
    rcases frontier_union_subset_of_closed hA hB hx with ⟨hfA, hiB⟩ | ⟨hfB, hiA⟩
    · left
      refine ⟨hfA, fun hxB => hcommon ⟨hfA, subset_closure hxB, hiB⟩⟩
    · right
      refine ⟨hfB, fun hxA => hcommon ⟨⟨subset_closure hxA, hiA⟩, hfB⟩⟩
  · rintro x (⟨hfA, hxB⟩ | ⟨hfB, hxA⟩)
    · refine ⟨frontier_diff_subset_frontier_union hB ⟨hfA, hxB⟩, fun h => hxB ?_⟩
      have h2 := frontier_subset_closure h.2
      rwa [hB.closure_eq] at h2
    · refine ⟨?_, fun h => hxA ?_⟩
      · rw [union_comm]
        exact frontier_diff_subset_frontier_union hA ⟨hfB, hxA⟩
      · have h1 := frontier_subset_closure h.1
        rwa [hA.closure_eq] at h1

/-! ### Intersection -/

/-- A boundary point of an intersection of closed solids is a boundary point of one of them
that the other holds. -/
theorem frontier_inter_subset_of_closed (hA : IsClosed A) (hB : IsClosed B) :
    frontier (A ∩ B) ⊆ (frontier A ∩ B) ∪ (frontier B ∩ A) := by
  intro x hx
  have hmem : x ∈ A ∩ B := by
    have h := frontier_subset_closure hx
    rwa [(hA.inter hB).closure_eq] at h
  have hx' : x ∈ closure (A ∩ B) \ interior (A ∩ B) := hx
  have hint : x ∉ interior A ∩ interior B := by
    have h := hx'.2
    rwa [interior_inter] at h
  by_cases hiA : x ∈ interior A
  · right
    exact ⟨⟨subset_closure hmem.2, fun hiB => hint ⟨hiA, hiB⟩⟩, hmem.1⟩
  · left
    exact ⟨⟨subset_closure hmem.1, hiA⟩, hmem.2⟩

/-- A boundary point of one solid in the other's interior is a boundary point of the
intersection. -/
theorem frontier_inter_interior_subset_frontier_inter :
    frontier A ∩ interior B ⊆ frontier (A ∩ B) := by
  rintro x ⟨hxA, hxB⟩
  have hxA' : x ∈ closure A \ interior A := hxA
  refine ⟨?_, fun hint => hxA'.2 (interior_mono inter_subset_left hint)⟩
  have h : x ∈ closure (interior B ∩ A) :=
    isOpen_interior.inter_closure ⟨hxB, hxA'.1⟩
  refine closure_mono ?_ h
  rintro y ⟨hyB, hyA⟩
  exact ⟨hyA, interior_subset hyB⟩

/-! ### Difference

The difference of closed solids, made closed again: `closure (A \ B)`. -/

/-- A boundary point of a difference of closed solids is a boundary point of the first that
the second does not hold in its interior, or a boundary point of the second that the first
holds. -/
theorem frontier_closure_diff_subset (hA : IsClosed A) (hB : IsClosed B) :
    frontier (closure (A \ B)) ⊆ (frontier A \ interior B) ∪ (frontier B ∩ A) := by
  intro x hx
  have hD : x ∈ closure (A \ B) := by
    have h := frontier_subset_closure hx
    rwa [closure_closure] at h
  have hxA : x ∈ A := by
    have h := closure_mono (Set.sdiff_subset : A \ B ⊆ A) hD
    rwa [hA.closure_eq] at h
  have hxiB : x ∉ interior B := by
    intro hiB
    have hsubc : A \ B ⊆ Bᶜ := fun y hy => hy.2
    have h := closure_mono hsubc hD
    rw [closure_compl] at h
    exact h hiB
  have hx' : x ∈ closure (closure (A \ B)) \ interior (closure (A \ B)) := hx
  by_cases hxB : x ∈ B
  · right
    exact ⟨⟨subset_closure hxB, hxiB⟩, hxA⟩
  · left
    refine ⟨⟨subset_closure hxA, fun hiA => hx'.2 ?_⟩, hxiB⟩
    have hopen : IsOpen (interior A ∩ Bᶜ) := isOpen_interior.inter hB.isOpen_compl
    have hsub : interior A ∩ Bᶜ ⊆ closure (A \ B) := fun y hy =>
      subset_closure ⟨interior_subset hy.1, hy.2⟩
    exact interior_maximal hsub hopen ⟨hiA, hxB⟩

/-- A boundary point of the first solid that the second does not hold is a boundary point of
the difference. -/
theorem frontier_diff_subset_frontier_closure_diff (hA : IsClosed A) (hB : IsClosed B) :
    frontier A \ B ⊆ frontier (closure (A \ B)) := by
  rintro x ⟨hxA, hxB⟩
  have hxA' : x ∈ closure A \ interior A := hxA
  have hD : x ∈ closure (A \ B) := by
    have h : x ∈ closure (Bᶜ ∩ A) := hB.isOpen_compl.inter_closure ⟨hxB, hxA'.1⟩
    refine closure_mono ?_ h
    rintro y ⟨hyB, hyA⟩
    exact ⟨hyA, hyB⟩
  refine ⟨subset_closure hD, fun hint => hxA'.2 ?_⟩
  have hsub : closure (A \ B) ⊆ A := by
    have h := closure_mono (Set.sdiff_subset : A \ B ⊆ A)
    rwa [hA.closure_eq] at h
  exact interior_mono hsub hint

/-- A boundary point of the second solid in the first's interior is a boundary point of the
difference, where the second solid is the closure of its interior. A solid that is not (a
sheet, a wire) cuts nothing out. -/
theorem frontier_inter_interior_subset_frontier_closure_diff (hB : IsClosed B)
    (hreg : B ⊆ closure (interior B)) :
    frontier B ∩ interior A ⊆ frontier (closure (A \ B)) := by
  rintro x ⟨hxB, hxA⟩
  have hxB' : x ∈ closure B \ interior B := hxB
  have hxc : x ∈ closure Bᶜ := by
    rw [closure_compl]
    exact hxB'.2
  have hD : x ∈ closure (A \ B) := by
    have h : x ∈ closure (interior A ∩ Bᶜ) := isOpen_interior.inter_closure ⟨hxA, hxc⟩
    refine closure_mono ?_ h
    rintro y ⟨hyA, hyB⟩
    exact ⟨interior_subset hyA, hyB⟩
  refine ⟨subset_closure hD, fun hint => ?_⟩
  -- The difference's interior is an open set about x that misses B's interior.
  have hmiss : interior (closure (A \ B)) ∩ interior B = ∅ := by
    apply eq_empty_of_forall_notMem
    rintro y ⟨hy1, hy2⟩
    have hsubc : A \ B ⊆ Bᶜ := fun z hz => hz.2
    have h := closure_mono hsubc (interior_subset hy1)
    rw [closure_compl] at h
    exact h hy2
  have hxcl : x ∈ closure (interior B) := hreg (by
    have h := hxB'.1
    rwa [hB.closure_eq] at h)
  have h : x ∈ closure (interior (closure (A \ B)) ∩ interior B) :=
    isOpen_interior.inter_closure ⟨hint, hxcl⟩
  rw [hmiss, closure_empty] at h
  exact h

/-! ### One point settles a piece -/

/-- A connected piece of anything that does not meet a solid's boundary lies wholly in the
solid's interior or wholly outside the solid. -/
theorem piece_subset_interior_or_disjoint_closure {P : Set X} (hP : IsPreconnected P)
    (h : Disjoint P (frontier B)) : P ⊆ interior B ∨ Disjoint P (closure B) := by
  by_contra hcon
  rw [not_or] at hcon
  obtain ⟨h1, h2⟩ := hcon
  obtain ⟨a, haP, ha⟩ := not_subset.1 h1
  obtain ⟨b, hbP, hb⟩ := not_disjoint_iff.1 h2
  have hoff : ∀ x ∈ P, x ∈ closure B → x ∈ interior B := by
    intro x hx hc
    by_contra hi
    exact Set.disjoint_left.1 h hx ⟨hc, hi⟩
  have hcov : P ⊆ interior B ∪ (closure B)ᶜ := by
    intro x hx
    by_cases hc : x ∈ closure B
    · exact Or.inl (hoff x hx hc)
    · exact Or.inr hc
  have ha' : a ∈ (closure B)ᶜ := fun hc => ha (hoff a haP hc)
  obtain ⟨z, -, hz1, hz2⟩ := hP (interior B) (closure B)ᶜ isOpen_interior
    isClosed_closure.isOpen_compl hcov ⟨b, hbP, hoff b hbP hb⟩ ⟨a, haP, ha'⟩
  exact hz2 (interior_subset_closure hz1)

/-- **Union, by pieces.** Cut `A`'s boundary along `B`'s into connected pieces. The pieces on
the union's boundary are those with a point outside `B`: one point of a piece tells for all
of it. -/
theorem union_kept_pieces {ι : Type*} (hB : IsClosed B) (P : ι → Set X)
    (hP : ∀ i, IsPreconnected (P i)) (hcover : frontier A \ frontier B = ⋃ i, P i) :
    frontier (A ∪ B) ∩ (frontier A \ frontier B) = ⋃ i ∈ {i | ∃ x ∈ P i, x ∉ B}, P i := by
  apply Subset.antisymm
  · rintro x ⟨hx, hxA⟩
    have hxP : x ∈ ⋃ i, P i := by rwa [← hcover]
    obtain ⟨i, hi⟩ := mem_iUnion.1 hxP
    have hx' : x ∈ closure (A ∪ B) \ interior (A ∪ B) := hx
    have hxB : x ∉ B := by
      intro hxB
      have hiB : x ∈ interior B := by
        by_contra h
        exact hxA.2 ⟨subset_closure hxB, h⟩
      exact hx'.2 (interior_mono subset_union_right hiB)
    exact mem_iUnion₂.2 ⟨i, ⟨x, hi, hxB⟩, hi⟩
  · intro x hx
    obtain ⟨i, ⟨w, hw, hwB⟩, hxi⟩ := mem_iUnion₂.1 hx
    have hsub : P i ⊆ frontier A \ frontier B := by
      rw [hcover]
      exact subset_iUnion P i
    have hdisj : Disjoint (P i) (frontier B) :=
      Set.disjoint_left.2 fun y hy hyB => (hsub hy).2 hyB
    rcases piece_subset_interior_or_disjoint_closure (hP i) hdisj with h | h
    · exact absurd (interior_subset (h hw)) hwB
    · have hxB : x ∉ B := fun hb => Set.disjoint_left.1 h hxi (subset_closure hb)
      exact ⟨frontier_diff_subset_frontier_union hB ⟨(hsub hxi).1, hxB⟩, hsub hxi⟩

/-- **Intersection, by pieces.** Cut `A`'s boundary along `B`'s into connected pieces. The
pieces on the intersection's boundary are those with a point in `B`. -/
theorem inter_kept_pieces {ι : Type*} (hA : IsClosed A) (hB : IsClosed B) (P : ι → Set X)
    (hP : ∀ i, IsPreconnected (P i)) (hcover : frontier A \ frontier B = ⋃ i, P i) :
    frontier (A ∩ B) ∩ (frontier A \ frontier B) = ⋃ i ∈ {i | ∃ x ∈ P i, x ∈ B}, P i := by
  apply Subset.antisymm
  · rintro x ⟨hx, hxA⟩
    have hxP : x ∈ ⋃ i, P i := by rwa [← hcover]
    obtain ⟨i, hi⟩ := mem_iUnion.1 hxP
    have hmem : x ∈ A ∩ B := by
      have h := frontier_subset_closure hx
      rwa [(hA.inter hB).closure_eq] at h
    exact mem_iUnion₂.2 ⟨i, ⟨x, hi, hmem.2⟩, hi⟩
  · intro x hx
    obtain ⟨i, ⟨w, hw, hwB⟩, hxi⟩ := mem_iUnion₂.1 hx
    have hsub : P i ⊆ frontier A \ frontier B := by
      rw [hcover]
      exact subset_iUnion P i
    have hdisj : Disjoint (P i) (frontier B) :=
      Set.disjoint_left.2 fun y hy hyB => (hsub hy).2 hyB
    rcases piece_subset_interior_or_disjoint_closure (hP i) hdisj with h | h
    · exact ⟨frontier_inter_interior_subset_frontier_inter ⟨(hsub hxi).1, h hxi⟩, hsub hxi⟩
    · exact absurd (subset_closure hwB) (Set.disjoint_left.1 h hw)

/-- **Difference, by pieces, the first solid's faces.** Cut `A`'s boundary along `B`'s into
connected pieces. The pieces on the difference's boundary are those with a point outside
`B`. -/
theorem diff_kept_pieces {ι : Type*} (hA : IsClosed A) (hB : IsClosed B) (P : ι → Set X)
    (hP : ∀ i, IsPreconnected (P i)) (hcover : frontier A \ frontier B = ⋃ i, P i) :
    frontier (closure (A \ B)) ∩ (frontier A \ frontier B) =
      ⋃ i ∈ {i | ∃ x ∈ P i, x ∉ B}, P i := by
  apply Subset.antisymm
  · rintro x ⟨hx, hxA⟩
    have hxP : x ∈ ⋃ i, P i := by rwa [← hcover]
    obtain ⟨i, hi⟩ := mem_iUnion.1 hxP
    have hxB : x ∉ B := by
      intro hxB
      rcases frontier_closure_diff_subset hA hB hx with ⟨-, hiB⟩ | ⟨hfB, -⟩
      · exact hxA.2 ⟨subset_closure hxB, hiB⟩
      · exact hxA.2 hfB
    exact mem_iUnion₂.2 ⟨i, ⟨x, hi, hxB⟩, hi⟩
  · intro x hx
    obtain ⟨i, ⟨w, hw, hwB⟩, hxi⟩ := mem_iUnion₂.1 hx
    have hsub : P i ⊆ frontier A \ frontier B := by
      rw [hcover]
      exact subset_iUnion P i
    have hdisj : Disjoint (P i) (frontier B) :=
      Set.disjoint_left.2 fun y hy hyB => (hsub hy).2 hyB
    rcases piece_subset_interior_or_disjoint_closure (hP i) hdisj with h | h
    · exact absurd (interior_subset (h hw)) hwB
    · have hxB : x ∉ B := fun hb => Set.disjoint_left.1 h hxi (subset_closure hb)
      exact ⟨frontier_diff_subset_frontier_closure_diff hA hB ⟨(hsub hxi).1, hxB⟩, hsub hxi⟩

/-- **Difference, by pieces, the second solid's faces.** Cut `B`'s boundary along `A`'s into
connected pieces. The pieces on the difference's boundary are those with a point in `A`,
where `B` is the closure of its interior. -/
theorem diff_kept_pieces_of_second {ι : Type*} (hA : IsClosed A) (hB : IsClosed B)
    (hreg : B ⊆ closure (interior B)) (P : ι → Set X)
    (hP : ∀ i, IsPreconnected (P i)) (hcover : frontier B \ frontier A = ⋃ i, P i) :
    frontier (closure (A \ B)) ∩ (frontier B \ frontier A) =
      ⋃ i ∈ {i | ∃ x ∈ P i, x ∈ A}, P i := by
  apply Subset.antisymm
  · rintro x ⟨hx, hxB⟩
    have hxP : x ∈ ⋃ i, P i := by rwa [← hcover]
    obtain ⟨i, hi⟩ := mem_iUnion.1 hxP
    have hxA : x ∈ A := by
      rcases frontier_closure_diff_subset hA hB hx with ⟨hfA, -⟩ | ⟨-, hxA⟩
      · exact absurd hfA hxB.2
      · exact hxA
    exact mem_iUnion₂.2 ⟨i, ⟨x, hi, hxA⟩, hi⟩
  · intro x hx
    obtain ⟨i, ⟨w, hw, hwA⟩, hxi⟩ := mem_iUnion₂.1 hx
    have hsub : P i ⊆ frontier B \ frontier A := by
      rw [hcover]
      exact subset_iUnion P i
    have hdisj : Disjoint (P i) (frontier A) :=
      Set.disjoint_left.2 fun y hy hyA => (hsub hy).2 hyA
    rcases piece_subset_interior_or_disjoint_closure (hP i) hdisj with h | h
    · exact ⟨frontier_inter_interior_subset_frontier_closure_diff hB hreg
        ⟨(hsub hxi).1, h hxi⟩, hsub hxi⟩
    · exact absurd (subset_closure hwA) (Set.disjoint_left.1 h hw)

/-! ### Booleans of solids are solids -/

/-- The union of two solids, each the closure of its interior, is the closure of its
interior. -/
theorem closure_interior_union (hA : IsClosed A) (hB : IsClosed B)
    (hrA : A ⊆ closure (interior A)) (hrB : B ⊆ closure (interior B)) :
    closure (interior (A ∪ B)) = A ∪ B := by
  apply Subset.antisymm
  · exact (closure_mono interior_subset).trans (hA.union hB).closure_subset
  · exact union_subset
      (hrA.trans (closure_mono (interior_mono subset_union_left)))
      (hrB.trans (closure_mono (interior_mono subset_union_right)))

/-- The difference of a solid that is the closure of its interior and a closed solid, closed
up, is the closure of its interior. -/
theorem closure_interior_closure_diff (hB : IsClosed B) (hrA : A ⊆ closure (interior A)) :
    closure (interior (closure (A \ B))) = closure (A \ B) := by
  apply Subset.antisymm
  · exact (closure_mono interior_subset).trans isClosed_closure.closure_subset
  · apply closure_minimal _ isClosed_closure
    have h1 : A \ B ⊆ closure (interior A ∩ Bᶜ) := fun x hx =>
      hB.isOpen_compl.closure_inter ⟨hrA hx.1, hx.2⟩
    have h2 : interior A ∩ Bᶜ ⊆ interior (closure (A \ B)) :=
      interior_maximal (fun x hx => subset_closure ⟨interior_subset hx.1, hx.2⟩)
        (isOpen_interior.inter hB.isOpen_compl)
    exact h1.trans (closure_mono h2)

/-- **The regularized intersection.** Off the two solids' common boundary, the closure of
the common interior has the boundary of the plain intersection, where each solid is the
closure of its interior. -/
theorem frontier_regularized_inter (hA : IsClosed A) (hB : IsClosed B)
    (hrA : A ⊆ closure (interior A)) (hrB : B ⊆ closure (interior B)) :
    frontier (closure (interior A ∩ interior B)) \ (frontier A ∩ frontier B) =
      frontier (A ∩ B) \ (frontier A ∩ frontier B) := by
  have hsub : closure (interior A ∩ interior B) ⊆ A ∩ B :=
    closure_minimal (inter_subset_inter interior_subset interior_subset) (hA.inter hB)
  have key : ∀ x, x ∉ frontier A ∩ frontier B →
      ∀ᶠ y in 𝓝 x, (y ∈ closure (interior A ∩ interior B) ↔ y ∈ A ∩ B) := by
    intro x hx
    have hcases : x ∉ frontier A ∨ x ∉ frontier B := by
      by_contra h
      push Not at h
      exact hx h
    rcases hcases with h | h
    · by_cases hxA : x ∈ A
      · have hint : x ∈ interior A := by
          by_contra hni
          exact h (⟨subset_closure hxA, hni⟩ : x ∈ closure A \ interior A)
        filter_upwards [isOpen_interior.mem_nhds hint] with y hy
        exact ⟨fun hy' => hsub hy', fun hy' => isOpen_interior.inter_closure ⟨hy, hrB hy'.2⟩⟩
      · filter_upwards [hA.isOpen_compl.mem_nhds hxA] with y hy
        exact ⟨fun hy' => absurd (hsub hy').1 hy, fun hy' => absurd hy'.1 hy⟩
    · by_cases hxB : x ∈ B
      · have hint : x ∈ interior B := by
          by_contra hni
          exact h (⟨subset_closure hxB, hni⟩ : x ∈ closure B \ interior B)
        filter_upwards [isOpen_interior.mem_nhds hint] with y hy
        exact ⟨fun hy' => hsub hy', fun hy' => isOpen_interior.closure_inter ⟨hrA hy'.1, hy⟩⟩
      · filter_upwards [hB.isOpen_compl.mem_nhds hxB] with y hy
        exact ⟨fun hy' => absurd (hsub hy').2 hy, fun hy' => absurd hy'.2 hy⟩
  ext x
  constructor
  · rintro ⟨hx, hxc⟩
    exact ⟨(mem_frontier_iff_of_eventuallyEq (key x hxc)).1 hx, hxc⟩
  · rintro ⟨hx, hxc⟩
    exact ⟨(mem_frontier_iff_of_eventuallyEq (key x hxc)).2 hx, hxc⟩

/-- **Regularized intersection, by pieces.** Cut `A`'s boundary along `B`'s into connected
pieces. The pieces on the boundary of the closure of the common interior are those with a
point in `B`, where each solid is the closure of its interior. -/
theorem regularized_inter_kept_pieces {ι : Type*} (hA : IsClosed A) (hB : IsClosed B)
    (hrA : A ⊆ closure (interior A)) (hrB : B ⊆ closure (interior B)) (P : ι → Set X)
    (hP : ∀ i, IsPreconnected (P i)) (hcover : frontier A \ frontier B = ⋃ i, P i) :
    frontier (closure (interior A ∩ interior B)) ∩ (frontier A \ frontier B) =
      ⋃ i ∈ {i | ∃ x ∈ P i, x ∈ B}, P i := by
  rw [← inter_kept_pieces hA hB P hP hcover]
  have h := frontier_regularized_inter hA hB hrA hrB
  ext x
  constructor
  · rintro ⟨hx, hxA, hxB⟩
    have h1 : x ∈ frontier (A ∩ B) \ (frontier A ∩ frontier B) := by
      rw [← h]
      exact ⟨hx, fun hc => hxB hc.2⟩
    exact ⟨h1.1, hxA, hxB⟩
  · rintro ⟨hx, hxA, hxB⟩
    have h1 : x ∈ frontier (closure (interior A ∩ interior B)) \
        (frontier A ∩ frontier B) := by
      rw [h]
      exact ⟨hx, fun hc => hxB hc.2⟩
    exact ⟨h1.1, hxA, hxB⟩

/-! ### Where the two boundaries coincide -/

/-- Where the two solids agree near a point (their faces coincide and face the same way),
the union has the first solid's boundary there. -/
theorem mem_frontier_union_iff_of_same {x : X} (h : ∀ᶠ y in 𝓝 x, (y ∈ A ↔ y ∈ B)) :
    x ∈ frontier (A ∪ B) ↔ x ∈ frontier A :=
  mem_frontier_iff_of_eventuallyEq
    (h.mono fun _ hy => ⟨fun hy' => hy'.elim id hy.2, Or.inl⟩)

/-- Where the two solids agree near a point, the intersection has the first solid's boundary
there. -/
theorem mem_frontier_inter_iff_of_same {x : X} (h : ∀ᶠ y in 𝓝 x, (y ∈ A ↔ y ∈ B)) :
    x ∈ frontier (A ∩ B) ↔ x ∈ frontier A :=
  mem_frontier_iff_of_eventuallyEq
    (h.mono fun _ hy => ⟨fun hy' => hy'.1, fun hy' => ⟨hy', hy.1 hy'⟩⟩)

/-- Where the two solids agree near a point, the difference has nothing there. -/
theorem notMem_closure_diff_of_same {x : X} (h : ∀ᶠ y in 𝓝 x, (y ∈ A ↔ y ∈ B)) :
    x ∉ closure (A \ B) := by
  rw [mem_closure_iff_frequently, Filter.not_frequently]
  exact h.mono fun _ hy hy' => hy'.2 (hy.1 hy'.1)

/-- Where the two solids between them fill a neighbourhood of a point (their faces coincide
and face opposite ways), the union has no boundary there. -/
theorem notMem_frontier_union_of_cover {x : X} (h : ∀ᶠ y in 𝓝 x, y ∈ A ∪ B) :
    x ∉ frontier (A ∪ B) := by
  intro hx
  have hx' : x ∈ closure (A ∪ B) \ interior (A ∪ B) := hx
  exact hx'.2 (mem_interior_iff_mem_nhds.2 h)

/-- Where the two solids' interiors do not meet near a point, the regularized intersection
has nothing there. -/
theorem notMem_closure_regularized_inter_of_opposite {x : X}
    (h : ∀ᶠ y in 𝓝 x, y ∉ interior A ∩ interior B) :
    x ∉ closure (interior A ∩ interior B) := by
  rw [mem_closure_iff_frequently, Filter.not_frequently]
  exact h

/-- Where the second solid holds no interior point of the first near a point, the difference
has the first solid's boundary there, the first being the closure of its interior. -/
theorem mem_frontier_closure_diff_iff_of_opposite (hA : IsClosed A)
    (hrA : A ⊆ closure (interior A)) {x : X} (h : ∀ᶠ y in 𝓝 x, y ∈ interior A → y ∉ B) :
    x ∈ frontier (closure (A \ B)) ↔ x ∈ frontier A := by
  apply mem_frontier_iff_of_eventuallyEq
  obtain ⟨U, hU, hUo, hxU⟩ := eventually_nhds_iff.1 h
  filter_upwards [hUo.mem_nhds hxU] with y hy
  constructor
  · intro hy'
    exact closure_minimal Set.sdiff_subset hA hy'
  · intro hy'
    have h1 : y ∈ closure (interior A ∩ U) := hUo.closure_inter ⟨hrA hy', hy⟩
    have h2 : interior A ∩ U ⊆ A \ B := fun z hz => ⟨interior_subset hz.1, hU z hz.2 hz.1⟩
    exact closure_mono h2 h1

end BRep
