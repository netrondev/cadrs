/-
Extrusion: the sweep of a solid along a straight line, and the prism over a flat region.
-/
import BRep.Motion

namespace BRep

open Set Topology Filter MeasureTheory
open scoped Pointwise

section Extrude

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] {B : Set E} {v : E}

/-- The extrusion of `B` along `v`: every translate of `B` by a part of `v`. -/
def extrude (B : Set E) (v : E) : Set E := sweep B fun t x => x - t • v

theorem mem_extrude {x : E} : x ∈ extrude B v ↔ ∃ t ∈ Icc (0 : ℝ) 1, x - t • v ∈ B :=
  Iff.rfl

/-- An extrusion is the solid's Minkowski sum with the segment it is drawn along. -/
theorem extrude_eq_add_segment (B : Set E) (v : E) : extrude B v = B + segment ℝ 0 v := by
  ext x
  constructor
  · rintro ⟨t, ht, h⟩
    refine Set.mem_add.2 ⟨x - t • v, h, t • v, ?_, sub_add_cancel x (t • v)⟩
    rw [segment_eq_image]
    exact ⟨t, ht, by simp⟩
  · intro hx
    obtain ⟨b, hb, s, hs, rfl⟩ := Set.mem_add.1 hx
    rw [segment_eq_image] at hs
    obtain ⟨t, ht, rfl⟩ := hs
    refine ⟨t, ht, ?_⟩
    simpa using hb

theorem continuous_extrude_motion (v : E) : Continuous fun p : E × ℝ => p.1 - p.2 • v :=
  continuous_fst.sub (continuous_snd.smul continuous_const)

/-- An extrusion of a closed solid is closed. -/
theorem isClosed_extrude (hB : IsClosed B) : IsClosed (extrude B v) :=
  isClosed_sweep hB (continuous_extrude_motion v)

/-- Every point of an extrusion's boundary is a point of the boundary of a translate of the
solid. -/
theorem frontier_extrude_subset (hB : IsClosed B) :
    frontier (extrude B v) ⊆ extrude (frontier B) v :=
  frontier_sweep_subset hB (continuous_extrude_motion v)

theorem hasDerivAt_extrude_motion (x v : E) (t : ℝ) :
    HasDerivAt (fun s : ℝ => x - s • v) (-v) t := by
  have h := ((hasDerivAt_id t).smul_const v).const_sub x
  simpa using h

/-- **An extrusion's side walls.** Where a translate of the solid part way along touches the
extrusion's boundary, the face's normal is square to the direction: the side walls are
drawn by the solid's silhouette seen along the direction. -/
theorem extrude_side {φ : E → ℝ} (hφ : Continuous φ) {x : E}
    (hx : x ∈ frontier (extrude {y | φ y ≤ 0} v)) {t : ℝ} (ht : t ∈ Ioo (0 : ℝ) 1)
    (h0 : φ (x - t • v) = 0) {φ' : E →L[ℝ] ℝ} (hd : HasFDerivAt φ φ' (x - t • v)) :
    φ' v = 0 := by
  have h := lead_eq_zero hφ (continuous_extrude_motion v) hx ht h0 hd
    (hasDerivAt_extrude_motion x v t)
  simpa using h

