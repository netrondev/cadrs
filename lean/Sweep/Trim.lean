/-
Where a sheet of the sweep stops being its boundary: the trim curves, and how one point
tells for a whole piece between them.

A sheet is a set of points the body touches, each at its own instant. Where the sheet goes
from bare to buried, the instants that bury the points beside it come to an instant that
touches the point between, and that instant is not the point's own: the point lies on a
second sheet. So a connected piece of a sheet that no crease crosses is bare all over or
buried all over.

This is the trim in four dimensions: a crease is traced in the point together with its
second instant, and only where the point is bare. Which pieces are the boundary is then
asked of one point beside each, clear of every sheet: the piece is boundary exactly where
that point is clear of the sweep.
-/
module

public import Sweep.Boundary

@[expose] public section

namespace Sweep

open Set Filter Topology

variable {E T : Type*} [TopologicalSpace E] [TopologicalSpace T] {g : E → T → ℝ}

/-- The contact at `x` with the instant `τ` is open along `P`: at the points of `P` near
`x`, no instant near `τ` holds the point within the body. A contact that has folded is not
open along its own sheet. -/
def OpenAt (g : E → T → ℝ) (P : Set E) (τ : T) (x : E) : Prop :=
  ∃ W ∈ 𝓝 τ, ∀ᶠ y in 𝓝[P] x, ∀ t ∈ W, 0 ≤ g y t

/-- An open contact is open along any part of the set. -/
theorem OpenAt.mono {P Q : Set E} {τ : T} {x : E} (h : OpenAt g P τ x) (hQ : Q ⊆ P) :
    OpenAt g Q τ x := by
  obtain ⟨W, hW, hev⟩ := h
  exact ⟨W, hW, hev.filter_mono (nhdsWithin_mono x hQ)⟩

/-- Where a point is out of the body at every instant outside an open span of time, so is
every point near it. -/
theorem eventually_pos_off [CompactSpace T] (hg : Continuous (Function.uncurry g)) {x : E}
    {W : Set T} (hW : IsOpen W) (hpos : ∀ t ∉ W, 0 < g x t) :
    ∀ᶠ y in 𝓝 x, ∀ t ∉ W, 0 < g y t := by
  have hK : IsCompact Wᶜ := hW.isClosed_compl.isCompact
  have hopen : IsOpen {p : E × T | 0 < Function.uncurry g p} := isOpen_lt continuous_const hg
  exact hK.eventually_forall_of_forall_eventually (x₀ := x) (P := fun y t => 0 < g y t)
    fun t ht => hopen.mem_nhds (hpos t ht)

/-- A bare point of a sheet that no second instant touches, its contact open, has only bare
points near it on the sheet. -/
theorem eventually_bare [CompactSpace T] (hg : Continuous (Function.uncurry g)) {P : Set E}
    {τ : T} {x : E} (hx : Bare g x) (hopen : OpenAt g P τ x)
    (hone : ∀ t, g x t = 0 → t = τ) : ∀ᶠ y in 𝓝[P] x, Bare g y := by
  obtain ⟨W, hW, hWev⟩ := hopen
  have hpos : ∀ t ∉ interior W, 0 < g x t := by
    intro t ht
    refine lt_of_le_of_ne (hx t) fun h0 => ht ?_
    rw [hone t h0.symm]
    exact mem_interior_iff_mem_nhds.mpr hW
  have h1 : ∀ᶠ y in 𝓝[P] x, ∀ t ∉ interior W, 0 < g y t :=
    (eventually_pos_off hg isOpen_interior hpos).filter_mono nhdsWithin_le_nhds
  filter_upwards [hWev, h1] with y hy1 hy2 t
  by_cases ht : t ∈ interior W
  · exact hy1 t (interior_subset ht)
  · exact (hy2 t ht).le

/-- **The trim curve.** A bare point of a sheet with buried points of the sheet as near it
as one likes is touched at a second instant: it lies on a crease. -/
theorem exists_second_instant [CompactSpace T] (hg : Continuous (Function.uncurry g))
    {P : Set E} {τ : T} {x : E} (hx : Bare g x) (hopen : OpenAt g P τ x)
    (hfreq : ∃ᶠ y in 𝓝[P] x, ¬ Bare g y) : ∃ t, t ≠ τ ∧ g x t = 0 := by
  by_contra hno
  refine hfreq ((eventually_bare hg hx hopen fun t ht => ?_).mono fun y hy hn => hn hy)
  by_contra hne
  exact hno ⟨t, hne, ht⟩

