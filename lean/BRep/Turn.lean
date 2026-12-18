/-
A solid with edges turned in space: the box [1, 2] × [-1, 1] × [0, 1] carried once round the
third axis. Its near face is flat and its envelope is a cylinder; its upright edges draw two
more, one of them inside the sweep; the far face's envelope is a fourth, inside too; and the
top and the bottom slide in their own planes. The candidates come from the body's faces and
the motion, not from the sweep, and two probes each decide the faces.
-/
import BRep.General

namespace BRep.Turn

open Set Topology Filter MeasureTheory

/-- Space. -/
abbrev P := ℝ × ℝ × ℝ

/-- A turn by the angle `θ` about the third axis. -/
noncomputable def rot (θ : ℝ) : P →L[ℝ] P :=
  ((Real.cos θ • ContinuousLinearMap.fst ℝ ℝ (ℝ × ℝ)) -
      Real.sin θ • (ContinuousLinearMap.fst ℝ ℝ ℝ).comp (ContinuousLinearMap.snd ℝ ℝ (ℝ × ℝ))).prod
    (((Real.sin θ • ContinuousLinearMap.fst ℝ ℝ (ℝ × ℝ)) +
      Real.cos θ • (ContinuousLinearMap.fst ℝ ℝ ℝ).comp
        (ContinuousLinearMap.snd ℝ ℝ (ℝ × ℝ))).prod
      ((ContinuousLinearMap.snd ℝ ℝ ℝ).comp (ContinuousLinearMap.snd ℝ ℝ (ℝ × ℝ))))

theorem rot_apply (θ : ℝ) (p : P) : rot θ p =
    (Real.cos θ * p.1 - Real.sin θ * p.2.1, Real.sin θ * p.1 + Real.cos θ * p.2.1, p.2.2) :=
  rfl

theorem rot_rot (a b : ℝ) (p : P) : rot a (rot b p) = rot (a + b) p := by
  simp only [rot_apply, Real.cos_add, Real.sin_add, Prod.mk.injEq, and_true]
  constructor <;> ring

theorem rot_zero (p : P) : rot 0 p = p := by simp [rot_apply]

/-- The square of the distance from the axis. -/
def far (p : P) : ℝ := p.1 ^ 2 + p.2.1 ^ 2

theorem far_rot (θ : ℝ) (p : P) : far (rot θ p) = far p := by
  simp only [far, rot_apply]
  nlinarith [Real.sin_sq_add_cos_sq θ]

theorem height_rot (θ : ℝ) (p : P) : (rot θ p).2.2 = p.2.2 := rfl

/-- The box. -/
def B : Set P := Icc (1 : ℝ) 2 ×ˢ (Icc (-1 : ℝ) 1 ×ˢ Icc (0 : ℝ) 1)

/-- Where a point of space is in the box's frame at the instant `t`. -/
noncomputable def back (t : ℝ) (p : P) : P := rot (-(2 * Real.pi * t)) p

/-- Where a point of the box is in space at the instant `t`. -/
noncomputable def forth (t : ℝ) (p : P) : P := rot (2 * Real.pi * t) p

/-- The sweep. -/
noncomputable def S : Set P := sweep B back

theorem forth_back (t : ℝ) (p : P) : forth t (back t p) = p := by
  rw [forth, back, rot_rot, add_neg_cancel, rot_zero]

theorem back_forth (t : ℝ) (p : P) : back t (forth t p) = p := by
  rw [forth, back, rot_rot, neg_add_cancel, rot_zero]

theorem continuous_back : Continuous fun p : P × ℝ => back p.2 p.1 := by
  simp only [back, rot_apply]
  fun_prop

theorem continuous_forth : Continuous fun p : P × ℝ => forth p.2 p.1 := by
  simp only [forth, rot_apply]
  fun_prop

/-- Every point has an angle about the axis. -/
theorem exists_angle (p : P) : ∃ a, 0 ≤ a ∧ a < 2 * Real.pi ∧
    p.1 = √(far p) * Real.cos a ∧ p.2.1 = √(far p) * Real.sin a := by
  have hpi := Real.pi_pos
  have hn : ‖(⟨p.1, p.2.1⟩ : ℂ)‖ = √(far p) := by
    rw [Complex.norm_def, Complex.normSq_mk, far, pow_two, pow_two]
  have h := Complex.norm_mul_exp_arg_mul_I (⟨p.1, p.2.1⟩ : ℂ)
  have h1 : p.1 = √(far p) * Real.cos (Complex.arg ⟨p.1, p.2.1⟩) := by
    have := congrArg Complex.re h
    rw [Complex.re_ofReal_mul, Complex.exp_ofReal_mul_I_re, hn] at this
    exact this.symm
  have h2 : p.2.1 = √(far p) * Real.sin (Complex.arg ⟨p.1, p.2.1⟩) := by
    have := congrArg Complex.im h
    rw [Complex.im_ofReal_mul, Complex.exp_ofReal_mul_I_im, hn] at this
    exact this.symm
  have h3 := Complex.neg_pi_lt_arg (⟨p.1, p.2.1⟩ : ℂ)
  have h4 := Complex.arg_le_pi (⟨p.1, p.2.1⟩ : ℂ)
  by_cases h0 : 0 ≤ Complex.arg ⟨p.1, p.2.1⟩
  · exact ⟨_, h0, by linarith, h1, h2⟩
  · push Not at h0
    refine ⟨Complex.arg ⟨p.1, p.2.1⟩ + 2 * Real.pi, by linarith, by linarith, ?_, ?_⟩
    · rw [Real.cos_add_two_pi]
      exact h1
    · rw [Real.sin_add_two_pi]
      exact h2

/-- Two points at one distance from the axis and one height are a turn apart. -/
theorem exists_turn {p q : P} (hf : far p = far q) (hz : p.2.2 = q.2.2) :
    ∃ t ∈ Icc (0 : ℝ) 1, back t p = q := by
  have hpi := Real.pi_pos
  obtain ⟨a, ha0, ha1, hax, hay⟩ := exists_angle p
  obtain ⟨b, hb0, hb1, hbx, hby⟩ := exists_angle q
  have key : ∀ c, Real.cos c = Real.cos (a - b) → Real.sin c = Real.sin (a - b) →
      rot (-c) p = q := by
    intro c h1 h2
    rw [rot_apply, Real.cos_neg, Real.sin_neg, h1, h2, Real.cos_sub, Real.sin_sub]
    have hca := Real.sin_sq_add_cos_sq a
    refine Prod.ext ?_ (Prod.ext ?_ hz)
    · show (Real.cos a * Real.cos b + Real.sin a * Real.sin b) * p.1 -
        -(Real.sin a * Real.cos b - Real.cos a * Real.sin b) * p.2.1 = q.1
      rw [hax, hay, hbx, hf]
      linear_combination (√(far q) * Real.cos b) * hca
    · show -(Real.sin a * Real.cos b - Real.cos a * Real.sin b) * p.1 +
        (Real.cos a * Real.cos b + Real.sin a * Real.sin b) * p.2.1 = q.2.1
      rw [hax, hay, hby, hf]
      linear_combination (√(far q) * Real.sin b) * hca
  by_cases h : 0 ≤ a - b
  · refine ⟨(a - b) / (2 * Real.pi), ⟨by positivity, ?_⟩, ?_⟩
    · rw [div_le_one (by positivity)]
      linarith
    · have e : 2 * Real.pi * ((a - b) / (2 * Real.pi)) = a - b := by field_simp
      rw [back, e]
      exact key _ rfl rfl
  · push Not at h
    have h0 : 0 ≤ a - b + 2 * Real.pi := by linarith
    refine ⟨(a - b + 2 * Real.pi) / (2 * Real.pi), ⟨by positivity, ?_⟩, ?_⟩
    · rw [div_le_one (by positivity)]
      linarith
    · have e : 2 * Real.pi * ((a - b + 2 * Real.pi) / (2 * Real.pi)) = a - b + 2 * Real.pi := by
        field_simp
      rw [back, e]
      exact key _ (Real.cos_add_two_pi _) (Real.sin_add_two_pi _)

