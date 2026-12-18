/-
The trim by sheets. A solid's boundary is known to lie on a set of candidate surfaces. Where
those surfaces form a single two-sided sheet, the boundary takes all of the sheet or none of
it, and two probes, one on each side, tell which: the sheet is boundary exactly when one
probe is in the solid and the other is not. So the candidates are cut only where they are
not a single sheet, and each connected piece is kept or dropped whole. Nothing here uses a
derivative: a sheet may bend at an edge, and the solid may have edges and corners.
-/
import BRep.Motion

namespace BRep

open Set Topology Filter

section Sheet

variable {X : Type*} [TopologicalSpace X] {S M U Up Um : Set X}

/-- `U` is a window in which the candidate set `M` is a single two-sided sheet: what is left
of `U` off `M` is two connected sides, and every point of `M` in `U` is a limit of both. -/
structure TwoSided (M U Up Um : Set X) : Prop where
  isOpen : IsOpen U
  split : U \ M = Up ∪ Um
  pos : IsPreconnected Up
  neg : IsPreconnected Um
  closure_pos : M ∩ U ⊆ closure Up
  closure_neg : M ∩ U ⊆ closure Um

/-- The candidate set `M` is a single two-sided sheet at `x`. -/
def IsSheetAt (M : Set X) (x : X) : Prop :=
  ∃ U Up Um : Set X, x ∈ U ∧ TwoSided M U Up Um

theorem TwoSided.symm (h : TwoSided M U Up Um) : TwoSided M U Um Up :=
  ⟨h.isOpen, by rw [h.split, union_comm], h.neg, h.pos, h.closure_neg, h.closure_pos⟩

theorem TwoSided.pos_subset (h : TwoSided M U Up Um) : Up ⊆ U \ M := by
  rw [h.split]
  exact subset_union_left

/-- Each side of a sheet is wholly inside the solid or wholly outside it. -/
theorem TwoSided.side_inside_or_outside (h : TwoSided M U Up Um) (hM : frontier S ⊆ M) :
    Up ⊆ interior S ∨ Disjoint Up (closure S) := by
  refine piece_subset_interior_or_disjoint_closure h.pos ?_
  rw [Set.disjoint_left]
  intro y hy hy'
  exact (h.pos_subset hy).2 (hM hy')

/-- Both sides inside: the whole window is in the solid. -/
theorem TwoSided.subset_of_inside (h : TwoSided M U Up Um) (hS : IsClosed S)
    (hp : Up ⊆ interior S) (hm : Um ⊆ interior S) : U ⊆ S := by
  intro y hy
  by_cases hyM : y ∈ M
  · have h1 : y ∈ closure Up := h.closure_pos ⟨hyM, hy⟩
    exact hS.closure_subset (closure_mono (hp.trans interior_subset) h1)
  · have h1 : y ∈ Up ∪ Um := by
      rw [← h.split]
      exact ⟨hy, hyM⟩
    rcases h1 with h1 | h1
    · exact interior_subset (hp h1)
    · exact interior_subset (hm h1)

/-- Both sides outside: a solid that is the closure of its interior has no point in the
window. -/
theorem TwoSided.disjoint_of_outside (h : TwoSided M U Up Um)
    (hreg : S ⊆ closure (interior S)) (hp : Disjoint Up (closure S))
    (hm : Disjoint Um (closure S)) : Disjoint U S := by
  rw [Set.disjoint_left]
  intro x hxU hxS
  obtain ⟨y, hyU, hyi⟩ := mem_closure_iff.1 (hreg hxS) U h.isOpen hxU
  have hyS : y ∈ closure S := subset_closure (interior_subset hyi)
  by_cases hyM : y ∈ M
  · obtain ⟨z, hzi, hzU⟩ :=
      mem_closure_iff.1 (h.closure_pos ⟨hyM, hyU⟩) (interior S) isOpen_interior hyi
    exact Set.disjoint_left.1 hp hzU (subset_closure (interior_subset hzi))
  · have h1 : y ∈ Up ∪ Um := by
      rw [← h.split]
      exact ⟨hyU, hyM⟩
    rcases h1 with h1 | h1
    · exact Set.disjoint_left.1 hp h1 hyS
    · exact Set.disjoint_left.1 hm h1 hyS

/-- One side inside and one outside: the sheet in the window is the solid's boundary. -/
theorem TwoSided.subset_frontier_of_mixed (h : TwoSided M U Up Um) (hp : Up ⊆ interior S)
    (hm : Disjoint Um (closure S)) : M ∩ U ⊆ frontier S := by
  intro y hy
  rw [frontier_eq_closure_inter_closure]
  refine ⟨closure_mono (hp.trans interior_subset) (h.closure_pos hy), ?_⟩
  refine closure_mono ?_ (h.closure_neg hy)
  intro z hz hzS
  exact Set.disjoint_left.1 hm hz (subset_closure hzS)

/-- **The parity rule.** A point of a sheet is on the solid's boundary exactly when, of two
probes, one on each side of the sheet, one is in the solid and the other is not. -/
theorem TwoSided.mem_frontier_iff (h : TwoSided M U Up Um) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hM : frontier S ⊆ M) {x yp ym : X} (hx : x ∈ M ∩ U)
    (hyp : yp ∈ Up) (hym : ym ∈ Um) : x ∈ frontier S ↔ (yp ∈ S ↔ ym ∉ S) := by
  rcases h.side_inside_or_outside hM with hp | hp <;>
    rcases h.symm.side_inside_or_outside hM with hm | hm
  · have hxi : x ∈ interior S :=
      interior_maximal (h.subset_of_inside hS hp hm) h.isOpen hx.2
    constructor
    · intro hxf
      exact absurd hxi (show x ∈ closure S \ interior S from hxf).2
    · intro hiff
      exact absurd (interior_subset (hm hym)) (hiff.1 (interior_subset (hp hyp)))
  · constructor
    · intro _
      exact ⟨fun _ hymS => Set.disjoint_left.1 hm hym (subset_closure hymS),
        fun _ => interior_subset (hp hyp)⟩
    · intro _
      exact h.subset_frontier_of_mixed hp hm hx
  · constructor
    · intro _
      exact ⟨fun hypS => absurd (subset_closure hypS) (Set.disjoint_left.1 hp hyp),
        fun hymS => absurd (interior_subset (hm hym)) hymS⟩
    · intro _
      exact h.symm.subset_frontier_of_mixed hm hp hx
  · have hd := h.disjoint_of_outside hreg hp hm
    constructor
    · intro hxf
      exact absurd (hS.closure_subset (frontier_subset_closure hxf))
        (Set.disjoint_left.1 hd hx.2)
    · intro hiff
      have h1 : yp ∉ S := fun hypS => Set.disjoint_left.1 hp hyp (subset_closure hypS)
      have h2 : ym ∉ S := fun hymS => Set.disjoint_left.1 hm hym (subset_closure hymS)
      exact absurd (hiff.2 h2) h1

