/-
A second worked case, in the plane, with a crease: the union of two half-planes. It is a
Boolean union, taken as the union of a family over two parameters, and the trim of regular
pieces is applied to it as it stands. Four half-lines are the pieces; the origin is the
crease; two half-lines are kept.
-/
import BRep.SweepTrim
import BRep.Finite
import BRep.Sheet
import BRep.Regular

namespace BRep.Corner

open Set Topology Filter

/-- Two half-planes: left of the second axis for `false`, below the first axis for `true`. -/
def F (p : ℝ × ℝ) (b : Bool) : ℝ := cond b p.2 p.1

/-- The four half-lines the two axes are cut into at the origin. -/
inductive Arm
  | up
  | down
  | right
  | left

/-- The pieces: the two halves of each half-plane's boundary. -/
def P : Arm → Set (ℝ × ℝ)
  | .up => {p | p.1 = 0 ∧ 0 < p.2}
  | .down => {p | p.1 = 0 ∧ p.2 < 0}
  | .right => {p | p.2 = 0 ∧ 0 < p.1}
  | .left => {p | p.2 = 0 ∧ p.1 < 0}

/-- The half-plane each piece is the boundary of. -/
def τ : Arm → ℝ × ℝ → Bool
  | .up, _ => false
  | .down, _ => false
  | .right, _ => true
  | .left, _ => true

theorem continuous_F : Continuous (Function.uncurry F) := by
  refine continuous_uncurry_of_discrete fun b => ?_
  cases b
  · exact continuous_fst
  · exact continuous_snd

theorem swept_eq : swept F = {p | p.1 ≤ 0 ∨ p.2 ≤ 0} := by
  ext p
  constructor
  · rintro ⟨b, hb⟩
    cases b
    · exact Or.inl hb
    · exact Or.inr hb
  · rintro (h | h)
    · exact ⟨false, h⟩
    · exact ⟨true, h⟩

theorem isPreconnected_P (i : Arm) : IsPreconnected (P i) := by
  cases i
  · have h : P .up = (fun y : ℝ => ((0 : ℝ), y)) '' Ioi 0 := by
      ext ⟨a, b⟩
      constructor
      · rintro ⟨h1, h2⟩
        exact ⟨b, h2, Prod.ext h1.symm rfl⟩
      · rintro ⟨y, hy, h⟩
        have ha : (0 : ℝ) = a := congrArg Prod.fst h
        have hb : y = b := congrArg Prod.snd h
        exact ⟨ha.symm, hb ▸ hy⟩
    rw [h]
    exact isPreconnected_Ioi.image _ (by fun_prop : Continuous fun y : ℝ => ((0 : ℝ), y)).continuousOn
  · have h : P .down = (fun y : ℝ => ((0 : ℝ), y)) '' Iio 0 := by
      ext ⟨a, b⟩
      constructor
      · rintro ⟨h1, h2⟩
        exact ⟨b, h2, Prod.ext h1.symm rfl⟩
      · rintro ⟨y, hy, h⟩
        have ha : (0 : ℝ) = a := congrArg Prod.fst h
        have hb : y = b := congrArg Prod.snd h
        exact ⟨ha.symm, hb ▸ hy⟩
    rw [h]
    exact isPreconnected_Iio.image _ (by fun_prop : Continuous fun y : ℝ => ((0 : ℝ), y)).continuousOn
  · have h : P .right = (fun x : ℝ => (x, (0 : ℝ))) '' Ioi 0 := by
      ext ⟨a, b⟩
      constructor
      · rintro ⟨h1, h2⟩
        exact ⟨a, h2, Prod.ext rfl h1.symm⟩
      · rintro ⟨y, hy, h⟩
        have ha : y = a := congrArg Prod.fst h
        have hb : (0 : ℝ) = b := congrArg Prod.snd h
        exact ⟨hb.symm, ha ▸ hy⟩
    rw [h]
    exact isPreconnected_Ioi.image _ (by fun_prop : Continuous fun x : ℝ => (x, (0 : ℝ))).continuousOn
  · have h : P .left = (fun x : ℝ => (x, (0 : ℝ))) '' Iio 0 := by
      ext ⟨a, b⟩
      constructor
      · rintro ⟨h1, h2⟩
        exact ⟨a, h2, Prod.ext rfl h1.symm⟩
      · rintro ⟨y, hy, h⟩
        have ha : y = a := congrArg Prod.fst h
        have hb : (0 : ℝ) = b := congrArg Prod.snd h
        exact ⟨hb.symm, ha ▸ hy⟩
    rw [h]
    exact isPreconnected_Iio.image _ (by fun_prop : Continuous fun x : ℝ => (x, (0 : ℝ))).continuousOn