/-- **The membership test.** The box reaches a point at some instant exactly when the point's
height is the box's and its distance from the axis is that of some point of the box. -/
theorem mem_S_iff (p : P) : p ∈ S ↔ p.2.2 ∈ Icc (0 : ℝ) 1 ∧ far p ∈ Icc (1 : ℝ) 5 := by
  constructor
  · rintro ⟨t, -, hx, hy, hz⟩
    have h1 : far (back t p) = far p := far_rot _ _
    obtain ⟨hx1, hx2⟩ := hx
    obtain ⟨hy1, hy2⟩ := hy
    refine ⟨hz, ?_, ?_⟩ <;> rw [← h1, far] <;> nlinarith
  · rintro ⟨hz, h1, h5⟩
    obtain ⟨x, y, hx, hy, hxy⟩ : ∃ x y : ℝ, x ∈ Icc (1 : ℝ) 2 ∧ y ∈ Icc (-1 : ℝ) 1 ∧
        x ^ 2 + y ^ 2 = far p := by
      by_cases h4 : far p ≤ 4
      · refine ⟨√(far p), 0, ⟨Real.one_le_sqrt.2 h1, ?_⟩, by constructor <;> norm_num, ?_⟩
        · rw [Real.sqrt_le_left (by norm_num)]
          linarith
        · rw [Real.sq_sqrt (by linarith)]
          ring
      · push Not at h4
        refine ⟨2, √(far p - 4), by constructor <;> norm_num, ⟨?_, ?_⟩, ?_⟩
        · linarith [Real.sqrt_nonneg (far p - 4)]
        · rw [Real.sqrt_le_left (by norm_num)]
          linarith
        · rw [Real.sq_sqrt (by linarith)]
          ring
    have hq : far ((x, y, p.2.2) : P) = far p := by
      rw [← hxy]
      rfl
    obtain ⟨t, ht, h⟩ := exists_turn (p := p) (q := (x, y, p.2.2)) hq.symm rfl
    have h2 : ((x, y, p.2.2) : P) ∈ B := ⟨hx, hy, hz⟩
    rw [← h] at h2
    exact ⟨t, ht, h2⟩

theorem isClosed_B : IsClosed B := isClosed_Icc.prod (isClosed_Icc.prod isClosed_Icc)

theorem regular_B : B ⊆ closure (interior B) := by
  have h1 : interior B = Ioo (1 : ℝ) 2 ×ˢ (Ioo (-1 : ℝ) 1 ×ˢ Ioo (0 : ℝ) 1) := by
    rw [B, interior_prod_eq, interior_prod_eq, interior_Icc, interior_Icc, interior_Icc]
  have h2 : closure (Ioo (1 : ℝ) 2) = Icc 1 2 := closure_Ioo (by norm_num)
  have h3 : closure (Ioo (-1 : ℝ) 1) = Icc (-1) 1 := closure_Ioo (by norm_num)
  have h4 : closure (Ioo (0 : ℝ) 1) = Icc 0 1 := closure_Ioo (by norm_num)
  rw [h1, closure_prod_eq, closure_prod_eq, h2, h3, h4]
  exact subset_rfl

theorem isOpenMap_back (t : ℝ) : IsOpenMap (back t) := by
  have hc : Continuous (forth t) := (rot (2 * Real.pi * t)).continuous
  exact IsOpenMap.of_inverse hc (fun p => back_forth t p) (fun p => forth_back t p)

theorem isClosed_S : IsClosed S := isClosed_sweep isClosed_B continuous_back

theorem regular_S : S ⊆ closure (interior S) :=
  (closure_interior_sweep isClosed_B regular_B continuous_back isOpenMap_back).superset

/-- A turn of space carries the sweep's boundary to itself. -/
theorem rot_mem_frontier (θ : ℝ) {p : P} (hp : p ∈ frontier S) : rot θ p ∈ frontier S := by
  let e : P ≃ₜ P := Homeomorph.mk ⟨rot θ, rot (-θ), fun p => by rw [rot_rot, neg_add_cancel,
    rot_zero], fun p => by rw [rot_rot, add_neg_cancel, rot_zero]⟩ (rot θ).continuous
    (rot (-θ)).continuous
  have h1 : e ⁻¹' S = S := by
    ext q
    show rot θ q ∈ S ↔ q ∈ S
    rw [mem_S_iff, mem_S_iff, far_rot, height_rot]
  have h2 : e ⁻¹' frontier S = frontier S := by rw [e.preimage_frontier, h1]
  rw [← h2] at hp
  exact hp

/-! ### The candidates, from the box's faces -/

/-- The box's six faces: two square to the first axis, two to the second, two level. -/
inductive Side
  | near | back' | left | right | bottom | top

/-- The faces' surfaces. -/
def τ : Side → ℝ × ℝ → P
  | .near, u => (1, u.1, u.2)
  | .back', u => (2, u.1, u.2)
  | .left, u => (u.1, -1, u.2)
  | .right, u => (u.1, 1, u.2)
  | .bottom, u => (u.1, u.2, 0)
  | .top, u => (u.1, u.2, 1)

/-- The faces' regions. -/
def K : Side → Set (ℝ × ℝ)
  | .near | .back' => Icc (-1 : ℝ) 1 ×ˢ Icc (0 : ℝ) 1
  | .left | .right => Icc (1 : ℝ) 2 ×ˢ Icc (0 : ℝ) 1
  | .bottom | .top => Icc (1 : ℝ) 2 ×ˢ Icc (-1 : ℝ) 1

theorem τ_subset (i : Side) : τ i '' K i ⊆ B := by
  rintro _ ⟨u, hu, rfl⟩
  cases i <;> obtain ⟨h1, h2⟩ := hu
  · exact ⟨(by constructor <;> norm_num : (1 : ℝ) ∈ Icc (1 : ℝ) 2), h1, h2⟩
  · exact ⟨(by constructor <;> norm_num : (2 : ℝ) ∈ Icc (1 : ℝ) 2), h1, h2⟩
  · exact ⟨h1, (by constructor <;> norm_num : (-1 : ℝ) ∈ Icc (-1 : ℝ) 1), h2⟩
  · exact ⟨h1, (by constructor <;> norm_num : (1 : ℝ) ∈ Icc (-1 : ℝ) 1), h2⟩
  · exact ⟨h1, h2, (by constructor <;> norm_num : (0 : ℝ) ∈ Icc (0 : ℝ) 1)⟩
  · exact ⟨h1, h2, (by constructor <;> norm_num : (1 : ℝ) ∈ Icc (0 : ℝ) 1)⟩

theorem frontier_rect {a b c d : ℝ} {u : ℝ × ℝ}
    (hu : u ∈ frontier (Icc a b ×ˢ Icc c d)) (hab : a < b) (hcd : c < d) :
    u.1 = a ∨ u.1 = b ∨ u.2 = c ∨ u.2 = d := by
  rw [frontier_prod_eq, isClosed_Icc.closure_eq, isClosed_Icc.closure_eq,
    frontier_Icc hab.le, frontier_Icc hcd.le] at hu
  rcases hu with ⟨-, h⟩ | ⟨h, -⟩
  · rcases h with h | h
    · exact Or.inr (Or.inr (Or.inl h))
    · exact Or.inr (Or.inr (Or.inr h))
  · rcases h with h | h
    · exact Or.inl h
    · exact Or.inr (Or.inl h)

theorem frontier_B : frontier B ⊆ ⋃ i, τ i '' K i := by
  rintro ⟨x, y, z⟩ hp
  have hB : ((x, y, z) : P) ∈ B := isClosed_B.closure_subset (frontier_subset_closure hp)
  obtain ⟨hx, hy, hz⟩ := hB
  have hx' : x ∈ Icc (1 : ℝ) 2 := hx
  have hy' : y ∈ Icc (-1 : ℝ) 1 := hy
  have hz' : z ∈ Icc (0 : ℝ) 1 := hz
  have hno : ¬ (x ∈ Ioo (1 : ℝ) 2 ∧ y ∈ Ioo (-1 : ℝ) 1 ∧ z ∈ Ioo (0 : ℝ) 1) := by
    intro h
    have h1 : ((x, y, z) : P) ∈ interior B := by
      rw [B, interior_prod_eq, interior_prod_eq, interior_Icc, interior_Icc, interior_Icc]
      exact h
    exact (show _ ∈ closure B \ interior B from hp).2 h1
  rcases hx'.1.eq_or_lt with h | hx1
  · exact mem_iUnion.2 ⟨.near, (y, z), ⟨hy', hz'⟩, by rw [← h]; rfl⟩
  rcases hx'.2.eq_or_lt with h | hx2
  · exact mem_iUnion.2 ⟨.back', (y, z), ⟨hy', hz'⟩, by rw [h]; rfl⟩
  rcases hy'.1.eq_or_lt with h | hy1
  · exact mem_iUnion.2 ⟨.left, (x, z), ⟨hx', hz'⟩, by rw [← h]; rfl⟩
  rcases hy'.2.eq_or_lt with h | hy2
  · exact mem_iUnion.2 ⟨.right, (x, z), ⟨hx', hz'⟩, by rw [h]; rfl⟩
  rcases hz'.1.eq_or_lt with h | hz1
  · exact mem_iUnion.2 ⟨.bottom, (x, y), ⟨hx', hy'⟩, by rw [← h]; rfl⟩
  rcases hz'.2.eq_or_lt with h | hz2
  · exact mem_iUnion.2 ⟨.top, (x, y), ⟨hx', hy'⟩, by rw [h]; rfl⟩
  · exact absurd ⟨⟨hx1, hx2⟩, ⟨hy1, hy2⟩, ⟨hz1, hz2⟩⟩ hno

