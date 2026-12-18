/-
The cuts of any finite family of patches, with nothing left to choose, and why they are thin.

Where two surfaces cross at an angle the crossing takes no area from either: moved along a
direction that leads off the second surface, the crossing on the first never meets itself, so
infinitely many disjoint copies of it fit in a bounded region. From this, the least cut set of
a family of patches takes no area from any of them as soon as the borders, the singular points
and the tangential crossings do not.
-/
import BRep.Assemble

namespace BRep

open Set Topology Filter MeasureTheory

/-! ### Separation from a derivative -/

section Separate

variable {X Y : Type*} [NormedAddCommGroup X] [NormedSpace ℝ X] [NormedAddCommGroup Y]
  [NormedSpace ℝ Y]

/-- Near a point where `F` has the strict derivative `L`, two points whose difference lies in a
set on which `L` is bounded below have different images. -/
theorem exists_nhds_separated {F : X → Y} {L : X →L[ℝ] Y} {p : X} (hF : HasStrictFDerivAt F L p)
    {K : Set X} {c : ℝ} (hc : 0 < c) (hK : ∀ v ∈ K, c * ‖v‖ ≤ ‖L v‖) :
    ∃ N ∈ 𝓝 p, ∀ a ∈ N, ∀ b ∈ N, a - b ∈ K → F a = F b → a = b := by
  have h := hF.isLittleO.def (half_pos hc)
  rw [nhds_prod_eq] at h
  obtain ⟨N, hN, h⟩ := (𝓝 p).basis_sets.prod_self.mem_iff.1 h
  refine ⟨N, hN, fun a ha b hb hab he => ?_⟩
  have h1 : ‖F a - F b - L (a - b)‖ ≤ c / 2 * ‖a - b‖ := h (show (a, b) ∈ N ×ˢ N from ⟨ha, hb⟩)
  simp only [he, sub_self, zero_sub, norm_neg] at h1
  have h2 := hK _ hab
  have h3 : ‖a - b‖ ≤ 0 := by nlinarith [norm_nonneg (a - b)]
  exact sub_eq_zero.1 (norm_le_zero_iff.1 h3)