/-- Where the solid's boundary reaches a sheet, it takes the whole sheet in the window. -/
theorem TwoSided.subset_frontier (h : TwoSided M U Up Um) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hM : frontier S ⊆ M) {x : X} (hx : x ∈ frontier S)
    (hxU : x ∈ U) : M ∩ U ⊆ frontier S := by
  rcases h.side_inside_or_outside hM with hp | hp <;>
    rcases h.symm.side_inside_or_outside hM with hm | hm
  · exact absurd (interior_maximal (h.subset_of_inside hS hp hm) h.isOpen hxU)
      (show x ∈ closure S \ interior S from hx).2
  · exact h.subset_frontier_of_mixed hp hm
  · exact h.symm.subset_frontier_of_mixed hm hp
  · exact absurd (hS.closure_subset (frontier_subset_closure hx))
      (Set.disjoint_left.1 (h.disjoint_of_outside hreg hp hm) hxU)

/-- **Which side is outside.** At a boundary point on a sheet, one side of the window lies
in the solid's interior and the other holds no point of the solid. This gives a kept face
its outward side. -/
theorem TwoSided.sides_of_mem_frontier (h : TwoSided M U Up Um) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hM : frontier S ⊆ M) {x : X} (hx : x ∈ frontier S)
    (hxU : x ∈ U) :
    (Up ⊆ interior S ∧ Disjoint Um S) ∨ (Um ⊆ interior S ∧ Disjoint Up S) := by
  rcases h.side_inside_or_outside hM with hp | hp <;>
    rcases h.symm.side_inside_or_outside hM with hm | hm
  · exact absurd (interior_maximal (h.subset_of_inside hS hp hm) h.isOpen hxU)
      (show x ∈ closure S \ interior S from hx).2
  · exact Or.inl ⟨hp, hm.mono_right subset_closure⟩
  · exact Or.inr ⟨hm, hp.mono_right subset_closure⟩
  · exact absurd (hS.closure_subset (frontier_subset_closure hx))
      (Set.disjoint_left.1 (h.disjoint_of_outside hreg hp hm) hxU)

/-- **One decision per piece, cut only where it shows.** A connected piece of the candidates
that is a single sheet at each of its points that is on the solid's boundary is wholly on the
boundary or wholly off it. Where the piece runs inside the solid it may cross other
candidates, or itself, with no cut. -/
theorem piece_subset_frontier_or_disjoint_of_shown (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hM : frontier S ⊆ M) {P : Set X}
    (hP : IsPreconnected P) (hPM : P ⊆ M)
    (hsheet : ∀ x ∈ P, x ∈ frontier S → IsSheetAt M x) :
    P ⊆ frontier S ∨ Disjoint P (frontier S) := by
  by_contra hcon
  rw [not_or] at hcon
  obtain ⟨h1, h2⟩ := hcon
  obtain ⟨a, haP, ha⟩ := not_subset.1 h1
  obtain ⟨b, hbP, hb⟩ := not_disjoint_iff.1 h2
  have hW : IsOpen (⋃₀ {U : Set X | IsOpen U ∧ M ∩ U ⊆ frontier S}) :=
    isOpen_sUnion fun U hU => hU.1
  have hV : IsOpen (frontier S)ᶜ := isClosed_frontier.isOpen_compl
  have hmem : ∀ y ∈ P, y ∈ frontier S →
      y ∈ ⋃₀ {U : Set X | IsOpen U ∧ M ∩ U ⊆ frontier S} := by
    intro y hy hyf
    obtain ⟨U, Up, Um, hyU, hU⟩ := hsheet y hy hyf
    exact mem_sUnion.2 ⟨U, ⟨hU.isOpen, hU.subset_frontier hS hreg hM hyf hyU⟩, hyU⟩
  have hcov : P ⊆ ⋃₀ {U : Set X | IsOpen U ∧ M ∩ U ⊆ frontier S} ∪ (frontier S)ᶜ := by
    intro y hy
    by_cases hyf : y ∈ frontier S
    · exact Or.inl (hmem y hy hyf)
    · exact Or.inr hyf
  obtain ⟨z, hzP, hzW, hzV⟩ :=
    hP _ _ hW hV hcov ⟨b, hbP, hmem b hbP hb⟩ ⟨a, haP, ha⟩
  obtain ⟨U, ⟨-, hU⟩, hzU⟩ := mem_sUnion.1 hzW
  exact hzV (hU ⟨hPM hzP, hzU⟩)

/-- **One decision per piece.** A connected piece of the candidates that is a single sheet at
each of its points is wholly on the solid's boundary or wholly off it. -/
theorem piece_subset_frontier_or_disjoint (hS : IsClosed S) (hreg : S ⊆ closure (interior S))
    (hM : frontier S ⊆ M) {P : Set X} (hP : IsPreconnected P) (hPM : P ⊆ M)
    (hsheet : ∀ x ∈ P, IsSheetAt M x) : P ⊆ frontier S ∨ Disjoint P (frontier S) :=
  piece_subset_frontier_or_disjoint_of_shown hS hreg hM hP hPM fun x hx _ => hsheet x hx