/-- The velocity of a turning point, in the box's frame. -/
noncomputable def spin (p : P) : P := (2 * Real.pi) • ((-p.2.1, p.1, 0) : P)

/-- The derivative of a face carried by the turn. -/
theorem hasStrictFDerivAt_carried {f : ℝ × ℝ → P} {T : ℝ × ℝ →L[ℝ] P} {u : ℝ × ℝ}
    (hf : HasStrictFDerivAt f T u) (t : ℝ) :
    HasStrictFDerivAt (fun p : (ℝ × ℝ) × ℝ => forth p.2 (f p.1))
      (((rot (2 * Real.pi * t)).comp T).coprod
        (ContinuousLinearMap.toSpanSingleton ℝ (rot (2 * Real.pi * t) (spin (f u))))) (u, t) := by
  have hf1 : HasStrictFDerivAt (fun p : (ℝ × ℝ) × ℝ => f p.1)
      (T.comp (ContinuousLinearMap.fst ℝ (ℝ × ℝ) ℝ)) (u, t) :=
    HasStrictFDerivAt.comp (g := f) (u, t) hf hasStrictFDerivAt_fst
  have hx : HasStrictFDerivAt (fun p : (ℝ × ℝ) × ℝ => (f p.1).1) _ (u, t) := hf1.fst
  have hy : HasStrictFDerivAt (fun p : (ℝ × ℝ) × ℝ => (f p.1).2.1) _ (u, t) := hf1.snd.fst
  have hz : HasStrictFDerivAt (fun p : (ℝ × ℝ) × ℝ => (f p.1).2.2) _ (u, t) := hf1.snd.snd
  have hθ : HasStrictFDerivAt (fun p : (ℝ × ℝ) × ℝ => 2 * Real.pi * p.2)
      ((2 * Real.pi) • ContinuousLinearMap.snd ℝ (ℝ × ℝ) ℝ) (u, t) :=
    hasStrictFDerivAt_snd.const_mul _
  have hc := hθ.cos
  have hs := hθ.sin
  have h := ((hc.mul hx).sub (hs.mul hy)).prodMk (((hs.mul hx).add (hc.mul hy)).prodMk hz)
  refine HasStrictFDerivAt.congr_fderiv h ?_
  ext <;> simp [rot_apply, spin] <;> ring

/-- Where the velocity does not lie along the face, the face leaves no envelope. -/
theorem notMem_critical {f : ℝ × ℝ → P} {T : ℝ × ℝ →L[ℝ] P} {u : ℝ × ℝ}
    (hf : HasStrictFDerivAt f T u) (hT : Function.Injective T) (t : ℝ)
    (hv : ∀ w, T w ≠ spin (f u)) (N : Set ((ℝ × ℝ) × ℝ)) :
    (u, t) ∉ criticalSet (fun p : (ℝ × ℝ) × ℝ => forth p.2 (f p.1)) N := by
  have hinj : Function.Injective (rot (2 * Real.pi * t)) := fun a b hab => by
    have h := congrArg (rot (-(2 * Real.pi * t))) hab
    rwa [rot_rot, rot_rot, neg_add_cancel, rot_zero, rot_zero] at h
  refine notMem_criticalSet_of_transversal (hasStrictFDerivAt_carried hf t)
    (hinj.comp hT) (fun w hw => hv w (hinj hw)) ?_
  simp [Module.finrank_prod]

/-- The candidates, as the points at a given distance and height: the cylinders of square
radius 1, 2, 4 and 5, and the rings at the box's two heights. -/
def M : Set P :=
  {p | (p.2.2 ∈ Icc (0 : ℝ) 1 ∧ (far p = 1 ∨ far p = 2 ∨ far p = 4 ∨ far p = 5)) ∨
    ((p.2.2 = 0 ∨ p.2.2 = 1) ∧ far p ∈ Icc (1 : ℝ) 5)}

theorem two_pi_ne : (2 * Real.pi) ≠ 0 := by positivity

/-- An upright face square to the first axis meets the turn along its middle line. -/
theorem middle_of_critical {c t : ℝ} {u : ℝ × ℝ} {N : Set ((ℝ × ℝ) × ℝ)}
    (h : (u, t) ∈ criticalSet (fun p : (ℝ × ℝ) × ℝ => forth p.2 (c, p.1.1, p.1.2)) N) :
    u.1 = 0 := by
  by_contra hne
  have hf : HasStrictFDerivAt (fun u : ℝ × ℝ => ((c, u.1, u.2) : P))
      ((0 : ℝ × ℝ →L[ℝ] ℝ).prod (ContinuousLinearMap.id ℝ (ℝ × ℝ))) u :=
    (hasStrictFDerivAt_const c u).prodMk (hasStrictFDerivAt_id u)
  refine notMem_critical hf (fun a b hab => (Prod.ext_iff.1 hab).2) t (fun w hw => ?_) N h
  have h1 : (0 : ℝ) = 2 * Real.pi * -u.1 := congrArg Prod.fst hw
  have h2 := mul_eq_zero.1 h1.symm
  rcases h2 with h2 | h2
  · exact two_pi_ne h2
  · exact hne (neg_eq_zero.1 h2)

/-- An upright face square to the second axis has no envelope off the plane of the axis. -/
theorem axis_of_critical {c t : ℝ} {u : ℝ × ℝ} {N : Set ((ℝ × ℝ) × ℝ)}
    (h : (u, t) ∈ criticalSet (fun p : (ℝ × ℝ) × ℝ => forth p.2 (p.1.1, c, p.1.2)) N) :
    u.1 = 0 := by
  by_contra hne
  have hf : HasStrictFDerivAt (fun u : ℝ × ℝ => ((u.1, c, u.2) : P))
      ((ContinuousLinearMap.fst ℝ ℝ ℝ).prod
        ((0 : ℝ × ℝ →L[ℝ] ℝ).prod (ContinuousLinearMap.snd ℝ ℝ ℝ))) u :=
    hasStrictFDerivAt_fst.prodMk ((hasStrictFDerivAt_const c u).prodMk hasStrictFDerivAt_snd)
  refine notMem_critical hf (fun a b hab => ?_) t (fun w hw => ?_) N h
  · have h1 : a.1 = b.1 := congrArg (fun q : P => q.1) hab
    have h2 : a.2 = b.2 := congrArg (fun q : P => q.2.2) hab
    exact Prod.ext h1 h2
  · have h1 : (0 : ℝ) = 2 * Real.pi * u.1 := congrArg (fun q : P => q.2.1) hw
    rcases mul_eq_zero.1 h1.symm with h2 | h2
    · exact two_pi_ne h2
    · exact hne h2

