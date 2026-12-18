/-
From a solid and its candidate patches to its boundary representation: finitely many faces,
each a regular surface over an open connected region of its parameters, that meet only along
the cuts, with material on one side. The faces are chosen by two probes each. Cuts of no area
hide no boundary, and a probe's step is certified by a path that meets no candidate. The last
theorem is the sweep's: a solid bounded by faces, a motion, and patches that hold the faces
at the two ends, the tracks of their borders and their envelopes.
-/
import BRep.Regular
import BRep.Parametric
import Mathlib.MeasureTheory.Function.Jacobian

namespace BRep

open Set Topology Filter MeasureTheory

/-! ### What a boundary representation is -/

/-- A face: a surface and the open region of its parameters that the face covers. -/
structure Face (V E : Type*) where
  surface : V → E
  region : Set V

/-- The points of a face: its surface over the closed region. -/
def Face.points {V E : Type*} [TopologicalSpace V] (f : Face V E) : Set E :=
  f.surface '' closure f.region

/-- The points inside a face, off its border. -/
def Face.inner {V E : Type*} (f : Face V E) : Set E := f.surface '' f.region

/-- A direction points out of `S` at a point: a small step along it leaves `S`, and a small
step against it goes strictly inside. -/
def PointsOut {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] (S : Set E) (x ν : E) :
    Prop :=
  ∀ᶠ s in 𝓝[>] (0 : ℝ), x + s • ν ∉ S ∧ x - s • ν ∈ interior S

/-- **A boundary representation** of the solid `S`, with its edges in the set `C`. There are
finitely many faces, and their points make up the solid's boundary. Each face is a surface
over a connected open region with compact closure, continuous up to the border, one to one
and regular inside. Borders lie in `C` and the insides of faces off it; the insides of two
faces share no point. Through every point inside a face, every direction off the tangent
plane leads out of the solid one way and into it the other. -/
structure IsBRep {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
    [NormedSpace ℝ E] (faces : Set (Face V E)) (C S : Set E) : Prop where
  finite : faces.Finite
  frontier_eq : frontier S = ⋃ f ∈ faces, f.points
  isOpen : ∀ f ∈ faces, IsOpen f.region
  connected : ∀ f ∈ faces, IsConnected f.region
  compact : ∀ f ∈ faces, IsCompact (closure f.region)
  continuousOn : ∀ f ∈ faces, ContinuousOn f.surface (closure f.region)
  injOn : ∀ f ∈ faces, InjOn f.surface f.region
  regular : ∀ f ∈ faces, ∀ u ∈ f.region, ∃ A : V →L[ℝ] E,
    HasStrictFDerivAt f.surface A u ∧ Function.Injective A
  border : ∀ f ∈ faces, f.surface '' (closure f.region \ f.region) ⊆ C
  inner_off : ∀ f ∈ faces, Disjoint f.inner C
  apart : ∀ f ∈ faces, ∀ g ∈ faces, f ≠ g → Disjoint f.inner g.inner
  sided : ∀ f ∈ faces, ∀ u ∈ f.region, ∀ A : V →L[ℝ] E, HasStrictFDerivAt f.surface A u →
    ∀ ν : E, (∀ w, A w ≠ ν) → PointsOut S (f.surface u) ν ∨ PointsOut S (f.surface u) (-ν)

section Meaning

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E] {faces : Set (Face V E)} {C S : Set E}

omit [NormedSpace ℝ E] [NormedSpace ℝ V] [NormedAddCommGroup E] in
theorem Face.inner_subset_points (f : Face V E) : f.inner ⊆ f.points :=
  image_mono subset_closure

/-- The points of a face are its inside and points of the edges. -/
theorem IsBRep.points_subset (h : IsBRep faces C S) {f : Face V E} (hf : f ∈ faces) :
    f.points ⊆ f.inner ∪ C := by
  rintro _ ⟨u, hu, rfl⟩
  by_cases hr : u ∈ f.region
  · exact Or.inl ⟨u, hr, rfl⟩
  · exact Or.inr (h.border f hf ⟨u, ⟨hu, hr⟩, rfl⟩)

/-- The inside of a face meets no other face at all, not even at its border. -/
theorem IsBRep.disjoint_inner_points (h : IsBRep faces C S) {f g : Face V E} (hf : f ∈ faces)
    (hg : g ∈ faces) (hne : f ≠ g) : Disjoint f.inner g.points :=
  Disjoint.mono_right (h.points_subset hg)
    (disjoint_union_right.2 ⟨h.apart f hf g hg hne, h.inner_off f hf⟩)

/-- **Off the edges a boundary point is inside exactly one face.** -/
theorem IsBRep.existsUnique_face (h : IsBRep faces C S) {x : E} (hx : x ∈ frontier S)
    (hxC : x ∉ C) : ∃! f, f ∈ faces ∧ x ∈ f.inner := by
  rw [h.frontier_eq] at hx
  obtain ⟨f, hf, hxf⟩ := mem_iUnion₂.1 hx
  have hin := (h.points_subset hf hxf).resolve_right hxC
  refine ⟨f, ⟨hf, hin⟩, ?_⟩
  rintro g ⟨hg, hxg⟩
  by_contra hne
  exact Set.disjoint_left.1 (h.apart g hg f hf hne) hxg hin

