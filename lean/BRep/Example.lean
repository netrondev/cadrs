/-
The smallest sweep that needs a trim, worked through: an interval of the line that goes out
and comes part of the way back. Its candidate sheets are three points; the trim keeps two.
Each trim theorem is applied to it and gives the boundary a direct computation gives.
-/
import BRep.SweepTrim

namespace BRep.Turnback

open Set Topology Filter

/-- Where the interval's middle is at the instant `t`: out to `9/8`, then back to `1`. -/
def c (t : ℝ) : ℝ := 3 * t - 2 * t ^ 2

/-- The interval of half-width `1` about `c t`: the function is not positive on it. -/
def G (x t : ℝ) : ℝ := (x - c t) ^ 2 - 1

/-! ### The function and its derivatives -/

theorem c_nonneg {t : ℝ} (ht : t ∈ Icc (0 : ℝ) 1) : 0 ≤ c t := by
  unfold c
  nlinarith [mul_nonneg ht.1 (sub_nonneg.2 ht.2)]

theorem c_le (t : ℝ) : c t ≤ 9 / 8 := by
  unfold c
  nlinarith [sq_nonneg (t - 3 / 4)]

theorem one_le_c {t : ℝ} (h1 : 1 / 2 ≤ t) (h2 : t ≤ 1) : 1 ≤ c t := by
  unfold c
  nlinarith [mul_nonneg (sub_nonneg.2 h1) (sub_nonneg.2 h2)]

theorem hasDerivAt_c (t : ℝ) : HasDerivAt c (3 - 4 * t) t := by
  have h1 : HasDerivAt (fun t : ℝ => 3 * t) 3 t := by
    simpa using (hasDerivAt_id t).const_mul (3 : ℝ)
  have h2 : HasDerivAt (fun t : ℝ => 2 * t ^ 2) (4 * t) t := by
    have h := (hasDerivAt_pow 2 t).const_mul (2 : ℝ)
    convert h using 1
    norm_num
    ring
  exact h1.sub h2

theorem hasDerivAt_G (x t : ℝ) : HasDerivAt (G x) (-2 * (x - c t) * (3 - 4 * t)) t := by
  have h3 : HasDerivAt (fun t => x - c t) (-(3 - 4 * t)) t := (hasDerivAt_c t).const_sub x
  have h4 := (h3.pow 2).sub_const (1 : ℝ)
  have hval : ((2 : ℕ) : ℝ) * (x - c t) ^ (2 - 1) * -(3 - 4 * t) =
      -2 * (x - c t) * (3 - 4 * t) := by
    norm_num
    ring
  rw [hval] at h4
  exact h4

theorem deriv_G (x t : ℝ) : deriv (G x) t = -2 * (x - c t) * (3 - 4 * t) :=
  (hasDerivAt_G x t).deriv

theorem hasDerivAt_deriv_G (x t : ℝ) :
    HasDerivAt (deriv (G x)) (2 * (3 - 4 * t) ^ 2 + 8 * (x - c t)) t := by
  have hfun : deriv (G x) = fun t => -2 * (x - c t) * (3 - 4 * t) := funext (deriv_G x)
  rw [hfun]
  have h3 : HasDerivAt (fun t => x - c t) (-(3 - 4 * t)) t := (hasDerivAt_c t).const_sub x
  have h5 : HasDerivAt (fun t : ℝ => 3 - 4 * t) (-4) t := by
    have h := ((hasDerivAt_id t).const_mul (4 : ℝ)).const_sub (3 : ℝ)
    simpa using h
  have h6 := (h3.const_mul (-2 : ℝ)).mul h5
  convert h6 using 1
  ring

theorem deriv2_G (x t : ℝ) : deriv (deriv (G x)) t = 2 * (3 - 4 * t) ^ 2 + 8 * (x - c t) :=
  (hasDerivAt_deriv_G x t).deriv

