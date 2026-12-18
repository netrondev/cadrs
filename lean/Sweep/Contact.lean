/-
The contact condition: where the sweep's boundary can lie.

A bare point's touching instant is where its distance out of the body is least, so within
the motion's span that distance does not change there to first order: in the body's frame
the point's velocity is square to the body's normal. At the motion's start the distance can
only grow, and at its end it can only have shrunk. These are the candidates the kernel
builds its sheets from: the faces' contacts, and the body's own faces at the two ends.
-/
module

public import Sweep.Boundary

@[expose] public section

namespace Sweep

open Set Filter Topology

/-- Within the motion's span, an instant where a point's distance out of the body is least
is a contact: the distance does not change there to first order. -/
theorem deriv_eq_zero_of_least {g : ℝ → ℝ} {a b t : ℝ} (ht : t ∈ Ioo a b)
    (hmin : ∀ s ∈ Icc a b, g t ≤ g s) : deriv g t = 0 :=
  IsLocalMin.deriv_eq_zero
    (Filter.mem_of_superset (Icc_mem_nhds ht.1 ht.2) fun s hs => hmin s hs)

/-- At the motion's start a least distance can only grow. -/
theorem deriv_nonneg_of_least_at_start {g : ℝ → ℝ} {a b g' : ℝ} (hab : a < b)
    (hmin : ∀ s ∈ Icc a b, g a ≤ g s) (hd : HasDerivWithinAt g g' (Ici a) a) : 0 ≤ g' := by
  have hs : Tendsto (slope g a) (𝓝[>] a) (𝓝 g') :=
    (hasDerivWithinAt_iff_tendsto_slope' (by simp)).mp hd.Ioi_of_Ici
  refine ge_of_tendsto hs ?_
  filter_upwards [Ioo_mem_nhdsGT hab] with s hs
  rw [slope_def_field]
  exact div_nonneg (sub_nonneg.mpr (hmin s ⟨hs.1.le, hs.2.le⟩)) (sub_nonneg.mpr hs.1.le)

/-- At the motion's end a least distance can only have shrunk. -/
theorem deriv_nonpos_of_least_at_end {g : ℝ → ℝ} {a b g' : ℝ} (hab : a < b)
    (hmin : ∀ s ∈ Icc a b, g b ≤ g s) (hd : HasDerivWithinAt g g' (Iic b) b) : g' ≤ 0 := by
  have hs : Tendsto (slope g b) (𝓝[<] b) (𝓝 g') :=
    (hasDerivWithinAt_iff_tendsto_slope' (by simp)).mp hd.Iio_of_Iic
  refine le_of_tendsto hs ?_
  filter_upwards [Ioo_mem_nhdsLT hab] with s hs
  rw [slope_def_field]
  exact div_nonpos_of_nonneg_of_nonpos (sub_nonneg.mpr (hmin s ⟨hs.1.le, hs.2.le⟩))
    (sub_nonpos.mpr hs.2.le)

/-- The contact condition in the body's frame: where the path of a point through the body's
frame is nearest the body, the body's normal there is square to the point's velocity. -/
theorem normal_velocity {F : Type*} [NormedAddCommGroup F] [NormedSpace ℝ F] {f : F → ℝ}
    {y : ℝ → F} {t : ℝ} {f' : F →L[ℝ] ℝ} {y' : F} (hf : HasFDerivAt f f' (y t))
    (hy : HasDerivAt y y' t) (hmin : IsLocalMin (f ∘ y) t) : f' y' = 0 :=
  hmin.hasDerivAt_eq_zero (hf.comp_hasDerivAt t hy)

/-! ### A contact that has folded -/

/-- Where a point's distance out of the body is at rest at zero and turning down, an instant
as near as one likes holds the point within the body. -/
theorem exists_neg_of_folded {h : ℝ → ℝ} {t : ℝ} (h0 : h t = 0) (h1 : deriv h t = 0)
    (h2 : deriv (deriv h) t < 0) (hc : ContinuousAt h t) {U : Set ℝ} (hU : U ∈ 𝓝 t) :
    ∃ s ∈ U, h s < 0 := by
  by_contra hno
  have hnn : ∀ s ∈ U, 0 ≤ h s := fun s hs => not_lt.mp fun hlt => hno ⟨s, hs, hlt⟩
  have hmax : ∀ᶠ s in 𝓝 t, h s ≤ h t := isLocalMax_of_deriv_deriv_neg h2 h1 hc
  have hzero : h =ᶠ[𝓝 t] fun _ => (0 : ℝ) := by
    filter_upwards [hmax, hU] with s hs1 hs2
    rw [h0] at hs1
    exact le_antisymm hs1 (hnn s hs2)
  have hd1 : deriv h =ᶠ[𝓝 t] fun _ => (0 : ℝ) := by
    have h := hzero.deriv
    simpa using h
  have hd2 : deriv (deriv h) t = 0 := by
    rw [hd1.deriv_eq]
    simp
  rw [hd2] at h2
  exact lt_irrefl _ h2

/-! ### At an edge of the body -/

/-- A distance that is rising through zero was below it just before. -/
theorem eventually_neg_left_of_deriv_pos {h : ℝ → ℝ} {a h' : ℝ} (hd : HasDerivAt h h' a)
    (h0 : h a = 0) (hpos : 0 < h') : ∀ᶠ s in 𝓝[<] a, h s < 0 := by
  have hs : Tendsto (slope h a) (𝓝[<] a) (𝓝 h') :=
    (hasDerivAt_iff_tendsto_slope.mp hd).mono_left
      (nhdsWithin_mono a fun s (hs : s < a) => hs.ne)
  filter_upwards [hs.eventually (lt_mem_nhds hpos), self_mem_nhdsWithin] with s hs1 hs2
  rw [slope_def_field, h0, sub_zero] at hs1
  have hsa : s - a < 0 := sub_neg.mpr hs2
  by_contra hge
  exact absurd hs1 (not_lt.mpr (div_nonpos_of_nonneg_of_nonpos (not_lt.mp hge) hsa.le))

/-- A distance that is falling through zero is below it just after. -/
theorem eventually_neg_right_of_deriv_neg {h : ℝ → ℝ} {a h' : ℝ} (hd : HasDerivAt h h' a)
    (h0 : h a = 0) (hneg : h' < 0) : ∀ᶠ s in 𝓝[>] a, h s < 0 := by
  have hs : Tendsto (slope h a) (𝓝[>] a) (𝓝 h') :=
    (hasDerivAt_iff_tendsto_slope.mp hd).mono_left
      (nhdsWithin_mono a fun s (hs : a < s) => hs.ne')
  filter_upwards [hs.eventually (gt_mem_nhds hneg), self_mem_nhdsWithin] with s hs1 hs2
  rw [slope_def_field, h0, sub_zero] at hs1
  have hsa : 0 < s - a := sub_pos.mpr hs2
  by_contra hge
  exact absurd hs1 (not_lt.mpr (div_nonneg (not_lt.mp hge) hsa.le))

/-- **A convex edge.** Near the point the body is the common part of two smooth bodies, and
it touches the point on their common edge. Where the point is bare, its distances out of
the two are not both rising and not both falling: the point's velocity through the body's
frame lies between the two faces. -/
theorem contact_convex_edge {h₁ h₂ : ℝ → ℝ} {t a b : ℝ} (h1 : HasDerivAt h₁ a t)
    (h2 : HasDerivAt h₂ b t) (z1 : h₁ t = 0) (z2 : h₂ t = 0)
    (hbare : ∀ᶠ s in 𝓝 t, 0 ≤ max (h₁ s) (h₂ s)) : min a b ≤ 0 ∧ 0 ≤ max a b := by
  constructor
  · by_contra hpos
    rw [not_le, lt_min_iff] at hpos
    have hboth := (eventually_neg_left_of_deriv_pos h1 z1 hpos.1).and
      ((eventually_neg_left_of_deriv_pos h2 z2 hpos.2).and
        (hbare.filter_mono nhdsWithin_le_nhds))
    obtain ⟨s, hs1, hs2, hs3⟩ := hboth.exists
    exact absurd hs3 (not_le.mpr (max_lt hs1 hs2))
  · by_contra hneg
    rw [not_le, max_lt_iff] at hneg
    have hboth := (eventually_neg_right_of_deriv_neg h1 z1 hneg.1).and
      ((eventually_neg_right_of_deriv_neg h2 z2 hneg.2).and
        (hbare.filter_mono nhdsWithin_le_nhds))
    obtain ⟨s, hs1, hs2, hs3⟩ := hboth.exists
    exact absurd hs3 (not_le.mpr (max_lt hs1 hs2))

/-- **A hollow edge.** Near the point the body is the union of two smooth bodies, and it
touches the point on their common edge. Where the point is bare, both faces are in contact
there: a hollow edge sweeps no boundary of its own. -/
theorem contact_hollow_edge {h₁ h₂ : ℝ → ℝ} {t a b : ℝ} (h1 : HasDerivAt h₁ a t)
    (h2 : HasDerivAt h₂ b t) (z1 : h₁ t = 0) (z2 : h₂ t = 0)
    (hbare : ∀ᶠ s in 𝓝 t, 0 ≤ min (h₁ s) (h₂ s)) : a = 0 ∧ b = 0 := by
  have m1 : IsLocalMin h₁ t := by
    change ∀ᶠ s in 𝓝 t, h₁ t ≤ h₁ s
    filter_upwards [hbare] with s hs
    rw [z1]
    exact (le_min_iff.mp hs).1
  have m2 : IsLocalMin h₂ t := by
    change ∀ᶠ s in 𝓝 t, h₂ t ≤ h₂ s
    filter_upwards [hbare] with s hs
    rw [z2]
    exact (le_min_iff.mp hs).2
  exact ⟨m1.hasDerivAt_eq_zero h1, m2.hasDerivAt_eq_zero h2⟩

variable {E : Type*}

/-- **A folded contact is buried.** A contact within the motion's span at which the point's
distance out of the body is turning down is not on the sweep's boundary: the body holds the
point within itself at an instant close by. -/
theorem buried_of_folded {g : E → ℝ → ℝ} {a b : ℝ} {x : E} {t : ℝ} (ht : t ∈ Ioo a b)
    (h0 : g x t = 0) (h1 : deriv (g x) t = 0) (h2 : deriv (deriv (g x)) t < 0)
    (hc : ContinuousAt (g x) t) : x ∈ buried fun x (t : Icc a b) => g x t := by
  obtain ⟨s, hs, hneg⟩ := exists_neg_of_folded h0 h1 h2 hc (Icc_mem_nhds ht.1 ht.2)
  exact ⟨⟨s, hs⟩, hneg⟩

/-- Every point of the skin of a sweep through `[a, b]` is touched at an instant of the
span, and if that instant is within the span it is a contact. -/
theorem contact_of_skin {g : E → ℝ → ℝ} {a b : ℝ} {x : E}
    (hx : x ∈ skin fun x (t : Icc a b) => g x t) :
    ∃ t ∈ Icc a b, g x t = 0 ∧ (∀ s ∈ Icc a b, 0 ≤ g x s) ∧
      (t ∈ Ioo a b → deriv (g x) t = 0) := by
  obtain ⟨hb, t, ht⟩ := hx
  have hall : ∀ s ∈ Icc a b, 0 ≤ g x s := fun s hs => hb ⟨s, hs⟩
  exact ⟨t, t.2, ht, hall, fun hin =>
    deriv_eq_zero_of_least hin fun s hs => by simpa [ht] using hall s hs⟩

/-- On a crease two instants within the span are both contacts: the four equations a
crease's trace solves, in the point and its two instants. -/
theorem contacts_of_crease {g : E → ℝ → ℝ} {a b : ℝ} {x : E}
    (hx : x ∈ crease fun x (t : Icc a b) => g x t) :
    ∃ s ∈ Icc a b, ∃ t ∈ Icc a b, s ≠ t ∧ g x s = 0 ∧ g x t = 0 ∧
      (s ∈ Ioo a b → deriv (g x) s = 0) ∧ (t ∈ Ioo a b → deriv (g x) t = 0) := by
  obtain ⟨hb, s, t, hne, hs, ht⟩ := hx
  have hall : ∀ u ∈ Icc a b, 0 ≤ g x u := fun u hu => hb ⟨u, hu⟩
  refine ⟨s, s.2, t, t.2, fun h => hne (Subtype.ext h), hs, ht, fun hin => ?_, fun hin => ?_⟩
  · exact deriv_eq_zero_of_least hin fun u hu => by simpa [hs] using hall u hu
  · exact deriv_eq_zero_of_least hin fun u hu => by simpa [ht] using hall u hu

/-- **A face touches a point once while its lead there keeps rising** (or falling): where the
lead changes by at least `m` times the time gone, two instants it is zero at are one. -/
theorem root_unique {l : ℝ → ℝ} {m : ℝ} (hm : 0 < m) {s : Set ℝ}
    (hl : ∀ x ∈ s, ∀ y ∈ s, m * |x - y| ≤ |l x - l y|) {t u : ℝ} (ht : t ∈ s) (hu : u ∈ s)
    (h : l t = 0) (h' : l u = 0) : t = u := by
  have := hl t ht u hu
  rw [h, h', sub_zero, abs_zero] at this
  have : |t - u| ≤ 0 := by
    by_contra hn
    exact absurd this (not_le.2 (mul_pos hm (not_le.1 hn)))
  exact sub_eq_zero.1 (abs_eq_zero.1 (le_antisymm this (abs_nonneg _)))

/-- **How far from it another face's instant is**: one at which that face's lead, within `d` of
this one's, is zero. Two curves that end at one corner of a contact, each by its own face's
lead, end no farther apart than the sum of theirs. -/
theorem root_near {l k : ℝ → ℝ} {m d : ℝ} (hm : 0 < m) {s : Set ℝ}
    (hl : ∀ x ∈ s, ∀ y ∈ s, m * |x - y| ≤ |l x - l y|) {t u : ℝ} (ht : t ∈ s) (hu : u ∈ s)
    (h : l t = 0) (h' : k u = 0) (hd : |l u - k u| ≤ d) : |t - u| ≤ d / m := by
  have := hl t ht u hu
  rw [h, zero_sub, abs_neg] at this
  rw [h', sub_zero] at hd
  rw [le_div_iff₀ hm, mul_comm]
  exact this.trans hd

end Sweep
