/-
Trimming the union of a compact family of solids: where a sheet can leave the union's
boundary, why a piece between those places is kept or dropped whole, and how one point off
the piece tells which.
-/
import BRep.Family
import BRep.Boolean

namespace BRep

open Set Topology Filter

variable {X T : Type*} [TopologicalSpace X] [TopologicalSpace T] {F : X → T → ℝ}

/-- `x` is on a crease: no member holds it strictly inside, and a member other than `τ`
touches it. Two sheets of the union's boundary meet there. -/
def Crease (F : X → T → ℝ) (τ : T) (x : X) : Prop :=
  (∀ t, 0 ≤ F x t) ∧ ∃ t, t ≠ τ ∧ F x t = 0

/-- The contact at `x` with the member `τ` has not folded along `P`: at the points of `P`
near `x`, no member near `τ` holds the point strictly inside. -/
def Unfolded (F : X → T → ℝ) (P : Set X) (τ : T) (x : X) : Prop :=
  ∃ W ∈ 𝓝 τ, ∀ᶠ y in 𝓝[P] x, ∀ t ∈ W, 0 ≤ F y t

/-- The lobe of `τ` does not fill a neighbourhood of `x`: points as near `x` as wished are
held strictly away by every member near `τ`. -/
def Outward (F : X → T → ℝ) (τ : T) (x : X) : Prop :=
  ∃ W ∈ 𝓝 τ, ∃ᶠ y in 𝓝 x, ∀ t ∈ W, 0 < F y t

omit [TopologicalSpace X] in
/-- At a point no member holds strictly inside and that is not on a crease, every member
outside a neighbourhood of `τ` is strictly away. -/
theorem pos_off_of_not_crease {x : X} {τ : T} (hx : ∀ t, 0 ≤ F x t)
    (hcrease : ¬ Crease F τ x) {W : Set T} (hW : W ∈ 𝓝 τ) :
    ∀ t ∉ interior W, 0 < F x t := by
  intro t ht
  have hne : t ≠ τ := by
    intro h
    rw [h] at ht
    exact ht (mem_interior_iff_mem_nhds.2 hW)
  exact lt_of_le_of_ne (hx t) fun h0 => hcrease ⟨hx, t, hne, h0.symm⟩

/-- If every parameter outside an open set `W` holds `x` strictly away, the same is so of
every point near `x`. -/
theorem eventually_pos_off [CompactSpace T] (hF : Continuous (Function.uncurry F)) {x : X}
    {W : Set T} (hW : IsOpen W) (hpos : ∀ t ∉ W, 0 < F x t) :
    ∀ᶠ y in 𝓝 x, ∀ t ∉ W, 0 < F y t := by
  have hK : IsCompact Wᶜ := hW.isClosed_compl.isCompact
  have hopen : IsOpen {p : X × T | 0 < Function.uncurry F p} := isOpen_lt continuous_const hF
  exact hK.eventually_forall_of_forall_eventually (x₀ := x) (P := fun y t => 0 < F y t)
    fun t ht => hopen.mem_nhds (hpos t ht)

/-- **Where a sheet leaves the boundary.** A point no member holds strictly inside, that is
not on a crease and whose contact has not folded, has only such points near it on its
piece. So a sheet passes from the shell into the union's inside only across a crease or a
fold. -/
theorem eventually_unburied [CompactSpace T] (hF : Continuous (Function.uncurry F))
    {P : Set X} {τ : T} {x : X} (hx : ∀ t, 0 ≤ F x t) (hfold : Unfolded F P τ x)
    (hcrease : ¬ Crease F τ x) : ∀ᶠ y in 𝓝[P] x, ∀ t, 0 ≤ F y t := by
  obtain ⟨W, hW, hWev⟩ := hfold
  have hpos : ∀ t ∉ interior W, 0 < F x t := pos_off_of_not_crease hx hcrease hW
  have h1 : ∀ᶠ y in 𝓝[P] x, ∀ t ∉ interior W, 0 < F y t :=
    (eventually_pos_off hF isOpen_interior hpos).filter_mono nhdsWithin_le_nhds
  filter_upwards [hWev, h1] with y hy1 hy2 t
  by_cases ht : t ∈ interior W
  · exact hy1 t (interior_subset ht)
  · exact (hy2 t ht).le