/-- Each piece lies on the boundary of its half-plane. -/
theorem touch (i : Arm) : ∀ p ∈ P i, F p (τ i p) = 0 := by
  intro p hp
  cases i
  · exact hp.1
  · exact hp.1
  · exact hp.1
  · exact hp.1

/-- No piece meets the crease: the other half-plane touches no point of it. -/
theorem not_crease (i : Arm) : ∀ p ∈ P i, ¬ Crease F (τ i p) p := by
  rintro p hp ⟨-, b, hb, h0⟩
  cases i <;> cases b <;>
    first
    | exact hb rfl
    | exact absurd h0 (ne_of_gt hp.2)
    | exact absurd h0 (ne_of_lt hp.2)

/-- Along a piece the piece's own half-plane holds no point strictly inside. -/
theorem unfolded (i : Arm) : ∀ p ∈ P i, Unfolded F (P i) (τ i p) p := by
  intro p _
  refine ⟨{τ i p}, (isOpen_discrete _).mem_nhds rfl, ?_⟩
  filter_upwards [self_mem_nhdsWithin] with q hq t ht
  rw [mem_singleton_iff.1 ht]
  have h : τ i q = τ i p := by cases i <;> rfl
  rw [← h, touch i q hq]

/-- Each piece has an outside: a step off it leaves its own half-plane. -/
theorem outward (i : Arm) : ∀ p ∈ P i, (∀ t, 0 ≤ F p t) → Outward F (τ i p) p := by
  intro p hp hun
  cases i
  · refine outward_of_increasing hun ((1 : ℝ), (0 : ℝ)) ((isOpen_discrete {false}).mem_nhds rfl) ?_
    filter_upwards [self_mem_nhdsWithin] with ε hε t ht
    rw [mem_singleton_iff.1 ht]
    have hε' : (0 : ℝ) < ε := hε
    show p.1 < (p + ε • ((1 : ℝ), (0 : ℝ))).1
    simp
    exact hε'
  · exact absurd (hun true) (not_le.2 hp.2)
  · refine outward_of_increasing hun ((0 : ℝ), (1 : ℝ)) ((isOpen_discrete {true}).mem_nhds rfl) ?_
    filter_upwards [self_mem_nhdsWithin] with ε hε t ht
    rw [mem_singleton_iff.1 ht]
    have hε' : (0 : ℝ) < ε := hε
    show p.2 < (p + ε • ((0 : ℝ), (1 : ℝ))).2
    simp
    exact hε'
  · exact absurd (hun false) (not_le.2 hp.2)

