/-
A worked case in space, with curved faces and an envelope: a ball pushed along a line.

The space is `P × ℝ`, with `P` of two dimensions or more (the plane, for ordinary space).
The unit ball slides one unit along the last axis. The candidates come from the contact
conditions: the ball's sphere at the start, its sphere at the end, and the tube that the
ball's equator draws. They meet along three circles: where the tube leaves each sphere, and
where the two spheres cross. The circles cut the candidates into seven pieces. Each piece is
kept or dropped by two probes, a small step to either side of one of its points; nothing is
used of the sweep but whether it holds a probe. Three pieces are kept: the two outer caps
and the tube.
-/
import BRep.Regular
import Mathlib.Analysis.InnerProductSpace.Calculus

namespace BRep.Capsule

open Set Topology Filter

variable {P : Type*} [NormedAddCommGroup P] [InnerProductSpace ℝ P]

/-- The ball at the instant `t`: within the unit ball about the point at height `t` on the
axis where the value is zero or less. -/
def G (x : P × ℝ) (t : ℝ) : ℝ := ‖x.1‖ ^ 2 + (x.2 - t) ^ 2 - 1

/-- The sphere at the start. -/
def sphere₀ : Set (P × ℝ) := {x | ‖x.1‖ ^ 2 + x.2 ^ 2 = 1}

/-- The sphere at the end. -/
def sphere₁ : Set (P × ℝ) := {x | ‖x.1‖ ^ 2 + (x.2 - 1) ^ 2 = 1}

/-- The tube the equator draws. -/
def tube : Set (P × ℝ) := {x | ‖x.1‖ ^ 2 = 1 ∧ x.2 ∈ Icc (0 : ℝ) 1}

/-- The candidates. -/
def M : Set (P × ℝ) := sphere₀ ∪ sphere₁ ∪ tube

/-- The cuts: the circles where the tube leaves the two spheres, and the circle where the
spheres cross. -/
def C : Set (P × ℝ) :=
  {x | ‖x.1‖ ^ 2 = 1 ∧ x.2 = 0} ∪ {x | ‖x.1‖ ^ 2 = 1 ∧ x.2 = 1} ∪
    {x | ‖x.1‖ ^ 2 = 3 / 4 ∧ x.2 = 1 / 2}

/-- The seven pieces. -/
inductive Piece
  | startOuter
  | startBand
  | startInner
  | endInner
  | endBand
  | endOuter
  | side

/-- The pieces as sets. -/
def Q : Piece → Set (P × ℝ)
  | .startOuter => {x | ‖x.1‖ ^ 2 + x.2 ^ 2 = 1 ∧ x.2 < 0}
  | .startBand => {x | ‖x.1‖ ^ 2 + x.2 ^ 2 = 1 ∧ 0 < x.2 ∧ x.2 < 1 / 2}
  | .startInner => {x | ‖x.1‖ ^ 2 + x.2 ^ 2 = 1 ∧ 1 / 2 < x.2}
  | .endInner => {x | ‖x.1‖ ^ 2 + (x.2 - 1) ^ 2 = 1 ∧ x.2 < 1 / 2}
  | .endBand => {x | ‖x.1‖ ^ 2 + (x.2 - 1) ^ 2 = 1 ∧ 1 / 2 < x.2 ∧ x.2 < 1}
  | .endOuter => {x | ‖x.1‖ ^ 2 + (x.2 - 1) ^ 2 = 1 ∧ 1 < x.2}
  | .side => {x | ‖x.1‖ ^ 2 = 1 ∧ 0 < x.2 ∧ x.2 < 1}

omit [InnerProductSpace ℝ P] in
theorem continuous_G : Continuous (Function.uncurry (G (P := P))) := by
  unfold G Function.uncurry
  fun_prop

omit [InnerProductSpace ℝ P] in
theorem hasDerivAt_G (x : P × ℝ) (t : ℝ) : HasDerivAt (G x) (-2 * (x.2 - t)) t := by
  have h1 : HasDerivAt (fun t : ℝ => x.2 - t) (-1) t := by
    simpa using (hasDerivAt_id t).const_sub x.2
  have h2 := ((h1.pow 2).const_add (‖x.1‖ ^ 2)).sub_const 1
  have h3 : ((2 : ℕ) : ℝ) * (x.2 - t) ^ (2 - 1) * -1 = -2 * (x.2 - t) := by norm_num
  rw [h3] at h2
  exact h2

omit [InnerProductSpace ℝ P] in
theorem deriv_G (x : P × ℝ) (t : ℝ) : deriv (G x) t = -2 * (x.2 - t) :=
  (hasDerivAt_G x t).deriv

omit [InnerProductSpace ℝ P] in
theorem mem_sweptI_iff (x : P × ℝ) :
    x ∈ sweptI G ↔ ∃ t ∈ Icc (0 : ℝ) 1, ‖x.1‖ ^ 2 + (x.2 - t) ^ 2 ≤ 1 := by
  constructor
  · rintro ⟨t, ht, h⟩
    exact ⟨t, ht, by unfold G at h; linarith⟩
  · rintro ⟨t, ht, h⟩
    exact ⟨t, ht, by unfold G; linarith⟩

theorem norm_sq_smul (a : ℝ) (p : P) : ‖a • p‖ ^ 2 = a ^ 2 * ‖p‖ ^ 2 := by
  rw [norm_smul, Real.norm_eq_abs, mul_pow, sq_abs]

/-- The sweep is a solid: the closure of its interior. -/
theorem regular : sweptI (G (P := P)) ⊆ closure (interior (sweptI G)) := by
  refine regular_sweptI continuous_G fun x t _ hle => ?_
  have hle' : ‖x.1‖ ^ 2 + (x.2 - t) ^ 2 ≤ 1 := by unfold G at hle; linarith
  have hcont : Continuous fun a : ℝ => ((a • x.1, t + a * (x.2 - t)) : P × ℝ) := by fun_prop
  have htend : Tendsto (fun a : ℝ => ((a • x.1, t + a * (x.2 - t)) : P × ℝ)) (𝓝[<] 1)
      (𝓝 x) := by
    have h := (hcont.tendsto 1).mono_left (nhdsWithin_le_nhds (s := Iio (1 : ℝ)))
    have hx : (((1 : ℝ) • x.1, t + 1 * (x.2 - t)) : P × ℝ) = x := by
      refine Prod.ext (one_smul _ _) ?_
      show t + 1 * (x.2 - t) = x.2
      ring
    rwa [hx] at h
  refine mem_closure_of_tendsto htend ?_
  filter_upwards [Ioo_mem_nhdsLT (show (0 : ℝ) < 1 by norm_num)] with a ha
  have ha0 : (0 : ℝ) < a := ha.1
  have ha1 : a < 1 := ha.2
  show ‖a • x.1‖ ^ 2 + (t + a * (x.2 - t) - t) ^ 2 - 1 < 0
  rw [norm_sq_smul]
  have h1 : a ^ 2 < 1 := by nlinarith
  have h2 : 0 ≤ ‖x.1‖ ^ 2 + (x.2 - t) ^ 2 := by positivity
  nlinarith