/-- **A piece is one bit.** A connected piece of a sheet that meets no crease and no fold is
wholly buried or wholly on the shell. -/
theorem piece_buried_or_unburied [CompactSpace T] (hF : Continuous (Function.uncurry F))
    {P : Set X} (τ : X → T) (hP : IsPreconnected P)
    (hfold : ∀ x ∈ P, (∀ t, 0 ≤ F x t) → Unfolded F P (τ x) x)
    (hcrease : ∀ x ∈ P, ¬ Crease F (τ x) x) :
    P ⊆ buried F ∨ ∀ x ∈ P, ∀ t, 0 ≤ F x t := by
  by_contra hcon
  rw [not_or] at hcon
  obtain ⟨h1, h2⟩ := hcon
  obtain ⟨a, haP, ha⟩ := not_subset.1 h1
  push Not at h2
  obtain ⟨b, hbP, t, hbt⟩ := h2
  -- An open set that meets the piece in unburied points only, and holds all of them.
  let v : Set X := ⋃₀ {U | IsOpen U ∧ ∀ y ∈ U ∩ P, ∀ t, 0 ≤ F y t}
  have hv : IsOpen v := isOpen_sUnion fun U hU => hU.1
  have hvP : ∀ y ∈ v ∩ P, ∀ t, 0 ≤ F y t := by
    rintro y ⟨⟨U, hU, hyU⟩, hyP⟩
    exact hU.2 y ⟨hyU, hyP⟩
  have hmem : ∀ x ∈ P, (∀ t, 0 ≤ F x t) → x ∈ v := by
    intro x hxP hx
    have hev := eventually_unburied hF hx (hfold x hxP hx) (hcrease x hxP)
    obtain ⟨U, hUo, hxU, hU⟩ := mem_nhdsWithin.1 hev
    exact ⟨U, ⟨hUo, fun y hy => hU hy⟩, hxU⟩
  have hcov : P ⊆ buried F ∪ v := by
    intro x hxP
    by_cases hx : x ∈ buried F
    · exact Or.inl hx
    · exact Or.inr (hmem x hxP (not_mem_buried_iff.1 hx))
  obtain ⟨z, hzP, hz1, hz2⟩ := hP (buried F) v (isOpen_buried hF) hv hcov
    ⟨b, hbP, t, hbt⟩ ⟨a, haP, hmem a haP (not_mem_buried_iff.1 ha)⟩
  exact not_mem_buried_iff.2 (hvP z ⟨hz2, hzP⟩) hz1

/-- A connected set that meets no point of the shell lies wholly in the union's inside or
wholly outside the union. -/
theorem collar_subset [CompactSpace T] (hF : Continuous (Function.uncurry F)) {Q : Set X}
    (hQ : IsPreconnected Q) (hclear : Disjoint Q (shell F)) :
    Q ⊆ buried F ∨ Q ⊆ (swept F)ᶜ := by
  by_contra hcon
  rw [not_or] at hcon
  obtain ⟨h1, h2⟩ := hcon
  obtain ⟨a, haQ, ha⟩ := not_subset.1 h1
  obtain ⟨b, hbQ, hb⟩ := not_subset.1 h2
  have hcov : Q ⊆ buried F ∪ (swept F)ᶜ := by
    intro x hxQ
    by_cases hx : x ∈ swept F
    · rw [swept_eq_buried_union_shell] at hx
      exact Or.inl (hx.resolve_right fun hs => Set.disjoint_left.1 hclear hxQ hs)
    · exact Or.inr hx
  have ha' : a ∈ (swept F)ᶜ := (hcov haQ).resolve_left ha
  have hb' : b ∈ buried F := (hcov hbQ).resolve_right hb
  obtain ⟨z, -, hz1, hz2⟩ := hQ (buried F) (swept F)ᶜ (isOpen_buried hF)
    (isClosed_swept hF).isOpen_compl hcov ⟨b, hbQ, hb'⟩ ⟨a, haQ, ha'⟩
  exact hz2 (buried_subset_swept hz1)

