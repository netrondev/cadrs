/-
The trim in the terms a kernel has: candidates given by equations, or by patches.

`Sheet.lean` trims any solid whose candidates are cut into pieces that are single sheets. Here
the sheet condition is reduced to what can be checked on a surface: that an equation's
gradient is not zero, or that a patch's derivative is one to one, and that no other candidate
passes through the point. The keep test of a piece is then whether the solid holds two
probes, a small step to either side. `Assemble.lean` states the result as a boundary
representation.
-/
import BRep.Sheet
import BRep.Count

namespace BRep

open Set Topology Filter

section Chart

variable {X : Type*} [TopologicalSpace X] {S M U Up Um : Set X}

/-- **A sheet with one side is never boundary.** If the two sides of a window share a point,
as they do where a candidate surface ends in the open, no point of the candidates in the
window is on the solid's boundary. The parity rule drops such a surface by itself. -/
theorem TwoSided.disjoint_frontier_of_sides_meet (h : TwoSided M U Up Um) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hM : frontier S ⊆ M) {y : X} (hyp : y ∈ Up)
    (hym : y ∈ Um) : Disjoint (M ∩ U) (frontier S) := by
  rw [Set.disjoint_left]
  intro x hx hf
  have hiff := (h.mem_frontier_iff hS hreg hM hx hyp hym).1 hf
  by_cases hy : y ∈ S
  · exact hiff.1 hy hy
  · exact hy (hiff.2 hy)