/-- **The trim by sheets, cut only where the cuts show.** The cut set need hold only those
points where the candidates are no single sheet that are on the solid's boundary. A crossing
inside the solid may be left uncut, so a search for crossings may throw away every pair of
patches it can prove to be buried there. Each piece is still decided whole, by two probes at
one of its points where the candidates are a sheet. -/
theorem trim_sheets_shown (hS : IsClosed S) (hreg : S ⊆ closure (interior S))
    (hM : frontier S ⊆ M) {ι : Type*} (C : Set X) (P U Up Um : ι → Set X)
    (hcover : frontier S \ C ⊆ ⋃ i, P i) (hPM : ∀ i, P i ⊆ M)
    (hP : ∀ i, IsPreconnected (P i))
    (hsheet : ∀ i, ∀ x ∈ P i, x ∈ frontier S → IsSheetAt M x) (x₀ yp ym : ι → X)
    (hx₀ : ∀ i, x₀ i ∈ P i) (hwin : ∀ i, TwoSided M (U i) (Up i) (Um i))
    (hx₀U : ∀ i, x₀ i ∈ U i) (hyp : ∀ i, yp i ∈ Up i) (hym : ∀ i, ym i ∈ Um i) :
    frontier S \ C = (⋃ i ∈ {i | yp i ∈ S ↔ ym i ∉ S}, P i) \ C := by
  have hdec : ∀ i, (yp i ∈ S ↔ ym i ∉ S) ↔ x₀ i ∈ frontier S := fun i =>
    ((hwin i).mem_frontier_iff hS hreg hM ⟨hPM i (hx₀ i), hx₀U i⟩ (hyp i) (hym i)).symm
  apply Subset.antisymm
  · rintro x ⟨hx, hxC⟩
    obtain ⟨i, hi⟩ := mem_iUnion.1 (hcover ⟨hx, hxC⟩)
    refine ⟨mem_iUnion₂.2 ⟨i, (hdec i).2 ?_, hi⟩, hxC⟩
    rcases piece_subset_frontier_or_disjoint_of_shown hS hreg hM (hP i) (hPM i) (hsheet i)
      with h | h
    · exact h (hx₀ i)
    · exact absurd hx (Set.disjoint_left.1 h hi)
  · rintro x ⟨hx, hxC⟩
    obtain ⟨i, hi, hxi⟩ := mem_iUnion₂.1 hx
    refine ⟨?_, hxC⟩
    rcases piece_subset_frontier_or_disjoint_of_shown hS hreg hM (hP i) (hPM i) (hsheet i)
      with h | h
    · exact h hxi
    · exact absurd ((hdec i).1 hi) (Set.disjoint_left.1 h (hx₀ i))

/-- **The trim by sheets.** Let the boundary of a solid, closed and the closure of its
interior, lie on the candidate set `M`. Cut `M` along a set `C` off which it is everywhere a
single two-sided sheet, into connected pieces. Then off `C` the boundary is exactly the
pieces that have one point on it. -/
theorem trim_sheets (hS : IsClosed S) (hreg : S ⊆ closure (interior S))
    (hM : frontier S ⊆ M) {ι : Type*} (C : Set X) (P : ι → Set X)
    (hcover : M \ C = ⋃ i, P i) (hP : ∀ i, IsPreconnected (P i))
    (hsheet : ∀ x ∈ M \ C, IsSheetAt M x) :
    frontier S \ C = ⋃ i ∈ {i | ∃ x ∈ P i, x ∈ frontier S}, P i := by
  have hsub : ∀ i, P i ⊆ M \ C := fun i => by
    rw [hcover]
    exact subset_iUnion P i
  apply Subset.antisymm
  · rintro x ⟨hx, hxC⟩
    have hxP : x ∈ ⋃ i, P i := by
      rw [← hcover]
      exact ⟨hM hx, hxC⟩
    obtain ⟨i, hi⟩ := mem_iUnion.1 hxP
    exact mem_iUnion₂.2 ⟨i, ⟨x, hi, hx⟩, hi⟩
  · intro x hx
    obtain ⟨i, ⟨x₀, hx₀, hx₀f⟩, hxi⟩ := mem_iUnion₂.1 hx
    rcases piece_subset_frontier_or_disjoint hS hreg hM (hP i)
        (fun y hy => (hsub i hy).1) (fun y hy => hsheet y (hsub i hy)) with h | h
    · exact ⟨h hxi, (hsub i hxi).2⟩
    · exact absurd hx₀f (Set.disjoint_left.1 h hx₀)

/-- **The whole boundary.** If the cut set is thin in the boundary (the boundary is the
closure of its part off the cuts), the boundary is the closure of the kept pieces. -/
theorem frontier_eq_closure_kept (hS : IsClosed S) (hreg : S ⊆ closure (interior S))
    (hM : frontier S ⊆ M) {ι : Type*} (C : Set X) (P : ι → Set X)
    (hcover : M \ C = ⋃ i, P i) (hP : ∀ i, IsPreconnected (P i))
    (hsheet : ∀ x ∈ M \ C, IsSheetAt M x) (hthin : frontier S ⊆ closure (frontier S \ C)) :
    frontier S = closure (⋃ i ∈ {i | ∃ x ∈ P i, x ∈ frontier S}, P i) := by
  rw [← trim_sheets hS hreg hM C P hcover hP hsheet]
  exact Subset.antisymm hthin (closure_minimal Set.sdiff_subset isClosed_frontier)

/-- **Two probes settle a piece.** At any one point of a piece take a window and a probe on
each side. The piece is on the boundary when exactly one probe is in the solid, and off the
boundary otherwise. -/
theorem piece_trim_two_probes (hS : IsClosed S) (hreg : S ⊆ closure (interior S))
    (hM : frontier S ⊆ M) {P : Set X} (hP : IsPreconnected P) (hPM : P ⊆ M)
    (hsheet : ∀ x ∈ P, IsSheetAt M x) {x₀ : X} (hx₀ : x₀ ∈ P) (h : TwoSided M U Up Um)
    (hx₀U : x₀ ∈ U) {yp ym : X} (hyp : yp ∈ Up) (hym : ym ∈ Um) :
    (P ⊆ frontier S ∧ (yp ∈ S ↔ ym ∉ S)) ∨
      (Disjoint P (frontier S) ∧ ¬ (yp ∈ S ↔ ym ∉ S)) := by
  have hiff := h.mem_frontier_iff hS hreg hM ⟨hPM hx₀, hx₀U⟩ hyp hym
  rcases piece_subset_frontier_or_disjoint hS hreg hM hP hPM hsheet with hin | hout
  · exact Or.inl ⟨hin, hiff.1 (hin hx₀)⟩
  · exact Or.inr ⟨hout, fun hc => Set.disjoint_left.1 hout hx₀ (hiff.2 hc)⟩