/-- **Keeping is sound.** A piece of a sheet with a connected collar beside it that meets no
point of the shell is on the union's boundary, if one point of the collar is outside the
union. -/
theorem piece_subset_frontier_of_collar [CompactSpace T]
    (hF : Continuous (Function.uncurry F)) {P Q : Set X} (hQ : IsPreconnected Q)
    (hclear : Disjoint Q (shell F)) (hadj : P ⊆ closure Q) (htouch : P ⊆ swept F) {w : X}
    (hw : w ∈ Q) (hout : w ∉ swept F) : P ⊆ frontier (swept F) := by
  have hQc : Q ⊆ (swept F)ᶜ := by
    rcases collar_subset hF hQ hclear with h | h
    · exact absurd (buried_subset_swept (h hw)) hout
    · exact h
  intro x hx
  rw [frontier_eq_closure_inter_closure]
  exact ⟨subset_closure (htouch hx), closure_mono hQc (hadj hx)⟩

/-- **Dropping is sound.** A piece of a sheet with a connected collar beside it that meets
no point of the shell, and lies out of each of the piece's own members near the piece, is
inside the union if one point of the collar is in the union: no point of it is on the
union's boundary. -/
theorem piece_subset_buried_of_collar [CompactSpace T]
    (hF : Continuous (Function.uncurry F)) {P Q : Set X} (τ : X → T)
    (hQ : IsPreconnected Q) (hclear : Disjoint Q (shell F)) (hadj : P ⊆ closure Q)
    (hcrease : ∀ x ∈ P, ¬ Crease F (τ x) x) (hout : ∀ x ∈ P, Unfolded F Q (τ x) x) {w : X}
    (hw : w ∈ Q) (hin : w ∈ swept F) : P ⊆ buried F := by
  have hQb : Q ⊆ buried F := by
    rcases collar_subset hF hQ hclear with h | h
    · exact h
    · exact absurd hin (h hw)
  intro x hx
  by_contra hnb
  have hev := eventually_unburied hF (not_mem_buried_iff.1 hnb) (hout x hx) (hcrease x hx)
  have : (𝓝[Q] x).NeBot := mem_closure_iff_nhdsWithin_neBot.1 (hadj hx)
  obtain ⟨y, hy, hyQ⟩ := (hev.and self_mem_nhdsWithin).exists
  exact not_mem_buried_iff.2 hy (hQb hyQ)