end Meaning

/-! ### Cuts of no area hide no boundary -/

/-- **Cuts of no area hide no boundary.** The candidates are countably many patches with one
parameter fewer than the space has dimensions. If in each patch the parameters that go into
the cut set have measure zero, and the patch is differentiable on them, every boundary point
of the solid is a limit of boundary points off the cuts. Between a point inside the solid
and one outside, near a boundary point, a whole open set of parallel lines crosses the
boundary; if all the crossings were cuts, the cuts' shadow along the lines would have
measure, and the shadow of a null set has none. -/
theorem frontier_subset_closure_sdiff_of_null {V E : Type*} [NormedAddCommGroup V]
    [NormedSpace ℝ V] [FiniteDimensional ℝ V] [MeasurableSpace V] [BorelSpace V]
    [NormedAddCommGroup E] [NormedSpace ℝ E] [FiniteDimensional ℝ E]
    (μ : Measure V) [μ.IsAddHaarMeasure]
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E)
    {S C : Set E} (hS : IsClosed S) (hreg : S ⊆ closure (interior S))
    {ι : Type*} [Countable ι] (σ : ι → V → E) (D : ι → Set V)
    (hcand : frontier S ⊆ ⋃ j, σ j '' D j)
    (hd : ∀ j, DifferentiableOn ℝ (σ j) (D j ∩ σ j ⁻¹' C))
    (h0 : ∀ j, μ (D j ∩ σ j ⁻¹' C) = 0) :
    frontier S ⊆ closure (frontier S \ C) := by
  intro x hx
  rw [mem_closure_iff_nhds]
  intro O hO
  by_contra hemp
  obtain ⟨r, hr, hball⟩ := Metric.mem_nhds_iff.1 hO
  have hin : Metric.ball x r ∩ frontier S ⊆ C := fun y hy => by_contra fun hC =>
    hemp ⟨y, hball hy.1, hy.2, hC⟩
  have hxS : x ∈ S := hS.closure_subset (frontier_subset_closure hx)
  obtain ⟨p, hpB, hpi⟩ := mem_closure_iff.1 (hreg hxS) _ Metric.isOpen_ball (Metric.mem_ball_self hr)
  have hxc : x ∈ closure Sᶜ := by
    rw [closure_compl]; exact (show x ∈ closure S \ interior S from hx).2
  obtain ⟨q, hqB, hqS⟩ := mem_closure_iff.1 hxc _ Metric.isOpen_ball (Metric.mem_ball_self hr)
  have hv : q - p ≠ 0 := fun h => hqS (by rw [sub_eq_zero.1 h]; exact interior_subset hpi)
  -- a projection along `q - p` onto `V`
  obtain ⟨π, hπs, hπv⟩ : ∃ π : E →L[ℝ] V, Function.Surjective π ∧ π (q - p) = 0 := by
    have hq : Module.finrank ℝ (E ⧸ (ℝ ∙ (q - p))) = Module.finrank ℝ V := by
      have h1 := Submodule.finrank_quotient_add_finrank (ℝ ∙ (q - p))
      rw [finrank_span_singleton hv] at h1
      omega
    let e := LinearEquiv.ofFinrankEq _ _ hq
    refine ⟨LinearMap.toContinuousLinearMap (e.toLinearMap ∘ₗ (ℝ ∙ (q - p)).mkQ), ?_, ?_⟩
    · exact e.surjective.comp (Submodule.mkQ_surjective _)
    · show e ((ℝ ∙ (q - p)).mkQ (q - p)) = 0
      rw [Submodule.mkQ_apply, (Submodule.Quotient.mk_eq_zero _).2
        (Submodule.mem_span_singleton_self _), map_zero]
  -- shifts `y` that keep `p + y` inside and `q + y` outside, in the ball
  have hU : ∀ᶠ y in 𝓝 (0 : E), p + y ∈ Metric.ball x r ∩ interior S ∧
      q + y ∈ Metric.ball x r ∩ Sᶜ := by
    have c1 : Tendsto (fun y : E => p + y) (𝓝 0) (𝓝 p) := by
      have h := (by fun_prop : Continuous fun y : E => p + y).tendsto 0
      simpa only [add_zero] using h
    have c2 : Tendsto (fun y : E => q + y) (𝓝 0) (𝓝 q) := by
      have h := (by fun_prop : Continuous fun y : E => q + y).tendsto 0
      simpa only [add_zero] using h
    exact (c1.eventually ((Metric.isOpen_ball.inter isOpen_interior).mem_nhds ⟨hpB, hpi⟩)).and
      (c2.eventually ((Metric.isOpen_ball.inter hS.isOpen_compl).mem_nhds ⟨hqB, hqS⟩))
  obtain ⟨δ, hδ, hδU⟩ := Metric.mem_nhds_iff.1 hU
  have hcov : π '' ((fun y => p + y) '' Metric.ball 0 δ) ⊆
      ⋃ j, (fun u => π (σ j u)) '' (D j ∩ σ j ⁻¹' C) := by
    rintro _ ⟨_, ⟨y, hy, rfl⟩, rfl⟩
    obtain ⟨⟨hpB', hpi'⟩, hqB', hqS'⟩ := hδU hy
    have hseg : IsPreconnected (segment ℝ (p + y) (q + y)) := (convex_segment _ _).isPreconnected
    have hsB : segment ℝ (p + y) (q + y) ⊆ Metric.ball x r :=
      (convex_ball x r).segment_subset hpB' hqB'
    obtain ⟨z, hz, hzf⟩ : ∃ z ∈ segment ℝ (p + y) (q + y), z ∈ frontier S := by
      by_contra hno
      push Not at hno
      rcases piece_subset_interior_or_disjoint_closure hseg
        (Set.disjoint_left.2 hno) with h | h
      · exact hqS' (interior_subset (h (right_mem_segment ℝ _ _)))
      · exact Set.disjoint_left.1 h (left_mem_segment ℝ _ _)
          (subset_closure (interior_subset hpi'))
    have hzC := hin ⟨hsB hz, hzf⟩
    obtain ⟨j, u, hu, rfl⟩ := mem_iUnion.1 (hcand hzf)
    refine mem_iUnion.2 ⟨j, u, ⟨hu, hzC⟩, ?_⟩
    rw [segment_eq_image'] at hz
    obtain ⟨θ, -, hθ⟩ := hz
    show π (σ j u) = π (p + y)
    rw [← hθ]
    have : q + y - (p + y) = q - p := by abel
    simp [this, -map_sub, hπv]
  have hnull : μ (⋃ j, (fun u => π (σ j u)) '' (D j ∩ σ j ⁻¹' C)) = 0 :=
    measure_iUnion_null fun j =>
      addHaar_image_eq_zero_of_differentiableOn_of_addHaar_eq_zero μ
        (π.differentiable.comp_differentiableOn (hd j)) (h0 j)
  have hopen : IsOpen (π '' ((fun y => p + y) '' Metric.ball 0 δ)) :=
    (π.isOpenMap hπs) _ ((Homeomorph.addLeft p).isOpenMap _ Metric.isOpen_ball)
  exact (hopen.measure_pos μ ⟨_, _, ⟨0, Metric.mem_ball_self hδ, rfl⟩, rfl⟩).ne'
    (measure_mono_null hcov hnull)

/-! ### A probe's step -/

section Step

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] {S M : Set E}

/-- **A step is small enough when its path is clear.** If a probe's path from a point, out
to the step `r`, meets no candidate after its start, every shorter step gives the same
answer as `r`. -/
theorem mem_iff_of_clear (hM : frontier S ⊆ M) (x ν : E) {r : ℝ}
    (hclear : ∀ s ∈ Ioc (0 : ℝ) r, x + s • ν ∉ M) {s : ℝ} (hs : s ∈ Ioc (0 : ℝ) r) :
    x + s • ν ∈ S ↔ x + r • ν ∈ S := by
  have hr : r ∈ Ioc (0 : ℝ) r := ⟨hs.1.trans_le hs.2, le_rfl⟩
  have hP : IsPreconnected ((fun s : ℝ => x + s • ν) '' Ioc 0 r) :=
    isPreconnected_Ioc.image _ (by fun_prop)
  have h1 : x + s • ν ∈ (fun s : ℝ => x + s • ν) '' Ioc 0 r := ⟨s, hs, rfl⟩
  have h2 : x + r • ν ∈ (fun s : ℝ => x + s • ν) '' Ioc 0 r := ⟨r, hr, rfl⟩
  rcases piece_subset_interior_or_disjoint_closure (B := S) hP (Set.disjoint_left.2 (by
    rintro _ ⟨s, hs, rfl⟩ hf
    exact hclear s hs (hM hf))) with h | h
  · exact ⟨fun _ => interior_subset (h h2), fun _ => interior_subset (h h1)⟩
  · exact ⟨fun hh => absurd (subset_closure hh) (Set.disjoint_left.1 h h1),
      fun hh => absurd (subset_closure hh) (Set.disjoint_left.1 h h2)⟩

/-- **Two clear probes settle a piece.** With both paths clear out to the step `r`, the pair
of probes at `r` gives the answer that all small enough pairs give. -/
theorem frequently_probes_iff_of_clear (hM : frontier S ⊆ M) (x ν : E) {r : ℝ} (hr : 0 < r)
    (hp : ∀ s ∈ Ioc (0 : ℝ) r, x + s • ν ∉ M) (hm : ∀ s ∈ Ioc (0 : ℝ) r, x - s • ν ∉ M) :
    (∃ᶠ s in 𝓝[>] (0 : ℝ), (x + s • ν ∈ S ↔ x - s • ν ∉ S)) ↔
      (x + r • ν ∈ S ↔ x - r • ν ∉ S) := by
  have hm' : ∀ s ∈ Ioc (0 : ℝ) r, x + s • (-ν) ∉ M := fun s hs => by
    rw [smul_neg, ← sub_eq_add_neg]
    exact hm s hs
  have key : ∀ s, 0 < s → s < r →
      ((x + s • ν ∈ S ↔ x - s • ν ∉ S) ↔ (x + r • ν ∈ S ↔ x - r • ν ∉ S)) := by
    intro s h0 h1
    have a := mem_iff_of_clear hM x ν hp ⟨h0, h1.le⟩
    have b := mem_iff_of_clear hM x (-ν) hm' ⟨h0, h1.le⟩
    simp only [smul_neg, ← sub_eq_add_neg] at b
    rw [a, b]
  constructor
  · intro h
    obtain ⟨s, hs, h0, h1⟩ := (h.and_eventually (Ioo_mem_nhdsGT hr)).exists
    exact (key s h0 h1).1 hs
  · intro h
    exact frequently_of_forall_small hr fun s h0 h1 => (key s h0 h1).2 h

end Step

/-! ### The trim's result -/

section Assemble

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E] [FiniteDimensional ℝ V] [FiniteDimensional ℝ E]
  {ι κ : Type*} [Finite ι] {σ : ι → V → E} {D : ι → Set V} {A : ι → V → V →L[ℝ] E}
  {C S : Set E}

/-- **Every direction off a kept face's tangent plane has an outward end.** -/
theorem Arrangement.pointsOut (hA : Arrangement σ D A C)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k) {j : ι} {u : V}
    (hu : u ∈ D j) (huC : σ j u ∉ C) (hf : σ j u ∈ frontier S) {ν : E}
    (hν : ∀ w, A j u w ≠ ν) : PointsOut S (σ j u) ν ∨ PointsOut S (σ j u) (-ν) := by
  obtain ⟨ρ, r, hρ, hr, hT⟩ := hA.exists_twoSided hdim hu huC hν
  have h0 : σ j u ∈ (fun q : V × ℝ => σ j q.1 + q.2 • ν) ''
      (Metric.ball u ρ ×ˢ Ioo (-r) r) :=
    ⟨(u, 0), ⟨Metric.mem_ball_self hρ, by linarith, hr⟩, by simp⟩
  have hp : ∀ s, 0 < s → s < r → σ j u + s • ν ∈ (fun q : V × ℝ => σ j q.1 + q.2 • ν) ''
      (Metric.ball u ρ ×ˢ Ioo (0 : ℝ) r) := fun s h1 h2 =>
    ⟨(u, s), ⟨Metric.mem_ball_self hρ, h1, h2⟩, rfl⟩
  have hm : ∀ s, 0 < s → s < r → σ j u - s • ν ∈ (fun q : V × ℝ => σ j q.1 + q.2 • ν) ''
      (Metric.ball u ρ ×ˢ Ioo (-r) (0 : ℝ)) := fun s h1 h2 =>
    ⟨(u, -s), ⟨Metric.mem_ball_self hρ, by linarith, by linarith⟩, by simp [sub_eq_add_neg]⟩
  rcases hT.sides_of_mem_frontier hS hreg hcand hf h0 with ⟨hin, hout⟩ | ⟨hin, hout⟩
  · refine Or.inr (eventually_of_forall_small hr fun s h1 h2 => ?_)
    rw [smul_neg, sub_neg_eq_add, ← sub_eq_add_neg]
    exact ⟨Set.disjoint_left.1 hout (hm s h1 h2), hin (hp s h1 h2)⟩
  · exact Or.inl (eventually_of_forall_small hr fun s h1 h2 =>
      ⟨Set.disjoint_left.1 hout (hp s h1 h2), hin (hm s h1 h2)⟩)

omit [FiniteDimensional ℝ V] [FiniteDimensional ℝ E] [Finite ι] in
/-- **The parameters off the cuts are open.** With a closed cut set, what it leaves of a
patch's parameters is an open set, so its connected components are open: they are the
regions the trim decides. -/
theorem Arrangement.isOpen_uncut (hA : Arrangement σ D A C) (hC : IsClosed C) (j : ι) :
    IsOpen (D j \ σ j ⁻¹' C) := by
  have hsub : D j \ σ j ⁻¹' C ⊆ interior (D j) := fun u hu => by
    by_contra hno
    exact hu.2 (hA.border j ⟨u, ⟨hu.1, hno⟩, rfl⟩)
  have heq : D j \ σ j ⁻¹' C = interior (D j) ∩ σ j ⁻¹' Cᶜ :=
    Subset.antisymm (fun u hu => ⟨hsub hu, hu.2⟩) fun u hu => ⟨interior_subset hu.1, hu.2⟩
  rw [heq]
  exact ((hA.continuousOn j).mono interior_subset).isOpen_inter_preimage isOpen_interior
    hC.isOpen_compl

/-- The faces the trim has to decide: each patch over each of its regions. -/
def faceOf (σ : ι → V → E) (Q : ι → κ → Set V) (p : ι × κ) : Face V E := ⟨σ p.1, Q p.1 p.2⟩

/-- **The trim gives a boundary representation.** Let the candidates of a solid be finitely
many patches with a cut set, cut off it into finitely many open connected regions, no two of
one patch overlapping. If the cuts hide no boundary, the faces that have a point on the
boundary are a boundary representation of the solid. -/
theorem Arrangement.isBRep (hA : Arrangement σ D A C)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k) [Finite κ]
    (Q : ι → κ → Set V) (hQ : ∀ j, D j \ σ j ⁻¹' C = ⋃ a, Q j a)
    (hQc : ∀ j a, IsPreconnected (Q j a)) (hQo : ∀ j a, IsOpen (Q j a))
    (hQd : ∀ j a b, a ≠ b → Disjoint (Q j a) (Q j b))
    (hthin : frontier S ⊆ closure (frontier S \ C)) :
    IsBRep (faceOf σ Q '' {p : ι × κ | ∃ u ∈ Q p.1 p.2, σ p.1 u ∈ frontier S}) C S := by
  have hQsub : ∀ j a, Q j a ⊆ D j \ σ j ⁻¹' C := fun j a => by
    rw [hQ j]
    exact subset_iUnion (Q j) a
  have hcl : ∀ j a, closure (Q j a) ⊆ D j := fun j a =>
    closure_minimal (fun u hu => (hQsub j a hu).1) (hA.compact j).isClosed
  refine ⟨(Set.toFinite _).image _, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩
  · have h := hA.trim hdim hS hreg hcand Q hQ hQc
    have hfin : ({p : ι × κ | ∃ u ∈ Q p.1 p.2, σ p.1 u ∈ frontier S}).Finite := Set.toFinite _
    rw [Set.biUnion_image]
    calc frontier S
        = closure (⋃ p ∈ {p : ι × κ | ∃ u ∈ Q p.1 p.2, σ p.1 u ∈ frontier S},
            σ p.1 '' Q p.1 p.2) := frontier_eq_closure_of_trim h hthin
      _ = ⋃ p ∈ {p : ι × κ | ∃ u ∈ Q p.1 p.2, σ p.1 u ∈ frontier S},
            closure (σ p.1 '' Q p.1 p.2) := hfin.closure_biUnion _
      _ = ⋃ p ∈ {p : ι × κ | ∃ u ∈ Q p.1 p.2, σ p.1 u ∈ frontier S},
            σ p.1 '' closure (Q p.1 p.2) :=
          iUnion₂_congr fun p _ => hA.closure_face fun u hu => (hQsub p.1 p.2 hu).1
  · rintro _ ⟨p, -, rfl⟩
    exact hQo p.1 p.2
  · rintro _ ⟨p, ⟨u, hu, -⟩, rfl⟩
    exact ⟨⟨u, hu⟩, hQc p.1 p.2⟩
  · rintro _ ⟨p, -, rfl⟩
    exact (hA.compact p.1).of_isClosed_subset isClosed_closure (hcl p.1 p.2)
  · rintro _ ⟨p, -, rfl⟩
    exact (hA.continuousOn p.1).mono (hcl p.1 p.2)
  · rintro _ ⟨p, -, rfl⟩ u hu w hw he
    by_contra hne
    exact (hQsub p.1 p.2 hu).2
      (hA.twice p.1 u (hQsub p.1 p.2 hu).1 w (hQsub p.1 p.2 hw).1 hne he)
  · rintro _ ⟨p, -, rfl⟩ u hu
    exact ⟨A p.1 u, hA.regular p.1 u (hQsub p.1 p.2 hu).1 (hQsub p.1 p.2 hu).2⟩
  · rintro _ ⟨p, -, rfl⟩ _ ⟨u, ⟨hu, hno⟩, rfl⟩
    by_contra hC
    have hmem : u ∈ ⋃ a, Q p.1 a := by
      rw [← hQ p.1]
      exact ⟨hcl p.1 p.2 hu, hC⟩
    obtain ⟨b, hb⟩ := mem_iUnion.1 hmem
    have hne : p.2 ≠ b := fun h => hno (by
      show u ∈ Q p.1 p.2
      rw [h]
      exact hb)
    obtain ⟨w, hwb, hwa⟩ := mem_closure_iff.1 hu _ (hQo p.1 b) hb
    exact Set.disjoint_left.1 (hQd p.1 p.2 b hne) hwa hwb
  · rintro _ ⟨p, -, rfl⟩
    rw [Set.disjoint_left]
    rintro _ ⟨u, hu, rfl⟩
    exact (hQsub p.1 p.2 hu).2
  · rintro _ ⟨p, -, rfl⟩ _ ⟨q, -, rfl⟩ hne
    rw [Set.disjoint_left]
    rintro _ ⟨u, hu, rfl⟩ ⟨w, hw, he⟩
    obtain ⟨j, a⟩ := p
    obtain ⟨k, b⟩ := q
    have he' : σ k w = σ j u := he
    have hu1 := hQsub j a hu
    have hw1 := hQsub k b hw
    by_cases hjk : j = k
    · subst hjk
      by_cases huw : u = w
      · subst huw
        by_cases hab : a = b
        · exact hne (by rw [hab])
        · exact Set.disjoint_left.1 (hQd j a b hab) hu hw
      · exact hu1.2 (hA.twice j u hu1.1 w hw1.1 huw he'.symm)
    · exact hu1.2 (hA.cross j k hjk ⟨⟨u, hu1.1, rfl⟩, w, hw1.1, he'⟩)
  · rintro _ ⟨p, ⟨w, hw, hwf⟩, rfl⟩ u hu A' hA' ν hν
    have hu1 := hQsub p.1 p.2 hu
    have hf : σ p.1 u ∈ frontier S := by
      rcases hA.face_subset_frontier_or_disjoint hdim hS hreg hcand (hQc p.1 p.2)
        (hQsub p.1 p.2) with h | h
      · exact h ⟨u, hu, rfl⟩
      · exact absurd hwf (Set.disjoint_left.1 h ⟨w, hw, rfl⟩)
    have heq : A' = A p.1 u :=
      hA'.hasFDerivAt.unique (hA.regular p.1 u hu1.1 hu1.2).1.hasFDerivAt
    exact hA.pointsOut hdim hS hreg hcand hu1.1 hu1.2 hf (by rw [← heq]; exact hν)

/-- A face has a point on the boundary exactly when two probes say so. -/
theorem Arrangement.kept_iff_probes (hA : Arrangement σ D A C)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k) {j : ι}
    {R : Set V} (hR : IsPreconnected R) (hRsub : R ⊆ D j \ σ j ⁻¹' C) {u : V} {ν : E}
    (hu : u ∈ R) (hν : ∀ w, A j u w ≠ ν) :
    (∃ w ∈ R, σ j w ∈ frontier S) ↔
      ∃ᶠ s in 𝓝[>] (0 : ℝ), (σ j u + s • ν ∈ S ↔ σ j u - s • ν ∉ S) := by
  have hup := hRsub hu
  obtain ⟨ρ, r, hρ, hr, hT⟩ := hA.exists_twoSided hdim hup.1 hup.2 hν
  have hxM : σ j u ∈ ⋃ k, σ k '' D k := mem_iUnion.2 ⟨j, u, hup.1, rfl⟩
  have hev : ∀ᶠ s in 𝓝[>] (0 : ℝ), (σ j u ∈ frontier S ↔
      (σ j u + s • ν ∈ S ↔ σ j u - s • ν ∉ S)) :=
    eventually_of_forall_small hr fun s h1 h2 =>
      hT.mem_frontier_iff hS hreg hcand
        ⟨hxM, (u, 0), ⟨Metric.mem_ball_self hρ, by linarith, hr⟩, by simp⟩
        ⟨(u, s), ⟨Metric.mem_ball_self hρ, h1, h2⟩, rfl⟩
        ⟨(u, -s), ⟨Metric.mem_ball_self hρ, by linarith, by linarith⟩,
          by simp [sub_eq_add_neg]⟩
  constructor
  · rintro ⟨w, hw, hwf⟩
    rcases hA.face_subset_frontier_or_disjoint hdim hS hreg hcand hR hRsub with h | h
    · exact (hev.mono fun s hs => hs.1 (h ⟨u, hu, rfl⟩)).frequently
    · exact absurd hwf (Set.disjoint_left.1 h ⟨w, hw, rfl⟩)
  · intro hfreq
    obtain ⟨s, hpar, hiff⟩ := (hfreq.and_eventually hev).exists
    exact ⟨u, hu, hiff.2 hpar⟩

variable [MeasurableSpace V] [BorelSpace V] (μ : Measure V) [μ.IsAddHaarMeasure]

/-- **The boundary representation, decided by probes.** As `Arrangement.isBRep`, with the
two conditions a program can meet: the cuts take no area from any patch, and a face is kept
when, of two probes a small step from one of its points, the solid holds exactly one. -/
theorem Arrangement.isBRep_probes (hA : Arrangement σ D A C)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k) [Finite κ]
    (Q : ι → κ → Set V) (hQ : ∀ j, D j \ σ j ⁻¹' C = ⋃ a, Q j a)
    (hQc : ∀ j a, IsPreconnected (Q j a)) (hQo : ∀ j a, IsOpen (Q j a))
    (hQd : ∀ j a b, a ≠ b → Disjoint (Q j a) (Q j b))
    (hd : ∀ j, DifferentiableOn ℝ (σ j) (D j ∩ σ j ⁻¹' C))
    (h0 : ∀ j, μ (D j ∩ σ j ⁻¹' C) = 0) (u : ι × κ → V) (ν : ι × κ → E)
    (hu : ∀ p, u p ∈ Q p.1 p.2) (hν : ∀ p w, A p.1 (u p) w ≠ ν p) :
    IsBRep (faceOf σ Q '' {p : ι × κ | ∃ᶠ s in 𝓝[>] (0 : ℝ),
      (σ p.1 (u p) + s • ν p ∈ S ↔ σ p.1 (u p) - s • ν p ∉ S)}) C S := by
  have h := hA.isBRep hdim hS hreg hcand Q hQ hQc hQo hQd
    (frontier_subset_closure_sdiff_of_null μ hdim hS hreg σ D hcand hd h0)
  have heq : {p : ι × κ | ∃ u ∈ Q p.1 p.2, σ p.1 u ∈ frontier S} =
      {p : ι × κ | ∃ᶠ s in 𝓝[>] (0 : ℝ),
        (σ p.1 (u p) + s • ν p ∈ S ↔ σ p.1 (u p) - s • ν p ∉ S)} := by
    ext p
    exact hA.kept_iff_probes hdim hS hreg hcand (hQc p.1 p.2)
      (by rw [hQ p.1]; exact subset_iUnion (Q p.1) p.2) (hu p) (hν p)
  rwa [heq] at h

/-- **The boundary representation, decided by two membership tests per face.** Each face's
probes step out by a stated length, and their paths meet no candidate on the way. -/
theorem Arrangement.isBRep_steps (hA : Arrangement σ D A C)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k) [Finite κ]
    (Q : ι → κ → Set V) (hQ : ∀ j, D j \ σ j ⁻¹' C = ⋃ a, Q j a)
    (hQc : ∀ j a, IsPreconnected (Q j a)) (hQo : ∀ j a, IsOpen (Q j a))
    (hQd : ∀ j a b, a ≠ b → Disjoint (Q j a) (Q j b))
    (hd : ∀ j, DifferentiableOn ℝ (σ j) (D j ∩ σ j ⁻¹' C))
    (h0 : ∀ j, μ (D j ∩ σ j ⁻¹' C) = 0) (u : ι × κ → V) (ν : ι × κ → E)
    (hu : ∀ p, u p ∈ Q p.1 p.2) (hν : ∀ p w, A p.1 (u p) w ≠ ν p) (r : ι × κ → ℝ)
    (hr : ∀ p, 0 < r p)
    (hp : ∀ p, ∀ s ∈ Ioc (0 : ℝ) (r p), σ p.1 (u p) + s • ν p ∉ ⋃ k, σ k '' D k)
    (hm : ∀ p, ∀ s ∈ Ioc (0 : ℝ) (r p), σ p.1 (u p) - s • ν p ∉ ⋃ k, σ k '' D k) :
    IsBRep (faceOf σ Q '' {p : ι × κ |
      (σ p.1 (u p) + r p • ν p ∈ S ↔ σ p.1 (u p) - r p • ν p ∉ S)}) C S := by
  have h := hA.isBRep_probes μ hdim hS hreg hcand Q hQ hQc hQo hQd hd h0 u ν hu hν
  have heq : {p : ι × κ | ∃ᶠ s in 𝓝[>] (0 : ℝ),
      (σ p.1 (u p) + s • ν p ∈ S ↔ σ p.1 (u p) - s • ν p ∉ S)} =
      {p : ι × κ | (σ p.1 (u p) + r p • ν p ∈ S ↔ σ p.1 (u p) - r p • ν p ∉ S)} := by
    ext p
    exact frequently_probes_iff_of_clear hcand _ _ (hr p) (hp p) (hm p)
  rwa [heq] at h

omit [MeasurableSpace V] [BorelSpace V] in
/-- **A clear step always exists.** At a point of a patch off the cuts, any direction off the
tangent plane has a length within which neither probe's path meets a candidate. -/
theorem Arrangement.exists_clear_step (hA : Arrangement σ D A C)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) {j : ι} {u : V} (hu : u ∈ D j)
    (huC : σ j u ∉ C) {ν : E} (hν : ∀ w, A j u w ≠ ν) :
    ∃ r > 0, ∀ s ∈ Ioc (0 : ℝ) r,
      σ j u + s • ν ∉ ⋃ k, σ k '' D k ∧ σ j u - s • ν ∉ ⋃ k, σ k '' D k := by
  obtain ⟨ρ, r, hρ, hr, hT⟩ := hA.exists_twoSided hdim hu huC hν
  refine ⟨r / 2, by linarith, fun s hs => ?_⟩
  have h1 : (0 : ℝ) < s := hs.1
  have h2 : s ≤ r / 2 := hs.2
  exact ⟨(hT.pos_subset ⟨(u, s), ⟨Metric.mem_ball_self hρ, h1, by linarith⟩, rfl⟩).2,
    (hT.symm.pos_subset ⟨(u, -s), ⟨Metric.mem_ball_self hρ, by linarith, by linarith⟩,
      by simp [sub_eq_add_neg]⟩).2⟩

/-! ### The sweep of a solid, from faces and motion to faces -/

/-- The candidate sheets of a sweep. A face `τ` over `K` is carried by the motion `M`: the
face at the start, the face at the end, the tracks of its border, and its envelope. -/
noncomputable def sweepSheets {U : Type*} [NormedAddCommGroup U] [NormedSpace ℝ U] (M : ℝ → E → E)
    (τ : U → E) (K : Set U) : Set E :=
  (fun p : U × ℝ => M p.2 (τ p.1)) '' (K ×ˢ ({0} : Set ℝ)) ∪
    (fun p : U × ℝ => M p.2 (τ p.1)) '' (K ×ˢ ({1} : Set ℝ)) ∪
    (fun p : U × ℝ => M p.2 (τ p.1)) '' (frontier K ×ˢ Icc (0 : ℝ) 1) ∪
    (fun p : U × ℝ => M p.2 (τ p.1)) ''
      criticalSet (fun p : U × ℝ => M p.2 (τ p.1)) (K ×ˢ Icc (0 : ℝ) 1)

/-- **The swept solid's boundary representation.** A solid `B`, closed and the closure of its
interior, is bounded by finitely many faces `τ i` over compact regions `K i`; a continuous
motion `M`, with way back `ψ`, carries it through the instants `[0, 1]`. Let patches `σ` with
a cut set `C` be an arrangement that holds the sheets of every face: its places at the two
ends, its border's tracks, its envelope. Let the cuts take no area from any patch and leave
finitely many regions. Keep a patch over a region when, of two probes a clear step to either
side of one of its points, the body reaches exactly one at some instant. The kept faces are
a boundary representation of the sweep. -/
theorem sweep_isBRep [Finite κ] {U ιB : Type*} [NormedAddCommGroup U] [NormedSpace ℝ U]
    [CompleteSpace U] {B : Set E} {ψ M : ℝ → E → E} {τ : ιB → U → E} {K : ιB → Set U}
    (hB : IsClosed B) (hreg : B ⊆ closure (interior B))
    (hψ : Continuous fun p : E × ℝ => ψ p.2 p.1) (hopen : ∀ t, IsOpenMap (ψ t))
    (hMψ : ∀ t x, M t (ψ t x) = x) (hψM : ∀ t y, ψ t (M t y) = y)
    (hfaces : frontier B ⊆ ⋃ i, τ i '' K i) (hsub : ∀ i, τ i '' K i ⊆ B)
    (hK : ∀ i, IsCompact (K i))
    (hΦ : ∀ i, ContinuousOn (fun p : U × ℝ => M p.2 (τ i p.1)) (K i ×ˢ Icc (0 : ℝ) 1))
    (hA : Arrangement σ D A C) (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E)
    (hsheets : ∀ i, sweepSheets M (τ i) (K i) ⊆ ⋃ k, σ k '' D k)
    (Q : ι → κ → Set V) (hQ : ∀ j, D j \ σ j ⁻¹' C = ⋃ a, Q j a)
    (hQc : ∀ j a, IsPreconnected (Q j a)) (hQo : ∀ j a, IsOpen (Q j a))
    (hQd : ∀ j a b, a ≠ b → Disjoint (Q j a) (Q j b))
    (hd : ∀ j, DifferentiableOn ℝ (σ j) (D j ∩ σ j ⁻¹' C))
    (h0 : ∀ j, μ (D j ∩ σ j ⁻¹' C) = 0) (u : ι × κ → V) (ν : ι × κ → E)
    (hu : ∀ p, u p ∈ Q p.1 p.2) (hν : ∀ p w, A p.1 (u p) w ≠ ν p) (r : ι × κ → ℝ)
    (hr : ∀ p, 0 < r p)
    (hp : ∀ p, ∀ s ∈ Ioc (0 : ℝ) (r p), σ p.1 (u p) + s • ν p ∉ ⋃ k, σ k '' D k)
    (hm : ∀ p, ∀ s ∈ Ioc (0 : ℝ) (r p), σ p.1 (u p) - s • ν p ∉ ⋃ k, σ k '' D k) :
    IsBRep (faceOf σ Q '' {p : ι × κ |
      ((∃ t ∈ Icc (0 : ℝ) 1, ψ t (σ p.1 (u p) + r p • ν p) ∈ B) ↔
        ¬ ∃ t ∈ Icc (0 : ℝ) 1, ψ t (σ p.1 (u p) - r p • ν p) ∈ B)}) C (sweep B ψ) := by
  have hcand : frontier (sweep B ψ) ⊆ ⋃ k, σ k '' D k :=
    (frontier_sweep_faces hB hψ hMψ hψM hfaces hsub hK hΦ).trans (iUnion_subset hsheets)
  exact hA.isBRep_steps μ hdim (isClosed_sweep hB hψ)
    (closure_interior_sweep hB hreg hψ hopen).superset hcand Q hQ hQc hQo hQd hd h0 u ν hu hν r
    hr hp hm

end Assemble

end BRep
