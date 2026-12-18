/-
A worked sweep of a solid with corners, in the plane: the unit square pushed half its own
width along the first axis. The candidates come from the square's four edges by the theorem
on swept faces. They are cut at the eight points where they meet, into ten open segments.
The trim by sheets keeps eight and drops the two that lie inside the sweep, and a direct
computation of the boundary agrees.
-/
import BRep.Sheet
import BRep.Parametric

namespace BRep.Push

open Set Topology Filter

/-- The unit square. -/
def B : Set (ℝ × ℝ) := Icc (0 : ℝ) 1 ×ˢ Icc (0 : ℝ) 1

/-- The push: half the square's width along the first axis. -/
noncomputable def v : ℝ × ℝ := (1 / 2, 0)

/-- Where a point of space sits in the square's own frame at the instant `t`. -/
noncomputable def back (t : ℝ) (x : ℝ × ℝ) : ℝ × ℝ := x - t • v

/-- Where a point of the square is at the instant `t`. -/
noncomputable def forth (t : ℝ) (y : ℝ × ℝ) : ℝ × ℝ := y + t • v

/-- What the square sweeps. -/
noncomputable def S : Set (ℝ × ℝ) := sweep B back

theorem back_fst (t : ℝ) (x : ℝ × ℝ) : (back t x).1 = x.1 - t / 2 := by
  show x.1 - t * (1 / 2) = x.1 - t / 2
  ring

theorem back_snd (t : ℝ) (x : ℝ × ℝ) : (back t x).2 = x.2 := by
  show x.2 - t * 0 = x.2
  ring

theorem forth_fst (t : ℝ) (y : ℝ × ℝ) : (forth t y).1 = y.1 + t / 2 := by
  show y.1 + t * (1 / 2) = y.1 + t / 2
  ring

theorem forth_snd (t : ℝ) (y : ℝ × ℝ) : (forth t y).2 = y.2 := by
  show y.2 + t * 0 = y.2
  ring

/-! ### The answer, found directly -/

theorem S_eq : S = Icc (0 : ℝ) (3 / 2) ×ˢ Icc (0 : ℝ) 1 := by
  ext x
  constructor
  · rintro ⟨t, ht, h⟩
    have h1 : (back t x).1 ∈ Icc (0 : ℝ) 1 := h.1
    have h2 : (back t x).2 ∈ Icc (0 : ℝ) 1 := h.2
    rw [back_fst] at h1
    rw [back_snd] at h2
    exact ⟨⟨by linarith [h1.1, ht.1], by linarith [h1.2, ht.2]⟩, h2⟩
  · rintro ⟨ha, hb⟩
    by_cases h1 : x.1 ≤ 1
    · have e1 : (back 0 x).1 ∈ Icc (0 : ℝ) 1 := by
        rw [back_fst]
        exact ⟨by linarith [ha.1], by linarith⟩
      have e2 : (back 0 x).2 ∈ Icc (0 : ℝ) 1 := by
        rw [back_snd]
        exact hb
      exact ⟨0, ⟨le_rfl, zero_le_one⟩, e1, e2⟩
    · have h1' : 1 < x.1 := not_le.1 h1
      have e1 : (back (2 * x.1 - 2) x).1 ∈ Icc (0 : ℝ) 1 := by
        rw [back_fst]
        exact ⟨by linarith, by linarith⟩
      have e2 : (back (2 * x.1 - 2) x).2 ∈ Icc (0 : ℝ) 1 := by
        rw [back_snd]
        exact hb
      exact ⟨2 * x.1 - 2, ⟨by linarith, by linarith [ha.2]⟩, e1, e2⟩

/-- The boundary of the sweep, found directly: the outline of a rectangle. -/
theorem frontier_S :
    frontier S =
      Icc (0 : ℝ) (3 / 2) ×ˢ ({0, 1} : Set ℝ) ∪ ({0, 3 / 2} : Set ℝ) ×ˢ Icc (0 : ℝ) 1 := by
  rw [S_eq, frontier_prod_eq, closure_Icc, closure_Icc,
    frontier_Icc (by norm_num : (0 : ℝ) ≤ 3 / 2), frontier_Icc zero_le_one]

/-! ### The candidates, from the square's edges -/

/-- The square's four edges. -/
inductive Edge
  | left
  | right
  | bottom
  | top

/-- Each edge as a path over `[0, 1]`. -/
noncomputable def σ : Edge → ℝ → ℝ × ℝ
  | .left, u => (0, u)
  | .right, u => (1, u)
  | .bottom, u => (u, 0)
  | .top, u => (u, 1)

/-- The candidates: the uprights where an upright edge starts or ends, and the two level
lines that the corners and the level edges draw. -/
def M : Set (ℝ × ℝ) :=
  {p | (p.1 = 0 ∨ p.1 = 1 / 2 ∨ p.1 = 1 ∨ p.1 = 3 / 2) ∧ p.2 ∈ Icc (0 : ℝ) 1} ∪
    {p | (p.2 = 0 ∨ p.2 = 1) ∧ p.1 ∈ Icc (0 : ℝ) (3 / 2)}

/-- A level edge stays on its level line, wherever it is and whenever. -/
theorem level_any {c : ℝ} (hc : c = 0 ∨ c = 1) {u t : ℝ} (hu : u ∈ Icc (0 : ℝ) 1)
    (ht : t ∈ Icc (0 : ℝ) 1) : forth t ((u, c) : ℝ × ℝ) ∈ M := by
  refine Or.inr ⟨?_, ?_⟩
  · rw [forth_snd]
    exact hc
  · rw [forth_fst]
    exact ⟨by show (0 : ℝ) ≤ u + t / 2; linarith [hu.1, ht.1],
      by show u + t / 2 ≤ 3 / 2; linarith [hu.2, ht.2]⟩

/-- An upright edge at the start. -/
theorem upright_start {c : ℝ} (hc : c = 0 ∨ c = 1) {u : ℝ} (hu : u ∈ Icc (0 : ℝ) 1) :
    forth 0 ((c, u) : ℝ × ℝ) ∈ M := by
  refine Or.inl ⟨?_, ?_⟩
  · rw [forth_fst]
    rcases hc with rfl | rfl
    · left
      show (0 : ℝ) + 0 / 2 = 0
      norm_num
    · right; right; left
      show (1 : ℝ) + 0 / 2 = 1
      norm_num
  · rw [forth_snd]
    exact hu