/-- **A piece is bare all over or buried all over.** A connected piece of a sheet is one or
the other where, at each of its bare points, the contact is open and no second instant
touches. A fold may lie within the piece where it is buried. -/
theorem bare_all_or_none [CompactSpace T] (hg : Continuous (Function.uncurry g)) {P : Set E}
    (τ : E → T) (hP : IsPreconnected P) (hopen : ∀ x ∈ P, Bare g x → OpenAt g P (τ x) x)
    (hone : ∀ x ∈ P, Bare g x → ∀ t, g x t = 0 → t = τ x) :
    (∀ x ∈ P, Bare g x) ∨ P ⊆ buried g := by
  by_contra hcon
  rw [not_or] at hcon
  obtain ⟨h1, h2⟩ := hcon
  obtain ⟨a, haP, ha⟩ := not_subset.mp h2
  have h1' : ∃ b ∈ P, ¬ Bare g b := by
    by_contra h
    exact h1 fun x hx => by_contra fun hb => h ⟨x, hx, hb⟩
  obtain ⟨b, hbP, hb⟩ := h1'
  -- An open set that meets the piece in bare points only, and holds all of them.
  let v : Set E := ⋃₀ {U | IsOpen U ∧ ∀ y ∈ U ∩ P, Bare g y}
  have hv : IsOpen v := isOpen_sUnion fun U hU => hU.1
  have hvP : ∀ y ∈ v ∩ P, Bare g y := by
    rintro y ⟨⟨U, hU, hyU⟩, hyP⟩
    exact hU.2 y ⟨hyU, hyP⟩
  have hmem : ∀ x ∈ P, Bare g x → x ∈ v := by
    intro x hxP hx
    have hev := eventually_bare hg hx (hopen x hxP hx) (hone x hxP hx)
    obtain ⟨U, hUo, hxU, hU⟩ := mem_nhdsWithin.mp hev
    exact ⟨U, ⟨hUo, fun y hy => hU hy⟩, hxU⟩
  have hcov : P ⊆ buried g ∪ v := by
    intro x hxP
    by_cases hx : Bare g x
    · exact Or.inr (hmem x hxP hx)
    · exact Or.inl (not_bare_iff.mp hx)
  obtain ⟨z, hzP, hz1, hz2⟩ := hP (buried g) v (isOpen_buried (continuous_at_instant hg)) hv
    hcov ⟨b, hbP, not_bare_iff.mp hb⟩ ⟨a, haP, hmem a haP (bare_iff_not_buried.mpr ha)⟩
  exact not_bare_iff.mpr hz1 (hvP z ⟨hz2, hzP⟩)

/-- One point of such a piece tells for all of it. -/
theorem bare_iff_of_mem [CompactSpace T] (hg : Continuous (Function.uncurry g)) {P : Set E}
    (τ : E → T) (hP : IsPreconnected P) (hopen : ∀ x ∈ P, Bare g x → OpenAt g P (τ x) x)
    (hone : ∀ x ∈ P, Bare g x → ∀ t, g x t = 0 → t = τ x) {w x : E} (hw : w ∈ P)
    (hx : x ∈ P) : Bare g x ↔ Bare g w := by
  rcases bare_all_or_none hg τ hP hopen hone with h | h
  · exact ⟨fun _ => h w hw, fun _ => h x hx⟩
  · exact ⟨fun hb => absurd hb (not_bare_iff.mpr (h hx)),
      fun hb => absurd hb (not_bare_iff.mpr (h hw))⟩