/-- **A chart gives a window.** Let a map, continuous on a box `W × (-r, r)` with `W`
connected, carry the box onto an open set, and carry exactly the box's middle slice into the
candidates. Then the image of the box is a window on the candidates, and its two sides are
the images of the box's two halves. -/
theorem twoSided_of_chart {Y : Type*} [TopologicalSpace Y] (φ : Y × ℝ → X) {W : Set Y}
    {r : ℝ} (hr : 0 < r) (hW : IsPreconnected W)
    (hφ : ContinuousOn φ (W ×ˢ Ioo (-r) r)) (hopen : IsOpen (φ '' (W ×ˢ Ioo (-r) r)))
    (hM : ∀ p ∈ W ×ˢ Ioo (-r) r, φ p ∈ M ↔ p.2 = 0) :
    TwoSided M (φ '' (W ×ˢ Ioo (-r) r)) (φ '' (W ×ˢ Ioo (0 : ℝ) r))
      (φ '' (W ×ˢ Ioo (-r) (0 : ℝ))) := by
  have hsubp : W ×ˢ Ioo (0 : ℝ) r ⊆ W ×ˢ Ioo (-r) r :=
    prod_mono Subset.rfl (Ioo_subset_Ioo (by linarith) le_rfl)
  have hsubm : W ×ˢ Ioo (-r) (0 : ℝ) ⊆ W ×ˢ Ioo (-r) r :=
    prod_mono Subset.rfl (Ioo_subset_Ioo le_rfl hr.le)
  refine ⟨hopen, ?_, ?_, ?_, ?_, ?_⟩
  · ext y
    constructor
    · rintro ⟨⟨p, hp, rfl⟩, hyM⟩
      have hne : p.2 ≠ 0 := fun h0 => hyM ((hM p hp).2 h0)
      rcases lt_or_gt_of_ne hne with hlt | hgt
      · exact Or.inr ⟨p, ⟨hp.1, hp.2.1, hlt⟩, rfl⟩
      · exact Or.inl ⟨p, ⟨hp.1, hgt, hp.2.2⟩, rfl⟩
    · rintro (⟨p, hp, rfl⟩ | ⟨p, hp, rfl⟩)
      · exact ⟨⟨p, hsubp hp, rfl⟩, fun hyM => hp.2.1.ne' ((hM p (hsubp hp)).1 hyM)⟩
      · exact ⟨⟨p, hsubm hp, rfl⟩, fun hyM => hp.2.2.ne ((hM p (hsubm hp)).1 hyM)⟩
  · exact (hW.prod isPreconnected_Ioo).image φ (hφ.mono hsubp)
  · exact (hW.prod isPreconnected_Ioo).image φ (hφ.mono hsubm)
  · rintro y ⟨hyM, p, hp, rfl⟩
    have h0 : p.2 = 0 := (hM p hp).1 hyM
    have hcl : p ∈ closure (W ×ˢ Ioo (0 : ℝ) r) := by
      rw [closure_prod_eq, closure_Ioo hr.ne]
      refine ⟨subset_closure hp.1, ?_⟩
      rw [h0]
      exact ⟨le_rfl, hr.le⟩
    exact ((hφ p hp).mono hsubp).mem_closure_image hcl
  · rintro y ⟨hyM, p, hp, rfl⟩
    have h0 : p.2 = 0 := (hM p hp).1 hyM
    have hcl : p ∈ closure (W ×ˢ Ioo (-r) (0 : ℝ)) := by
      rw [closure_prod_eq, closure_Ioo (by linarith : -r ≠ 0)]
      refine ⟨subset_closure hp.1, ?_⟩
      rw [h0]
      exact ⟨by linarith, le_rfl⟩
    exact ((hφ p hp).mono hsubm).mem_closure_image hcl

/-- **A chart makes a sheet.** Under the same hypotheses the candidates are a single
two-sided sheet at every point of the middle slice. -/
theorem isSheetAt_of_chart {Y : Type*} [TopologicalSpace Y] (φ : Y × ℝ → X) {W : Set Y}
    {r : ℝ} (hr : 0 < r) (hW : IsPreconnected W)
    (hφ : ContinuousOn φ (W ×ˢ Ioo (-r) r)) (hopen : IsOpen (φ '' (W ×ˢ Ioo (-r) r)))
    (hM : ∀ p ∈ W ×ˢ Ioo (-r) r, φ p ∈ M ↔ p.2 = 0) {q : Y} (hq : q ∈ W) :
    IsSheetAt M (φ (q, 0)) :=
  ⟨φ '' (W ×ˢ Ioo (-r) r), φ '' (W ×ˢ Ioo (0 : ℝ) r), φ '' (W ×ˢ Ioo (-r) (0 : ℝ)),
    ⟨(q, 0), ⟨hq, by linarith, hr⟩, rfl⟩, twoSided_of_chart φ hr hW hφ hopen hM⟩

/-- **The trim by sheets, decided by probes.** With the hypotheses of the trim by sheets,
give each piece one of its points, a window at that point, and a probe on each side. Then
off the cuts the boundary is exactly the pieces whose two probes are one in the solid and
one out. The test of a piece is membership of two points in the solid and nothing else. -/
theorem trim_sheets_probes (hS : IsClosed S) (hreg : S ⊆ closure (interior S))
    (hM : frontier S ⊆ M) {ι : Type*} (C : Set X) (P : ι → Set X)
    (hcover : M \ C = ⋃ i, P i) (hP : ∀ i, IsPreconnected (P i))
    (hsheet : ∀ x ∈ M \ C, IsSheetAt M x) (x : ι → X) (W Wp Wm : ι → Set X) (yp ym : ι → X)
    (hx : ∀ i, x i ∈ P i) (hxW : ∀ i, x i ∈ W i) (hW : ∀ i, TwoSided M (W i) (Wp i) (Wm i))
    (hyp : ∀ i, yp i ∈ Wp i) (hym : ∀ i, ym i ∈ Wm i) :
    frontier S \ C = ⋃ i ∈ {i | yp i ∈ S ↔ ym i ∉ S}, P i := by
  have hsub : ∀ i, P i ⊆ M \ C := fun i => by
    rw [hcover]
    exact subset_iUnion P i
  have hkept : {i | ∃ z ∈ P i, z ∈ frontier S} = {i | yp i ∈ S ↔ ym i ∉ S} := by
    ext i
    have hiff := (hW i).mem_frontier_iff hS hreg hM ⟨(hsub i (hx i)).1, hxW i⟩ (hyp i) (hym i)
    constructor
    · rintro ⟨z, hz, hzf⟩
      rcases piece_subset_frontier_or_disjoint hS hreg hM (hP i)
          (fun y hy => (hsub i hy).1) (fun y hy => hsheet y (hsub i hy)) with h | h
      · exact hiff.1 (h (hx i))
      · exact absurd hzf (Set.disjoint_left.1 h hz)
    · intro hpar
      exact ⟨x i, hx i, hiff.2 hpar⟩
  rw [trim_sheets hS hreg hM C P hcover hP hsheet, hkept]