/-- An upright edge at the end. -/
theorem upright_end {c : ℝ} (hc : c = 0 ∨ c = 1) {u : ℝ} (hu : u ∈ Icc (0 : ℝ) 1) :
    forth 1 ((c, u) : ℝ × ℝ) ∈ M := by
  refine Or.inl ⟨?_, ?_⟩
  · rw [forth_fst]
    rcases hc with rfl | rfl
    · right; left
      show (0 : ℝ) + 1 / 2 = 1 / 2
      norm_num
    · right; right; right
      show (1 : ℝ) + 1 / 2 = 3 / 2
      norm_num
  · rw [forth_snd]
    exact hu

/-- The track of an upright edge's end point (a corner of the square). -/
theorem upright_track {c : ℝ} (hc : c = 0 ∨ c = 1) {u t : ℝ}
    (hu : u ∈ frontier (Icc (0 : ℝ) 1)) (ht : t ∈ Icc (0 : ℝ) 1) :
    forth t ((c, u) : ℝ × ℝ) ∈ M := by
  rw [frontier_Icc zero_le_one] at hu
  refine Or.inr ⟨?_, ?_⟩
  · rw [forth_snd]
    exact hu
  · rw [forth_fst]
    rcases hc with rfl | rfl
    · exact ⟨by show (0 : ℝ) ≤ 0 + t / 2; linarith [ht.1],
        by show (0 : ℝ) + t / 2 ≤ 3 / 2; linarith [ht.2]⟩
    · exact ⟨by show (0 : ℝ) ≤ 1 + t / 2; linarith [ht.1],
        by show (1 : ℝ) + t / 2 ≤ 3 / 2; linarith [ht.2]⟩

/-- The linear part of an upright edge's place: `(u, t) ↦ (t / 2, u)`. -/
noncomputable def L : (ℝ × ℝ) ≃L[ℝ] (ℝ × ℝ) :=
  LinearEquiv.toContinuousLinearEquiv
    { toFun := fun p => (p.2 / 2, p.1)
      invFun := fun q => (q.2, 2 * q.1)
      map_add' := fun p q =>
        Prod.ext (by show (p.2 + q.2) / 2 = p.2 / 2 + q.2 / 2; ring) rfl
      map_smul' := fun c p =>
        Prod.ext (by show c * p.2 / 2 = c * (p.2 / 2); ring) rfl
      left_inv := fun p => Prod.ext rfl (by show 2 * (p.2 / 2) = p.2; ring)
      right_inv := fun q => Prod.ext (by show 2 * q.1 / 2 = q.1; ring) rfl }

/-- An upright edge's place has an invertible derivative everywhere: it has no envelope. -/
theorem hasStrictFDerivAt_upright (c : ℝ) (p : ℝ × ℝ) :
    HasStrictFDerivAt (fun q : ℝ × ℝ => forth q.2 ((c, q.1) : ℝ × ℝ))
      (L : ℝ × ℝ →L[ℝ] ℝ × ℝ) p := by
  have h : (fun q : ℝ × ℝ => forth q.2 ((c, q.1) : ℝ × ℝ)) =
      fun q => L q + ((c, 0) : ℝ × ℝ) := by
    funext q
    refine Prod.ext ?_ ?_
    · rw [forth_fst]
      show c + q.2 / 2 = q.2 / 2 + c
      ring
    · rw [forth_snd]
      show q.1 = q.1 + 0
      ring
  rw [h]
  exact (L : ℝ × ℝ →L[ℝ] ℝ × ℝ).hasStrictFDerivAt.add_const ((c, 0) : ℝ × ℝ)

theorem criticalSet_upright (c : ℝ) (K : Set (ℝ × ℝ)) :
    criticalSet (fun q : ℝ × ℝ => forth q.2 ((c, q.1) : ℝ × ℝ)) K = ∅ := by
  rw [eq_empty_iff_forall_notMem]
  rintro p ⟨-, hp⟩
  exact hp ⟨L, hasStrictFDerivAt_upright c p⟩

theorem continuous_back : Continuous fun p : (ℝ × ℝ) × ℝ => back p.2 p.1 := by
  unfold back
  fun_prop

theorem isOpenMap_back (t : ℝ) : IsOpenMap (back t) :=
  (Homeomorph.subRight (t • v)).isOpenMap

theorem isClosed_B : IsClosed B := isClosed_Icc.prod isClosed_Icc