/-- **The candidates.** The turn closes on itself, so every boundary point can be turned to
one that the box meets half way through. There it is on the track of an edge or on the
envelope of a face, and both are in `M`. -/
theorem frontier_subset_M : frontier S ⊆ M := by
  intro p hp
  obtain ⟨t, ht, hfr⟩ := frontier_sweep_subset isClosed_B continuous_back hp
  obtain ⟨i, u, hu, hσ⟩ := mem_iUnion.1 (frontier_B hfr)
  have hhalf : forth (1 / 2) (τ i u) ∈ frontier S := by
    rw [hσ, forth, back, rot_rot]
    exact rot_mem_frontier _ hp
  have hfar : far p = far (τ i u) := by rw [hσ, back, far_rot]
  have hz : p.2.2 = (τ i u).2.2 := by rw [hσ]; rfl
  have hor := border_or_critical_of_mem_frontier (U := ℝ × ℝ) back_forth τ_subset hu
    (by constructor <;> norm_num) hhalf
  show (p.2.2 ∈ Icc (0 : ℝ) 1 ∧ _) ∨ _
  rw [hfar, hz]
  cases i
  · obtain ⟨hy, hh⟩ : u ∈ Icc (-1 : ℝ) 1 ×ˢ Icc (0 : ℝ) 1 := hu
    have key : u.1 = -1 ∨ u.1 = 1 ∨ u.2 = 0 ∨ u.2 = 1 ∨ u.1 = 0 := by
      rcases hor with h | h
      · rcases frontier_rect h (by norm_num) (by norm_num) with h | h | h | h <;> simp [h]
      · simp [middle_of_critical h]
    obtain ⟨h1, h2⟩ := hy
    show (u.2 ∈ Icc (0 : ℝ) 1 ∧ (1 ^ 2 + u.1 ^ 2 = (1 : ℝ) ∨ 1 ^ 2 + u.1 ^ 2 = (2 : ℝ) ∨
      1 ^ 2 + u.1 ^ 2 = (4 : ℝ) ∨ 1 ^ 2 + u.1 ^ 2 = (5 : ℝ))) ∨
        ((u.2 = 0 ∨ u.2 = 1) ∧ 1 ^ 2 + u.1 ^ 2 ∈ Icc (1 : ℝ) 5)
    rcases key with h | h | h | h | h
    · exact Or.inl ⟨hh, Or.inr (Or.inl (by rw [h]; norm_num))⟩
    · exact Or.inl ⟨hh, Or.inr (Or.inl (by rw [h]; norm_num))⟩
    · exact Or.inr ⟨Or.inl h, by constructor <;> nlinarith⟩
    · exact Or.inr ⟨Or.inr h, by constructor <;> nlinarith⟩
    · exact Or.inl ⟨hh, Or.inl (by rw [h]; norm_num)⟩
  · obtain ⟨hy, hh⟩ : u ∈ Icc (-1 : ℝ) 1 ×ˢ Icc (0 : ℝ) 1 := hu
    have key : u.1 = -1 ∨ u.1 = 1 ∨ u.2 = 0 ∨ u.2 = 1 ∨ u.1 = 0 := by
      rcases hor with h | h
      · rcases frontier_rect h (by norm_num) (by norm_num) with h | h | h | h <;> simp [h]
      · simp [middle_of_critical h]
    obtain ⟨h1, h2⟩ := hy
    show (u.2 ∈ Icc (0 : ℝ) 1 ∧ (2 ^ 2 + u.1 ^ 2 = (1 : ℝ) ∨ 2 ^ 2 + u.1 ^ 2 = (2 : ℝ) ∨
      2 ^ 2 + u.1 ^ 2 = (4 : ℝ) ∨ 2 ^ 2 + u.1 ^ 2 = (5 : ℝ))) ∨
        ((u.2 = 0 ∨ u.2 = 1) ∧ 2 ^ 2 + u.1 ^ 2 ∈ Icc (1 : ℝ) 5)
    rcases key with h | h | h | h | h
    · exact Or.inl ⟨hh, Or.inr (Or.inr (Or.inr (by rw [h]; norm_num)))⟩
    · exact Or.inl ⟨hh, Or.inr (Or.inr (Or.inr (by rw [h]; norm_num)))⟩
    · exact Or.inr ⟨Or.inl h, by constructor <;> nlinarith⟩
    · exact Or.inr ⟨Or.inr h, by constructor <;> nlinarith⟩
    · exact Or.inl ⟨hh, Or.inr (Or.inr (Or.inl (by rw [h]; norm_num)))⟩
  · obtain ⟨hx, hh⟩ : u ∈ Icc (1 : ℝ) 2 ×ˢ Icc (0 : ℝ) 1 := hu
    obtain ⟨h1, h2⟩ := hx
    have key : u.1 = 1 ∨ u.1 = 2 ∨ u.2 = 0 ∨ u.2 = 1 := by
      rcases hor with h | h
      · exact frontier_rect h (by norm_num) (by norm_num)
      · have h0 := axis_of_critical h
        linarith
    show (u.2 ∈ Icc (0 : ℝ) 1 ∧ (u.1 ^ 2 + (-1) ^ 2 = (1 : ℝ) ∨ u.1 ^ 2 + (-1) ^ 2 = (2 : ℝ) ∨
      u.1 ^ 2 + (-1) ^ 2 = (4 : ℝ) ∨ u.1 ^ 2 + (-1) ^ 2 = (5 : ℝ))) ∨
        ((u.2 = 0 ∨ u.2 = 1) ∧ u.1 ^ 2 + (-1) ^ 2 ∈ Icc (1 : ℝ) 5)
    rcases key with h | h | h | h
    · exact Or.inl ⟨hh, Or.inr (Or.inl (by rw [h]; norm_num))⟩
    · exact Or.inl ⟨hh, Or.inr (Or.inr (Or.inr (by rw [h]; norm_num)))⟩
    · exact Or.inr ⟨Or.inl h, by constructor <;> nlinarith⟩
    · exact Or.inr ⟨Or.inr h, by constructor <;> nlinarith⟩
  · obtain ⟨hx, hh⟩ : u ∈ Icc (1 : ℝ) 2 ×ˢ Icc (0 : ℝ) 1 := hu
    obtain ⟨h1, h2⟩ := hx
    have key : u.1 = 1 ∨ u.1 = 2 ∨ u.2 = 0 ∨ u.2 = 1 := by
      rcases hor with h | h
      · exact frontier_rect h (by norm_num) (by norm_num)
      · have h0 := axis_of_critical h
        linarith
    show (u.2 ∈ Icc (0 : ℝ) 1 ∧ (u.1 ^ 2 + 1 ^ 2 = (1 : ℝ) ∨ u.1 ^ 2 + 1 ^ 2 = (2 : ℝ) ∨
      u.1 ^ 2 + 1 ^ 2 = (4 : ℝ) ∨ u.1 ^ 2 + 1 ^ 2 = (5 : ℝ))) ∨
        ((u.2 = 0 ∨ u.2 = 1) ∧ u.1 ^ 2 + 1 ^ 2 ∈ Icc (1 : ℝ) 5)
    rcases key with h | h | h | h
    · exact Or.inl ⟨hh, Or.inr (Or.inl (by rw [h]; norm_num))⟩
    · exact Or.inl ⟨hh, Or.inr (Or.inr (Or.inr (by rw [h]; norm_num)))⟩
    · exact Or.inr ⟨Or.inl h, by constructor <;> nlinarith⟩
    · exact Or.inr ⟨Or.inr h, by constructor <;> nlinarith⟩
  · obtain ⟨⟨h1, h2⟩, h3, h4⟩ : u ∈ Icc (1 : ℝ) 2 ×ˢ Icc (-1 : ℝ) 1 := hu
    refine Or.inr ⟨Or.inl rfl, ?_⟩
    show u.1 ^ 2 + u.2 ^ 2 ∈ Icc (1 : ℝ) 5
    constructor <;> nlinarith
  · obtain ⟨⟨h1, h2⟩, h3, h4⟩ : u ∈ Icc (1 : ℝ) 2 ×ˢ Icc (-1 : ℝ) 1 := hu
    refine Or.inr ⟨Or.inr rfl, ?_⟩
    show u.1 ^ 2 + u.2 ^ 2 ∈ Icc (1 : ℝ) 5
    constructor <;> nlinarith

/-! ### The candidates as patches -/

/-- The patches: four upright cylinders, and three rings at each of two heights. -/
abbrev Patch := Fin 4 ⊕ (Fin 3 × Fin 2)

/-- The squares of the four radii. -/
def sq : Fin 4 → ℝ := ![1, 2, 4, 5]

/-- The four radii: the near face's envelope, the near edges' track, the far face's envelope,
the far edges' track. -/
noncomputable def rad (i : Fin 4) : ℝ := √(sq i)

theorem sq_ge (i : Fin 4) : 1 ≤ sq i := by fin_cases i <;> norm_num [sq]

theorem sq_le (i : Fin 4) : sq i ≤ 5 := by fin_cases i <;> norm_num [sq]

theorem rad_sq (i : Fin 4) : rad i ^ 2 = sq i := Real.sq_sqrt (by linarith [sq_ge i])

theorem rad_ge (i : Fin 4) : 1 ≤ rad i := Real.one_le_sqrt.2 (sq_ge i)

theorem rad_le (i : Fin 4) : rad i ≤ 9 / 4 := by
  nlinarith [rad_sq i, sq_le i, rad_ge i]

theorem sq_step (j : Fin 3) : sq j.castSucc < sq j.succ := by
  fin_cases j <;> norm_num [sq, Fin.succ, Fin.castSucc]

theorem rad_step (j : Fin 3) : rad j.castSucc < rad j.succ :=
  Real.sqrt_lt_sqrt (by linarith [sq_ge j.castSucc]) (sq_step j)

/-- The heights of the rings. -/
def height : Fin 2 → ℝ := ![0, 1]

/-- A patch's distance from the axis at its second parameter `w` is `slope * w + base`. -/
def slope : Patch → ℝ
  | .inl _ => 0
  | .inr _ => 1

noncomputable def base : Patch → ℝ
  | .inl i => rad i
  | .inr _ => 0

/-- A patch's height at its second parameter `w` is `rise * w + foot`. -/
def rise : Patch → ℝ
  | .inl _ => 1
  | .inr _ => 0

def foot : Patch → ℝ
  | .inl _ => 0
  | .inr p => height p.2

noncomputable def lo : Patch → ℝ
  | .inl _ => 0
  | .inr p => rad p.1.castSucc

noncomputable def hi : Patch → ℝ
  | .inl _ => 1
  | .inr p => rad p.1.succ

theorem lo_lt_hi (i : Patch) : lo i < hi i := by
  cases i
  · exact zero_lt_one
  · exact rad_step _

/-- The patches' surfaces, by the angle and the second parameter. -/
noncomputable def σ (i : Patch) (u : ℝ × ℝ) : P :=
  ((slope i * u.2 + base i) * Real.cos u.1, (slope i * u.2 + base i) * Real.sin u.1,
    rise i * u.2 + foot i)