/-- **A sheet stays a sheet under a change of coordinates.** -/
theorem IsSheetAt.image {X' : Type*} [TopologicalSpace X'] (e : X ≃ₜ X') {x : X}
    (h : IsSheetAt M x) : IsSheetAt (e '' M) (e x) := by
  obtain ⟨U, Up, Um, hxU, hU⟩ := h
  refine ⟨e '' U, e '' Up, e '' Um, mem_image_of_mem e hxU, e.isOpenMap _ hU.isOpen, ?_,
    hU.pos.image e e.continuous.continuousOn, hU.neg.image e e.continuous.continuousOn, ?_, ?_⟩
  · rw [← image_sdiff e.injective, hU.split, image_union]
  · rw [← image_inter e.injective, ← e.image_closure]
    exact image_mono hU.closure_pos
  · rw [← image_inter e.injective, ← e.image_closure]
    exact image_mono hU.closure_neg

/-- **A graph is a sheet.** Where the candidates are, within a band, the graph of a
continuous function over a connected open set, they are a single two-sided sheet. The
function need not be smooth. -/
theorem isSheetAt_of_graph {Y : Type*} [TopologicalSpace Y] {M : Set (Y × ℝ)} {f : Y → ℝ}
    {W : Set Y} {r : ℝ} (hr : 0 < r) (hW : IsPreconnected W) (hWo : IsOpen W)
    (hf : ContinuousOn f W)
    (hM : ∀ p : Y × ℝ, p.1 ∈ W → |p.2 - f p.1| < r → (p ∈ M ↔ p.2 = f p.1)) {q : Y}
    (hq : q ∈ W) : IsSheetAt M (q, f q) := by
  have hfst : ContinuousOn (fun p : Y × ℝ => f p.1) (W ×ˢ Ioo (-r) r) :=
    hf.comp continuousOn_fst (fun p (hp : p ∈ W ×ˢ Ioo (-r) r) => hp.1)
  have hφ : ContinuousOn (fun p : Y × ℝ => (p.1, f p.1 + p.2)) (W ×ˢ Ioo (-r) r) :=
    continuousOn_fst.prodMk (hfst.add continuousOn_snd)
  have himg : (fun p : Y × ℝ => (p.1, f p.1 + p.2)) '' (W ×ˢ Ioo (-r) r) =
      (W ×ˢ (univ : Set ℝ)) ∩ (fun p : Y × ℝ => p.2 - f p.1) ⁻¹' Ioo (-r) r := by
    ext ⟨a, b⟩
    constructor
    · rintro ⟨⟨q', s⟩, ⟨hq', hs⟩, heq⟩
      have ha : q' = a := congrArg Prod.fst heq
      have hb : f q' + s = b := congrArg Prod.snd heq
      subst ha
      refine ⟨⟨hq', mem_univ _⟩, ?_⟩
      show b - f q' ∈ Ioo (-r) r
      rw [← hb, add_sub_cancel_left]
      exact hs
    · rintro ⟨⟨ha, -⟩, hb⟩
      exact ⟨(a, b - f a), ⟨ha, hb⟩, Prod.ext rfl (by show f a + (b - f a) = b; ring)⟩
  have hopen : IsOpen ((fun p : Y × ℝ => (p.1, f p.1 + p.2)) '' (W ×ˢ Ioo (-r) r)) := by
    rw [himg]
    have hfst' : ContinuousOn (fun p : Y × ℝ => f p.1) (W ×ˢ (univ : Set ℝ)) :=
      hf.comp continuousOn_fst (fun p (hp : p ∈ W ×ˢ (univ : Set ℝ)) => hp.1)
    have hg : ContinuousOn (fun p : Y × ℝ => p.2 - f p.1) (W ×ˢ (univ : Set ℝ)) :=
      continuousOn_snd.sub hfst'
    exact hg.isOpen_inter_preimage (hWo.prod isOpen_univ) isOpen_Ioo
  have hMφ : ∀ p ∈ W ×ˢ Ioo (-r) r,
      (fun p : Y × ℝ => (p.1, f p.1 + p.2)) p ∈ M ↔ p.2 = 0 := by
    rintro ⟨q', s⟩ ⟨hq', hs⟩
    have habs : |(f q' + s) - f q'| < r := by
      rw [add_sub_cancel_left, abs_lt]
      exact hs
    refine (hM (q', f q' + s) hq' habs).trans ?_
    show f q' + s = f q' ↔ s = 0
    constructor <;> intro h <;> linarith
  have h := isSheetAt_of_chart (fun p : Y × ℝ => (p.1, f p.1 + p.2)) hr hW hφ hopen hMφ hq
  have h' : IsSheetAt M ((q, f q + 0) : Y × ℝ) := h
  rwa [add_zero] at h'

/-- **A sheet may bend.** The graph of the absolute value, two half-lines meeting at a right
angle, is a single two-sided sheet at its corner. -/
theorem isSheetAt_abs_graph :
    IsSheetAt {p : ℝ × ℝ | p.2 = |p.1|} ((0 : ℝ), (0 : ℝ)) := by
  have h := isSheetAt_of_graph (M := {p : ℝ × ℝ | p.2 = |p.1|}) (f := fun a : ℝ => |a|)
    (W := univ) one_pos isPreconnected_univ isOpen_univ continuous_abs.continuousOn
    (fun p _ _ => Iff.rfl) (q := (0 : ℝ)) (mem_univ _)
  have h' : IsSheetAt {p : ℝ × ℝ | p.2 = |p.1|} ((0 : ℝ), |(0 : ℝ)|) := h
  rwa [abs_zero] at h'

end Sheet

section Sweep

variable {E : Type*} [TopologicalSpace E] {B : Set E} {ψ : ℝ → E → E}

/-- **The trim of a swept solid by sheets.** Let a solid, closed and the closure of its
interior, be swept by a continuous motion of the whole space, and let the sweep's boundary
lie on the candidate set `M`. Cut `M` along a set `C` off which it is everywhere a single
two-sided sheet, into connected pieces. Then off `C` the sweep's boundary is exactly the
pieces that have one point on it. The solid may have edges and corners. -/
theorem trim_sweep_sheets (hB : IsClosed B) (hreg : B ⊆ closure (interior B))
    (hψ : Continuous fun p : E × ℝ => ψ p.2 p.1) (hopen : ∀ t, IsOpenMap (ψ t)) {M : Set E}
    (hM : frontier (sweep B ψ) ⊆ M) {ι : Type*} (C : Set E) (P : ι → Set E)
    (hcover : M \ C = ⋃ i, P i) (hP : ∀ i, IsPreconnected (P i))
    (hsheet : ∀ x ∈ M \ C, IsSheetAt M x) :
    frontier (sweep B ψ) \ C = ⋃ i ∈ {i | ∃ x ∈ P i, x ∈ frontier (sweep B ψ)}, P i :=
  trim_sheets (isClosed_sweep hB hψ) (closure_interior_sweep hB hreg hψ hopen).ge hM C P
    hcover hP hsheet

/-- **The trim of a swept solid, decided by probes.** The same, with the keep test stated
on the motion: a probe is in the sweep when the solid holds it at some instant. A piece is
kept exactly when the solid reaches one of its two probes and never the other. -/
theorem trim_sweep_sheets_probes (hB : IsClosed B) (hreg : B ⊆ closure (interior B))
    (hψ : Continuous fun p : E × ℝ => ψ p.2 p.1) (hopen : ∀ t, IsOpenMap (ψ t)) {M : Set E}
    (hM : frontier (sweep B ψ) ⊆ M) {ι : Type*} (C : Set E) (P : ι → Set E)
    (hcover : M \ C = ⋃ i, P i) (hP : ∀ i, IsPreconnected (P i))
    (hsheet : ∀ x ∈ M \ C, IsSheetAt M x) (x : ι → E) (W Wp Wm : ι → Set E) (yp ym : ι → E)
    (hx : ∀ i, x i ∈ P i) (hxW : ∀ i, x i ∈ W i) (hW : ∀ i, TwoSided M (W i) (Wp i) (Wm i))
    (hyp : ∀ i, yp i ∈ Wp i) (hym : ∀ i, ym i ∈ Wm i) :
    frontier (sweep B ψ) \ C =
      ⋃ i ∈ {i | (∃ t ∈ Icc (0 : ℝ) 1, ψ t (yp i) ∈ B) ↔
        ¬ ∃ t ∈ Icc (0 : ℝ) 1, ψ t (ym i) ∈ B}, P i :=
  trim_sheets_probes (isClosed_sweep hB hψ) (closure_interior_sweep hB hreg hψ hopen).ge hM C P
    hcover hP hsheet x W Wp Wm yp ym hx hxW hW hyp hym

end Sweep

section Boolean

variable {X : Type*} [TopologicalSpace X] {A B : Set X}

/-- **A Boolean union, trimmed by sheets.** The candidates are the two solids' boundaries
together. Where a face of one lies on a face of the other the two are one sheet, and the
parity rule keeps it exactly when the solids lie on the same side of it: coincident faces
need no rule of their own. -/
theorem union_trim_sheets (hA : IsClosed A) (hB : IsClosed B)
    (hrA : A ⊆ closure (interior A)) (hrB : B ⊆ closure (interior B)) {ι : Type*}
    (C : Set X) (P : ι → Set X) (hcover : (frontier A ∪ frontier B) \ C = ⋃ i, P i)
    (hP : ∀ i, IsPreconnected (P i))
    (hsheet : ∀ x ∈ (frontier A ∪ frontier B) \ C, IsSheetAt (frontier A ∪ frontier B) x) :
    frontier (A ∪ B) \ C = ⋃ i ∈ {i | ∃ x ∈ P i, x ∈ frontier (A ∪ B)}, P i :=
  trim_sheets (hA.union hB) (closure_interior_union hA hB hrA hrB).ge
    (fun _ hx => (frontier_union_subset_of_closed hA hB hx).elim (fun h => Or.inl h.1)
      fun h => Or.inr h.1)
    C P hcover hP hsheet

/-- **A Boolean difference, trimmed by sheets.** -/
theorem diff_trim_sheets (hA : IsClosed A) (hB : IsClosed B)
    (hrA : A ⊆ closure (interior A)) {ι : Type*} (C : Set X) (P : ι → Set X)
    (hcover : (frontier A ∪ frontier B) \ C = ⋃ i, P i) (hP : ∀ i, IsPreconnected (P i))
    (hsheet : ∀ x ∈ (frontier A ∪ frontier B) \ C, IsSheetAt (frontier A ∪ frontier B) x) :
    frontier (closure (A \ B)) \ C =
      ⋃ i ∈ {i | ∃ x ∈ P i, x ∈ frontier (closure (A \ B))}, P i :=
  trim_sheets isClosed_closure (closure_interior_closure_diff hB hrA).ge
    (fun _ hx => (frontier_closure_diff_subset hA hB hx).elim (fun h => Or.inl h.1)
      fun h => Or.inr h.1)
    C P hcover hP hsheet

/-- The boundary of the regularized intersection lies on the two boundaries. -/
theorem frontier_regularized_inter_subset (hA : IsClosed A) (hB : IsClosed B) :
    frontier (closure (interior A ∩ interior B)) ⊆ frontier A ∪ frontier B := by
  intro x hx
  have hx' : x ∈ closure (closure (interior A ∩ interior B)) \
      interior (closure (interior A ∩ interior B)) := hx
  have hxc : x ∈ closure (interior A ∩ interior B) := by
    have h := hx'.1
    rwa [closure_closure] at h
  have hxA : x ∈ A :=
    hA.closure_subset (closure_mono (inter_subset_left.trans interior_subset) hxc)
  have hxB : x ∈ B :=
    hB.closure_subset (closure_mono (inter_subset_right.trans interior_subset) hxc)
  by_cases hiA : x ∈ interior A
  · refine Or.inr ⟨subset_closure hxB, fun hiB => hx'.2 ?_⟩
    exact interior_maximal subset_closure (isOpen_interior.inter isOpen_interior) ⟨hiA, hiB⟩
  · exact Or.inl ⟨subset_closure hxA, hiA⟩

/-- **A Boolean intersection, trimmed by sheets.** The regularized intersection, which has no
stray sheet where the two solids only touch. -/
theorem inter_trim_sheets (hA : IsClosed A) (hB : IsClosed B) {ι : Type*} (C : Set X)
    (P : ι → Set X) (hcover : (frontier A ∪ frontier B) \ C = ⋃ i, P i)
    (hP : ∀ i, IsPreconnected (P i))
    (hsheet : ∀ x ∈ (frontier A ∪ frontier B) \ C, IsSheetAt (frontier A ∪ frontier B) x) :
    frontier (closure (interior A ∩ interior B)) \ C =
      ⋃ i ∈ {i | ∃ x ∈ P i, x ∈ frontier (closure (interior A ∩ interior B))}, P i :=
  trim_sheets isClosed_closure
    (closure_mono (interior_maximal subset_closure (isOpen_interior.inter isOpen_interior)))
    (frontier_regularized_inter_subset hA hB) C P hcover hP hsheet

end Boolean

section Regular

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [CompleteSpace V]
  [NormedAddCommGroup E] [NormedSpace ℝ E] {M : Set E}

/-- **A regular patch with nothing else near it has a window.** Let `Ψ` thicken a patch of
the candidates: `Ψ (u, 0)` runs over the patch and the last variable leads off it, with a
strict derivative at `(u₀, 0)` that is invertible (the patch is regular there, and the
direction is off its tangent plane). If near that point the candidates are the patch and
nothing else, the image of a small box about `(u₀, 0)` is a window, and its two sides are
the images of the box's two halves. -/
theorem exists_twoSided_of_regular_patch {Ψ : V × ℝ → E} {Ψ' : (V × ℝ) ≃L[ℝ] E} {u₀ : V}
    (hΨ : HasStrictFDerivAt Ψ (Ψ' : V × ℝ →L[ℝ] E) (u₀, 0))
    (hon : ∀ᶠ u in 𝓝 u₀, Ψ (u, 0) ∈ M)
    (honly : ∀ W ∈ 𝓝 u₀, ∃ N ∈ 𝓝 (Ψ (u₀, 0)), ∀ y ∈ M ∩ N, ∃ u ∈ W, Ψ (u, 0) = y) :
    ∃ ρ r : ℝ, 0 < ρ ∧ 0 < r ∧
      TwoSided M (Ψ '' (Metric.ball u₀ ρ ×ˢ Ioo (-r) r))
        (Ψ '' (Metric.ball u₀ ρ ×ˢ Ioo (0 : ℝ) r))
        (Ψ '' (Metric.ball u₀ ρ ×ˢ Ioo (-r) (0 : ℝ))) := by
  have hsrc : (hΨ.toOpenPartialHomeomorph Ψ).source ∈ 𝓝 ((u₀, (0 : ℝ)) : V × ℝ) :=
    (hΨ.toOpenPartialHomeomorph Ψ).open_source.mem_nhds hΨ.mem_toOpenPartialHomeomorph_source
  obtain ⟨W₂, hW₂, J₂, hJ₂, h₂⟩ := mem_nhds_prod_iff.1 hsrc
  obtain ⟨N, hN, hNM⟩ := honly (W₂ ∩ {u | Ψ (u, 0) ∈ M}) (inter_mem hW₂ hon)
  have hpre : Ψ ⁻¹' N ∈ 𝓝 ((u₀, (0 : ℝ)) : V × ℝ) := hΨ.continuousAt.preimage_mem_nhds hN
  obtain ⟨W₃, hW₃, J₃, hJ₃, h₃⟩ := mem_nhds_prod_iff.1 hpre
  obtain ⟨ρ, hρ, hball⟩ := Metric.mem_nhds_iff.1 (inter_mem (inter_mem hW₂ hon) hW₃)
  obtain ⟨r, hr, hI⟩ := Metric.mem_nhds_iff.1 (inter_mem hJ₂ hJ₃)
  have hI' : Ioo (-r) r ⊆ J₂ ∩ J₃ := by
    have h := Real.ball_eq_Ioo (0 : ℝ) r
    rw [zero_sub, zero_add] at h
    rw [← h]
    exact hI
  have hboxsrc : Metric.ball u₀ ρ ×ˢ Ioo (-r) r ⊆ (hΨ.toOpenPartialHomeomorph Ψ).source :=
    fun p hp => h₂ ⟨(hball hp.1).1.1, (hI' hp.2).1⟩
  have h0J : (0 : ℝ) ∈ J₂ := mem_of_mem_nhds hJ₂
  refine ⟨ρ, r, hρ, hr, twoSided_of_chart Ψ hr (convex_ball u₀ ρ).isPreconnected ?_ ?_ ?_⟩
  · exact (hΨ.toOpenPartialHomeomorph Ψ).continuousOn.mono hboxsrc
  · exact (hΨ.toOpenPartialHomeomorph Ψ).isOpen_image_of_subset_source
      (Metric.isOpen_ball.prod isOpen_Ioo) hboxsrc
  · intro p hp
    constructor
    · intro hpM
      have hpN : Ψ p ∈ N := h₃ ⟨(hball hp.1).2, (hI' hp.2).2⟩
      obtain ⟨u, hu, huy⟩ := hNM (Ψ p) ⟨hpM, hpN⟩
      have h1 : ((u, (0 : ℝ)) : V × ℝ) ∈ (hΨ.toOpenPartialHomeomorph Ψ).source :=
        h₂ ⟨hu.1, h0J⟩
      have h2 : ((u, (0 : ℝ)) : V × ℝ) = p :=
        (hΨ.toOpenPartialHomeomorph Ψ).injOn h1 (hboxsrc hp) huy
      rw [← h2]
    · intro h0
      have hp1 : Ψ (p.1, 0) ∈ M := (hball hp.1).1.2
      have hp' : p = (p.1, (0 : ℝ)) := Prod.ext rfl h0
      rw [hp']
      exact hp1

/-- **A regular patch with nothing else near it is a sheet.** -/
theorem isSheetAt_of_regular_patch {Ψ : V × ℝ → E} {Ψ' : (V × ℝ) ≃L[ℝ] E} {u₀ : V}
    (hΨ : HasStrictFDerivAt Ψ (Ψ' : V × ℝ →L[ℝ] E) (u₀, 0))
    (hon : ∀ᶠ u in 𝓝 u₀, Ψ (u, 0) ∈ M)
    (honly : ∀ W ∈ 𝓝 u₀, ∃ N ∈ 𝓝 (Ψ (u₀, 0)), ∀ y ∈ M ∩ N, ∃ u ∈ W, Ψ (u, 0) = y) :
    IsSheetAt M (Ψ (u₀, 0)) := by
  obtain ⟨ρ, r, hρ, hr, hT⟩ := exists_twoSided_of_regular_patch hΨ hon honly
  refine ⟨_, _, _, ?_, hT⟩
  exact ⟨(u₀, 0), ⟨Metric.mem_ball_self hρ, by linarith, hr⟩, rfl⟩

/-- **The candidates as patches.** Let the candidates be finitely many patches
`σ j '' D j`, each compact. Take a point of one patch that is inside that patch's domain, on
no other patch, and passed by its own patch once only, where the patch is regular (it
thickens to a map `Ψ` with an invertible derivative). There the candidates have a window:
the image under `Ψ` of a small box, with the images of the box's halves for its sides. So
the cuts need only hold the patches' own borders, the points that lie on two patches, the
points a patch passes twice, and the points where a patch is not regular. -/
theorem exists_twoSided_of_patches {ι : Type*} [Finite ι] {σ : ι → V → E} {D : ι → Set V}
    (hD : ∀ j, IsCompact (D j)) (hσ : ∀ j, ContinuousOn (σ j) (D j)) {i : ι} {u₀ : V}
    (hinj : ∀ w ∈ D i, σ i w = σ i u₀ → w = u₀) (hu₀ : u₀ ∈ interior (D i))
    (hsep : ∀ j, j ≠ i → σ i u₀ ∉ σ j '' D j) {Ψ : V × ℝ → E} {Ψ' : (V × ℝ) ≃L[ℝ] E}
    (hΨ : HasStrictFDerivAt Ψ (Ψ' : V × ℝ →L[ℝ] E) (u₀, 0))
    (hΨσ : ∀ᶠ u in 𝓝 u₀, Ψ (u, 0) = σ i u) :
    ∃ ρ r : ℝ, 0 < ρ ∧ 0 < r ∧
      TwoSided (⋃ j, σ j '' D j) (Ψ '' (Metric.ball u₀ ρ ×ˢ Ioo (-r) r))
        (Ψ '' (Metric.ball u₀ ρ ×ˢ Ioo (0 : ℝ) r))
        (Ψ '' (Metric.ball u₀ ρ ×ˢ Ioo (-r) (0 : ℝ))) := by
  have h0 : Ψ (u₀, 0) = σ i u₀ := hΨσ.self_of_nhds
  have hint : ∀ᶠ u in 𝓝 u₀, u ∈ D i := mem_interior_iff_mem_nhds.1 hu₀
  have hon : ∀ᶠ u in 𝓝 u₀, Ψ (u, 0) ∈ ⋃ j, σ j '' D j := by
    filter_upwards [hΨσ, hint] with u hu hui
    rw [hu]
    exact mem_iUnion.2 ⟨i, u, hui, rfl⟩
  have honly : ∀ W ∈ 𝓝 u₀, ∃ N ∈ 𝓝 (Ψ (u₀, 0)),
      ∀ y ∈ (⋃ j, σ j '' D j) ∩ N, ∃ u ∈ W, Ψ (u, 0) = y := by
    intro W hW
    obtain ⟨O, hOsub, hOo, hu₀O⟩ := mem_nhds_iff.1 (inter_mem hW hΨσ)
    have hK : IsCompact (σ i '' (D i \ O)) :=
      ((hD i).diff hOo).image_of_continuousOn ((hσ i).mono Set.sdiff_subset)
    have hxK : σ i u₀ ∉ σ i '' (D i \ O) := by
      rintro ⟨u', hu', he⟩
      have hu : u' = u₀ := hinj u' hu'.1 he
      rw [hu] at hu'
      exact hu'.2 hu₀O
    have hK' : IsClosed (⋃ j ∈ {j | j ≠ i}, σ j '' D j) :=
      (Set.toFinite _).isClosed_biUnion fun j _ =>
        ((hD j).image_of_continuousOn (hσ j)).isClosed
    have hxK' : σ i u₀ ∉ ⋃ j ∈ {j | j ≠ i}, σ j '' D j := by
      intro hx
      obtain ⟨j, hj, hxj⟩ := mem_iUnion₂.1 hx
      exact hsep j hj hxj
    refine ⟨(σ i '' (D i \ O) ∪ ⋃ j ∈ {j | j ≠ i}, σ j '' D j)ᶜ, ?_, ?_⟩
    · rw [h0]
      exact (hK.isClosed.union hK').isOpen_compl.mem_nhds fun h => h.elim hxK hxK'
    · rintro y ⟨hyM, hyN⟩
      obtain ⟨j, u', hu', rfl⟩ := mem_iUnion.1 hyM
      by_cases hj : j = i
      · rw [hj] at hu' hyN ⊢
        have huO : u' ∈ O := by
          by_contra hno
          exact hyN (Or.inl ⟨u', ⟨hu', hno⟩, rfl⟩)
        exact ⟨u', (hOsub huO).1, (hOsub huO).2⟩
      · have hmem : σ j u' ∈ ⋃ k ∈ {k | k ≠ i}, σ k '' D k :=
          mem_iUnion₂.2 ⟨j, hj, u', hu', rfl⟩
        exact (hyN (Or.inr hmem)).elim
  exact exists_twoSided_of_regular_patch hΨ hon honly

/-- **The candidates as patches: a sheet.** Under the same hypotheses the candidates are a
single two-sided sheet at the point. -/
theorem isSheetAt_of_patches {ι : Type*} [Finite ι] {σ : ι → V → E} {D : ι → Set V}
    (hD : ∀ j, IsCompact (D j)) (hσ : ∀ j, ContinuousOn (σ j) (D j)) {i : ι} {u₀ : V}
    (hinj : ∀ w ∈ D i, σ i w = σ i u₀ → w = u₀) (hu₀ : u₀ ∈ interior (D i))
    (hsep : ∀ j, j ≠ i → σ i u₀ ∉ σ j '' D j) {Ψ : V × ℝ → E} {Ψ' : (V × ℝ) ≃L[ℝ] E}
    (hΨ : HasStrictFDerivAt Ψ (Ψ' : V × ℝ →L[ℝ] E) (u₀, 0))
    (hΨσ : ∀ᶠ u in 𝓝 u₀, Ψ (u, 0) = σ i u) :
    IsSheetAt (⋃ j, σ j '' D j) (σ i u₀) := by
  obtain ⟨ρ, r, hρ, hr, hT⟩ := exists_twoSided_of_patches hD hσ hinj hu₀ hsep hΨ hΨσ
  refine ⟨_, _, _, ?_, hT⟩
  exact ⟨(u₀, 0), ⟨Metric.mem_ball_self hρ, by linarith, hr⟩, hΨσ.self_of_nhds⟩

end Regular

end BRep