/-- **The trim.** Cut the sheets along a set `C` that holds every crease, into pieces `P i`,
each with a connected collar `Q i` beside it that meets no point of the shell and lies out
of the piece's own members, and a witness `w i` in the collar. Off `C`, the union's boundary
is exactly the pieces whose witness is outside the union. -/
theorem trim_correct [CompactSpace T] (hF : Continuous (Function.uncurry F)) {ι : Type*}
    (C : Set X) (P Q : ι → Set X) (τ : ι → X → T) (w : ι → X)
    (hcover : frontier (swept F) \ C ⊆ ⋃ i, P i)
    (htouch : ∀ i, P i ⊆ swept F)
    (hcrease : ∀ i, ∀ x ∈ P i, x ∉ C → ¬ Crease F (τ i x) x)
    (hQ : ∀ i, IsPreconnected (Q i))
    (hclear : ∀ i, Disjoint (Q i) (shell F))
    (hadj : ∀ i, P i ⊆ closure (Q i))
    (hout : ∀ i, ∀ x ∈ P i, x ∉ C → Unfolded F (Q i) (τ i x) x)
    (hw : ∀ i, w i ∈ Q i) :
    frontier (swept F) \ C = (⋃ i ∈ {i | w i ∉ swept F}, P i) \ C := by
  apply Subset.antisymm
  · rintro x ⟨hx, hxC⟩
    obtain ⟨i, hi⟩ := mem_iUnion.1 (hcover ⟨hx, hxC⟩)
    have hkept : w i ∉ swept F := by
      intro hin
      have hb : ({x} : Set X) ⊆ buried F :=
        piece_subset_buried_of_collar hF (τ i) (hQ i) (hclear i)
          (singleton_subset_iff.2 (hadj i hi))
          (fun y hy => by rw [mem_singleton_iff.1 hy]; exact hcrease i x hi hxC)
          (fun y hy => by rw [mem_singleton_iff.1 hy]; exact hout i x hi hxC)
          (hw i) hin
      have hx' : x ∈ closure (swept F) \ interior (swept F) := hx
      exact hx'.2 (buried_subset_interior_swept hF (hb (mem_singleton x)))
    exact ⟨mem_iUnion₂.2 ⟨i, hkept, hi⟩, hxC⟩
  · rintro x ⟨hx, hxC⟩
    obtain ⟨i, hi, hxi⟩ := mem_iUnion₂.1 hx
    exact ⟨piece_subset_frontier_of_collar hF (hQ i) (hclear i) (hadj i) (htouch i) (hw i)
      hi hxi, hxC⟩

/-- **One witness along a path.** A point `x` that the member `τ` touches and that is not on
a crease, with a path from it that meets no point of the shell and stays out of the members
near `τ`: `x` is on the union's boundary exactly when the path's far end is outside the
union. -/
theorem frontier_swept_iff_witness [CompactSpace T] (hF : Continuous (Function.uncurry F))
    {x : X} {τ : T} (hτ : F x τ = 0) (hcrease : ¬ Crease F τ x) {γ : ℝ → X}
    (hγ : ContinuousOn γ (Icc 0 1)) (h0 : γ 0 = x)
    (hclear : ∀ s ∈ Ioc (0 : ℝ) 1, γ s ∉ shell F)
    (hout : ∃ W ∈ 𝓝 τ, ∀ s ∈ Ioc (0 : ℝ) 1, ∀ t ∈ W, 0 ≤ F (γ s) t) :
    x ∈ frontier (swept F) ↔ γ 1 ∉ swept F := by
  have hQ : IsPreconnected (γ '' Ioc (0 : ℝ) 1) :=
    isPreconnected_Ioc.image γ (hγ.mono Ioc_subset_Icc_self)
  have hclearQ : Disjoint (γ '' Ioc (0 : ℝ) 1) (shell F) := by
    rw [Set.disjoint_left]
    rintro _ ⟨s, hs, rfl⟩
    exact hclear s hs
  have hadj : ({x} : Set X) ⊆ closure (γ '' Ioc (0 : ℝ) 1) := by
    rw [singleton_subset_iff, ← h0]
    have h0c : (0 : ℝ) ∈ closure (Ioc (0 : ℝ) 1) := by
      rw [closure_Ioc (by norm_num : (0 : ℝ) ≠ 1)]
      exact left_mem_Icc.2 zero_le_one
    have hcw : ContinuousWithinAt γ (Ioc (0 : ℝ) 1) 0 :=
      (hγ 0 (left_mem_Icc.2 zero_le_one)).mono Ioc_subset_Icc_self
    exact hcw.mem_closure_image h0c
  have hw : γ 1 ∈ γ '' Ioc (0 : ℝ) 1 := ⟨1, right_mem_Ioc.2 zero_lt_one, rfl⟩
  constructor
  · intro hx hin
    have hunf : Unfolded F (γ '' Ioc (0 : ℝ) 1) τ x := by
      obtain ⟨W, hW, hWs⟩ := hout
      refine ⟨W, hW, ?_⟩
      filter_upwards [self_mem_nhdsWithin] with y hy
      obtain ⟨s, hs, rfl⟩ := hy
      exact hWs s hs
    have hb := piece_subset_buried_of_collar hF (fun _ => τ) hQ hclearQ hadj
      (fun y hy => by rw [mem_singleton_iff.1 hy]; exact hcrease)
      (fun y hy => by rw [mem_singleton_iff.1 hy]; exact hunf) hw hin
    have hx' : x ∈ closure (swept F) \ interior (swept F) := hx
    exact hx'.2 (buried_subset_interior_swept hF (hb (mem_singleton x)))
  · intro hout'
    exact piece_subset_frontier_of_collar hF hQ hclearQ hadj
      (singleton_subset_iff.2 ⟨τ, hτ.le⟩) hw hout' (mem_singleton x)