theorem regular_B : B ⊆ closure (interior B) := by
  have h : closure (interior (Icc (0 : ℝ) 1 ×ˢ Icc (0 : ℝ) 1)) =
      Icc (0 : ℝ) 1 ×ˢ Icc (0 : ℝ) 1 := by
    rw [interior_prod_eq, interior_Icc, closure_prod_eq, closure_Ioo (zero_ne_one' ℝ)]
  exact h.ge

/-- **The candidates.** Every boundary point of the sweep is on one of the six lines, by
the theorem on swept faces applied to the square's four edges: an upright edge gives its
place at the start and at the end and the tracks of its two end points, and has no
envelope; a level edge slides along itself and is its own envelope. -/
theorem candidates : frontier S ⊆ M := by
  have hfaces : frontier B ⊆ ⋃ i, σ i '' Icc (0 : ℝ) 1 := by
    show frontier (Icc (0 : ℝ) 1 ×ˢ Icc (0 : ℝ) 1) ⊆ _
    rw [frontier_prod_eq, closure_Icc, frontier_Icc zero_le_one]
    rintro ⟨a, b⟩ (⟨ha, hb⟩ | ⟨ha, hb⟩)
    · rcases hb with hb | hb
      · have hb' : b = 0 := hb
        subst hb'
        exact mem_iUnion.2 ⟨.bottom, a, ha, rfl⟩
      · have hb' : b = 1 := hb
        subst hb'
        exact mem_iUnion.2 ⟨.top, a, ha, rfl⟩
    · rcases ha with ha | ha
      · have ha' : a = 0 := ha
        subst ha'
        exact mem_iUnion.2 ⟨.left, b, hb, rfl⟩
      · have ha' : a = 1 := ha
        subst ha'
        exact mem_iUnion.2 ⟨.right, b, hb, rfl⟩
  have h := frontier_sweep_faces (U := ℝ) (ψ := back) (M := forth) (σ := σ)
    (D := fun _ => Icc (0 : ℝ) 1) isClosed_B continuous_back
    (fun t x => by simp [forth, back]) (fun t y => by simp [forth, back]) hfaces
    (fun i => by
      rintro _ ⟨u, hu, rfl⟩
      cases i
      · exact ⟨⟨le_rfl, zero_le_one⟩, hu⟩
      · exact ⟨⟨zero_le_one, le_rfl⟩, hu⟩
      · exact ⟨hu, ⟨le_rfl, zero_le_one⟩⟩
      · exact ⟨hu, ⟨zero_le_one, le_rfl⟩⟩)
    (fun _ => isCompact_Icc)
    (fun i => by
      apply Continuous.continuousOn
      cases i <;> (simp only [forth, σ]; fun_prop))
  intro x hx
  obtain ⟨i, hi⟩ := mem_iUnion.1 (h hx)
  rcases hi with ((hi | hi) | hi) | hi
  · obtain ⟨⟨u, t⟩, ⟨hu, ht⟩, rfl⟩ := hi
    have ht' : t = 0 := ht
    subst ht'
    cases i
    · exact upright_start (Or.inl rfl) hu
    · exact upright_start (Or.inr rfl) hu
    · exact level_any (Or.inl rfl) hu ⟨le_rfl, zero_le_one⟩
    · exact level_any (Or.inr rfl) hu ⟨le_rfl, zero_le_one⟩
  · obtain ⟨⟨u, t⟩, ⟨hu, ht⟩, rfl⟩ := hi
    have ht' : t = 1 := ht
    subst ht'
    cases i
    · exact upright_end (Or.inl rfl) hu
    · exact upright_end (Or.inr rfl) hu
    · exact level_any (Or.inl rfl) hu ⟨zero_le_one, le_rfl⟩
    · exact level_any (Or.inr rfl) hu ⟨zero_le_one, le_rfl⟩
  · obtain ⟨⟨u, t⟩, ⟨hu, ht⟩, rfl⟩ := hi
    have hu' : u ∈ Icc (0 : ℝ) 1 := isClosed_Icc.closure_subset (frontier_subset_closure hu)
    cases i
    · exact upright_track (Or.inl rfl) hu ht
    · exact upright_track (Or.inr rfl) hu ht
    · exact level_any (Or.inl rfl) hu' ht
    · exact level_any (Or.inr rfl) hu' ht
  · obtain ⟨⟨u, t⟩, hp, rfl⟩ := hi
    cases i
    · have hp' : (u, t) ∈ criticalSet (fun q : ℝ × ℝ => forth q.2 (((0 : ℝ), q.1) : ℝ × ℝ))
          (Icc (0 : ℝ) 1 ×ˢ Icc (0 : ℝ) 1) := hp
      rw [criticalSet_upright] at hp'
      exact absurd hp' (notMem_empty _)
    · have hp' : (u, t) ∈ criticalSet (fun q : ℝ × ℝ => forth q.2 (((1 : ℝ), q.1) : ℝ × ℝ))
          (Icc (0 : ℝ) 1 ×ˢ Icc (0 : ℝ) 1) := hp
      rw [criticalSet_upright] at hp'
      exact absurd hp' (notMem_empty _)
    · exact level_any (Or.inl rfl) hp.1.1 hp.1.2
    · exact level_any (Or.inr rfl) hp.1.1 hp.1.2

/-! ### The cuts and the pieces -/

/-- The cuts: the eight points where an upright meets a level line. -/
def C : Set (ℝ × ℝ) :=
  {p | (p.1 = 0 ∨ p.1 = 1 / 2 ∨ p.1 = 1 ∨ p.1 = 3 / 2) ∧ (p.2 = 0 ∨ p.2 = 1)}

/-- An upright open segment at the abscissa `c`. -/
def upright (c : ℝ) : Set (ℝ × ℝ) := {p | p.1 = c ∧ p.2 ∈ Ioo (0 : ℝ) 1}

/-- A level open segment at the height `c`, between the abscissas `a` and `b`. -/
def level (c a b : ℝ) : Set (ℝ × ℝ) := {p | p.2 = c ∧ p.1 ∈ Ioo a b}

/-- The ten pieces: four uprights, three thirds of the bottom, three thirds of the top. -/
inductive Piece
  | u0 | u1 | u2 | u3 | b0 | b1 | b2 | t0 | t1 | t2
  deriving DecidableEq

/-- The pieces as sets. -/
noncomputable def P : Piece → Set (ℝ × ℝ)
  | .u0 => upright 0
  | .u1 => upright (1 / 2)
  | .u2 => upright 1
  | .u3 => upright (3 / 2)
  | .b0 => level 0 0 (1 / 2)
  | .b1 => level 0 (1 / 2) 1
  | .b2 => level 0 1 (3 / 2)
  | .t0 => level 1 0 (1 / 2)
  | .t1 => level 1 (1 / 2) 1
  | .t2 => level 1 1 (3 / 2)

theorem isPreconnected_upright (c : ℝ) : IsPreconnected (upright c) := by
  have h : upright c = (fun y : ℝ => (c, y)) '' Ioo (0 : ℝ) 1 := by
    ext ⟨a, b⟩
    constructor
    · rintro ⟨h1, h2⟩
      exact ⟨b, h2, Prod.ext h1.symm rfl⟩
    · rintro ⟨y, hy, h⟩
      have ha : c = a := congrArg Prod.fst h
      have hb : y = b := congrArg Prod.snd h
      exact ⟨ha.symm, hb ▸ hy⟩
  rw [h]
  exact isPreconnected_Ioo.image _ (by fun_prop : Continuous fun y : ℝ => (c, y)).continuousOn

theorem isPreconnected_level (c a b : ℝ) : IsPreconnected (level c a b) := by
  have h : level c a b = (fun x : ℝ => (x, c)) '' Ioo a b := by
    ext ⟨x, y⟩
    constructor
    · rintro ⟨h1, h2⟩
      exact ⟨x, h2, Prod.ext rfl h1.symm⟩
    · rintro ⟨z, hz, h⟩
      have hx : z = x := congrArg Prod.fst h
      have hy : c = y := congrArg Prod.snd h
      exact ⟨hy.symm, hx ▸ hz⟩
  rw [h]
  exact isPreconnected_Ioo.image _ (by fun_prop : Continuous fun x : ℝ => (x, c)).continuousOn

/-- The gaps between neighbouring uprights hold no upright. -/
theorem gap {a b : ℝ}
    (h : (a = 0 ∧ b = 1 / 2) ∨ (a = 1 / 2 ∧ b = 1) ∨ (a = 1 ∧ b = 3 / 2)) :
    Ioo a b ⊆ Icc (0 : ℝ) (3 / 2) ∧
      ∀ x ∈ Ioo a b, x ≠ 0 ∧ x ≠ 1 / 2 ∧ x ≠ 1 ∧ x ≠ 3 / 2 := by
  rcases h with ⟨rfl, rfl⟩ | ⟨rfl, rfl⟩ | ⟨rfl, rfl⟩
  all_goals
    refine ⟨fun x hx => ⟨by linarith [hx.1], by linarith [hx.2]⟩, fun x hx => ?_⟩
    refine ⟨?_, ?_, ?_, ?_⟩ <;> intro h <;> linarith [hx.1, hx.2]

theorem upright_subset {c : ℝ} (hc : c = 0 ∨ c = 1 / 2 ∨ c = 1 ∨ c = 3 / 2) :
    upright c ⊆ M \ C := by
  rintro ⟨x, y⟩ ⟨hx, hy⟩
  have hx' : x = c := hx
  have hy1 : 0 < y := hy.1
  have hy2 : y < 1 := hy.2
  refine ⟨Or.inl ⟨?_, ⟨hy1.le, hy2.le⟩⟩, ?_⟩
  · show x = 0 ∨ x = 1 / 2 ∨ x = 1 ∨ x = 3 / 2
    rw [hx']
    exact hc
  · rintro ⟨-, h⟩
    have h' : y = 0 ∨ y = 1 := h
    rcases h' with h' | h' <;> linarith

theorem level_subset {c a b : ℝ} (hc : c = 0 ∨ c = 1) (hin : Ioo a b ⊆ Icc (0 : ℝ) (3 / 2))
    (hgap : ∀ x ∈ Ioo a b, x ≠ 0 ∧ x ≠ 1 / 2 ∧ x ≠ 1 ∧ x ≠ 3 / 2) :
    level c a b ⊆ M \ C := by
  rintro ⟨x, y⟩ ⟨hy, hx⟩
  have hy' : y = c := hy
  obtain ⟨g0, g1, g2, g3⟩ := hgap x hx
  refine ⟨Or.inr ⟨?_, hin hx⟩, ?_⟩
  · show y = 0 ∨ y = 1
    rw [hy']
    exact hc
  · rintro ⟨h, -⟩
    have h' : x = 0 ∨ x = 1 / 2 ∨ x = 1 ∨ x = 3 / 2 := h
    rcases h' with h' | h' | h' | h'
    · exact g0 h'
    · exact g1 h'
    · exact g2 h'
    · exact g3 h'

theorem isPreconnected_P (i : Piece) : IsPreconnected (P i) := by
  cases i <;> first
    | exact isPreconnected_upright _
    | exact isPreconnected_level _ _ _

theorem P_subset (i : Piece) : P i ⊆ M \ C := by
  cases i
  · exact upright_subset (Or.inl rfl)
  · exact upright_subset (Or.inr (Or.inl rfl))
  · exact upright_subset (Or.inr (Or.inr (Or.inl rfl)))
  · exact upright_subset (Or.inr (Or.inr (Or.inr rfl)))
  · exact level_subset (Or.inl rfl) (gap (Or.inl ⟨rfl, rfl⟩)).1 (gap (Or.inl ⟨rfl, rfl⟩)).2
  · exact level_subset (Or.inl rfl) (gap (Or.inr (Or.inl ⟨rfl, rfl⟩))).1
      (gap (Or.inr (Or.inl ⟨rfl, rfl⟩))).2
  · exact level_subset (Or.inl rfl) (gap (Or.inr (Or.inr ⟨rfl, rfl⟩))).1
      (gap (Or.inr (Or.inr ⟨rfl, rfl⟩))).2
  · exact level_subset (Or.inr rfl) (gap (Or.inl ⟨rfl, rfl⟩)).1 (gap (Or.inl ⟨rfl, rfl⟩)).2
  · exact level_subset (Or.inr rfl) (gap (Or.inr (Or.inl ⟨rfl, rfl⟩))).1
      (gap (Or.inr (Or.inl ⟨rfl, rfl⟩))).2
  · exact level_subset (Or.inr rfl) (gap (Or.inr (Or.inr ⟨rfl, rfl⟩))).1
      (gap (Or.inr (Or.inr ⟨rfl, rfl⟩))).2

/-- Cut at the eight points, the candidates are the ten pieces. -/
theorem cover : M \ C = ⋃ i, P i := by
  apply Subset.antisymm
  · rintro ⟨x, y⟩ ⟨hM, hC⟩
    rcases hM with ⟨h1, h2⟩ | ⟨h2, h1⟩
    · have h1' : x = 0 ∨ x = 1 / 2 ∨ x = 1 ∨ x = 3 / 2 := h1
      have h2' : y ∈ Icc (0 : ℝ) 1 := h2
      have hy : y ∈ Ioo (0 : ℝ) 1 :=
        ⟨lt_of_le_of_ne h2'.1 fun h => hC ⟨h1, Or.inl h.symm⟩,
          lt_of_le_of_ne h2'.2 fun h => hC ⟨h1, Or.inr h⟩⟩
      rcases h1' with h | h | h | h
      · exact mem_iUnion.2 ⟨.u0, h, hy⟩
      · exact mem_iUnion.2 ⟨.u1, h, hy⟩
      · exact mem_iUnion.2 ⟨.u2, h, hy⟩
      · exact mem_iUnion.2 ⟨.u3, h, hy⟩
    · have h2' : y = 0 ∨ y = 1 := h2
      have h1' : x ∈ Icc (0 : ℝ) (3 / 2) := h1
      have n0 : x ≠ 0 := fun h => hC ⟨Or.inl h, h2⟩
      have n1 : x ≠ 1 / 2 := fun h => hC ⟨Or.inr (Or.inl h), h2⟩
      have n2 : x ≠ 1 := fun h => hC ⟨Or.inr (Or.inr (Or.inl h)), h2⟩
      have n3 : x ≠ 3 / 2 := fun h => hC ⟨Or.inr (Or.inr (Or.inr h)), h2⟩
      have hx0 : 0 < x := lt_of_le_of_ne h1'.1 (Ne.symm n0)
      have hx3 : x < 3 / 2 := lt_of_le_of_ne h1'.2 n3
      rcases lt_or_gt_of_ne n1 with hlt | hgt
      · rcases h2' with h | h
        · exact mem_iUnion.2 ⟨.b0, h, hx0, hlt⟩
        · exact mem_iUnion.2 ⟨.t0, h, hx0, hlt⟩
      · rcases lt_or_gt_of_ne n2 with hlt2 | hgt2
        · rcases h2' with h | h
          · exact mem_iUnion.2 ⟨.b1, h, hgt, hlt2⟩
          · exact mem_iUnion.2 ⟨.t1, h, hgt, hlt2⟩
        · rcases h2' with h | h
          · exact mem_iUnion.2 ⟨.b2, h, hgt2, hx3⟩
          · exact mem_iUnion.2 ⟨.t2, h, hgt2, hx3⟩
  · intro p hp
    obtain ⟨i, hi⟩ := mem_iUnion.1 hp
    exact P_subset i hi

/-! ### Each piece is a single sheet -/

/-- The chart for an upright: along it, and across it. -/
noncomputable def chartU (c : ℝ) (q : ℝ × ℝ) : ℝ × ℝ := (c + q.2, q.1)

/-- The chart for a level line: along it, and across it. -/
noncomputable def chartL (c : ℝ) (q : ℝ × ℝ) : ℝ × ℝ := (q.1, c + q.2)

theorem chartU_mid (c b : ℝ) : chartU c (b, 0) = (c, b) :=
  Prod.ext (by show c + 0 = c; ring) rfl

theorem chartL_mid (c x : ℝ) : chartL c (x, 0) = (x, c) :=
  Prod.ext rfl (by show c + 0 = c; ring)

/-- The window on an upright: a strip of half-width `r` about it, and the strip's two
halves. -/
theorem twoSided_upright {c r : ℝ} (hr : 0 < r)
    (hM : ∀ p ∈ Ioo (c - r) (c + r) ×ˢ Ioo (0 : ℝ) 1, p ∈ M ↔ p.1 = c) :
    TwoSided M (chartU c '' (Ioo (0 : ℝ) 1 ×ˢ Ioo (-r) r))
      (chartU c '' (Ioo (0 : ℝ) 1 ×ˢ Ioo (0 : ℝ) r))
      (chartU c '' (Ioo (0 : ℝ) 1 ×ˢ Ioo (-r) (0 : ℝ))) := by
  have hcont : ContinuousOn (chartU c) (Ioo (0 : ℝ) 1 ×ˢ Ioo (-r) r) := by
    apply Continuous.continuousOn
    unfold chartU
    fun_prop
  have himg : chartU c '' (Ioo (0 : ℝ) 1 ×ˢ Ioo (-r) r) =
      Ioo (c - r) (c + r) ×ˢ Ioo (0 : ℝ) 1 := by
    ext ⟨x, y⟩
    constructor
    · rintro ⟨⟨q, s⟩, ⟨hq, hs⟩, heq⟩
      have hx : c + s = x := congrArg Prod.fst heq
      have hy : q = y := congrArg Prod.snd heq
      have hs1 : -r < s := hs.1
      have hs2 : s < r := hs.2
      exact ⟨⟨by linarith, by linarith⟩, hy ▸ hq⟩
    · rintro ⟨hx, hy⟩
      have hx1 : c - r < x := hx.1
      have hx2 : x < c + r := hx.2
      exact ⟨(y, x - c), ⟨hy, ⟨by linarith, by linarith⟩⟩,
        Prod.ext (by show c + (x - c) = x; ring) rfl⟩
  have hopen : IsOpen (chartU c '' (Ioo (0 : ℝ) 1 ×ˢ Ioo (-r) r)) := by
    rw [himg]
    exact isOpen_Ioo.prod isOpen_Ioo
  have hMφ : ∀ p ∈ Ioo (0 : ℝ) 1 ×ˢ Ioo (-r) r, chartU c p ∈ M ↔ p.2 = 0 := by
    rintro ⟨q, s⟩ ⟨hq, hs⟩
    have hs1 : -r < s := hs.1
    have hs2 : s < r := hs.2
    have hmem : chartU c (q, s) ∈ Ioo (c - r) (c + r) ×ˢ Ioo (0 : ℝ) 1 :=
      ⟨⟨by show c - r < c + s; linarith, by show c + s < c + r; linarith⟩, hq⟩
    refine (hM _ hmem).trans ?_
    show c + s = c ↔ s = 0
    constructor <;> intro h <;> linarith
  exact twoSided_of_chart (chartU c) hr isPreconnected_Ioo hcont hopen hMφ

theorem isSheetAt_upright {c r : ℝ} (hr : 0 < r)
    (hM : ∀ p ∈ Ioo (c - r) (c + r) ×ˢ Ioo (0 : ℝ) 1, p ∈ M ↔ p.1 = c) :
    ∀ p ∈ upright c, IsSheetAt M p := by
  rintro ⟨a, b⟩ ⟨ha, hb⟩
  have ha' : a = c := ha
  subst ha'
  refine ⟨_, _, _, ?_, twoSided_upright hr hM⟩
  exact ⟨(b, 0), ⟨hb, by linarith, hr⟩, chartU_mid a b⟩

/-- The window on a level piece: a band of half-height `r` about it, and the band's two
halves. -/
theorem twoSided_level {c a b r : ℝ} (hr : 0 < r)
    (hM : ∀ p ∈ Ioo a b ×ˢ Ioo (c - r) (c + r), p ∈ M ↔ p.2 = c) :
    TwoSided M (chartL c '' (Ioo a b ×ˢ Ioo (-r) r)) (chartL c '' (Ioo a b ×ˢ Ioo (0 : ℝ) r))
      (chartL c '' (Ioo a b ×ˢ Ioo (-r) (0 : ℝ))) := by
  have hcont : ContinuousOn (chartL c) (Ioo a b ×ˢ Ioo (-r) r) := by
    apply Continuous.continuousOn
    unfold chartL
    fun_prop
  have himg : chartL c '' (Ioo a b ×ˢ Ioo (-r) r) = Ioo a b ×ˢ Ioo (c - r) (c + r) := by
    ext ⟨x', y'⟩
    constructor
    · rintro ⟨⟨q, s⟩, ⟨hq, hs⟩, heq⟩
      have hx' : q = x' := congrArg Prod.fst heq
      have hy' : c + s = y' := congrArg Prod.snd heq
      have hs1 : -r < s := hs.1
      have hs2 : s < r := hs.2
      exact ⟨hx' ▸ hq, ⟨by linarith, by linarith⟩⟩
    · rintro ⟨hx', hy'⟩
      have hy1 : c - r < y' := hy'.1
      have hy2 : y' < c + r := hy'.2
      exact ⟨(x', y' - c), ⟨hx', ⟨by linarith, by linarith⟩⟩,
        Prod.ext rfl (by show c + (y' - c) = y'; ring)⟩
  have hopen : IsOpen (chartL c '' (Ioo a b ×ˢ Ioo (-r) r)) := by
    rw [himg]
    exact isOpen_Ioo.prod isOpen_Ioo
  have hMφ : ∀ p ∈ Ioo a b ×ˢ Ioo (-r) r, chartL c p ∈ M ↔ p.2 = 0 := by
    rintro ⟨q, s⟩ ⟨hq, hs⟩
    have hs1 : -r < s := hs.1
    have hs2 : s < r := hs.2
    have hmem : chartL c (q, s) ∈ Ioo a b ×ˢ Ioo (c - r) (c + r) :=
      ⟨hq, ⟨by show c - r < c + s; linarith, by show c + s < c + r; linarith⟩⟩
    refine (hM _ hmem).trans ?_
    show c + s = c ↔ s = 0
    constructor <;> intro h <;> linarith
  exact twoSided_of_chart (chartL c) hr isPreconnected_Ioo hcont hopen hMφ

theorem isSheetAt_level {c a b r : ℝ} (hr : 0 < r)
    (hM : ∀ p ∈ Ioo a b ×ˢ Ioo (c - r) (c + r), p ∈ M ↔ p.2 = c) :
    ∀ p ∈ level c a b, IsSheetAt M p := by
  rintro ⟨x, y⟩ ⟨hy, hx⟩
  have hy' : y = c := hy
  subst hy'
  refine ⟨_, _, _, ?_, twoSided_level hr hM⟩
  exact ⟨(x, 0), ⟨hx, by linarith, hr⟩, chartL_mid y x⟩

/-- Within half a step of an upright, between the level lines, the candidates are that
upright alone. -/
theorem window_upright {c : ℝ} (hc : c = 0 ∨ c = 1 / 2 ∨ c = 1 ∨ c = 3 / 2) :
    ∀ p ∈ Ioo (c - 1 / 2) (c + 1 / 2) ×ˢ Ioo (0 : ℝ) 1, p ∈ M ↔ p.1 = c := by
  rintro ⟨x, y⟩ ⟨hx, hy⟩
  have hx1 : c - 1 / 2 < x := hx.1
  have hx2 : x < c + 1 / 2 := hx.2
  have hy1 : 0 < y := hy.1
  have hy2 : y < 1 := hy.2
  constructor
  · rintro (⟨h, -⟩ | ⟨h, -⟩)
    · have h' : x = 0 ∨ x = 1 / 2 ∨ x = 1 ∨ x = 3 / 2 := h
      show x = c
      rcases hc with rfl | rfl | rfl | rfl <;> rcases h' with h' | h' | h' | h' <;> linarith
    · have h' : y = 0 ∨ y = 1 := h
      show x = c
      rcases h' with h' | h' <;> linarith
  · intro h
    have h' : x = c := h
    refine Or.inl ⟨?_, ⟨hy1.le, hy2.le⟩⟩
    show x = 0 ∨ x = 1 / 2 ∨ x = 1 ∨ x = 3 / 2
    rw [h']
    exact hc

/-- Within a step of a level line, over a gap between uprights, the candidates are that
level line alone. -/
theorem window_level {c a b : ℝ} (hc : c = 0 ∨ c = 1) (hin : Ioo a b ⊆ Icc (0 : ℝ) (3 / 2))
    (hgap : ∀ x ∈ Ioo a b, x ≠ 0 ∧ x ≠ 1 / 2 ∧ x ≠ 1 ∧ x ≠ 3 / 2) :
    ∀ p ∈ Ioo a b ×ˢ Ioo (c - 1) (c + 1), p ∈ M ↔ p.2 = c := by
  rintro ⟨x, y⟩ ⟨hx, hy⟩
  have hy1 : c - 1 < y := hy.1
  have hy2 : y < c + 1 := hy.2
  obtain ⟨g0, g1, g2, g3⟩ := hgap x hx
  constructor
  · rintro (⟨h, -⟩ | ⟨h, -⟩)
    · have h' : x = 0 ∨ x = 1 / 2 ∨ x = 1 ∨ x = 3 / 2 := h
      rcases h' with h' | h' | h' | h'
      · exact absurd h' g0
      · exact absurd h' g1
      · exact absurd h' g2
      · exact absurd h' g3
    · have h' : y = 0 ∨ y = 1 := h
      show y = c
      rcases hc with rfl | rfl <;> rcases h' with h' | h' <;> linarith
  · intro h
    have h' : y = c := h
    refine Or.inr ⟨?_, hin hx⟩
    show y = 0 ∨ y = 1
    rw [h']
    exact hc

theorem isSheetAt_P (i : Piece) : ∀ p ∈ P i, IsSheetAt M p := by
  cases i
  · exact isSheetAt_upright (by norm_num) (window_upright (Or.inl rfl))
  · exact isSheetAt_upright (by norm_num) (window_upright (Or.inr (Or.inl rfl)))
  · exact isSheetAt_upright (by norm_num) (window_upright (Or.inr (Or.inr (Or.inl rfl))))
  · exact isSheetAt_upright (by norm_num) (window_upright (Or.inr (Or.inr (Or.inr rfl))))
  · exact isSheetAt_level one_pos (window_level (Or.inl rfl) (gap (Or.inl ⟨rfl, rfl⟩)).1
      (gap (Or.inl ⟨rfl, rfl⟩)).2)
  · exact isSheetAt_level one_pos (window_level (Or.inl rfl)
      (gap (Or.inr (Or.inl ⟨rfl, rfl⟩))).1 (gap (Or.inr (Or.inl ⟨rfl, rfl⟩))).2)
  · exact isSheetAt_level one_pos (window_level (Or.inl rfl)
      (gap (Or.inr (Or.inr ⟨rfl, rfl⟩))).1 (gap (Or.inr (Or.inr ⟨rfl, rfl⟩))).2)
  · exact isSheetAt_level one_pos (window_level (Or.inr rfl) (gap (Or.inl ⟨rfl, rfl⟩)).1
      (gap (Or.inl ⟨rfl, rfl⟩)).2)
  · exact isSheetAt_level one_pos (window_level (Or.inr rfl)
      (gap (Or.inr (Or.inl ⟨rfl, rfl⟩))).1 (gap (Or.inr (Or.inl ⟨rfl, rfl⟩))).2)
  · exact isSheetAt_level one_pos (window_level (Or.inr rfl)
      (gap (Or.inr (Or.inr ⟨rfl, rfl⟩))).1 (gap (Or.inr (Or.inr ⟨rfl, rfl⟩))).2)

/-! ### Which pieces are kept: two probes each -/

theorem isClosed_S : IsClosed S := isClosed_sweep isClosed_B continuous_back

theorem regular_S : S ⊆ closure (interior S) :=
  (closure_interior_sweep isClosed_B regular_B continuous_back isOpenMap_back).ge

/-- Whether a point is in the sweep. This is the one test the trim asks of the solid. -/
theorem mem_S_iff (x y : ℝ) :
    ((x, y) : ℝ × ℝ) ∈ S ↔ (0 ≤ x ∧ x ≤ 3 / 2) ∧ (0 ≤ y ∧ y ≤ 1) := by
  rw [S_eq]
  exact Iff.rfl

theorem upright_nonempty (c : ℝ) : ((c, 1 / 2) : ℝ × ℝ) ∈ upright c :=
  ⟨rfl, by show (0 : ℝ) < 1 / 2; norm_num, by show (1 / 2 : ℝ) < 1; norm_num⟩

theorem level_nonempty (c : ℝ) {a b : ℝ} (hab : a < b) :
    (((a + b) / 2, c) : ℝ × ℝ) ∈ level c a b :=
  ⟨rfl, by show a < (a + b) / 2; linarith, by show (a + b) / 2 < b; linarith⟩

/-- An upright is settled by two probes, a quarter step to either side of its middle. -/
theorem upright_decided {c : ℝ} (hc : c = 0 ∨ c = 1 / 2 ∨ c = 1 ∨ c = 3 / 2) :
    (upright c ⊆ frontier S ∧
        (((c + 1 / 4, 1 / 2) : ℝ × ℝ) ∈ S ↔ ((c - 1 / 4, 1 / 2) : ℝ × ℝ) ∉ S)) ∨
      (Disjoint (upright c) (frontier S) ∧
        ¬ (((c + 1 / 4, 1 / 2) : ℝ × ℝ) ∈ S ↔ ((c - 1 / 4, 1 / 2) : ℝ × ℝ) ∉ S)) := by
  have hU := twoSided_upright (c := c) (r := 1 / 2) (by norm_num) (window_upright hc)
  refine piece_trim_two_probes isClosed_S regular_S candidates (isPreconnected_upright c)
    (fun p hp => (upright_subset hc hp).1)
    (isSheetAt_upright (by norm_num) (window_upright hc)) (upright_nonempty c) hU ?_ ?_ ?_
  · exact ⟨(1 / 2, 0), ⟨⟨by norm_num, by norm_num⟩, ⟨by norm_num, by norm_num⟩⟩,
      chartU_mid c (1 / 2)⟩
  · exact ⟨(1 / 2, 1 / 4), ⟨⟨by norm_num, by norm_num⟩, ⟨by norm_num, by norm_num⟩⟩, rfl⟩
  · exact ⟨(1 / 2, -(1 / 4)), ⟨⟨by norm_num, by norm_num⟩, ⟨by norm_num, by norm_num⟩⟩,
      Prod.ext (by show c + -(1 / 4) = c - 1 / 4; ring) rfl⟩

/-- A level piece is settled by two probes, half a step above and below its middle. -/
theorem level_decided {c a b : ℝ} (hc : c = 0 ∨ c = 1) (hab : a < b)
    (hin : Ioo a b ⊆ Icc (0 : ℝ) (3 / 2))
    (hgap : ∀ x ∈ Ioo a b, x ≠ 0 ∧ x ≠ 1 / 2 ∧ x ≠ 1 ∧ x ≠ 3 / 2) :
    (level c a b ⊆ frontier S ∧
        ((((a + b) / 2, c + 1 / 2) : ℝ × ℝ) ∈ S ↔ (((a + b) / 2, c - 1 / 2) : ℝ × ℝ) ∉ S)) ∨
      (Disjoint (level c a b) (frontier S) ∧
        ¬ ((((a + b) / 2, c + 1 / 2) : ℝ × ℝ) ∈ S ↔
          (((a + b) / 2, c - 1 / 2) : ℝ × ℝ) ∉ S)) := by
  have hU := twoSided_level (c := c) (a := a) (b := b) (r := 1) one_pos
    (window_level hc hin hgap)
  have hm1 : a < (a + b) / 2 := by linarith
  have hm2 : (a + b) / 2 < b := by linarith
  refine piece_trim_two_probes isClosed_S regular_S candidates (isPreconnected_level c a b)
    (fun p hp => (level_subset hc hin hgap hp).1)
    (isSheetAt_level one_pos (window_level hc hin hgap)) (level_nonempty c hab) hU ?_ ?_ ?_
  · exact ⟨((a + b) / 2, 0), ⟨⟨hm1, hm2⟩, ⟨by norm_num, by norm_num⟩⟩,
      chartL_mid c ((a + b) / 2)⟩
  · exact ⟨((a + b) / 2, 1 / 2), ⟨⟨hm1, hm2⟩, ⟨by norm_num, by norm_num⟩⟩, rfl⟩
  · exact ⟨((a + b) / 2, -(1 / 2)), ⟨⟨hm1, hm2⟩, ⟨by norm_num, by norm_num⟩⟩,
      Prod.ext rfl (by show c + -(1 / 2) = c - 1 / 2; ring)⟩

/-- A kept upright: the sweep holds one probe and not the other. -/
theorem upright_kept {c : ℝ} (hc : c = 0 ∨ c = 1 / 2 ∨ c = 1 ∨ c = 3 / 2)
    (hpar : ((c + 1 / 4, 1 / 2) : ℝ × ℝ) ∈ S ↔ ((c - 1 / 4, 1 / 2) : ℝ × ℝ) ∉ S) :
    ∃ x ∈ upright c, x ∈ frontier S := by
  rcases upright_decided hc with ⟨h, -⟩ | ⟨-, hn⟩
  · exact ⟨_, upright_nonempty c, h (upright_nonempty c)⟩
  · exact absurd hpar hn

/-- A dropped upright: the sweep holds both probes. -/
theorem upright_dropped {c : ℝ} (hc : c = 0 ∨ c = 1 / 2 ∨ c = 1 ∨ c = 3 / 2)
    (hpar : ¬ (((c + 1 / 4, 1 / 2) : ℝ × ℝ) ∈ S ↔ ((c - 1 / 4, 1 / 2) : ℝ × ℝ) ∉ S)) :
    ¬ ∃ x ∈ upright c, x ∈ frontier S := by
  rintro ⟨x, hx, hf⟩
  rcases upright_decided hc with ⟨-, h⟩ | ⟨hd, -⟩
  · exact hpar h
  · exact Set.disjoint_left.1 hd hx hf

/-- A kept level piece. -/
theorem level_kept {c a b : ℝ} (hc : c = 0 ∨ c = 1) (hab : a < b)
    (hin : Ioo a b ⊆ Icc (0 : ℝ) (3 / 2))
    (hgap : ∀ x ∈ Ioo a b, x ≠ 0 ∧ x ≠ 1 / 2 ∧ x ≠ 1 ∧ x ≠ 3 / 2)
    (hpar : (((a + b) / 2, c + 1 / 2) : ℝ × ℝ) ∈ S ↔ (((a + b) / 2, c - 1 / 2) : ℝ × ℝ) ∉ S) :
    ∃ x ∈ level c a b, x ∈ frontier S := by
  rcases level_decided hc hab hin hgap with ⟨h, -⟩ | ⟨-, hn⟩
  · exact ⟨_, level_nonempty c hab, h (level_nonempty c hab)⟩
  · exact absurd hpar hn

/-- A piece has a point on the boundary unless it is one of the two inner uprights. Each
case is settled by whether the sweep holds the piece's two probes. -/
theorem kept_iff (i : Piece) : (∃ x ∈ P i, x ∈ frontier S) ↔ (i ≠ .u1 ∧ i ≠ .u2) := by
  cases i
  · exact ⟨fun _ => by decide, fun _ => upright_kept (c := 0) (Or.inl rfl)
      (by simp only [mem_S_iff]; norm_num)⟩
  · exact ⟨fun h => absurd h (upright_dropped (c := 1 / 2) (Or.inr (Or.inl rfl))
      (by simp only [mem_S_iff]; norm_num)), fun h => absurd rfl h.1⟩
  · exact ⟨fun h => absurd h (upright_dropped (c := 1) (Or.inr (Or.inr (Or.inl rfl)))
      (by simp only [mem_S_iff]; norm_num)), fun h => absurd rfl h.2⟩
  · exact ⟨fun _ => by decide, fun _ => upright_kept (c := 3 / 2) (Or.inr (Or.inr (Or.inr rfl)))
      (by simp only [mem_S_iff]; norm_num)⟩
  · exact ⟨fun _ => by decide, fun _ => level_kept (c := 0) (a := 0) (b := 1 / 2) (Or.inl rfl)
      (by norm_num) (gap (Or.inl ⟨rfl, rfl⟩)).1 (gap (Or.inl ⟨rfl, rfl⟩)).2
      (by simp only [mem_S_iff]; norm_num)⟩
  · exact ⟨fun _ => by decide, fun _ => level_kept (c := 0) (a := 1 / 2) (b := 1) (Or.inl rfl)
      (by norm_num) (gap (Or.inr (Or.inl ⟨rfl, rfl⟩))).1 (gap (Or.inr (Or.inl ⟨rfl, rfl⟩))).2
      (by simp only [mem_S_iff]; norm_num)⟩
  · exact ⟨fun _ => by decide, fun _ => level_kept (c := 0) (a := 1) (b := 3 / 2) (Or.inl rfl)
      (by norm_num) (gap (Or.inr (Or.inr ⟨rfl, rfl⟩))).1 (gap (Or.inr (Or.inr ⟨rfl, rfl⟩))).2
      (by simp only [mem_S_iff]; norm_num)⟩
  · exact ⟨fun _ => by decide, fun _ => level_kept (c := 1) (a := 0) (b := 1 / 2) (Or.inr rfl)
      (by norm_num) (gap (Or.inl ⟨rfl, rfl⟩)).1 (gap (Or.inl ⟨rfl, rfl⟩)).2
      (by simp only [mem_S_iff]; norm_num)⟩
  · exact ⟨fun _ => by decide, fun _ => level_kept (c := 1) (a := 1 / 2) (b := 1) (Or.inr rfl)
      (by norm_num) (gap (Or.inr (Or.inl ⟨rfl, rfl⟩))).1 (gap (Or.inr (Or.inl ⟨rfl, rfl⟩))).2
      (by simp only [mem_S_iff]; norm_num)⟩
  · exact ⟨fun _ => by decide, fun _ => level_kept (c := 1) (a := 1) (b := 3 / 2) (Or.inr rfl)
      (by norm_num) (gap (Or.inr (Or.inr ⟨rfl, rfl⟩))).1 (gap (Or.inr (Or.inr ⟨rfl, rfl⟩))).2
      (by simp only [mem_S_iff]; norm_num)⟩

/-- **The trim by sheets, applied to a pushed square.** Off the eight cut points, the
boundary of what the square sweeps is every piece of the candidates except the two inner
uprights: the square's right edge where it started and its left edge where it stopped. The
candidates come from the square's edges, each piece is settled by whether the sweep holds
two probe points, and the sweep's boundary is nowhere assumed. -/
theorem frontier_by_sheets :
    frontier S \ C = ⋃ i ∈ {i : Piece | i ≠ .u1 ∧ i ≠ .u2}, P i := by
  have h := trim_sweep_sheets (B := B) (ψ := back) isClosed_B regular_B continuous_back
    isOpenMap_back candidates C P cover isPreconnected_P (fun x hx => by
      have hx' : x ∈ ⋃ i, P i := by
        rw [← cover]
        exact hx
      obtain ⟨i, hi⟩ := mem_iUnion.1 hx'
      exact isSheetAt_P i x hi)
  have hk : {i : Piece | ∃ x ∈ P i, x ∈ frontier (sweep B back)} =
      {i : Piece | i ≠ .u1 ∧ i ≠ .u2} := by
    ext i
    exact kept_iff i
  rw [hk] at h
  exact h

/-- **The same answer, found directly.** The pieces the trim keeps are the outline of the
rectangle with its eight cut points taken out. -/
theorem frontier_by_sheets_eq_direct :
    (⋃ i ∈ {i : Piece | i ≠ .u1 ∧ i ≠ .u2}, P i) =
      (Icc (0 : ℝ) (3 / 2) ×ˢ ({0, 1} : Set ℝ) ∪ ({0, 3 / 2} : Set ℝ) ×ˢ Icc (0 : ℝ) 1) \ C := by
  rw [← frontier_by_sheets, frontier_S]

end BRep.Push
