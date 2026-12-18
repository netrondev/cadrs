/-
The envelope of a moving face as patches. The envelope's points come from a critical set
inside (the face's parameters) × (time), which has as many dimensions as space. Where the
equation of that set has a gradient that is not zero the set is, near each point, a regular
patch of one parameter fewer; its image is a regular patch of the envelope unless the contact
folds there. Finitely many such patches hold the whole envelope.
-/
import BRep.Assemble

namespace BRep

open Set Topology Filter

section Patch

variable {V W E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [FiniteDimensional ℝ V]
  [NormedAddCommGroup W] [NormedSpace ℝ W] [FiniteDimensional ℝ W]
  [NormedAddCommGroup E] [NormedSpace ℝ E] [FiniteDimensional ℝ E]

omit [FiniteDimensional ℝ E] in
/-- A regular map stays regular near a point: one to one derivatives are an open condition. -/
theorem eventually_regular {f : V → E} {u : V} (hf : ContDiffAt ℝ 1 f u)
    (hinj : Function.Injective (fderiv ℝ f u)) :
    ∀ᶠ w in 𝓝 u, HasStrictFDerivAt f (fderiv ℝ f w) w ∧ Function.Injective (fderiv ℝ f w) := by
  have h1 : ∀ᶠ w in 𝓝 u, ContDiffAt ℝ 1 f w := hf.eventually (by simp)
  have h2 : ContinuousAt (fderiv ℝ f) u := hf.continuousAt_fderiv one_ne_zero
  have h3 : ∀ᶠ w in 𝓝 u, Function.Injective (fderiv ℝ f w) :=
    h2.eventually (ContinuousLinearMap.isOpen_injective.mem_nhds hinj)
  filter_upwards [h1, h3] with w hw hi
  exact ⟨hw.hasStrictFDerivAt_fderiv one_ne_zero, hi⟩

/-- **The zero set of regular equations is a patch.** Let `g`, with values in a space `Y`, be
smooth near `p`, zero at `p`, with a derivative there that is onto. Then there is a map `γ`
of as many parameters fewer as `Y` has dimensions, smooth at `0` with `γ 0 = p`, that runs
through zeros of `g` and near `p` through all of them; its derivative at `0` is one to one,
with values where the derivative of `g` vanishes. -/
theorem exists_patch_of_zeros {Y : Type*} [NormedAddCommGroup Y] [NormedSpace ℝ Y]
    [FiniteDimensional ℝ Y] {g : W → Y} {p : W} (hg : ContDiffAt ℝ 1 g p) (hgp : g p = 0)
    (hg' : Function.Surjective (fderiv ℝ g p))
    (hdim : Module.finrank ℝ V + Module.finrank ℝ Y = Module.finrank ℝ W) :
    ∃ γ : V → W, γ 0 = p ∧ ContDiffAt ℝ 1 γ 0 ∧ Function.Injective (fderiv ℝ γ 0) ∧
      (∀ v, fderiv ℝ g p (fderiv ℝ γ 0 v) = 0) ∧ (∀ᶠ v in 𝓝 0, g (γ v) = 0) ∧
      ∀ N ∈ 𝓝 (0 : V), ∀ᶠ w in 𝓝 p, g w = 0 → w ∈ γ '' N := by
  -- a chart of the kernel by `V`, and a projection of the space onto it
  have hker : Module.finrank ℝ V = Module.finrank ℝ (LinearMap.ker (fderiv ℝ g p : W →ₗ[ℝ] Y)) := by
    have h1 := LinearMap.finrank_range_add_finrank_ker (fderiv ℝ g p : W →ₗ[ℝ] Y)
    have h2 : LinearMap.range (fderiv ℝ g p : W →ₗ[ℝ] Y) = ⊤ := LinearMap.range_eq_top.2 hg'
    rw [h2, finrank_top] at h1
    omega
  let e : V ≃ₗ[ℝ] LinearMap.ker (fderiv ℝ g p : W →ₗ[ℝ] Y) := LinearEquiv.ofFinrankEq _ _ hker
  obtain ⟨P, hP⟩ := LinearMap.exists_leftInverse_of_injective
    (LinearMap.ker (fderiv ℝ g p : W →ₗ[ℝ] Y)).subtype (Submodule.ker_subtype _)
  let π : W →L[ℝ] V := LinearMap.toContinuousLinearMap (e.symm.toLinearMap ∘ₗ P)
  have hπ : ∀ w, fderiv ℝ g p w = 0 → π w = 0 → w = 0 := by
    intro w hw h0
    have h1 : e.symm (P w) = 0 := h0
    have h2 := (LinearEquiv.map_eq_zero_iff e.symm).1 h1
    have h3 : P w = ⟨w, hw⟩ := congrArg
      (fun L : LinearMap.ker (fderiv ℝ g p : W →ₗ[ℝ] Y) →ₗ[ℝ] _ => L ⟨w, hw⟩) hP
    rw [h2] at h3
    exact (congrArg Subtype.val h3).symm
  -- the map that reads a point as its place along the zero set and its value of `g`
  let F : W → V × Y := fun w => (π (w - p), g w)
  have hF : ContDiffAt ℝ 1 F p :=
    (π.contDiff.contDiffAt.comp p (contDiffAt_id.sub contDiffAt_const)).prodMk hg
  have hFd : HasFDerivAt F (π.prod (fderiv ℝ g p)) p := by
    have h1 : HasFDerivAt (fun w => π (w - p)) π p := by
      have h2 := HasFDerivAt.comp (g := π) (g' := π) p π.hasFDerivAt
        ((hasFDerivAt_id p).sub_const p)
      rwa [ContinuousLinearMap.comp_id] at h2
    exact h1.prodMk (hg.differentiableAt one_ne_zero).hasFDerivAt
  have hinj : Function.Injective (π.prod (fderiv ℝ g p)) := by
    rw [injective_iff_map_eq_zero]
    intro w hw
    have h1 : (π w, fderiv ℝ g p w) = ((0 : V), (0 : Y)) := hw
    exact hπ w (Prod.ext_iff.1 h1).2 (Prod.ext_iff.1 h1).1
  have hdim' : Module.finrank ℝ W = Module.finrank ℝ (V × Y) := by
    rw [Module.finrank_prod, hdim]
  let L : W ≃L[ℝ] V × Y := ((π.prod (fderiv ℝ g p) : W →ₗ[ℝ] V × Y).linearEquivOfInjective
    hinj hdim').toContinuousLinearEquiv
  have hL : (L : W →L[ℝ] V × Y) = π.prod (fderiv ℝ g p) :=
    ContinuousLinearMap.ext fun w => rfl
  have hFL : HasFDerivAt F (L : W →L[ℝ] V × Y) p := by rw [hL]; exact hFd
  have hFs : HasStrictFDerivAt F (L : W →L[ℝ] V × Y) p := hF.hasStrictFDerivAt hFL one_ne_zero
  have hFp : F p = (0, 0) := by simp [F, hgp]
  let G : V × Y → W := hFs.localInverse F L p
  have hG0 : G (0, 0) = p := by rw [← hFp]; exact hFs.localInverse_apply_image
  have hGc : ContDiffAt ℝ 1 G (0, 0) := by
    rw [← hFp]
    exact hF.to_localInverse hFL one_ne_zero
  have hGd : HasStrictFDerivAt G (L.symm : V × Y →L[ℝ] W) (0, 0) := by
    rw [← hFp]
    exact hFs.to_localInverse
  have hFG : ∀ᶠ q in 𝓝 ((0 : V), (0 : Y)), F (G q) = q := by
    rw [← hFp]
    exact hFs.eventually_right_inverse
  have hGF : ∀ᶠ w in 𝓝 p, G (F w) = w := hFs.eventually_left_inverse
  have hin : Tendsto (fun v : V => (v, (0 : Y))) (𝓝 0) (𝓝 (0, 0)) :=
    (continuous_id.prodMk continuous_const).tendsto 0
  have hγd : HasFDerivAt (fun v : V => G (v, 0))
      ((L.symm : V × Y →L[ℝ] W).comp (ContinuousLinearMap.inl ℝ V Y)) 0 :=
    hGd.hasFDerivAt.comp (0 : V) (ContinuousLinearMap.inl ℝ V Y).hasFDerivAt
  refine ⟨fun v => G (v, 0), hG0, ?_, ?_, ?_, ?_, ?_⟩
  · exact ContDiffAt.comp (0 : V) hGc (contDiff_id.prodMk contDiff_const).contDiffAt
  · rw [hγd.fderiv]
    intro a b hab
    have h1 : L.symm (a, 0) = L.symm (b, 0) := hab
    exact (Prod.ext_iff.1 (L.symm.injective h1)).1
  · intro v
    rw [hγd.fderiv]
    have h1 : L (L.symm (v, 0)) = (v, 0) := L.apply_symm_apply _
    have h2 : (L : W →L[ℝ] V × Y) (L.symm (v, 0)) = (v, 0) := h1
    rw [hL] at h2
    exact (Prod.ext_iff.1 h2).2
  · filter_upwards [hin.eventually hFG] with v hv
    exact (Prod.ext_iff.1 hv).2
  · intro N hN
    have hFc : ContinuousAt F p := hF.continuousAt
    have h1 : ∀ᶠ w in 𝓝 p, (F w).1 ∈ N := by
      have h2 : Tendsto (fun w => (F w).1) (𝓝 p) (𝓝 0) := by
        have := (continuous_fst.tendsto (F p)).comp hFc
        rwa [hFp] at this
      exact h2 hN
    filter_upwards [h1, hGF] with w hw hwG h0
    refine ⟨(F w).1, hw, ?_⟩
    have h2 : ((F w).1, (0 : Y)) = F w := Prod.ext rfl h0.symm
    show G ((F w).1, 0) = w
    rw [h2, hwG]

/-- **The zero set of a regular equation is a patch**: one equation, with a gradient that is
not zero. -/
theorem exists_patch_of_zero {g : W → ℝ} {p : W} (hg : ContDiffAt ℝ 1 g p) (hgp : g p = 0)
    (hg' : fderiv ℝ g p ≠ 0) (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ W) :
    ∃ γ : V → W, γ 0 = p ∧ ContDiffAt ℝ 1 γ 0 ∧ Function.Injective (fderiv ℝ γ 0) ∧
      (∀ v, fderiv ℝ g p (fderiv ℝ γ 0 v) = 0) ∧ (∀ᶠ v in 𝓝 0, g (γ v) = 0) ∧
      ∀ N ∈ 𝓝 (0 : V), ∀ᶠ w in 𝓝 p, g w = 0 → w ∈ γ '' N := by
  refine exists_patch_of_zeros hg hgp ?_ (by rw [Module.finrank_self, hdim])
  obtain ⟨v, hv⟩ : ∃ v, fderiv ℝ g p v ≠ 0 := by
    by_contra hno
    push Not at hno
    exact hg' (ContinuousLinearMap.ext fun v => by simpa using hno v)
  exact fun c => ⟨(c / fderiv ℝ g p v) • v, by rw [map_smul, smul_eq_mul, div_mul_cancel₀ _ hv]⟩

/-- **Finitely many patches hold the zeros of regular equations.** On a compact set of zeros at
each of which the derivative of `g` is onto, finitely many smooth regular patches over closed
balls, all of them zeros of `g`, hold the whole set. -/
theorem exists_finite_patches_of_zeros {Y : Type*} [NormedAddCommGroup Y] [NormedSpace ℝ Y]
    [FiniteDimensional ℝ Y] {g : W → Y} {Z : Set W} (hZ : IsCompact Z)
    (hg : ∀ p ∈ Z, ContDiffAt ℝ 1 g p) (hg0 : ∀ p ∈ Z, g p = 0)
    (hg' : ∀ p ∈ Z, Function.Surjective (fderiv ℝ g p))
    (hdim : Module.finrank ℝ V + Module.finrank ℝ Y = Module.finrank ℝ W) {O : W → Prop}
    (hO : ∀ p ∈ Z, ∀ᶠ w in 𝓝 p, O w) :
    ∃ (n : ℕ) (γ : Fin n → V → W) (r : Fin n → ℝ), (∀ i, 0 < r i) ∧
      Z ⊆ ⋃ i, γ i '' Metric.closedBall (0 : V) (r i) ∧
      ∀ i, ∀ v ∈ Metric.closedBall (0 : V) (r i), (∀ᶠ w in 𝓝 v, g (γ i w) = 0) ∧ O (γ i v) ∧
        ContDiffAt ℝ 1 (γ i) v ∧ Function.Injective (fderiv ℝ (γ i) v) := by
  have key : ∀ p ∈ Z, ∃ (γ : V → W) (r : ℝ), 0 < r ∧
      (∀ᶠ w in 𝓝 p, g w = 0 → w ∈ γ '' Metric.closedBall (0 : V) r) ∧
      ∀ v ∈ Metric.closedBall (0 : V) r, (∀ᶠ w in 𝓝 v, g (γ w) = 0) ∧ O (γ v) ∧
        ContDiffAt ℝ 1 γ v ∧ Function.Injective (fderiv ℝ γ v) := by
    intro p hp
    obtain ⟨γ, hγ0, hγ, hγi, -, hγz, hγN⟩ :=
      exists_patch_of_zeros (V := V) (hg p hp) (hg0 p hp) (hg' p hp) hdim
    have hγt : Tendsto γ (𝓝 0) (𝓝 p) := by
      have h := hγ.continuousAt.tendsto
      rwa [hγ0] at h
    obtain ⟨r, hr, hball⟩ := Metric.nhds_basis_closedBall.mem_iff.1
      (hγz.eventually_nhds.and ((hγt.eventually (hO p hp)).and
        ((hγ.eventually (by simp)).and ((eventually_regular hγ hγi).mono fun u hu => hu.2))))
    exact ⟨γ, r, hr, hγN _ (Metric.closedBall_mem_nhds (0 : V) hr), fun v hv => hball hv⟩
  choose! γ r hr hN hγ using key
  obtain ⟨t, htZ, hcov⟩ := hZ.elim_nhds_subcover
    (fun p => {w | g w = 0 → w ∈ γ p '' Metric.closedBall (0 : V) (r p)}) hN
  let e := t.equivFin.symm
  refine ⟨t.card, fun i => γ (e i), fun i => r (e i), fun i => hr _ (htZ _ (e i).2), ?_,
    fun i v hv => hγ _ (htZ _ (e i).2) v hv⟩
  intro w hw
  obtain ⟨p, hp, hwp⟩ := mem_iUnion₂.1 (hcov hw)
  obtain ⟨v, hv, hvw⟩ := hwp (hg0 w hw)
  refine mem_iUnion.2 ⟨e.symm ⟨p, hp⟩, v, ?_, ?_⟩
  · show v ∈ Metric.closedBall (0 : V) (r (e (e.symm ⟨p, hp⟩)))
    rw [e.apply_symm_apply]
    exact hv
  · show γ (e (e.symm ⟨p, hp⟩)) v = w
    rw [e.apply_symm_apply, hvw]

/-- The contact does not fold at `w`: no direction but zero lies both along the contact
`g = 0` and in the kernel of the derivative of `Φ`. -/
def Unbent (Φ : W → E) (g : W → ℝ) (w : W) : Prop :=
  ∀ k, fderiv ℝ Φ w k = 0 → fderiv ℝ g w k = 0 → k = 0

omit [FiniteDimensional ℝ E] in
/-- **A patch of the envelope.** `Φ` carries (a face's parameters, an instant) to space, and
`g` is zero on the contact. Near a contact `p` where `g` has a gradient that is not zero, the
contacts are a patch `γ` of one parameter fewer than space, over a closed ball; so the
envelope there is the patch `Φ ∘ γ`. It is smooth over the ball, it holds the image of every
contact near `p`, and it is regular at every point where the contact does not fold. -/
theorem exists_envelope_patch {Φ : W → E} {g : W → ℝ} {p : W} (hΦ : ContDiffAt ℝ 1 Φ p)
    (hg : ContDiffAt ℝ 1 g p) (hgp : g p = 0) (hg' : fderiv ℝ g p ≠ 0)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ W) :
    ∃ (γ : V → W) (r : ℝ), 0 < r ∧ γ 0 = p ∧
      (∀ u ∈ Metric.closedBall (0 : V) r, g (γ u) = 0 ∧ ContDiffAt ℝ 1 (Φ ∘ γ) u) ∧
      (∀ᶠ w in 𝓝 p, g w = 0 → w ∈ γ '' Metric.closedBall (0 : V) r) ∧
      ∀ u ∈ Metric.closedBall (0 : V) r, Unbent Φ g (γ u) →
        HasStrictFDerivAt (Φ ∘ γ) (fderiv ℝ (Φ ∘ γ) u) u ∧
          Function.Injective (fderiv ℝ (Φ ∘ γ) u) := by
  obtain ⟨γ, hγ0, hγ, hγi, -, hγz, hγN⟩ := exists_patch_of_zero (V := V) hg hgp hg' hdim
  have hγt : Tendsto γ (𝓝 0) (𝓝 p) := by
    have h := hγ.continuousAt.tendsto
    rwa [hγ0] at h
  have hev : ∀ᶠ u in 𝓝 (0 : V), (ContDiffAt ℝ 1 γ u ∧ Function.Injective (fderiv ℝ γ u)) ∧
      ContDiffAt ℝ 1 Φ (γ u) ∧ ContDiffAt ℝ 1 g (γ u) ∧ ∀ᶠ v in 𝓝 u, g (γ v) = 0 :=
    ((hγ.eventually (by simp)).and ((eventually_regular hγ hγi).mono fun u hu => hu.2)).and
      ((hγt.eventually (hΦ.eventually (by simp))).and
        ((hγt.eventually (hg.eventually (by simp))).and hγz.eventually_nhds))
  obtain ⟨r, hr, hball⟩ := Metric.nhds_basis_closedBall.mem_iff.1 hev
  refine ⟨γ, r, hr, hγ0, ?_, hγN _ (Metric.closedBall_mem_nhds (0 : V) hr), ?_⟩
  · intro u hu
    obtain ⟨⟨h1, -⟩, h2, -, h3⟩ := hball hu
    exact ⟨h3.self_of_nhds, h2.comp u h1⟩
  · intro u hu hf
    obtain ⟨⟨h1, hi⟩, h2, h4, h3⟩ := hball hu
    refine ⟨(h2.comp u h1).hasStrictFDerivAt_fderiv one_ne_zero, ?_⟩
    rw [fderiv_comp u (h2.differentiableAt one_ne_zero) (h1.differentiableAt one_ne_zero),
      injective_iff_map_eq_zero]
    intro v hv
    have h5 : fderiv ℝ (g ∘ γ) u = 0 := by
      have h6 : g ∘ γ =ᶠ[𝓝 u] fun _ => (0 : ℝ) := h3
      rw [h6.fderiv_eq]
      simp
    rw [fderiv_comp u (h4.differentiableAt one_ne_zero)
      (h1.differentiableAt one_ne_zero)] at h5
    have h7 : fderiv ℝ g (γ u) (fderiv ℝ γ u v) = 0 :=
      congrArg (fun L : V →L[ℝ] ℝ => L v) h5
    have h8 : fderiv ℝ γ u v = 0 := hf _ hv h7
    exact hi (h8.trans (map_zero _).symm)

omit [FiniteDimensional ℝ E] in
/-- **Finitely many patches hold an envelope.** Let `Z` be a compact set of contacts, zeros of
a smooth `g` whose gradient is nowhere zero on them. Then finitely many patches, each over a
closed ball of one parameter fewer than space and smooth there, hold the image of all of `Z`,
and each is regular at every point where the contact does not fold. -/
theorem exists_finite_envelope_patches {Φ : W → E} {g : W → ℝ} {Z : Set W} (hZ : IsCompact Z)
    (hΦ : ∀ p ∈ Z, ContDiffAt ℝ 1 Φ p) (hg : ∀ p ∈ Z, ContDiffAt ℝ 1 g p)
    (hg0 : ∀ p ∈ Z, g p = 0) (hg' : ∀ p ∈ Z, fderiv ℝ g p ≠ 0)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ W) :
    ∃ (n : ℕ) (γ : Fin n → V → W) (r : Fin n → ℝ), (∀ i, 0 < r i) ∧
      Φ '' Z ⊆ ⋃ i, (Φ ∘ γ i) '' Metric.closedBall (0 : V) (r i) ∧
      ∀ i, ∀ u ∈ Metric.closedBall (0 : V) (r i),
        g (γ i u) = 0 ∧ ContDiffAt ℝ 1 (Φ ∘ γ i) u ∧ (Unbent Φ g (γ i u) →
          HasStrictFDerivAt (Φ ∘ γ i) (fderiv ℝ (Φ ∘ γ i) u) u ∧
            Function.Injective (fderiv ℝ (Φ ∘ γ i) u)) := by
  choose! γ r hr hγ0 hd hN hreg using fun p (hp : p ∈ Z) =>
    exists_envelope_patch (V := V) (hΦ p hp) (hg p hp) (hg0 p hp) (hg' p hp) hdim
  obtain ⟨t, htZ, hcov⟩ := hZ.elim_nhds_subcover
    (fun p => {w | g w = 0 → w ∈ γ p '' Metric.closedBall (0 : V) (r p)}) hN
  let e := t.equivFin.symm
  refine ⟨t.card, fun i => γ (e i), fun i => r (e i), fun i => hr _ (htZ _ (e i).2), ?_,
    fun i u hu => ⟨(hd _ (htZ _ (e i).2) u hu).1, (hd _ (htZ _ (e i).2) u hu).2,
      hreg _ (htZ _ (e i).2) u hu⟩⟩
  rintro _ ⟨w, hw, rfl⟩
  obtain ⟨p, hp, hwp⟩ := mem_iUnion₂.1 (hcov hw)
  obtain ⟨v, hv, hvw⟩ := hwp (hg0 w hw)
  refine mem_iUnion.2 ⟨e.symm ⟨p, hp⟩, v, ?_, ?_⟩
  · show v ∈ Metric.closedBall (0 : V) (r (e (e.symm ⟨p, hp⟩)))
    rw [e.apply_symm_apply]
    exact hv
  · show Φ (γ (e (e.symm ⟨p, hp⟩)) v) = Φ w
    rw [e.apply_symm_apply, hvw]

omit [FiniteDimensional ℝ V] [FiniteDimensional ℝ E] in
/-- **The envelope's equation.** In any coordinates `e` that carry space back to the
parameters, the points where a smooth map has no invertible derivative are zeros of the
determinant of its derivative: a `g` for the last three theorems, smooth if `Φ` is. -/
theorem criticalSet_subset_det {Φ : W → E} {M : Set W} (hΦ : ∀ p ∈ M, ContDiffAt ℝ 1 Φ p)
    (e : E ≃L[ℝ] W) :
    criticalSet Φ M ⊆ {p | p ∈ M ∧ ((e : E →L[ℝ] W).comp (fderiv ℝ Φ p)).det = 0} := by
  rintro p ⟨hp, hno⟩
  refine ⟨hp, ?_⟩
  by_contra hdet
  apply hno
  let N := ContinuousLinearMap.toContinuousLinearEquivOfDetNeZero _ hdet
  refine ⟨N.trans e.symm, ?_⟩
  have heq : ((N.trans e.symm : W ≃L[ℝ] E) : W →L[ℝ] E) = fderiv ℝ Φ p := by
    ext w
    show e.symm (e (fderiv ℝ Φ p w)) = _
    rw [e.symm_apply_apply]
  rw [heq]
  exact (hΦ p hp).hasStrictFDerivAt_fderiv one_ne_zero

end Patch

end BRep