/-! ### A regular piece: one point of it tells for all of it -/

/-- **A regular point of the shell is on the boundary.** A point that a member touches, that
no member holds strictly inside, that is not on a crease, and whose own lobe does not fill a
neighbourhood of it, is on the union's boundary. -/
theorem mem_frontier_swept_of_outward [CompactSpace T] (hF : Continuous (Function.uncurry F))
    {x : X} {τ : T} (hτ : F x τ = 0) (hx : ∀ t, 0 ≤ F x t) (hcrease : ¬ Crease F τ x)
    (hout : Outward F τ x) : x ∈ frontier (swept F) := by
  obtain ⟨W, hW, hfreq⟩ := hout
  have hev := eventually_pos_off hF isOpen_interior (pos_off_of_not_crease hx hcrease hW)
  rw [frontier_eq_closure_inter_closure]
  refine ⟨subset_closure ⟨τ, hτ.le⟩, ?_⟩
  rw [mem_closure_iff_frequently]
  refine (hfreq.and_eventually hev).mono ?_
  rintro y ⟨h1, h2⟩
  rw [compl_swept]
  intro t
  by_cases ht : t ∈ interior W
  · exact h1 t (interior_subset ht)
  · exact h2 t ht

/-- **A regular piece is kept or dropped whole.** A connected piece of a sheet that meets no
crease and no fold, and whose lobes fill no neighbourhood of its points, lies wholly on the
union's boundary or wholly inside the union. -/
theorem piece_frontier_or_interior [CompactSpace T] (hF : Continuous (Function.uncurry F))
    {P : Set X} (τ : X → T) (hP : IsPreconnected P) (htouch : ∀ x ∈ P, F x (τ x) = 0)
    (hcrease : ∀ x ∈ P, ¬ Crease F (τ x) x)
    (hfold : ∀ x ∈ P, (∀ t, 0 ≤ F x t) → Unfolded F P (τ x) x)
    (hout : ∀ x ∈ P, (∀ t, 0 ≤ F x t) → Outward F (τ x) x) :
    P ⊆ frontier (swept F) ∨ P ⊆ interior (swept F) := by
  rcases piece_buried_or_unburied hF τ hP hfold hcrease with h | h
  · exact Or.inr fun x hx => buried_subset_interior_swept hF (h hx)
  · exact Or.inl fun x hx =>
      mem_frontier_swept_of_outward hF (htouch x hx) (h x hx) (hcrease x hx)
        (hout x hx (h x hx))

