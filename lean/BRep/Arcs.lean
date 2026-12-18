/-
The trim curves are curves.

Near a crossing at an angle of two regular patches the crossings are a smooth regular patch of
one parameter fewer than the surfaces have: an arc, for surfaces in space. A compact set of
such crossings is held by finitely many arcs. The same for the folds of an envelope. So away
from the patches' own borders, the edges that the trim makes are finitely many smooth arcs.
-/
import BRep.General

namespace BRep

open Set Topology Filter MeasureTheory

/-! ### The edges of a boundary representation -/

section Edges

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E] {faces : Set (Face V E)} {C S : Set E}

/-- The border of a face: its surface where the closed region goes beyond the open one. -/
def Face.border (f : Face V E) : Set E := f.surface '' (closure f.region \ f.region)

/-- The edges of a boundary representation: the borders of its faces. -/
def edgesOf (faces : Set (Face V E)) : Set E := ⋃ f ∈ faces, f.border

/-- **The edge set can be taken to be exactly the faces' borders.** They lie on the solid's
boundary, and every boundary point is inside exactly one face or on an edge. -/
theorem IsBRep.tight (h : IsBRep faces C S) :
    IsBRep faces (edgesOf faces) S ∧ edgesOf faces ⊆ frontier S ∩ C := by
  have hC : edgesOf faces ⊆ C := iUnion₂_subset h.border
  refine ⟨{ h with
    border := fun f hf => subset_biUnion_of_mem (u := Face.border) hf
    inner_off := fun f hf => (h.inner_off f hf).mono_right hC }, subset_inter ?_ hC⟩
  rw [h.frontier_eq]
  exact iUnion₂_mono fun f _ => image_mono sdiff_subset

end Edges

/-! ### Crossings -/

section Arcs

variable {K V E : Type*} [NormedAddCommGroup K] [NormedSpace ℝ K] [FiniteDimensional ℝ K]
  [NormedAddCommGroup V] [NormedSpace ℝ V] [FiniteDimensional ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E] [FiniteDimensional ℝ E]

