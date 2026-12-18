module

public import Mathlib

@[expose] public section

/-!
# A line against a spline patch

A line `o + t d` meets a surface where the two numbers "how far along `e₁`" and "how far along
`e₂`" (`e₁`, `e₂` square to `d`) are both zero: where a map `F` of the patch's rectangle into the
plane is zero. For a tensor Bézier (or B-spline) patch `F` is a mixture of the poles' own images,
with nonnegative weights that sum to one, and (times the positive weights, for a rational one)
has the same zeros. Two facts settle a rectangle without a grid:

* `no_zero_of_side`: all poles strictly on one side of a line through 0: no zero there.
* `zero_unique`: every mean step along `u` turns the same way to every mean step along `v`: at
  most one zero there. `turns_of_poles` gives that from finitely many pole differences.

A search that halves what neither settles therefore misses no crossing.
-/

namespace Sweep.Ray

open Finset

/-- The turn from `a` to `b` in the plane. -/
def turn (a b : ℝ × ℝ) : ℝ := a.1 * b.2 - a.2 * b.1

/-- A mixture of poles strictly on one side of a line through 0 is not 0. -/
theorem no_zero_of_side {ι : Type*} (s : Finset ι) (w : ι → ℝ) (p : ι → ℝ × ℝ) (n : ℝ × ℝ)
    (hw : ∀ i ∈ s, 0 ≤ w i) (h1 : ∑ i ∈ s, w i = 1)
    (hp : ∀ i ∈ s, 0 < n.1 * (p i).1 + n.2 * (p i).2) :
    ∑ i ∈ s, w i • p i ≠ 0 := by
  intro h
  have e : ∑ i ∈ s, w i * (n.1 * (p i).1 + n.2 * (p i).2) = 0 := by
    have a := congrArg Prod.fst h
    have b := congrArg Prod.snd h
    simp only [Prod.fst_sum, Prod.snd_sum, Prod.smul_fst, Prod.smul_snd, smul_eq_mul,
      Prod.fst_zero, Prod.snd_zero] at a b
    calc ∑ i ∈ s, w i * (n.1 * (p i).1 + n.2 * (p i).2)
        = n.1 * ∑ i ∈ s, w i * (p i).1 + n.2 * ∑ i ∈ s, w i * (p i).2 := by
          rw [mul_sum, mul_sum, ← sum_add_distrib]
          exact sum_congr rfl fun i _ => by ring
      _ = 0 := by rw [a, b]; ring
  have z := (sum_eq_zero_iff_of_nonneg
    (fun i hi => mul_nonneg (hw i hi) (hp i hi).le)).1 e
  have : ∑ i ∈ s, w i = 0 :=
    sum_eq_zero fun i hi => (mul_eq_zero.1 (z i hi)).resolve_right (hp i hi).ne'
  linarith

/-- Mixtures of steps that all turn the same way turn that way too. -/
theorem turns_of_poles {ι κ : Type*} (s : Finset ι) (r : Finset κ) (w : ι → ℝ) (x : κ → ℝ)
    (a : ι → ℝ × ℝ) (b : κ → ℝ × ℝ) (hw : ∀ i ∈ s, 0 ≤ w i) (hx : ∀ j ∈ r, 0 ≤ x j)
    (w1 : ∑ i ∈ s, w i = 1) (x1 : ∑ j ∈ r, x j = 1)
    (h : ∀ i ∈ s, ∀ j ∈ r, 0 < turn (a i) (b j)) :
    0 < turn (∑ i ∈ s, w i • a i) (∑ j ∈ r, x j • b j) := by
  have e : turn (∑ i ∈ s, w i • a i) (∑ j ∈ r, x j • b j)
      = ∑ i ∈ s, ∑ j ∈ r, w i * x j * turn (a i) (b j) := by
    simp only [turn, Prod.fst_sum, Prod.snd_sum, Prod.smul_fst, Prod.smul_snd, smul_eq_mul,
      sum_mul_sum, ← sum_sub_distrib]
    exact sum_congr rfl fun i _ => sum_congr rfl fun j _ => by ring
  obtain ⟨i, hi, wi⟩ : ∃ i ∈ s, 0 < w i := by
    by_contra c
    push Not at c
    have := sum_nonpos c
    linarith
  obtain ⟨j, hj, xj⟩ : ∃ j ∈ r, 0 < x j := by
    by_contra c
    push Not at c
    have := sum_nonpos c
    linarith
  rw [e]
  refine sum_pos' (fun i hi => sum_nonneg fun j hj =>
    mul_nonneg (mul_nonneg (hw i hi) (hx j hj)) (h i hi j hj).le) ⟨i, hi, ?_⟩
  exact sum_pos' (fun j hj => mul_nonneg (mul_nonneg (hw i hi) (hx j hj)) (h i hi j hj).le)
    ⟨j, hj, mul_pos (mul_pos wi xj) (h i hi j hj)⟩

/-- Between two points of a rectangle the map changes by `du` times a mean step along `u` and
`dv` times a mean step along `v`. Where those two always turn the same way it takes no value
twice: at most one zero. -/
theorem zero_unique (F : ℝ × ℝ → ℝ × ℝ) (R : Set (ℝ × ℝ))
    (h : ∀ p ∈ R, ∀ q ∈ R, ∃ a b : ℝ × ℝ, 0 < turn a b ∧
      F q - F p = (q.1 - p.1) • a + (q.2 - p.2) • b)
    {p q : ℝ × ℝ} (hp : p ∈ R) (hq : q ∈ R) (zp : F p = 0) (zq : F q = 0) : p = q := by
  obtain ⟨a, b, t, e⟩ := h p hp q hq
  rw [zp, zq, sub_zero] at e
  have e1 := congrArg Prod.fst e
  have e2 := congrArg Prod.snd e
  simp only [Prod.fst_zero, Prod.snd_zero, Prod.fst_add, Prod.snd_add, Prod.smul_fst,
    Prod.smul_snd, smul_eq_mul] at e1 e2
  unfold turn at t
  have u : (q.1 - p.1) * (a.1 * b.2 - a.2 * b.1) = 0 := by linear_combination -b.2 * e1 + b.1 * e2
  have v : (q.2 - p.2) * (a.1 * b.2 - a.2 * b.1) = 0 := by linear_combination a.2 * e1 - a.1 * e2
  have hu := (mul_eq_zero.1 u).resolve_right t.ne'
  have hv := (mul_eq_zero.1 v).resolve_right t.ne'
  exact Prod.ext (by linarith) (by linarith)

end Sweep.Ray
