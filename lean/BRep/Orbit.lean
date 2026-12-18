/-
A worked case in the plane, with a turn: a disc carried half way round a point inside it.

The unit disc's centre goes half way round the circle of radius 3/5 about the origin. The
contact conditions give three candidates: the disc's circle at the start, its circle at the
end, and the outer arc the disc's far side draws. The near side draws a second arc, but
there the second derivative in time of the disc's distance is negative (the disc holds the
point just before and just after the contact), so the contact condition leaves it out. The
two circles cross, and the outer arc ends on them, at four points; those cut the candidates
into seven arcs. Each arc is kept or dropped by two probes. Three are kept: the lower arc of each
circle, and the outer arc. Four points being too few to hide any boundary in a plane, the
whole boundary is the closure of the three. The same arcs, taken as patches over stretches of
one parameter, make an arrangement, and the trim's result is stated as a boundary
representation with three explicit faces.
-/
import BRep.Assemble

namespace BRep.Orbit

open Set Topology Filter Real

/-- The disc at the instant `t`: within the unit disc about the point at the angle `π t` on
the circle of radius `3 / 5` where the value is zero or less. -/
noncomputable def G (x : ℝ × ℝ) (t : ℝ) : ℝ :=
  (x.1 - 3 / 5 * cos (π * t)) ^ 2 + (x.2 - 3 / 5 * sin (π * t)) ^ 2 - 1

/-- The disc's circle at the start. -/
noncomputable def C₀ : Set (ℝ × ℝ) := {x | (x.1 - 3 / 5) ^ 2 + x.2 ^ 2 = 1}

/-- The disc's circle at the end. -/
noncomputable def C₁ : Set (ℝ × ℝ) := {x | (x.1 + 3 / 5) ^ 2 + x.2 ^ 2 = 1}

/-- The outer arc: the upper half of the circle of radius `8 / 5` about the origin. -/
noncomputable def arc : Set (ℝ × ℝ) := {x | x.1 ^ 2 + x.2 ^ 2 = 64 / 25 ∧ 0 ≤ x.2}

/-- The candidates: the disc's circle at the start, at the end, and the outer arc. -/
noncomputable def M : Set (ℝ × ℝ) := C₀ ∪ C₁ ∪ arc

/-- The cuts: the two ends of the outer arc, and the two points where the circles cross. -/
noncomputable def Cut : Set (ℝ × ℝ) := {(8 / 5, 0), (-(8 / 5), 0), (0, 4 / 5), (0, -(4 / 5))}

theorem mem_Cut_iff (x : ℝ × ℝ) :
    x ∈ Cut ↔ x = (8 / 5, 0) ∨ x = (-(8 / 5), 0) ∨ x = (0, 4 / 5) ∨ x = (0, -(4 / 5)) :=
  Iff.rfl

theorem G_eq (x : ℝ × ℝ) (t : ℝ) :
    G x t = x.1 ^ 2 + x.2 ^ 2 - 16 / 25 - 6 / 5 * (x.1 * cos (π * t) + x.2 * sin (π * t)) := by
  unfold G
  linear_combination (9 / 25 : ℝ) * cos_sq_add_sin_sq (π * t)

theorem continuous_G : Continuous (Function.uncurry G) := by
  unfold G Function.uncurry
  fun_prop

theorem hasDerivAt_G (x : ℝ × ℝ) (t : ℝ) :
    HasDerivAt (G x) (6 * π / 5 * (x.1 * sin (π * t) - x.2 * cos (π * t))) t := by
  have hlin : HasDerivAt (fun t : ℝ => π * t) π t := by
    simpa using (hasDerivAt_id t).const_mul π
  have h1 := ((hlin.cos.const_mul x.1).add (hlin.sin.const_mul x.2)).const_mul (6 / 5 : ℝ)
  have h2 := h1.const_sub (x.1 ^ 2 + x.2 ^ 2 - 16 / 25)
  have hfun : G x = fun t : ℝ =>
      x.1 ^ 2 + x.2 ^ 2 - 16 / 25 - 6 / 5 * (x.1 * cos (π * t) + x.2 * sin (π * t)) :=
    funext fun t => G_eq x t
  rw [hfun]
  convert h2 using 1
  ring

theorem deriv_G (x : ℝ × ℝ) :
    deriv (G x) = fun t => 6 * π / 5 * (x.1 * sin (π * t) - x.2 * cos (π * t)) :=
  funext fun t => (hasDerivAt_G x t).deriv

theorem deriv_deriv_G (x : ℝ × ℝ) (t : ℝ) :
    deriv (deriv (G x)) t = 6 * π ^ 2 / 5 * (x.1 * cos (π * t) + x.2 * sin (π * t)) := by
  have hlin : HasDerivAt (fun t : ℝ => π * t) π t := by
    simpa using (hasDerivAt_id t).const_mul π
  have h1 : HasDerivAt (fun t : ℝ => 6 * π / 5 * (x.1 * sin (π * t) - x.2 * cos (π * t)))
      (6 * π / 5 * (x.1 * (cos (π * t) * π) - x.2 * (-sin (π * t) * π))) t :=
    ((hlin.sin.const_mul x.1).sub (hlin.cos.const_mul x.2)).const_mul (6 * π / 5)
  rw [deriv_G, h1.deriv]
  ring

theorem mem_sweptI_iff (x : ℝ × ℝ) :
    x ∈ sweptI G ↔ ∃ t ∈ Icc (0 : ℝ) 1,
      (x.1 - 3 / 5 * cos (π * t)) ^ 2 + (x.2 - 3 / 5 * sin (π * t)) ^ 2 ≤ 1 := by
  constructor
  · rintro ⟨t, ht, h⟩
    exact ⟨t, ht, by unfold G at h; linarith⟩
  · rintro ⟨t, ht, h⟩
    exact ⟨t, ht, by unfold G; linarith⟩

/-- The sweep is a solid: the closure of its interior. -/
theorem regular : sweptI G ⊆ closure (interior (sweptI G)) := by
  refine regular_sweptI continuous_G fun x t _ hle => ?_
  have hle' : (x.1 - 3 / 5 * cos (π * t)) ^ 2 + (x.2 - 3 / 5 * sin (π * t)) ^ 2 ≤ 1 := by
    unfold G at hle
    linarith
  have hcont : Continuous fun a : ℝ =>
      ((3 / 5 * cos (π * t) + a * (x.1 - 3 / 5 * cos (π * t)),
        3 / 5 * sin (π * t) + a * (x.2 - 3 / 5 * sin (π * t))) : ℝ × ℝ) := by fun_prop
  have htend : Tendsto (fun a : ℝ =>
      ((3 / 5 * cos (π * t) + a * (x.1 - 3 / 5 * cos (π * t)),
        3 / 5 * sin (π * t) + a * (x.2 - 3 / 5 * sin (π * t))) : ℝ × ℝ)) (𝓝[<] 1) (𝓝 x) := by
    have h := (hcont.tendsto 1).mono_left (nhdsWithin_le_nhds (s := Iio (1 : ℝ)))
    have hx : ((3 / 5 * cos (π * t) + 1 * (x.1 - 3 / 5 * cos (π * t)),
        3 / 5 * sin (π * t) + 1 * (x.2 - 3 / 5 * sin (π * t))) : ℝ × ℝ) = x :=
      Prod.ext (by show _ = x.1; ring) (by show _ = x.2; ring)
    rwa [hx] at h
  refine mem_closure_of_tendsto htend ?_
  filter_upwards [Ioo_mem_nhdsLT (show (0 : ℝ) < 1 by norm_num)] with a ha
  have ha0 : (0 : ℝ) < a := ha.1
  have ha1 : a < 1 := ha.2
  show (3 / 5 * cos (π * t) + a * (x.1 - 3 / 5 * cos (π * t)) - 3 / 5 * cos (π * t)) ^ 2 +
    (3 / 5 * sin (π * t) + a * (x.2 - 3 / 5 * sin (π * t)) - 3 / 5 * sin (π * t)) ^ 2 - 1 < 0
  have h1 : a ^ 2 < 1 := by nlinarith
  have h2 : 0 ≤ (x.1 - 3 / 5 * cos (π * t)) ^ 2 + (x.2 - 3 / 5 * sin (π * t)) ^ 2 := by
    positivity
  nlinarith