/-- **An extrusion's start cap.** Where the solid at the start touches the extrusion's
boundary, its face does not look along the direction. -/
theorem extrude_start {φ : E → ℝ} (hφ : Continuous φ) {x : E}
    (hx : x ∈ frontier (extrude {y | φ y ≤ 0} v)) (h0 : φ x = 0) {φ' : E →L[ℝ] ℝ}
    (hd : HasFDerivAt φ φ' x) : φ' v ≤ 0 := by
  have e : x - (0 : ℝ) • v = x := by simp
  have h := lead_start (ψ := fun t x => x - t • v) hφ (continuous_extrude_motion v) hx
    (by rw [e]; exact h0) (by rw [e]; exact hd) (hasDerivAt_extrude_motion x v 0)
  simpa using h

/-- **An extrusion's end cap.** Where the solid at the end touches the extrusion's boundary,
its face does not look against the direction. -/
theorem extrude_end {φ : E → ℝ} (hφ : Continuous φ) {x : E}
    (hx : x ∈ frontier (extrude {y | φ y ≤ 0} v)) (h0 : φ (x - v) = 0) {φ' : E →L[ℝ] ℝ}
    (hd : HasFDerivAt φ φ' (x - v)) : 0 ≤ φ' v := by
  have e : x - (1 : ℝ) • v = x - v := by simp
  have h := lead_end (ψ := fun t x => x - t • v) hφ (continuous_extrude_motion v) hx
    (by rw [e]; exact h0) (by rw [e]; exact hd) (hasDerivAt_extrude_motion x v 1)
  simpa using h

end Extrude

section Prism

variable {P : Type*} [NormedAddCommGroup P] [NormedSpace ℝ P] {D : Set P} {h : ℝ}

/-- The prism of height `h` over a region `D` is the extrusion of the region, laid flat, by
`h` along the height. -/
theorem prism_eq_extrude (D : Set P) {h : ℝ} (hh : 0 ≤ h) :
    D ×ˢ Icc (0 : ℝ) h = extrude (D ×ˢ ({0} : Set ℝ)) ((0 : P), h) := by
  ext ⟨p, z⟩
  rw [mem_extrude]
  constructor
  · rintro ⟨hp, hz⟩
    have hp' : p ∈ D := hp
    have hz' : z ∈ Icc (0 : ℝ) h := hz
    rcases hh.eq_or_lt with h0 | hpos
    · have hz0 : z = 0 := le_antisymm (by rw [h0]; exact hz'.2) hz'.1
      refine ⟨0, ⟨le_refl 0, zero_le_one⟩, ?_⟩
      simp [hp', hz0]
    · refine ⟨z / h, ⟨div_nonneg hz'.1 hh, (div_le_one hpos).2 hz'.2⟩, ?_⟩
      simp [hp', div_mul_cancel₀ z hpos.ne']
  · rintro ⟨t, ht, hmem⟩
    have h1 : p - t • (0 : P) ∈ D := hmem.1
    have h2 : z - t • h = 0 := hmem.2
    rw [smul_zero, sub_zero] at h1
    rw [smul_eq_mul, sub_eq_zero] at h2
    refine ⟨h1, ?_, ?_⟩
    · rw [h2]
      exact mul_nonneg ht.1 hh
    · rw [h2]
      exact mul_le_of_le_one_left hh ht.2

omit [NormedSpace ℝ P] in
/-- **A prism's faces.** The boundary of the prism over a closed region is its two caps and
the wall over the region's boundary. -/
theorem frontier_prism (hD : IsClosed D) (hh : 0 < h) :
    frontier (D ×ˢ Icc (0 : ℝ) h) = D ×ˢ ({0, h} : Set ℝ) ∪ frontier D ×ˢ Icc (0 : ℝ) h := by
  rw [frontier_prod_eq, hD.closure_eq, closure_Icc, frontier_Icc hh.le]

omit [NormedSpace ℝ P] in
/-- **A prism between two heights.** The same for the region drawn from the height `a` to
the height `b`: an extrusion to both sides of its sketch plane. -/
theorem frontier_slab (hD : IsClosed D) {a b : ℝ} (hab : a ≤ b) :
    frontier (D ×ˢ Icc a b) = D ×ˢ ({a, b} : Set ℝ) ∪ frontier D ×ˢ Icc a b := by
  rw [frontier_prod_eq, hD.closure_eq, closure_Icc, frontier_Icc hab]

/-- The shear that carries the right prism of height one to the prism along `(a, h)`, a
direction off the base plane (`h ≠ 0`). -/
noncomputable def shear (a : P) (h : ℝ) (hh : h ≠ 0) : P × ℝ ≃ₜ P × ℝ where
  toFun q := (q.1 + q.2 • a, q.2 * h)
  invFun q := (q.1 - (q.2 / h) • a, q.2 / h)
  left_inv q := by
    refine Prod.ext ?_ ?_
    · simp [mul_div_cancel_right₀ _ hh]
    · simp [mul_div_cancel_right₀ _ hh]
  right_inv q := by
    refine Prod.ext ?_ ?_
    · simp
    · simp [div_mul_cancel₀ _ hh]
  continuous_toFun := by fun_prop
  continuous_invFun := by fun_prop

/-- The prism along a direction off the base plane is the extrusion of the base. -/
theorem shear_image_eq_extrude (D : Set P) (a : P) {h : ℝ} (hh : h ≠ 0) :
    shear a h hh '' (D ×ˢ Icc (0 : ℝ) 1) = extrude (D ×ˢ ({0} : Set ℝ)) (a, h) := by
  ext ⟨p, z⟩
  rw [mem_extrude]
  constructor
  · rintro ⟨⟨p', s⟩, ⟨hp', hs⟩, heq⟩
    have h1 : p' + s • a = p := congrArg Prod.fst heq
    have h2 : s * h = z := congrArg Prod.snd heq
    refine ⟨s, hs, ?_⟩
    refine ⟨?_, ?_⟩
    · show p - s • a ∈ D
      rw [← h1, add_sub_cancel_right]
      exact hp'
    · show z - s * h = 0
      rw [h2, sub_self]
  · rintro ⟨s, hs, hD', hz⟩
    have hD'' : p - s • a ∈ D := hD'
    have hz' : z - s * h = 0 := hz
    refine ⟨(p - s • a, s), ⟨hD'', hs⟩, Prod.ext ?_ ?_⟩
    · show p - s • a + s • a = p
      rw [sub_add_cancel]
    · show s * h = z
      linarith

/-- **The boundary of a prism along any direction off the base plane** is its two caps and
its sides, each the image of the right prism's. -/
theorem frontier_oblique_prism (hD : IsClosed D) (a : P) {h : ℝ} (hh : h ≠ 0) :
    frontier (shear a h hh '' (D ×ˢ Icc (0 : ℝ) 1)) =
      shear a h hh '' (D ×ˢ ({0, 1} : Set ℝ)) ∪
        shear a h hh '' (frontier D ×ˢ Icc (0 : ℝ) 1) := by
  rw [← (shear a h hh).image_frontier, frontier_prism hD zero_lt_one, image_union]

end Prism

section Volume

variable {P : Type*} [MeasureSpace P]

/-- **A prism's volume** is its base's area times its height. -/
theorem volume_prism (D : Set P) (h : ℝ) :
    volume (D ×ˢ Icc (0 : ℝ) h) = volume D * ENNReal.ofReal h := by
  rw [Measure.volume_eq_prod, Measure.prod_prod, Real.volume_Icc, sub_zero]

end Volume

end BRep