/-- **A bare point is boundary.** A bare point that no second instant touches is on the
sweep's boundary where points come up to it that are out of the body through the instants
near its own. -/
theorem mem_frontier_of_bare [CompactSpace T] (hg : Continuous (Function.uncurry g))
    {Q : Set E} {τ : T} {x : E} (hx : Bare g x) (hτ : g x τ = 0)
    (hone : ∀ t, g x t = 0 → t = τ) (hadj : x ∈ closure Q) {W : Set T} (hW : W ∈ 𝓝 τ)
    (hout : ∀ y ∈ Q, ∀ t ∈ W, 0 < g y t) : x ∈ frontier (swept g) := by
  rw [frontier_eq_closure_inter_closure]
  refine ⟨subset_closure ⟨τ, hτ.le⟩, ?_⟩
  have hpos : ∀ t ∉ interior W, 0 < g x t := by
    intro t ht
    refine lt_of_le_of_ne (hx t) fun h0 => ht ?_
    rw [hone t h0.symm]
    exact mem_interior_iff_mem_nhds.mpr hW
  have h1 := eventually_pos_off hg isOpen_interior hpos
  rw [mem_closure_iff_frequently]
  refine ((mem_closure_iff_frequently.mp hadj).and_eventually h1).mono ?_
  rintro y ⟨hyQ, hy⟩ ⟨t, ht⟩
  by_cases htW : t ∈ interior W
  · exact absurd ht (not_le.mpr (hout y hyQ t (interior_subset htW)))
  · exact absurd ht (not_le.mpr (hy t htW))

/-! ### The witness beside a piece -/

/-- A connected set that meets no point of the skin lies within what is buried or clear of
the sweep. -/
theorem collar_subset [CompactSpace T] (hg : Continuous (Function.uncurry g)) {Q : Set E}
    (hQ : IsPreconnected Q) (hclear : Disjoint Q (skin g)) :
    Q ⊆ buried g ∨ Q ⊆ (swept g)ᶜ := by
  by_contra hcon
  rw [not_or] at hcon
  obtain ⟨h1, h2⟩ := hcon
  obtain ⟨a, haQ, ha⟩ := not_subset.mp h1
  obtain ⟨b, hbQ, hb⟩ := not_subset.mp h2
  have hcov : Q ⊆ buried g ∪ (swept g)ᶜ := by
    intro x hxQ
    by_cases hx : x ∈ swept g
    · rw [swept_eq_buried_union_skin] at hx
      exact Or.inl (hx.resolve_right fun hs => Set.disjoint_left.mp hclear hxQ hs)
    · exact Or.inr hx
  have ha' : a ∈ (swept g)ᶜ := (hcov haQ).resolve_left ha
  have hb' : b ∈ buried g := (hcov hbQ).resolve_right hb
  obtain ⟨z, -, hz1, hz2⟩ := hQ (buried g) (swept g)ᶜ
    (isOpen_buried (continuous_at_instant hg)) (isClosed_swept hg).isOpen_compl hcov
    ⟨b, hbQ, hb'⟩ ⟨a, haQ, ha'⟩
  exact hz2 (buried_subset_swept g hz1)

/-- **Keeping is sound.** A piece of a sheet with a connected collar beside it that meets no
point of the skin is on the sweep's boundary, where one point of the collar is clear of the
sweep. -/
theorem subset_frontier_of_collar [CompactSpace T] (hg : Continuous (Function.uncurry g))
    {P Q : Set E} (hQ : IsPreconnected Q) (hclear : Disjoint Q (skin g))
    (hadj : P ⊆ closure Q) (htouch : P ⊆ swept g) {w : E} (hw : w ∈ Q)
    (hout : w ∉ swept g) : P ⊆ frontier (swept g) := by
  have hQc : Q ⊆ (swept g)ᶜ := by
    rcases collar_subset hg hQ hclear with h | h
    · exact absurd (buried_subset_swept g (h hw)) hout
    · exact h
  intro x hx
  rw [frontier_eq_closure_inter_closure]
  exact ⟨subset_closure (htouch hx), closure_mono hQc (hadj hx)⟩