/-- **Crossings at an angle are finitely many smooth arcs.** Let `Z` be a compact set of pairs of
parameters at which two smooth regular patches cross at an angle. Then finitely many arcs
`γ i` of such pairs, each smooth over a closed ball of one parameter fewer than the patches
have, hold all of `Z`; along each, the point of space moves smoothly and regularly. -/
theorem exists_finite_crossing_arcs {σ₁ σ₂ : V → E} {Z : Set (V × V)} (hZ : IsCompact Z)
    (h₁ : ∀ p ∈ Z, ContDiffAt ℝ 1 σ₁ p.1 ∧ Function.Injective (fderiv ℝ σ₁ p.1))
    (h₂ : ∀ p ∈ Z, ContDiffAt ℝ 1 σ₂ p.2) (hx : ∀ p ∈ Z, σ₁ p.1 = σ₂ p.2)
    (hang : ∀ p ∈ Z, AtAngle σ₁ σ₂ p.1 p.2)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E)
    (hdimK : Module.finrank ℝ K + 1 = Module.finrank ℝ V) :
    ∃ (n : ℕ) (γ : Fin n → K → V × V) (r : Fin n → ℝ), (∀ i, 0 < r i) ∧
      Z ⊆ ⋃ i, γ i '' Metric.closedBall (0 : K) (r i) ∧
      ∀ i, ∀ s ∈ Metric.closedBall (0 : K) (r i), σ₁ (γ i s).1 = σ₂ (γ i s).2 ∧
        ContDiffAt ℝ 1 (γ i) s ∧ ContDiffAt ℝ 1 (fun s => σ₁ (γ i s).1) s ∧
          Function.Injective (fderiv ℝ (fun s => σ₁ (γ i s).1) s) := by
  have hd : ∀ p : V × V, ContDiffAt ℝ 1 σ₁ p.1 → ContDiffAt ℝ 1 σ₂ p.2 →
      ContDiffAt ℝ 1 (fun p : V × V => σ₁ p.1 - σ₂ p.2) p ∧
        ∀ a b, fderiv ℝ (fun p : V × V => σ₁ p.1 - σ₂ p.2) p (a, b) =
          fderiv ℝ σ₁ p.1 a - fderiv ℝ σ₂ p.2 b := by
    intro p h1 h2
    refine ⟨(h1.comp p contDiffAt_fst).sub (h2.comp p contDiffAt_snd), fun a b => ?_⟩
    have h := (HasFDerivAt.comp p (g := σ₁) (h1.differentiableAt one_ne_zero).hasFDerivAt
      hasFDerivAt_fst).sub (HasFDerivAt.comp p (g := σ₂)
        (h2.differentiableAt one_ne_zero).hasFDerivAt hasFDerivAt_snd)
    have h' : HasFDerivAt (fun p : V × V => σ₁ p.1 - σ₂ p.2)
      ((fderiv ℝ σ₁ p.1).comp (ContinuousLinearMap.fst ℝ V V) -
        (fderiv ℝ σ₂ p.2).comp (ContinuousLinearMap.snd ℝ V V)) p := h
    rw [h'.fderiv]
    rfl
  -- near `Z` the patches stay smooth, and the first patch and the second stay regular
  have hinj₂ : ∀ p ∈ Z, Function.Injective (fderiv ℝ σ₂ p.2) := by
    intro p hp
    obtain ⟨A₁, A₂, -, h2, hinj, -⟩ := hang p hp
    rw [h2.hasFDerivAt.fderiv]
    exact hinj
  obtain ⟨n, γ, r, hr, hcov, hγ⟩ := exists_finite_patches_of_zeros (V := K)
    (g := fun p : V × V => σ₁ p.1 - σ₂ p.2) hZ (fun p hp => (hd p (h₁ p hp).1 (h₂ p hp)).1)
    (fun p hp => sub_eq_zero.2 (hx p hp))
    (fun p hp => by
      -- the second tangent plane is a hyperplane, and the first leads off it
      obtain ⟨A₁, A₂, h1, h2, hinj, m, hm⟩ := hang p hp
      let T : V × ℝ →ₗ[ℝ] E :=
        (A₂ : V →ₗ[ℝ] E).coprod (LinearMap.toSpanSingleton ℝ E (A₁ m))
      have hT : ∀ q : V × ℝ, T q = A₂ q.1 + q.2 • A₁ m := fun q => by simp [T]
      have hTi : Function.Injective T := by
        rw [injective_iff_map_eq_zero]
        rintro ⟨v, s⟩ h0
        rw [hT] at h0
        have hs : s = 0 := by
          by_contra hs
          refine hm (-(s⁻¹ • v)) ?_
          have h3 : A₂ v = -(s • A₁ m) := eq_neg_of_add_eq_zero_left h0
          rw [map_neg, map_smul, h3, smul_neg, smul_smul, inv_mul_cancel₀ hs, one_smul, neg_neg]
        have h0' : A₂ v + s • A₁ m = 0 := h0
        rw [hs, zero_smul, add_zero] at h0'
        have hv : v = 0 := hinj (h0'.trans (map_zero _).symm)
        rw [hs, hv]
        rfl
      have hTs : Function.Surjective T :=
        (LinearMap.injective_iff_surjective_of_finrank_eq_finrank
          (by rw [Module.finrank_prod, Module.finrank_self, hdim])).1 hTi
      intro y
      obtain ⟨⟨v, s⟩, hvs⟩ := hTs y
      rw [hT] at hvs
      refine ⟨(s • m, -v), ?_⟩
      rw [(hd p (h₁ p hp).1 (h₂ p hp)).2, h1.hasFDerivAt.fderiv, h2.hasFDerivAt.fderiv, map_smul,
        map_neg, sub_neg_eq_add, add_comm]
      exact hvs)
    (by rw [Module.finrank_prod]; omega)
    (O := fun p => (ContDiffAt ℝ 1 σ₁ p.1 ∧ Function.Injective (fderiv ℝ σ₁ p.1)) ∧
      ContDiffAt ℝ 1 σ₂ p.2 ∧ Function.Injective (fderiv ℝ σ₂ p.2))
    (fun p hp => by
      have e1 := (continuous_fst.tendsto p).eventually
        (((h₁ p hp).1.eventually (by simp)).and (eventually_regular (h₁ p hp).1 (h₁ p hp).2))
      have e2 := (continuous_snd.tendsto p).eventually
        (((h₂ p hp).eventually (by simp)).and (eventually_regular (h₂ p hp) (hinj₂ p hp)))
      filter_upwards [e1, e2] with q hq1 hq2
      exact ⟨⟨hq1.1, hq1.2.2⟩, hq2.1, hq2.2.2⟩)
  refine ⟨n, γ, r, hr, hcov, fun i s hs => ?_⟩
  obtain ⟨h0, ⟨⟨h1, hi1⟩, h2, hi2⟩, hγs, hγi⟩ := hγ i s hs
  refine ⟨sub_eq_zero.1 h0.self_of_nhds, hγs, h1.comp s (contDiffAt_fst.comp s hγs), ?_⟩
  have hγd := (hγs.differentiableAt one_ne_zero).hasFDerivAt
  have hD : HasFDerivAt (fun s => σ₁ (γ i s).1)
      ((fderiv ℝ σ₁ (γ i s).1).comp ((ContinuousLinearMap.fst ℝ V V).comp (fderiv ℝ (γ i) s))) s :=
    HasFDerivAt.comp s (g := σ₁) (h1.differentiableAt one_ne_zero).hasFDerivAt
      (HasFDerivAt.comp s (g := Prod.fst) hasFDerivAt_fst hγd)
  rw [hD.fderiv, injective_iff_map_eq_zero]
  intro k hk
  have hk1 : (fderiv ℝ (γ i) s k).1 = 0 :=
    hi1 ((show fderiv ℝ σ₁ (γ i s).1 (fderiv ℝ (γ i) s k).1 = 0 from hk).trans (map_zero _).symm)
  -- the pair stays a crossing to first order, so the second parameter does not move either
  have hz : HasFDerivAt (fun s => σ₁ (γ i s).1 - σ₂ (γ i s).2) (0 : K →L[ℝ] E) s :=
    (hasFDerivAt_const (0 : E) s).congr_of_eventuallyEq h0
  have hcomp := HasFDerivAt.comp s (g := fun p : V × V => σ₁ p.1 - σ₂ p.2)
    ((hd (γ i s) h1 h2).1.differentiableAt one_ne_zero).hasFDerivAt hγd
  have h3 : fderiv ℝ (fun p : V × V => σ₁ p.1 - σ₂ p.2) (γ i s) (fderiv ℝ (γ i) s k) = 0 :=
    congrArg (fun L : K →L[ℝ] E => L k) (hcomp.unique hz)
  have h4 : fderiv ℝ σ₁ (γ i s).1 (fderiv ℝ (γ i) s k).1 -
      fderiv ℝ σ₂ (γ i s).2 (fderiv ℝ (γ i) s k).2 = 0 := by
    rw [← (hd (γ i s) h1 h2).2]
    exact h3
  rw [hk1, map_zero, zero_sub, neg_eq_zero] at h4
  have hk2 : (fderiv ℝ (γ i) s k).2 = 0 := hi2 (h4.trans (map_zero _).symm)
  exact hγi ((Prod.ext hk1 hk2 : fderiv ℝ (γ i) s k = 0).trans (map_zero _).symm)

omit [FiniteDimensional ℝ E] in
/-- **Folds are finitely many smooth arcs.** On a compact set `Z` where a face's contact folds,
`g` and `h` both zero (`h` the rate of `g` in time, or any other equation of the fold), let
their two gradients be independent. Then finitely many arcs, regular in the parameters and the
instant, hold all of `Z`, and each is carried to space by `Φ` smoothly. -/
theorem exists_finite_fold_arcs {Φ : V × ℝ → E} {g h : V × ℝ → ℝ} {Z : Set (V × ℝ)}
    (hZ : IsCompact Z) (hΦ : ∀ p ∈ Z, ContDiffAt ℝ 1 Φ p) (hg : ∀ p ∈ Z, ContDiffAt ℝ 1 g p)
    (hh : ∀ p ∈ Z, ContDiffAt ℝ 1 h p) (h0 : ∀ p ∈ Z, g p = 0 ∧ h p = 0)
    (hind : ∀ p ∈ Z, ∀ a b : ℝ, a • fderiv ℝ g p + b • fderiv ℝ h p = 0 → a = 0 ∧ b = 0)
    (hdimK : Module.finrank ℝ K + 1 = Module.finrank ℝ V) :
    ∃ (n : ℕ) (γ : Fin n → K → V × ℝ) (r : Fin n → ℝ), (∀ i, 0 < r i) ∧
      Z ⊆ ⋃ i, γ i '' Metric.closedBall (0 : K) (r i) ∧
      ∀ i, ∀ s ∈ Metric.closedBall (0 : K) (r i), (g (γ i s) = 0 ∧ h (γ i s) = 0) ∧
        ContDiffAt ℝ 1 (γ i) s ∧ Function.Injective (fderiv ℝ (γ i) s) ∧
          ContDiffAt ℝ 1 (Φ ∘ γ i) s := by
  obtain ⟨n, γ, r, hr, hcov, hγ⟩ := exists_finite_patches_of_zeros (V := K)
    (g := fun p => (g p, h p)) hZ (fun p hp => (hg p hp).prodMk (hh p hp))
    (fun p hp => Prod.ext (h0 p hp).1 (h0 p hp).2)
    (fun p hp => by
      have hd : HasFDerivAt (fun p => (g p, h p)) ((fderiv ℝ g p).prod (fderiv ℝ h p)) p :=
        ((hg p hp).differentiableAt one_ne_zero).hasFDerivAt.prodMk
          ((hh p hp).differentiableAt one_ne_zero).hasFDerivAt
      rw [hd.fderiv]
      -- if the pair were not onto, some combination of the two gradients would vanish
      have hex : ∀ a b : ℝ, (a, b) ≠ (0, 0) → ∃ v, a * fderiv ℝ g p v + b * fderiv ℝ h p v ≠ 0 := by
        intro a b hab
        by_contra hno
        push Not at hno
        exact hab (Prod.ext_iff.2 (hind p hp a b (ContinuousLinearMap.ext fun v => by
          simpa using hno v)))
      obtain ⟨v, hv⟩ := hex 1 0 (by simp)
      obtain ⟨w, hw⟩ := hex (-(fderiv ℝ h p v)) (fderiv ℝ g p v) (by
        intro he
        have h1 : fderiv ℝ g p v = 0 := (Prod.ext_iff.1 he).2
        exact hv (by rw [h1]; simp))
      have hdet : fderiv ℝ g p v * fderiv ℝ h p w - fderiv ℝ h p v * fderiv ℝ g p w ≠ 0 := by
        intro he
        apply hw
        linarith
      rintro ⟨y, z⟩
      set a := fderiv ℝ g p v
      set b := fderiv ℝ h p v
      set c := fderiv ℝ g p w
      set d := fderiv ℝ h p w
      refine ⟨((y * d - z * c) / (a * d - b * c)) • v + ((a * z - b * y) / (a * d - b * c)) • w, ?_⟩
      have e1 : ((y * d - z * c) / (a * d - b * c)) * a + ((a * z - b * y) / (a * d - b * c)) * c = y := by
        rw [div_mul_eq_mul_div, div_mul_eq_mul_div, ← add_div, div_eq_iff hdet]
        ring
      have e2 : ((y * d - z * c) / (a * d - b * c)) * b + ((a * z - b * y) / (a * d - b * c)) * d = z := by
        rw [div_mul_eq_mul_div, div_mul_eq_mul_div, ← add_div, div_eq_iff hdet]
        ring
      refine Prod.ext ?_ ?_
      · show fderiv ℝ g p _ = y
        rw [map_add, map_smul, map_smul]
        exact e1
      · show fderiv ℝ h p _ = z
        rw [map_add, map_smul, map_smul]
        exact e2)
    (by simp only [Module.finrank_prod, Module.finrank_self]; omega)
    (O := fun p => ContDiffAt ℝ 1 Φ p) (fun p hp => (hΦ p hp).eventually (by simp))
  refine ⟨n, γ, r, hr, hcov, fun i s hs => ?_⟩
  obtain ⟨hz, hO, hγs, hγi⟩ := hγ i s hs
  have hz' := hz.self_of_nhds
  exact ⟨⟨congrArg Prod.fst hz', congrArg Prod.snd hz'⟩, hγs, hγi, hO.comp s hγs⟩

/-- **The trim curves are finitely many smooth arcs.** Take finitely many smooth compact patches
and a closed part `T` of space in which every patch is regular and any two parameters with one
point are a crossing at an angle. Within `T` the least cut set lies on the patches' borders and
on finitely many arcs, each a smooth regular map on a closed ball of one parameter fewer than
the patches have. So there the edges of every boundary representation that the trim gives are
parts of borders and of these arcs. -/
theorem cutsOf_subset_arcs {ι : Type*} [Finite ι] {σ : ι → V → E} {D : ι → Set V} {T : Set E}
    (hD : ∀ j, IsCompact (D j)) (hσ : ∀ j, ∀ u ∈ D j, ContDiffAt ℝ 1 (σ j) u) (hT : IsClosed T)
    (hreg : ∀ j, ∀ u ∈ D j, σ j u ∈ T → Function.Injective (fderiv ℝ (σ j) u))
    (hang : ∀ j k, ∀ u ∈ D j, ∀ w ∈ D k, (j ≠ k ∨ u ≠ w) → σ j u = σ k w → σ j u ∈ T →
      AtAngle (σ j) (σ k) u w)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E)
    (hdimK : Module.finrank ℝ K + 1 = Module.finrank ℝ V) :
    ∃ (n : ℕ) (c : Fin n → K → E) (r : Fin n → ℝ), (∀ i, 0 < r i) ∧
      (∀ i, ∀ s ∈ Metric.closedBall (0 : K) (r i),
        ContDiffAt ℝ 1 (c i) s ∧ Function.Injective (fderiv ℝ (c i) s)) ∧
      cutsOf σ D ∩ T ⊆ (⋃ j, σ j '' (D j \ interior (D j))) ∪
        ⋃ i, c i '' Metric.closedBall (0 : K) (r i) := by
  have hc : ∀ j, ContinuousOn (σ j) (D j) := fun j u hu =>
    (hσ j u hu).continuousAt.continuousWithinAt
  let Z : ι → ι → Set (V × V) := fun j k =>
    {p | p ∈ D j ×ˢ D k ∧ (j ≠ k ∨ p.1 ≠ p.2) ∧ σ j p.1 = σ k p.2 ∧ σ j p.1 ∈ T}
  have hZc : ∀ j k, IsCompact (Z j k) := by
    intro j k
    have hbase : IsClosed {p : V × V | p ∈ D j ×ˢ D k ∧ (σ j p.1, σ k p.2) ∈
        {q : E × E | q.1 = q.2 ∧ q.1 ∈ T}} :=
      (((hc j).comp continuousOn_fst fun (p : V × V) (hp : p ∈ D j ×ˢ D k) => hp.1).prodMk
        ((hc k).comp continuousOn_snd fun (p : V × V) (hp : p ∈ D j ×ˢ D k) => hp.2)
        ).preimage_isClosed_of_isClosed ((hD j).prod (hD k)).isClosed
          ((isClosed_eq continuous_fst continuous_snd).inter (hT.preimage continuous_fst))
    refine ((hD j).prod (hD k)).of_isClosed_subset ?_ fun p hp => hp.1
    by_cases hjk : j = k
    swap
    · convert hbase using 1
      ext p
      exact ⟨fun h => ⟨h.1, h.2.2⟩, fun h => ⟨h.1, Or.inl hjk, h.2⟩⟩
    · subst hjk
      rw [← isOpen_compl_iff, isOpen_iff_mem_nhds]
      intro p hp
      by_cases hb : p ∈ D j ×ˢ D j ∧ σ j p.1 = σ j p.2 ∧ σ j p.1 ∈ T
      swap
      · exact mem_of_superset (hbase.isOpen_compl.mem_nhds hb) fun q hq hqZ =>
          hq ⟨hqZ.1, hqZ.2.2⟩
      -- on the diagonal the patch is one to one near the point
      have hdiag : p.1 = p.2 := by
        by_contra hne
        exact hp ⟨hb.1, Or.inr hne, hb.2⟩
      obtain ⟨N, hN, hinj⟩ := exists_injOn_nhds
        ((hσ j p.1 hb.1.1).hasStrictFDerivAt_fderiv one_ne_zero) (hreg j p.1 hb.1.1 hb.2.2)
      have hN2 : N ×ˢ N ∈ 𝓝 p := prod_mem_nhds hN (by rw [← hdiag]; exact hN)
      refine mem_of_superset hN2 fun q hq hqZ => ?_
      exact (hqZ.2.1.resolve_left fun h => h rfl) (hinj hq.1 hq.2 hqZ.2.2.1)
  choose n γ r hr hcov hγ using fun q : ι × ι => exists_finite_crossing_arcs (K := K)
    (σ₁ := σ q.1) (σ₂ := σ q.2) (hZc q.1 q.2)
    (fun p hp => ⟨hσ q.1 p.1 hp.1.1, hreg q.1 p.1 hp.1.1 hp.2.2.2⟩)
    (fun p hp => hσ q.2 p.2 hp.1.2) (fun p hp => hp.2.2.1)
    (fun p hp => hang q.1 q.2 p.1 hp.1.1 p.2 hp.1.2 hp.2.1 hp.2.2.1 hp.2.2.2) hdim hdimK
  obtain ⟨m, ⟨e⟩⟩ := Finite.exists_equiv_fin (Σ q : ι × ι, Fin (n q))
  refine ⟨m, fun i s => σ (e.symm i).1.1 (γ (e.symm i).1 (e.symm i).2 s).1,
    fun i => r (e.symm i).1 (e.symm i).2, fun i => hr _ _,
    fun i s hs => (hγ (e.symm i).1 (e.symm i).2 s hs).2.2, ?_⟩
  rintro x ⟨⟨j, u, hu, rfl, h⟩ | ⟨j, k, u, hu, w, hw, hne, rfl, he⟩, hxT⟩
  · rcases h with h | h
    · exact Or.inl (mem_iUnion.2 ⟨j, u, ⟨hu, h⟩, rfl⟩)
    · exact absurd (hreg j u hu hxT) h
  · have hZm : (u, w) ∈ Z j k := ⟨⟨hu, hw⟩, hne, he.symm, hxT⟩
    obtain ⟨i, s, hs, hsu⟩ := mem_iUnion.1 (hcov (j, k) hZm)
    obtain ⟨i', hi'⟩ := e.symm.surjective ⟨(j, k), i⟩
    refine Or.inr (mem_iUnion.2 ⟨i', ?_⟩)
    show σ j u ∈ (fun s => σ (e.symm i').1.1 (γ (e.symm i').1 (e.symm i').2 s).1) ''
      Metric.closedBall 0 (r (e.symm i').1 (e.symm i').2)
    rw [hi']
    exact ⟨s, hs, by show σ j (γ (j, k) i s).1 = σ j u; rw [hsu]⟩

end Arcs

end BRep
