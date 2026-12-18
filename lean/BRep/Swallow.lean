/-
An envelope that folds twice and crosses itself. The solid is the half-plane under a line,
and the line moves rigidly in the plane: at the time `t`, from -2 to 2, it is
`y = 2t² - t⁴ - x t`. The lines touch the curve `(4t - 4t³, 3t⁴ - 2t²)`, which turns back on
itself in two cusps and crosses itself at (0, 1), the swallow's tail. The contact condition
leaves out the stretch between the cusps; the trim drops the two flaps between the crossing
and the cusps; and what is kept is the line at the start, the two arms of the curve down to
where they cross, and the line at the end.
-/
import BRep.Assemble
import BRep.SweepTrim

namespace BRep.Swallow

open Set Topology Filter

/-- The time `t` at the instant `s` of `[0, 1]`. -/
def time (s : ℝ) : ℝ := 4 * s - 2

/-- How far a point is above the line of the time `t`, up to the line's slant. -/
def above (p : ℝ × ℝ) (t : ℝ) : ℝ := t ^ 4 - 2 * t ^ 2 + p.1 * t + p.2

/-- The moving half-plane. -/
def G (p : ℝ × ℝ) (s : ℝ) : ℝ := above p (time s)

/-- **The motion is rigid.** At each instant the solid is the half-plane `x sin a + y cos a ≤ h`
for some angle `a` and some `h`: a turned and shifted copy of one half-plane. -/
theorem rigid (s : ℝ) : ∃ a h : ℝ,
    {p | G p s ≤ 0} = {p : ℝ × ℝ | p.1 * Real.sin a + p.2 * Real.cos a ≤ h} := by
  have hc := Real.cos_arctan_pos (time s)
  have ht : Real.sin (Real.arctan (time s)) = time s * Real.cos (Real.arctan (time s)) := by
    have h := Real.tan_mul_cos hc.ne'
    rw [Real.tan_arctan] at h
    exact h.symm
  refine ⟨Real.arctan (time s),
    (2 * time s ^ 2 - time s ^ 4) * Real.cos (Real.arctan (time s)), ?_⟩
  ext p
  show time s ^ 4 - 2 * time s ^ 2 + p.1 * time s + p.2 ≤ 0 ↔
    p.1 * Real.sin (Real.arctan (time s)) + p.2 * Real.cos (Real.arctan (time s)) ≤
      (2 * time s ^ 2 - time s ^ 4) * Real.cos (Real.arctan (time s))
  rw [ht]
  constructor
  · intro h
    nlinarith [mul_nonpos_of_nonpos_of_nonneg h hc.le]
  · intro h
    by_contra hno
    push Not at hno
    nlinarith [mul_pos hno hc]