/-- **The trim of regular pieces, applied to a Boolean union with a crease.** Off the
origin, the boundary of the union of the two half-planes is the upper half of the second
axis and the right half of the first: the two pieces with a point that neither half-plane
holds strictly inside. -/
theorem frontier_by_trim :
    frontier (swept F) \ {((0 : ℝ), (0 : ℝ))} = P .up ∪ P .right := by
  have h := trim_regular continuous_F {((0 : ℝ), (0 : ℝ))} P τ
    (by
      rintro p ⟨hp, hp0⟩
      obtain ⟨hnn, b, hb⟩ := frontier_swept_subset_shell continuous_F hp
      have h1 : 0 ≤ p.1 := hnn false
      have h2 : 0 ≤ p.2 := hnn true
      cases b
      · have hb' : p.1 = 0 := hb
        refine mem_iUnion.2 ⟨.up, hb', lt_of_le_of_ne h2 fun h => hp0 ?_⟩
        exact Prod.ext hb' h.symm
      · have hb' : p.2 = 0 := hb
        refine mem_iUnion.2 ⟨.right, hb', lt_of_le_of_ne h1 fun h => hp0 ?_⟩
        exact Prod.ext h.symm hb')
    isPreconnected_P
    (fun i => by
      rw [Set.disjoint_left]
      intro p hp hp0
      have hp0' : p = ((0 : ℝ), (0 : ℝ)) := hp0
      cases i <;> (rw [hp0'] at hp; exact lt_irrefl _ hp.2))
    touch not_crease (fun i p hp _ => unfolded i p hp) outward
  rw [h]
  ext p
  simp only [mem_iUnion, mem_ofPred_eq, exists_prop, mem_union]
  constructor
  · rintro ⟨i, ⟨q, hq, hun⟩, hp⟩
    cases i
    · exact Or.inl hp
    · exact absurd (hun true) (not_le.2 hq.2)
    · exact Or.inr hp
    · exact absurd (hun false) (not_le.2 hq.2)
  · rintro (hp | hp)
    · refine ⟨.up, ⟨p, hp, fun t => ?_⟩, hp⟩
      cases t
      · exact hp.1.ge
      · exact hp.2.le
    · refine ⟨.right, ⟨p, hp, fun t => ?_⟩, hp⟩
      cases t
      · exact hp.2.le
      · exact hp.1.ge

/-! ### The same trim by sheets -/

/-- The candidates: the two axes, whole. -/
def M : Set (ℝ × ℝ) := {p | p.1 = 0 ∨ p.2 = 0}

theorem compl_swept : (swept F)ᶜ = Ioi (0 : ℝ) ×ˢ Ioi (0 : ℝ) := by
  rw [swept_eq]
  ext p
  simp only [mem_compl_iff, mem_ofPred_eq, not_or, not_le, mem_prod, mem_Ioi]

/-- The union's boundary, found directly: its points with neither coordinate negative. -/
theorem frontier_eq : frontier (swept F) = swept F ∩ Ici (0 : ℝ) ×ˢ Ici (0 : ℝ) := by
  rw [frontier_eq_closure_inter_closure, (isClosed_swept continuous_F).closure_eq, compl_swept,
    closure_prod_eq, closure_Ioi]

/-- The union is the closure of its interior. -/
theorem regular : swept F ⊆ closure (interior (swept F)) := by
  intro p hp
  rw [swept_eq] at hp
  rcases hp with h | h
  · have hsub : Iio (0 : ℝ) ×ˢ (univ : Set ℝ) ⊆ interior (swept F) := by
      refine interior_maximal ?_ (isOpen_Iio.prod isOpen_univ)
      intro q hq
      rw [swept_eq]
      exact Or.inl (le_of_lt hq.1)
    refine closure_mono hsub ?_
    rw [closure_prod_eq, closure_Iio, closure_univ]
    exact ⟨h, mem_univ _⟩
  · have hsub : (univ : Set ℝ) ×ˢ Iio (0 : ℝ) ⊆ interior (swept F) := by
      refine interior_maximal ?_ (isOpen_univ.prod isOpen_Iio)
      intro q hq
      rw [swept_eq]
      exact Or.inr (le_of_lt hq.2)
    refine closure_mono hsub ?_
    rw [closure_prod_eq, closure_Iio, closure_univ]
    exact ⟨mem_univ _, h⟩

theorem frontier_subset_M : frontier (swept F) ⊆ M := by
  intro p hp
  obtain ⟨-, b, hb⟩ := frontier_swept_subset_shell continuous_F hp
  cases b
  · exact Or.inl hb
  · exact Or.inr hb

/-- Cut at the origin, the two axes are the four half-lines. -/
theorem cover : M \ {((0 : ℝ), (0 : ℝ))} = ⋃ i, P i := by
  ext p
  constructor
  · rintro ⟨hp, hp0⟩
    rcases hp with h | h
    · have h2 : p.2 ≠ 0 := fun h2 => hp0 (Prod.ext h h2)
      rcases lt_or_gt_of_ne h2 with hlt | hgt
      · exact mem_iUnion.2 ⟨.down, h, hlt⟩
      · exact mem_iUnion.2 ⟨.up, h, hgt⟩
    · have h1 : p.1 ≠ 0 := fun h1 => hp0 (Prod.ext h1 h)
      rcases lt_or_gt_of_ne h1 with hlt | hgt
      · exact mem_iUnion.2 ⟨.left, h, hlt⟩
      · exact mem_iUnion.2 ⟨.right, h, hgt⟩
  · intro hp
    obtain ⟨i, hi⟩ := mem_iUnion.1 hp
    have hne : p ∉ ({((0 : ℝ), (0 : ℝ))} : Set (ℝ × ℝ)) := by
      intro h0
      have h0' : p = ((0 : ℝ), (0 : ℝ)) := h0
      cases i <;> (rw [h0'] at hi; exact lt_irrefl _ hi.2)
    cases i
    · exact ⟨Or.inl hi.1, hne⟩
    · exact ⟨Or.inl hi.1, hne⟩
    · exact ⟨Or.inr hi.1, hne⟩
    · exact ⟨Or.inr hi.1, hne⟩

/-- The first axis is a single sheet along any stretch that misses the origin. -/
theorem sheet_first {W : Set ℝ} (hW : IsPreconnected W) (hWo : IsOpen W) (h0 : (0 : ℝ) ∉ W)
    {a : ℝ} (ha : a ∈ W) : IsSheetAt M (a, (0 : ℝ)) := by
  refine isSheetAt_of_chart (M := M) id one_pos hW continuousOn_id ?_ ?_ ha
  · rw [image_id]
    exact hWo.prod isOpen_Ioo
  · intro p hp
    constructor
    · rintro (h1 | h2)
      · have h1' : p.1 = 0 := h1
        have hpW : p.1 ∈ W := hp.1
        rw [h1'] at hpW
        exact absurd hpW h0
      · exact h2
    · intro h2
      exact Or.inr h2

/-- The second axis is a single sheet along any stretch that misses the origin. -/
theorem sheet_second {W : Set ℝ} (hW : IsPreconnected W) (hWo : IsOpen W) (h0 : (0 : ℝ) ∉ W)
    {b : ℝ} (hb : b ∈ W) : IsSheetAt M ((0 : ℝ), b) := by
  refine isSheetAt_of_chart (M := M) Prod.swap one_pos hW continuous_swap.continuousOn ?_ ?_ hb
  · rw [image_swap_prod]
    exact isOpen_Ioo.prod hWo
  · intro p hp
    constructor
    · rintro (h1 | h2)
      · exact h1
      · have h2' : p.1 = 0 := h2
        have hpW : p.1 ∈ W := hp.1
        rw [h2'] at hpW
        exact absurd hpW h0
    · intro h2
      exact Or.inl h2

/-- Off the origin the two axes are everywhere a single sheet. -/
theorem isSheetAt_M : ∀ p ∈ M \ {((0 : ℝ), (0 : ℝ))}, IsSheetAt M p := by
  rintro ⟨a, b⟩ ⟨hp, hp0⟩
  rcases hp with h | h
  · have ha : a = 0 := h
    have hb : b ≠ 0 := fun hb => hp0 (Prod.ext ha hb)
    subst ha
    rcases lt_or_gt_of_ne hb with hlt | hgt
    · exact sheet_second (W := Iio (0 : ℝ)) isPreconnected_Iio isOpen_Iio
        (fun h => lt_irrefl (0 : ℝ) (mem_Iio.1 h)) (mem_Iio.2 hlt)
    · exact sheet_second (W := Ioi (0 : ℝ)) isPreconnected_Ioi isOpen_Ioi
        (fun h => lt_irrefl (0 : ℝ) (mem_Ioi.1 h)) (mem_Ioi.2 hgt)
  · have hb : b = 0 := h
    have ha : a ≠ 0 := fun ha => hp0 (Prod.ext ha hb)
    subst hb
    rcases lt_or_gt_of_ne ha with hlt | hgt
    · exact sheet_first (W := Iio (0 : ℝ)) isPreconnected_Iio isOpen_Iio
        (fun h => lt_irrefl (0 : ℝ) (mem_Iio.1 h)) (mem_Iio.2 hlt)
    · exact sheet_first (W := Ioi (0 : ℝ)) isPreconnected_Ioi isOpen_Ioi
        (fun h => lt_irrefl (0 : ℝ) (mem_Ioi.1 h)) (mem_Ioi.2 hgt)

theorem mem_swept_iff (p : ℝ × ℝ) : p ∈ swept F ↔ p.1 ≤ 0 ∨ p.2 ≤ 0 := by
  rw [swept_eq]
  rfl

/-- The function whose zero set each half-line lies on: the first coordinate for the two on
the second axis, the second coordinate for the two on the first. -/
def g : Arm → ℝ × ℝ → ℝ
  | .up => Prod.fst
  | .down => Prod.fst
  | .right => Prod.snd
  | .left => Prod.snd

/-- The other candidate, for each half-line: the axis it is not on. -/
def K : Arm → Set (ℝ × ℝ)
  | .up => {p | p.2 = 0}
  | .down => {p | p.2 = 0}
  | .right => {p | p.1 = 0}
  | .left => {p | p.1 = 0}

/-- A point of each half-line. -/
def x₀ : Arm → ℝ × ℝ
  | .up => (0, 1)
  | .down => (0, -1)
  | .right => (1, 0)
  | .left => (-1, 0)

/-- A direction across each half-line. -/
def n : Arm → ℝ × ℝ
  | .up => (1, 0)
  | .down => (1, 0)
  | .right => (0, 1)
  | .left => (0, 1)

theorem isClosed_K (i : Arm) : IsClosed (K i) := by
  cases i
  · exact isClosed_eq continuous_snd continuous_const
  · exact isClosed_eq continuous_snd continuous_const
  · exact isClosed_eq continuous_fst continuous_const
  · exact isClosed_eq continuous_fst continuous_const

theorem fst_ne_zero : ContinuousLinearMap.fst ℝ ℝ ℝ ≠ 0 := fun h => by
  have h1 := congrArg (fun L : ℝ × ℝ →L[ℝ] ℝ => L ((1 : ℝ), (0 : ℝ))) h
  simp at h1

theorem snd_ne_zero : ContinuousLinearMap.snd ℝ ℝ ℝ ≠ 0 := fun h => by
  have h1 := congrArg (fun L : ℝ × ℝ →L[ℝ] ℝ => L ((0 : ℝ), (1 : ℝ))) h
  simp at h1

theorem regular_g (i : Arm) (y : ℝ × ℝ) :
    ∃ g' : ℝ × ℝ →L[ℝ] ℝ, HasStrictFDerivAt (g i) g' y ∧ g' ≠ 0 := by
  cases i
  · exact ⟨_, hasStrictFDerivAt_fst, fst_ne_zero⟩
  · exact ⟨_, hasStrictFDerivAt_fst, fst_ne_zero⟩
  · exact ⟨_, hasStrictFDerivAt_snd, snd_ne_zero⟩
  · exact ⟨_, hasStrictFDerivAt_snd, snd_ne_zero⟩

theorem mem_M_iff (i : Arm) (z : ℝ × ℝ) : z ∈ M ↔ g i z = 0 ∨ z ∈ K i := by
  cases i
  · exact Iff.rfl
  · exact Iff.rfl
  · exact or_comm
  · exact or_comm

/-- **The trim by equations, applied to the same union.** The candidates are the two axes
whole; the one cut is the origin, where they cross. Each half-line is kept or dropped by two
probes, a small step to either side of one of its points, and nothing is used of the union
but whether it holds a probe. The two half-lines whose probes differ are kept; the other
two, which lie inside the union, are dropped. -/
theorem frontier_by_sheets :
    frontier (swept F) \ {((0 : ℝ), (0 : ℝ))} = P .up ∪ P .right := by
  rw [trim_by_equations (isClosed_swept continuous_F) regular frontier_subset_M
    {((0 : ℝ), (0 : ℝ))} P cover isPreconnected_P g K isClosed_K
    (fun i y _ => regular_g i y)
    (fun i y hy => by cases i <;> exact hy.1)
    (fun i y hy => by
      cases i
      · exact fun h : y.2 = 0 => (lt_irrefl (0 : ℝ)) (h ▸ hy.2)
      · exact fun h : y.2 = 0 => (lt_irrefl (0 : ℝ)) (h ▸ hy.2)
      · exact fun h : y.1 = 0 => (lt_irrefl (0 : ℝ)) (h ▸ hy.2)
      · exact fun h : y.1 = 0 => (lt_irrefl (0 : ℝ)) (h ▸ hy.2))
    (fun i y _ => Eventually.of_forall fun z => mem_M_iff i z) x₀ n
    (fun i => by cases i <;> simp [x₀, P])
    (fun i => eventually_of_forall_small one_pos fun s hs _ => by
      cases i <;> simpa [g, x₀, n] using hs)
    (fun i => eventually_of_forall_small one_pos fun s hs _ => by
      cases i <;> simpa [g, x₀, n] using hs)]
  have hup : ∃ᶠ s in 𝓝[>] (0 : ℝ), (x₀ .up + s • n .up ∈ swept F ↔
      x₀ .up - s • n .up ∉ swept F) :=
    frequently_of_forall_small one_pos fun s hs _ => by
      simp only [mem_swept_iff, x₀, n]
      constructor
      · intro h
        simp at h
        rcases h with h | h <;> linarith
      · intro h
        exact absurd (Or.inl (by simp; linarith)) h
  have hright : ∃ᶠ s in 𝓝[>] (0 : ℝ), (x₀ .right + s • n .right ∈ swept F ↔
      x₀ .right - s • n .right ∉ swept F) :=
    frequently_of_forall_small one_pos fun s hs _ => by
      simp only [mem_swept_iff, x₀, n]
      constructor
      · intro h
        simp at h
        rcases h with h | h <;> linarith
      · intro h
        exact absurd (Or.inr (by simp; linarith)) h
  have hdown : ¬ ∃ᶠ s in 𝓝[>] (0 : ℝ), (x₀ .down + s • n .down ∈ swept F ↔
      x₀ .down - s • n .down ∉ swept F) :=
    not_frequently_of_forall_small one_pos fun s hs _ h => by
      simp only [mem_swept_iff, x₀, n] at h
      exact h.1 (Or.inr (by simp)) (Or.inr (by simp))
  have hleft : ¬ ∃ᶠ s in 𝓝[>] (0 : ℝ), (x₀ .left + s • n .left ∈ swept F ↔
      x₀ .left - s • n .left ∉ swept F) :=
    not_frequently_of_forall_small one_pos fun s hs _ h => by
      simp only [mem_swept_iff, x₀, n] at h
      exact h.1 (Or.inl (by simp)) (Or.inl (by simp))
  ext p
  simp only [mem_iUnion, mem_ofPred_eq, exists_prop, mem_union]
  constructor
  · rintro ⟨i, hi, hp⟩
    cases i
    · exact Or.inl hp
    · exact absurd hi hdown
    · exact Or.inr hp
    · exact absurd hi hleft
  · rintro (hp | hp)
    · exact ⟨.up, hup, hp⟩
    · exact ⟨.right, hright, hp⟩

end BRep.Corner
