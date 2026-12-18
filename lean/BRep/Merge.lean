/-
Patches that lie on one another over an area, merged.

Two candidate patches may cover the same surface: the tracks of one edge as the border of two
faces, the charts of one envelope, a face that arrives where another started. Put the patches
in order and cut each back to what no earlier one covers. The patches still hold the same
points, and now two of them meet only in sets of no area, if the borders of the places where
they lay on one another had none.
-/
import BRep.Cuts

namespace BRep

open Set Topology Filter MeasureTheory

section Merge

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E] {ι : Type*}

/-- The parameters of patch `j` whose points are also on patch `k`. -/
def overlap (σ : ι → V → E) (D : ι → Set V) (j k : ι) : Set V := D j ∩ σ j ⁻¹' (σ k '' D k)

/-- **The merged regions**: of patch `j`, the closure of what no earlier patch covers. -/
def merged [LT ι] (σ : ι → V → E) (D : ι → Set V) (j : ι) : Set V :=
  closure (D j \ ⋃ k ∈ {k | k < j}, overlap σ D j k)

variable {σ : ι → V → E} {D : ι → Set V}

omit [NormedSpace ℝ V] [NormedSpace ℝ E] in
theorem isClosed_overlap (hD : ∀ j, IsCompact (D j)) (hσ : ∀ j, ContinuousOn (σ j) (D j))
    (j k : ι) : IsClosed (overlap σ D j k) :=
  (hσ j).preimage_isClosed_of_isClosed (hD j).isClosed
    ((hD k).image_of_continuousOn (hσ k)).isClosed

omit [NormedSpace ℝ V] [NormedAddCommGroup E] [NormedSpace ℝ E] in
theorem merged_subset [LT ι] (hD : ∀ j, IsCompact (D j)) (j : ι) : merged σ D j ⊆ D j :=
  closure_minimal sdiff_subset (hD j).isClosed

omit [NormedSpace ℝ V] [NormedAddCommGroup E] [NormedSpace ℝ E] in
theorem isCompact_merged [LT ι] (hD : ∀ j, IsCompact (D j)) (j : ι) :
    IsCompact (merged σ D j) :=
  (hD j).of_isClosed_subset isClosed_closure (merged_subset hD j)

omit [NormedSpace ℝ V] [NormedAddCommGroup E] [NormedSpace ℝ E] in
/-- **Merging loses no point.** -/
theorem iUnion_merged [LinearOrder ι] [Finite ι] (hD : ∀ j, IsCompact (D j)) :
    ⋃ j, σ j '' merged σ D j = ⋃ j, σ j '' D j := by
  refine Subset.antisymm (iUnion_mono fun j => image_mono (merged_subset hD j)) fun x hx => ?_
  have hne : {j | x ∈ σ j '' D j}.Nonempty := mem_iUnion.1 hx
  obtain ⟨j, hj, hmin⟩ := Set.exists_min_image _ id (Set.toFinite _) hne
  obtain ⟨u, hu, rfl⟩ := hj
  refine mem_iUnion.2 ⟨j, u, subset_closure ⟨hu, fun h => ?_⟩, rfl⟩
  obtain ⟨k, hk, -, hkx⟩ := mem_iUnion₂.1 h
  exact absurd (hmin k hkx) (not_le.2 hk)

omit [NormedSpace ℝ V] [NormedAddCommGroup E] [NormedSpace ℝ E] in
/-- What a merged patch still shares with an earlier one is on the border of their overlap. -/
theorem merged_inter_overlap_subset [LT ι] {j k : ι} (hk : k < j) :
    merged σ D j ∩ overlap σ D j k ⊆ frontier (overlap σ D j k) := by
  rintro u ⟨hu, ho⟩
  refine ⟨subset_closure ho, fun hint => ?_⟩
  obtain ⟨w, hw, hwN⟩ := mem_closure_iff.1 hu _ isOpen_interior hint
  exact hwN.2 (mem_iUnion₂.2 ⟨k, hk, interior_subset hw⟩)

variable [FiniteDimensional ℝ V] [FiniteDimensional ℝ E] [MeasurableSpace V] [BorelSpace V] (μ : Measure V)
  [μ.IsAddHaarMeasure]