theorem hasDerivAt_G_space (x t : ℝ) : HasDerivAt (fun y => G y t) (2 * (x - c t)) x := by
  have h1 : HasDerivAt (fun y : ℝ => y - c t) 1 x := (hasDerivAt_id x).sub_const (c t)
  have h2 := (h1.pow 2).sub_const (1 : ℝ)
  have hval : ((2 : ℕ) : ℝ) * (x - c t) ^ (2 - 1) * 1 = 2 * (x - c t) := by
    norm_num
  rw [hval] at h2
  exact h2

theorem continuous_G : Continuous (Function.uncurry G) := by
  have h : Continuous fun p : ℝ × ℝ => (p.1 - (3 * p.2 - 2 * p.2 ^ 2)) ^ 2 - 1 := by fun_prop
  exact h

theorem differentiableAt_G (x t : ℝ) : DifferentiableAt ℝ (G x) t :=
  (hasDerivAt_G x t).differentiableAt

/-! ### The candidate sheets -/

/-- Every contact is one of three: the interval's left end at the start, its left end at the
end, its right end at the turn. The right end at the start and at the end are not contacts
(the interval is coming toward the one and going away from the other), and at the left end at
the turn the second derivative in time is negative: the interval holds the point just before
and just after. -/
theorem contactAt_cases {x t : ℝ} (ht : t ∈ Icc (0 : ℝ) 1) (h : ContactAt G x t) :
    (t = 0 ∧ x = -1) ∨ (t = 1 ∧ x = 0) ∨ (t = 3 / 4 ∧ x = 17 / 8) := by
  obtain ⟨h0, hin, hs, he⟩ := h
  have h0' : (x - c t) ^ 2 = 1 := by
    have h := h0
    unfold G at h
    linarith
  rcases eq_or_lt_of_le ht.1 with h | h
  · left
    subst h
    have hd := hs rfl
    rw [deriv_G] at hd
    have hc0 : c 0 = 0 := by unfold c; norm_num
    rw [hc0] at hd h0'
    refine ⟨rfl, ?_⟩
    have hx : x ≤ 0 := by nlinarith
    have hprod : (x + 1) * (x - 1) = 0 := by nlinarith
    rcases mul_eq_zero.1 hprod with h | h
    · linarith
    · exfalso; linarith
  · rcases eq_or_lt_of_le ht.2 with h1 | h1
    · right; left
      subst h1
      have hd := he rfl
      rw [deriv_G] at hd
      have hc1 : c 1 = 1 := by unfold c; norm_num
      rw [hc1] at hd h0'
      refine ⟨rfl, ?_⟩
      have hx : x ≤ 1 := by nlinarith
      have hprod : x * (x - 2) = 0 := by nlinarith
      rcases mul_eq_zero.1 hprod with h | h
      · exact h
      · exfalso; linarith
    · right; right
      obtain ⟨hd1, hd2⟩ := hin ⟨h, h1⟩
      rw [deriv_G] at hd1
      rw [deriv2_G] at hd2
      have hne : x - c t ≠ 0 := by
        intro h
        rw [h] at h0'
        norm_num at h0'
      have ht34 : 3 - 4 * t = 0 := by
        rcases mul_eq_zero.1 hd1 with h | h
        · rcases mul_eq_zero.1 h with h | h
          · norm_num at h
          · exact absurd h hne
        · exact h
      have ht' : t = 3 / 4 := by linarith
      subst ht'
      have hc : c (3 / 4) = 9 / 8 := by unfold c; norm_num
      rw [hc] at h0' hd2
      refine ⟨rfl, ?_⟩
      have hx : 9 / 8 ≤ x := by nlinarith
      have hprod : (x - 17 / 8) * (x - 1 / 8) = 0 := by nlinarith
      rcases mul_eq_zero.1 hprod with h | h
      · linarith
      · exfalso; linarith

theorem contactSet_subset : contactSet G ⊆ {-1, 0, 17 / 8} := by
  rintro x ⟨t, ht, h⟩
  rcases contactAt_cases ht h with ⟨-, rfl⟩ | ⟨-, rfl⟩ | ⟨-, rfl⟩ <;> simp