/-- A map with a one to one derivative is one to one near the point. -/
theorem exists_injOn_nhds [FiniteDimensional ℝ X] {F : X → Y} {L : X →L[ℝ] Y} {p : X}
    (hF : HasStrictFDerivAt F L p) (hL : Function.Injective L) : ∃ N ∈ 𝓝 p, InjOn F N := by
  obtain ⟨k, hk, hanti⟩ := (LinearMap.injective_iff_antilipschitz (L : X →ₗ[ℝ] Y)).1 hL
  have hk' : (0 : ℝ) < k := hk
  obtain ⟨N, hN, h⟩ := exists_nhds_separated hF (K := univ) (inv_pos.2 hk') fun v _ => by
    have h1 := hanti.le_mul_dist v 0
    rw [map_zero, dist_zero_right, dist_zero_right] at h1
    rw [inv_mul_le_iff₀ hk']
    exact h1
  exact ⟨N, hN, fun a ha b hb he => h a ha b hb (mem_univ _) he⟩

end Separate

/-! ### A crossing at an angle takes no area -/

section Crossing

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E]

/-- Two patches cross at an angle where the first, at the parameter `u`, has a direction that
is not in the tangent plane of the second at the parameter `w`. -/
def AtAngle (σ₁ σ₂ : V → E) (u w : V) : Prop :=
  ∃ A₁ A₂ : V →L[ℝ] E, HasStrictFDerivAt σ₁ A₁ u ∧ HasStrictFDerivAt σ₂ A₂ w ∧
    Function.Injective A₂ ∧ ∃ n, ∀ d, A₂ d ≠ A₁ n

variable [FiniteDimensional ℝ V]

/-- Near a crossing at an angle there is a direction along the first patch in which no crossing
follows another. -/
theorem AtAngle.exists_direction {σ₁ σ₂ : V → E} {u w : V} (h : AtAngle σ₁ σ₂ u w) :
    ∃ n : V, n ≠ 0 ∧ ∃ N ∈ 𝓝 (u, w), ∀ a ∈ N, ∀ b ∈ N, σ₁ a.1 = σ₂ a.2 → σ₁ b.1 = σ₂ b.2 →
      ∀ s : ℝ, a.1 - b.1 = s • n → a = b := by
  obtain ⟨A₁, A₂, h1, h2, hinj, n, hn⟩ := h
  have hn0 : n ≠ 0 := fun h0 => hn 0 (by rw [h0, map_zero, map_zero])
  refine ⟨n, hn0, ?_⟩
  have hF : HasStrictFDerivAt (fun p : V × V => σ₁ p.1 - σ₂ p.2)
      (A₁.comp (ContinuousLinearMap.fst ℝ V V) - A₂.comp (ContinuousLinearMap.snd ℝ V V))
      (u, w) :=
    (HasStrictFDerivAt.comp (u, w) (g := σ₁) h1 hasStrictFDerivAt_fst).sub
      (HasStrictFDerivAt.comp (u, w) (g := σ₂) h2 hasStrictFDerivAt_snd)
  let T : ℝ × V →ₗ[ℝ] E :=
    (LinearMap.toSpanSingleton ℝ E (A₁ n)).coprod (-(A₂ : V →ₗ[ℝ] E))
  have hT : ∀ p : ℝ × V, T p = p.1 • A₁ n - A₂ p.2 := fun p => by simp [T, sub_eq_add_neg]
  have hTi : Function.Injective T := by
    rw [injective_iff_map_eq_zero]
    rintro ⟨s, d⟩ h0
    rw [hT] at h0
    have h0' : s • A₁ n = A₂ d := sub_eq_zero.1 h0
    have hs : s = 0 := by
      by_contra hs
      refine hn (s⁻¹ • d) ?_
      rw [map_smul, ← h0', smul_smul, inv_mul_cancel₀ hs, one_smul]
    rw [hs, zero_smul] at h0'
    have hd : d = 0 := hinj (h0'.symm.trans (map_zero _).symm)
    rw [hs, hd]
    rfl
  obtain ⟨k, hk, hanti⟩ := (LinearMap.injective_iff_antilipschitz T).1 hTi
  have hk' : (0 : ℝ) < k := hk
  have hnn := norm_nonneg n
  have hc : (0 : ℝ) < ((‖n‖ + 1) * k)⁻¹ := by positivity
  obtain ⟨N, hN, hsep⟩ := exists_nhds_separated hF (K := {v | ∃ s : ℝ, v.1 = s • n}) hc (by
    rintro ⟨v, d⟩ ⟨s, hs⟩
    have hs' : v = s • n := hs
    rw [inv_mul_le_iff₀ (by positivity)]
    have h3 := hanti.le_mul_dist (s, d) 0
    rw [map_zero, dist_zero_right, dist_zero_right, hT] at h3
    have h4 : (A₁.comp (ContinuousLinearMap.fst ℝ V V) -
        A₂.comp (ContinuousLinearMap.snd ℝ V V)) (v, d) = s • A₁ n - A₂ d := by
      simp [hs']
    rw [h4]
    have h5 : |s| ≤ ‖(s, d)‖ := norm_fst_le (s, d)
    have h6 : ‖d‖ ≤ ‖(s, d)‖ := norm_snd_le (s, d)
    have h7 : ‖(v, d)‖ ≤ (‖n‖ + 1) * ‖(s, d)‖ := by
      rw [Prod.norm_def, hs', norm_smul, Real.norm_eq_abs]
      refine max_le ?_ ?_ <;> nlinarith [norm_nonneg (s, d), abs_nonneg s]
    calc ‖(v, d)‖ ≤ (‖n‖ + 1) * ‖(s, d)‖ := h7
      _ ≤ (‖n‖ + 1) * (k * ‖s • A₁ n - A₂ d‖) := mul_le_mul_of_nonneg_left h3 (by positivity)
      _ = _ := by ring)
  refine ⟨N, hN, fun a ha b hb hea heb s hs => hsep a ha b hb ⟨s, hs⟩ ?_⟩
  show σ₁ a.1 - σ₂ a.2 = σ₁ b.1 - σ₂ b.2
  rw [hea, heb, sub_self, sub_self]

variable [MeasurableSpace V] [BorelSpace V] (μ : Measure V) [μ.IsAddHaarMeasure]

/-- **A crossing at an angle takes no area.** Of the parameters of one compact patch, those at
which it crosses a second at an angle have measure zero. With the two patches the same it says
this of the points a patch passes twice. -/
theorem measure_crossing_eq_zero {σ₁ σ₂ : V → E} {D₁ D₂ : Set V} (h₁ : IsCompact D₁)
    (h₂ : IsCompact D₂) (hσ₁ : ContinuousOn σ₁ D₁) (hσ₂ : ContinuousOn σ₂ D₂) :
    μ {u | u ∈ D₁ ∧ ∃ w ∈ D₂, σ₁ u = σ₂ w ∧ AtAngle σ₁ σ₂ u w} = 0 := by
  let Z : Set (V × V) := {p | (p.1 ∈ D₁ ∧ p.2 ∈ D₂) ∧ σ₁ p.1 = σ₂ p.2 ∧ AtAngle σ₁ σ₂ p.1 p.2}
  -- near each crossing the first patch loses a null set
  have key : ∀ p ∈ Z, ∃ N ∈ 𝓝 p, μ (Prod.fst '' (N ∩ Z)) = 0 := by
    rintro ⟨u, w⟩ ⟨-, -, hang⟩
    obtain ⟨n, hn, N, hN, hsep⟩ := hang.exists_direction
    obtain ⟨r, hr, hball⟩ := Metric.nhds_basis_closedBall.mem_iff.1 hN
    let P : Set (V × V) :=
      {p | p ∈ (D₁ ×ˢ D₂) ∩ Metric.closedBall (u, w) r ∧ σ₁ p.1 - σ₂ p.2 = 0}
    have hbase : IsCompact ((D₁ ×ˢ D₂) ∩ Metric.closedBall (u, w) r) :=
      (h₁.prod h₂).inter_right Metric.isClosed_closedBall
    have hcont : ContinuousOn (fun p : V × V => σ₁ p.1 - σ₂ p.2)
        ((D₁ ×ˢ D₂) ∩ Metric.closedBall (u, w) r) :=
      (hσ₁.comp continuousOn_fst
        fun (p : V × V) (hp : p ∈ (D₁ ×ˢ D₂) ∩ Metric.closedBall (u, w) r) => hp.1.1).sub
        (hσ₂.comp continuousOn_snd
          fun (p : V × V) (hp : p ∈ (D₁ ×ˢ D₂) ∩ Metric.closedBall (u, w) r) => hp.1.2)
    have hP : IsCompact P :=
      hbase.of_isClosed_subset (hcont.preimage_isClosed_of_isClosed hbase.isClosed
        isClosed_singleton) fun _ hp => hp.1
    have hnull : μ (Prod.fst '' P) = 0 := by
      refine Measure.addHaar_eq_zero_of_disjoint_translates μ
        (fun k : ℕ => (1 / ((k : ℝ) + 1)) • n) ?_ ?_ (hP.image continuous_fst).measurableSet
      · refine (Metric.isBounded_closedBall (x := (0 : V)) (r := ‖n‖)).subset ?_
        rintro _ ⟨k, rfl⟩
        rw [mem_closedBall_zero_iff, norm_smul, Real.norm_eq_abs, abs_of_pos (by positivity)]
        have h1 : 1 / ((k : ℝ) + 1) ≤ 1 := by
          rw [div_le_one (by positivity)]
          linarith [(Nat.cast_nonneg k : (0 : ℝ) ≤ k)]
        nlinarith [norm_nonneg n]
      · intro k l hkl
        show Disjoint _ _
        rw [Set.disjoint_left]
        rintro x hx hy
        obtain ⟨_, rfl, _, ⟨a, ha, rfl⟩, hax⟩ := hx
        obtain ⟨_, rfl, _, ⟨b, hb, rfl⟩, hbx⟩ := hy
        have hax' : (1 / ((k : ℝ) + 1)) • n + a.1 = x := hax
        have hbx' : (1 / ((l : ℝ) + 1)) • n + b.1 = x := hbx
        have hd : a.1 - b.1 = (1 / ((l : ℝ) + 1) - 1 / ((k : ℝ) + 1)) • n := by
          rw [sub_smul, sub_eq_sub_iff_add_eq_add, add_comm a.1, hax', hbx']
        have hab := hsep a (hball ha.1.2) b (hball hb.1.2) (sub_eq_zero.1 ha.2)
          (sub_eq_zero.1 hb.2) _ hd
        rw [hab, sub_self] at hd
        have h0 := (smul_eq_zero.1 hd.symm).resolve_right hn
        have h1 : (1 : ℝ) / ((l : ℝ) + 1) = 1 / ((k : ℝ) + 1) := sub_eq_zero.1 h0
        rw [one_div, one_div, inv_inj] at h1
        exact hkl (by exact_mod_cast (add_right_cancel h1).symm)
    refine ⟨Metric.closedBall (u, w) r, Metric.closedBall_mem_nhds _ hr,
      measure_mono_null (image_mono ?_) hnull⟩
    rintro p ⟨hp, hpZ⟩
    exact ⟨⟨hpZ.1, hp⟩, sub_eq_zero.2 hpZ.2.1⟩
  choose! N hN h0 using key
  obtain ⟨t, htZ, htc, hcov⟩ := TopologicalSpace.countable_cover_nhdsWithin
    (f := N) (s := Z) fun p hp => mem_nhdsWithin_of_mem_nhds (hN p hp)
  refine measure_mono_null (t := ⋃ p ∈ t, Prod.fst '' (N p ∩ Z)) ?_
    ((measure_biUnion_null_iff htc).2 fun p hp => h0 p (htZ hp))
  rintro u ⟨hu, w, hw, he, hang⟩
  have hZ : (u, w) ∈ Z := ⟨⟨hu, hw⟩, he, hang⟩
  obtain ⟨p, hp, hmem⟩ := mem_iUnion₂.1 (hcov hZ)
  exact mem_iUnion₂.2 ⟨p, hp, (u, w), ⟨hmem, hZ⟩, rfl⟩

end Crossing

/-! ### The least cut set -/

section Least

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E] {ι : Type*}

/-- **The cut set of a family of patches**: the borders, the points on two patches, the points
a patch passes twice, and the points where a patch's derivative is not one to one. -/
def cutsOf (σ : ι → V → E) (D : ι → Set V) : Set E :=
  {x | (∃ j, ∃ u ∈ D j, σ j u = x ∧
      (u ∉ interior (D j) ∨ ¬ Function.Injective (fderiv ℝ (σ j) u))) ∨
    ∃ j k, ∃ u ∈ D j, ∃ w ∈ D k, (j ≠ k ∨ u ≠ w) ∧ σ j u = x ∧ σ k w = x}

variable {σ : ι → V → E} {D : ι → Set V}

/-- **Any family of smooth compact patches is an arrangement**, with that cut set. -/
theorem arrangement_cutsOf (hD : ∀ j, IsCompact (D j))
    (hσ : ∀ j, ∀ u ∈ D j, ContDiffAt ℝ 1 (σ j) u) :
    Arrangement σ D (fun j u => fderiv ℝ (σ j) u) (cutsOf σ D) where
  compact := hD
  continuousOn j := fun u hu => (hσ j u hu).continuousAt.continuousWithinAt
  border j := by
    rintro _ ⟨u, ⟨hu, hno⟩, rfl⟩
    exact Or.inl ⟨j, u, hu, rfl, Or.inl hno⟩
  cross j k hjk := by
    rintro x ⟨⟨u, hu, hux⟩, ⟨w, hw, hwx⟩⟩
    exact Or.inr ⟨j, k, u, hu, w, hw, Or.inl hjk, hux, hwx⟩
  twice j u hu w hw hne he := Or.inr ⟨j, j, u, hu, w, hw, Or.inr hne, rfl, he.symm⟩
  regular j u hu hC := by
    refine ⟨(hσ j u hu).hasStrictFDerivAt_fderiv one_ne_zero, ?_⟩
    by_contra hno
    exact hC (Or.inl ⟨j, u, hu, rfl, Or.inr hno⟩)

/-- **It is the least**: the cut set of every arrangement of the patches holds it. -/
theorem cutsOf_subset {A : ι → V → V →L[ℝ] E} {C : Set E} (hA : Arrangement σ D A C) :
    cutsOf σ D ⊆ C := by
  rintro x (⟨j, u, hu, rfl, h⟩ | ⟨j, k, u, hu, w, hw, h, rfl, he⟩)
  · rcases h with h | h
    · exact hA.border j ⟨u, ⟨hu, h⟩, rfl⟩
    · by_contra hC
      obtain ⟨h1, h2⟩ := hA.regular j u hu hC
      exact h (by rw [h1.hasFDerivAt.fderiv]; exact h2)
  · by_cases hjk : j = k
    · subst hjk
      exact hA.twice j u hu w hw (h.resolve_left fun h => h rfl) he.symm
    · exact hA.cross j k hjk ⟨⟨u, hu, rfl⟩, w, hw, he⟩

/-- **It is closed**, so the parameters it leaves of each patch are an open set. -/
theorem isClosed_cutsOf [Finite ι] [FiniteDimensional ℝ V] (hD : ∀ j, IsCompact (D j))
    (hσ : ∀ j, ∀ u ∈ D j, ContDiffAt ℝ 1 (σ j) u) : IsClosed (cutsOf σ D) := by
  have hc : ∀ j, ContinuousOn (σ j) (D j) := fun j u hu =>
    (hσ j u hu).continuousAt.continuousWithinAt
  have hsub : cutsOf σ D ⊆ ⋃ j, σ j '' D j := by
    rintro x (⟨j, u, hu, rfl, -⟩ | ⟨j, -, u, hu, -, -, -, rfl, -⟩) <;>
      exact mem_iUnion.2 ⟨j, u, hu, rfl⟩
  rw [← isOpen_compl_iff, isOpen_iff_mem_nhds]
  intro x hx
  by_cases hxM : x ∈ ⋃ j, σ j '' D j
  swap
  · have hcl : IsClosed (⋃ j, σ j '' D j) :=
      isClosed_iUnion_of_finite fun j => ((hD j).image_of_continuousOn (hc j)).isClosed
    exact mem_of_superset (hcl.isOpen_compl.mem_nhds hxM) (compl_subset_compl.2 hsub)
  obtain ⟨j, u, hu, rfl⟩ := mem_iUnion.1 hxM
  have hint : u ∈ interior (D j) := by
    by_contra hno
    exact hx (Or.inl ⟨j, u, hu, rfl, Or.inl hno⟩)
  have hinj : Function.Injective (fderiv ℝ (σ j) u) := by
    by_contra hno
    exact hx (Or.inl ⟨j, u, hu, rfl, Or.inr hno⟩)
  have hsd := (hσ j u hu).hasStrictFDerivAt_fderiv one_ne_zero
  obtain ⟨N₁, hN₁, hinjN⟩ := exists_injOn_nhds hsd hinj
  have hregN : ∀ᶠ w in 𝓝 u, Function.Injective (fderiv ℝ (σ j) w) :=
    ((hσ j u hu).continuousAt_fderiv one_ne_zero).eventually
      (ContinuousLinearMap.isOpen_injective.mem_nhds hinj)
  obtain ⟨N, hNsub, hNo, huN⟩ := mem_nhds_iff.1
    (inter_mem (inter_mem hN₁ hregN) (isOpen_interior.mem_nhds hint))
  -- everything but the part of patch `j` near `u` is a closed set that misses the point
  have hK : IsClosed (σ j '' (D j \ N) ∪ ⋃ k ∈ {k | k ≠ j}, σ k '' D k) := by
    refine IsClosed.union ?_ ((Set.toFinite _).isClosed_biUnion fun k _ =>
      ((hD k).image_of_continuousOn (hc k)).isClosed)
    exact (((hD j).diff hNo).image_of_continuousOn ((hc j).mono sdiff_subset)).isClosed
  have hoff : σ j u ∉ σ j '' (D j \ N) ∪ ⋃ k ∈ {k | k ≠ j}, σ k '' D k := by
    rintro (⟨w, ⟨hw, hwN⟩, he⟩ | h)
    · exact hx (Or.inr ⟨j, j, u, hu, w, hw, Or.inr fun h => hwN (h ▸ huN), rfl, he⟩)
    · obtain ⟨k, hk, w, hw, he⟩ := mem_iUnion₂.1 h
      exact hx (Or.inr ⟨j, k, u, hu, w, hw, Or.inl (Ne.symm hk), rfl, he⟩)
  refine mem_of_superset (hK.isOpen_compl.mem_nhds hoff) fun y hy => ?_
  have hplace : ∀ k, ∀ w ∈ D k, σ k w = y → k = j ∧ w ∈ N := by
    intro k w hw he
    have hk : k = j := by
      by_contra hk
      exact hy (Or.inr (mem_iUnion₂.2 ⟨k, hk, w, hw, he⟩))
    subst hk
    refine ⟨rfl, ?_⟩
    by_contra hwN
    exact hy (Or.inl ⟨w, ⟨hw, hwN⟩, he⟩)
  rintro (⟨k, w, hw, he, h⟩ | ⟨k, l, w, hw, v, hv, h, he, he'⟩)
  · obtain ⟨rfl, hwN⟩ := hplace k w hw he
    rcases h with h | h
    · exact h (hNsub hwN).2
    · exact h (hNsub hwN).1.2
  · obtain ⟨rfl, hwN⟩ := hplace k w hw he
    obtain ⟨rfl, hvN⟩ := hplace l v hv he'
    exact h.elim (fun h => h rfl) fun h =>
      h (hinjN (hNsub hwN).1.1 (hNsub hvN).1.1 (he.trans he'.symm))

/-- The parameters at which patch `j` touches patch `k`, or itself at another parameter, and
does not cross it at an angle. -/
def tangentialOf (σ : ι → V → E) (D : ι → Set V) (j k : ι) : Set V :=
  {u | u ∈ D j ∧ ∃ w ∈ D k, (j ≠ k ∨ u ≠ w) ∧ σ j u = σ k w ∧ ¬ AtAngle (σ j) (σ k) u w}

variable [Countable ι] [FiniteDimensional ℝ V] [MeasurableSpace V] [BorelSpace V] (μ : Measure V)
  [μ.IsAddHaarMeasure]

/-- **The cuts take no area.** If the patches' borders, their singular points, and the places
where they touch without crossing at an angle have measure zero, so does all that the cut set
takes from each patch: the crossings at an angle need no hypothesis. -/
theorem measure_cutsOf_eq_zero (hD : ∀ j, IsCompact (D j))
    (hσ : ∀ j, ∀ u ∈ D j, ContDiffAt ℝ 1 (σ j) u)
    (hborder : ∀ j, μ (D j \ interior (D j)) = 0)
    (hsing : ∀ j, μ {u | u ∈ D j ∧ ¬ Function.Injective (fderiv ℝ (σ j) u)} = 0)
    (htan : ∀ j k, μ (tangentialOf σ D j k) = 0) (j : ι) :
    μ (D j ∩ σ j ⁻¹' cutsOf σ D) = 0 := by
  have hc : ∀ j, ContinuousOn (σ j) (D j) := fun j u hu =>
    (hσ j u hu).continuousAt.continuousWithinAt
  refine measure_mono_null (t := (D j \ interior (D j)) ∪
    {u | u ∈ D j ∧ ¬ Function.Injective (fderiv ℝ (σ j) u)} ∪
    ⋃ k, (tangentialOf σ D j k ∪
      {u | u ∈ D j ∧ ∃ w ∈ D k, σ j u = σ k w ∧ AtAngle (σ j) (σ k) u w})) ?_
    (measure_union_null (measure_union_null (hborder j) (hsing j))
      (measure_iUnion_null fun k => measure_union_null (htan j k)
        (measure_crossing_eq_zero μ (hD j) (hD k) (hc j) (hc k))))
  rintro u ⟨hu, hC⟩
  have hmeet : ∀ k, ∀ w ∈ D k, (j ≠ k ∨ u ≠ w) → σ k w = σ j u →
      u ∈ (D j \ interior (D j)) ∪
        {u | u ∈ D j ∧ ¬ Function.Injective (fderiv ℝ (σ j) u)} ∪
        ⋃ k, (tangentialOf σ D j k ∪
          {u | u ∈ D j ∧ ∃ w ∈ D k, σ j u = σ k w ∧ AtAngle (σ j) (σ k) u w}) := by
    intro k w hw hne he
    refine Or.inr (mem_iUnion.2 ⟨k, ?_⟩)
    by_cases hang : AtAngle (σ j) (σ k) u w
    · exact Or.inr ⟨hu, w, hw, he.symm, hang⟩
    · exact Or.inl ⟨hu, w, hw, hne, he.symm, hang⟩
  rcases hC with ⟨k, w, hw, he, h⟩ | ⟨k, l, w, hw, v, hv, h, he, he'⟩
  · by_cases hne : j ≠ k ∨ u ≠ w
    · exact hmeet k w hw hne he
    · push Not at hne
      obtain ⟨rfl, rfl⟩ := hne
      exact Or.inl (h.imp (fun h => ⟨hu, h⟩) fun h => ⟨hu, h⟩)
  · by_cases hne : j ≠ k ∨ u ≠ w
    · exact hmeet k w hw hne he
    · push Not at hne
      obtain ⟨rfl, rfl⟩ := hne
      exact hmeet l v hv h he'

end Least

end BRep