theorem hasDerivAt_time (s : ℝ) : HasDerivAt time 4 s := by
  have h : HasDerivAt (fun s : ℝ => 4 * s - 2) (4 * 1) s :=
    ((hasDerivAt_id' s).const_mul 4).sub_const 2
  rwa [mul_one] at h

theorem hasDerivAt_G (p : ℝ × ℝ) (s : ℝ) :
    HasDerivAt (G p) (4 * (4 * time s ^ 3 - 4 * time s + p.1)) s := by
  have ht := hasDerivAt_time s
  have h := (((ht.pow 4).sub ((ht.pow 2).const_mul 2)).add (ht.const_mul p.1)).add_const p.2
  refine h.congr_deriv ?_
  push_cast
  ring

theorem deriv_G (p : ℝ × ℝ) : deriv (G p) = fun s => 4 * (4 * time s ^ 3 - 4 * time s + p.1) :=
  funext fun s => (hasDerivAt_G p s).deriv

theorem hasDerivAt_deriv_G (p : ℝ × ℝ) (s : ℝ) :
    HasDerivAt (deriv (G p)) (16 * (12 * time s ^ 2 - 4)) s := by
  rw [deriv_G]
  have ht := hasDerivAt_time s
  have h := ((((ht.pow 3).const_mul 4).sub (ht.const_mul 4)).add_const p.1).const_mul 4
  refine h.congr_deriv ?_
  push_cast
  ring

theorem deriv2_G (p : ℝ × ℝ) (s : ℝ) : deriv (deriv (G p)) s = 16 * (12 * time s ^ 2 - 4) :=
  (hasDerivAt_deriv_G p s).deriv

theorem continuous_G : Continuous (Function.uncurry G) := by
  show Continuous fun q : (ℝ × ℝ) × ℝ => (4 * q.2 - 2) ^ 4 - 2 * (4 * q.2 - 2) ^ 2 +
    q.1.1 * (4 * q.2 - 2) + q.1.2
  fun_prop

/-- The slope of the solid's distance in space. -/
theorem hasFDerivAt_G (p : ℝ × ℝ) (s : ℝ) : HasFDerivAt (fun q => G q s)
    (time s • ContinuousLinearMap.fst ℝ ℝ ℝ + ContinuousLinearMap.snd ℝ ℝ ℝ) p := by
  have h := ((hasFDerivAt_fst (𝕜 := ℝ) (p := p)).mul_const (time s)).const_add
    (time s ^ 4 - 2 * time s ^ 2)
  exact h.add hasFDerivAt_snd

theorem fderiv_G (p : ℝ × ℝ) (s : ℝ) : fderiv ℝ (fun q => G q s) p =
    time s • ContinuousLinearMap.fst ℝ ℝ ℝ + ContinuousLinearMap.snd ℝ ℝ ℝ :=
  (hasFDerivAt_G p s).fderiv

/-- The envelope curve. -/
def curve (t : ℝ) : ℝ × ℝ := (4 * t - 4 * t ^ 3, 3 * t ^ 4 - 2 * t ^ 2)

theorem continuous_curve : Continuous curve := by unfold curve; fun_prop

/-- The five cut points: the crossing, the two cusps, and the two points where the line at
the start and the line at the end leave the curve. -/
noncomputable def C : Set (ℝ × ℝ) :=
  {(0, 1), curve (√3)⁻¹, curve (-(√3)⁻¹), (24, 40), (-24, 40)}

/-- The pieces: the line at the start, the arm it leads to, the flap past the crossing, and
the same from the end. -/
inductive Piece
  | start | armStart | flapStart | flapEnd | armEnd | finish

noncomputable def P : Piece → Set (ℝ × ℝ)
  | .start => (fun x : ℝ => ((x, 2 * x - 8) : ℝ × ℝ)) '' Ioi 24
  | .armStart => curve '' Ioo (-2) (-1)
  | .flapStart => curve '' Ioo (-1) (-(√3)⁻¹)
  | .flapEnd => curve '' Ioo (√3)⁻¹ 1
  | .armEnd => curve '' Ioo 1 2
  | .finish => (fun x : ℝ => ((x, -2 * x - 8) : ℝ × ℝ)) '' Iio (-24)

/-- The time at which the solid touches a point of the curve, from the point. -/
noncomputable def when (p : ℝ × ℝ) : ℝ :=
  p.1 * (1 + 3 * p.2) / (4 - 4 * p.2 - 9 * p.1 ^ 2 / 4)

noncomputable def τ : Piece → ℝ × ℝ → Icc (0 : ℝ) 1
  | .start, _ => ⟨0, by norm_num⟩
  | .finish, _ => ⟨1, by norm_num⟩
  | _, p => projIcc 0 1 zero_le_one ((when p + 2) / 4)

theorem cusp_pos : 0 < (√3 : ℝ)⁻¹ := by positivity

theorem cusp_sq : ((√3 : ℝ)⁻¹) ^ 2 = 1 / 3 := by
  rw [inv_pow, Real.sq_sqrt (by norm_num)]
  norm_num

theorem cusp_lt : (√3 : ℝ)⁻¹ < 1 := by nlinarith [cusp_sq, cusp_pos]

/-- The times of a piece of the curve keep clear of the crossing and the cusps. -/
theorem when_denom (t : ℝ) : 4 - 4 * (curve t).2 - 9 * (curve t).1 ^ 2 / 4 =
    -4 * ((t ^ 2 - 1) * (3 * t ^ 2 - 1) ^ 2) := by
  simp only [curve]
  ring

theorem when_curve {t : ℝ} (h1 : t ^ 2 ≠ 1) (h2 : 3 * t ^ 2 ≠ 1) : when (curve t) = t := by
  have hd : -4 * ((t ^ 2 - 1) * (3 * t ^ 2 - 1) ^ 2) ≠ 0 :=
    mul_ne_zero (by norm_num) (mul_ne_zero (sub_ne_zero.2 h1) (pow_ne_zero _ (sub_ne_zero.2 h2)))
  rw [when, when_denom, div_eq_iff hd]
  simp only [curve]
  ring

theorem continuousAt_when {t : ℝ} (h1 : t ^ 2 ≠ 1) (h2 : 3 * t ^ 2 ≠ 1) :
    ContinuousAt when (curve t) := by
  have hd : 4 - 4 * (curve t).2 - 9 * (curve t).1 ^ 2 / 4 ≠ 0 := by
    rw [when_denom]
    exact mul_ne_zero (by norm_num)
      (mul_ne_zero (sub_ne_zero.2 h1) (pow_ne_zero _ (sub_ne_zero.2 h2)))
  have hn : Continuous fun p : ℝ × ℝ => p.1 * (1 + 3 * p.2) := by fun_prop
  have hm : Continuous fun p : ℝ × ℝ => 4 - 4 * p.2 - 9 * p.1 ^ 2 / 4 := by fun_prop
  exact hn.continuousAt.div hm.continuousAt hd

theorem contact_curve {s : ℝ} (hs : s ∈ Ioo (0 : ℝ) 1) (h : 1 ≤ 3 * time s ^ 2) :
    ContactAt G (curve (time s)) s := by
  refine ⟨?_, fun _ => ⟨?_, ?_⟩, fun h => absurd h hs.1.ne', fun h => absurd h hs.2.ne⟩
  · simp only [G, above, curve]
    ring
  · rw [deriv_G]
    simp only [curve]
    ring
  · rw [deriv2_G]
    linarith

/-- A contact inside the motion is a point of the curve, at or past a cusp. -/
theorem curve_of_contact {p : ℝ × ℝ} {s : ℝ} (hs : s ∈ Ioo (0 : ℝ) 1) (h : ContactAt G p s) :
    p = curve (time s) ∧ 1 ≤ 3 * time s ^ 2 := by
  obtain ⟨h0, hin, -, -⟩ := h
  obtain ⟨h1, h2⟩ := hin hs
  rw [deriv_G] at h1
  rw [deriv2_G] at h2
  have h1' : 4 * (4 * time s ^ 3 - 4 * time s + p.1) = 0 := h1
  have h0' : time s ^ 4 - 2 * time s ^ 2 + p.1 * time s + p.2 = 0 := h0
  have hx : p.1 = 4 * time s - 4 * time s ^ 3 := by linarith
  refine ⟨Prod.ext hx ?_, by linarith⟩
  show p.2 = 3 * time s ^ 4 - 2 * time s ^ 2
  rw [hx] at h0'
  linear_combination h0'

theorem contact_start {p : ℝ × ℝ} (h : ContactAt G p 0) : p.2 = 2 * p.1 - 8 ∧ 24 ≤ p.1 := by
  obtain ⟨h0, -, h1, -⟩ := h
  have h1' := h1 rfl
  rw [deriv_G] at h1'
  simp only [G, above, time] at h0 h1'
  constructor <;> linarith

theorem contact_end {p : ℝ × ℝ} (h : ContactAt G p 1) : p.2 = -2 * p.1 - 8 ∧ p.1 ≤ -24 := by
  obtain ⟨h0, -, -, h1⟩ := h
  have h1' := h1 rfl
  rw [deriv_G] at h1'
  simp only [G, above, time] at h0 h1'
  constructor <;> linarith

/-- The curve stays within the ends' reach during the motion. -/
theorem curve_fst_lt {t : ℝ} (h1 : -2 < t) (h2 : t < 2) : -24 < (curve t).1 ∧ (curve t).1 < 24 := by
  simp only [curve]
  constructor
  · nlinarith [mul_pos (sub_pos.2 h2) (by nlinarith [sq_nonneg (t + 1)] : 0 < t ^ 2 + 2 * t + 3)]
  · nlinarith [mul_pos (by linarith : 0 < t + 2)
      (by nlinarith [sq_nonneg (t - 1)] : 0 < t ^ 2 - 2 * t + 3)]

/-- **The curve crosses itself once.** Two contacts past the cusps at one point are the two
at (0, 1). -/
theorem curve_twice {a b : ℝ} (hab : a ≠ b) (ha : 1 ≤ 3 * a ^ 2) (hb : 1 ≤ 3 * b ^ 2)
    (h : curve a = curve b) : curve a = (0, 1) := by
  have hx : 4 * a - 4 * a ^ 3 = 4 * b - 4 * b ^ 3 := congrArg Prod.fst h
  have hy : 3 * a ^ 4 - 2 * a ^ 2 = 3 * b ^ 4 - 2 * b ^ 2 := congrArg Prod.snd h
  have hne : a - b ≠ 0 := sub_ne_zero.2 hab
  have h1 : a ^ 2 + a * b + b ^ 2 = 1 := by
    have : (a - b) * (a ^ 2 + a * b + b ^ 2 - 1) = 0 := by linear_combination (-1 / 4) * hx
    linarith [(mul_eq_zero.1 this).resolve_left hne]
  have h2 : (a + b) * (3 * (a ^ 2 + b ^ 2) - 2) = 0 := by
    have : (a - b) * ((a + b) * (3 * (a ^ 2 + b ^ 2) - 2)) = 0 := by linear_combination hy
    exact (mul_eq_zero.1 this).resolve_left hne
  rcases mul_eq_zero.1 h2 with h3 | h3
  · have hb' : b = -a := by linarith
    have ha2 : a ^ 2 = 1 := by rw [hb'] at h1; linarith [h1]
    refine Prod.ext ?_ ?_
    · show 4 * a - 4 * a ^ 3 = 0
      linear_combination (-4 * a) * ha2
    · show 3 * a ^ 4 - 2 * a ^ 2 = 1
      linear_combination (3 * a ^ 2 + 1) * ha2
  · exfalso
    have h4 : a * b = 1 / 3 := by linarith
    apply hne
    have h5 : (a - b) ^ 2 = 0 := by nlinarith
    exact pow_eq_zero_iff (two_ne_zero) |>.1 h5

theorem time_mem {s : ℝ} (hs : s ∈ Ioo (0 : ℝ) 1) : -2 < time s ∧ time s < 2 := by
  obtain ⟨h1, h2⟩ := hs
  simp only [time]
  constructor <;> linarith

theorem time_inj {a b : ℝ} (h : time a = time b) : a = b := by
  simp only [time] at h
  linarith

/-- Every instant is the start, the end, or inside. -/
theorem instant {s : ℝ} (hs : s ∈ Icc (0 : ℝ) 1) : s = 0 ∨ s = 1 ∨ s ∈ Ioo (0 : ℝ) 1 := by
  rcases hs.1.eq_or_lt with h | h
  · exact Or.inl h.symm
  rcases hs.2.eq_or_lt with h' | h'
  · exact Or.inr (Or.inl h')
  · exact Or.inr (Or.inr ⟨h, h'⟩)

/-- Two contacts at one point are the crossing. -/
theorem crossing_subset : crossingSet G ⊆ C := by
  rintro p ⟨s, hs, r, hr, hne, h1, h2⟩
  rcases instant hs with rfl | rfl | hs
  · rcases instant hr with rfl | rfl | hr
    · exact absurd rfl hne
    · linarith [(contact_start h1).2, (contact_end h2).2]
    · have h3 := curve_fst_lt (time_mem hr).1 (time_mem hr).2
      rw [← (curve_of_contact hr h2).1] at h3
      linarith [(contact_start h1).2]
  · rcases instant hr with rfl | rfl | hr
    · linarith [(contact_start h2).2, (contact_end h1).2]
    · exact absurd rfl hne
    · have h3 := curve_fst_lt (time_mem hr).1 (time_mem hr).2
      rw [← (curve_of_contact hr h2).1] at h3
      linarith [(contact_end h1).2]
  · rcases instant hr with rfl | rfl | hr
    · have h3 := curve_fst_lt (time_mem hs).1 (time_mem hs).2
      rw [← (curve_of_contact hs h1).1] at h3
      linarith [(contact_start h2).2]
    · have h3 := curve_fst_lt (time_mem hs).1 (time_mem hs).2
      rw [← (curve_of_contact hs h1).1] at h3
      linarith [(contact_end h2).2]
    · obtain ⟨e1, g1⟩ := curve_of_contact hs h1
      obtain ⟨e2, g2⟩ := curve_of_contact hr h2
      rw [e1, curve_twice (fun h => hne (time_inj h)) g1 g2 (e1.symm.trans e2)]
      exact Or.inl rfl

theorem cusp_cases {t : ℝ} (h : 3 * t ^ 2 = 1) : t = (√3)⁻¹ ∨ t = -(√3)⁻¹ :=
  sq_eq_sq_iff_eq_or_eq_neg.1 (by rw [cusp_sq]; linarith)

theorem folds_subset : foldSet G ⊆ C := by
  rintro p ⟨s, hs, h1, h2⟩
  rw [deriv2_G] at h2
  rw [(curve_of_contact hs h1).1]
  rcases cusp_cases (by linarith : 3 * time s ^ 2 = 1) with h | h <;> rw [h]
  · exact Or.inr (Or.inl rfl)
  · exact Or.inr (Or.inr (Or.inl rfl))

theorem rims_subset : rimSet G ⊆ C := by
  rintro p (⟨h1, h2⟩ | ⟨h1, h2⟩) <;> rw [deriv_G] at h2 <;> simp only [time] at h2
  · have hx : p.1 = 24 := by linarith
    have hy := (contact_start h1).1
    exact Or.inr (Or.inr (Or.inr (Or.inl (Prod.ext hx (by show p.2 = 40; linarith)))))
  · have hx : p.1 = -24 := by linarith
    have hy := (contact_end h1).1
    exact Or.inr (Or.inr (Or.inr (Or.inr (Prod.ext hx (by show p.2 = 40; linarith)))))

theorem flats_empty : flatSet G = ∅ := by
  refine Set.eq_empty_of_forall_notMem ?_
  rintro p ⟨s, -, -, h⟩
  rw [fderiv_G] at h
  have h1 := congrArg (fun L : ℝ × ℝ →L[ℝ] ℝ => L (0, 1)) h
  simp at h1

/-- Every contact off the cuts is in one of the six pieces. -/
theorem cover : contactSet G \ C ⊆ ⋃ i, P i := by
  rintro p ⟨⟨s, hs, h⟩, hC⟩
  rcases instant hs with rfl | rfl | hs
  · obtain ⟨h1, h2⟩ := contact_start h
    refine mem_iUnion.2 ⟨.start, p.1, lt_of_le_of_ne h2 fun he => hC ?_, Prod.ext rfl h1.symm⟩
    exact Or.inr (Or.inr (Or.inr (Or.inl (Prod.ext he.symm (by show p.2 = 40; linarith)))))
  · obtain ⟨h1, h2⟩ := contact_end h
    refine mem_iUnion.2 ⟨.finish, p.1, lt_of_le_of_ne h2 fun he => hC ?_, Prod.ext rfl h1.symm⟩
    exact Or.inr (Or.inr (Or.inr (Or.inr (Prod.ext he (by show p.2 = 40; linarith)))))
  · obtain ⟨h1, h2⟩ := curve_of_contact hs h
    obtain ⟨t1, t2⟩ := time_mem hs
    rw [h1] at hC
    rw [h1]
    generalize time s = t at *
    have hc := cusp_sq
    have hc0 := cusp_pos
    have n1 : t ≠ 1 := fun e => hC (by rw [e]; exact Or.inl (by norm_num [curve]))
    have n2 : t ≠ -1 := fun e => hC (by rw [e]; exact Or.inl (by norm_num [curve]))
    have n3 : t ≠ (√3)⁻¹ := fun e => hC (by rw [e]; exact Or.inr (Or.inl rfl))
    have n4 : t ≠ -(√3)⁻¹ := fun e => hC (by rw [e]; exact Or.inr (Or.inr (Or.inl rfl)))
    rcases le_total 0 t with h0 | h0
    · have h3 : (√3)⁻¹ < t := lt_of_le_of_ne (by nlinarith) n3.symm
      rcases lt_or_gt_of_ne n1 with h4 | h4
      · exact mem_iUnion.2 ⟨.flapEnd, t, ⟨h3, h4⟩, rfl⟩
      · exact mem_iUnion.2 ⟨.armEnd, t, ⟨h4, t2⟩, rfl⟩
    · have h3 : t < -(√3)⁻¹ := lt_of_le_of_ne (by nlinarith) n4
      rcases lt_or_gt_of_ne n2 with h4 | h4
      · exact mem_iUnion.2 ⟨.armStart, t, ⟨t1, h4⟩, rfl⟩
      · exact mem_iUnion.2 ⟨.flapStart, t, ⟨h4, h3⟩, rfl⟩

theorem isPreconnected_P (i : Piece) : IsPreconnected (P i) := by
  cases i
  · exact isPreconnected_Ioi.image _ (by fun_prop)
  · exact isPreconnected_Ioo.image _ continuous_curve.continuousOn
  · exact isPreconnected_Ioo.image _ continuous_curve.continuousOn
  · exact isPreconnected_Ioo.image _ continuous_curve.continuousOn
  · exact isPreconnected_Ioo.image _ continuous_curve.continuousOn
  · exact isPreconnected_Iio.image _ (by fun_prop)

/-- The times of the four pieces of the curve. -/
def Clear (t : ℝ) : Prop := -2 < t ∧ t < 2 ∧ 1 < 3 * t ^ 2 ∧ t ^ 2 ≠ 1

theorem clear_of_piece {t : ℝ} (h : t ∈ Ioo (-2 : ℝ) (-1) ∨ t ∈ Ioo (-1 : ℝ) (-(√3)⁻¹) ∨
    t ∈ Ioo (√3 : ℝ)⁻¹ 1 ∨ t ∈ Ioo (1 : ℝ) 2) : Clear t := by
  have hc := cusp_sq
  have hc0 := cusp_pos
  have hc1 := cusp_lt
  rcases h with ⟨h1, h2⟩ | ⟨h1, h2⟩ | ⟨h1, h2⟩ | ⟨h1, h2⟩
  · exact ⟨by linarith, by linarith, by nlinarith, by intro h; nlinarith⟩
  · exact ⟨by linarith, by linarith, by nlinarith, by intro h; nlinarith⟩
  · exact ⟨by linarith, by linarith, by nlinarith, by intro h; nlinarith⟩
  · exact ⟨by linarith, by linarith, by nlinarith, by intro h; nlinarith⟩

theorem curve_notMem_C {t : ℝ} (h : Clear t) : curve t ∉ C := by
  obtain ⟨h1, h2, h3, h4⟩ := h
  have hb := curve_fst_lt h1 h2
  have hcusp : ∀ c : ℝ, 3 * c ^ 2 = 1 → curve t ≠ curve c := by
    intro c hc he
    by_cases htc : t = c
    · rw [htc] at h3
      linarith
    · have h5 := curve_twice htc h3.le hc.ge he
      have h6 : 3 * t ^ 4 - 2 * t ^ 2 = 1 := congrArg Prod.snd h5
      have h7 : (t ^ 2 - 1) * (3 * t ^ 2 + 1) = 0 := by linear_combination h6
      rcases mul_eq_zero.1 h7 with h8 | h8
      · exact h4 (by linarith)
      · nlinarith
  rintro (h | h | h | h | h)
  · have h6 : 3 * t ^ 4 - 2 * t ^ 2 = 1 := congrArg Prod.snd h
    have h7 : (t ^ 2 - 1) * (3 * t ^ 2 + 1) = 0 := by linear_combination h6
    rcases mul_eq_zero.1 h7 with h8 | h8
    · exact h4 (by linarith)
    · nlinarith
  · exact hcusp _ (by rw [cusp_sq]; norm_num) h
  · exact hcusp _ (by rw [neg_sq, cusp_sq]; norm_num) h
  · rw [h] at hb
    exact lt_irrefl _ hb.2
  · rw [h] at hb
    exact lt_irrefl _ hb.1

theorem line_notMem_C {p : ℝ × ℝ} (h : 24 < |p.1|) : p ∉ C := by
  have hc := fun t (h1 : -2 < t) (h2 : t < 2) => abs_lt.2 (curve_fst_lt h1 h2)
  have hc1 := cusp_lt
  have hc0 := cusp_pos
  rintro (e | e | e | e | e) <;> rw [e] at h
  · norm_num at h
  · exact absurd h (not_lt.2 (hc _ (by linarith) (by linarith)).le)
  · exact absurd h (not_lt.2 (hc _ (by linarith) (by linarith)).le)
  · norm_num at h
  · norm_num at h

theorem disjoint_P (i : Piece) : Disjoint (P i) C := by
  rw [Set.disjoint_left]
  cases i
  · rintro _ ⟨x, hx, rfl⟩
    have hx' : (24 : ℝ) < x := hx
    exact line_notMem_C (by show 24 < |x|; rw [abs_of_pos (by linarith)]; exact hx')
  · rintro _ ⟨t, ht, rfl⟩
    exact curve_notMem_C (clear_of_piece (Or.inl ht))
  · rintro _ ⟨t, ht, rfl⟩
    exact curve_notMem_C (clear_of_piece (Or.inr (Or.inl ht)))
  · rintro _ ⟨t, ht, rfl⟩
    exact curve_notMem_C (clear_of_piece (Or.inr (Or.inr (Or.inl ht))))
  · rintro _ ⟨t, ht, rfl⟩
    exact curve_notMem_C (clear_of_piece (Or.inr (Or.inr (Or.inr ht))))
  · rintro _ ⟨x, hx, rfl⟩
    have hx' : x < (-24 : ℝ) := hx
    exact line_notMem_C (by show 24 < |x|; rw [abs_of_neg (by linarith)]; linarith)

/-- On a piece of the curve the instant of contact is read from the point, and varies
continuously. -/
theorem arc_instant {t : ℝ} (h : Clear t) :
    ContinuousAt (fun p => projIcc (0 : ℝ) 1 zero_le_one ((when p + 2) / 4)) (curve t) ∧
      ContactAt G (curve t) (projIcc (0 : ℝ) 1 zero_le_one ((when (curve t) + 2) / 4)) := by
  obtain ⟨h1, h2, h3, h4⟩ := h
  constructor
  · exact continuous_projIcc.continuousAt.comp
      (((continuousAt_when h4 h3.ne').add continuousAt_const).div_const 4)
  · rw [when_curve h4 h3.ne']
    have hs : (t + 2) / 4 ∈ Ioo (0 : ℝ) 1 := ⟨by linarith, by linarith⟩
    rw [projIcc_of_mem zero_le_one (Ioo_subset_Icc_self hs)]
    have ht : time ((t + 2) / 4) = t := by simp only [time]; ring
    have h5 := contact_curve hs (by rw [ht]; exact h3.le)
    rwa [ht] at h5

theorem continuousOn_τ (i : Piece) : ContinuousOn (τ i) (P i) := by
  cases i
  · exact continuousOn_const
  · rintro _ ⟨t, ht, rfl⟩
    exact (arc_instant (clear_of_piece (Or.inl ht))).1.continuousWithinAt
  · rintro _ ⟨t, ht, rfl⟩
    exact (arc_instant (clear_of_piece (Or.inr (Or.inl ht)))).1.continuousWithinAt
  · rintro _ ⟨t, ht, rfl⟩
    exact (arc_instant (clear_of_piece (Or.inr (Or.inr (Or.inl ht))))).1.continuousWithinAt
  · rintro _ ⟨t, ht, rfl⟩
    exact (arc_instant (clear_of_piece (Or.inr (Or.inr (Or.inr ht))))).1.continuousWithinAt
  · exact continuousOn_const

theorem contact_P (i : Piece) : ∀ p ∈ P i, ContactAt G p (τ i p) := by
  cases i
  · rintro _ ⟨x, hx, rfl⟩
    have hx' : (24 : ℝ) < x := hx
    refine ⟨?_, fun h => absurd h.1 (lt_irrefl _), fun _ => ?_, fun h => absurd h zero_ne_one⟩
    · show above (x, 2 * x - 8) (time 0) = 0
      simp only [above, time]
      ring
    · show 0 ≤ deriv (G (x, 2 * x - 8)) 0
      rw [deriv_G]
      simp only [time]
      linarith
  · rintro _ ⟨t, ht, rfl⟩
    exact (arc_instant (clear_of_piece (Or.inl ht))).2
  · rintro _ ⟨t, ht, rfl⟩
    exact (arc_instant (clear_of_piece (Or.inr (Or.inl ht)))).2
  · rintro _ ⟨t, ht, rfl⟩
    exact (arc_instant (clear_of_piece (Or.inr (Or.inr (Or.inl ht))))).2
  · rintro _ ⟨t, ht, rfl⟩
    exact (arc_instant (clear_of_piece (Or.inr (Or.inr (Or.inr ht))))).2
  · rintro _ ⟨x, hx, rfl⟩
    have hx' : x < (-24 : ℝ) := hx
    refine ⟨?_, fun h => absurd h.2 (lt_irrefl _), fun h => absurd h one_ne_zero, fun _ => ?_⟩
    · show above (x, -2 * x - 8) (time 1) = 0
      simp only [above, time]
      ring
    · show deriv (G (x, -2 * x - 8)) 1 ≤ 0
      rw [deriv_G]
      simp only [time]
      linarith

/-- The pieces the trim keeps. -/
def Kept (i : Piece) : Prop := i ≠ .flapStart ∧ i ≠ .flapEnd

/-- From a point of the curve the distance to the line of another time factors. -/
theorem above_curve (t u : ℝ) :
    above (curve t) u = (u - t) ^ 2 * ((u + t) ^ 2 + 2 * (t ^ 2 - 1)) := by
  simp only [above, curve]
  ring

theorem arm_out {t : ℝ} (h : 1 ≤ t ^ 2) (u : ℝ) : 0 ≤ above (curve t) u := by
  rw [above_curve]
  exact mul_nonneg (sq_nonneg _) (by nlinarith [sq_nonneg (u + t)])

/-- A point of a flap is strictly inside the solid at the other flap's time. -/
theorem flap_in {t : ℝ} (h0 : t ≠ 0) (h : t ^ 2 < 1) : above (curve t) (-t) < 0 := by
  rw [above_curve]
  have h1 : 0 < (-t - t) ^ 2 := by
    have : -t - t ≠ 0 := by intro e; exact h0 (by linarith)
    positivity
  nlinarith

/-- **Which pieces one point keeps.** -/
theorem kept_iff (i : Piece) :
    (∃ p ∈ P i, ∀ s ∈ Icc (0 : ℝ) 1, 0 ≤ G p s) ↔ Kept i := by
  have hc := cusp_sq
  have hc0 := cusp_pos
  have hc1 := cusp_lt
  have drop : ∀ t, t ≠ 0 → t ^ 2 < 1 →
      ¬ ∀ s ∈ Icc (0 : ℝ) 1, 0 ≤ G (curve t) s := by
    intro t h0 h1 h
    have h2 := h ((-t + 2) / 4) ⟨by nlinarith, by nlinarith⟩
    have h3 : G (curve t) ((-t + 2) / 4) = above (curve t) (-t) := by
      simp only [G, time]
      congr 1
      ring
    rw [h3] at h2
    exact absurd (flap_in h0 h1) (not_lt.2 h2)
  cases i
  · refine iff_of_true ⟨(25, 42), ⟨25, by norm_num, by norm_num⟩, fun s hs => ?_⟩
      ⟨by simp, by simp⟩
    have e : G (25, 42) s = (time s + 2) * (time s ^ 3 - 2 * time s ^ 2 + 2 * time s + 21) := by
      simp only [G, above]
      ring
    have h1 : -2 ≤ time s := by simp only [time]; linarith [hs.1]
    have h2 : time s ≤ 2 := by simp only [time]; linarith [hs.2]
    rw [e]
    exact mul_nonneg (by linarith) (by nlinarith [sq_nonneg (time s), sq_nonneg (time s - 1)])
  · exact iff_of_true ⟨curve (-3 / 2), ⟨-3 / 2, by constructor <;> norm_num, rfl⟩,
      fun s _ => arm_out (by norm_num) _⟩ ⟨by simp, by simp⟩
  · refine iff_of_false ?_ fun h => h.1 rfl
    rintro ⟨_, ⟨t, ⟨h1, h2⟩, rfl⟩, h⟩
    exact drop t (by linarith) (by nlinarith) h
  · refine iff_of_false ?_ fun h => h.2 rfl
    rintro ⟨_, ⟨t, ⟨h1, h2⟩, rfl⟩, h⟩
    exact drop t (by linarith) (by nlinarith) h
  · exact iff_of_true ⟨curve (3 / 2), ⟨3 / 2, by constructor <;> norm_num, rfl⟩,
      fun s _ => arm_out (by norm_num) _⟩ ⟨by simp, by simp⟩
  · refine iff_of_true ⟨(-25, 42), ⟨-25, by norm_num, by norm_num⟩, fun s hs => ?_⟩
      ⟨by simp, by simp⟩
    have e : G (-25, 42) s =
        (2 - time s) * (-time s ^ 3 - 2 * time s ^ 2 - 2 * time s + 21) := by
      simp only [G, above]
      ring
    have h1 : -2 ≤ time s := by simp only [time]; linarith [hs.1]
    have h2 : time s ≤ 2 := by simp only [time]; linarith [hs.2]
    rw [e]
    exact mul_nonneg (by linarith) (by nlinarith [sq_nonneg (time s), sq_nonneg (time s + 1)])

/-- **The trim of a folded, self-crossing envelope.** Off the five cut points the sweep's
boundary is exactly four of the six pieces: the flaps past the crossing are dropped. -/
theorem frontier_trimmed : frontier (sweptI G) \ C = ⋃ i ∈ {i | Kept i}, P i := by
  have h := trim_sweptI_smooth continuous_G
    (fun p s => (hasDerivAt_G p s).differentiableAt)
    (fun p s => (hasDerivAt_deriv_G p s).differentiableAt)
    (by simp only [deriv_G, time]; fun_prop)
    (by simp only [deriv2_G, time]; fun_prop)
    (fun p s => (hasFDerivAt_G p s).differentiableAt)
    (by simp only [fderiv_G, time]; fun_prop) C P τ
    (by
      rw [flats_empty, union_empty]
      exact union_subset (union_subset crossing_subset folds_subset) rims_subset)
    cover isPreconnected_P disjoint_P continuousOn_τ contact_P
  rw [h]
  simp only [kept_iff]

theorem regular : sweptI G ⊆ closure (interior (sweptI G)) := by
  refine regular_sweptI continuous_G fun p s _ hle => ?_
  have hlim : Tendsto (fun ε : ℝ => ((p.1, p.2 - ε) : ℝ × ℝ)) (𝓝[>] 0) (𝓝 p) := by
    have h : Continuous fun ε : ℝ => ((p.1, p.2 - ε) : ℝ × ℝ) := by fun_prop
    have h2 := h.tendsto 0
    simp only [sub_zero] at h2
    exact h2.mono_left nhdsWithin_le_nhds
  refine mem_closure_of_tendsto hlim ?_
  filter_upwards [self_mem_nhdsWithin] with ε hε
  have hε' : (0 : ℝ) < ε := hε
  show above (p.1, p.2 - ε) (time s) < 0
  have hle' : above p (time s) ≤ 0 := hle
  simp only [above] at *
  linarith

/-- **The whole boundary.** It is the closure of the four kept pieces: the line at the
start, the arm down to the crossing, the other arm, and the line at the end. -/
theorem frontier_eq : frontier (sweptI G) =
    closure (P .start ∪ P .armStart ∪ P .armEnd ∪ P .finish) := by
  have hfin : C.Finite := by
    unfold C
    exact Set.toFinite _
  have h := frontier_eq_closure_of_trim frontier_trimmed
    (frontier_subset_closure_sdiff_of_finite (by
      rw [← Module.finrank_eq_rank]
      simp [Module.finrank_prod]) (isClosed_sweptI continuous_G) regular hfin)
  rw [h]
  congr 1
  ext p
  simp only [mem_iUnion, mem_ofPred_eq, mem_union, exists_prop]
  constructor
  · rintro ⟨i, hi, hp⟩
    cases i
    · exact Or.inl (Or.inl (Or.inl hp))
    · exact Or.inl (Or.inl (Or.inr hp))
    · exact absurd rfl hi.1
    · exact absurd rfl hi.2
    · exact Or.inl (Or.inr hp)
    · exact Or.inr hp
  · rintro (((hp | hp) | hp) | hp)
    · exact ⟨.start, ⟨by simp, by simp⟩, hp⟩
    · exact ⟨.armStart, ⟨by simp, by simp⟩, hp⟩
    · exact ⟨.armEnd, ⟨by simp, by simp⟩, hp⟩
    · exact ⟨.finish, ⟨by simp, by simp⟩, hp⟩

end BRep.Swallow