/-- No two candidate sheets cross. -/
theorem crossingSet_eq_empty : crossingSet G = ∅ := by
  rw [eq_empty_iff_forall_notMem]
  rintro x ⟨t, ht, s, hs, hne, h1, h2⟩
  rcases contactAt_cases ht h1 with ⟨ht1, hx1⟩ | ⟨ht1, hx1⟩ | ⟨ht1, hx1⟩ <;>
    rcases contactAt_cases hs h2 with ⟨hs2, hx2⟩ | ⟨hs2, hx2⟩ | ⟨hs2, hx2⟩ <;>
    first
    | exact hne (ht1.trans hs2.symm)
    | (rw [hx1] at hx2; norm_num at hx2)

/-- No candidate sheet has a fold. -/
theorem foldSet_eq_empty : foldSet G = ∅ := by
  rw [eq_empty_iff_forall_notMem]
  rintro x ⟨t, ht, hcon, h2⟩
  rw [deriv2_G] at h2
  rcases contactAt_cases ⟨ht.1.le, ht.2.le⟩ hcon with ⟨ht1, -⟩ | ⟨ht1, -⟩ | ⟨ht1, hx1⟩
  · rw [ht1] at ht
    exact lt_irrefl _ ht.1
  · rw [ht1] at ht
    exact lt_irrefl _ ht.2
  · rw [ht1, hx1] at h2
    unfold c at h2
    norm_num at h2

/-- No cap meets a sheet of the envelope. -/
theorem rimSet_eq_empty : rimSet G = ∅ := by
  rw [eq_empty_iff_forall_notMem]
  rintro x (⟨hcon, hd⟩ | ⟨hcon, hd⟩)
  · rw [deriv_G] at hd
    rcases contactAt_cases (left_mem_Icc.2 zero_le_one) hcon with ⟨-, hx⟩ | ⟨h, -⟩ | ⟨h, -⟩
    · rw [hx] at hd
      unfold c at hd
      norm_num at hd
    · norm_num at h
    · norm_num at h
  · rw [deriv_G] at hd
    rcases contactAt_cases (right_mem_Icc.2 zero_le_one) hcon with ⟨h, -⟩ | ⟨-, hx⟩ | ⟨h, -⟩
    · norm_num at h
    · rw [hx] at hd
      unfold c at hd
      norm_num at hd
    · norm_num at h