/-- The patches' regions. -/
noncomputable def D (i : Patch) : Set (ℝ × ℝ) := Icc 0 (2 * Real.pi) ×ˢ Icc (lo i) (hi i)

/-- The regions less their borders. -/
noncomputable def Q (i : Patch) (_ : Unit) : Set (ℝ × ℝ) :=
  Ioo 0 (2 * Real.pi) ×ˢ Ioo (lo i) (hi i)

/-- The cuts: the half plane where the angle starts, and the circles where the cylinders meet
the levels of the box's two heights. -/
def C : Set P :=
  {p | (p.2.1 = 0 ∧ 0 ≤ p.1) ∨
    ((p.2.2 = 0 ∨ p.2.2 = 1) ∧ (far p = 1 ∨ far p = 2 ∨ far p = 4 ∨ far p = 5))}

theorem far_σ (i : Patch) (u : ℝ × ℝ) : far (σ i u) = (slope i * u.2 + base i) ^ 2 := by
  simp only [far, σ]
  nlinarith [Real.sin_sq_add_cos_sq u.1]

theorem dist_pos (i : Patch) {w : ℝ} (hw : lo i ≤ w) : 0 < slope i * w + base i := by
  cases i with
  | inl i => simp only [slope, base]; linarith [rad_ge i]
  | inr p => simp only [slope, base, lo] at *; linarith [rad_ge p.1.castSucc]

theorem sq_mem (i : Fin 4) : sq i = 1 ∨ sq i = 2 ∨ sq i = 4 ∨ sq i = 5 := by
  fin_cases i <;> simp [sq]

theorem height_mem (h : Fin 2) : height h = 0 ∨ height h = 1 := by
  fin_cases h <;> simp [height]

/-- The distance from the axis at either end of a ring, and between. -/
theorem ring_far {j : Fin 3} {r : ℝ} (h : r ∈ Icc (rad j.castSucc) (rad j.succ)) :
    sq j.castSucc ≤ r ^ 2 ∧ r ^ 2 ≤ sq j.succ := by
  rw [← rad_sq, ← rad_sq]
  have h0 := rad_ge j.castSucc
  exact ⟨by nlinarith [h.1], by nlinarith [h.1, h.2]⟩

theorem ring_far_strict {j : Fin 3} {r : ℝ} (h : r ∈ Ioo (rad j.castSucc) (rad j.succ)) :
    sq j.castSucc < r ^ 2 ∧ r ^ 2 < sq j.succ := by
  rw [← rad_sq, ← rad_sq]
  have h0 := rad_ge j.castSucc
  exact ⟨by nlinarith [h.1], by nlinarith [h.1, h.2]⟩

theorem between {j : Fin 3} {x : ℝ} (h1 : sq j.castSucc < x) (h2 : x < sq j.succ) :
    ¬ (x = 1 ∨ x = 2 ∨ x = 4 ∨ x = 5) := by
  fin_cases j <;> simp [sq, Fin.succ, Fin.castSucc] at h1 h2 <;>
    rintro (h | h | h | h) <;> linarith

theorem mem_C_of_far {p : P} (hz : p.2.2 = 0 ∨ p.2.2 = 1) {i : Fin 4} (h : far p = sq i) :
    p ∈ C := by
  refine Or.inr ⟨hz, ?_⟩
  rw [h]
  exact sq_mem i

/-- A patch's parameters that go off the cuts are exactly those off its border. -/
theorem mem_Q_of_notMem_C {i : Patch} {u : ℝ × ℝ} (hu : u ∈ D i) (hC : σ i u ∉ C) :
    u ∈ Q i () := by
  obtain ⟨⟨h1, h2⟩, h3, h4⟩ := hu
  have hR := dist_pos i h3
  have hturn : ∀ c : ℝ, Real.cos c = 1 → Real.sin c = 0 → u.1 ≠ c := by
    intro c hc hs he
    refine hC (Or.inl ⟨?_, ?_⟩)
    · show (slope i * u.2 + base i) * Real.sin u.1 = 0
      rw [he, hs, mul_zero]
    · show 0 ≤ (slope i * u.2 + base i) * Real.cos u.1
      rw [he, hc, mul_one]
      exact hR.le
  refine ⟨⟨lt_of_le_of_ne h1 (Ne.symm (hturn 0 Real.cos_zero Real.sin_zero)),
    lt_of_le_of_ne h2 (hturn _ Real.cos_two_pi Real.sin_two_pi)⟩,
    lt_of_le_of_ne h3 fun he => ?_, lt_of_le_of_ne h4 fun he => ?_⟩
  · cases i with
    | inl i =>
      refine hC (mem_C_of_far (i := i) (Or.inl ?_) ?_)
      · show (1 : ℝ) * u.2 + 0 = 0
        rw [← he]; simp [lo]
      · rw [far_σ, ← rad_sq]; simp [slope, base]
    | inr p =>
      refine hC (mem_C_of_far (i := p.1.castSucc) ?_ ?_)
      · show (0 : ℝ) * u.2 + height p.2 = 0 ∨ (0 : ℝ) * u.2 + height p.2 = 1
        simpa using height_mem p.2
      · rw [far_σ, ← rad_sq, ← he]; simp [slope, base, lo]
  · cases i with
    | inl i =>
      refine hC (mem_C_of_far (i := i) (Or.inr ?_) ?_)
      · show (1 : ℝ) * u.2 + 0 = 1
        rw [he]; simp [hi]
      · rw [far_σ, ← rad_sq]; simp [slope, base]
    | inr p =>
      refine hC (mem_C_of_far (i := p.1.succ) ?_ ?_)
      · show (0 : ℝ) * u.2 + height p.2 = 0 ∨ (0 : ℝ) * u.2 + height p.2 = 1
        simpa using height_mem p.2
      · rw [far_σ, ← rad_sq, he]; simp [slope, base, hi]

theorem notMem_C_of_mem_Q {i : Patch} {u : ℝ × ℝ} (hu : u ∈ Q i ()) : σ i u ∉ C := by
  obtain ⟨⟨h1, h2⟩, h3, h4⟩ := hu
  have hR := dist_pos i h3.le
  rintro (⟨hy, hx⟩ | ⟨hz, hf⟩)
  · have hs : Real.sin u.1 = 0 := (mul_eq_zero.1 hy).resolve_left hR.ne'
    have h5 : Real.sin (u.1 - Real.pi) = 0 := by rw [Real.sin_sub_pi, hs, neg_zero]
    have h6 := (Real.sin_eq_zero_iff_of_lt_of_lt (by linarith) (by linarith)).1 h5
    have h7 : u.1 = Real.pi := by linarith
    have hx' : 0 ≤ (slope i * u.2 + base i) * Real.cos u.1 := hx
    rw [h7, Real.cos_pi] at hx'
    linarith
  · rw [far_σ] at hf
    cases i with
    | inl i =>
      have hz' : (1 : ℝ) * u.2 + 0 = 0 ∨ (1 : ℝ) * u.2 + 0 = 1 := hz
      have h3' : (0 : ℝ) < u.2 := h3
      have h4' : u.2 < 1 := h4
      rcases hz' with h | h <;> linarith
    | inr p =>
      have hb := ring_far_strict (j := p.1) ⟨h3, h4⟩
      simp only [slope, base, one_mul, add_zero] at hf
      exact between hb.1 hb.2 hf

theorem interior_D (i : Patch) : interior (D i) = Q i () := by
  rw [D, interior_prod_eq, interior_Icc, interior_Icc, Q]

/-- The derivative of a patch. -/
noncomputable def A (i : Patch) (u : ℝ × ℝ) : ℝ × ℝ →L[ℝ] P :=
  ((slope i * Real.cos u.1) • ContinuousLinearMap.snd ℝ ℝ ℝ -
      ((slope i * u.2 + base i) * Real.sin u.1) • ContinuousLinearMap.fst ℝ ℝ ℝ).prod
    (((slope i * Real.sin u.1) • ContinuousLinearMap.snd ℝ ℝ ℝ +
      ((slope i * u.2 + base i) * Real.cos u.1) • ContinuousLinearMap.fst ℝ ℝ ℝ).prod
      (rise i • ContinuousLinearMap.snd ℝ ℝ ℝ))

theorem A_apply (i : Patch) (u w : ℝ × ℝ) : A i u w =
    (slope i * Real.cos u.1 * w.2 - (slope i * u.2 + base i) * Real.sin u.1 * w.1,
      slope i * Real.sin u.1 * w.2 + (slope i * u.2 + base i) * Real.cos u.1 * w.1,
      rise i * w.2) :=
  rfl