/-- **A flattening chart gives a window.** Let a chart take a neighbourhood of `x` into
`Y × ℝ`, and let the candidates near `x` be the points the chart sends to height zero,
together with a closed set that does not hold `x`. Then `x` has a window whose two sides
are where the chart's height is above zero and below it. -/
theorem exists_twoSided_of_flattening {Y : Type*} [TopologicalSpace Y]
    [LocallyConnectedSpace Y] (e : OpenPartialHomeomorph X (Y × ℝ)) {K : Set X}
    (hK : IsClosed K) {x : X} (hx : x ∈ e.source) (hx0 : (e x).2 = 0) (hxK : x ∉ K)
    (hM : ∀ᶠ y in 𝓝 x, (y ∈ M ↔ (e y).2 = 0 ∨ y ∈ K)) :
    ∃ U, IsOpen U ∧ x ∈ U ∧
      TwoSided M U (U ∩ {y | 0 < (e y).2}) (U ∩ {y | (e y).2 < 0}) := by
  obtain ⟨O₁, hO₁sub, hO₁o, hxO₁⟩ := mem_nhds_iff.1 hM
  have hOo : IsOpen (O₁ ∩ e.source ∩ Kᶜ) := (hO₁o.inter e.open_source).inter hK.isOpen_compl
  have hxO : x ∈ O₁ ∩ e.source ∩ Kᶜ := ⟨⟨hxO₁, hx⟩, hxK⟩
  have hOsrc : O₁ ∩ e.source ∩ Kᶜ ⊆ e.source := fun y hy => hy.1.2
  have heO : IsOpen (e '' (O₁ ∩ e.source ∩ Kᶜ)) := e.isOpen_image_of_subset_source hOo hOsrc
  have hexO : ((e x).1, (0 : ℝ)) ∈ e '' (O₁ ∩ e.source ∩ Kᶜ) := ⟨x, hxO, Prod.ext rfl hx0⟩
  obtain ⟨u, v, hu, hv, hqu, h0v, huv⟩ := isOpen_prod_iff.1 heO (e x).1 0 hexO
  obtain ⟨ε, hε, hball⟩ := Metric.isOpen_iff.1 hv 0 h0v
  have hIoo : Ioo (-ε) ε ⊆ v := by
    have h := Real.ball_eq_Ioo (0 : ℝ) ε
    rw [zero_sub, zero_add] at h
    rw [← h]
    exact hball
  have hWo : IsOpen (connectedComponentIn u (e x).1) := hu.connectedComponentIn
  have hWpre : IsPreconnected (connectedComponentIn u (e x).1) :=
    isPreconnected_connectedComponentIn
  have hqW : (e x).1 ∈ connectedComponentIn u (e x).1 := mem_connectedComponentIn hqu
  have hWu : connectedComponentIn u (e x).1 ⊆ u := connectedComponentIn_subset u _
  have hbox : connectedComponentIn u (e x).1 ×ˢ Ioo (-ε) ε ⊆ e '' (O₁ ∩ e.source ∩ Kᶜ) :=
    fun p hp => huv ⟨hWu hp.1, hIoo hp.2⟩
  have htar : connectedComponentIn u (e x).1 ×ˢ Ioo (-ε) ε ⊆ e.target :=
    hbox.trans ((image_mono hOsrc).trans e.image_source_eq_target.subset)
  have hsymm : ∀ p ∈ connectedComponentIn u (e x).1 ×ˢ Ioo (-ε) ε,
      e.symm p ∈ O₁ ∩ e.source ∩ Kᶜ ∧ e (e.symm p) = p := by
    intro p hp
    obtain ⟨y, hy, rfl⟩ := hbox hp
    rw [e.left_inv (hOsrc hy)]
    exact ⟨hy, rfl⟩
  have hT := twoSided_of_chart (M := M) (e.symm : Y × ℝ → X) hε hWpre
    (e.continuousOn_symm.mono htar)
    (e.isOpen_image_symm_of_subset_target (hWo.prod isOpen_Ioo) htar)
    (fun p hp => by
      obtain ⟨hpO, hpe⟩ := hsymm p hp
      have h1 : e.symm p ∈ M ↔ (e (e.symm p)).2 = 0 ∨ e.symm p ∈ K := hO₁sub hpO.1.1
      rw [hpe] at h1
      exact h1.trans ⟨fun h => h.resolve_right hpO.2, Or.inl⟩)
  have hUp : e.symm '' (connectedComponentIn u (e x).1 ×ˢ Ioo (0 : ℝ) ε) =
      e.symm '' (connectedComponentIn u (e x).1 ×ˢ Ioo (-ε) ε) ∩ {y | 0 < (e y).2} := by
    ext y
    constructor
    · rintro ⟨p, hp, rfl⟩
      have h1 : (0 : ℝ) < p.2 := hp.2.1
      have h2 : p.2 < ε := hp.2.2
      have hp' : p ∈ connectedComponentIn u (e x).1 ×ˢ Ioo (-ε) ε :=
        ⟨hp.1, by linarith, h2⟩
      refine ⟨⟨p, hp', rfl⟩, ?_⟩
      show 0 < (e (e.symm p)).2
      rw [(hsymm p hp').2]
      exact h1
    · rintro ⟨⟨p, hp, rfl⟩, hpos⟩
      have hpos' : 0 < (e (e.symm p)).2 := hpos
      rw [(hsymm p hp).2] at hpos'
      exact ⟨p, ⟨hp.1, hpos', hp.2.2⟩, rfl⟩
  have hUm : e.symm '' (connectedComponentIn u (e x).1 ×ˢ Ioo (-ε) (0 : ℝ)) =
      e.symm '' (connectedComponentIn u (e x).1 ×ˢ Ioo (-ε) ε) ∩ {y | (e y).2 < 0} := by
    ext y
    constructor
    · rintro ⟨p, hp, rfl⟩
      have h1 : -ε < p.2 := hp.2.1
      have h2 : p.2 < 0 := hp.2.2
      have hp' : p ∈ connectedComponentIn u (e x).1 ×ˢ Ioo (-ε) ε :=
        ⟨hp.1, h1, by linarith⟩
      refine ⟨⟨p, hp', rfl⟩, ?_⟩
      show (e (e.symm p)).2 < 0
      rw [(hsymm p hp').2]
      exact h2
    · rintro ⟨⟨p, hp, rfl⟩, hneg⟩
      have hneg' : (e (e.symm p)).2 < 0 := hneg
      rw [(hsymm p hp).2] at hneg'
      exact ⟨p, ⟨hp.1, hp.2.1, hneg'⟩, rfl⟩
  refine ⟨e.symm '' (connectedComponentIn u (e x).1 ×ˢ Ioo (-ε) ε), ?_, ?_, ?_⟩
  · exact e.isOpen_image_symm_of_subset_target (hWo.prod isOpen_Ioo) htar
  · refine ⟨((e x).1, 0), ⟨hqW, by linarith, hε⟩, ?_⟩
    have h : ((e x).1, (0 : ℝ)) = e x := Prod.ext rfl hx0.symm
    rw [h, e.left_inv hx]
  · rw [← hUp, ← hUm]
    exact hT

/-- **A flattening chart makes a sheet.** -/
theorem isSheetAt_of_flattening {Y : Type*} [TopologicalSpace Y] [LocallyConnectedSpace Y]
    (e : OpenPartialHomeomorph X (Y × ℝ)) {K : Set X} (hK : IsClosed K) {x : X}
    (hx : x ∈ e.source) (hx0 : (e x).2 = 0) (hxK : x ∉ K)
    (hM : ∀ᶠ y in 𝓝 x, (y ∈ M ↔ (e y).2 = 0 ∨ y ∈ K)) : IsSheetAt M x := by
  obtain ⟨U, -, hxU, hT⟩ := exists_twoSided_of_flattening e hK hx hx0 hxK hM
  exact ⟨U, _, _, hxU, hT⟩

/-- **No boundary hides in the cuts.** Let the cut set have no interior, and let each of its
points have small neighbourhoods that the cuts do not disconnect (as a curve does not
disconnect a ball in space, nor a point a disc). Then every boundary point of a solid is a
limit of boundary points off the cuts: the whole boundary is the closure of what the trim
keeps. -/
theorem frontier_subset_closure_sdiff {C : Set X} (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hC : interior C = ∅)
    (hloc : ∀ x ∈ C, ∀ O ∈ 𝓝 x, ∃ N, IsOpen N ∧ x ∈ N ∧ N ⊆ O ∧ IsPreconnected (N \ C)) :
    frontier S ⊆ closure (frontier S \ C) := by
  intro x hx
  rw [mem_closure_iff_nhds]
  intro O hO
  by_cases hxC : x ∈ C
  · obtain ⟨N, hNo, hxN, hNO, hNpre⟩ := hloc x hxC O hO
    by_contra hempty
    have hoff : ∀ y ∈ N \ C, y ∉ frontier S := fun y hy hf =>
      hempty ⟨y, hNO hy.1, hf, hy.2⟩
    have hcov : N \ C ⊆ interior S ∪ Sᶜ := by
      intro y hy
      by_cases hyS : y ∈ S
      · refine Or.inl (by_contra fun hi => ?_)
        have hyf : y ∈ closure S \ interior S := ⟨subset_closure hyS, hi⟩
        exact hoff y hy hyf
      · exact Or.inr hyS
    have hdis : Disjoint (interior S) Sᶜ :=
      Set.disjoint_left.2 fun y hy hyc => hyc (interior_subset hy)
    have hxS : x ∈ S := hS.closure_subset (frontier_subset_closure hx)
    have hxi : x ∉ interior S := (show x ∈ closure S \ interior S from hx).2
    rcases hNpre.subset_or_subset isOpen_interior hS.isOpen_compl hdis hcov with h | h
    · have hsub : N ∩ Sᶜ ⊆ C := fun y hy => by
        by_contra hyC
        exact hy.2 (interior_subset (h ⟨hy.1, hyC⟩))
      have hemp : N ∩ Sᶜ = ∅ := by
        have h1 : N ∩ Sᶜ ⊆ interior C := interior_maximal hsub (hNo.inter hS.isOpen_compl)
        rw [hC] at h1
        exact Set.subset_empty_iff.1 h1
      have hNS : N ⊆ S := fun y hy => by
        by_contra hyS
        have hmem : y ∈ N ∩ Sᶜ := ⟨hy, hyS⟩
        rw [hemp] at hmem
        exact hmem
      exact hxi (interior_maximal hNS hNo hxN)
    · have hsub : N ∩ interior S ⊆ C := fun y hy => by
        by_contra hyC
        exact h ⟨hy.1, hyC⟩ (interior_subset hy.2)
      have hemp : N ∩ interior S = ∅ := by
        have h1 : N ∩ interior S ⊆ interior C :=
          interior_maximal hsub (hNo.inter isOpen_interior)
        rw [hC] at h1
        exact Set.subset_empty_iff.1 h1
      obtain ⟨y, hy⟩ := mem_closure_iff.1 (hreg hxS) N hNo hxN
      have hmem : y ∈ N ∩ interior S := hy
      rw [hemp] at hmem
      exact hmem
  · exact ⟨x, mem_of_mem_nhds hO, hx, hxC⟩

/-- **The whole boundary from the kept pieces.** Where no boundary hides in the cuts, the
solid's boundary is the closure of the pieces the trim keeps. -/
theorem frontier_eq_closure_of_trim {C : Set X} {ι : Type*} {P : ι → Set X} {kept : Set ι}
    (h : frontier S \ C = ⋃ i ∈ kept, P i) (hthin : frontier S ⊆ closure (frontier S \ C)) :
    frontier S = closure (⋃ i ∈ kept, P i) := by
  rw [← h]
  exact Subset.antisymm hthin (closure_minimal Set.sdiff_subset isClosed_frontier)

/-- **The whole boundary, cut by cut.** If each cut point is a limit of kept pieces or is off
the boundary (strictly inside the solid, or outside it), the boundary is the closure of the
kept pieces. A cut that kept pieces come up to is so an edge of the result, and no other cut
is on it. -/
theorem frontier_eq_closure_of_cuts {C : Set X} {ι : Type*} {P : ι → Set X} {kept : Set ι}
    (h : frontier S \ C = ⋃ i ∈ kept, P i)
    (hC : ∀ x ∈ C, x ∈ closure (⋃ i ∈ kept, P i) ∨ x ∉ frontier S) :
    frontier S = closure (⋃ i ∈ kept, P i) := by
  apply Subset.antisymm
  · intro x hx
    by_cases hxC : x ∈ C
    · exact (hC x hxC).resolve_right fun hn => hn hx
    · refine subset_closure ?_
      rw [← h]
      exact ⟨hx, hxC⟩
  · rw [← h]
    exact closure_minimal Set.sdiff_subset isClosed_frontier

/-- **The image of a region under a map that is open inside it is a solid.** Let `Φ` carry
a set `A` of parameters that is the closure of its interior (a face's region and a stretch
of time, for a sweep), and let `Φ` take open sets inside `A` to open sets. Then the image is
the closure of its interior: no sheet or thread hangs off it. -/
theorem regular_image {Y : Type*} [TopologicalSpace Y] {Φ : Y → X} {A : Set Y}
    (hΦ : ContinuousOn Φ A) (hA : A ⊆ closure (interior A))
    (hopen : IsOpen (Φ '' interior A)) : Φ '' A ⊆ closure (interior (Φ '' A)) := by
  rintro _ ⟨a, ha, rfl⟩
  have h1 : Φ a ∈ closure (Φ '' interior A) :=
    ((hΦ a ha).mono interior_subset).mem_closure_image (hA ha)
  exact closure_mono (interior_maximal (image_mono interior_subset) hopen) h1

/-- **Zero on one side.** With time divided into spans, a point of the candidates in a window
is on the sweep's boundary exactly when, of a probe on each side, one is held in no span
and the other in some span. -/
theorem TwoSided.mem_frontier_iff_count {T ι : Type*} [Fintype ι] {g : X → T → ℝ}
    {W : ι → Set T} (hcover : ⋃ i, W i = univ) (h : TwoSided M U Up Um)
    (hS : IsClosed (swept g)) (hreg : swept g ⊆ closure (interior (swept g)))
    (hM : frontier (swept g) ⊆ M) {x yp ym : X} (hx : x ∈ M ∩ U) (hyp : yp ∈ Up)
    (hym : ym ∈ Um) :
    x ∈ frontier (swept g) ↔ (count g W yp = 0 ↔ count g W ym ≠ 0) := by
  rw [h.mem_frontier_iff hS hreg hM hx hyp hym, count_eq_zero_iff hcover, ne_eq,
    count_eq_zero_iff hcover]
  tauto

end Chart

section Normed

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E]

/-- A ball less its centre is connected, in a space of two dimensions or more. -/
theorem isPreconnected_ball_sdiff_center (h : 1 < Module.rank ℝ E) (x : E) (ε : ℝ) :
    IsPreconnected (Metric.ball x ε \ {x}) := by
  have himg : Metric.ball x ε \ {x} =
      (fun p : E × ℝ => x + p.2 • p.1) '' (Metric.sphere (0 : E) 1 ×ˢ Ioo (0 : ℝ) ε) := by
    ext y
    constructor
    · rintro ⟨hy, hyx⟩
      have hne : y - x ≠ 0 := sub_ne_zero.2 hyx
      have hpos : 0 < ‖y - x‖ := norm_pos_iff.2 hne
      refine ⟨(‖y - x‖⁻¹ • (y - x), ‖y - x‖), ⟨?_, hpos, ?_⟩, ?_⟩
      · rw [mem_sphere_zero_iff_norm, norm_smul, norm_inv, norm_norm,
          inv_mul_cancel₀ hpos.ne']
      · rw [← dist_eq_norm]
        exact Metric.mem_ball.1 hy
      · show x + ‖y - x‖ • ‖y - x‖⁻¹ • (y - x) = y
        rw [smul_smul, mul_inv_cancel₀ hpos.ne', one_smul]
        abel
    · rintro ⟨⟨u, ρ⟩, ⟨hu, hρ⟩, rfl⟩
      have hu1 : ‖u‖ = 1 := mem_sphere_zero_iff_norm.1 hu
      have hρ0 : 0 < ρ := hρ.1
      have hρε : ρ < ε := hρ.2
      refine ⟨?_, ?_⟩
      · rw [Metric.mem_ball, dist_eq_norm]
        show ‖x + ρ • u - x‖ < ε
        rw [add_sub_cancel_left, norm_smul, hu1, mul_one, Real.norm_of_nonneg hρ0.le]
        exact hρε
      · intro hx
        have h0 : x + ρ • u = x := hx
        have h1 : ρ • u = 0 := by simpa using h0
        rcases smul_eq_zero.1 h1 with h2 | h2
        · exact hρ0.ne' h2
        · rw [h2, norm_zero] at hu1
          exact zero_ne_one hu1
  rw [himg]
  exact ((isPreconnected_sphere h 0 1).prod isPreconnected_Ioo).image _
    (continuous_const.add (continuous_snd.smul continuous_fst)).continuousOn

/-- **Finitely many cut points hide no boundary**, in a space of two dimensions or more. -/
theorem frontier_subset_closure_sdiff_of_finite (h : 1 < Module.rank ℝ E) {S C : Set E}
    (hS : IsClosed S) (hreg : S ⊆ closure (interior S)) (hC : C.Finite) :
    frontier S ⊆ closure (frontier S \ C) := by
  have hnt : Nontrivial E := rank_pos_iff_nontrivial.1 (zero_lt_one.trans h)
  refine frontier_subset_closure_sdiff hS hreg
    (interior_eq_empty_iff_dense_compl.2 (hC.countable.dense_compl ℝ)) fun x hx O hO => ?_
  have hrest : (C \ {x}).Finite := hC.subset Set.sdiff_subset
  have hO' : O ∩ (C \ {x})ᶜ ∈ 𝓝 x :=
    inter_mem hO (hrest.isClosed.isOpen_compl.mem_nhds fun hx' => hx'.2 rfl)
  obtain ⟨ε, hε, hball⟩ := Metric.mem_nhds_iff.1 hO'
  refine ⟨Metric.ball x ε, Metric.isOpen_ball, Metric.mem_ball_self hε,
    fun y hy => (hball hy).1, ?_⟩
  have heq : Metric.ball x ε \ C = Metric.ball x ε \ {x} := by
    ext y
    constructor
    · rintro ⟨hy, hyC⟩
      refine ⟨hy, fun hyx => hyC ?_⟩
      rw [mem_singleton_iff.1 hyx]
      exact hx
    · rintro ⟨hy, hyx⟩
      exact ⟨hy, fun hyC => (hball hy).2 ⟨hyC, hyx⟩⟩
  rw [heq]
  exact isPreconnected_ball_sdiff_center h x ε

end Normed

/-- **The image of a region under a regular map is a solid.** If `Φ` has an invertible
derivative at every point inside `A`, it is open there, so the image of `A` is the closure
of its interior. For a sweep, `A` is a face's region and a stretch of time, and the
condition is that the face is nowhere carried along itself. -/
theorem regular_image_of_hasStrictFDerivAt {E F : Type*} [NormedAddCommGroup E]
    [NormedSpace ℝ E] [NormedAddCommGroup F] [NormedSpace ℝ F] [CompleteSpace E] {Φ : E → F}
    {A : Set E} (hΦ : ContinuousOn Φ A) (hA : A ⊆ closure (interior A))
    (hd : ∀ a ∈ interior A, ∃ Φ' : E ≃L[ℝ] F, HasStrictFDerivAt Φ (Φ' : E →L[ℝ] F) a) :
    Φ '' A ⊆ closure (interior (Φ '' A)) := by
  refine regular_image hΦ hA (isOpen_iff_mem_nhds.2 ?_)
  rintro _ ⟨a, ha, rfl⟩
  obtain ⟨Φ', hΦ'⟩ := hd a ha
  rw [← hΦ'.map_nhds_eq_of_equiv]
  exact image_mem_map (isOpen_interior.mem_nhds ha)

/-! ### Candidates given by equations -/

section Implicit

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] [CompleteSpace E] {S M : Set E}

/-- A function with a positive derivative at a zero is positive just after it. -/
theorem eventually_pos_right_of_deriv_pos {h : ℝ → ℝ} {a h' : ℝ} (hd : HasDerivAt h h' a)
    (h0 : h a = 0) (hpos : 0 < h') : ∀ᶠ s in 𝓝[>] a, 0 < h s := by
  have hs : Tendsto (slope h a) (𝓝[>] a) (𝓝 h') :=
    (hasDerivAt_iff_tendsto_slope.1 hd).mono_left
      (nhdsWithin_mono a fun s (hs : a < s) => hs.ne')
  filter_upwards [hs.eventually (lt_mem_nhds hpos), self_mem_nhdsWithin] with s hs1 hs2
  rw [slope_def_field, h0, sub_zero] at hs1
  have hsa : (0 : ℝ) < s - a := sub_pos.2 (show a < s from hs2)
  rcases div_pos_iff.1 hs1 with ⟨h1, -⟩ | ⟨-, h2⟩
  · exact h1
  · exact absurd h2 (not_lt.2 hsa.le)

/-- A statement that holds for every small step holds for arbitrarily small steps. -/
theorem frequently_of_forall_small {p : ℝ → Prop} {δ : ℝ} (hδ : 0 < δ)
    (h : ∀ s, 0 < s → s < δ → p s) : ∃ᶠ s in 𝓝[>] (0 : ℝ), p s :=
  (eventually_of_mem (Ioo_mem_nhdsGT hδ) fun s hs => h s hs.1 hs.2).frequently

/-- A statement that fails for every small step does not hold for arbitrarily small steps. -/
theorem not_frequently_of_forall_small {p : ℝ → Prop} {δ : ℝ} (hδ : 0 < δ)
    (h : ∀ s, 0 < s → s < δ → ¬ p s) : ¬ ∃ᶠ s in 𝓝[>] (0 : ℝ), p s :=
  Filter.not_frequently.2 (eventually_of_mem (Ioo_mem_nhdsGT hδ) fun s hs => h s hs.1 hs.2)

/-- A statement that holds for every small step holds for all steps small enough. -/
theorem eventually_of_forall_small {p : ℝ → Prop} {δ : ℝ} (hδ : 0 < δ)
    (h : ∀ s, 0 < s → s < δ → p s) : ∀ᶠ s in 𝓝[>] (0 : ℝ), p s :=
  eventually_of_mem (Ioo_mem_nhdsGT hδ) fun s hs => h s hs.1 hs.2

/-- **A regular point of an equation has a window.** Let the candidates near `x` be the zero
set of a function `g`, together with a closed set that does not hold `x`. If the gradient of
`g` at `x` is not zero, `x` has a window whose two sides are where `g` is above zero and
below it. -/
theorem exists_twoSided_of_implicit {K : Set E} {g : E → ℝ} {g' : E →L[ℝ] ℝ} {x : E}
    (hg : HasStrictFDerivAt g g' x) (hg' : g' ≠ 0) (hgx : g x = 0) (hK : IsClosed K)
    (hxK : x ∉ K) (hM : ∀ᶠ y in 𝓝 x, (y ∈ M ↔ g y = 0 ∨ y ∈ K)) :
    ∃ U, IsOpen U ∧ x ∈ U ∧ TwoSided M U (U ∩ {y | 0 < g y}) (U ∩ {y | g y < 0}) := by
  have hsurj : Function.Surjective g' := by
    obtain ⟨v, hv⟩ : ∃ v, g' v ≠ 0 := by
      by_contra hno
      push Not at hno
      exact hg' (ContinuousLinearMap.ext fun v => by simpa using hno v)
    intro c
    refine ⟨(c / g' v) • v, ?_⟩
    rw [map_smul, smul_eq_mul]
    field_simp
  have hrange : g'.range = ⊤ := LinearMap.range_eq_top.2 hsurj
  have key : ∀ y, (((hg.implicitToOpenPartialHomeomorph g g' hrange).transHomeomorph
      (Homeomorph.prodComm ℝ g'.ker)) y).2 = g y := fun y => rfl
  obtain ⟨U, hUo, hxU, hT⟩ := exists_twoSided_of_flattening (M := M)
    ((hg.implicitToOpenPartialHomeomorph g g' hrange).transHomeomorph
      (Homeomorph.prodComm ℝ g'.ker)) hK
    (hg.mem_implicitToOpenPartialHomeomorph_source hrange) ((key x).trans hgx) hxK
    (by simpa only [key] using hM)
  refine ⟨U, hUo, hxU, ?_⟩
  simpa only [key] using hT

/-- **A regular point of an equation is on a sheet.** -/
theorem isSheetAt_of_implicit {K : Set E} {g : E → ℝ} {g' : E →L[ℝ] ℝ} {x : E}
    (hg : HasStrictFDerivAt g g' x) (hg' : g' ≠ 0) (hgx : g x = 0) (hK : IsClosed K)
    (hxK : x ∉ K) (hM : ∀ᶠ y in 𝓝 x, (y ∈ M ↔ g y = 0 ∨ y ∈ K)) : IsSheetAt M x := by
  obtain ⟨U, -, hxU, hT⟩ := exists_twoSided_of_implicit hg hg' hgx hK hxK hM
  exact ⟨U, _, _, hxU, hT⟩

/-- **Probes across a regular point.** With the candidates as in the last theorem, let two
points come to `x`, one where `g` is above zero and one where it is below. Once they are
near enough, `x` is on the solid's boundary exactly when one of them is in the solid and the
other is not. -/
theorem eventually_mem_frontier_iff_probes {α : Type*} {l : Filter α} {K : Set E}
    {g : E → ℝ} {g' : E →L[ℝ] ℝ} {x : E} (hS : IsClosed S) (hreg : S ⊆ closure (interior S))
    (hfr : frontier S ⊆ M) (hg : HasStrictFDerivAt g g' x) (hg' : g' ≠ 0) (hgx : g x = 0)
    (hK : IsClosed K) (hxK : x ∉ K) (hM : ∀ᶠ y in 𝓝 x, (y ∈ M ↔ g y = 0 ∨ y ∈ K))
    {yp ym : α → E} (hyp : Tendsto yp l (𝓝 x)) (hym : Tendsto ym l (𝓝 x))
    (hgp : ∀ᶠ s in l, 0 < g (yp s)) (hgm : ∀ᶠ s in l, g (ym s) < 0) :
    ∀ᶠ s in l, (x ∈ frontier S ↔ (yp s ∈ S ↔ ym s ∉ S)) := by
  obtain ⟨U, hUo, hxU, hT⟩ := exists_twoSided_of_implicit hg hg' hgx hK hxK hM
  have hxM : x ∈ M := hM.self_of_nhds.2 (Or.inl hgx)
  filter_upwards [hyp (hUo.mem_nhds hxU), hym (hUo.mem_nhds hxU), hgp, hgm] with s h1 h2 h3 h4
  exact hT.mem_frontier_iff hS hreg hfr ⟨hxM, hxU⟩ ⟨h1, h3⟩ ⟨h2, h4⟩

omit [CompleteSpace E] in
/-- A step along a direction comes back to its start. -/
theorem tendsto_step (x n : E) : Tendsto (fun s : ℝ => x + s • n) (𝓝[>] 0) (𝓝 x) := by
  have h : Continuous fun s : ℝ => x + s • n := by fun_prop
  have h2 := h.tendsto 0
  simp only [zero_smul, add_zero] at h2
  exact h2.mono_left nhdsWithin_le_nhds

omit [CompleteSpace E] in
/-- A step back along a direction comes back to its start. -/
theorem tendsto_step_back (x n : E) : Tendsto (fun s : ℝ => x - s • n) (𝓝[>] 0) (𝓝 x) := by
  have h : Continuous fun s : ℝ => x - s • n := by fun_prop
  have h2 := h.tendsto 0
  simp only [zero_smul, sub_zero] at h2
  exact h2.mono_left nhdsWithin_le_nhds

omit [CompleteSpace E] in
/-- The derivative of a function along a line through a point. -/
theorem hasDerivAt_along {g : E → ℝ} {g' : E →L[ℝ] ℝ} {x : E} (hg : HasFDerivAt g g' x)
    (n : E) : HasDerivAt (fun s : ℝ => g (x + s • n)) (g' n) 0 := by
  have hf : HasDerivAt (fun s : ℝ => x + s • n) n 0 := by
    simpa using ((hasDerivAt_id (0 : ℝ)).smul_const n).const_add x
  have hg0 : HasFDerivAt g g' (x + (0 : ℝ) • n) := by simpa using hg
  exact hg0.comp_hasDerivAt (0 : ℝ) hf

omit [CompleteSpace E] in
/-- **A gradient that is not zero, without computing it.** If `g` is zero at `x` and grows
at least in proportion to the step along some direction `n`, its derivative along `n` is
above zero. -/
theorem fderiv_pos_of_growth {g : E → ℝ} {g' : E →L[ℝ] ℝ} {x n : E} (hg : HasFDerivAt g g' x)
    (hgx : g x = 0) {c : ℝ} (hc : 0 < c)
    (hgrow : ∀ᶠ s in 𝓝[>] (0 : ℝ), c * s ≤ g (x + s • n)) : 0 < g' n := by
  have hd := hasDerivAt_along hg n
  have hs : Tendsto (slope (fun s : ℝ => g (x + s • n)) 0) (𝓝[>] 0) (𝓝 (g' n)) :=
    (hasDerivAt_iff_tendsto_slope.1 hd).mono_left
      (nhdsWithin_mono 0 fun s (hs : (0 : ℝ) < s) => hs.ne')
  have hle : ∀ᶠ s in 𝓝[>] (0 : ℝ), c ≤ slope (fun s : ℝ => g (x + s • n)) 0 s := by
    filter_upwards [hgrow, self_mem_nhdsWithin] with s hs1 hs2
    have hs0 : (0 : ℝ) < s := hs2
    rw [slope_def_field]
    simp only [zero_smul, add_zero, sub_zero, hgx]
    rw [le_div_iff₀ hs0]
    exact hs1
  exact lt_of_lt_of_le hc (ge_of_tendsto hs hle)

omit [CompleteSpace E] in
/-- A smooth function that grows along some direction from a zero has, there, a strict
derivative that is not zero. -/
theorem exists_hasStrictFDerivAt_ne_zero {g : E → ℝ} {x n : E} (hg : ContDiffAt ℝ 1 g x)
    (hgx : g x = 0) {c : ℝ} (hc : 0 < c)
    (hgrow : ∀ᶠ s in 𝓝[>] (0 : ℝ), c * s ≤ g (x + s • n)) :
    ∃ g' : E →L[ℝ] ℝ, HasStrictFDerivAt g g' x ∧ g' ≠ 0 := by
  have hs := hg.hasStrictFDerivAt_fderiv one_ne_zero
  refine ⟨fderiv ℝ g x, hs, fun h0 => ?_⟩
  have hpos := fderiv_pos_of_growth hs.hasFDerivAt hgx hc hgrow
  rw [h0] at hpos
  simp at hpos

/-- A point the solid holds strictly inside at some instant is inside the sweep. -/
theorem mem_interior_sweptI {X : Type*} [TopologicalSpace X] {G : X → ℝ → ℝ}
    (hG : Continuous (Function.uncurry G)) {x : X} {t : ℝ} (ht : t ∈ Icc (0 : ℝ) 1)
    (h : G x t < 0) : x ∈ interior (sweptI G) := by
  rw [sweptI_eq_swept]
  exact buried_subset_interior_swept (continuous_onInterval hG) ⟨⟨t, ht⟩, h⟩

/-- **A sweep is a solid.** If every point the solid holds at an instant is a limit of
points it holds strictly inside at that instant, the sweep is the closure of its interior:
it has no sheet or thread hanging off it. -/
theorem regular_sweptI {X : Type*} [TopologicalSpace X] {G : X → ℝ → ℝ}
    (hG : Continuous (Function.uncurry G))
    (h : ∀ x, ∀ t ∈ Icc (0 : ℝ) 1, G x t ≤ 0 → x ∈ closure {y | G y t < 0}) :
    sweptI G ⊆ closure (interior (sweptI G)) := by
  rintro x ⟨t, ht, hle⟩
  exact closure_mono (fun y hy => mem_interior_sweptI hG ht hy) (h x t ht hle)

/-- **The trim by equations.** The candidates are cut into connected pieces. Each piece
lies on the zero set of its own function `g i`, whose gradient is nowhere zero on the piece,
and near each of its points the candidates are that zero set and a closed set `K i` (the
other candidates) that misses the piece. Give each piece a point `x i` and a direction
`n i` along which `g i` rises. Then off the cuts the boundary is exactly the pieces for
which, of the two probes a small step from `x i` along `n i` and against it, the solid holds
one and not the other. -/
theorem trim_by_equations (hS : IsClosed S) (hreg : S ⊆ closure (interior S))
    (hfr : frontier S ⊆ M) {ι : Type*} (C : Set E) (P : ι → Set E)
    (hcover : M \ C = ⋃ i, P i) (hP : ∀ i, IsPreconnected (P i)) (g : ι → E → ℝ)
    (K : ι → Set E) (hK : ∀ i, IsClosed (K i))
    (hd : ∀ i, ∀ y ∈ P i, ∃ g' : E →L[ℝ] ℝ, HasStrictFDerivAt (g i) g' y ∧ g' ≠ 0)
    (hzero : ∀ i, ∀ y ∈ P i, g i y = 0) (hoff : ∀ i, ∀ y ∈ P i, y ∉ K i)
    (hloc : ∀ i, ∀ y ∈ P i, ∀ᶠ z in 𝓝 y, (z ∈ M ↔ g i z = 0 ∨ z ∈ K i))
    (x n : ι → E) (hx : ∀ i, x i ∈ P i)
    (hpos : ∀ i, ∀ᶠ s in 𝓝[>] (0 : ℝ), 0 < g i (x i + s • n i))
    (hneg : ∀ i, ∀ᶠ s in 𝓝[>] (0 : ℝ), g i (x i - s • n i) < 0) :
    frontier S \ C =
      ⋃ i ∈ {i | ∃ᶠ s in 𝓝[>] (0 : ℝ), (x i + s • n i ∈ S ↔ x i - s • n i ∉ S)}, P i := by
  have hsub : ∀ i, P i ⊆ M \ C := fun i => by
    rw [hcover]
    exact subset_iUnion P i
  have hsheetP : ∀ i, ∀ y ∈ P i, IsSheetAt M y := fun i y hy => by
    obtain ⟨g', hg, hg'⟩ := hd i y hy
    exact isSheetAt_of_implicit hg hg' (hzero i y hy) (hK i) (hoff i y hy) (hloc i y hy)
  have hsheet : ∀ y ∈ M \ C, IsSheetAt M y := fun y hy => by
    have hy' : y ∈ ⋃ i, P i := by
      rw [← hcover]
      exact hy
    obtain ⟨i, hi⟩ := mem_iUnion.1 hy'
    exact hsheetP i y hi
  have key : ∀ i, (∃ z ∈ P i, z ∈ frontier S) ↔
      ∃ᶠ s in 𝓝[>] (0 : ℝ), (x i + s • n i ∈ S ↔ x i - s • n i ∉ S) := by
    intro i
    obtain ⟨g', hg, hg'⟩ := hd i (x i) (hx i)
    have hev := eventually_mem_frontier_iff_probes hS hreg hfr hg hg' (hzero i _ (hx i))
      (hK i) (hoff i _ (hx i)) (hloc i _ (hx i)) (tendsto_step (x i) (n i))
      (tendsto_step_back (x i) (n i)) (hpos i) (hneg i)
    constructor
    · rintro ⟨z, hz, hzf⟩
      rcases piece_subset_frontier_or_disjoint hS hreg hfr (hP i)
          (fun y hy => (hsub i hy).1) (hsheetP i) with h | h
      · exact (hev.mono fun s hs => hs.1 (h (hx i))).frequently
      · exact absurd hzf (Set.disjoint_left.1 h hz)
    · intro hfreq
      obtain ⟨s, hpar, hiff⟩ := (hfreq.and_eventually hev).exists
      exact ⟨x i, hx i, hiff.2 hpar⟩
  rw [trim_sheets hS hreg hfr C P hcover hP hsheet]
  apply Subset.antisymm
  · intro y hy
    obtain ⟨i, hi, hyi⟩ := mem_iUnion₂.1 hy
    exact mem_iUnion₂.2 ⟨i, (key i).1 hi, hyi⟩
  · intro y hy
    obtain ⟨i, hi, hyi⟩ := mem_iUnion₂.1 hy
    exact mem_iUnion₂.2 ⟨i, (key i).2 hi, hyi⟩

end Implicit

/-! ### Candidates given by patches -/

section Patch

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E] [FiniteDimensional ℝ V] [FiniteDimensional ℝ E]

omit [FiniteDimensional ℝ E] in
/-- A linear map into a space of one more dimension misses some direction. -/
theorem exists_off_tangent (A : V →L[ℝ] E)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) : ∃ ν : E, ∀ w, A w ≠ ν := by
  by_contra hno
  push Not at hno
  have h1 := LinearMap.finrank_range_add_finrank_ker (A : V →ₗ[ℝ] E)
  have h2 : LinearMap.range (A : V →ₗ[ℝ] E) = ⊤ := LinearMap.range_eq_top.2 hno
  rw [h2, finrank_top] at h1
  omega

/-- **A regular patch thickens.** A patch whose derivative at a point is one to one, in a
space of one more dimension than its parameters, with a direction `ν` off its tangent plane:
the map `(u, s) ↦ σ u + s • ν` has an invertible derivative there. -/
theorem hasStrictFDerivAt_thickening {σ : V → E} {A : V →L[ℝ] E} {u₀ : V} {ν : E}
    (hσ : HasStrictFDerivAt σ A u₀) (hinj : Function.Injective A) (hν : ∀ w, A w ≠ ν)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) :
    ∃ Ψ' : (V × ℝ) ≃L[ℝ] E,
      HasStrictFDerivAt (fun p : V × ℝ => σ p.1 + p.2 • ν) (Ψ' : V × ℝ →L[ℝ] E)
        (u₀, 0) := by
  have hΨ : HasStrictFDerivAt (fun p : V × ℝ => σ p.1 + p.2 • ν)
      (A.coprod (ContinuousLinearMap.toSpanSingleton ℝ ν)) (u₀, (0 : ℝ)) := by
    have h1 : HasStrictFDerivAt (fun p : V × ℝ => σ p.1)
        (A.comp (ContinuousLinearMap.fst ℝ V ℝ)) (u₀, (0 : ℝ)) :=
      hσ.comp (u₀, (0 : ℝ)) hasStrictFDerivAt_fst
    have h2 : HasStrictFDerivAt (fun p : V × ℝ => p.2 • ν)
        ((ContinuousLinearMap.snd ℝ V ℝ).smulRight ν) (u₀, (0 : ℝ)) :=
      hasStrictFDerivAt_snd.smul_const ν
    have heq : A.comp (ContinuousLinearMap.fst ℝ V ℝ) +
        (ContinuousLinearMap.snd ℝ V ℝ).smulRight ν =
          A.coprod (ContinuousLinearMap.toSpanSingleton ℝ ν) := by
      refine ContinuousLinearMap.ext fun p => ?_
      simp
    rw [← heq]
    exact h1.add h2
  have hinj' : Function.Injective (A.coprod (ContinuousLinearMap.toSpanSingleton ℝ ν)) := by
    rw [injective_iff_map_eq_zero]
    rintro ⟨u, s⟩ h
    have h' : A u + s • ν = 0 := by simpa using h
    have hs : s = 0 := by
      by_contra hs
      apply hν (-(s⁻¹ • u))
      have h2 : s • ν = -A u := eq_neg_of_add_eq_zero_right h'
      rw [map_neg, map_smul, ← smul_neg, ← h2, smul_smul, inv_mul_cancel₀ hs, one_smul]
    rw [hs, zero_smul, add_zero] at h'
    have hu : u = 0 := hinj (by rw [h', map_zero])
    rw [hs, hu]
    rfl
  have hdim' : Module.finrank ℝ (V × ℝ) = Module.finrank ℝ E := by
    rw [Module.finrank_prod, Module.finrank_self]
    exact hdim
  refine ⟨((A.coprod (ContinuousLinearMap.toSpanSingleton ℝ ν) :
      V × ℝ →ₗ[ℝ] E).linearEquivOfInjective hinj' hdim').toContinuousLinearEquiv, ?_⟩
  have heq : ((((A.coprod (ContinuousLinearMap.toSpanSingleton ℝ ν) :
      V × ℝ →ₗ[ℝ] E).linearEquivOfInjective hinj' hdim').toContinuousLinearEquiv :
        (V × ℝ) ≃L[ℝ] E) : V × ℝ →L[ℝ] E) =
          A.coprod (ContinuousLinearMap.toSpanSingleton ℝ ν) := by
    refine ContinuousLinearMap.ext fun p => ?_
    simp
  rw [heq]
  exact hΨ

/-- **An arrangement of patches.** The candidates as a kernel has them: patches `σ j` over
compact sets of parameters `D j`, and a cut set `C` that holds each patch's border, every
point on two patches, every point one patch passes twice, and every point where a patch is
not regular (its derivative `A j u` is not one to one). -/
structure Arrangement {ι : Type*} (σ : ι → V → E) (D : ι → Set V) (A : ι → V → V →L[ℝ] E)
    (C : Set E) : Prop where
  compact : ∀ j, IsCompact (D j)
  continuousOn : ∀ j, ContinuousOn (σ j) (D j)
  border : ∀ j, σ j '' (D j \ interior (D j)) ⊆ C
  cross : ∀ j k, j ≠ k → σ j '' D j ∩ σ k '' D k ⊆ C
  twice : ∀ j, ∀ u ∈ D j, ∀ w ∈ D j, u ≠ w → σ j u = σ j w → σ j u ∈ C
  regular : ∀ j, ∀ u ∈ D j, σ j u ∉ C →
    HasStrictFDerivAt (σ j) (A j u) u ∧ Function.Injective (A j u)

variable {ι : Type*} [Finite ι] {σ : ι → V → E} {D : ι → Set V} {A : ι → V → V →L[ℝ] E}
  {C : Set E} {S : Set E}

/-- **The window on an arrangement.** At a point of a patch off the cuts, with `ν` a
direction off the patch's tangent plane, the points `σ j u' + s • ν` for `u'` near `u` and
`s` small make up a window, with `s` above zero and below it for its two sides. -/
theorem Arrangement.exists_twoSided (hA : Arrangement σ D A C)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) {j : ι} {u : V} (hu : u ∈ D j)
    (huC : σ j u ∉ C) {ν : E} (hν : ∀ w, A j u w ≠ ν) :
    ∃ ρ r : ℝ, 0 < ρ ∧ 0 < r ∧
      TwoSided (⋃ k, σ k '' D k)
        ((fun p : V × ℝ => σ j p.1 + p.2 • ν) '' (Metric.ball u ρ ×ˢ Ioo (-r) r))
        ((fun p : V × ℝ => σ j p.1 + p.2 • ν) '' (Metric.ball u ρ ×ˢ Ioo (0 : ℝ) r))
        ((fun p : V × ℝ => σ j p.1 + p.2 • ν) '' (Metric.ball u ρ ×ˢ Ioo (-r) (0 : ℝ))) := by
  obtain ⟨hd, hinj⟩ := hA.regular j u hu huC
  obtain ⟨Ψ', hΨ⟩ := hasStrictFDerivAt_thickening hd hinj hν hdim
  have hint : u ∈ interior (D j) := by
    by_contra hno
    exact huC (hA.border j ⟨u, ⟨hu, hno⟩, rfl⟩)
  exact exists_twoSided_of_patches hA.compact hA.continuousOn
    (fun w hw he => by
      by_contra hne
      exact huC (hA.twice j u hu w hw (fun h => hne h.symm) he.symm))
    hint (fun k hk hmem => huC (hA.cross j k (Ne.symm hk) ⟨⟨u, hu, rfl⟩, hmem⟩)) hΨ
    (Eventually.of_forall fun w => by simp)

/-- An arrangement is a single sheet at every point off its cuts. -/
theorem Arrangement.isSheetAt (hA : Arrangement σ D A C)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) {j : ι} {u : V} (hu : u ∈ D j)
    (huC : σ j u ∉ C) : IsSheetAt (⋃ k, σ k '' D k) (σ j u) := by
  obtain ⟨ν, hν⟩ := exists_off_tangent (A j u) hdim
  obtain ⟨ρ, r, hρ, hr, hT⟩ := hA.exists_twoSided hdim hu huC hν
  refine ⟨_, _, _, ?_, hT⟩
  exact ⟨(u, 0), ⟨Metric.mem_ball_self hρ, by linarith, hr⟩, by simp⟩

/-- **One decision per face.** The image of a connected region of a patch's parameters that
misses the cuts is wholly on the solid's boundary or wholly off it. -/
theorem Arrangement.face_subset_frontier_or_disjoint (hA : Arrangement σ D A C)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k) {j : ι}
    {R : Set V} (hR : IsPreconnected R) (hRsub : R ⊆ D j \ σ j ⁻¹' C) :
    σ j '' R ⊆ frontier S ∨ Disjoint (σ j '' R) (frontier S) := by
  refine piece_subset_frontier_or_disjoint hS hreg hcand
    (hR.image _ ((hA.continuousOn j).mono fun u hu => (hRsub hu).1)) ?_ ?_
  · rintro _ ⟨u, hu, rfl⟩
    exact mem_iUnion.2 ⟨j, u, (hRsub hu).1, rfl⟩
  · rintro _ ⟨u, hu, rfl⟩
    exact hA.isSheetAt hdim (hRsub hu).1 (hRsub hu).2

/-- **The boundary as trimmed faces.** Let the candidates of a solid be an arrangement of
patches, and cut each patch's parameters, off the cuts, into connected regions `Q j a`. Then
off the cuts the solid's boundary is exactly the faces `σ j '' Q j a` that have a point on
it. -/
theorem Arrangement.trim (hA : Arrangement σ D A C)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k) {κ : Type*}
    (Q : ι → κ → Set V) (hQ : ∀ j, D j \ σ j ⁻¹' C = ⋃ a, Q j a)
    (hQc : ∀ j a, IsPreconnected (Q j a)) :
    frontier S \ C =
      ⋃ p ∈ {p : ι × κ | ∃ u ∈ Q p.1 p.2, σ p.1 u ∈ frontier S}, σ p.1 '' Q p.1 p.2 := by
  have hQsub : ∀ j a, Q j a ⊆ D j \ σ j ⁻¹' C := fun j a => by
    rw [hQ j]
    exact subset_iUnion (Q j) a
  have hcover : (⋃ k, σ k '' D k) \ C = ⋃ p : ι × κ, σ p.1 '' Q p.1 p.2 := by
    ext x
    constructor
    · rintro ⟨hx, hxC⟩
      obtain ⟨j, u, hu, rfl⟩ := mem_iUnion.1 hx
      have hu' : u ∈ ⋃ a, Q j a := by
        rw [← hQ j]
        exact ⟨hu, hxC⟩
      obtain ⟨a, ha⟩ := mem_iUnion.1 hu'
      exact mem_iUnion.2 ⟨(j, a), u, ha, rfl⟩
    · intro hx
      obtain ⟨⟨j, a⟩, u, hu, rfl⟩ := mem_iUnion.1 hx
      exact ⟨mem_iUnion.2 ⟨j, u, (hQsub j a hu).1, rfl⟩, (hQsub j a hu).2⟩
  have hsheet : ∀ x ∈ (⋃ k, σ k '' D k) \ C, IsSheetAt (⋃ k, σ k '' D k) x := by
    rintro x ⟨hx, hxC⟩
    obtain ⟨j, u, hu, rfl⟩ := mem_iUnion.1 hx
    exact hA.isSheetAt hdim hu hxC
  have h := trim_sheets hS hreg hcand C (fun p : ι × κ => σ p.1 '' Q p.1 p.2) hcover
    (fun p => (hQc p.1 p.2).image _
      ((hA.continuousOn p.1).mono fun u hu => (hQsub p.1 p.2 hu).1)) hsheet
  have key : ∀ p : ι × κ, (∃ x ∈ σ p.1 '' Q p.1 p.2, x ∈ frontier S) ↔
      ∃ u ∈ Q p.1 p.2, σ p.1 u ∈ frontier S := by
    intro p
    constructor
    · rintro ⟨x, ⟨u, hu, rfl⟩, hx⟩
      exact ⟨u, hu, hx⟩
    · rintro ⟨u, hu, hx⟩
      exact ⟨_, ⟨u, hu, rfl⟩, hx⟩
  rw [h]
  apply Subset.antisymm
  · intro y hy
    obtain ⟨p, hp, hyp⟩ := mem_iUnion₂.1 hy
    exact mem_iUnion₂.2 ⟨p, (key p).1 hp, hyp⟩
  · intro y hy
    obtain ⟨p, hp, hyp⟩ := mem_iUnion₂.1 hy
    exact mem_iUnion₂.2 ⟨p, (key p).2 hp, hyp⟩

/-- **The boundary as trimmed faces, decided by probes.** Give each region a point `u p` of
its own and a direction `ν p` off the patch's tangent plane there. Then off the cuts the
boundary is exactly the faces for which, of the two probes a small step from the face along
`ν p` and against it, the solid holds one and not the other. -/
theorem Arrangement.trim_probes (hA : Arrangement σ D A C)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k) {κ : Type*}
    (Q : ι → κ → Set V) (hQ : ∀ j, D j \ σ j ⁻¹' C = ⋃ a, Q j a)
    (hQc : ∀ j a, IsPreconnected (Q j a)) (u : ι × κ → V) (ν : ι × κ → E)
    (hu : ∀ p, u p ∈ Q p.1 p.2) (hν : ∀ p w, A p.1 (u p) w ≠ ν p) :
    frontier S \ C =
      ⋃ p ∈ {p : ι × κ | ∃ᶠ s in 𝓝[>] (0 : ℝ),
        (σ p.1 (u p) + s • ν p ∈ S ↔ σ p.1 (u p) - s • ν p ∉ S)}, σ p.1 '' Q p.1 p.2 := by
  have hQsub : ∀ j a, Q j a ⊆ D j \ σ j ⁻¹' C := fun j a => by
    rw [hQ j]
    exact subset_iUnion (Q j) a
  have key : ∀ p : ι × κ, (∃ w ∈ Q p.1 p.2, σ p.1 w ∈ frontier S) ↔
      ∃ᶠ s in 𝓝[>] (0 : ℝ), (σ p.1 (u p) + s • ν p ∈ S ↔ σ p.1 (u p) - s • ν p ∉ S) := by
    intro p
    have hup := hQsub p.1 p.2 (hu p)
    obtain ⟨ρ, r, hρ, hr, hT⟩ := hA.exists_twoSided hdim hup.1 hup.2 (hν p)
    have hxM : σ p.1 (u p) ∈ ⋃ k, σ k '' D k := mem_iUnion.2 ⟨p.1, u p, hup.1, rfl⟩
    have hev : ∀ᶠ s in 𝓝[>] (0 : ℝ), (σ p.1 (u p) ∈ frontier S ↔
        (σ p.1 (u p) + s • ν p ∈ S ↔ σ p.1 (u p) - s • ν p ∉ S)) := by
      filter_upwards [Ioo_mem_nhdsGT hr] with s hs
      have hs1 : (0 : ℝ) < s := hs.1
      have hs2 : s < r := hs.2
      have h0 : σ p.1 (u p) ∈ (fun q : V × ℝ => σ p.1 q.1 + q.2 • ν p) ''
          (Metric.ball (u p) ρ ×ˢ Ioo (-r) r) :=
        ⟨(u p, 0), ⟨Metric.mem_ball_self hρ, by linarith, hr⟩, by simp⟩
      have hp1 : σ p.1 (u p) + s • ν p ∈ (fun q : V × ℝ => σ p.1 q.1 + q.2 • ν p) ''
          (Metric.ball (u p) ρ ×ˢ Ioo (0 : ℝ) r) :=
        ⟨(u p, s), ⟨Metric.mem_ball_self hρ, hs1, hs2⟩, rfl⟩
      have hm1 : σ p.1 (u p) - s • ν p ∈ (fun q : V × ℝ => σ p.1 q.1 + q.2 • ν p) ''
          (Metric.ball (u p) ρ ×ˢ Ioo (-r) (0 : ℝ)) :=
        ⟨(u p, -s), ⟨Metric.mem_ball_self hρ, by linarith, by linarith⟩,
          by simp [sub_eq_add_neg]⟩
      exact hT.mem_frontier_iff hS hreg hcand ⟨hxM, h0⟩ hp1 hm1
    constructor
    · rintro ⟨w, hw, hwf⟩
      rcases hA.face_subset_frontier_or_disjoint hdim hS hreg hcand (hQc p.1 p.2)
          (hQsub p.1 p.2) with h | h
      · exact (hev.mono fun s hs => hs.1 (h ⟨u p, hu p, rfl⟩)).frequently
      · exact absurd hwf (Set.disjoint_left.1 h ⟨w, hw, rfl⟩)
    · intro hfreq
      obtain ⟨s, hpar, hiff⟩ := (hfreq.and_eventually hev).exists
      exact ⟨u p, hu p, hiff.2 hpar⟩
  rw [hA.trim hdim hS hreg hcand Q hQ hQc]
  apply Subset.antisymm
  · intro y hy
    obtain ⟨p, hp, hyp⟩ := mem_iUnion₂.1 hy
    exact mem_iUnion₂.2 ⟨p, (key p).1 hp, hyp⟩
  · intro y hy
    obtain ⟨p, hp, hyp⟩ := mem_iUnion₂.1 hy
    exact mem_iUnion₂.2 ⟨p, (key p).2 hp, hyp⟩

omit [Finite ι] [FiniteDimensional ℝ V] [FiniteDimensional ℝ E] in
/-- A face's closure is the surface over the closure of its region. -/
theorem Arrangement.closure_face (hA : Arrangement σ D A C) {j : ι} {R : Set V}
    (hR : R ⊆ D j) : closure (σ j '' R) = σ j '' closure R := by
  have hcl : closure R ⊆ D j := closure_minimal hR (hA.compact j).isClosed
  apply Subset.antisymm
  · exact closure_minimal (image_mono subset_closure)
      (((hA.compact j).of_isClosed_subset isClosed_closure hcl).image_of_continuousOn
        ((hA.continuousOn j).mono hcl)).isClosed
  · exact ((hA.continuousOn j).mono hcl).image_closure

end Patch

end BRep