/-- **A null set stays null from patch to patch.** Let `W` be parameters of the second patch of
measure zero. The regular parameters of the first patch whose points the second passes at `W`
have measure zero. -/
theorem measure_transition_eq_zero {σ₁ σ₂ : V → E} {W : Set V} (hW : μ W = 0) :
    μ {u | (ContDiffAt ℝ 1 σ₁ u ∧ Function.Injective (fderiv ℝ σ₁ u)) ∧
      ∃ w ∈ W, σ₁ u = σ₂ w ∧ ContDiffAt ℝ 1 σ₂ w} = 0 := by
  let Z : Set (V × V) := {p | (ContDiffAt ℝ 1 σ₁ p.1 ∧ Function.Injective (fderiv ℝ σ₁ p.1)) ∧
    p.2 ∈ W ∧ σ₁ p.1 = σ₂ p.2 ∧ ContDiffAt ℝ 1 σ₂ p.2}
  have key : ∀ p ∈ Z, ∃ N ∈ 𝓝 p, μ (Prod.fst '' (N ∩ Z)) = 0 := by
    rintro ⟨u, w⟩ ⟨⟨h1, hinj⟩, -, he, h2⟩
    -- seen through a left inverse of its derivative the first patch is a local chart of `V`
    obtain ⟨P', hP'⟩ := LinearMap.exists_leftInverse_of_injective
      (fderiv ℝ σ₁ u : V →ₗ[ℝ] E) (LinearMap.ker_eq_bot.2 hinj)
    let P : E →L[ℝ] V := LinearMap.toContinuousLinearMap P'
    have hP : ∀ v, P (fderiv ℝ σ₁ u v) = v := fun v => congrArg (fun L : V →ₗ[ℝ] V => L v) hP'
    have hφ : ContDiffAt ℝ 1 (fun v => P (σ₁ v)) u := P.contDiff.contDiffAt.comp u h1
    have hφ' : HasFDerivAt (fun v => P (σ₁ v))
        ((ContinuousLinearEquiv.refl ℝ V : V ≃L[ℝ] V) : V →L[ℝ] V) u := by
      have h := P.hasFDerivAt.comp u (h1.differentiableAt one_ne_zero).hasFDerivAt
      refine h.congr_fderiv ?_
      ext v
      exact hP v
    have hg := hφ.to_localInverse hφ' one_ne_zero
    have hleft := (hφ.hasStrictFDerivAt hφ' one_ne_zero).eventually_left_inverse
    have hψ : ContDiffAt ℝ 1 (fun v => hφ.localInverse hφ' one_ne_zero (P (σ₂ v))) w := by
      refine ContDiffAt.comp w (g := hφ.localInverse hφ' one_ne_zero) ?_
        (P.contDiff.contDiffAt.comp w h2)
      have he' : σ₁ u = σ₂ w := he
      show ContDiffAt ℝ 1 (hφ.localInverse hφ' one_ne_zero) (P (σ₂ w))
      rw [← he']
      exact hg
    have hψ' := hψ.eventually (by simp)
    refine ⟨_, prod_mem_nhds hleft hψ', measure_mono_null ?_
      (addHaar_image_eq_zero_of_differentiableOn_of_addHaar_eq_zero μ
        (f := fun v => hφ.localInverse hφ' one_ne_zero (P (σ₂ v)))
        (s := W ∩ {v | ContDiffAt ℝ 1 (fun v => hφ.localInverse hφ' one_ne_zero (P (σ₂ v))) v})
        (fun v hv => (hv.2.differentiableAt one_ne_zero).differentiableWithinAt)
        (measure_mono_null inter_subset_left hW))⟩
    rintro _ ⟨⟨a, b⟩, ⟨⟨ha, hb⟩, -, hbW, hab, -⟩, rfl⟩
    refine ⟨b, ⟨hbW, hb⟩, ?_⟩
    have hab' : σ₁ a = σ₂ b := hab
    show hφ.localInverse hφ' one_ne_zero (P (σ₂ b)) = a
    rw [← hab']
    exact ha
  choose! N hN h0 using key
  obtain ⟨t, htZ, htc, hcov⟩ := TopologicalSpace.countable_cover_nhdsWithin
    (f := N) (s := Z) fun p hp => mem_nhdsWithin_of_mem_nhds (hN p hp)
  refine measure_mono_null (t := ⋃ p ∈ t, Prod.fst '' (N p ∩ Z)) ?_
    ((measure_biUnion_null_iff htc).2 fun p hp => h0 p (htZ hp))
  rintro u ⟨hu, w, hw, he, h2⟩
  have hZ : (u, w) ∈ Z := ⟨hu, hw, he, h2⟩
  obtain ⟨p, hp, hmem⟩ := mem_iUnion₂.1 (hcov hZ)
  exact mem_iUnion₂.2 ⟨p, hp, (u, w), ⟨hmem, hZ⟩, rfl⟩

omit [NormedSpace ℝ V] [NormedSpace ℝ E] [FiniteDimensional ℝ V] [FiniteDimensional ℝ E]
  [BorelSpace V] [μ.IsAddHaarMeasure] in
/-- The merged regions' borders are null where the patches' borders and the overlaps' are. -/
theorem measure_merged_border [LinearOrder ι] [Finite ι] (hD : ∀ j, IsCompact (D j))
    (hσ : ∀ j, ContinuousOn (σ j) (D j)) (hborder : ∀ j, μ (D j \ interior (D j)) = 0)
    (hover : ∀ j k, k < j → μ (frontier (overlap σ D j k)) = 0) (j : ι) :
    μ (merged σ D j \ interior (merged σ D j)) = 0 := by
  have : Countable ι := Finite.to_countable
  refine measure_mono_null (t := (D j \ interior (D j)) ∪
    ⋃ k ∈ {k | k < j}, frontier (overlap σ D j k)) ?_
    (measure_union_null (hborder j)
      ((measure_biUnion_null_iff (Set.to_countable _)).2 fun k hk => hover j k hk))
  rintro u ⟨hu, hno⟩
  have huD := merged_subset hD j hu
  by_cases hint : u ∈ interior (D j)
  swap
  · exact Or.inl ⟨huD, hint⟩
  by_cases hov : u ∈ ⋃ k ∈ {k | k < j}, overlap σ D j k
  · obtain ⟨k, hk, ho⟩ := mem_iUnion₂.1 hov
    exact Or.inr (mem_iUnion₂.2 ⟨k, hk, merged_inter_overlap_subset hk ⟨hu, ho⟩⟩)
  · exfalso
    apply hno
    have hcl : IsClosed (⋃ k ∈ {k | k < j}, overlap σ D j k) :=
      (Set.toFinite _).isClosed_biUnion fun k _ => isClosed_overlap hD hσ j k
    refine mem_interior.2 ⟨interior (D j) \ ⋃ k ∈ {k | k < j}, overlap σ D j k, ?_,
      isOpen_interior.sdiff hcl, hint, hov⟩
    exact (sdiff_subset_sdiff_left interior_subset).trans subset_closure

/-- **Merged patches do not lie on one another.** If singular points take no area, no patch
lies on itself over an area, and the overlaps have null borders, then the places where two
merged patches touch without crossing at an angle take no area. -/
theorem measure_tangentialOf_merged [LinearOrder ι] (hD : ∀ j, IsCompact (D j))
    (hσ : ∀ j, ∀ u ∈ D j, ContDiffAt ℝ 1 (σ j) u)
    (hsing : ∀ j, μ {u | u ∈ D j ∧ ¬ Function.Injective (fderiv ℝ (σ j) u)} = 0)
    (hself : ∀ j, μ (tangentialOf σ D j j) = 0)
    (hover : ∀ j k, k < j → μ (frontier (overlap σ D j k)) = 0) (j k : ι) :
    μ (tangentialOf σ (merged σ D) j k) = 0 := by
  rcases lt_trichotomy k j with hk | rfl | hk
  · refine measure_mono_null ?_ (hover j k hk)
    rintro u ⟨hu, w, hw, -, he, -⟩
    exact merged_inter_overlap_subset hk
      ⟨hu, merged_subset hD j hu, w, merged_subset hD k hw, he.symm⟩
  · refine measure_mono_null ?_ (hself k)
    rintro u ⟨hu, w, hw, h⟩
    exact ⟨merged_subset hD k hu, w, merged_subset hD k hw, h⟩
  · refine measure_mono_null ?_ (measure_union_null (hsing j)
      (measure_transition_eq_zero μ (σ₁ := σ j) (σ₂ := σ k) (hover k j hk)))
    rintro u ⟨hu, w, hw, -, he, -⟩
    have huD := merged_subset hD j hu
    have hwD := merged_subset hD k hw
    by_cases hinj : Function.Injective (fderiv ℝ (σ j) u)
    · exact Or.inr ⟨⟨hσ j u huD, hinj⟩, w,
        merged_inter_overlap_subset hk ⟨hw, hwD, u, huD, he⟩, he, hσ k w hwD⟩
    · exact Or.inl ⟨huD, hinj⟩

end Merge

end BRep