/-- **Dropping is sound.** A piece of a sheet with a connected collar beside it that meets
no point of the skin, on the side the piece's own instants leave open, is buried where one
point of the collar is in the sweep: no point of the piece is on the sweep's boundary. -/
theorem subset_buried_of_collar [CompactSpace T] (hg : Continuous (Function.uncurry g))
    {P Q : Set E} (τ : E → T) (hQ : IsPreconnected Q) (hclear : Disjoint Q (skin g))
    (hadj : P ⊆ closure Q) (hone : ∀ x ∈ P, Bare g x → ∀ t, g x t = 0 → t = τ x)
    (hopen : ∀ x ∈ P, OpenAt g Q (τ x) x) {w : E} (hw : w ∈ Q) (hin : w ∈ swept g) :
    P ⊆ buried g := by
  have hQb : Q ⊆ buried g := by
    rcases collar_subset hg hQ hclear with h | h
    · exact h
    · exact absurd hin (h hw)
  intro x hx
  by_contra hnb
  have hb : Bare g x := bare_iff_not_buried.mpr hnb
  have hev := eventually_bare hg hb (hopen x hx) (hone x hx hb)
  have : (𝓝[Q] x).NeBot := mem_closure_iff_nhdsWithin_neBot.mp (hadj hx)
  obtain ⟨y, hy, hyQ⟩ := (hev.and self_mem_nhdsWithin).exists
  exact not_bare_iff.mpr (hQb hyQ) hy

/-- **One witness along a path.** A point that the instant `τ` touches and no second
instant does, with a path from it that meets no point of the skin and that the instants
near `τ` leave open: the point is on the sweep's boundary exactly where the path's far end
is clear of the sweep. -/
theorem mem_frontier_iff_witness [CompactSpace T] (hg : Continuous (Function.uncurry g))
    {x : E} {τ : T} (hτ : g x τ = 0) (hone : Bare g x → ∀ t, g x t = 0 → t = τ) {γ : ℝ → E}
    (hγ : ContinuousOn γ (Icc 0 1)) (h0 : γ 0 = x)
    (hclear : ∀ s ∈ Ioc (0 : ℝ) 1, γ s ∉ skin g)
    (hout : ∃ W ∈ 𝓝 τ, ∀ s ∈ Ioc (0 : ℝ) 1, ∀ t ∈ W, 0 ≤ g (γ s) t) :
    x ∈ frontier (swept g) ↔ γ 1 ∉ swept g := by
  have hQ : IsPreconnected (γ '' Ioc (0 : ℝ) 1) :=
    isPreconnected_Ioc.image γ (hγ.mono Ioc_subset_Icc_self)
  have hclearQ : Disjoint (γ '' Ioc (0 : ℝ) 1) (skin g) := by
    rw [Set.disjoint_left]
    rintro _ ⟨s, hs, rfl⟩
    exact hclear s hs
  have hadj : ({x} : Set E) ⊆ closure (γ '' Ioc (0 : ℝ) 1) := by
    rw [singleton_subset_iff, ← h0]
    have h0c : (0 : ℝ) ∈ closure (Ioc (0 : ℝ) 1) := by
      rw [closure_Ioc (by norm_num : (0 : ℝ) ≠ 1)]
      exact left_mem_Icc.mpr zero_le_one
    have hcw : ContinuousWithinAt γ (Ioc (0 : ℝ) 1) 0 :=
      (hγ 0 (left_mem_Icc.mpr zero_le_one)).mono Ioc_subset_Icc_self
    exact hcw.mem_closure_image h0c
  have hw : γ 1 ∈ γ '' Ioc (0 : ℝ) 1 := ⟨1, right_mem_Ioc.mpr zero_lt_one, rfl⟩
  constructor
  · intro hx hin
    have hopen : OpenAt g (γ '' Ioc (0 : ℝ) 1) τ x := by
      obtain ⟨W, hW, hWs⟩ := hout
      refine ⟨W, hW, ?_⟩
      filter_upwards [self_mem_nhdsWithin] with y hy
      obtain ⟨s, hs, rfl⟩ := hy
      exact hWs s hs
    have hb := subset_buried_of_collar hg (fun _ => τ) hQ hclearQ hadj
      (fun y hy => by rw [mem_singleton_iff.mp hy]; exact hone)
      (fun y hy => by rw [mem_singleton_iff.mp hy]; exact hopen) hw hin
    exact hx.2 (buried_subset_interior (continuous_at_instant hg) (hb (mem_singleton x)))
  · intro hout'
    exact subset_frontier_of_collar hg hQ hclearQ hadj
      (singleton_subset_iff.mpr ⟨τ, hτ.le⟩) hw hout' (mem_singleton x)

end Sweep