/-- **One probe tells for a regular piece.** From one point `x` of a regular piece a
connected probe `Q` runs out to a witness `w`, meeting no point of the shell and leaving `x`
out of the member that touches it. If the witness is outside the union the whole piece is on
the union's boundary; if it is in the union the whole piece is inside. -/
theorem piece_trim_probe [CompactSpace T] (hF : Continuous (Function.uncurry F))
    {P Q : Set X} (τ : X → T) (hP : IsPreconnected P) (htouch : ∀ x ∈ P, F x (τ x) = 0)
    (hcrease : ∀ x ∈ P, ¬ Crease F (τ x) x)
    (hfold : ∀ x ∈ P, (∀ t, 0 ≤ F x t) → Unfolded F P (τ x) x)
    (hout : ∀ x ∈ P, (∀ t, 0 ≤ F x t) → Outward F (τ x) x) {x : X} (hx : x ∈ P)
    (hQ : IsPreconnected Q) (hclear : Disjoint Q (shell F)) (hadj : x ∈ closure Q)
    (hprobe : Unfolded F Q (τ x) x) {w : X} (hw : w ∈ Q) :
    (w ∉ swept F → P ⊆ frontier (swept F)) ∧ (w ∈ swept F → P ⊆ interior (swept F)) := by
  have hdich := piece_frontier_or_interior hF τ hP htouch hcrease hfold hout
  have hadj' : ({x} : Set X) ⊆ closure Q := singleton_subset_iff.2 hadj
  constructor
  · intro hwout
    have hfr : x ∈ closure (swept F) \ interior (swept F) :=
      piece_subset_frontier_of_collar hF hQ hclear hadj'
        (singleton_subset_iff.2 ⟨τ x, (htouch x hx).le⟩) hw hwout (mem_singleton x)
    rcases hdich with h | h
    · exact h
    · exact absurd (h hx) hfr.2
  · intro hwin
    have hb : x ∈ buried F :=
      piece_subset_buried_of_collar hF τ hQ hclear hadj'
        (fun y hy => by rw [mem_singleton_iff.1 hy]; exact hcrease x hx)
        (fun y hy => by rw [mem_singleton_iff.1 hy]; exact hprobe) hw hwin (mem_singleton x)
    rcases hdich with h | h
    · have hfr : x ∈ closure (swept F) \ interior (swept F) := h hx
      exact absurd (buried_subset_interior_swept hF hb) hfr.2
    · exact h

/-- **The trim of regular pieces.** Cut the sheets along a set `C` into connected pieces
`P i` that meet no crease and no fold and whose lobes fill no neighbourhood of their points.
Off `C`, the union's boundary is exactly the pieces with one point that no member holds
strictly inside. -/
theorem trim_regular [CompactSpace T] (hF : Continuous (Function.uncurry F)) {ι : Type*}
    (C : Set X) (P : ι → Set X) (τ : ι → X → T)
    (hcover : frontier (swept F) \ C ⊆ ⋃ i, P i)
    (hP : ∀ i, IsPreconnected (P i)) (hPC : ∀ i, Disjoint (P i) C)
    (htouch : ∀ i, ∀ x ∈ P i, F x (τ i x) = 0)
    (hcrease : ∀ i, ∀ x ∈ P i, ¬ Crease F (τ i x) x)
    (hfold : ∀ i, ∀ x ∈ P i, (∀ t, 0 ≤ F x t) → Unfolded F (P i) (τ i x) x)
    (hout : ∀ i, ∀ x ∈ P i, (∀ t, 0 ≤ F x t) → Outward F (τ i x) x) :
    frontier (swept F) \ C = ⋃ i ∈ {i | ∃ x ∈ P i, ∀ t, 0 ≤ F x t}, P i := by
  apply Subset.antisymm
  · rintro x ⟨hx, hxC⟩
    obtain ⟨i, hi⟩ := mem_iUnion.1 (hcover ⟨hx, hxC⟩)
    exact mem_iUnion₂.2 ⟨i, ⟨x, hi, (frontier_swept_subset_shell hF hx).1⟩, hi⟩
  · intro x hx
    obtain ⟨i, ⟨x₀, hx₀, hun⟩, hxi⟩ := mem_iUnion₂.1 hx
    refine ⟨?_, fun hxC => Set.disjoint_left.1 (hPC i) hxi hxC⟩
    rcases piece_buried_or_unburied hF (τ i) (hP i) (hfold i) (hcrease i) with h | h
    · exact absurd (h hx₀) (not_mem_buried_iff.2 hun)
    · exact mem_frontier_swept_of_outward hF (htouch i x hxi) (h x hxi) (hcrease i x hxi)
        (hout i x hxi (h x hxi))

/-! ### Near a point the union is a Boolean union of lobes -/