/-- **The candidates are complete**: the boundary of the sweep lies on the two circles and
the outer arc. The arc the near side of the disc draws is not among them: there the second
derivative in time of the disc's distance is negative, and the contact condition asks that
it be not. -/
theorem frontier_subset_M : frontier (sweptI G) ⊆ M := by
  intro x hx
  obtain ⟨t, ht, h0, hin, -, -⟩ :=
    frontier_sweptI_subset_contactSet continuous_G
      (fun x t => (hasDerivAt_G x t).differentiableAt) hx
  rcases eq_or_lt_of_le ht.1 with h | h
  · refine Or.inl (Or.inl ?_)
    rw [← h] at h0
    have h0' : (x.1 - 3 / 5 * cos (π * 0)) ^ 2 + (x.2 - 3 / 5 * sin (π * 0)) ^ 2 - 1 = 0 := h0
    rw [mul_zero, cos_zero, sin_zero] at h0'
    show (x.1 - 3 / 5) ^ 2 + x.2 ^ 2 = 1
    linarith
  rcases eq_or_lt_of_le ht.2 with h' | h'
  · refine Or.inl (Or.inr ?_)
    rw [h'] at h0
    have h0' : (x.1 - 3 / 5 * cos (π * 1)) ^ 2 + (x.2 - 3 / 5 * sin (π * 1)) ^ 2 - 1 = 0 := h0
    rw [mul_one, cos_pi, sin_pi] at h0'
    show (x.1 + 3 / 5) ^ 2 + x.2 ^ 2 = 1
    linarith
  · obtain ⟨hd, hdd⟩ := hin ⟨h, h'⟩
    rw [deriv_G] at hd
    rw [deriv_deriv_G] at hdd
    rw [G_eq] at h0
    have hπ : 0 < π := pi_pos
    have hcs := cos_sq_add_sin_sq (π * t)
    have hsn : 0 < sin (π * t) :=
      sin_pos_of_pos_of_lt_pi (mul_pos hπ h) (by nlinarith)
    have h1 : x.1 * sin (π * t) - x.2 * cos (π * t) = 0 := by
      have h5 : 6 * π / 5 ≠ 0 := by positivity
      exact (mul_eq_zero.1 hd).resolve_left h5
    have h2 : 0 ≤ x.1 * cos (π * t) + x.2 * sin (π * t) := by
      have h5 : 0 < 6 * π ^ 2 / 5 := by positivity
      exact nonneg_of_mul_nonneg_right hdd h5
    have hρ2 : (x.1 * cos (π * t) + x.2 * sin (π * t)) ^ 2 = x.1 ^ 2 + x.2 ^ 2 := by
      linear_combination (-(x.1 * sin (π * t) - x.2 * cos (π * t))) * h1 +
        (x.1 ^ 2 + x.2 ^ 2) * hcs
    have hprod : (x.1 * cos (π * t) + x.2 * sin (π * t) - 8 / 5) *
        (x.1 * cos (π * t) + x.2 * sin (π * t) + 2 / 5) = 0 := by
      linear_combination hρ2 + h0
    have hρ : x.1 * cos (π * t) + x.2 * sin (π * t) = 8 / 5 := by
      rcases mul_eq_zero.1 hprod with h5 | h5
      · linarith
      · linarith
    have hx2 : x.2 = (x.1 * cos (π * t) + x.2 * sin (π * t)) * sin (π * t) := by
      linear_combination (-cos (π * t)) * h1 - x.2 * hcs
    refine Or.inr ⟨?_, ?_⟩
    · show x.1 ^ 2 + x.2 ^ 2 = 64 / 25
      rw [hρ] at hρ2
      linarith
    · rw [hx2, hρ]
      positivity

/-! ### The pieces -/

/-- The seven arcs. -/
inductive Piece
  | startLow
  | startUp
  | startBack
  | endLow
  | endUp
  | endBack
  | outer
  deriving DecidableEq

instance : Fintype Piece where
  elems := {.startLow, .startUp, .startBack, .endLow, .endUp, .endBack, .outer}
  complete i := by cases i <;> decide

/-- The arcs as sets. -/
noncomputable def Q : Piece → Set (ℝ × ℝ)
  | .startLow => {x | (x.1 - 3 / 5) ^ 2 + x.2 ^ 2 = 1 ∧ 0 < x.1 ∧ x.2 < 0}
  | .startUp => {x | (x.1 - 3 / 5) ^ 2 + x.2 ^ 2 = 1 ∧ 0 < x.1 ∧ 0 < x.2}
  | .startBack => {x | (x.1 - 3 / 5) ^ 2 + x.2 ^ 2 = 1 ∧ x.1 < 0}
  | .endLow => {x | (x.1 + 3 / 5) ^ 2 + x.2 ^ 2 = 1 ∧ x.1 < 0 ∧ x.2 < 0}
  | .endUp => {x | (x.1 + 3 / 5) ^ 2 + x.2 ^ 2 = 1 ∧ x.1 < 0 ∧ 0 < x.2}
  | .endBack => {x | (x.1 + 3 / 5) ^ 2 + x.2 ^ 2 = 1 ∧ 0 < x.1}
  | .outer => {x | x.1 ^ 2 + x.2 ^ 2 = 64 / 25 ∧ 0 < x.2}

/-- Cut at the four points, the candidates are the seven arcs. -/
theorem cover : M \ Cut = ⋃ i, Q i := by
  ext x
  constructor
  · rintro ⟨hM, hC⟩
    rw [mem_Cut_iff] at hC
    push Not at hC
    obtain ⟨hc1, hc2, hc3, hc4⟩ := hC
    rcases hM with (h | h) | h
    · have h' : (x.1 - 3 / 5) ^ 2 + x.2 ^ 2 = 1 := h
      rcases lt_trichotomy x.1 0 with hx | hx | hx
      · exact mem_iUnion.2 ⟨.startBack, h', hx⟩
      · have h2 : (x.2 - 4 / 5) * (x.2 + 4 / 5) = 0 := by
          rw [hx] at h'
          linarith
        rcases mul_eq_zero.1 h2 with h3 | h3
        · exact absurd (Prod.ext hx (by show x.2 = 4 / 5; linarith)) hc3
        · exact absurd (Prod.ext hx (by show x.2 = -(4 / 5); linarith)) hc4
      · rcases lt_trichotomy x.2 0 with hy | hy | hy
        · exact mem_iUnion.2 ⟨.startLow, h', hx, hy⟩
        · have h2 : (x.1 - 8 / 5) * (x.1 + 2 / 5) = 0 := by
            rw [hy] at h'
            linarith
          rcases mul_eq_zero.1 h2 with h3 | h3
          · exact absurd (Prod.ext (by show x.1 = 8 / 5; linarith) hy) hc1
          · linarith
        · exact mem_iUnion.2 ⟨.startUp, h', hx, hy⟩
    · have h' : (x.1 + 3 / 5) ^ 2 + x.2 ^ 2 = 1 := h
      rcases lt_trichotomy x.1 0 with hx | hx | hx
      · rcases lt_trichotomy x.2 0 with hy | hy | hy
        · exact mem_iUnion.2 ⟨.endLow, h', hx, hy⟩
        · have h2 : (x.1 + 8 / 5) * (x.1 - 2 / 5) = 0 := by
            rw [hy] at h'
            linarith
          rcases mul_eq_zero.1 h2 with h3 | h3
          · exact absurd (Prod.ext (by show x.1 = -(8 / 5); linarith) hy) hc2
          · linarith
        · exact mem_iUnion.2 ⟨.endUp, h', hx, hy⟩
      · have h2 : (x.2 - 4 / 5) * (x.2 + 4 / 5) = 0 := by
          rw [hx] at h'
          linarith
        rcases mul_eq_zero.1 h2 with h3 | h3
        · exact absurd (Prod.ext hx (by show x.2 = 4 / 5; linarith)) hc3
        · exact absurd (Prod.ext hx (by show x.2 = -(4 / 5); linarith)) hc4
      · exact mem_iUnion.2 ⟨.endBack, h', hx⟩
    · obtain ⟨h1, h2⟩ := h
      rcases eq_or_lt_of_le h2 with hy | hy
      · have h3 : (x.1 - 8 / 5) * (x.1 + 8 / 5) = 0 := by
          rw [← hy] at h1
          linarith
        rcases mul_eq_zero.1 h3 with h4 | h4
        · exact absurd (Prod.ext (by show x.1 = 8 / 5; linarith) hy.symm) hc1
        · exact absurd (Prod.ext (by show x.1 = -(8 / 5); linarith) hy.symm) hc2
      · exact mem_iUnion.2 ⟨.outer, h1, hy⟩
  · intro hx
    obtain ⟨i, hi⟩ := mem_iUnion.1 hx
    cases i
    · obtain ⟨h1, h2, h3⟩ := hi
      refine ⟨Or.inl (Or.inl h1), ?_⟩
      rintro (rfl | rfl | rfl | rfl)
      · exact lt_irrefl _ h3
      · norm_num at h2
      · exact lt_irrefl _ h2
      · exact lt_irrefl _ h2
    · obtain ⟨h1, h2, h3⟩ := hi
      refine ⟨Or.inl (Or.inl h1), ?_⟩
      rintro (rfl | rfl | rfl | rfl)
      · exact lt_irrefl _ h3
      · exact lt_irrefl _ h3
      · exact lt_irrefl _ h2
      · exact lt_irrefl _ h2
    · obtain ⟨h1, h2⟩ := hi
      refine ⟨Or.inl (Or.inl h1), ?_⟩
      rintro (rfl | rfl | rfl | rfl)
      · norm_num at h2
      · norm_num at h1
      · exact lt_irrefl _ h2
      · exact lt_irrefl _ h2
    · obtain ⟨h1, h2, h3⟩ := hi
      refine ⟨Or.inl (Or.inr h1), ?_⟩
      rintro (rfl | rfl | rfl | rfl)
      · exact lt_irrefl _ h3
      · exact lt_irrefl _ h3
      · exact lt_irrefl _ h2
      · exact lt_irrefl _ h2
    · obtain ⟨h1, h2, h3⟩ := hi
      refine ⟨Or.inl (Or.inr h1), ?_⟩
      rintro (rfl | rfl | rfl | rfl)
      · exact lt_irrefl _ h3
      · exact lt_irrefl _ h3
      · exact lt_irrefl _ h2
      · exact lt_irrefl _ h2
    · obtain ⟨h1, h2⟩ := hi
      refine ⟨Or.inl (Or.inr h1), ?_⟩
      rintro (rfl | rfl | rfl | rfl)
      · norm_num at h1
      · norm_num at h2
      · exact lt_irrefl _ h2
      · exact lt_irrefl _ h2
    · obtain ⟨h1, h2⟩ := hi
      refine ⟨Or.inr ⟨h1, h2.le⟩, ?_⟩
      rintro (rfl | rfl | rfl | rfl)
      · exact lt_irrefl _ h2
      · exact lt_irrefl _ h2
      · norm_num at h1
      · norm_num at h2

/-- The arc of the circle of radius `R` about `(a, 0)` that is a graph over the first axis;
the sign `s` picks the upper or the lower one. -/
noncomputable def arcX (a R s v : ℝ) : ℝ × ℝ := (v, s * √(R ^ 2 - (v - a) ^ 2))

/-- The arc of the circle of radius `R` about `(a, 0)` that is a graph over the second axis;
the sign `s` picks the right or the left one. -/
noncomputable def arcY (a R s v : ℝ) : ℝ × ℝ := (a + s * √(R ^ 2 - v ^ 2), v)

theorem image_arcX (a R l u s : ℝ) (hs : s = 1 ∨ s = -1) (hl : a - R ≤ l) (hu : u ≤ a + R) :
    arcX a R s '' Ioo l u =
      {x : ℝ × ℝ | (x.1 - a) ^ 2 + x.2 ^ 2 = R ^ 2 ∧ l < x.1 ∧ x.1 < u ∧ 0 < s * x.2} := by
  have hs2 : s ^ 2 = 1 := by rcases hs with rfl | rfl <;> norm_num
  ext x
  constructor
  · rintro ⟨v, ⟨hv1, hv2⟩, rfl⟩
    have hr : 0 < R ^ 2 - (v - a) ^ 2 := by
      nlinarith [mul_pos (show 0 < R - (v - a) by linarith)
        (show 0 < R + (v - a) by linarith)]
    refine ⟨?_, hv1, hv2, ?_⟩
    · show (v - a) ^ 2 + (s * √(R ^ 2 - (v - a) ^ 2)) ^ 2 = R ^ 2
      rw [mul_pow, Real.sq_sqrt hr.le, hs2]
      ring
    · show 0 < s * (s * √(R ^ 2 - (v - a) ^ 2))
      rw [← mul_assoc, ← sq, hs2, one_mul]
      exact Real.sqrt_pos.2 hr
  · rintro ⟨h1, h2, h3, h4⟩
    refine ⟨x.1, ⟨h2, h3⟩, Prod.ext rfl ?_⟩
    show s * √(R ^ 2 - (x.1 - a) ^ 2) = x.2
    have h5 : R ^ 2 - (x.1 - a) ^ 2 = (s * x.2) ^ 2 := by
      rw [mul_pow, hs2]
      linarith
    rw [h5, Real.sqrt_sq h4.le, ← mul_assoc, ← sq, hs2, one_mul]

theorem image_arcY (a R l u s : ℝ) (hs : s = 1 ∨ s = -1) (hl : -R ≤ l) (hu : u ≤ R) :
    arcY a R s '' Ioo l u =
      {x : ℝ × ℝ | (x.1 - a) ^ 2 + x.2 ^ 2 = R ^ 2 ∧ l < x.2 ∧ x.2 < u ∧ 0 < s * (x.1 - a)} := by
  have hs2 : s ^ 2 = 1 := by rcases hs with rfl | rfl <;> norm_num
  ext x
  constructor
  · rintro ⟨v, ⟨hv1, hv2⟩, rfl⟩
    have hr : 0 < R ^ 2 - v ^ 2 := by
      nlinarith [mul_pos (show 0 < R - v by linarith) (show 0 < R + v by linarith)]
    refine ⟨?_, hv1, hv2, ?_⟩
    · show (a + s * √(R ^ 2 - v ^ 2) - a) ^ 2 + v ^ 2 = R ^ 2
      rw [add_sub_cancel_left, mul_pow, Real.sq_sqrt hr.le, hs2]
      ring
    · show 0 < s * (a + s * √(R ^ 2 - v ^ 2) - a)
      rw [add_sub_cancel_left, ← mul_assoc, ← sq, hs2, one_mul]
      exact Real.sqrt_pos.2 hr
  · rintro ⟨h1, h2, h3, h4⟩
    refine ⟨x.2, ⟨h2, h3⟩, Prod.ext ?_ rfl⟩
    show a + s * √(R ^ 2 - x.2 ^ 2) = x.1
    have h5 : R ^ 2 - x.2 ^ 2 = (s * (x.1 - a)) ^ 2 := by
      rw [mul_pow, hs2]
      linarith
    rw [h5, Real.sqrt_sq h4.le, ← mul_assoc, ← sq, hs2, one_mul]
    ring

/-- The patch each arc is drawn by. -/
noncomputable def σ : Piece → ℝ → ℝ × ℝ
  | .startLow => arcX (3 / 5) 1 (-1)
  | .startUp => arcX (3 / 5) 1 1
  | .startBack => arcY (3 / 5) 1 (-1)
  | .endLow => arcX (-(3 / 5)) 1 (-1)
  | .endUp => arcX (-(3 / 5)) 1 1
  | .endBack => arcY (-(3 / 5)) 1 1
  | .outer => arcX 0 (8 / 5) 1

/-- Where each arc's parameter starts. -/
noncomputable def lo : Piece → ℝ
  | .startLow => 0
  | .startUp => 0
  | .startBack => -(4 / 5)
  | .endLow => -(8 / 5)
  | .endUp => -(8 / 5)
  | .endBack => -(4 / 5)
  | .outer => -(8 / 5)

/-- Where each arc's parameter ends. -/
noncomputable def hi : Piece → ℝ
  | .startLow => 8 / 5
  | .startUp => 8 / 5
  | .startBack => 4 / 5
  | .endLow => 0
  | .endUp => 0
  | .endBack => 4 / 5
  | .outer => 8 / 5

/-- Each arc is its patch over the open stretch of its parameter. -/
theorem image_Ioo (i : Piece) : σ i '' Ioo (lo i) (hi i) = Q i := by
  cases i
  · show arcX (3 / 5) 1 (-1) '' Ioo 0 (8 / 5) = Q .startLow
    rw [image_arcX _ _ _ _ _ (Or.inr rfl) (by norm_num) (by norm_num)]
    ext x
    constructor
    · rintro ⟨h1, h2, -, h4⟩
      exact ⟨by linarith, h2, by linarith⟩
    · rintro ⟨h1, h2, h3⟩
      refine ⟨by linarith, h2, ?_, by linarith⟩
      by_contra hc
      push Not at hc
      nlinarith [mul_nonneg (show (0 : ℝ) ≤ x.1 - 3 / 5 - 1 by linarith)
        (show (0 : ℝ) ≤ x.1 - 3 / 5 + 1 by linarith), mul_pos_of_neg_of_neg h3 h3]
  · show arcX (3 / 5) 1 1 '' Ioo 0 (8 / 5) = Q .startUp
    rw [image_arcX _ _ _ _ _ (Or.inl rfl) (by norm_num) (by norm_num)]
    ext x
    constructor
    · rintro ⟨h1, h2, -, h4⟩
      exact ⟨by linarith, h2, by linarith⟩
    · rintro ⟨h1, h2, h3⟩
      refine ⟨by linarith, h2, ?_, by linarith⟩
      by_contra hc
      push Not at hc
      nlinarith [mul_nonneg (show (0 : ℝ) ≤ x.1 - 3 / 5 - 1 by linarith)
        (show (0 : ℝ) ≤ x.1 - 3 / 5 + 1 by linarith), mul_pos h3 h3]
  · show arcY (3 / 5) 1 (-1) '' Ioo (-(4 / 5)) (4 / 5) = Q .startBack
    rw [image_arcY _ _ _ _ _ (Or.inr rfl) (by norm_num) (by norm_num)]
    ext x
    constructor
    · rintro ⟨h1, h2, h3, h4⟩
      refine ⟨by linarith, ?_⟩
      by_contra hc
      push Not at hc
      nlinarith [mul_nonneg hc (show (0 : ℝ) ≤ 6 / 5 - x.1 by linarith),
        mul_pos (show (0 : ℝ) < 4 / 5 - x.2 by linarith)
          (show (0 : ℝ) < 4 / 5 + x.2 by linarith)]
    · rintro ⟨h1, h2⟩
      have hx2 : x.2 ^ 2 < (4 / 5) ^ 2 := by
        nlinarith [mul_pos (neg_pos.2 h2) (show (0 : ℝ) < 6 / 5 - x.1 by linarith)]
      have h3 := abs_lt_of_sq_lt_sq' hx2 (by norm_num)
      exact ⟨by linarith, h3.1, h3.2, by linarith⟩
  · show arcX (-(3 / 5)) 1 (-1) '' Ioo (-(8 / 5)) 0 = Q .endLow
    rw [image_arcX _ _ _ _ _ (Or.inr rfl) (by norm_num) (by norm_num)]
    ext x
    constructor
    · rintro ⟨h1, -, h3, h4⟩
      exact ⟨by linarith, h3, by linarith⟩
    · rintro ⟨h1, h2, h3⟩
      refine ⟨by linarith, ?_, h2, by linarith⟩
      by_contra hc
      push Not at hc
      nlinarith [mul_nonneg (show (0 : ℝ) ≤ -1 - (x.1 + 3 / 5) by linarith)
        (show (0 : ℝ) ≤ 1 - (x.1 + 3 / 5) by linarith), mul_pos_of_neg_of_neg h3 h3]
  · show arcX (-(3 / 5)) 1 1 '' Ioo (-(8 / 5)) 0 = Q .endUp
    rw [image_arcX _ _ _ _ _ (Or.inl rfl) (by norm_num) (by norm_num)]
    ext x
    constructor
    · rintro ⟨h1, -, h3, h4⟩
      exact ⟨by linarith, h3, by linarith⟩
    · rintro ⟨h1, h2, h3⟩
      refine ⟨by linarith, ?_, h2, by linarith⟩
      by_contra hc
      push Not at hc
      nlinarith [mul_nonneg (show (0 : ℝ) ≤ -1 - (x.1 + 3 / 5) by linarith)
        (show (0 : ℝ) ≤ 1 - (x.1 + 3 / 5) by linarith), mul_pos h3 h3]
  · show arcY (-(3 / 5)) 1 1 '' Ioo (-(4 / 5)) (4 / 5) = Q .endBack
    rw [image_arcY _ _ _ _ _ (Or.inl rfl) (by norm_num) (by norm_num)]
    ext x
    constructor
    · rintro ⟨h1, h2, h3, h4⟩
      refine ⟨by linarith, ?_⟩
      by_contra hc
      push Not at hc
      nlinarith [mul_nonneg (show (0 : ℝ) ≤ -x.1 by linarith)
        (show (0 : ℝ) ≤ 6 / 5 + x.1 by linarith),
        mul_pos (show (0 : ℝ) < 4 / 5 - x.2 by linarith)
          (show (0 : ℝ) < 4 / 5 + x.2 by linarith)]
    · rintro ⟨h1, h2⟩
      have hx2 : x.2 ^ 2 < (4 / 5) ^ 2 := by
        nlinarith [mul_pos h2 (show (0 : ℝ) < 6 / 5 + x.1 by linarith)]
      have h3 := abs_lt_of_sq_lt_sq' hx2 (by norm_num)
      exact ⟨by linarith, h3.1, h3.2, by linarith⟩
  · show arcX 0 (8 / 5) 1 '' Ioo (-(8 / 5)) (8 / 5) = Q .outer
    rw [image_arcX _ _ _ _ _ (Or.inl rfl) (by norm_num) (by norm_num)]
    ext x
    constructor
    · rintro ⟨h1, -, -, h4⟩
      exact ⟨by linarith, by linarith⟩
    · rintro ⟨h1, h2⟩
      have hx1 : x.1 ^ 2 < (8 / 5) ^ 2 := by nlinarith [mul_pos h2 h2]
      have h3 := abs_lt_of_sq_lt_sq' hx1 (by norm_num)
      exact ⟨by linarith, h3.1, h3.2, by linarith⟩

theorem continuous_σ (i : Piece) : Continuous (σ i) := by
  have hX : ∀ a R s : ℝ, Continuous (arcX a R s) := fun a R s => by
    unfold arcX
    fun_prop
  have hY : ∀ a R s : ℝ, Continuous (arcY a R s) := fun a R s => by
    unfold arcY
    fun_prop
  cases i
  · exact hX _ _ _
  · exact hX _ _ _
  · exact hY _ _ _
  · exact hX _ _ _
  · exact hX _ _ _
  · exact hY _ _ _
  · exact hX _ _ _

/-- Each arc is connected. -/
theorem isPreconnected_Q (i : Piece) : IsPreconnected (Q i) := by
  rw [← image_Ioo i]
  exact isPreconnected_Ioo.image _ (continuous_σ i).continuousOn

/-! ### The equations -/

/-- The circle of radius `R` about the point `(a, 0)`, as an equation. -/
def gc (a R : ℝ) (x : ℝ × ℝ) : ℝ := (x.1 - a) ^ 2 + x.2 ^ 2 - R ^ 2

/-- The first coordinate of the centre of the circle each arc lies on. -/
noncomputable def ctr : Piece → ℝ
  | .startLow => 3 / 5
  | .startUp => 3 / 5
  | .startBack => 3 / 5
  | .endLow => -(3 / 5)
  | .endUp => -(3 / 5)
  | .endBack => -(3 / 5)
  | .outer => 0

/-- The radius of the circle each arc lies on. -/
noncomputable def rad : Piece → ℝ
  | .startLow => 1
  | .startUp => 1
  | .startBack => 1
  | .endLow => 1
  | .endUp => 1
  | .endBack => 1
  | .outer => 8 / 5

/-- The equation of the circle each arc lies on. -/
noncomputable def g (i : Piece) : ℝ × ℝ → ℝ := gc (ctr i) (rad i)

/-- The other candidates, for each arc. -/
noncomputable def K : Piece → Set (ℝ × ℝ)
  | .startLow => C₁ ∪ arc
  | .startUp => C₁ ∪ arc
  | .startBack => C₁ ∪ arc
  | .endLow => C₀ ∪ arc
  | .endUp => C₀ ∪ arc
  | .endBack => C₀ ∪ arc
  | .outer => C₀ ∪ C₁

theorem isClosed_C₀ : IsClosed C₀ := isClosed_eq (by fun_prop) continuous_const

theorem isClosed_C₁ : IsClosed C₁ := isClosed_eq (by fun_prop) continuous_const

theorem isClosed_arc : IsClosed arc :=
  (isClosed_eq (by fun_prop) continuous_const).inter (isClosed_Ici.preimage continuous_snd)

theorem isClosed_K (i : Piece) : IsClosed (K i) := by
  cases i
  · exact isClosed_C₁.union isClosed_arc
  · exact isClosed_C₁.union isClosed_arc
  · exact isClosed_C₁.union isClosed_arc
  · exact isClosed_C₀.union isClosed_arc
  · exact isClosed_C₀.union isClosed_arc
  · exact isClosed_C₀.union isClosed_arc
  · exact isClosed_C₀.union isClosed_C₁

theorem rad_pos (i : Piece) : 0 < rad i := by
  cases i <;> norm_num [rad]

theorem contDiff_gc (a R : ℝ) : ContDiff ℝ 1 (gc a R) := by
  unfold gc
  fun_prop

/-- A circle's equation along a step out along its radius. -/
theorem gc_out (a R : ℝ) (x n : ℝ × ℝ) (h1 : n.1 = x.1 - a) (h2 : n.2 = x.2)
    (hx : gc a R x = 0) (s : ℝ) : gc a R (x + s • n) = ((1 + s) ^ 2 - 1) * R ^ 2 := by
  have h3 : (x.1 - a) ^ 2 + x.2 ^ 2 - R ^ 2 = 0 := hx
  show (x.1 + s * n.1 - a) ^ 2 + (x.2 + s * n.2) ^ 2 - R ^ 2 = ((1 + s) ^ 2 - 1) * R ^ 2
  rw [h1, h2]
  linear_combination (1 + s) ^ 2 * h3

/-- A circle's equation along a step in along its radius. -/
theorem gc_in (a R : ℝ) (x n : ℝ × ℝ) (h1 : n.1 = x.1 - a) (h2 : n.2 = x.2)
    (hx : gc a R x = 0) (s : ℝ) : gc a R (x - s • n) = ((1 - s) ^ 2 - 1) * R ^ 2 := by
  have h3 : (x.1 - a) ^ 2 + x.2 ^ 2 - R ^ 2 = 0 := hx
  show (x.1 - s * n.1 - a) ^ 2 + (x.2 - s * n.2) ^ 2 - R ^ 2 = ((1 - s) ^ 2 - 1) * R ^ 2
  rw [h1, h2]
  linear_combination (1 - s) ^ 2 * h3

/-- A circle's gradient is not zero on the circle. -/
theorem regular_gc (a R : ℝ) (hR : 0 < R) (x : ℝ × ℝ) (hx : gc a R x = 0) :
    ∃ g' : ℝ × ℝ →L[ℝ] ℝ, HasStrictFDerivAt (gc a R) g' x ∧ g' ≠ 0 := by
  refine exists_hasStrictFDerivAt_ne_zero (n := (x.1 - a, x.2)) (contDiff_gc a R).contDiffAt hx
    (c := R ^ 2) (by positivity) (eventually_of_forall_small one_pos fun s hs _ => ?_)
  rw [gc_out a R x (x.1 - a, x.2) rfl rfl hx]
  nlinarith [mul_nonneg (sq_nonneg s) (sq_nonneg R), mul_nonneg hs.le (sq_nonneg R)]

theorem g_zero (i : Piece) : ∀ y ∈ Q i, g i y = 0 := by
  intro y hy
  cases i
  · show (y.1 - 3 / 5) ^ 2 + y.2 ^ 2 - 1 ^ 2 = 0
    linarith [hy.1]
  · show (y.1 - 3 / 5) ^ 2 + y.2 ^ 2 - 1 ^ 2 = 0
    linarith [hy.1]
  · show (y.1 - 3 / 5) ^ 2 + y.2 ^ 2 - 1 ^ 2 = 0
    linarith [hy.1]
  · show (y.1 - -(3 / 5)) ^ 2 + y.2 ^ 2 - 1 ^ 2 = 0
    linarith [hy.1]
  · show (y.1 - -(3 / 5)) ^ 2 + y.2 ^ 2 - 1 ^ 2 = 0
    linarith [hy.1]
  · show (y.1 - -(3 / 5)) ^ 2 + y.2 ^ 2 - 1 ^ 2 = 0
    linarith [hy.1]
  · show (y.1 - 0) ^ 2 + y.2 ^ 2 - (8 / 5) ^ 2 = 0
    linarith [hy.1]

theorem regular_g (i : Piece) :
    ∀ y ∈ Q i, ∃ g' : ℝ × ℝ →L[ℝ] ℝ, HasStrictFDerivAt (g i) g' y ∧ g' ≠ 0 :=
  fun y hy => regular_gc (ctr i) (rad i) (rad_pos i) y (g_zero i y hy)

/-- No arc touches another candidate. -/
theorem off_K (i : Piece) : ∀ y ∈ Q i, y ∉ K i := by
  intro y hy
  cases i
  · obtain ⟨h1, h2, h3⟩ := hy
    rintro (h | ⟨-, h5⟩)
    · have h' : (y.1 + 3 / 5) ^ 2 + y.2 ^ 2 = 1 := h
      linarith
    · linarith
  · obtain ⟨h1, h2, h3⟩ := hy
    rintro (h | ⟨h4, -⟩)
    · have h' : (y.1 + 3 / 5) ^ 2 + y.2 ^ 2 = 1 := h
      linarith
    · have h6 : y.1 = 8 / 5 := by linarith
      rw [h6] at h4
      nlinarith [mul_pos h3 h3]
  · obtain ⟨h1, h2⟩ := hy
    rintro (h | ⟨h4, -⟩)
    · have h' : (y.1 + 3 / 5) ^ 2 + y.2 ^ 2 = 1 := h
      linarith
    · linarith
  · obtain ⟨h1, h2, h3⟩ := hy
    rintro (h | ⟨-, h5⟩)
    · have h' : (y.1 - 3 / 5) ^ 2 + y.2 ^ 2 = 1 := h
      linarith
    · linarith
  · obtain ⟨h1, h2, h3⟩ := hy
    rintro (h | ⟨h4, -⟩)
    · have h' : (y.1 - 3 / 5) ^ 2 + y.2 ^ 2 = 1 := h
      linarith
    · have h6 : y.1 = -(8 / 5) := by linarith
      rw [h6] at h4
      nlinarith [mul_pos h3 h3]
  · obtain ⟨h1, h2⟩ := hy
    rintro (h | ⟨h4, -⟩)
    · have h' : (y.1 - 3 / 5) ^ 2 + y.2 ^ 2 = 1 := h
      linarith
    · linarith
  · obtain ⟨h1, h2⟩ := hy
    rintro (h | h)
    · have h' : (y.1 - 3 / 5) ^ 2 + y.2 ^ 2 = 1 := h
      have h6 : y.1 = 8 / 5 := by linarith
      rw [h6] at h1
      nlinarith [mul_pos h2 h2]
    · have h' : (y.1 + 3 / 5) ^ 2 + y.2 ^ 2 = 1 := h
      have h6 : y.1 = -(8 / 5) := by linarith
      rw [h6] at h1
      nlinarith [mul_pos h2 h2]

theorem gc_zero_iff₀ (z : ℝ × ℝ) : gc (3 / 5) 1 z = 0 ↔ z ∈ C₀ := by
  show (z.1 - 3 / 5) ^ 2 + z.2 ^ 2 - 1 ^ 2 = 0 ↔ (z.1 - 3 / 5) ^ 2 + z.2 ^ 2 = 1
  constructor <;> intro h <;> linarith

theorem gc_zero_iff₁ (z : ℝ × ℝ) : gc (-(3 / 5)) 1 z = 0 ↔ z ∈ C₁ := by
  show (z.1 - -(3 / 5)) ^ 2 + z.2 ^ 2 - 1 ^ 2 = 0 ↔ (z.1 + 3 / 5) ^ 2 + z.2 ^ 2 = 1
  constructor <;> intro h <;> linarith

/-- Near a point of an arc the candidates are the arc's own circle and the others. -/
theorem near (i : Piece) : ∀ y ∈ Q i, ∀ᶠ z in 𝓝 y, (z ∈ M ↔ g i z = 0 ∨ z ∈ K i) := by
  intro y hy
  have hM : ∀ z : ℝ × ℝ, z ∈ M ↔ (z ∈ C₀ ∨ z ∈ C₁) ∨ z ∈ arc := fun z => Iff.rfl
  cases i
  · refine Eventually.of_forall fun z => ?_
    show z ∈ M ↔ gc (3 / 5) 1 z = 0 ∨ (z ∈ C₁ ∨ z ∈ arc)
    rw [hM, gc_zero_iff₀]
    tauto
  · refine Eventually.of_forall fun z => ?_
    show z ∈ M ↔ gc (3 / 5) 1 z = 0 ∨ (z ∈ C₁ ∨ z ∈ arc)
    rw [hM, gc_zero_iff₀]
    tauto
  · refine Eventually.of_forall fun z => ?_
    show z ∈ M ↔ gc (3 / 5) 1 z = 0 ∨ (z ∈ C₁ ∨ z ∈ arc)
    rw [hM, gc_zero_iff₀]
    tauto
  · refine Eventually.of_forall fun z => ?_
    show z ∈ M ↔ gc (-(3 / 5)) 1 z = 0 ∨ (z ∈ C₀ ∨ z ∈ arc)
    rw [hM, gc_zero_iff₁]
    tauto
  · refine Eventually.of_forall fun z => ?_
    show z ∈ M ↔ gc (-(3 / 5)) 1 z = 0 ∨ (z ∈ C₀ ∨ z ∈ arc)
    rw [hM, gc_zero_iff₁]
    tauto
  · refine Eventually.of_forall fun z => ?_
    show z ∈ M ↔ gc (-(3 / 5)) 1 z = 0 ∨ (z ∈ C₀ ∨ z ∈ arc)
    rw [hM, gc_zero_iff₁]
    tauto
  · have hopen : IsOpen {z : ℝ × ℝ | z.2 ∈ Ioi (0 : ℝ)} := isOpen_Ioi.preimage continuous_snd
    filter_upwards [hopen.mem_nhds (show y.2 ∈ Ioi (0 : ℝ) from hy.2)] with z hz
    have hz' : 0 < z.2 := hz
    have ht : z ∈ arc ↔ gc 0 (8 / 5) z = 0 := by
      constructor
      · rintro ⟨h1, -⟩
        show (z.1 - 0) ^ 2 + z.2 ^ 2 - (8 / 5) ^ 2 = 0
        linarith
      · intro h
        have h' : (z.1 - 0) ^ 2 + z.2 ^ 2 - (8 / 5) ^ 2 = 0 := h
        exact ⟨by linarith, hz'.le⟩
    show z ∈ M ↔ gc 0 (8 / 5) z = 0 ∨ (z ∈ C₀ ∨ z ∈ C₁)
    rw [hM, ht]
    tauto

/-! ### The probes -/

/-- A point of each arc. -/
noncomputable def x₀ : Piece → ℝ × ℝ
  | .startLow => (3 / 5, -1)
  | .startUp => (3 / 5, 1)
  | .startBack => (-(2 / 5), 0)
  | .endLow => (-(3 / 5), -1)
  | .endUp => (-(3 / 5), 1)
  | .endBack => (2 / 5, 0)
  | .outer => (0, 8 / 5)

/-- The direction of the probes of each arc: out along the radius of its circle. -/
noncomputable def n (i : Piece) : ℝ × ℝ := ((x₀ i).1 - ctr i, (x₀ i).2)

theorem x₀_mem (i : Piece) : x₀ i ∈ Q i := by
  cases i
  · show ((3 / 5 : ℝ) - 3 / 5) ^ 2 + (-1 : ℝ) ^ 2 = 1 ∧ (0 : ℝ) < 3 / 5 ∧ (-1 : ℝ) < 0
    norm_num
  · show ((3 / 5 : ℝ) - 3 / 5) ^ 2 + (1 : ℝ) ^ 2 = 1 ∧ (0 : ℝ) < 3 / 5 ∧ (0 : ℝ) < 1
    norm_num
  · show ((-(2 / 5) : ℝ) - 3 / 5) ^ 2 + (0 : ℝ) ^ 2 = 1 ∧ (-(2 / 5) : ℝ) < 0
    norm_num
  · show ((-(3 / 5) : ℝ) + 3 / 5) ^ 2 + (-1 : ℝ) ^ 2 = 1 ∧ (-(3 / 5) : ℝ) < 0 ∧ (-1 : ℝ) < 0
    norm_num
  · show ((-(3 / 5) : ℝ) + 3 / 5) ^ 2 + (1 : ℝ) ^ 2 = 1 ∧ (-(3 / 5) : ℝ) < 0 ∧ (0 : ℝ) < 1
    norm_num
  · show ((2 / 5 : ℝ) + 3 / 5) ^ 2 + (0 : ℝ) ^ 2 = 1 ∧ (0 : ℝ) < 2 / 5
    norm_num
  · show (0 : ℝ) ^ 2 + (8 / 5 : ℝ) ^ 2 = 64 / 25 ∧ (0 : ℝ) < 8 / 5
    norm_num

/-- Each arc's equation is above zero a small step out. -/
theorem g_pos (i : Piece) : ∀ᶠ s in 𝓝[>] (0 : ℝ), 0 < g i (x₀ i + s • n i) := by
  refine eventually_of_forall_small one_pos fun s hs _ => ?_
  show 0 < gc (ctr i) (rad i) (x₀ i + s • n i)
  rw [gc_out (ctr i) (rad i) (x₀ i) (n i) rfl rfl (g_zero i _ (x₀_mem i))]
  have h := pow_pos (rad_pos i) 2
  have h2 : 0 < (1 + s) ^ 2 - 1 := by nlinarith
  exact mul_pos h2 h

/-- Each arc's equation is below zero a small step in. -/
theorem g_neg (i : Piece) : ∀ᶠ s in 𝓝[>] (0 : ℝ), g i (x₀ i - s • n i) < 0 := by
  refine eventually_of_forall_small one_pos fun s hs hs1 => ?_
  show gc (ctr i) (rad i) (x₀ i - s • n i) < 0
  rw [gc_in (ctr i) (rad i) (x₀ i) (n i) rfl rfl (g_zero i _ (x₀_mem i))]
  have h := pow_pos (rad_pos i) 2
  have h2 : (1 - s) ^ 2 - 1 < 0 := by nlinarith
  exact mul_neg_of_neg_of_pos h2 h

/-- The sweep holds every point of the disc at the start. -/
theorem mem_start {x : ℝ × ℝ} (h : (x.1 - 3 / 5) ^ 2 + x.2 ^ 2 ≤ 1) : x ∈ sweptI G := by
  rw [mem_sweptI_iff]
  refine ⟨0, ⟨le_rfl, zero_le_one⟩, ?_⟩
  rw [mul_zero, cos_zero, sin_zero]
  linarith

/-- The sweep holds every point of the disc at the quarter turn. -/
theorem mem_mid {x : ℝ × ℝ} (h : x.1 ^ 2 + (x.2 - 3 / 5) ^ 2 ≤ 1) : x ∈ sweptI G := by
  rw [mem_sweptI_iff]
  refine ⟨1 / 2, ⟨by norm_num, by norm_num⟩, ?_⟩
  have e : π * (1 / 2) = π / 2 := by ring
  rw [e, cos_pi_div_two, sin_pi_div_two]
  linarith

/-- The sweep holds every point of the disc at the end. -/
theorem mem_end {x : ℝ × ℝ} (h : (x.1 + 3 / 5) ^ 2 + x.2 ^ 2 ≤ 1) : x ∈ sweptI G := by
  rw [mem_sweptI_iff]
  refine ⟨1, ⟨zero_le_one, le_rfl⟩, ?_⟩
  rw [mul_one, cos_pi, sin_pi]
  linarith

/-- The sweep holds no point lower than the disc ever reaches. -/
theorem notMem_below {x : ℝ × ℝ} (h : x.2 < -1) : x ∉ sweptI G := by
  rw [mem_sweptI_iff]
  rintro ⟨t, ht, hle⟩
  have hs : 0 ≤ sin (π * t) :=
    sin_nonneg_of_nonneg_of_le_pi (mul_nonneg pi_pos.le ht.1) (by nlinarith [pi_pos, ht.2])
  nlinarith [sq_nonneg (x.1 - 3 / 5 * cos (π * t)),
    mul_pos (show 0 < -1 - (x.2 - 3 / 5 * sin (π * t)) by linarith)
      (show 0 < 1 - (x.2 - 3 / 5 * sin (π * t)) by linarith)]

/-- The sweep holds no point higher than the disc ever reaches. -/
theorem notMem_above {x : ℝ × ℝ} (h : 8 / 5 < x.2) : x ∉ sweptI G := by
  rw [mem_sweptI_iff]
  rintro ⟨t, -, hle⟩
  have hs : sin (π * t) ≤ 1 := sin_le_one _
  nlinarith [sq_nonneg (x.1 - 3 / 5 * cos (π * t)),
    mul_pos (show 0 < x.2 - 3 / 5 * sin (π * t) - 1 by linarith)
      (show 0 < x.2 - 3 / 5 * sin (π * t) + 1 by linarith)]

/-- The keep test of an arc: of its two probes, the sweep holds one and not the other. -/
def Kept (i : Piece) : Prop :=
  ∃ᶠ s in 𝓝[>] (0 : ℝ), (x₀ i + s • n i ∈ sweptI G ↔ x₀ i - s • n i ∉ sweptI G)

theorem kept_startLow : Kept .startLow := by
  refine frequently_of_forall_small one_pos fun s hs hs1 => ?_
  have hout : x₀ .startLow + s • n .startLow ∉ sweptI G :=
    notMem_below (show (-1 : ℝ) + s * (-1) < -1 by linarith)
  have hin : x₀ .startLow - s • n .startLow ∈ sweptI G := by
    refine mem_start ?_
    show (3 / 5 - s * (3 / 5 - 3 / 5) - 3 / 5) ^ 2 + (-1 - s * (-1)) ^ 2 ≤ 1
    nlinarith
  exact ⟨fun h => absurd h hout, fun h => absurd hin h⟩

theorem kept_endLow : Kept .endLow := by
  refine frequently_of_forall_small one_pos fun s hs hs1 => ?_
  have hout : x₀ .endLow + s • n .endLow ∉ sweptI G :=
    notMem_below (show (-1 : ℝ) + s * (-1) < -1 by linarith)
  have hin : x₀ .endLow - s • n .endLow ∈ sweptI G := by
    refine mem_end ?_
    show (-(3 / 5) - s * (-(3 / 5) - -(3 / 5)) + 3 / 5) ^ 2 + (-1 - s * (-1)) ^ 2 ≤ 1
    nlinarith
  exact ⟨fun h => absurd h hout, fun h => absurd hin h⟩

theorem kept_outer : Kept .outer := by
  refine frequently_of_forall_small one_pos fun s hs hs1 => ?_
  have hout : x₀ .outer + s • n .outer ∉ sweptI G :=
    notMem_above (show (8 / 5 : ℝ) < 8 / 5 + s * (8 / 5) by linarith)
  have hin : x₀ .outer - s • n .outer ∈ sweptI G := by
    refine mem_mid ?_
    show (0 - s * (0 - 0)) ^ 2 + (8 / 5 - s * (8 / 5) - 3 / 5) ^ 2 ≤ 1
    nlinarith
  exact ⟨fun h => absurd h hout, fun h => absurd hin h⟩

theorem dropped_startUp : ¬ Kept .startUp := by
  refine not_frequently_of_forall_small (show (0 : ℝ) < 2 / 5 by norm_num) fun s hs hs1 h => ?_
  have hp : x₀ .startUp + s • n .startUp ∈ sweptI G := by
    refine mem_mid ?_
    show (3 / 5 + s * (3 / 5 - 3 / 5)) ^ 2 + (1 + s * 1 - 3 / 5) ^ 2 ≤ 1
    nlinarith
  have hm : x₀ .startUp - s • n .startUp ∈ sweptI G := by
    refine mem_mid ?_
    show (3 / 5 - s * (3 / 5 - 3 / 5)) ^ 2 + (1 - s * 1 - 3 / 5) ^ 2 ≤ 1
    nlinarith
  exact h.1 hp hm

theorem dropped_endUp : ¬ Kept .endUp := by
  refine not_frequently_of_forall_small (show (0 : ℝ) < 2 / 5 by norm_num) fun s hs hs1 h => ?_
  have hp : x₀ .endUp + s • n .endUp ∈ sweptI G := by
    refine mem_mid ?_
    show (-(3 / 5) + s * (-(3 / 5) - -(3 / 5))) ^ 2 + (1 + s * 1 - 3 / 5) ^ 2 ≤ 1
    nlinarith
  have hm : x₀ .endUp - s • n .endUp ∈ sweptI G := by
    refine mem_mid ?_
    show (-(3 / 5) - s * (-(3 / 5) - -(3 / 5))) ^ 2 + (1 - s * 1 - 3 / 5) ^ 2 ≤ 1
    nlinarith
  exact h.1 hp hm

theorem dropped_startBack : ¬ Kept .startBack := by
  refine not_frequently_of_forall_small (show (0 : ℝ) < 2 / 5 by norm_num) fun s hs hs1 h => ?_
  have hp : x₀ .startBack + s • n .startBack ∈ sweptI G := by
    refine mem_end ?_
    show (-(2 / 5) + s * (-(2 / 5) - 3 / 5) + 3 / 5) ^ 2 + (0 + s * 0) ^ 2 ≤ 1
    nlinarith
  have hm : x₀ .startBack - s • n .startBack ∈ sweptI G := by
    refine mem_end ?_
    show (-(2 / 5) - s * (-(2 / 5) - 3 / 5) + 3 / 5) ^ 2 + (0 - s * 0) ^ 2 ≤ 1
    nlinarith
  exact h.1 hp hm

theorem dropped_endBack : ¬ Kept .endBack := by
  refine not_frequently_of_forall_small (show (0 : ℝ) < 2 / 5 by norm_num) fun s hs hs1 h => ?_
  have hp : x₀ .endBack + s • n .endBack ∈ sweptI G := by
    refine mem_start ?_
    show (2 / 5 + s * (2 / 5 - -(3 / 5)) - 3 / 5) ^ 2 + (0 + s * 0) ^ 2 ≤ 1
    nlinarith
  have hm : x₀ .endBack - s • n .endBack ∈ sweptI G := by
    refine mem_start ?_
    show (2 / 5 - s * (2 / 5 - -(3 / 5)) - 3 / 5) ^ 2 + (0 - s * 0) ^ 2 ≤ 1
    nlinarith
  exact h.1 hp hm

/-! ### The trimmed boundary -/

/-- **The orbit, trimmed.** Off the four cut points, the boundary of the disc's sweep is
exactly the three arcs whose probes differ: the lower arc of the first circle, the lower arc
of the last, and the outer arc. The four arcs the sweep holds on both sides are dropped. -/
theorem frontier_trimmed :
    frontier (sweptI G) \ Cut = Q .startLow ∪ Q .endLow ∪ Q .outer := by
  have key := trim_by_equations (E := ℝ × ℝ) (S := sweptI G) (M := M)
    (isClosed_sweptI continuous_G) regular frontier_subset_M Cut Q cover isPreconnected_Q
    g K isClosed_K regular_g g_zero off_K near x₀ n x₀_mem g_pos g_neg
  rw [key]
  ext x
  simp only [mem_iUnion, mem_ofPred_eq, exists_prop, mem_union]
  constructor
  · rintro ⟨i, hi, hx⟩
    cases i
    · exact Or.inl (Or.inl hx)
    · exact absurd hi dropped_startUp
    · exact absurd hi dropped_startBack
    · exact Or.inl (Or.inr hx)
    · exact absurd hi dropped_endUp
    · exact absurd hi dropped_endBack
    · exact Or.inr hx
  · rintro ((hx | hx) | hx)
    · exact ⟨.startLow, kept_startLow, hx⟩
    · exact ⟨.endLow, kept_endLow, hx⟩
    · exact ⟨.outer, kept_outer, hx⟩

theorem finite_Cut : Cut.Finite := by
  unfold Cut
  exact Set.toFinite _

theorem one_lt_rank : 1 < Module.rank ℝ (ℝ × ℝ) := by
  rw [rank_prod', Module.rank_self, one_add_one_eq_two]
  exact Cardinal.one_lt_two

/-- **The orbit's boundary, whole.** Four points hide no boundary in a plane, so the
boundary of the disc's sweep is the closure of the three kept arcs. -/
theorem frontier_eq :
    frontier (sweptI G) = closure (Q .startLow ∪ Q .endLow ∪ Q .outer) := by
  rw [← frontier_trimmed]
  exact Subset.antisymm
    (frontier_subset_closure_sdiff_of_finite one_lt_rank (isClosed_sweptI continuous_G)
      regular finite_Cut)
    (closure_minimal Set.sdiff_subset isClosed_frontier)

/-! ### The result as a boundary representation -/

/-- The seven arcs do not meet. -/
theorem piece_unique {i j : Piece} {x : ℝ × ℝ} (hi : x ∈ Q i) (hj : x ∈ Q j) : i = j := by
  have hout : ∀ k : Piece, x ∈ Q k → k ≠ .outer → x ∉ Q .outer := by
    intro k hk hne ho
    apply off_K .outer x ho
    cases k
    · exact Or.inl hk.1
    · exact Or.inl hk.1
    · exact Or.inl hk.1
    · exact Or.inr hk.1
    · exact Or.inr hk.1
    · exact Or.inr hk.1
    · exact absurd rfl hne
  cases i <;> cases j <;>
    first
      | rfl
      | exact absurd hj (hout _ hi (by simp))
      | exact absurd hi (hout _ hj (by simp))
      | (exfalso
         obtain ⟨h1, h2⟩ := hi
         obtain ⟨h3, h4⟩ := hj
         linarith)

/-- The two ends of every patch are cut points. -/
theorem ends_mem_Cut (i : Piece) : σ i (lo i) ∈ Cut ∧ σ i (hi i) ∈ Cut := by
  have h1 : √((1 : ℝ) ^ 2 - (0 - 3 / 5) ^ 2) = 4 / 5 := by
    rw [show (1 : ℝ) ^ 2 - (0 - 3 / 5) ^ 2 = (4 / 5) ^ 2 by norm_num,
      Real.sqrt_sq (by norm_num)]
  have h2 : √((1 : ℝ) ^ 2 - (8 / 5 - 3 / 5) ^ 2) = 0 := by
    rw [show (1 : ℝ) ^ 2 - (8 / 5 - 3 / 5) ^ 2 = 0 by norm_num, Real.sqrt_zero]
  have h3 : √((1 : ℝ) ^ 2 - (-(4 / 5)) ^ 2) = 3 / 5 := by
    rw [show (1 : ℝ) ^ 2 - (-(4 / 5)) ^ 2 = (3 / 5) ^ 2 by norm_num,
      Real.sqrt_sq (by norm_num)]
  have h4 : √((1 : ℝ) ^ 2 - (4 / 5) ^ 2) = 3 / 5 := by
    rw [show (1 : ℝ) ^ 2 - (4 / 5) ^ 2 = (3 / 5) ^ 2 by norm_num, Real.sqrt_sq (by norm_num)]
  have h5 : √((1 : ℝ) ^ 2 - (-(8 / 5) - -(3 / 5)) ^ 2) = 0 := by
    rw [show (1 : ℝ) ^ 2 - (-(8 / 5) - -(3 / 5)) ^ 2 = 0 by norm_num, Real.sqrt_zero]
  have h6 : √((1 : ℝ) ^ 2 - (0 - -(3 / 5)) ^ 2) = 4 / 5 := by
    rw [show (1 : ℝ) ^ 2 - (0 - -(3 / 5)) ^ 2 = (4 / 5) ^ 2 by norm_num,
      Real.sqrt_sq (by norm_num)]
  have h7 : √((8 / 5 : ℝ) ^ 2 - (-(8 / 5) - 0) ^ 2) = 0 := by
    rw [show (8 / 5 : ℝ) ^ 2 - (-(8 / 5) - 0) ^ 2 = 0 by norm_num, Real.sqrt_zero]
  have h8 : √((8 / 5 : ℝ) ^ 2 - (8 / 5 - 0) ^ 2) = 0 := by
    rw [show (8 / 5 : ℝ) ^ 2 - (8 / 5 - 0) ^ 2 = 0 by norm_num, Real.sqrt_zero]
  simp only [mem_Cut_iff]
  cases i
  · exact ⟨Or.inr (Or.inr (Or.inr (Prod.ext rfl (by show -1 * _ = _; rw [lo, h1]; norm_num)))),
      Or.inl (Prod.ext rfl (by show -1 * _ = _; rw [hi, h2]; norm_num))⟩
  · exact ⟨Or.inr (Or.inr (Or.inl (Prod.ext rfl (by show 1 * _ = _; rw [lo, h1]; norm_num)))),
      Or.inl (Prod.ext rfl (by show 1 * _ = _; rw [hi, h2]; norm_num))⟩
  · exact ⟨Or.inr (Or.inr (Or.inr (Prod.ext
        (by show 3 / 5 + -1 * _ = _; rw [lo, h3]; norm_num) rfl))),
      Or.inr (Or.inr (Or.inl (Prod.ext
        (by show 3 / 5 + -1 * _ = _; rw [hi, h4]; norm_num) rfl)))⟩
  · exact ⟨Or.inr (Or.inl (Prod.ext rfl (by show -1 * _ = _; rw [lo, h5]; norm_num))),
      Or.inr (Or.inr (Or.inr (Prod.ext rfl (by show -1 * _ = _; rw [hi, h6]; norm_num))))⟩
  · exact ⟨Or.inr (Or.inl (Prod.ext rfl (by show 1 * _ = _; rw [lo, h5]; norm_num))),
      Or.inr (Or.inr (Or.inl (Prod.ext rfl (by show 1 * _ = _; rw [hi, h6]; norm_num))))⟩
  · exact ⟨Or.inr (Or.inr (Or.inr (Prod.ext
        (by show -(3 / 5) + 1 * _ = _; rw [lo, h3]; norm_num) rfl))),
      Or.inr (Or.inr (Or.inl (Prod.ext
        (by show -(3 / 5) + 1 * _ = _; rw [hi, h4]; norm_num) rfl)))⟩
  · exact ⟨Or.inr (Or.inl (Prod.ext rfl (by show 1 * _ = _; rw [lo, h7]; norm_num))),
      Or.inl (Prod.ext rfl (by show 1 * _ = _; rw [hi, h8]; norm_num))⟩

theorem lo_lt_hi (i : Piece) : lo i < hi i := by
  cases i <;> norm_num [lo, hi]

theorem notMem_Cut {i : Piece} {v : ℝ} (hv : v ∈ Ioo (lo i) (hi i)) : σ i v ∉ Cut := by
  have h : σ i v ∈ M \ Cut := by
    rw [cover]
    exact mem_iUnion.2 ⟨i, by rw [← image_Ioo i]; exact ⟨v, hv, rfl⟩⟩
  exact h.2

/-- A parameter whose point is no cut is strictly between the patch's ends. -/
theorem mem_Ioo_of_notMem_Cut {i : Piece} {v : ℝ} (hv : v ∈ Icc (lo i) (hi i))
    (hC : σ i v ∉ Cut) : v ∈ Ioo (lo i) (hi i) := by
  refine ⟨lt_of_le_of_ne hv.1 fun h => hC ?_, lt_of_le_of_ne hv.2 fun h => hC ?_⟩
  · rw [← h]
    exact (ends_mem_Cut i).1
  · rw [h]
    exact (ends_mem_Cut i).2

/-- The parameter of a patch, read off its point: the first coordinate, or for the two back
arcs the second. -/
noncomputable def back : Piece → ℝ × ℝ →L[ℝ] ℝ
  | .startBack => ContinuousLinearMap.snd ℝ ℝ ℝ
  | .endBack => ContinuousLinearMap.snd ℝ ℝ ℝ
  | _ => ContinuousLinearMap.fst ℝ ℝ ℝ

theorem back_σ (i : Piece) (v : ℝ) : back i (σ i v) = v := by
  cases i <;> rfl

theorem contDiffAt_arcX {a R s v : ℝ} (h : R ^ 2 - (v - a) ^ 2 ≠ 0) :
    ContDiffAt ℝ 1 (arcX a R s) v :=
  contDiffAt_id.prodMk (contDiffAt_const.mul
    ((contDiffAt_const.sub ((contDiffAt_id.sub contDiffAt_const).pow 2)).sqrt h))

theorem contDiffAt_arcY {a R s v : ℝ} (h : R ^ 2 - v ^ 2 ≠ 0) :
    ContDiffAt ℝ 1 (arcY a R s) v :=
  (contDiffAt_const.add (contDiffAt_const.mul
    ((contDiffAt_const.sub (contDiffAt_id.pow 2)).sqrt h))).prodMk contDiffAt_id

theorem contDiffAt_σ {i : Piece} {v : ℝ} (hv : v ∈ Ioo (lo i) (hi i)) :
    ContDiffAt ℝ 1 (σ i) v := by
  obtain ⟨h1, h2⟩ := hv
  cases i
  · have h1' : (0 : ℝ) < v := h1
    have h2' : v < 8 / 5 := h2
    exact contDiffAt_arcX (by nlinarith : (1 : ℝ) ^ 2 - (v - 3 / 5) ^ 2 > 0).ne'
  · have h1' : (0 : ℝ) < v := h1
    have h2' : v < 8 / 5 := h2
    exact contDiffAt_arcX (by nlinarith : (1 : ℝ) ^ 2 - (v - 3 / 5) ^ 2 > 0).ne'
  · have h1' : -(4 / 5 : ℝ) < v := h1
    have h2' : v < 4 / 5 := h2
    exact contDiffAt_arcY (by nlinarith : (1 : ℝ) ^ 2 - v ^ 2 > 0).ne'
  · have h1' : -(8 / 5 : ℝ) < v := h1
    have h2' : v < 0 := h2
    exact contDiffAt_arcX (by nlinarith : (1 : ℝ) ^ 2 - (v - -(3 / 5)) ^ 2 > 0).ne'
  · have h1' : -(8 / 5 : ℝ) < v := h1
    have h2' : v < 0 := h2
    exact contDiffAt_arcX (by nlinarith : (1 : ℝ) ^ 2 - (v - -(3 / 5)) ^ 2 > 0).ne'
  · have h1' : -(4 / 5 : ℝ) < v := h1
    have h2' : v < 4 / 5 := h2
    exact contDiffAt_arcY (by nlinarith : (1 : ℝ) ^ 2 - v ^ 2 > 0).ne'
  · have h1' : -(8 / 5 : ℝ) < v := h1
    have h2' : v < 8 / 5 := h2
    exact contDiffAt_arcX (by nlinarith : (8 / 5 : ℝ) ^ 2 - (v - 0) ^ 2 > 0).ne'

/-- **The candidates are an arrangement.** The seven patches, each over a closed stretch of
its parameter, with the four cut points, meet every condition of `Arrangement`. -/
theorem arrangement : Arrangement σ (fun i => Icc (lo i) (hi i))
    (fun i v => fderiv ℝ (σ i) v) Cut where
  compact _ := isCompact_Icc
  continuousOn i := (continuous_σ i).continuousOn
  border i := by
    rintro _ ⟨v, ⟨hv, hint⟩, rfl⟩
    by_contra hC
    refine hint ?_
    rw [interior_Icc]
    exact mem_Ioo_of_notMem_Cut hv hC
  cross i j hij := by
    rintro x ⟨⟨v, hv, rfl⟩, ⟨w, hw, he⟩⟩
    by_contra hC
    have h1 : σ i v ∈ Q i := by
      rw [← image_Ioo i]
      exact ⟨v, mem_Ioo_of_notMem_Cut hv hC, rfl⟩
    have h2 : σ i v ∈ Q j := by
      rw [← image_Ioo j]
      exact ⟨w, mem_Ioo_of_notMem_Cut hw (by rw [he]; exact hC), he⟩
    exact hij (piece_unique h1 h2)
  twice i v _ w _ hne he := by
    refine absurd ?_ hne
    rw [← back_σ i v, he, back_σ]
  regular i v hv hC := by
    have hd := (contDiffAt_σ (mem_Ioo_of_notMem_Cut hv hC)).hasStrictFDerivAt_fderiv one_ne_zero
    refine ⟨hd, ?_⟩
    have h1 : HasFDerivAt (fun w => back i (σ i w)) ((back i).comp (fderiv ℝ (σ i) v)) v :=
      (back i).hasFDerivAt.comp v hd.hasFDerivAt
    have h2 : (fun w => back i (σ i w)) = id := funext fun w => back_σ i w
    rw [h2] at h1
    have h3 := h1.unique (hasFDerivAt_id v)
    intro a b hab
    have h4 := congrArg (fun L : ℝ →L[ℝ] ℝ => L a) h3
    have h5 := congrArg (fun L : ℝ →L[ℝ] ℝ => L b) h3
    have h4' : back i (fderiv ℝ (σ i) v a) = a := h4
    have h5' : back i (fderiv ℝ (σ i) v b) = b := h5
    rw [← h4', hab, h5']

/-- A piece's parameter at its probed point. -/
noncomputable def u₀ (i : Piece) : ℝ := back i (x₀ i)

theorem u₀_spec (i : Piece) : u₀ i ∈ Ioo (lo i) (hi i) ∧ σ i (u₀ i) = x₀ i := by
  have h := x₀_mem i
  rw [← image_Ioo i] at h
  obtain ⟨v, hv, he⟩ := h
  have hu : u₀ i = v := by rw [u₀, ← he, back_σ]
  rw [hu]
  exact ⟨hv, he⟩

/-- The probes' direction leaves the arc: along the arc's own parameter it does not move. -/
theorem n_off (i : Piece) (w : ℝ) : fderiv ℝ (σ i) (u₀ i) w ≠ n i := by
  intro h
  have hd : DifferentiableAt ℝ (σ i) (u₀ i) :=
    (contDiffAt_σ (u₀_spec i).1).differentiableAt one_ne_zero
  have h1 : HasFDerivAt (fun w => back i (σ i w)) ((back i).comp (fderiv ℝ (σ i) (u₀ i))) (u₀ i) :=
    (back i).hasFDerivAt.comp _ hd.hasFDerivAt
  have h2 : (fun w => back i (σ i w)) = id := funext fun w => back_σ i w
  rw [h2] at h1
  have h3 : back i (fderiv ℝ (σ i) (u₀ i) w) = w :=
    congrArg (fun L : ℝ →L[ℝ] ℝ => L w) (h1.unique (hasFDerivAt_id _))
  have h4 : back i (n i) = 0 := by cases i <;> simp [back, n, x₀, ctr]
  rw [h, h4] at h3
  rw [← h3, map_zero] at h
  have h5 : n i ≠ 0 := by
    have h6 : (n i).1 ^ 2 + (n i).2 ^ 2 ≠ 0 := by cases i <;> norm_num [n, x₀, ctr]
    intro h7
    exact h6 (by rw [h7]; norm_num)
  exact h5 h.symm

/-- Every candidate point of the boundary is on one of the seven closed arcs. -/
theorem candidates : frontier (sweptI G) ⊆ ⋃ i, σ i '' Icc (lo i) (hi i) := by
  have hcl : IsClosed (⋃ i, σ i '' Icc (lo i) (hi i)) :=
    isClosed_iUnion_of_finite fun i => (isCompact_Icc.image (continuous_σ i)).isClosed
  refine (frontier_subset_closure_sdiff_of_finite one_lt_rank (isClosed_sweptI continuous_G)
    regular finite_Cut).trans (closure_minimal ?_ hcl)
  refine (sdiff_subset_sdiff_left frontier_subset_M).trans ?_
  rw [cover]
  refine iUnion_mono fun i => ?_
  rw [← image_Ioo i]
  exact image_mono Ioo_subset_Icc_self

/-- The three faces: the lower arc of the first circle, the lower arc of the last, and the
outer arc, each over the open stretch of its parameter. -/
noncomputable def faces : Set (Face ℝ (ℝ × ℝ)) :=
  {⟨arcX (3 / 5) 1 (-1), Ioo 0 (8 / 5)⟩, ⟨arcX (-(3 / 5)) 1 (-1), Ioo (-(8 / 5)) 0⟩,
    ⟨arcX 0 (8 / 5) 1, Ioo (-(8 / 5)) (8 / 5)⟩}

/-- **The orbit's boundary representation.** The boundary of the disc's sweep is exactly
three faces, each an explicit surface over an explicit region of its parameter. The seven
candidates come from the contact conditions, and each is kept or dropped by its two probes;
the boundary itself is not used. -/
theorem isBRep : IsBRep faces Cut (sweptI G) := by
  have hQ : ∀ i, Icc (lo i) (hi i) \ σ i ⁻¹' Cut = ⋃ _ : Unit, Ioo (lo i) (hi i) := fun i => by
    rw [iUnion_const]
    ext v
    exact ⟨fun hv => mem_Ioo_of_notMem_Cut hv.1 hv.2,
      fun hv => ⟨Ioo_subset_Icc_self hv, notMem_Cut hv⟩⟩
  have hdim : Module.finrank ℝ ℝ + 1 = Module.finrank ℝ (ℝ × ℝ) := by
    simp [Module.finrank_prod]
  have h := arrangement.isBRep (κ := Unit) hdim
    (isClosed_sweptI continuous_G) regular candidates (fun i _ => Ioo (lo i) (hi i)) hQ
    (fun i _ => isPreconnected_Ioo) (fun i _ => isOpen_Ioo)
    (fun _ a b hab => absurd (Subsingleton.elim a b) hab)
    (frontier_subset_closure_sdiff_of_finite one_lt_rank (isClosed_sweptI continuous_G)
      regular finite_Cut)
  have hkept : ∀ i : Piece, (∃ v ∈ Ioo (lo i) (hi i), σ i v ∈ frontier (sweptI G)) ↔
      i = .startLow ∨ i = .endLow ∨ i = .outer := by
    intro i
    have h1 := arrangement.kept_iff_probes hdim (isClosed_sweptI continuous_G) regular candidates
      (isPreconnected_Ioo (a := lo i) (b := hi i))
      (by rw [hQ i]; exact subset_iUnion (fun _ : Unit => Ioo (lo i) (hi i)) ())
      (u₀_spec i).1 (n_off i)
    rw [(u₀_spec i).2] at h1
    refine h1.trans ?_
    show Kept i ↔ _
    cases i
    · exact iff_of_true kept_startLow (by simp)
    · exact iff_of_false dropped_startUp (by simp)
    · exact iff_of_false dropped_startBack (by simp)
    · exact iff_of_true kept_endLow (by simp)
    · exact iff_of_false dropped_endUp (by simp)
    · exact iff_of_false dropped_endBack (by simp)
    · exact iff_of_true kept_outer (by simp)
  have hfaces : faces = faceOf σ (fun i (_ : Unit) => Ioo (lo i) (hi i)) ''
      {p : Piece × Unit | ∃ v ∈ Ioo (lo p.1) (hi p.1), σ p.1 v ∈ frontier (sweptI G)} := by
    ext f
    constructor
    · rintro (rfl | rfl | rfl)
      · exact ⟨(.startLow, ()), (hkept _).2 (Or.inl rfl), rfl⟩
      · exact ⟨(.endLow, ()), (hkept _).2 (Or.inr (Or.inl rfl)), rfl⟩
      · exact ⟨(.outer, ()), (hkept _).2 (Or.inr (Or.inr rfl)), rfl⟩
    · rintro ⟨⟨i, u⟩, hp, rfl⟩
      rcases (hkept i).1 hp with hi' | hi' | hi'
      · subst hi'
        exact Or.inl rfl
      · subst hi'
        exact Or.inr (Or.inl rfl)
      · subst hi'
        exact Or.inr (Or.inr rfl)
  rw [hfaces]
  exact h

end BRep.Orbit