theorem hasStrictFDerivAt_σ (i : Patch) (u : ℝ × ℝ) : HasStrictFDerivAt (σ i) (A i u) u := by
  have hθ : HasStrictFDerivAt (fun p : ℝ × ℝ => p.1) (ContinuousLinearMap.fst ℝ ℝ ℝ) u :=
    hasStrictFDerivAt_fst
  have hw : HasStrictFDerivAt (fun p : ℝ × ℝ => p.2) (ContinuousLinearMap.snd ℝ ℝ ℝ) u :=
    hasStrictFDerivAt_snd
  have hR := (hw.const_mul (slope i)).add_const (base i)
  have h := (hR.mul hθ.cos).prodMk ((hR.mul hθ.sin).prodMk
    ((hw.const_mul (rise i)).add_const (foot i)))
  refine HasStrictFDerivAt.congr_fderiv h ?_
  ext <;> simp [A_apply] <;> ring

theorem A_injective {i : Patch} {u : ℝ × ℝ} (hu : lo i ≤ u.2) : Function.Injective (A i u) := by
  have hR := dist_pos i hu
  rw [injective_iff_map_eq_zero]
  rintro ⟨a, b⟩ h
  rw [A_apply] at h
  have h1 : slope i * Real.cos u.1 * b - (slope i * u.2 + base i) * Real.sin u.1 * a = 0 :=
    congrArg (fun q : P => q.1) h
  have h2 : slope i * Real.sin u.1 * b + (slope i * u.2 + base i) * Real.cos u.1 * a = 0 :=
    congrArg (fun q : P => q.2.1) h
  have h3 : rise i * b = 0 := congrArg (fun q : P => q.2.2) h
  have hcs := Real.sin_sq_add_cos_sq u.1
  have ha : (slope i * u.2 + base i) * a = 0 := by
    linear_combination (-(slope i * u.2 + base i) * a) * hcs - Real.sin u.1 * h1 +
      Real.cos u.1 * h2
  have hb : slope i * b = 0 := by
    linear_combination (-slope i * b) * hcs + Real.cos u.1 * h1 + Real.sin u.1 * h2
  have ha0 : a = 0 := (mul_eq_zero.1 ha).resolve_left hR.ne'
  have hb0 : b = 0 := by
    cases i
    · simpa [rise] using h3
    · simpa [slope] using hb
  rw [ha0, hb0]
  rfl

/-- **The candidates are an arrangement.** -/
theorem arrangement : Arrangement σ D A C where
  compact _ := isCompact_Icc.prod isCompact_Icc
  continuousOn i := fun u _ => (hasStrictFDerivAt_σ i u).continuousAt.continuousWithinAt
  border i := by
    rintro _ ⟨u, ⟨hu, hint⟩, rfl⟩
    by_contra hC
    rw [interior_D] at hint
    exact hint (mem_Q_of_notMem_C hu hC)
  cross i k hik := by
    rintro x ⟨⟨u, hu, rfl⟩, ⟨w, hw, he⟩⟩
    by_contra hC
    have hu1 := mem_Q_of_notMem_C hu hC
    have hw1 := mem_Q_of_notMem_C hw (by rw [he]; exact hC)
    have hf := congrArg far he
    rw [far_σ, far_σ] at hf
    have hz : rise k * w.2 + foot k = rise i * u.2 + foot i := congrArg (fun q : P => q.2.2) he
    cases i with
    | inl i =>
      cases k with
      | inl k =>
        simp only [slope, base, zero_mul, zero_add, rad_sq] at hf
        apply hik
        congr 1
        revert hf
        fin_cases i <;> fin_cases k <;> simp [sq]
      | inr p =>
        have h1 : (0 : ℝ) < u.2 := hu1.2.1
        have h2 : u.2 < 1 := hu1.2.2
        simp only [rise, foot, zero_mul, zero_add, one_mul, add_zero] at hz
        rcases height_mem p.2 with h | h <;> rw [h] at hz <;> linarith
    | inr p =>
      cases k with
      | inl k =>
        have h1 : (0 : ℝ) < w.2 := hw1.2.1
        have h2 : w.2 < 1 := hw1.2.2
        simp only [rise, foot, zero_mul, zero_add, one_mul, add_zero] at hz
        rcases height_mem p.2 with h | h <;> rw [h] at hz <;> linarith
      | inr q =>
        have h1 := ring_far_strict (j := p.1) hu1.2
        have h2 := ring_far_strict (j := q.1) hw1.2
        simp only [slope, base, one_mul, add_zero] at hf
        simp only [rise, foot, zero_mul, zero_add] at hz
        rw [hf] at h2
        obtain ⟨a, b⟩ := p
        obtain ⟨c, d⟩ := q
        apply hik
        have hbd : b = d := by
          revert hz
          fin_cases b <;> fin_cases d <;> simp [height]
        have hac : a = c := by
          revert h1 h2
          fin_cases a <;> fin_cases c <;> simp [sq, Fin.succ, Fin.castSucc] <;>
            intros <;> linarith
        rw [hbd, hac]
  twice i u hu w hw hne he := by
    by_contra hC
    have hu1 := mem_Q_of_notMem_C hu hC
    have hw1 := mem_Q_of_notMem_C hw (by rw [← he]; exact hC)
    apply hne
    have hRu := dist_pos i hu.2.1
    have hRw := dist_pos i hw.2.1
    have hf := congrArg far he
    rw [far_σ, far_σ] at hf
    have hR : slope i * u.2 + base i = slope i * w.2 + base i := by nlinarith
    have hz : rise i * u.2 + foot i = rise i * w.2 + foot i := congrArg (fun q : P => q.2.2) he
    have h2 : u.2 = w.2 := by
      cases i
      · simpa [rise, foot] using hz
      · simpa [slope, base] using hR
    have hx : (slope i * u.2 + base i) * Real.cos u.1 = (slope i * w.2 + base i) * Real.cos w.1 :=
      congrArg (fun q : P => q.1) he
    have hy : (slope i * u.2 + base i) * Real.sin u.1 = (slope i * w.2 + base i) * Real.sin w.1 :=
      congrArg (fun q : P => q.2.1) he
    rw [← hR] at hx hy
    have hc := mul_left_cancel₀ hRu.ne' hx
    have hs := mul_left_cancel₀ hRu.ne' hy
    have h1 : Real.cos (u.1 - w.1) = 1 := by
      rw [Real.cos_sub, hc, hs]
      nlinarith [Real.sin_sq_add_cos_sq w.1]
    obtain ⟨⟨a1, a2⟩, -⟩ := hu1
    obtain ⟨⟨b1, b2⟩, -⟩ := hw1
    have h3 := (Real.cos_eq_one_iff_of_lt_of_lt (by linarith) (by linarith)).1 h1
    exact Prod.ext (by linarith) h2
  regular i u hu _ := ⟨hasStrictFDerivAt_σ i u, A_injective hu.2.1⟩

theorem D_subset_M (i : Patch) : σ i '' D i ⊆ M := by
  rintro _ ⟨u, ⟨-, hw⟩, rfl⟩
  cases i with
  | inl i =>
    refine Or.inl ⟨?_, ?_⟩
    · show (1 : ℝ) * u.2 + 0 ∈ Icc (0 : ℝ) 1
      rw [one_mul, add_zero]
      exact hw
    · rw [far_σ]
      simp only [slope, base, zero_mul, zero_add, rad_sq]
      exact sq_mem i
  | inr p =>
    refine Or.inr ⟨?_, ?_⟩
    · show (0 : ℝ) * u.2 + height p.2 = 0 ∨ (0 : ℝ) * u.2 + height p.2 = 1
      simpa using height_mem p.2
    · rw [far_σ]
      simp only [slope, base, one_mul, add_zero]
      have h := ring_far (j := p.1) hw
      exact ⟨(sq_ge _).trans h.1, h.2.trans (sq_le _)⟩