/-- If every parameter outside an open set `W` holds `x` strictly away, then near `x` the
union is the union over `W` alone. -/
theorem eventually_mem_swept_iff_sweptOn [CompactSpace T]
    (hF : Continuous (Function.uncurry F)) {x : X} {W : Set T} (hW : IsOpen W)
    (hpos : ∀ t ∉ W, 0 < F x t) : ∀ᶠ y in 𝓝 x, (y ∈ swept F ↔ y ∈ sweptOn F W) := by
  filter_upwards [eventually_pos_off hF hW hpos] with y hy
  constructor
  · rintro ⟨t, ht⟩
    refine ⟨t, ?_, ht⟩
    by_contra hW'
    exact absurd (hy t hW') (not_lt.2 ht)
  · rintro ⟨t, -, ht⟩
    exact ⟨t, ht⟩

/-- **A crease is a Boolean.** Cover the parameters that touch `x` by open windows `W i`.
Then `x` is on the union's boundary exactly when it is on the boundary of the Boolean union
of the windows' own unions. -/
theorem mem_frontier_swept_iff_lobes [CompactSpace T] (hF : Continuous (Function.uncurry F))
    {x : X} {ι : Type*} (W : ι → Set T) (hW : ∀ i, IsOpen (W i))
    (hpos : ∀ t ∉ ⋃ i, W i, 0 < F x t) :
    x ∈ frontier (swept F) ↔ x ∈ frontier (⋃ i, sweptOn F (W i)) := by
  rw [← sweptOn_iUnion]
  exact mem_frontier_iff_of_eventuallyEq
    (eventually_mem_swept_iff_sweptOn hF (isOpen_iUnion hW) hpos)

/-- **One piece, told by its witness.** A piece of a sheet that meets no crease, with a
connected collar beside it that meets no point of the shell and lies out of the piece's own
members, and a witness in the collar. If the witness is outside the union the whole piece is
on the union's boundary; if it is in the union no point of the piece is. -/
theorem piece_trim [CompactSpace T] (hF : Continuous (Function.uncurry F)) {P Q : Set X}
    (τ : X → T) (hQ : IsPreconnected Q) (hclear : Disjoint Q (shell F)) (hadj : P ⊆ closure Q)
    (htouch : P ⊆ swept F) (hcrease : ∀ x ∈ P, ¬ Crease F (τ x) x)
    (hout : ∀ x ∈ P, Unfolded F Q (τ x) x) {w : X} (hw : w ∈ Q) :
    (w ∉ swept F → P ⊆ frontier (swept F)) ∧
      (w ∈ swept F → Disjoint P (frontier (swept F))) := by
  refine ⟨fun h => piece_subset_frontier_of_collar hF hQ hclear hadj htouch hw h, fun h => ?_⟩
  have hb := piece_subset_buried_of_collar hF τ hQ hclear hadj hcrease hout hw h
  rw [Set.disjoint_left]
  intro x hx hfr
  have hfr' : x ∈ closure (swept F) \ interior (swept F) := hfr
  exact hfr'.2 (buried_subset_interior_swept hF (hb hx))

/-! ### The union of solids is a solid -/

/-- **The union is the closure of its interior**, if every point a member holds is come up
to by points that some member holds strictly inside. -/
theorem closure_interior_swept [CompactSpace T] (hF : Continuous (Function.uncurry F))
    (hreg : swept F ⊆ closure (buried F)) : closure (interior (swept F)) = swept F := by
  apply Subset.antisymm
  · exact (closure_mono interior_subset).trans (isClosed_swept hF).closure_subset
  · exact hreg.trans (closure_mono (buried_subset_interior_swept hF))

/-! ### Across a crease -/

omit [TopologicalSpace X] [TopologicalSpace T] in
theorem sweptOn_eq_swept_restrict (F : X → T → ℝ) (K : Set T) :
    sweptOn F K = swept fun x (t : K) => F x t := by
  ext x
  constructor
  · rintro ⟨t, ht, h⟩
    exact ⟨⟨t, ht⟩, h⟩
  · rintro ⟨⟨t, ht⟩, h⟩
    exact ⟨t, ht, h⟩

omit [TopologicalSpace X] [TopologicalSpace T] in
theorem sweptOn_subset_swept (W : Set T) : sweptOn F W ⊆ swept F :=
  fun _ ⟨t, _, hx⟩ => ⟨t, hx⟩

/-- The union over a compact set of parameters is closed. -/
theorem isClosed_sweptOn (hF : Continuous (Function.uncurry F)) {K : Set T}
    (hK : IsCompact K) : IsClosed (sweptOn F K) := by
  rw [sweptOn_eq_swept_restrict]
  have : CompactSpace K := isCompact_iff_compactSpace.1 hK
  exact isClosed_swept
    (hF.comp (continuous_fst.prodMk (continuous_subtype_val.comp continuous_snd)))

/-- Near `x` the union's boundary is the boundary of any set between the union over the
parameters that touch `x` and the whole union. -/
theorem eventually_frontier_swept_iff_of_between [CompactSpace T]
    (hF : Continuous (Function.uncurry F)) {x : X} {W : Set T} (hW : IsOpen W)
    (hpos : ∀ t ∉ W, 0 < F x t) {A : Set X} (h1 : sweptOn F W ⊆ A) (h2 : A ⊆ swept F) :
    ∀ᶠ y in 𝓝 x, (y ∈ frontier (swept F) ↔ y ∈ frontier A) := by
  have h : ∀ᶠ y in 𝓝 x, (y ∈ swept F ↔ y ∈ A) := by
    filter_upwards [eventually_mem_swept_iff_sweptOn hF hW hpos] with y hy
    exact ⟨fun h => h1 (hy.1 h), fun h => h2 h⟩
  filter_upwards [h.eventually_nhds] with y hy
  exact mem_frontier_iff_of_eventuallyEq hy

/-- **Across a crease.** Two compact windows of parameters hold, within them, every
parameter that touches `x`. Near `x`, off the two lobes' common boundary, a point is on the
union's boundary exactly when it is on one lobe's boundary and outside the other lobe: each
sheet is kept up to the crease and dropped past it. -/
theorem eventually_frontier_swept_iff_two_lobes [CompactSpace T]
    (hF : Continuous (Function.uncurry F)) {x : X} {K₁ K₂ : Set T} (hK₁ : IsCompact K₁)
    (hK₂ : IsCompact K₂) (hpos : ∀ t ∉ interior K₁ ∪ interior K₂, 0 < F x t) :
    ∀ᶠ y in 𝓝 x, y ∉ frontier (sweptOn F K₁) ∩ frontier (sweptOn F K₂) →
      (y ∈ frontier (swept F) ↔ y ∈ (frontier (sweptOn F K₁) \ sweptOn F K₂) ∪
        (frontier (sweptOn F K₂) \ sweptOn F K₁)) := by
  have hW : IsOpen (interior K₁ ∪ interior K₂) := isOpen_interior.union isOpen_interior
  have h1 : sweptOn F (interior K₁ ∪ interior K₂) ⊆ sweptOn F K₁ ∪ sweptOn F K₂ := by
    rintro y ⟨t, ht | ht, h⟩
    · exact Or.inl ⟨t, interior_subset ht, h⟩
    · exact Or.inr ⟨t, interior_subset ht, h⟩
  have h2 : sweptOn F K₁ ∪ sweptOn F K₂ ⊆ swept F :=
    union_subset (sweptOn_subset_swept K₁) (sweptOn_subset_swept K₂)
  filter_upwards [eventually_frontier_swept_iff_of_between hF hW hpos h1 h2] with y hy hcommon
  rw [hy, ← frontier_union_diff_common (isClosed_sweptOn hF hK₁) (isClosed_sweptOn hF hK₂)]
  exact ⟨fun h => ⟨h, hcommon⟩, fun h => h.1⟩

end BRep