omit [InnerProductSpace ℝ P] in
/-- **The candidates are complete**: the boundary of the sweep lies on the two spheres and
the tube, by the contact conditions. -/
theorem frontier_subset_M : frontier (sweptI (G (P := P))) ⊆ M := by
  intro x hx
  obtain ⟨t, ht, h0, hin, -, -⟩ :=
    frontier_sweptI_subset_contactSet continuous_G
      (fun x t => (hasDerivAt_G x t).differentiableAt) hx
  have h0' : ‖x.1‖ ^ 2 + (x.2 - t) ^ 2 = 1 := by unfold G at h0; linarith
  rcases eq_or_lt_of_le ht.1 with h | h
  · refine Or.inl (Or.inl ?_)
    show ‖x.1‖ ^ 2 + x.2 ^ 2 = 1
    rw [← h] at h0'
    simpa using h0'
  rcases eq_or_lt_of_le ht.2 with h' | h'
  · refine Or.inl (Or.inr ?_)
    show ‖x.1‖ ^ 2 + (x.2 - 1) ^ 2 = 1
    rw [h'] at h0'
    exact h0'
  · have hd := (hin ⟨h, h'⟩).1
    rw [deriv_G] at hd
    have hz : x.2 = t := by linarith
    refine Or.inr ⟨?_, ?_⟩
    · rw [hz] at h0'
      simpa using h0'
    · rw [hz]
      exact ht

/-! ### The pieces -/

omit [InnerProductSpace ℝ P] in
/-- Cut along the three circles, the candidates are the seven pieces. -/
theorem cover : (M : Set (P × ℝ)) \ C = ⋃ i, Q i := by
  ext x
  constructor
  · rintro ⟨hM, hC⟩
    have hA : ¬ (‖x.1‖ ^ 2 = 1 ∧ x.2 = 0) := fun h => hC (Or.inl (Or.inl h))
    have hB : ¬ (‖x.1‖ ^ 2 = 1 ∧ x.2 = 1) := fun h => hC (Or.inl (Or.inr h))
    have hD : ¬ (‖x.1‖ ^ 2 = 3 / 4 ∧ x.2 = 1 / 2) := fun h => hC (Or.inr h)
    rcases hM with (h | h) | h
    · have h' : ‖x.1‖ ^ 2 + x.2 ^ 2 = 1 := h
      rcases lt_trichotomy x.2 0 with hz | hz | hz
      · exact mem_iUnion.2 ⟨.startOuter, h', hz⟩
      · have h2 : x.2 ^ 2 = 0 := by rw [hz]; norm_num
        exact absurd ⟨by linarith, hz⟩ hA
      · rcases lt_trichotomy x.2 (1 / 2) with hz' | hz' | hz'
        · exact mem_iUnion.2 ⟨.startBand, h', hz, hz'⟩
        · have h2 : x.2 ^ 2 = 1 / 4 := by rw [hz']; norm_num
          exact absurd ⟨by linarith, hz'⟩ hD
        · exact mem_iUnion.2 ⟨.startInner, h', hz'⟩
    · have h' : ‖x.1‖ ^ 2 + (x.2 - 1) ^ 2 = 1 := h
      rcases lt_trichotomy x.2 (1 / 2) with hz | hz | hz
      · exact mem_iUnion.2 ⟨.endInner, h', hz⟩
      · have h2 : (x.2 - 1) ^ 2 = 1 / 4 := by rw [hz]; norm_num
        exact absurd ⟨by linarith, hz⟩ hD
      · rcases lt_trichotomy x.2 1 with hz' | hz' | hz'
        · exact mem_iUnion.2 ⟨.endBand, h', hz, hz'⟩
        · have h2 : (x.2 - 1) ^ 2 = 0 := by rw [hz']; norm_num
          exact absurd ⟨by linarith, hz'⟩ hB
        · exact mem_iUnion.2 ⟨.endOuter, h', hz'⟩
    · obtain ⟨h1, h2, h3⟩ := h
      rcases eq_or_lt_of_le h2 with hz | hz
      · exact absurd ⟨h1, hz.symm⟩ hA
      rcases eq_or_lt_of_le h3 with hz' | hz'
      · exact absurd ⟨h1, hz'⟩ hB
      · exact mem_iUnion.2 ⟨.side, h1, hz, hz'⟩
  · intro hx
    obtain ⟨i, hi⟩ := mem_iUnion.1 hx
    cases i
    · obtain ⟨h1, h2⟩ := hi
      refine ⟨Or.inl (Or.inl h1), ?_⟩
      rintro ((⟨-, h4⟩ | ⟨-, h4⟩) | ⟨-, h4⟩) <;> linarith
    · obtain ⟨h1, h2, h3⟩ := hi
      refine ⟨Or.inl (Or.inl h1), ?_⟩
      rintro ((⟨-, h4⟩ | ⟨-, h4⟩) | ⟨-, h4⟩) <;> linarith
    · obtain ⟨h1, h2⟩ := hi
      refine ⟨Or.inl (Or.inl h1), ?_⟩
      rintro ((⟨-, h4⟩ | ⟨h5, h4⟩) | ⟨-, h4⟩)
      · linarith
      · have h6 : x.2 ^ 2 = 1 := by rw [h4]; norm_num
        linarith
      · linarith
    · obtain ⟨h1, h2⟩ := hi
      refine ⟨Or.inl (Or.inr h1), ?_⟩
      rintro ((⟨h5, h4⟩ | ⟨-, h4⟩) | ⟨-, h4⟩)
      · have h6 : (x.2 - 1) ^ 2 = 1 := by rw [h4]; norm_num
        linarith
      · linarith
      · linarith
    · obtain ⟨h1, h2, h3⟩ := hi
      refine ⟨Or.inl (Or.inr h1), ?_⟩
      rintro ((⟨-, h4⟩ | ⟨-, h4⟩) | ⟨-, h4⟩) <;> linarith
    · obtain ⟨h1, h2⟩ := hi
      refine ⟨Or.inl (Or.inr h1), ?_⟩
      rintro ((⟨-, h4⟩ | ⟨-, h4⟩) | ⟨-, h4⟩) <;> linarith
    · obtain ⟨h1, h2, h3⟩ := hi
      refine ⟨Or.inr ⟨h1, h2.le, h3.le⟩, ?_⟩
      rintro ((⟨-, h4⟩ | ⟨-, h4⟩) | ⟨h5, h4⟩) <;> linarith

omit [InnerProductSpace ℝ P] in
theorem setOf_norm_sq_lt (a : ℝ) : {p : P | ‖p‖ ^ 2 < a} = Metric.ball 0 (√a) := by
  ext p
  rw [mem_ball_zero_iff, Real.lt_sqrt (norm_nonneg p)]
  rfl

/-- The part of a unit sphere above a level is connected. -/
theorem isPreconnected_cap_above (c h : ℝ) (hh : 0 ≤ h) :
    IsPreconnected {x : P × ℝ | ‖x.1‖ ^ 2 + (x.2 - c) ^ 2 = 1 ∧ c + h < x.2} := by
  have himg : {x : P × ℝ | ‖x.1‖ ^ 2 + (x.2 - c) ^ 2 = 1 ∧ c + h < x.2} =
      (fun p : P => (p, c + √(1 - ‖p‖ ^ 2))) '' {p : P | ‖p‖ ^ 2 < 1 - h ^ 2} := by
    ext x
    constructor
    · rintro ⟨h1, h2⟩
      have hpos : 0 ≤ x.2 - c := by linarith
      have hsq : (x.2 - c) ^ 2 = 1 - ‖x.1‖ ^ 2 := by linarith
      refine ⟨x.1, ?_, ?_⟩
      · show ‖x.1‖ ^ 2 < 1 - h ^ 2
        nlinarith [mul_pos (show 0 < x.2 - c - h by linarith)
          (show 0 < x.2 - c + h by linarith)]
      · refine Prod.ext rfl ?_
        show c + √(1 - ‖x.1‖ ^ 2) = x.2
        rw [← hsq, Real.sqrt_sq hpos]
        ring
    · rintro ⟨p, hp, rfl⟩
      have hp' : ‖p‖ ^ 2 < 1 - h ^ 2 := hp
      have hnn : 0 ≤ 1 - ‖p‖ ^ 2 := by nlinarith [sq_nonneg h]
      refine ⟨?_, ?_⟩
      · show ‖p‖ ^ 2 + (c + √(1 - ‖p‖ ^ 2) - c) ^ 2 = 1
        rw [add_sub_cancel_left, Real.sq_sqrt hnn]
        ring
      · show c + h < c + √(1 - ‖p‖ ^ 2)
        have h3 : h < √(1 - ‖p‖ ^ 2) := (Real.lt_sqrt hh).2 (by linarith)
        linarith
  rw [himg, setOf_norm_sq_lt]
  exact (convex_ball (0 : P) _).isPreconnected.image _
    (by fun_prop : Continuous fun p : P => (p, c + √(1 - ‖p‖ ^ 2))).continuousOn

/-- The part of a unit sphere below a level is connected. -/
theorem isPreconnected_cap_below (c h : ℝ) (hh : 0 ≤ h) :
    IsPreconnected {x : P × ℝ | ‖x.1‖ ^ 2 + (x.2 - c) ^ 2 = 1 ∧ x.2 < c - h} := by
  have himg : {x : P × ℝ | ‖x.1‖ ^ 2 + (x.2 - c) ^ 2 = 1 ∧ x.2 < c - h} =
      (fun p : P => (p, c - √(1 - ‖p‖ ^ 2))) '' {p : P | ‖p‖ ^ 2 < 1 - h ^ 2} := by
    ext x
    constructor
    · rintro ⟨h1, h2⟩
      have hpos : 0 ≤ c - x.2 := by linarith
      have hsq : (c - x.2) ^ 2 = 1 - ‖x.1‖ ^ 2 := by
        have h3 : (c - x.2) ^ 2 = (x.2 - c) ^ 2 := by ring
        linarith
      refine ⟨x.1, ?_, ?_⟩
      · show ‖x.1‖ ^ 2 < 1 - h ^ 2
        nlinarith [mul_pos (show 0 < c - x.2 - h by linarith)
          (show 0 < c - x.2 + h by linarith)]
      · refine Prod.ext rfl ?_
        show c - √(1 - ‖x.1‖ ^ 2) = x.2
        rw [← hsq, Real.sqrt_sq hpos]
        ring
    · rintro ⟨p, hp, rfl⟩
      have hp' : ‖p‖ ^ 2 < 1 - h ^ 2 := hp
      have hnn : 0 ≤ 1 - ‖p‖ ^ 2 := by nlinarith [sq_nonneg h]
      refine ⟨?_, ?_⟩
      · show ‖p‖ ^ 2 + (c - √(1 - ‖p‖ ^ 2) - c) ^ 2 = 1
        have h3 : (c - √(1 - ‖p‖ ^ 2) - c) ^ 2 = √(1 - ‖p‖ ^ 2) ^ 2 := by ring
        rw [h3, Real.sq_sqrt hnn]
        ring
      · show c - √(1 - ‖p‖ ^ 2) < c - h
        have h3 : h < √(1 - ‖p‖ ^ 2) := (Real.lt_sqrt hh).2 (by linarith)
        linarith
  rw [himg, setOf_norm_sq_lt]
  exact (convex_ball (0 : P) _).isPreconnected.image _
    (by fun_prop : Continuous fun p : P => (p, c - √(1 - ‖p‖ ^ 2))).continuousOn

/-- A band of a unit sphere between two levels, short of its poles, is connected, in a space
of three dimensions or more. -/
theorem isPreconnected_band (hP : 1 < Module.rank ℝ P) (c a b : ℝ) (ha : -1 ≤ a)
    (hb : b ≤ 1) :
    IsPreconnected
      {x : P × ℝ | ‖x.1‖ ^ 2 + (x.2 - c) ^ 2 = 1 ∧ c + a < x.2 ∧ x.2 < c + b} := by
  have himg : {x : P × ℝ | ‖x.1‖ ^ 2 + (x.2 - c) ^ 2 = 1 ∧ c + a < x.2 ∧ x.2 < c + b} =
      (fun q : P × ℝ => (√(1 - (q.2 - c) ^ 2) • q.1, q.2)) ''
        (Metric.sphere (0 : P) 1 ×ˢ Ioo (c + a) (c + b)) := by
    ext x
    constructor
    · rintro ⟨h1, h2, h3⟩
      have hr : 0 < 1 - (x.2 - c) ^ 2 := by
        nlinarith [mul_pos (show 0 < 1 - (x.2 - c) by linarith)
          (show 0 < 1 + (x.2 - c) by linarith)]
      have hn : ‖x.1‖ ^ 2 = 1 - (x.2 - c) ^ 2 := by linarith
      have hnorm : ‖x.1‖ = √(1 - (x.2 - c) ^ 2) := by
        rw [← hn, Real.sqrt_sq (norm_nonneg _)]
      have hpos : 0 < ‖x.1‖ := by
        rw [hnorm]
        exact Real.sqrt_pos.2 hr
      refine ⟨(‖x.1‖⁻¹ • x.1, x.2), ⟨?_, h2, h3⟩, ?_⟩
      · rw [mem_sphere_zero_iff_norm, norm_smul, norm_inv, norm_norm,
          inv_mul_cancel₀ hpos.ne']
      · refine Prod.ext ?_ rfl
        show √(1 - (x.2 - c) ^ 2) • ‖x.1‖⁻¹ • x.1 = x.1
        rw [← hnorm, smul_smul, mul_inv_cancel₀ hpos.ne', one_smul]
    · rintro ⟨⟨u, z⟩, ⟨hu, hz⟩, rfl⟩
      have hu1 : ‖u‖ = 1 := mem_sphere_zero_iff_norm.1 hu
      have hz1 : c + a < z := hz.1
      have hz2 : z < c + b := hz.2
      have hr : 0 < 1 - (z - c) ^ 2 := by
        nlinarith [mul_pos (show 0 < 1 - (z - c) by linarith)
          (show 0 < 1 + (z - c) by linarith)]
      refine ⟨?_, hz1, hz2⟩
      show ‖√(1 - (z - c) ^ 2) • u‖ ^ 2 + (z - c) ^ 2 = 1
      rw [norm_sq_smul, hu1, Real.sq_sqrt hr.le]
      ring
  rw [himg]
  exact ((isPreconnected_sphere hP 0 1).prod isPreconnected_Ioo).image _
    (by fun_prop : Continuous fun q : P × ℝ => (√(1 - (q.2 - c) ^ 2) • q.1, q.2)).continuousOn

/-- Each piece is connected. -/
theorem isPreconnected_Q (hP : 1 < Module.rank ℝ P) (i : Piece) :
    IsPreconnected (Q (P := P) i) := by
  cases i
  · have e : Q (P := P) .startOuter =
        {x : P × ℝ | ‖x.1‖ ^ 2 + (x.2 - 0) ^ 2 = 1 ∧ x.2 < 0 - 0} := by
      ext x
      exact ⟨fun h => ⟨by simpa using h.1, by linarith [h.2]⟩,
        fun h => ⟨by simpa using h.1, by linarith [h.2]⟩⟩
    rw [e]
    exact isPreconnected_cap_below 0 0 le_rfl
  · have e : Q (P := P) .startBand =
        {x : P × ℝ | ‖x.1‖ ^ 2 + (x.2 - 0) ^ 2 = 1 ∧ 0 + 0 < x.2 ∧ x.2 < 0 + 1 / 2} := by
      ext x
      exact ⟨fun h => ⟨by simpa using h.1, by linarith [h.2.1], by linarith [h.2.2]⟩,
        fun h => ⟨by simpa using h.1, by linarith [h.2.1], by linarith [h.2.2]⟩⟩
    rw [e]
    exact isPreconnected_band hP 0 0 (1 / 2) (by norm_num) (by norm_num)
  · have e : Q (P := P) .startInner =
        {x : P × ℝ | ‖x.1‖ ^ 2 + (x.2 - 0) ^ 2 = 1 ∧ 0 + 1 / 2 < x.2} := by
      ext x
      exact ⟨fun h => ⟨by simpa using h.1, by linarith [h.2]⟩,
        fun h => ⟨by simpa using h.1, by linarith [h.2]⟩⟩
    rw [e]
    exact isPreconnected_cap_above 0 (1 / 2) (by norm_num)
  · have e : Q (P := P) .endInner =
        {x : P × ℝ | ‖x.1‖ ^ 2 + (x.2 - 1) ^ 2 = 1 ∧ x.2 < 1 - 1 / 2} := by
      ext x
      exact ⟨fun h => ⟨h.1, by linarith [h.2]⟩, fun h => ⟨h.1, by linarith [h.2]⟩⟩
    rw [e]
    exact isPreconnected_cap_below 1 (1 / 2) (by norm_num)
  · have e : Q (P := P) .endBand =
        {x : P × ℝ | ‖x.1‖ ^ 2 + (x.2 - 1) ^ 2 = 1 ∧ 1 + -(1 / 2) < x.2 ∧ x.2 < 1 + 0} := by
      ext x
      exact ⟨fun h => ⟨h.1, by linarith [h.2.1], by linarith [h.2.2]⟩,
        fun h => ⟨h.1, by linarith [h.2.1], by linarith [h.2.2]⟩⟩
    rw [e]
    exact isPreconnected_band hP 1 (-(1 / 2)) 0 (by norm_num) (by norm_num)
  · have e : Q (P := P) .endOuter =
        {x : P × ℝ | ‖x.1‖ ^ 2 + (x.2 - 1) ^ 2 = 1 ∧ 1 + 0 < x.2} := by
      ext x
      exact ⟨fun h => ⟨h.1, by linarith [h.2]⟩, fun h => ⟨h.1, by linarith [h.2]⟩⟩
    rw [e]
    exact isPreconnected_cap_above 1 0 le_rfl
  · have e : Q (P := P) .side = Metric.sphere (0 : P) 1 ×ˢ Ioo (0 : ℝ) 1 := by
      ext x
      constructor
      · rintro ⟨h1, h2, h3⟩
        refine ⟨?_, h2, h3⟩
        rw [mem_sphere_zero_iff_norm]
        have h4 := Real.sqrt_sq (norm_nonneg x.1)
        rw [h1, Real.sqrt_one] at h4
        exact h4.symm
      · rintro ⟨h1, h2, h3⟩
        rw [mem_sphere_zero_iff_norm] at h1
        exact ⟨by rw [h1]; norm_num, h2, h3⟩
    rw [e]
    exact (isPreconnected_sphere hP 0 1).prod isPreconnected_Ioo

/-! ### The equations -/

/-- The unit sphere about the point at height `c` on the axis, as an equation. -/
def gs (c : ℝ) (x : P × ℝ) : ℝ := ‖x.1‖ ^ 2 + (x.2 - c) ^ 2 - 1

/-- The tube, as an equation. -/
def gt (x : P × ℝ) : ℝ := ‖x.1‖ ^ 2 - 1

/-- The equation of the surface each piece lies on. -/
def g : Piece → P × ℝ → ℝ
  | .startOuter => gs 0
  | .startBand => gs 0
  | .startInner => gs 0
  | .endInner => gs 1
  | .endBand => gs 1
  | .endOuter => gs 1
  | .side => gt

/-- The other candidates, for each piece. -/
def K : Piece → Set (P × ℝ)
  | .startOuter => sphere₁ ∪ tube
  | .startBand => sphere₁ ∪ tube
  | .startInner => sphere₁ ∪ tube
  | .endInner => sphere₀ ∪ tube
  | .endBand => sphere₀ ∪ tube
  | .endOuter => sphere₀ ∪ tube
  | .side => sphere₀ ∪ sphere₁

omit [InnerProductSpace ℝ P] in
theorem isClosed_sphere₀ : IsClosed (sphere₀ : Set (P × ℝ)) :=
  isClosed_eq (by fun_prop) continuous_const

omit [InnerProductSpace ℝ P] in
theorem isClosed_sphere₁ : IsClosed (sphere₁ : Set (P × ℝ)) :=
  isClosed_eq (by fun_prop) continuous_const

omit [InnerProductSpace ℝ P] in
theorem isClosed_tube : IsClosed (tube : Set (P × ℝ)) :=
  (isClosed_eq (by fun_prop) continuous_const).inter (isClosed_Icc.preimage continuous_snd)

omit [InnerProductSpace ℝ P] in
theorem isClosed_K (i : Piece) : IsClosed (K (P := P) i) := by
  cases i
  · exact isClosed_sphere₁.union isClosed_tube
  · exact isClosed_sphere₁.union isClosed_tube
  · exact isClosed_sphere₁.union isClosed_tube
  · exact isClosed_sphere₀.union isClosed_tube
  · exact isClosed_sphere₀.union isClosed_tube
  · exact isClosed_sphere₀.union isClosed_tube
  · exact isClosed_sphere₀.union isClosed_sphere₁

theorem contDiff_gs (c : ℝ) : ContDiff ℝ 1 (gs (P := P) c) :=
  (((contDiff_norm_sq ℝ).comp contDiff_fst).add
    ((contDiff_snd.sub contDiff_const).pow 2)).sub contDiff_const

theorem contDiff_gt : ContDiff ℝ 1 (gt (P := P)) :=
  ((contDiff_norm_sq ℝ).comp contDiff_fst).sub contDiff_const

theorem norm_sq_add_smul (p : P) (s : ℝ) : ‖p + s • p‖ ^ 2 = (1 + s) ^ 2 * ‖p‖ ^ 2 := by
  have h : p + s • p = (1 + s) • p := by rw [add_smul, one_smul]
  rw [h, norm_sq_smul]

theorem norm_sq_sub_smul (p : P) (s : ℝ) : ‖p - s • p‖ ^ 2 = (1 - s) ^ 2 * ‖p‖ ^ 2 := by
  have h : p - s • p = (1 - s) • p := by rw [sub_smul, one_smul]
  rw [h, norm_sq_smul]

/-- A sphere's equation along a step out along its radius. -/
theorem gs_out (c : ℝ) (x n : P × ℝ) (h1 : n.1 = x.1) (h2 : n.2 = x.2 - c)
    (hx : gs c x = 0) (s : ℝ) : gs c (x + s • n) = (1 + s) ^ 2 - 1 := by
  have h3 : ‖x.1‖ ^ 2 + (x.2 - c) ^ 2 = 1 := by unfold gs at hx; linarith
  show ‖x.1 + s • n.1‖ ^ 2 + (x.2 + s * n.2 - c) ^ 2 - 1 = (1 + s) ^ 2 - 1
  rw [h1, h2, norm_sq_add_smul]
  have h4 : (x.2 + s * (x.2 - c) - c) ^ 2 = (1 + s) ^ 2 * (x.2 - c) ^ 2 := by ring
  rw [h4, ← mul_add, h3, mul_one]

/-- A sphere's equation along a step in along its radius. -/
theorem gs_in (c : ℝ) (x n : P × ℝ) (h1 : n.1 = x.1) (h2 : n.2 = x.2 - c)
    (hx : gs c x = 0) (s : ℝ) : gs c (x - s • n) = (1 - s) ^ 2 - 1 := by
  have h3 : ‖x.1‖ ^ 2 + (x.2 - c) ^ 2 = 1 := by unfold gs at hx; linarith
  show ‖x.1 - s • n.1‖ ^ 2 + (x.2 - s * n.2 - c) ^ 2 - 1 = (1 - s) ^ 2 - 1
  rw [h1, h2, norm_sq_sub_smul]
  have h4 : (x.2 - s * (x.2 - c) - c) ^ 2 = (1 - s) ^ 2 * (x.2 - c) ^ 2 := by ring
  rw [h4, ← mul_add, h3, mul_one]

/-- The tube's equation along a step out from the axis. -/
theorem gt_out (x n : P × ℝ) (h1 : n.1 = x.1) (hx : gt x = 0) (s : ℝ) :
    gt (x + s • n) = (1 + s) ^ 2 - 1 := by
  have h3 : ‖x.1‖ ^ 2 = 1 := by unfold gt at hx; linarith
  show ‖x.1 + s • n.1‖ ^ 2 - 1 = (1 + s) ^ 2 - 1
  rw [h1, norm_sq_add_smul, h3, mul_one]

/-- The tube's equation along a step in toward the axis. -/
theorem gt_in (x n : P × ℝ) (h1 : n.1 = x.1) (hx : gt x = 0) (s : ℝ) :
    gt (x - s • n) = (1 - s) ^ 2 - 1 := by
  have h3 : ‖x.1‖ ^ 2 = 1 := by unfold gt at hx; linarith
  show ‖x.1 - s • n.1‖ ^ 2 - 1 = (1 - s) ^ 2 - 1
  rw [h1, norm_sq_sub_smul, h3, mul_one]

/-- A sphere's gradient is not zero on the sphere. -/
theorem regular_gs (c : ℝ) (x : P × ℝ) (hx : gs c x = 0) :
    ∃ g' : P × ℝ →L[ℝ] ℝ, HasStrictFDerivAt (gs c) g' x ∧ g' ≠ 0 := by
  refine exists_hasStrictFDerivAt_ne_zero (n := (x.1, x.2 - c)) (contDiff_gs c).contDiffAt hx
    one_pos (eventually_of_forall_small one_pos fun s hs _ => ?_)
  rw [gs_out c x (x.1, x.2 - c) rfl rfl hx]
  nlinarith

/-- The tube's gradient is not zero on the tube. -/
theorem regular_gt (x : P × ℝ) (hx : gt x = 0) :
    ∃ g' : P × ℝ →L[ℝ] ℝ, HasStrictFDerivAt gt g' x ∧ g' ≠ 0 := by
  refine exists_hasStrictFDerivAt_ne_zero (n := (x.1, 0)) contDiff_gt.contDiffAt hx
    one_pos (eventually_of_forall_small one_pos fun s hs _ => ?_)
  rw [gt_out x (x.1, 0) rfl hx]
  nlinarith

omit [InnerProductSpace ℝ P] in
theorem g_zero (i : Piece) : ∀ y ∈ Q (P := P) i, g i y = 0 := by
  intro y hy
  cases i
  · show ‖y.1‖ ^ 2 + (y.2 - 0) ^ 2 - 1 = 0
    have h := hy.1
    rw [sub_zero]
    linarith
  · show ‖y.1‖ ^ 2 + (y.2 - 0) ^ 2 - 1 = 0
    have h := hy.1
    rw [sub_zero]
    linarith
  · show ‖y.1‖ ^ 2 + (y.2 - 0) ^ 2 - 1 = 0
    have h := hy.1
    rw [sub_zero]
    linarith
  · show ‖y.1‖ ^ 2 + (y.2 - 1) ^ 2 - 1 = 0
    linarith [hy.1]
  · show ‖y.1‖ ^ 2 + (y.2 - 1) ^ 2 - 1 = 0
    linarith [hy.1]
  · show ‖y.1‖ ^ 2 + (y.2 - 1) ^ 2 - 1 = 0
    linarith [hy.1]
  · show ‖y.1‖ ^ 2 - 1 = 0
    linarith [hy.1]

theorem regular_g (i : Piece) :
    ∀ y ∈ Q (P := P) i, ∃ g' : P × ℝ →L[ℝ] ℝ, HasStrictFDerivAt (g i) g' y ∧ g' ≠ 0 := by
  intro y hy
  have h0 := g_zero i y hy
  cases i
  · exact regular_gs 0 y h0
  · exact regular_gs 0 y h0
  · exact regular_gs 0 y h0
  · exact regular_gs 1 y h0
  · exact regular_gs 1 y h0
  · exact regular_gs 1 y h0
  · exact regular_gt y h0

omit [InnerProductSpace ℝ P] in
/-- No piece touches another candidate. -/
theorem off_K (i : Piece) : ∀ y ∈ Q (P := P) i, y ∉ K i := by
  intro y hy
  cases i
  · obtain ⟨h1, h2⟩ := hy
    rintro (h | ⟨h3, h4, -⟩)
    · have h' : ‖y.1‖ ^ 2 + (y.2 - 1) ^ 2 = 1 := h
      nlinarith
    · linarith
  · obtain ⟨h1, h2, h3⟩ := hy
    rintro (h | ⟨h4, -, -⟩)
    · have h' : ‖y.1‖ ^ 2 + (y.2 - 1) ^ 2 = 1 := h
      nlinarith
    · nlinarith
  · obtain ⟨h1, h2⟩ := hy
    rintro (h | ⟨h4, -, -⟩)
    · have h' : ‖y.1‖ ^ 2 + (y.2 - 1) ^ 2 = 1 := h
      nlinarith
    · nlinarith
  · obtain ⟨h1, h2⟩ := hy
    rintro (h | ⟨h4, -, -⟩)
    · have h' : ‖y.1‖ ^ 2 + y.2 ^ 2 = 1 := h
      nlinarith
    · nlinarith [mul_pos (show 0 < 1 - y.2 by linarith) (show 0 < 1 - y.2 by linarith)]
  · obtain ⟨h1, h2, h3⟩ := hy
    rintro (h | ⟨h4, -, -⟩)
    · have h' : ‖y.1‖ ^ 2 + y.2 ^ 2 = 1 := h
      nlinarith
    · nlinarith [mul_pos (show 0 < 1 - y.2 by linarith) (show 0 < 1 - y.2 by linarith)]
  · obtain ⟨h1, h2⟩ := hy
    rintro (h | ⟨-, -, h5⟩)
    · have h' : ‖y.1‖ ^ 2 + y.2 ^ 2 = 1 := h
      nlinarith
    · linarith
  · obtain ⟨h1, h2, h3⟩ := hy
    rintro (h | h)
    · have h' : ‖y.1‖ ^ 2 + y.2 ^ 2 = 1 := h
      nlinarith
    · have h' : ‖y.1‖ ^ 2 + (y.2 - 1) ^ 2 = 1 := h
      nlinarith [mul_pos (show 0 < 1 - y.2 by linarith) (show 0 < 1 - y.2 by linarith)]

omit [InnerProductSpace ℝ P] in
theorem gs_zero_iff₀ (z : P × ℝ) : gs 0 z = 0 ↔ z ∈ (sphere₀ : Set (P × ℝ)) := by
  show ‖z.1‖ ^ 2 + (z.2 - 0) ^ 2 - 1 = 0 ↔ ‖z.1‖ ^ 2 + z.2 ^ 2 = 1
  rw [sub_zero]
  constructor <;> intro h <;> linarith

omit [InnerProductSpace ℝ P] in
theorem gs_zero_iff₁ (z : P × ℝ) : gs 1 z = 0 ↔ z ∈ (sphere₁ : Set (P × ℝ)) := by
  show ‖z.1‖ ^ 2 + (z.2 - 1) ^ 2 - 1 = 0 ↔ ‖z.1‖ ^ 2 + (z.2 - 1) ^ 2 = 1
  constructor <;> intro h <;> linarith

omit [InnerProductSpace ℝ P] in
/-- Near a point of a piece the candidates are the piece's own surface and the others. -/
theorem near (i : Piece) :
    ∀ y ∈ Q (P := P) i, ∀ᶠ z in 𝓝 y, (z ∈ (M : Set (P × ℝ)) ↔ g i z = 0 ∨ z ∈ K i) := by
  intro y hy
  have hM : ∀ z : P × ℝ, z ∈ (M : Set (P × ℝ)) ↔
      (z ∈ (sphere₀ : Set (P × ℝ)) ∨ z ∈ (sphere₁ : Set (P × ℝ))) ∨
        z ∈ (tube : Set (P × ℝ)) := fun z => Iff.rfl
  cases i
  · refine Eventually.of_forall fun z => ?_
    show z ∈ M ↔ gs 0 z = 0 ∨ (z ∈ sphere₁ ∨ z ∈ tube)
    rw [hM, gs_zero_iff₀]
    tauto
  · refine Eventually.of_forall fun z => ?_
    show z ∈ M ↔ gs 0 z = 0 ∨ (z ∈ sphere₁ ∨ z ∈ tube)
    rw [hM, gs_zero_iff₀]
    tauto
  · refine Eventually.of_forall fun z => ?_
    show z ∈ M ↔ gs 0 z = 0 ∨ (z ∈ sphere₁ ∨ z ∈ tube)
    rw [hM, gs_zero_iff₀]
    tauto
  · refine Eventually.of_forall fun z => ?_
    show z ∈ M ↔ gs 1 z = 0 ∨ (z ∈ sphere₀ ∨ z ∈ tube)
    rw [hM, gs_zero_iff₁]
    tauto
  · refine Eventually.of_forall fun z => ?_
    show z ∈ M ↔ gs 1 z = 0 ∨ (z ∈ sphere₀ ∨ z ∈ tube)
    rw [hM, gs_zero_iff₁]
    tauto
  · refine Eventually.of_forall fun z => ?_
    show z ∈ M ↔ gs 1 z = 0 ∨ (z ∈ sphere₀ ∨ z ∈ tube)
    rw [hM, gs_zero_iff₁]
    tauto
  · have hopen : IsOpen {z : P × ℝ | z.2 ∈ Ioo (0 : ℝ) 1} := isOpen_Ioo.preimage continuous_snd
    filter_upwards [hopen.mem_nhds (show y.2 ∈ Ioo (0 : ℝ) 1 from ⟨hy.2.1, hy.2.2⟩)] with z hz
    have hz' : z.2 ∈ Ioo (0 : ℝ) 1 := hz
    have ht : z ∈ (tube : Set (P × ℝ)) ↔ gt z = 0 := by
      constructor
      · rintro ⟨h1, -⟩
        show ‖z.1‖ ^ 2 - 1 = 0
        linarith
      · intro h
        have h' : ‖z.1‖ ^ 2 - 1 = 0 := h
        exact ⟨by linarith, hz'.1.le, hz'.2.le⟩
    show z ∈ M ↔ gt z = 0 ∨ (z ∈ sphere₀ ∨ z ∈ sphere₁)
    rw [hM, ht]
    tauto

/-! ### The probes -/

/-- A point of each piece, given a unit vector `e` across the axis. -/
noncomputable def x₀ (e : P) : Piece → P × ℝ
  | .startOuter => (0, -1)
  | .startBand => ((12 / 13 : ℝ) • e, 5 / 13)
  | .startInner => (0, 1)
  | .endInner => (0, 0)
  | .endBand => ((12 / 13 : ℝ) • e, 8 / 13)
  | .endOuter => (0, 2)
  | .side => (e, 1 / 2)

/-- The direction of the probes of each piece: out along the radius of the piece's sphere,
or out from the axis for the tube. -/
noncomputable def n (e : P) : Piece → P × ℝ
  | .startOuter => (0, -1 - 0)
  | .startBand => ((12 / 13 : ℝ) • e, 5 / 13 - 0)
  | .startInner => (0, 1 - 0)
  | .endInner => (0, 0 - 1)
  | .endBand => ((12 / 13 : ℝ) • e, 8 / 13 - 1)
  | .endOuter => (0, 2 - 1)
  | .side => (e, 0)

theorem norm_sq_e {e : P} (he : ‖e‖ = 1) : ‖(12 / 13 : ℝ) • e‖ ^ 2 = 144 / 169 := by
  rw [norm_sq_smul, he]
  norm_num

theorem x₀_mem {e : P} (he : ‖e‖ = 1) (i : Piece) : x₀ e i ∈ Q i := by
  cases i
  · refine ⟨?_, ?_⟩
    · show ‖(0 : P)‖ ^ 2 + (-1 : ℝ) ^ 2 = 1
      rw [norm_zero]
      norm_num
    · show (-1 : ℝ) < 0
      norm_num
  · refine ⟨?_, ?_, ?_⟩
    · show ‖(12 / 13 : ℝ) • e‖ ^ 2 + (5 / 13 : ℝ) ^ 2 = 1
      rw [norm_sq_e he]
      norm_num
    · show (0 : ℝ) < 5 / 13
      norm_num
    · show (5 / 13 : ℝ) < 1 / 2
      norm_num
  · refine ⟨?_, ?_⟩
    · show ‖(0 : P)‖ ^ 2 + (1 : ℝ) ^ 2 = 1
      rw [norm_zero]
      norm_num
    · show (1 / 2 : ℝ) < 1
      norm_num
  · refine ⟨?_, ?_⟩
    · show ‖(0 : P)‖ ^ 2 + ((0 : ℝ) - 1) ^ 2 = 1
      rw [norm_zero]
      norm_num
    · show (0 : ℝ) < 1 / 2
      norm_num
  · refine ⟨?_, ?_, ?_⟩
    · show ‖(12 / 13 : ℝ) • e‖ ^ 2 + ((8 / 13 : ℝ) - 1) ^ 2 = 1
      rw [norm_sq_e he]
      norm_num
    · show (1 / 2 : ℝ) < 8 / 13
      norm_num
    · show (8 / 13 : ℝ) < 1
      norm_num
  · refine ⟨?_, ?_⟩
    · show ‖(0 : P)‖ ^ 2 + ((2 : ℝ) - 1) ^ 2 = 1
      rw [norm_zero]
      norm_num
    · show (1 : ℝ) < 2
      norm_num
  · refine ⟨?_, ?_, ?_⟩
    · show ‖e‖ ^ 2 = 1
      rw [he]
      norm_num
    · show (0 : ℝ) < 1 / 2
      norm_num
    · show (1 / 2 : ℝ) < 1
      norm_num

/-- Each piece's equation is above zero a small step out. -/
theorem g_pos {e : P} (he : ‖e‖ = 1) (i : Piece) :
    ∀ᶠ s in 𝓝[>] (0 : ℝ), 0 < g i (x₀ e i + s • n e i) := by
  refine eventually_of_forall_small one_pos fun s hs _ => ?_
  have h0 := g_zero i _ (x₀_mem he i)
  cases i
  · rw [show g Piece.startOuter = gs (P := P) 0 from rfl,
      gs_out 0 (x₀ e .startOuter) (n e .startOuter) rfl rfl h0]
    nlinarith
  · rw [show g Piece.startBand = gs (P := P) 0 from rfl,
      gs_out 0 (x₀ e .startBand) (n e .startBand) rfl rfl h0]
    nlinarith
  · rw [show g Piece.startInner = gs (P := P) 0 from rfl,
      gs_out 0 (x₀ e .startInner) (n e .startInner) rfl rfl h0]
    nlinarith
  · rw [show g Piece.endInner = gs (P := P) 1 from rfl,
      gs_out 1 (x₀ e .endInner) (n e .endInner) rfl rfl h0]
    nlinarith
  · rw [show g Piece.endBand = gs (P := P) 1 from rfl,
      gs_out 1 (x₀ e .endBand) (n e .endBand) rfl rfl h0]
    nlinarith
  · rw [show g Piece.endOuter = gs (P := P) 1 from rfl,
      gs_out 1 (x₀ e .endOuter) (n e .endOuter) rfl rfl h0]
    nlinarith
  · rw [show g Piece.side = gt (P := P) from rfl, gt_out (x₀ e .side) (n e .side) rfl h0]
    nlinarith

/-- Each piece's equation is below zero a small step in. -/
theorem g_neg {e : P} (he : ‖e‖ = 1) (i : Piece) :
    ∀ᶠ s in 𝓝[>] (0 : ℝ), g i (x₀ e i - s • n e i) < 0 := by
  refine eventually_of_forall_small one_pos fun s hs hs1 => ?_
  have h0 := g_zero i _ (x₀_mem he i)
  cases i
  · rw [show g Piece.startOuter = gs (P := P) 0 from rfl,
      gs_in 0 (x₀ e .startOuter) (n e .startOuter) rfl rfl h0]
    nlinarith
  · rw [show g Piece.startBand = gs (P := P) 0 from rfl,
      gs_in 0 (x₀ e .startBand) (n e .startBand) rfl rfl h0]
    nlinarith
  · rw [show g Piece.startInner = gs (P := P) 0 from rfl,
      gs_in 0 (x₀ e .startInner) (n e .startInner) rfl rfl h0]
    nlinarith
  · rw [show g Piece.endInner = gs (P := P) 1 from rfl,
      gs_in 1 (x₀ e .endInner) (n e .endInner) rfl rfl h0]
    nlinarith
  · rw [show g Piece.endBand = gs (P := P) 1 from rfl,
      gs_in 1 (x₀ e .endBand) (n e .endBand) rfl rfl h0]
    nlinarith
  · rw [show g Piece.endOuter = gs (P := P) 1 from rfl,
      gs_in 1 (x₀ e .endOuter) (n e .endOuter) rfl rfl h0]
    nlinarith
  · rw [show g Piece.side = gt (P := P) from rfl, gt_in (x₀ e .side) (n e .side) rfl h0]
    nlinarith

/-- The keep test of a piece: of its two probes, the sweep holds one and not the other. -/
def Kept (e : P) (i : Piece) : Prop :=
  ∃ᶠ s in 𝓝[>] (0 : ℝ), (x₀ e i + s • n e i ∈ sweptI G ↔ x₀ e i - s • n e i ∉ sweptI G)

theorem kept_startOuter (e : P) : Kept e .startOuter := by
  refine frequently_of_forall_small one_pos fun s hs hs1 => ?_
  have hout : x₀ e .startOuter + s • n e .startOuter ∉ sweptI G := by
    rw [mem_sweptI_iff]
    rintro ⟨t, ht, h⟩
    have h' : ‖(0 : P) + s • (0 : P)‖ ^ 2 + (-1 + s * (-1 - 0) - t) ^ 2 ≤ 1 := h
    rw [smul_zero, add_zero, norm_zero] at h'
    nlinarith [ht.1]
  have hin : x₀ e .startOuter - s • n e .startOuter ∈ sweptI G := by
    rw [mem_sweptI_iff]
    refine ⟨0, ⟨le_rfl, zero_le_one⟩, ?_⟩
    show ‖(0 : P) - s • (0 : P)‖ ^ 2 + (-1 - s * (-1 - 0) - 0) ^ 2 ≤ 1
    rw [smul_zero, sub_zero, norm_zero]
    nlinarith
  exact ⟨fun h => absurd h hout, fun h => absurd hin h⟩

theorem kept_endOuter (e : P) : Kept e .endOuter := by
  refine frequently_of_forall_small one_pos fun s hs hs1 => ?_
  have hout : x₀ e .endOuter + s • n e .endOuter ∉ sweptI G := by
    rw [mem_sweptI_iff]
    rintro ⟨t, ht, h⟩
    have h' : ‖(0 : P) + s • (0 : P)‖ ^ 2 + (2 + s * (2 - 1) - t) ^ 2 ≤ 1 := h
    rw [smul_zero, add_zero, norm_zero] at h'
    nlinarith [ht.2]
  have hin : x₀ e .endOuter - s • n e .endOuter ∈ sweptI G := by
    rw [mem_sweptI_iff]
    refine ⟨1, ⟨zero_le_one, le_rfl⟩, ?_⟩
    show ‖(0 : P) - s • (0 : P)‖ ^ 2 + (2 - s * (2 - 1) - 1) ^ 2 ≤ 1
    rw [smul_zero, sub_zero, norm_zero]
    nlinarith
  exact ⟨fun h => absurd h hout, fun h => absurd hin h⟩

theorem kept_side {e : P} (he : ‖e‖ = 1) : Kept e .side := by
  refine frequently_of_forall_small one_pos fun s hs hs1 => ?_
  have hout : x₀ e .side + s • n e .side ∉ sweptI G := by
    rw [mem_sweptI_iff]
    rintro ⟨t, ht, h⟩
    have h' : ‖e + s • e‖ ^ 2 + (1 / 2 + s * 0 - t) ^ 2 ≤ 1 := h
    rw [norm_sq_add_smul, he] at h'
    nlinarith [sq_nonneg (1 / 2 + s * 0 - t)]
  have hin : x₀ e .side - s • n e .side ∈ sweptI G := by
    rw [mem_sweptI_iff]
    refine ⟨1 / 2, ⟨by norm_num, by norm_num⟩, ?_⟩
    show ‖e - s • e‖ ^ 2 + (1 / 2 - s * 0 - 1 / 2) ^ 2 ≤ 1
    rw [norm_sq_sub_smul, he]
    nlinarith
  exact ⟨fun h => absurd h hout, fun h => absurd hin h⟩

theorem dropped_startBand {e : P} (he : ‖e‖ = 1) : ¬ Kept e .startBand := by
  refine not_frequently_of_forall_small (show (0 : ℝ) < 1 / 12 by norm_num) fun s hs hs1 h => ?_
  have hp : x₀ e .startBand + s • n e .startBand ∈ sweptI G := by
    rw [mem_sweptI_iff]
    refine ⟨5 / 13 + s * (5 / 13 - 0), ⟨by nlinarith, by nlinarith⟩, ?_⟩
    show ‖(12 / 13 : ℝ) • e + s • (12 / 13 : ℝ) • e‖ ^ 2 +
      (5 / 13 + s * (5 / 13 - 0) - (5 / 13 + s * (5 / 13 - 0))) ^ 2 ≤ 1
    rw [norm_sq_add_smul, norm_sq_e he]
    nlinarith
  have hm : x₀ e .startBand - s • n e .startBand ∈ sweptI G := by
    rw [mem_sweptI_iff]
    refine ⟨5 / 13 - s * (5 / 13 - 0), ⟨by nlinarith, by nlinarith⟩, ?_⟩
    show ‖(12 / 13 : ℝ) • e - s • (12 / 13 : ℝ) • e‖ ^ 2 +
      (5 / 13 - s * (5 / 13 - 0) - (5 / 13 - s * (5 / 13 - 0))) ^ 2 ≤ 1
    rw [norm_sq_sub_smul, norm_sq_e he]
    nlinarith
  exact h.1 hp hm

theorem dropped_endBand {e : P} (he : ‖e‖ = 1) : ¬ Kept e .endBand := by
  refine not_frequently_of_forall_small (show (0 : ℝ) < 1 / 12 by norm_num) fun s hs hs1 h => ?_
  have hp : x₀ e .endBand + s • n e .endBand ∈ sweptI G := by
    rw [mem_sweptI_iff]
    refine ⟨8 / 13 + s * (8 / 13 - 1), ⟨by nlinarith, by nlinarith⟩, ?_⟩
    show ‖(12 / 13 : ℝ) • e + s • (12 / 13 : ℝ) • e‖ ^ 2 +
      (8 / 13 + s * (8 / 13 - 1) - (8 / 13 + s * (8 / 13 - 1))) ^ 2 ≤ 1
    rw [norm_sq_add_smul, norm_sq_e he]
    nlinarith
  have hm : x₀ e .endBand - s • n e .endBand ∈ sweptI G := by
    rw [mem_sweptI_iff]
    refine ⟨8 / 13 - s * (8 / 13 - 1), ⟨by nlinarith, by nlinarith⟩, ?_⟩
    show ‖(12 / 13 : ℝ) • e - s • (12 / 13 : ℝ) • e‖ ^ 2 +
      (8 / 13 - s * (8 / 13 - 1) - (8 / 13 - s * (8 / 13 - 1))) ^ 2 ≤ 1
    rw [norm_sq_sub_smul, norm_sq_e he]
    nlinarith
  exact h.1 hp hm

theorem dropped_startInner (e : P) : ¬ Kept e .startInner := by
  refine not_frequently_of_forall_small one_pos fun s hs hs1 h => ?_
  have hp : x₀ e .startInner + s • n e .startInner ∈ sweptI G := by
    rw [mem_sweptI_iff]
    refine ⟨1, ⟨zero_le_one, le_rfl⟩, ?_⟩
    show ‖(0 : P) + s • (0 : P)‖ ^ 2 + (1 + s * (1 - 0) - 1) ^ 2 ≤ 1
    rw [smul_zero, add_zero, norm_zero]
    nlinarith
  have hm : x₀ e .startInner - s • n e .startInner ∈ sweptI G := by
    rw [mem_sweptI_iff]
    refine ⟨1, ⟨zero_le_one, le_rfl⟩, ?_⟩
    show ‖(0 : P) - s • (0 : P)‖ ^ 2 + (1 - s * (1 - 0) - 1) ^ 2 ≤ 1
    rw [smul_zero, sub_zero, norm_zero]
    nlinarith
  exact h.1 hp hm

theorem dropped_endInner (e : P) : ¬ Kept e .endInner := by
  refine not_frequently_of_forall_small one_pos fun s hs hs1 h => ?_
  have hp : x₀ e .endInner + s • n e .endInner ∈ sweptI G := by
    rw [mem_sweptI_iff]
    refine ⟨0, ⟨le_rfl, zero_le_one⟩, ?_⟩
    show ‖(0 : P) + s • (0 : P)‖ ^ 2 + (0 + s * (0 - 1) - 0) ^ 2 ≤ 1
    rw [smul_zero, add_zero, norm_zero]
    nlinarith
  have hm : x₀ e .endInner - s • n e .endInner ∈ sweptI G := by
    rw [mem_sweptI_iff]
    refine ⟨0, ⟨le_rfl, zero_le_one⟩, ?_⟩
    show ‖(0 : P) - s • (0 : P)‖ ^ 2 + (0 - s * (0 - 1) - 0) ^ 2 ≤ 1
    rw [smul_zero, sub_zero, norm_zero]
    nlinarith
  exact h.1 hp hm

/-! ### The trimmed boundary -/

variable [CompleteSpace P]

/-- **The capsule, trimmed.** Off the three circles, the boundary of the ball's sweep is
exactly the three pieces whose probes differ: the outer cap of the first sphere, the outer
cap of the last, and the tube between. The four pieces the sweep holds on both sides, the
inner caps and the bands, are dropped. -/
theorem frontier_trimmed (hP : 1 < Module.rank ℝ P) :
    frontier (sweptI (G (P := P))) \ C = Q .startOuter ∪ Q .endOuter ∪ Q .side := by
  have : Nontrivial P := rank_pos_iff_nontrivial.1 (zero_lt_one.trans hP)
  obtain ⟨e, he⟩ := exists_norm_eq P zero_le_one
  have key := trim_by_equations (E := P × ℝ) (S := sweptI G) (M := M)
    (isClosed_sweptI continuous_G) regular frontier_subset_M C Q cover (isPreconnected_Q hP)
    g K isClosed_K regular_g g_zero off_K near (x₀ e) (n e) (x₀_mem he) (g_pos he) (g_neg he)
  rw [key]
  ext x
  simp only [mem_iUnion, mem_ofPred_eq, exists_prop, mem_union]
  constructor
  · rintro ⟨i, hi, hx⟩
    cases i
    · exact Or.inl (Or.inl hx)
    · exact absurd hi (dropped_startBand he)
    · exact absurd hi (dropped_startInner e)
    · exact absurd hi (dropped_endInner e)
    · exact absurd hi (dropped_endBand he)
    · exact Or.inl (Or.inr hx)
    · exact Or.inr hx
  · rintro ((hx | hx) | hx)
    · exact ⟨.startOuter, kept_startOuter e, hx⟩
    · exact ⟨.endOuter, kept_endOuter e, hx⟩
    · exact ⟨.side, kept_side he, hx⟩

omit [CompleteSpace P] [InnerProductSpace ℝ P] in
/-- The tube, ends and all, is the closure of the piece of it between the circles. -/
theorem tube_subset_closure_side : (tube : Set (P × ℝ)) ⊆ closure (Q .side) := by
  have e : Q (P := P) .side = Metric.sphere (0 : P) 1 ×ˢ Ioo (0 : ℝ) 1 := by
    ext x
    constructor
    · rintro ⟨h1, h2, h3⟩
      refine ⟨?_, h2, h3⟩
      rw [mem_sphere_zero_iff_norm]
      have h4 := Real.sqrt_sq (norm_nonneg x.1)
      rw [h1, Real.sqrt_one] at h4
      exact h4.symm
    · rintro ⟨h1, h2, h3⟩
      rw [mem_sphere_zero_iff_norm] at h1
      exact ⟨by rw [h1]; norm_num, h2, h3⟩
  rw [e, closure_prod_eq, closure_Ioo (by norm_num : (0 : ℝ) ≠ 1),
    Metric.isClosed_sphere.closure_eq]
  rintro x ⟨h1, h2⟩
  refine ⟨?_, h2⟩
  rw [mem_sphere_zero_iff_norm]
  have h4 := Real.sqrt_sq (norm_nonneg x.1)
  rw [h1, Real.sqrt_one] at h4
  exact h4.symm

/-- **The capsule's boundary, whole.** The boundary of the ball's sweep is the outer half of
the first sphere, the outer half of the last, and the tube between them. The two circles
where the tube meets the spheres are on it, as limits of the kept tube; the circle where the
spheres cross is not, for the ball holds it strictly inside midway. -/
theorem frontier_eq (hP : 1 < Module.rank ℝ P) :
    frontier (sweptI (G (P := P))) =
      {x | ‖x.1‖ ^ 2 + x.2 ^ 2 = 1 ∧ x.2 ≤ 0} ∪
        {x | ‖x.1‖ ^ 2 + (x.2 - 1) ^ 2 = 1 ∧ 1 ≤ x.2} ∪ tube := by
  have ht := frontier_trimmed hP
  have hkept : Q (P := P) .startOuter ∪ Q .endOuter ∪ Q .side ⊆ frontier (sweptI G) := by
    rw [← ht]
    exact Set.sdiff_subset
  have htube : (tube : Set (P × ℝ)) ⊆ frontier (sweptI G) := fun x hx =>
    closure_minimal (fun y hy => hkept (Or.inr hy)) isClosed_frontier
      (tube_subset_closure_side hx)
  apply Subset.antisymm
  · intro x hx
    by_cases hxC : x ∈ (C : Set (P × ℝ))
    · rcases hxC with (⟨h1, h2⟩ | ⟨h1, h2⟩) | ⟨h1, h2⟩
      · exact Or.inr ⟨h1, by rw [h2]; exact ⟨le_rfl, zero_le_one⟩⟩
      · exact Or.inr ⟨h1, by rw [h2]; exact ⟨zero_le_one, le_rfl⟩⟩
      · have hin : x ∈ interior (sweptI (G (P := P))) := by
          refine mem_interior_sweptI continuous_G (t := 1 / 2) ⟨by norm_num, by norm_num⟩ ?_
          show ‖x.1‖ ^ 2 + (x.2 - 1 / 2) ^ 2 - 1 < 0
          rw [h1, h2]
          norm_num
        exact absurd hin (show x ∈ closure (sweptI G) \ interior (sweptI G) from hx).2
    · have hx' : x ∈ Q (P := P) .startOuter ∪ Q .endOuter ∪ Q .side := by
        rw [← ht]
        exact ⟨hx, hxC⟩
      rcases hx' with (h | h) | h
      · exact Or.inl (Or.inl ⟨h.1, h.2.le⟩)
      · exact Or.inl (Or.inr ⟨h.1, h.2.le⟩)
      · exact Or.inr ⟨h.1, h.2.1.le, h.2.2.le⟩
  · rintro x ((⟨h1, h2⟩ | ⟨h1, h2⟩) | h)
    · rcases eq_or_lt_of_le h2 with hz | hz
      · have h3 : x.2 ^ 2 = 0 := by rw [hz]; norm_num
        exact htube ⟨by linarith, by rw [hz]; exact ⟨le_rfl, zero_le_one⟩⟩
      · exact hkept (Or.inl (Or.inl ⟨h1, hz⟩))
    · rcases eq_or_lt_of_le h2 with hz | hz
      · have h3 : (x.2 - 1) ^ 2 = 0 := by rw [← hz]; norm_num
        exact htube ⟨by linarith, by rw [← hz]; exact ⟨zero_le_one, le_rfl⟩⟩
      · exact hkept (Or.inl (Or.inr ⟨h1, hz⟩))
    · exact htube h

end BRep.Capsule