theorem M_subset : M ⊆ ⋃ i, σ i '' D i := by
  intro p hp
  obtain ⟨a, ha0, ha1, hx, hy⟩ := exists_angle p
  have hcyl : ∀ i : Fin 4, far p = sq i → p.2.2 ∈ Icc (0 : ℝ) 1 → p ∈ ⋃ i, σ i '' D i := by
    intro i hi hz
    refine mem_iUnion.2 ⟨.inl i, (a, p.2.2), ⟨⟨ha0, ha1.le⟩, hz⟩, ?_⟩
    refine Prod.ext ?_ (Prod.ext ?_ ?_)
    · show (0 * p.2.2 + rad i) * Real.cos a = p.1
      rw [hx, hi, zero_mul, zero_add, rad]
    · show (0 * p.2.2 + rad i) * Real.sin a = p.2.1
      rw [hy, hi, zero_mul, zero_add, rad]
    · show 1 * p.2.2 + 0 = p.2.2
      ring
  have hring : ∀ (j : Fin 3) (h : Fin 2), p.2.2 = height h → sq j.castSucc ≤ far p →
      far p ≤ sq j.succ → p ∈ ⋃ i, σ i '' D i := by
    intro j h hz h1 h2
    refine mem_iUnion.2 ⟨.inr (j, h), (a, √(far p)), ⟨⟨ha0, ha1.le⟩,
      Real.sqrt_le_sqrt h1, Real.sqrt_le_sqrt h2⟩, ?_⟩
    refine Prod.ext ?_ (Prod.ext ?_ ?_)
    · show (1 * √(far p) + 0) * Real.cos a = p.1
      rw [one_mul, add_zero, ← hx]
    · show (1 * √(far p) + 0) * Real.sin a = p.2.1
      rw [one_mul, add_zero, ← hy]
    · show 0 * √(far p) + height h = p.2.2
      rw [hz]
      ring
  rcases hp with ⟨hz, h | h | h | h⟩ | ⟨hz, h1, h5⟩
  · exact hcyl 0 h hz
  · exact hcyl 1 h hz
  · exact hcyl 2 h hz
  · exact hcyl 3 h hz
  · obtain ⟨h, hh⟩ : ∃ h, p.2.2 = height h := by
      rcases hz with hz | hz
      · exact ⟨0, hz⟩
      · exact ⟨1, hz⟩
    by_cases h2 : far p ≤ 2
    · exact hring 0 h hh h1 h2
    by_cases h4 : far p ≤ 4
    · exact hring 1 h hh (not_le.1 h2).le h4
    · exact hring 2 h hh (not_le.1 h4).le h5

/-! ### The probes -/

/-- A point of each region: half way round and half way across. -/
noncomputable def mid (p : Patch × Unit) : ℝ × ℝ := (Real.pi, (lo p.1 + hi p.1) / 2)

/-- The probes' direction: away from the axis for a cylinder, up for a ring. -/
def probe : Patch × Unit → P
  | (.inl _, _) => (-1, 0, 0)
  | (.inr _, _) => (0, 0, 1)

theorem mid_mem (p : Patch × Unit) : mid p ∈ Q p.1 p.2 := by
  have h := lo_lt_hi p.1
  have hpi := Real.pi_pos
  exact ⟨⟨hpi, by show Real.pi < 2 * Real.pi; linarith⟩,
    by show lo p.1 < (lo p.1 + hi p.1) / 2; linarith,
    by show (lo p.1 + hi p.1) / 2 < hi p.1; linarith⟩

theorem probe_off (p : Patch × Unit) (w : ℝ × ℝ) : A p.1 (mid p) w ≠ probe p := by
  obtain ⟨i | q, -⟩ := p
  · intro h
    have h1 := congrArg (fun q : P => q.1) h
    simp [A_apply, mid, probe, slope] at h1
  · intro h
    have h1 := congrArg (fun q : P => q.2.2) h
    simp [A_apply, probe, rise] at h1

theorem cyl_probe (i : Fin 4) (s : ℝ) :
    σ (.inl i) (mid (.inl i, ())) + s • probe (.inl i, ()) = (-(rad i + s), 0, 1 / 2) := by
  refine Prod.ext ?_ (Prod.ext ?_ ?_)
  · simp [σ, mid, probe, slope, base]; ring
  · simp [σ, mid, probe]
  · simp [σ, mid, probe, rise, foot, lo, hi]

theorem ring_probe (p : Fin 3 × Fin 2) (s : ℝ) :
    σ (.inr p) (mid (.inr p, ())) + s • probe (.inr p, ()) =
      (-((rad p.1.castSucc + rad p.1.succ) / 2), 0, height p.2 + s) := by
  refine Prod.ext ?_ (Prod.ext ?_ ?_)
  · simp [σ, mid, probe, slope, base, lo, hi]
  · simp [σ, mid, probe]
  · simp [σ, mid, probe, rise, foot]

theorem step_far (i : Fin 4) {s : ℝ} (h1 : |s| ≤ 1 / 10) :
    (0 < s → sq i < (rad i + s) ^ 2 ∧ (rad i + s) ^ 2 < sq i + 1 / 2) ∧
      (s < 0 → sq i - 1 / 2 < (rad i + s) ^ 2 ∧ (rad i + s) ^ 2 < sq i) := by
  obtain ⟨h2, h3⟩ := abs_le.1 h1
  have hr := rad_sq i
  have hg := rad_ge i
  have hl := rad_le i
  exact ⟨fun h => ⟨by nlinarith, by nlinarith⟩, fun h => ⟨by nlinarith, by nlinarith⟩⟩

theorem near_sq (i : Fin 4) {x : ℝ}
    (h : (sq i - 1 / 2 < x ∧ x < sq i) ∨ (sq i < x ∧ x < sq i + 1 / 2)) :
    ¬ (x = 1 ∨ x = 2 ∨ x = 4 ∨ x = 5) := by
  have h' := sq_mem i
  rintro hx
  rcases h with ⟨a, b⟩ | ⟨a, b⟩ <;> rcases h' with h' | h' | h' | h' <;> rw [h'] at a b <;>
    rcases hx with hx | hx | hx | hx <;> linarith

theorem cyl_clear (i : Fin 4) {s : ℝ} (h0 : s ≠ 0) (h1 : |s| ≤ 1 / 10) :
    ((-(rad i + s), 0, 1 / 2) : P) ∉ M := by
  have hf : far ((-(rad i + s), 0, 1 / 2) : P) = (rad i + s) ^ 2 := by simp only [far]; ring
  obtain ⟨hp, hn⟩ := step_far i h1
  rintro (⟨-, h⟩ | ⟨h | h, -⟩)
  · rw [hf] at h
    rcases lt_or_gt_of_ne h0 with hs | hs
    · exact near_sq i (Or.inl (hn hs)) h
    · exact near_sq i (Or.inr (hp hs)) h
  · norm_num at h
  · norm_num at h

theorem mid_far (j : Fin 3) : sq j.castSucc < ((rad j.castSucc + rad j.succ) / 2) ^ 2 ∧
    ((rad j.castSucc + rad j.succ) / 2) ^ 2 < sq j.succ :=
  ring_far_strict ⟨by linarith [rad_step j], by linarith [rad_step j]⟩

theorem ring_clear (p : Fin 3 × Fin 2) {s : ℝ} (h0 : s ≠ 0) (h1 : |s| ≤ 1 / 10) :
    ((-((rad p.1.castSucc + rad p.1.succ) / 2), 0, height p.2 + s) : P) ∉ M := by
  have hf : far ((-((rad p.1.castSucc + rad p.1.succ) / 2), 0, height p.2 + s) : P) =
      ((rad p.1.castSucc + rad p.1.succ) / 2) ^ 2 := by simp only [far]; ring
  obtain ⟨h2, h3⟩ := abs_le.1 h1
  obtain ⟨a, b⟩ := mid_far p.1
  rintro (⟨-, h⟩ | ⟨h, -⟩)
  · rw [hf] at h
    exact between a b h
  · have h' : height p.2 + s = 0 ∨ height p.2 + s = 1 := h
    rcases height_mem p.2 with e | e <;> rw [e] at h' <;> rcases h' with h' | h'
    · exact h0 (by linarith)
    · linarith
    · linarith
    · exact h0 (by linarith)

theorem clear (p : Patch × Unit) {s : ℝ} (h0 : s ≠ 0) (h1 : |s| ≤ 1 / 10) :
    σ p.1 (mid p) + s • probe p ∉ M := by
  obtain ⟨i | q, -⟩ := p
  · rw [cyl_probe]
    exact cyl_clear i h0 h1
  · rw [ring_probe]
    exact ring_clear q h0 h1

/-- The faces kept: all but the near edges' track and the far face's envelope. -/
def Kept (p : Patch × Unit) : Prop := p.1 ≠ .inl 1 ∧ p.1 ≠ .inl 2

theorem verdict (i : Fin 4) {x y : ℝ} (a : sq i < x) (b : x < sq i + 1 / 2)
    (c : sq i - 1 / 2 < y) (d : y < sq i) :
    (x ∈ Icc (1 : ℝ) 5 ↔ y ∉ Icc (1 : ℝ) 5) ↔ ¬ i = 1 ∧ ¬ i = 2 := by
  have e0 : sq 0 = 1 := rfl
  have e1 : sq 1 = 2 := rfl
  have e2 : sq 2 = 4 := rfl
  have e3 : sq 3 = 5 := rfl
  have hi : i = 0 ∨ i = 1 ∨ i = 2 ∨ i = 3 := by fin_cases i <;> simp
  rcases hi with rfl | rfl | rfl | rfl
  · rw [e0] at a b d
    have hx : x ∈ Icc (1 : ℝ) 5 := ⟨by linarith, by linarith⟩
    have hy : y ∉ Icc (1 : ℝ) 5 := fun h => by linarith [h.1]
    simp [hx, hy]
  · rw [e1] at a b c d
    have hx : x ∈ Icc (1 : ℝ) 5 := ⟨by linarith, by linarith⟩
    have hy : y ∈ Icc (1 : ℝ) 5 := ⟨by linarith, by linarith⟩
    simp [hx, hy]
  · rw [e2] at a b c d
    have hx : x ∈ Icc (1 : ℝ) 5 := ⟨by linarith, by linarith⟩
    have hy : y ∈ Icc (1 : ℝ) 5 := ⟨by linarith, by linarith⟩
    simp [hx, hy]
  · rw [e3] at a c d
    have hx : x ∉ Icc (1 : ℝ) 5 := fun h => by linarith [h.2]
    have hy : y ∈ Icc (1 : ℝ) 5 := ⟨by linarith, by linarith⟩
    simp [hx, hy]