/-- Every candidate sheet has a normal. -/
theorem flatSet_eq_empty : flatSet G = ∅ := by
  rw [eq_empty_iff_forall_notMem]
  rintro x ⟨t, _, hcon, hflat⟩
  have h0 : (x - c t) ^ 2 = 1 := by
    have h := hcon.1
    unfold G at h
    linarith
  have hd : deriv (fun y => G y t) x = 2 * (x - c t) := (hasDerivAt_G_space x t).deriv
  have hz : deriv (fun y => G y t) x = 0 := by
    show fderiv ℝ (fun y => G y t) x 1 = 0
    rw [hflat]
    rfl
  rw [hd] at hz
  have hz' : x - c t = 0 := by linarith
  rw [hz'] at h0
  norm_num at h0

/-! ### The sweep, computed directly -/

theorem sweptI_eq : sweptI G = Icc (-1) (17 / 8) := by
  ext x
  constructor
  · rintro ⟨t, ht, h⟩
    have h' : (x - c t) ^ 2 ≤ 1 := by
      have h2 := h
      unfold G at h2
      linarith
    have hc0 := c_nonneg ht
    have hc1 := c_le t
    have h1 : -1 ≤ x - c t := by nlinarith
    have h2 : x - c t ≤ 1 := by nlinarith
    exact ⟨by linarith, by linarith⟩
  · rintro ⟨h1, h2⟩
    by_cases hx : x ≤ 1
    · refine ⟨0, left_mem_Icc.2 zero_le_one, ?_⟩
      show (x - c 0) ^ 2 - 1 ≤ 0
      have hc0 : c 0 = 0 := by unfold c; norm_num
      rw [hc0]
      nlinarith
    · refine ⟨3 / 4, ⟨by norm_num, by norm_num⟩, ?_⟩
      show (x - c (3 / 4)) ^ 2 - 1 ≤ 0
      have hc : c (3 / 4) = 9 / 8 := by unfold c; norm_num
      rw [hc]
      have hx' : 1 < x := not_le.1 hx
      nlinarith

/-- The sweep's boundary, from the sweep itself. -/
theorem frontier_direct : frontier (sweptI G) = {-1, 17 / 8} := by
  rw [sweptI_eq, frontier_Icc (by norm_num)]

/-! ### The trim -/

/-- The three candidate sheets, each a point. -/
inductive Sheet
  | start
  | finish
  | front

/-- The sheets: the left end at the start, the left end at the end, the right end at the
turn. -/
noncomputable def P : Sheet → Set ℝ
  | .start => {-1}
  | .finish => {0}
  | .front => {17 / 8}

/-- Each sheet's instant of contact. -/
noncomputable def τ : Sheet → ℝ → Icc (0 : ℝ) 1
  | .start, _ => ⟨0, left_mem_Icc.2 zero_le_one⟩
  | .finish, _ => ⟨1, right_mem_Icc.2 zero_le_one⟩
  | .front, _ => ⟨3 / 4, ⟨by norm_num, by norm_num⟩⟩

/-- A collar beside each sheet, on the side out of the interval at the sheet's instant. -/
noncomputable def Q : Sheet → Set ℝ
  | .start => Iio (-1)
  | .finish => Ioo (-1) 0
  | .front => Ioi (17 / 8)

/-- A witness in each collar. -/
noncomputable def w : Sheet → ℝ
  | .start => -2
  | .finish => -1 / 2
  | .front => 3

theorem contactAt_P (i : Sheet) : ∀ x ∈ P i, ContactAt G x (τ i x) := by
  intro x hx
  cases i
  · have hx' : x = -1 := hx
    subst hx'
    refine ⟨?_, fun h => absurd h.1 (lt_irrefl _), fun _ => ?_, fun h => ?_⟩
    · show ((-1 : ℝ) - c 0) ^ 2 - 1 = 0
      unfold c; norm_num
    · show 0 ≤ deriv (G (-1)) 0
      rw [deriv_G]; unfold c; norm_num
    · exact absurd h (by norm_num : ((0 : ℝ) = 1) → False)
  · have hx' : x = 0 := hx
    subst hx'
    refine ⟨?_, fun h => absurd h.2 (lt_irrefl _), fun h => ?_, fun _ => ?_⟩
    · show ((0 : ℝ) - c 1) ^ 2 - 1 = 0
      unfold c; norm_num
    · exact absurd h (by norm_num : ((1 : ℝ) = 0) → False)
    · show deriv (G 0) 1 ≤ 0
      rw [deriv_G]; unfold c; norm_num
  · have hx' : x = 17 / 8 := hx
    subst hx'
    refine ⟨?_, fun _ => ⟨?_, ?_⟩, fun h => ?_, fun h => ?_⟩
    · show ((17 / 8 : ℝ) - c (3 / 4)) ^ 2 - 1 = 0
      unfold c; norm_num
    · show deriv (G (17 / 8)) (3 / 4) = 0
      rw [deriv_G]; unfold c; norm_num
    · show 0 ≤ deriv (deriv (G (17 / 8))) (3 / 4)
      rw [deriv2_G]; unfold c; norm_num
    · exact absurd h (by norm_num : ((3 / 4 : ℝ) = 0) → False)
    · exact absurd h (by norm_num : ((3 / 4 : ℝ) = 1) → False)

theorem cover : contactSet G \ ∅ ⊆ ⋃ i, P i := by
  intro x hx
  have h3 := contactSet_subset hx.1
  simp only [mem_insert_iff, mem_singleton_iff] at h3
  rcases h3 with h | h | h
  · exact mem_iUnion.2 ⟨.start, h⟩
  · exact mem_iUnion.2 ⟨.finish, h⟩
  · exact mem_iUnion.2 ⟨.front, h⟩

/-- The solid is strictly away from the first and third witnesses at every instant. -/
theorem w_start_out : ∀ t ∈ Icc (0 : ℝ) 1, 0 < G (w .start) t := by
  intro t ht
  have hc := c_nonneg ht
  show 0 < ((-2 : ℝ) - c t) ^ 2 - 1
  nlinarith

theorem w_front_out : ∀ t ∈ Icc (0 : ℝ) 1, 0 < G (w .front) t := by
  intro t _
  have hc := c_le t
  show 0 < ((3 : ℝ) - c t) ^ 2 - 1
  nlinarith

/-- The solid holds the second witness at the start. -/
theorem w_finish_in : G (w .finish) 0 < 0 := by
  show ((-1 / 2 : ℝ) - c 0) ^ 2 - 1 < 0
  unfold c; norm_num

/-- **The trim by witnesses** gives the boundary the direct computation gives. -/
theorem frontier_by_witnesses : frontier (sweptI G) = {-1, 17 / 8} := by
  have h := trim_sweptI_correct continuous_G differentiableAt_G ∅ P Q τ w
    (by rw [crossingSet_eq_empty]) cover (fun i x hx => (contactAt_P i x hx).1)
    (fun i => by
      cases i
      · exact isPreconnected_Iio
      · exact isPreconnected_Ioo
      · exact isPreconnected_Ioi)
    (fun i => by
      rw [Set.disjoint_left]
      intro y hy hc
      have h3 := contactSet_subset hc
      simp only [mem_insert_iff, mem_singleton_iff] at h3
      cases i
      · have hy' : y < -1 := hy
        rcases h3 with h | h | h <;> (rw [h] at hy'; norm_num at hy')
      · have hy' : -1 < y ∧ y < 0 := hy
        rcases h3 with h | h | h <;> (rw [h] at hy'; norm_num at hy')
      · have hy' : (17 / 8 : ℝ) < y := hy
        rcases h3 with h | h | h <;> (rw [h] at hy'; norm_num at hy'))
    (fun i => by
      cases i
      · show ({-1} : Set ℝ) ⊆ closure (Iio (-1))
        rw [closure_Iio, singleton_subset_iff]
        exact mem_Iic.2 le_rfl
      · show ({0} : Set ℝ) ⊆ closure (Ioo (-1) 0)
        rw [closure_Ioo (by norm_num), singleton_subset_iff]
        exact right_mem_Icc.2 (by norm_num)
      · show ({17 / 8} : Set ℝ) ⊆ closure (Ioi (17 / 8))
        rw [closure_Ioi, singleton_subset_iff]
        exact mem_Ici.2 le_rfl)
    (fun i x hx _ => by
      cases i
      · refine ⟨univ, univ_mem, ?_⟩
        filter_upwards [self_mem_nhdsWithin] with y hy t _
        have hy' : y < -1 := hy
        have hc := c_nonneg t.2
        show 0 ≤ (y - c t) ^ 2 - 1
        nlinarith
      · refine ⟨{t : Icc (0 : ℝ) 1 | 1 / 2 < (t : ℝ)},
          (isOpen_lt continuous_const continuous_subtype_val).mem_nhds
            (show (1 / 2 : ℝ) < 1 by norm_num), ?_⟩
        filter_upwards [self_mem_nhdsWithin] with y hy t ht
        have hy' : -1 < y ∧ y < 0 := hy
        have hc := one_le_c (le_of_lt ht) t.2.2
        show 0 ≤ (y - c t) ^ 2 - 1
        nlinarith
      · refine ⟨univ, univ_mem, ?_⟩
        filter_upwards [self_mem_nhdsWithin] with y hy t _
        have hy' : (17 / 8 : ℝ) < y := hy
        have hc := c_le t
        show 0 ≤ (y - c t) ^ 2 - 1
        nlinarith)
    (fun i => by
      cases i
      · show (-2 : ℝ) < -1
        norm_num
      · show (-1 : ℝ) < -1 / 2 ∧ (-1 / 2 : ℝ) < 0
        constructor <;> norm_num
      · show (17 / 8 : ℝ) < 3
        norm_num)
  rw [sdiff_empty, sdiff_empty] at h
  rw [h]
  ext x
  simp only [mem_iUnion, mem_ofPred_eq, mem_insert_iff, mem_singleton_iff, exists_prop]
  constructor
  · rintro ⟨i, hi, hx⟩
    cases i
    · exact Or.inl hx
    · exact absurd (hi 0 (left_mem_Icc.2 zero_le_one)) (not_lt.2 w_finish_in.le)
    · exact Or.inr hx
  · rintro (h | h)
    · exact ⟨.start, w_start_out, h⟩
    · exact ⟨.front, w_front_out, h⟩

/-- **The trim of a smooth sweep** gives the same: every hypothesis is an equation that has
been checked above, and no sheet needs cutting. -/
theorem frontier_by_smooth_trim : frontier (sweptI G) = {-1, 17 / 8} := by
  have hc1 : Continuous fun p : ℝ × ℝ => deriv (G p.1) p.2 := by
    have h : (fun p : ℝ × ℝ => deriv (G p.1) p.2) =
        fun p => -2 * (p.1 - (3 * p.2 - 2 * p.2 ^ 2)) * (3 - 4 * p.2) :=
      funext fun p => deriv_G p.1 p.2
    rw [h]
    fun_prop
  have hc2 : Continuous fun p : ℝ × ℝ => deriv (deriv (G p.1)) p.2 := by
    have h : (fun p : ℝ × ℝ => deriv (deriv (G p.1)) p.2) =
        fun p => 2 * (3 - 4 * p.2) ^ 2 + 8 * (p.1 - (3 * p.2 - 2 * p.2 ^ 2)) :=
      funext fun p => deriv2_G p.1 p.2
    rw [h]
    fun_prop
  have hcx : Continuous fun p : ℝ × ℝ => fderiv ℝ (fun y => G y p.2) p.1 := by
    have h : (fun p : ℝ × ℝ => fderiv ℝ (fun y => G y p.2) p.1) =
        fun p => ContinuousLinearMap.smulRight (1 : ℝ →L[ℝ] ℝ)
          (2 * (p.1 - (3 * p.2 - 2 * p.2 ^ 2))) :=
      funext fun p => (hasDerivAt_G_space p.1 p.2).hasFDerivAt.fderiv
    rw [h]
    exact (ContinuousLinearMap.smulRightL ℝ ℝ ℝ (1 : ℝ →L[ℝ] ℝ)).continuous.comp
      (by fun_prop)
  have h := trim_sweptI_smooth continuous_G differentiableAt_G
    (fun x t => (hasDerivAt_deriv_G x t).differentiableAt) hc1 hc2
    (fun x t => (hasDerivAt_G_space x t).differentiableAt) hcx ∅ P τ
    (by rw [crossingSet_eq_empty, foldSet_eq_empty, rimSet_eq_empty, flatSet_eq_empty]; simp)
    cover
    (fun i => by cases i <;> exact isPreconnected_singleton)
    (fun i => disjoint_empty _)
    (fun i => by cases i <;> exact continuousOn_const)
    contactAt_P
  rw [sdiff_empty] at h
  rw [h]
  ext x
  simp only [mem_iUnion, mem_ofPred_eq, mem_insert_iff, mem_singleton_iff, exists_prop]
  constructor
  · rintro ⟨i, ⟨y, hy, hun⟩, hx⟩
    cases i
    · exact Or.inl hx
    · have hy' : y = 0 := hy
      have h0 := hun 0 (left_mem_Icc.2 zero_le_one)
      rw [hy'] at h0
      have hneg : G 0 0 < 0 := by
        show ((0 : ℝ) - c 0) ^ 2 - 1 < 0
        unfold c; norm_num
      exact absurd h0 (not_le.2 hneg)
    · exact Or.inr hx
  · rintro (h | h)
    · refine ⟨.start, ⟨-1, rfl, fun t ht => ?_⟩, h⟩
      have hc := c_nonneg ht
      show 0 ≤ ((-1 : ℝ) - c t) ^ 2 - 1
      nlinarith
    · refine ⟨.front, ⟨17 / 8, rfl, fun t _ => ?_⟩, h⟩
      have hc := c_le t
      show 0 ≤ ((17 / 8 : ℝ) - c t) ^ 2 - 1
      nlinarith

end BRep.Turnback
