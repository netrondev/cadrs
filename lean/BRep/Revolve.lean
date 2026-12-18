/-
Revolution: the sweep of a solid about an axis. Space is `ℂ × ℝ`, the axis `{0} × ℝ`: a
point is its place in the plane square to the axis and its height along it.
-/
import BRep.Motion

namespace BRep

open Set Topology Filter

/-- A turn by the angle `θ` about the axis. -/
noncomputable def turn (θ : ℝ) (q : ℂ × ℝ) : ℂ × ℝ :=
  (Complex.exp ((θ : ℂ) * Complex.I) * q.1, q.2)

/-- The revolution of `B` about the axis through the angle `α`: the sweep of `B` by the
turn that grows from nothing to `α`. -/
noncomputable def revolve (B : Set (ℂ × ℝ)) (α : ℝ) : Set (ℂ × ℝ) :=
  sweep B fun t q => turn (-(t * α)) q

theorem continuous_revolve_motion (α : ℝ) :
    Continuous fun p : (ℂ × ℝ) × ℝ => turn (-(p.2 * α)) p.1 := by
  unfold turn
  fun_prop

/-- A revolution is every turn of the solid by an angle up to `α`. -/
theorem mem_revolve_iff {B : Set (ℂ × ℝ)} {α : ℝ} (hα : 0 ≤ α) {q : ℂ × ℝ} :
    q ∈ revolve B α ↔ ∃ θ ∈ Icc (0 : ℝ) α, turn (-θ) q ∈ B := by
  constructor
  · rintro ⟨t, ht, h⟩
    exact ⟨t * α, ⟨mul_nonneg ht.1 hα, mul_le_of_le_one_left hα ht.2⟩, h⟩
  · rintro ⟨θ, hθ, h⟩
    rcases hα.eq_or_lt with h0 | hpos
    · have hθ0 : θ = 0 := le_antisymm (by rw [h0]; exact hθ.2) hθ.1
      refine ⟨0, ⟨le_refl 0, zero_le_one⟩, ?_⟩
      have e : -((0 : ℝ) * α) = -θ := by rw [hθ0]; simp
      change turn (-((0 : ℝ) * α)) q ∈ B
      rw [e]
      exact h
    · refine ⟨θ / α, ⟨div_nonneg hθ.1 hα, (div_le_one hpos).2 hθ.2⟩, ?_⟩
      change turn (-(θ / α * α)) q ∈ B
      rw [div_mul_cancel₀ θ hpos.ne']
      exact h

/-- A revolution of a closed solid is closed. -/
theorem isClosed_revolve {B : Set (ℂ × ℝ)} (hB : IsClosed B) (α : ℝ) :
    IsClosed (revolve B α) :=
  isClosed_sweep hB (continuous_revolve_motion α)

/-- Every point of a revolution's boundary is a point of the boundary of a turn of the
solid. -/
theorem frontier_revolve_subset {B : Set (ℂ × ℝ)} (hB : IsClosed B) (α : ℝ) :
    frontier (revolve B α) ⊆ revolve (frontier B) α :=
  frontier_sweep_subset hB (continuous_revolve_motion α)

/-! ### A full turn of a flat profile -/

/-- A profile in the half plane of (distance from the axis, height), set in space on the
half plane through the axis where the first coordinate is real and not negative. -/
def meridian (D : Set (ℝ × ℝ)) : Set (ℂ × ℝ) :=
  {q | q.1.im = 0 ∧ 0 ≤ q.1.re ∧ (q.1.re, q.2) ∈ D}

/-- Turning a point back by its own angle, less any number of full turns, lays it on the
real half line at its distance from the axis. -/
theorem exp_neg_arg_mul (w : ℂ) (k : ℤ) :
    Complex.exp (((-(Complex.arg w + k * (2 * Real.pi)) : ℝ) : ℂ) * Complex.I) * w =
      (‖w‖ : ℂ) := by
  have hw := Complex.norm_mul_exp_arg_mul_I w
  have hper : Complex.exp (((-(Complex.arg w + k * (2 * Real.pi)) : ℝ) : ℂ) * Complex.I) *
      Complex.exp (Complex.arg w * Complex.I) = 1 := by
    rw [← Complex.exp_add]
    have e : ((-(Complex.arg w + k * (2 * Real.pi)) : ℝ) : ℂ) * Complex.I +
        Complex.arg w * Complex.I = ((-k : ℤ) : ℂ) * (2 * Real.pi * Complex.I) := by
      push_cast
      ring
    rw [e, Complex.exp_int_mul_two_pi_mul_I]
  calc Complex.exp (((-(Complex.arg w + k * (2 * Real.pi)) : ℝ) : ℂ) * Complex.I) * w
      = Complex.exp (((-(Complex.arg w + k * (2 * Real.pi)) : ℝ) : ℂ) * Complex.I) *
          ((‖w‖ : ℂ) * Complex.exp (Complex.arg w * Complex.I)) := by rw [hw]
    _ = (‖w‖ : ℂ) * (Complex.exp (((-(Complex.arg w + k * (2 * Real.pi)) : ℝ) : ℂ) *
          Complex.I) * Complex.exp (Complex.arg w * Complex.I)) := by ring
    _ = (‖w‖ : ℂ) := by rw [hper, mul_one]

/-- **A solid of revolution.** A full turn of a flat profile is the points whose distance
from the axis and height lie in the profile. -/
theorem revolve_meridian_full (D : Set (ℝ × ℝ)) :
    revolve (meridian D) (2 * Real.pi) = {q | (‖q.1‖, q.2) ∈ D} := by
  ext ⟨w, z⟩
  rw [mem_revolve_iff (by positivity)]
  constructor
  · rintro ⟨θ, -, him, hre, hD⟩
    have him : (Complex.exp (((-θ : ℝ) : ℂ) * Complex.I) * w).im = 0 := him
    have hre : 0 ≤ (Complex.exp (((-θ : ℝ) : ℂ) * Complex.I) * w).re := hre
    have hD : ((Complex.exp (((-θ : ℝ) : ℂ) * Complex.I) * w).re, z) ∈ D := hD
    have hnorm : ‖Complex.exp (((-θ : ℝ) : ℂ) * Complex.I) * w‖ = ‖w‖ := by
      rw [norm_mul, Complex.norm_exp_ofReal_mul_I, one_mul]
    have hreal : ‖Complex.exp (((-θ : ℝ) : ℂ) * Complex.I) * w‖ =
        (Complex.exp (((-θ : ℝ) : ℂ) * Complex.I) * w).re := by
      rw [← Complex.abs_re_eq_norm.2 him]
      exact abs_of_nonneg hre
    change (‖w‖, z) ∈ D
    rw [← hnorm, hreal]
    exact hD
  · intro hD
    have hD' : (‖w‖, z) ∈ D := hD
    have hmem : ∀ k : ℤ, turn (-(Complex.arg w + k * (2 * Real.pi))) (w, z) ∈ meridian D := by
      intro k
      have e : turn (-(Complex.arg w + k * (2 * Real.pi))) (w, z) = ((‖w‖ : ℂ), z) := by
        unfold turn
        rw [exp_neg_arg_mul]
      rw [e]
      refine ⟨Complex.ofReal_im _, ?_, ?_⟩
      · rw [Complex.ofReal_re]
        exact norm_nonneg w
      · rw [Complex.ofReal_re]
        exact hD'
    by_cases harg : 0 ≤ Complex.arg w
    · refine ⟨Complex.arg w + (0 : ℤ) * (2 * Real.pi), ⟨?_, ?_⟩, hmem 0⟩
      · simpa using harg
      · have := Complex.arg_le_pi w
        have := Real.pi_pos
        simp only [Int.cast_zero, zero_mul, add_zero]
        linarith
    · refine ⟨Complex.arg w + (1 : ℤ) * (2 * Real.pi), ⟨?_, ?_⟩, hmem 1⟩
      · have := Complex.neg_pi_lt_arg w
        have := Real.pi_pos
        simp only [Int.cast_one, one_mul]
        linarith
      · have := not_le.1 harg
        simp only [Int.cast_one, one_mul]
        linarith

/-! ### The contact condition of a revolution -/

theorem hasDerivAt_revolve_motion (x : ℂ × ℝ) (α t : ℝ) :
    HasDerivAt (fun s : ℝ => turn (-(s * α)) x)
      ((-α) • ((Complex.I * (turn (-(t * α)) x).1, (0 : ℝ)) : ℂ × ℝ)) t := by
  have h1 : HasDerivAt (fun s : ℝ => -(s * α)) (-α) t := by
    have h := (hasDerivAt_mul_const (x := t) α).neg
    exact h
  have h2 := ((h1.ofReal_comp.mul_const Complex.I).cexp).mul_const x.1
  have h3 := h2.prodMk (hasDerivAt_const t x.2)
  have e : ((-α) • ((Complex.I * (turn (-(t * α)) x).1, (0 : ℝ)) : ℂ × ℝ)) =
      (Complex.exp (((-(t * α) : ℝ) : ℂ) * Complex.I) * (((-α : ℝ) : ℂ) * Complex.I) * x.1,
        (0 : ℝ)) := by
    unfold turn
    rw [Prod.smul_mk, smul_zero, Complex.real_smul]
    congr 1
    ring
  rw [e]
  exact h3

/-- **A revolution's walls.** Where a turn of the solid part way through touches the
revolution's boundary, the face's normal is square to the way the point goes round the
axis: the walls are drawn by the curve on the solid where that is so. -/
theorem revolve_side {φ : ℂ × ℝ → ℝ} (hφ : Continuous φ) {α : ℝ} (hα : α ≠ 0) {x : ℂ × ℝ}
    (hx : x ∈ frontier (revolve {y | φ y ≤ 0} α)) {t : ℝ} (ht : t ∈ Ioo (0 : ℝ) 1)
    (h0 : φ (turn (-(t * α)) x) = 0) {φ' : ℂ × ℝ →L[ℝ] ℝ}
    (hd : HasFDerivAt φ φ' (turn (-(t * α)) x)) :
    φ' (Complex.I * (turn (-(t * α)) x).1, 0) = 0 := by
  have h := lead_eq_zero (ψ := fun t q => turn (-(t * α)) q) hφ (continuous_revolve_motion α)
    hx ht h0 hd (hasDerivAt_revolve_motion x α t)
  rw [map_smul, smul_eq_mul] at h
  rcases mul_eq_zero.1 h with h' | h'
  · exact absurd (neg_eq_zero.1 h') hα
  · exact h'

/-! ### The boundary of a full turn -/

/-- The half plane of (distance from the axis, height). -/
def halfPlane : Set (ℝ × ℝ) := {p | 0 ≤ p.1}

/-- A point's distance from the axis and its height. -/
noncomputable def polar (q : ℂ × ℝ) : ℝ × ℝ := (‖q.1‖, q.2)

theorem continuous_polar : Continuous polar := by
  unfold polar
  fun_prop

/-- The closure of a solid of revolution is the revolution of its profile's closure. -/
theorem closure_preimage_polar {A : Set (ℝ × ℝ)} (hA : A ⊆ halfPlane) :
    closure (polar ⁻¹' A) = polar ⁻¹' closure A := by
  apply Subset.antisymm
  · exact closure_minimal (preimage_mono subset_closure)
      (isClosed_closure.preimage continuous_polar)
  · rintro ⟨w, z⟩ hq
    obtain ⟨u, hu, hwu⟩ : ∃ u : ℂ, ‖u‖ = 1 ∧ (‖w‖ : ℂ) * u = w := by
      by_cases hw : w = 0
      · exact ⟨1, norm_one, by rw [hw]; simp⟩
      · have hne : ‖w‖ ≠ 0 := norm_ne_zero_iff.2 hw
        refine ⟨(‖w‖ : ℂ)⁻¹ * w, ?_, ?_⟩
        · rw [norm_mul, norm_inv, Complex.norm_real, norm_norm, inv_mul_cancel₀ hne]
        · rw [← mul_assoc, mul_inv_cancel₀ (Complex.ofReal_ne_zero.2 hne), one_mul]
    have hσ : Continuous fun p : ℝ × ℝ => (((p.1 : ℂ) * u, p.2) : ℂ × ℝ) := by fun_prop
    have himg : (fun p : ℝ × ℝ => (((p.1 : ℂ) * u, p.2) : ℂ × ℝ)) '' A ⊆ polar ⁻¹' A := by
      rintro _ ⟨p, hp, rfl⟩
      have h0 : 0 ≤ p.1 := hA hp
      show (‖(p.1 : ℂ) * u‖, p.2) ∈ A
      rw [norm_mul, hu, mul_one, Complex.norm_real, Real.norm_of_nonneg h0]
      exact hp
    have hmem : ((w, z) : ℂ × ℝ) ∈
        (fun p : ℝ × ℝ => (((p.1 : ℂ) * u, p.2) : ℂ × ℝ)) '' closure A := by
      refine ⟨(‖w‖, z), hq, ?_⟩
      show (((‖w‖ : ℂ) * u, z) : ℂ × ℝ) = (w, z)
      rw [hwu]
    exact closure_mono himg (image_closure_subset_closure_image hσ hmem)

/-- **The boundary of a solid of revolution**, in terms of its profile: the points whose
distance from the axis and height lie on the profile's boundary within the half plane, that
is, in the closure of the profile and in the closure of the rest of the half plane. A stretch
of the axis that the profile covers is so no part of the boundary. -/
theorem frontier_preimage_polar {D : Set (ℝ × ℝ)} (hD : D ⊆ halfPlane) :
    frontier (polar ⁻¹' D) = polar ⁻¹' (closure D ∩ closure (halfPlane \ D)) := by
  have hc : (polar ⁻¹' D)ᶜ = polar ⁻¹' (halfPlane \ D) := by
    ext q
    constructor
    · intro h
      exact ⟨norm_nonneg q.1, h⟩
    · rintro ⟨-, h⟩
      exact h
  rw [frontier_eq_closure_inter_closure, hc, closure_preimage_polar hD,
    closure_preimage_polar Set.sdiff_subset, preimage_inter]

/-- **The boundary of a full turn of a flat profile.** -/
theorem frontier_revolve_meridian_full {D : Set (ℝ × ℝ)} (hD : D ⊆ halfPlane) :
    frontier (revolve (meridian D) (2 * Real.pi)) =
      {q | (‖q.1‖, q.2) ∈ closure D ∩ closure (halfPlane \ D)} := by
  rw [revolve_meridian_full]
  exact frontier_preimage_polar hD

/-- A full turn of a closed profile is closed. -/
theorem isClosed_revolve_meridian_full {D : Set (ℝ × ℝ)} (hD : IsClosed D) :
    IsClosed (revolve (meridian D) (2 * Real.pi)) := by
  rw [revolve_meridian_full]
  exact hD.preimage continuous_polar

/-! ### A partial turn of a flat profile -/

/-- The points of space whose angle about the axis is one of `[0, α]`, with the axis. -/
noncomputable def sector (α : ℝ) : Set (ℂ × ℝ) :=
  {q | ∃ θ ∈ Icc (0 : ℝ) α, q.1 = (‖q.1‖ : ℂ) * Complex.exp ((θ : ℂ) * Complex.I)}

/-- The half plane through the axis at the angle `θ`. -/
noncomputable def ray (θ : ℝ) : Set (ℂ × ℝ) :=
  {q | q.1 = (‖q.1‖ : ℂ) * Complex.exp ((θ : ℂ) * Complex.I)}

/-- A turn of a flat profile through `α` is the part of its full turn within the sector. -/
theorem revolve_meridian {D : Set (ℝ × ℝ)} {α : ℝ} (hα : 0 ≤ α) :
    revolve (meridian D) α = polar ⁻¹' D ∩ sector α := by
  ext ⟨w, z⟩
  rw [mem_revolve_iff hα]
  have hunit : ∀ θ : ℝ, ‖Complex.exp ((θ : ℂ) * Complex.I)‖ = 1 := Complex.norm_exp_ofReal_mul_I
  constructor
  · rintro ⟨θ, hθ, him, hre, hD⟩
    have him' : (Complex.exp (((-θ : ℝ) : ℂ) * Complex.I) * w).im = 0 := him
    have hre' : 0 ≤ (Complex.exp (((-θ : ℝ) : ℂ) * Complex.I) * w).re := hre
    have hn : ‖Complex.exp (((-θ : ℝ) : ℂ) * Complex.I) * w‖ = ‖w‖ := by
      rw [norm_mul, hunit, one_mul]
    have h1 : Complex.exp (((-θ : ℝ) : ℂ) * Complex.I) * w = (‖w‖ : ℂ) := by
      rw [← hn]
      apply Complex.ext
      · rw [Complex.ofReal_re, ← Complex.abs_re_eq_norm.2 him', abs_of_nonneg hre']
      · rw [Complex.ofReal_im, him']
    have h2 : (Complex.exp (((-θ : ℝ) : ℂ) * Complex.I) * w).re = ‖w‖ := by
      rw [h1, Complex.ofReal_re]
    refine ⟨?_, θ, hθ, ?_⟩
    · show (‖w‖, z) ∈ D
      rw [← h2]
      exact hD
    · show w = (‖w‖ : ℂ) * Complex.exp ((θ : ℂ) * Complex.I)
      rw [← h1, mul_comm _ w, mul_assoc, ← Complex.exp_add]
      simp
  · rintro ⟨hD, θ, hθ, hw⟩
    have hw' : w = (‖w‖ : ℂ) * Complex.exp ((θ : ℂ) * Complex.I) := hw
    have h1 : Complex.exp (((-θ : ℝ) : ℂ) * Complex.I) * w = (‖w‖ : ℂ) := by
      conv_lhs => rw [hw']
      rw [mul_left_comm, ← Complex.exp_add]
      simp
    refine ⟨θ, hθ, ?_, ?_, ?_⟩
    · show (Complex.exp (((-θ : ℝ) : ℂ) * Complex.I) * w).im = 0
      rw [h1, Complex.ofReal_im]
    · show 0 ≤ (Complex.exp (((-θ : ℝ) : ℂ) * Complex.I) * w).re
      rw [h1, Complex.ofReal_re]
      exact norm_nonneg w
    · show ((Complex.exp (((-θ : ℝ) : ℂ) * Complex.I) * w).re, z) ∈ D
      rw [h1, Complex.ofReal_re]
      exact hD

/-- A point off the axis at an angle between `α` and a full turn is not in the sector. -/
theorem notMem_sector {α φ ρ z : ℝ} (hρ : 0 < ρ) (hφ : α < φ) (hφ2 : φ < 2 * Real.pi) :
    (((ρ : ℂ) * Complex.exp ((φ : ℂ) * Complex.I), z) : ℂ × ℝ) ∉ sector α := by
  rintro ⟨θ, hθ, h⟩
  have hn : ‖(ρ : ℂ) * Complex.exp ((φ : ℂ) * Complex.I)‖ = ρ := by
    rw [norm_mul, Complex.norm_exp_ofReal_mul_I, mul_one, Complex.norm_real,
      Real.norm_of_nonneg hρ.le]
  have h' : (ρ : ℂ) * Complex.exp ((φ : ℂ) * Complex.I) =
      (‖(ρ : ℂ) * Complex.exp ((φ : ℂ) * Complex.I)‖ : ℂ) *
        Complex.exp ((θ : ℂ) * Complex.I) := h
  rw [hn] at h'
  have h1 := mul_left_cancel₀ (Complex.ofReal_ne_zero.2 hρ.ne') h'
  obtain ⟨n, hn1⟩ := Complex.exp_eq_exp_iff_exists_int.1 h1
  have h2 : φ = θ + n * (2 * Real.pi) := by
    have h3 := congrArg Complex.im hn1
    simpa using h3
  have hθ1 : (0 : ℝ) ≤ θ := hθ.1
  have hθ2 : θ ≤ α := hθ.2
  have hpi := Real.pi_pos
  have hn0 : (0 : ℝ) < n := by
    by_contra hle
    push Not at hle
    nlinarith
  have hn1' : (n : ℝ) < 1 := by
    by_contra hle
    push Not at hle
    nlinarith
  have h4 : (0 : ℤ) < n := by exact_mod_cast hn0
  have h5 : n < (1 : ℤ) := by exact_mod_cast hn1'
  omega

/-- A point off the axis at an angle strictly within `(0, α)` is strictly inside the
sector. -/
theorem mem_interior_sector {α θ ρ z : ℝ} (hρ : 0 < ρ) (h0 : 0 < θ) (h1 : θ < α)
    (hα : α ≤ 2 * Real.pi) :
    (((ρ : ℂ) * Complex.exp ((θ : ℂ) * Complex.I), z) : ℂ × ℝ) ∈ interior (sector α) := by
  -- turned back by half the angle, the sector lies about the positive real line
  have hback : Continuous fun q : ℂ × ℝ =>
      Complex.exp (((-(α / 2) : ℝ) : ℂ) * Complex.I) * q.1 := by fun_prop
  have hval : Complex.exp (((-(α / 2) : ℝ) : ℂ) * Complex.I) *
      ((ρ : ℂ) * Complex.exp ((θ : ℂ) * Complex.I)) =
        (ρ : ℂ) * Complex.exp (((θ - α / 2 : ℝ) : ℂ) * Complex.I) := by
    rw [mul_left_comm, ← Complex.exp_add]
    congr 2
    push_cast
    ring
  have harg : Complex.arg ((ρ : ℂ) * Complex.exp (((θ - α / 2 : ℝ) : ℂ) * Complex.I)) =
      θ - α / 2 := by
    rw [Complex.exp_mul_I]
    exact Complex.arg_mul_cos_add_sin_mul_I hρ ⟨by linarith, by linarith⟩
  have hslit : (ρ : ℂ) * Complex.exp (((θ - α / 2 : ℝ) : ℂ) * Complex.I) ∈
      Complex.slitPlane := by
    rw [Complex.mem_slitPlane_iff_arg, harg]
    refine ⟨by intro h; linarith, ?_⟩
    exact mul_ne_zero (Complex.ofReal_ne_zero.2 hρ.ne') (Complex.exp_ne_zero _)
  have hc : ContinuousAt (fun q : ℂ × ℝ =>
      Complex.arg (Complex.exp (((-(α / 2) : ℝ) : ℂ) * Complex.I) * q.1))
      (((ρ : ℂ) * Complex.exp ((θ : ℂ) * Complex.I), z) : ℂ × ℝ) := by
    have h1 : ContinuousAt Complex.arg (Complex.exp (((-(α / 2) : ℝ) : ℂ) * Complex.I) *
        ((ρ : ℂ) * Complex.exp ((θ : ℂ) * Complex.I))) := by
      rw [hval]
      exact Complex.continuousAt_arg hslit
    exact ContinuousAt.comp (g := Complex.arg)
      (x := (((ρ : ℂ) * Complex.exp ((θ : ℂ) * Complex.I), z) : ℂ × ℝ)) h1 hback.continuousAt
  have hmem : Complex.arg (Complex.exp (((-(α / 2) : ℝ) : ℂ) * Complex.I) *
      ((ρ : ℂ) * Complex.exp ((θ : ℂ) * Complex.I))) ∈ Ioo (-(α / 2)) (α / 2) := by
    rw [hval, harg]
    exact ⟨by linarith, by linarith⟩
  refine mem_interior_iff_mem_nhds.2 ?_
  filter_upwards [hc (isOpen_Ioo.mem_nhds hmem)] with q hq
  have hq1 : -(α / 2) <
    Complex.arg (Complex.exp (((-(α / 2) : ℝ) : ℂ) * Complex.I) * q.1) := hq.1
  have hq2 : Complex.arg (Complex.exp (((-(α / 2) : ℝ) : ℂ) * Complex.I) * q.1) <
    α / 2 := hq.2
  refine ⟨Complex.arg (Complex.exp (((-(α / 2) : ℝ) : ℂ) * Complex.I) * q.1) + α / 2,
    ⟨by linarith, by linarith⟩, ?_⟩
  have h2 := Complex.norm_mul_exp_arg_mul_I
    (Complex.exp (((-(α / 2) : ℝ) : ℂ) * Complex.I) * q.1)
  rw [norm_mul, Complex.norm_exp_ofReal_mul_I, one_mul] at h2
  have h3 : Complex.exp (((α / 2 : ℝ) : ℂ) * Complex.I) *
      (Complex.exp (((-(α / 2) : ℝ) : ℂ) * Complex.I) * q.1) = q.1 := by
    rw [← mul_assoc, ← Complex.exp_add]
    simp
  rw [Complex.ofReal_add, add_mul, Complex.exp_add, ← mul_assoc, h2, mul_comm]
  exact h3.symm

/-- **The boundary of a partial turn.** Turn a closed flat profile through an angle `α`
between nothing and a full turn. The boundary is the points of the solid at the angle `0`
(the start cap), at the angle `α` (the end cap), or over the profile's own boundary within
the half plane (the walls). A stretch of the axis the profile covers is on both caps, and so
on the boundary, as it is not for a full turn. -/
theorem frontier_revolve_meridian {D : Set (ℝ × ℝ)} (hDc : IsClosed D)
    {α : ℝ} (hα : 0 < α) (hα2 : α < 2 * Real.pi) :
    frontier (revolve (meridian D) α) =
      (polar ⁻¹' D ∩ (ray 0 ∪ ray α)) ∪
        (polar ⁻¹' (D ∩ closure (halfPlane \ D)) ∩ sector α) := by
  have hm : IsClosed (meridian D) := by
    have h1 : IsClosed {q : ℂ × ℝ | q.1.im = 0} :=
      isClosed_eq (Complex.continuous_im.comp continuous_fst) continuous_const
    have h2 : IsClosed {q : ℂ × ℝ | 0 ≤ q.1.re} :=
      isClosed_le continuous_const (Complex.continuous_re.comp continuous_fst)
    have h3 : IsClosed {q : ℂ × ℝ | (q.1.re, q.2) ∈ D} :=
      hDc.preimage ((Complex.continuous_re.comp continuous_fst).prodMk continuous_snd)
    exact h1.inter (h2.inter h3)
  have hcl : IsClosed (revolve (meridian D) α) := isClosed_revolve hm α
  have heq := revolve_meridian (D := D) hα.le
  -- a point at either end's angle is a limit of points past that end
  have hend : ∀ (w : ℂ) (z θ : ℝ) (φ : ℝ → ℝ), Continuous φ →
      Complex.exp ((φ 0 : ℂ) * Complex.I) = Complex.exp ((θ : ℂ) * Complex.I) →
      (∀ᶠ ε in 𝓝[>] (0 : ℝ), α < φ ε ∧ φ ε < 2 * Real.pi) →
      w = (‖w‖ : ℂ) * Complex.exp ((θ : ℂ) * Complex.I) →
      ((w, z) : ℂ × ℝ) ∈ closure (revolve (meridian D) α)ᶜ := by
    intro w z θ φ hφ hφ0 hev hw
    have hcont : Continuous fun ε : ℝ =>
        ((((‖w‖ + ε : ℝ) : ℂ) * Complex.exp ((φ ε : ℂ) * Complex.I), z) : ℂ × ℝ) := by
      fun_prop
    have hlim : Tendsto (fun ε : ℝ =>
        ((((‖w‖ + ε : ℝ) : ℂ) * Complex.exp ((φ ε : ℂ) * Complex.I), z) : ℂ × ℝ))
        (𝓝[>] 0) (𝓝 (w, z)) := by
      have h := hcont.tendsto 0
      rw [hφ0, add_zero, ← hw] at h
      exact h.mono_left nhdsWithin_le_nhds
    refine mem_closure_of_tendsto hlim ?_
    filter_upwards [hev, self_mem_nhdsWithin] with ε h1 h2
    have h3 : (0 : ℝ) < ε := h2
    rw [heq]
    exact fun h => notMem_sector (by positivity) h1.1 h1.2 h.2
  rw [frontier_eq_closure_inter_closure, hcl.closure_eq]
  apply Subset.antisymm
  · rintro ⟨w, z⟩ ⟨hS, hout⟩
    rw [heq] at hS
    obtain ⟨hwD, θ, hθ, hw⟩ := hS
    have hw' : w = (‖w‖ : ℂ) * Complex.exp ((θ : ℂ) * Complex.I) := hw
    by_cases hwall : polar (w, z) ∈ closure (halfPlane \ D)
    · exact Or.inr ⟨⟨hwD, hwall⟩, θ, hθ, hw⟩
    by_cases hw0 : w = 0
    · refine Or.inl ⟨hwD, Or.inl ?_⟩
      show w = (‖w‖ : ℂ) * Complex.exp (((0 : ℝ) : ℂ) * Complex.I)
      rw [hw0]
      simp
    rcases hθ.1.eq_or_lt with h0 | h0
    · exact Or.inl ⟨hwD, Or.inl (by rw [← h0] at hw; exact hw)⟩
    rcases hθ.2.eq_or_lt with h1 | h1
    · exact Or.inl ⟨hwD, Or.inr (by rw [h1] at hw; exact hw)⟩
    exfalso
    have hin : ((w, z) : ℂ × ℝ) ∈ interior (sector α) := by
      rw [hw']
      exact mem_interior_sector (norm_pos_iff.2 hw0) h0 h1 hα2.le
    have hopen : IsOpen (interior (sector α) ∩ polar ⁻¹' (closure (halfPlane \ D))ᶜ) :=
      isOpen_interior.inter (isClosed_closure.isOpen_compl.preimage continuous_polar)
    have hsub : interior (sector α) ∩ polar ⁻¹' (closure (halfPlane \ D))ᶜ ⊆
        revolve (meridian D) α := by
      rw [heq]
      rintro q ⟨hq1, hq2⟩
      refine ⟨?_, interior_subset hq1⟩
      by_contra hno
      exact hq2 (subset_closure ⟨norm_nonneg q.1, hno⟩)
    rw [closure_compl] at hout
    exact hout (interior_maximal hsub hopen ⟨hin, hwall⟩)
  · have hmemS : ∀ (w : ℂ) (z θ : ℝ), θ ∈ Icc (0 : ℝ) α → polar (w, z) ∈ D →
        w = (‖w‖ : ℂ) * Complex.exp ((θ : ℂ) * Complex.I) →
        ((w, z) : ℂ × ℝ) ∈ revolve (meridian D) α := fun w z θ hθ h1 h2 => by
      rw [heq]
      exact ⟨h1, θ, hθ, h2⟩
    rintro ⟨w, z⟩ (⟨hwD, h | h⟩ | ⟨⟨hwD, hwall⟩, θ, hθ, hw⟩)
    · refine ⟨hmemS w z 0 ⟨le_rfl, hα.le⟩ hwD h,
        hend w z 0 (fun ε => 2 * Real.pi - ε) (by fun_prop) ?_ ?_ h⟩
      · have e : ((2 * Real.pi - 0 : ℝ) : ℂ) * Complex.I = 2 * Real.pi * Complex.I := by
          push_cast
          ring
        rw [e, Complex.exp_two_pi_mul_I]
        simp
      · filter_upwards [Ioo_mem_nhdsGT (sub_pos.2 hα2)] with ε hε
        have h1 : (0 : ℝ) < ε := hε.1
        have h2 : ε < 2 * Real.pi - α := hε.2
        exact ⟨by linarith, by linarith⟩
    · refine ⟨hmemS w z α ⟨hα.le, le_rfl⟩ hwD h,
        hend w z α (fun ε => α + ε) (by fun_prop) (by rw [add_zero]) ?_ h⟩
      filter_upwards [Ioo_mem_nhdsGT (sub_pos.2 hα2)] with ε hε
      have h1 : (0 : ℝ) < ε := hε.1
      have h2 : ε < 2 * Real.pi - α := hε.2
      exact ⟨by linarith, by linarith⟩
    · refine ⟨hmemS w z θ hθ hwD hw, ?_⟩
      have h1 : ((w, z) : ℂ × ℝ) ∈ closure (polar ⁻¹' (halfPlane \ D)) := by
        rw [closure_preimage_polar Set.sdiff_subset]
        exact hwall
      refine closure_mono ?_ h1
      intro q hq hq'
      rw [heq] at hq'
      exact hq.2 hq'.1

end BRep