/-- **The probes' verdict.** The box reaches exactly one of a patch's two probes, a tenth of
a unit to either side, exactly when the patch is neither of the two cylinders inside. -/
theorem kept_iff (p : Patch × Unit) :
    (σ p.1 (mid p) + (1 / 10 : ℝ) • probe p ∈ S ↔
      σ p.1 (mid p) - (1 / 10 : ℝ) • probe p ∉ S) ↔ Kept p := by
  rw [sub_eq_add_neg, ← neg_smul]
  obtain ⟨i | q, -⟩ := p
  · rw [cyl_probe, cyl_probe, mem_S_iff, mem_S_iff]
    have hf : ∀ s, far ((-(rad i + s), 0, 1 / 2) : P) = (rad i + s) ^ 2 := fun s => by
      simp only [far]; ring
    have hz : ∀ s, ((-(rad i + s), 0, 1 / 2) : P).2.2 ∈ Icc (0 : ℝ) 1 := fun s => by
      constructor <;> norm_num
    rw [hf, hf, and_iff_right (hz _), and_iff_right (hz _)]
    obtain ⟨a, b⟩ := (step_far i (s := 1 / 10) (by norm_num)).1 (by norm_num)
    obtain ⟨c, d⟩ := (step_far i (s := -(1 / 10)) (by norm_num)).2 (by norm_num)
    simp only [Kept, ne_eq, Sum.inl.injEq]
    exact verdict i a b c d
  · rw [ring_probe, ring_probe, mem_S_iff, mem_S_iff]
    have hf : ∀ z, far ((-((rad q.1.castSucc + rad q.1.succ) / 2), 0, z) : P) ∈
        Icc (1 : ℝ) 5 := fun z => by
      have e : far ((-((rad q.1.castSucc + rad q.1.succ) / 2), 0, z) : P) =
        ((rad q.1.castSucc + rad q.1.succ) / 2) ^ 2 := by simp only [far]; ring
      rw [e]
      obtain ⟨a, b⟩ := mid_far q.1
      exact ⟨(sq_ge _).trans a.le, b.le.trans (sq_le _)⟩
    simp only [hf, and_true, mem_Icc, Kept, ne_eq, reduceCtorEq, not_false_eq_true, and_self,
      iff_true]
    rcases height_mem q.2 with e | e <;> rw [e] <;> norm_num

/-- **The turned box's boundary representation.** The sweep is bounded by exactly eight
faces: the near face's envelope (radius 1), the far edges' track (radius √5), and three rings
on each of the two levels, where the two cylinders inside the sweep cut them. The candidates
came from the box's faces and the motion, and each face was decided by whether the box
reaches two probes. -/
theorem isBRep : IsBRep (faceOf σ Q '' {p | Kept p}) C S := by
  have hM : (⋃ i, σ i '' D i) = M :=
    Subset.antisymm (iUnion_subset D_subset_M) M_subset
  have hQ : ∀ i, D i \ σ i ⁻¹' C = ⋃ a, Q i a := fun i => by
    ext u
    constructor
    · intro hu
      exact mem_iUnion.2 ⟨(), mem_Q_of_notMem_C hu.1 hu.2⟩
    · intro h
      obtain ⟨⟨⟩, hu⟩ := mem_iUnion.1 h
      exact ⟨⟨Ioo_subset_Icc_self hu.1, Ioo_subset_Icc_self hu.2⟩, notMem_C_of_mem_Q hu⟩
  have h := arrangement.isBRep_steps volume (by simp [Module.finrank_prod]) isClosed_S regular_S
    (frontier_subset_M.trans M_subset) Q hQ
    (fun i _ => isPreconnected_Ioo.prod isPreconnected_Ioo)
    (fun i _ => isOpen_Ioo.prod isOpen_Ioo)
    (fun _ a b hab => absurd (Subsingleton.elim a b) hab)
    (fun i u _ => (hasStrictFDerivAt_σ i u).hasFDerivAt.differentiableAt.differentiableWithinAt)
    (fun i => by
      refine measure_mono_null (t := frontier (D i)) ?_
        (((convex_Icc _ _).prod (convex_Icc _ _)).addHaar_frontier volume)
      rintro u ⟨hu, hC⟩
      refine ⟨subset_closure hu, fun hint => ?_⟩
      rw [interior_D] at hint
      exact notMem_C_of_mem_Q hint hC)
    mid probe mid_mem probe_off (fun _ => 1 / 10) (fun _ => by norm_num)
    (fun p s hs => by
      rw [hM]
      exact clear p hs.1.ne' (by rw [abs_of_pos hs.1]; exact hs.2))
    (fun p s hs => by
      rw [hM, sub_eq_add_neg, ← neg_smul]
      exact clear p (neg_ne_zero.2 hs.1.ne') (by rw [abs_neg, abs_of_pos hs.1]; exact hs.2))
  have heq : {p : Patch × Unit | (σ p.1 (mid p) + (1 / 10 : ℝ) • probe p ∈ S ↔
      σ p.1 (mid p) - (1 / 10 : ℝ) • probe p ∉ S)} = {p | Kept p} := by
    ext p
    exact kept_iff p
  rwa [heq] at h

/-- **The general trim gives the same solid with nothing chosen by hand.** The least cut set
of the ten patches, the connected components of what it leaves, and the keep test by probes,
as `solid_isBRep` defines them, are a boundary representation of the turned box: every
condition of that theorem holds here. -/
theorem isBRep_general : IsBRep (keptFaces σ D S) (cutsOf σ D) S := by
  have hD : ∀ i, IsCompact (D i) := arrangement.compact
  have hσ : ∀ i, ∀ u ∈ D i, ContDiffAt ℝ 1 (σ i) u := fun i u _ => by
    have h : ContDiff ℝ 1 (σ i) := by
      unfold σ
      fun_prop
    exact h.contDiffAt
  have hC : cutsOf σ D ⊆ C := cutsOf_subset arrangement
  have hbor : ∀ i, volume (D i \ interior (D i)) = 0 := fun i =>
    measure_mono_null (sdiff_subset_sdiff_left subset_closure)
      (((convex_Icc _ _).prod (convex_Icc _ _)).addHaar_frontier volume)
  have hcut : ∀ i, ∀ u ∈ D i, σ i u ∈ cutsOf σ D → u ∈ D i \ interior (D i) := by
    intro i u hu hc
    refine ⟨hu, fun hint => ?_⟩
    rw [interior_D] at hint
    exact notMem_C_of_mem_Q hint (hC hc)
  have huncut : ∀ i, uncut σ D i = Q i () := fun i => by
    ext u
    constructor
    · rintro ⟨hu, hc⟩
      rw [← interior_D]
      by_contra hno
      exact hc (Or.inl ⟨i, u, hu, rfl, Or.inl hno⟩)
    · intro hu
      exact ⟨⟨Ioo_subset_Icc_self hu.1, Ioo_subset_Icc_self hu.2⟩, fun hc =>
        notMem_C_of_mem_Q hu (hC hc)⟩
  refine solid_isBRep volume hD hσ (by simp [Module.finrank_prod]) isClosed_S regular_S
    (frontier_subset_M.trans M_subset) hbor (fun i => ?_) (fun i k => ?_) (fun i => ?_)
  · refine measure_mono_null ?_ (hbor i)
    rintro u ⟨hu, h⟩
    exact hcut i u hu (Or.inl ⟨i, u, hu, rfl, Or.inr h⟩)
  · refine measure_mono_null ?_ (hbor i)
    rintro u ⟨hu, w, hw, hne, he, -⟩
    exact hcut i u hu (Or.inr ⟨i, k, u, hu, w, hw, hne, rfl, he.symm⟩)
  · refine (Set.finite_singleton (Q i ())).subset ?_
    rintro _ ⟨u, hu, rfl⟩
    have hpre : IsPreconnected (uncut σ D i) := by
      rw [huncut]
      exact isPreconnected_Ioo.prod isPreconnected_Ioo
    show connectedComponentIn (uncut σ D i) u = Q i ()
    rw [hpre.connectedComponentIn hu, huncut]

end BRep.Turn
