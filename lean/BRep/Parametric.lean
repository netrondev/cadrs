/-
A solid given as the image of a map: its boundary comes from the boundary of what is mapped
and from where the map's derivative is not invertible. For a face or a body swept by a
motion, with the map taking (a point of the body, an instant) to where the point is then,
those are the body at the motion's two ends, the sweep of the body's own boundary, and the
envelope.
-/
import BRep.Extrude

namespace BRep

open Set Topology Filter

variable {U E : Type*} [NormedAddCommGroup U] [NormedSpace ℝ U] [CompleteSpace U]
  [NormedAddCommGroup E] [NormedSpace ℝ E]

/-- The points of `M` where the map has no invertible derivative. -/
def criticalSet (Φ : U → E) (M : Set U) : Set U :=
  {p | p ∈ M ∧ ¬ ∃ Φ' : U ≃L[ℝ] E, HasStrictFDerivAt Φ (Φ' : U →L[ℝ] E) p}

/-- **The boundary of an image.** A boundary point of the image of a compact set is the image
of a boundary point of the set, or of a point where the map's derivative is not
invertible. -/
theorem frontier_image_subset {Φ : U → E} {M : Set U} (hM : IsCompact M)
    (hΦ : ContinuousOn Φ M) :
    frontier (Φ '' M) ⊆ Φ '' frontier M ∪ Φ '' criticalSet Φ M := by
  intro y hy
  have hcl : IsClosed (Φ '' M) := (hM.image_of_continuousOn hΦ).isClosed
  have hmem : y ∈ Φ '' M := by
    have h := frontier_subset_closure hy
    rwa [hcl.closure_eq] at h
  have hy' : y ∈ closure (Φ '' M) \ interior (Φ '' M) := hy
  obtain ⟨p, hp, rfl⟩ := hmem
  by_cases hfr : p ∈ frontier M
  · exact Or.inl ⟨p, hfr, rfl⟩
  · right
    refine ⟨p, ⟨hp, ?_⟩, rfl⟩
    rintro ⟨Φ', hΦ'⟩
    have hpint : p ∈ interior M := by
      by_contra h
      exact hfr ⟨subset_closure hp, h⟩
    have himg : Φ '' M ∈ 𝓝 (Φ p) := by
      rw [← hΦ'.map_nhds_eq_of_equiv]
      exact image_mem_map (mem_interior_iff_mem_nhds.1 hpint)
    exact hy'.2 (mem_interior_iff_mem_nhds.2 himg)

/-- **The boundary of a swept face or body.** `Φ (u, t)` is where the point `u` of the body
is at the instant `t`. A boundary point of what the body sweeps over the instants `[0, 1]`
is a point of the body at the start, of the body at the end, of the sweep of the body's own
boundary, or of the envelope, where the map's derivative is not invertible. -/
theorem frontier_parametric_sweep {Φ : U × ℝ → E} {K : Set U} (hK : IsCompact K)
    (hΦ : ContinuousOn Φ (K ×ˢ Icc (0 : ℝ) 1)) :
    frontier (Φ '' (K ×ˢ Icc (0 : ℝ) 1)) ⊆
      Φ '' (K ×ˢ ({0} : Set ℝ)) ∪ Φ '' (K ×ˢ ({1} : Set ℝ)) ∪
        Φ '' (frontier K ×ˢ Icc (0 : ℝ) 1) ∪ Φ '' criticalSet Φ (K ×ˢ Icc (0 : ℝ) 1) := by
  intro y hy
  rcases frontier_image_subset (hK.prod isCompact_Icc) hΦ hy with ⟨p, hp, rfl⟩ | h
  · rw [frontier_prism hK.isClosed zero_lt_one] at hp
    rcases hp with ⟨hk, h01⟩ | hside
    · rcases h01 with h0 | h1
      · exact Or.inl (Or.inl (Or.inl ⟨p, ⟨hk, h0⟩, rfl⟩))
      · exact Or.inl (Or.inl (Or.inr ⟨p, ⟨hk, h1⟩, rfl⟩))
    · exact Or.inl (Or.inr ⟨p, hside, rfl⟩)
  · exact Or.inr h

/-- **The candidate sheets of a swept B-rep.** The solid's boundary is covered by faces
`σ i '' D i`; the motion carries the solid's point `y` to `M t y` at the instant `t`, and
`ψ t` is the way back. A boundary point of the sweep is, for some face: a point of the face
at the start, a point of the face at the end, a point swept by the face's own boundary (its
edges), or a point of the face's envelope, where the map `(u, t) ↦ M t (σ i u)` has no
invertible derivative. -/
theorem frontier_sweep_faces {ι : Type*} {B : Set E} {ψ M : ℝ → E → E} {σ : ι → U → E}
    {D : ι → Set U} (hB : IsClosed B) (hψ : Continuous fun p : E × ℝ => ψ p.2 p.1)
    (hMψ : ∀ t x, M t (ψ t x) = x) (hψM : ∀ t y, ψ t (M t y) = y)
    (hfaces : frontier B ⊆ ⋃ i, σ i '' D i) (hsub : ∀ i, σ i '' D i ⊆ B)
    (hD : ∀ i, IsCompact (D i))
    (hΦ : ∀ i, ContinuousOn (fun p : U × ℝ => M p.2 (σ i p.1)) (D i ×ˢ Icc (0 : ℝ) 1)) :
    frontier (sweep B ψ) ⊆ ⋃ i,
      ((fun p : U × ℝ => M p.2 (σ i p.1)) '' (D i ×ˢ ({0} : Set ℝ)) ∪
        (fun p : U × ℝ => M p.2 (σ i p.1)) '' (D i ×ˢ ({1} : Set ℝ)) ∪
        (fun p : U × ℝ => M p.2 (σ i p.1)) '' (frontier (D i) ×ˢ Icc (0 : ℝ) 1) ∪
        (fun p : U × ℝ => M p.2 (σ i p.1)) ''
          criticalSet (fun p : U × ℝ => M p.2 (σ i p.1)) (D i ×ˢ Icc (0 : ℝ) 1)) := by
  intro x hx
  obtain ⟨t, ht, hfr⟩ := frontier_sweep_subset hB hψ hx
  obtain ⟨i, u, hu, hσ⟩ := mem_iUnion.1 (hfaces hfr)
  have hS : (fun p : U × ℝ => M p.2 (σ i p.1)) '' (D i ×ˢ Icc (0 : ℝ) 1) ⊆ sweep B ψ := by
    rintro _ ⟨⟨u', t'⟩, ⟨hu', ht'⟩, rfl⟩
    refine ⟨t', ht', ?_⟩
    show ψ t' (M t' (σ i u')) ∈ B
    rw [hψM]
    exact hsub i ⟨u', hu', rfl⟩
  have hxS : x ∈ (fun p : U × ℝ => M p.2 (σ i p.1)) '' (D i ×ˢ Icc (0 : ℝ) 1) := by
    refine ⟨(u, t), ⟨hu, ht⟩, ?_⟩
    show M t (σ i u) = x
    rw [hσ, hMψ]
  have hx' : x ∈ closure (sweep B ψ) \ interior (sweep B ψ) := hx
  have hxfr : x ∈ closure ((fun p : U × ℝ => M p.2 (σ i p.1)) '' (D i ×ˢ Icc (0 : ℝ) 1)) \
      interior ((fun p : U × ℝ => M p.2 (σ i p.1)) '' (D i ×ˢ Icc (0 : ℝ) 1)) :=
    ⟨subset_closure hxS, fun hint => hx'.2 (interior_mono hS hint)⟩
  exact mem_iUnion.2 ⟨i, frontier_parametric_sweep (hD i) (hΦ i) hxfr⟩

/-- **A contact inside the motion is on an edge or on the envelope.** Let a point `x` of the
sweep's boundary be met, at an instant `t` strictly within the motion, by the point `u` of
the face `i`. Then `u` is on the face's border, or `(u, t)` is on the face's envelope. Where
every boundary point is met at such an instant, as for a motion that closes on itself, the
solid's places at the start and the end are no candidates. -/
theorem border_or_critical_of_mem_frontier {ι : Type*} {B : Set E} {ψ M : ℝ → E → E}
    {σ : ι → U → E} {D : ι → Set U} (hψM : ∀ t y, ψ t (M t y) = y)
    (hsub : ∀ i, σ i '' D i ⊆ B) {i : ι} {u : U} {t : ℝ} (hu : u ∈ D i)
    (ht : t ∈ Ioo (0 : ℝ) 1) (hx : M t (σ i u) ∈ frontier (sweep B ψ)) :
    u ∈ frontier (D i) ∨
      (u, t) ∈ criticalSet (fun p : U × ℝ => M p.2 (σ i p.1)) (D i ×ˢ Icc (0 : ℝ) 1) := by
  by_cases hfr : u ∈ frontier (D i)
  · exact Or.inl hfr
  · refine Or.inr ⟨⟨hu, Ioo_subset_Icc_self ht⟩, ?_⟩
    rintro ⟨Φ', hΦ'⟩
    have hint : u ∈ interior (D i) := by
      by_contra h
      exact hfr ⟨subset_closure hu, h⟩
    have hnhds : D i ×ˢ Icc (0 : ℝ) 1 ∈ 𝓝 (u, t) :=
      prod_mem_nhds (mem_interior_iff_mem_nhds.1 hint) (Icc_mem_nhds ht.1 ht.2)
    have himg : (fun p : U × ℝ => M p.2 (σ i p.1)) '' (D i ×ˢ Icc (0 : ℝ) 1) ∈
        𝓝 (M t (σ i u)) := by
      have h := hΦ'.map_nhds_eq_of_equiv
      show _ ∈ 𝓝 ((fun p : U × ℝ => M p.2 (σ i p.1)) (u, t))
      rw [← h]
      exact image_mem_map hnhds
    have hS : (fun p : U × ℝ => M p.2 (σ i p.1)) '' (D i ×ˢ Icc (0 : ℝ) 1) ⊆ sweep B ψ := by
      rintro _ ⟨⟨u', t'⟩, ⟨hu', ht'⟩, rfl⟩
      refine ⟨t', ht', ?_⟩
      show ψ t' (M t' (σ i u')) ∈ B
      rw [hψM]
      exact hsub i ⟨u', hu', rfl⟩
    exact (show M t (σ i u) ∈ closure (sweep B ψ) \ interior (sweep B ψ) from hx).2
      (mem_interior_iff_mem_nhds.2 (mem_of_superset himg hS))

omit [CompleteSpace U] in
/-- A map with an injective derivative between spaces of one dimension is not critical. -/
theorem notMem_criticalSet_of_injective [FiniteDimensional ℝ U] [FiniteDimensional ℝ E]
    {Φ : U → E} {M : Set U} {p : U} {L : U →L[ℝ] E} (hL : HasStrictFDerivAt Φ L p)
    (hinj : Function.Injective L) (hdim : Module.finrank ℝ U = Module.finrank ℝ E) :
    p ∉ criticalSet Φ M := by
  rintro ⟨-, hno⟩
  apply hno
  refine ⟨((L : U →ₗ[ℝ] E).linearEquivOfInjective hinj hdim).toContinuousLinearEquiv, ?_⟩
  have heq : ((((L : U →ₗ[ℝ] E).linearEquivOfInjective hinj hdim).toContinuousLinearEquiv :
      U ≃L[ℝ] E) : U →L[ℝ] E) = L := by
    ext x
    simp
  rw [heq]
  exact hL

omit [CompleteSpace U] in
/-- **Off the envelope.** At a point of a face and an instant, let `A` be the derivative of
the moved face in its own parameters and `v` the point's velocity. If the face is regular
there (`A` is injective) and the velocity does not lie along the face (`v` is not a value of
`A`), the point is not on the face's envelope. So the envelope is where the velocity lies
along the face: the lead is zero. -/
theorem notMem_criticalSet_of_transversal [FiniteDimensional ℝ U] [FiniteDimensional ℝ E]
    {Φ : U × ℝ → E} {M : Set (U × ℝ)} {p : U × ℝ} {A : U →L[ℝ] E} {v : E}
    (hΦ : HasStrictFDerivAt Φ (A.coprod (ContinuousLinearMap.toSpanSingleton ℝ v)) p)
    (hA : Function.Injective A) (hv : ∀ u, A u ≠ v)
    (hdim : Module.finrank ℝ U + 1 = Module.finrank ℝ E) : p ∉ criticalSet Φ M := by
  have hinj : Function.Injective (A.coprod (ContinuousLinearMap.toSpanSingleton ℝ v)) := by
    rw [injective_iff_map_eq_zero]
    rintro ⟨u, s⟩ h
    have h' : A u + s • v = 0 := by simpa using h
    have hs : s = 0 := by
      by_contra hs
      apply hv (-(s⁻¹ • u))
      have h2 : s • v = -A u := eq_neg_of_add_eq_zero_right h'
      rw [map_neg, map_smul, ← smul_neg, ← h2, smul_smul, inv_mul_cancel₀ hs, one_smul]
    rw [hs, zero_smul, add_zero] at h'
    have hu : u = 0 := hA (by rw [h', map_zero])
    rw [hs, hu]
    rfl
  exact notMem_criticalSet_of_injective hΦ hinj
    (by rw [Module.finrank_prod, Module.finrank_self]; exact hdim)

end BRep
