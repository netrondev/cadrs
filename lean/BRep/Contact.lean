/-
A sweep over the instants `[0, 1]`: the conditions a point of its boundary meets at the
instant the moving solid touches it. First order (the contact condition, with its one-sided
forms at the motion's two ends), second order (the contact has not folded), and the rule at
an edge of the solid.
-/
import BRep.Trim

namespace BRep

open Set Topology Filter

variable {X : Type*} [TopologicalSpace X] {G : X → ℝ → ℝ}

/-- The sweep over the instants `[0, 1]` of the solids `{x | G x t ≤ 0}`. -/
def sweptI (G : X → ℝ → ℝ) : Set X := {x | ∃ t ∈ Icc (0 : ℝ) 1, G x t ≤ 0}

/-- The family of a sweep, over the compact interval of its instants. -/
def onInterval (G : X → ℝ → ℝ) : X → Icc (0 : ℝ) 1 → ℝ := fun x t => G x t

omit [TopologicalSpace X] in
theorem sweptI_eq_swept (G : X → ℝ → ℝ) : sweptI G = swept (onInterval G) := by
  ext x
  constructor
  · rintro ⟨t, ht, h⟩
    exact ⟨⟨t, ht⟩, h⟩
  · rintro ⟨⟨t, ht⟩, h⟩
    exact ⟨t, ht, h⟩

theorem continuous_onInterval (hG : Continuous (Function.uncurry G)) :
    Continuous (Function.uncurry (onInterval G)) :=
  hG.comp (continuous_fst.prodMk (continuous_subtype_val.comp continuous_snd))

theorem isClosed_sweptI (hG : Continuous (Function.uncurry G)) : IsClosed (sweptI G) := by
  rw [sweptI_eq_swept]
  exact isClosed_swept (continuous_onInterval hG)

/-- At a point of the sweep's boundary the solid holds the point strictly inside at no
instant. -/
theorem frontier_sweptI_nonneg (hG : Continuous (Function.uncurry G)) {x : X}
    (hx : x ∈ frontier (sweptI G)) : ∀ t ∈ Icc (0 : ℝ) 1, 0 ≤ G x t := by
  rw [sweptI_eq_swept] at hx
  intro t ht
  exact (frontier_swept_subset_shell (continuous_onInterval hG) hx).1 ⟨t, ht⟩

/-- At a point of the sweep's boundary the solid touches the point at some instant. -/
theorem frontier_sweptI_exists_zero (hG : Continuous (Function.uncurry G)) {x : X}
    (hx : x ∈ frontier (sweptI G)) : ∃ t ∈ Icc (0 : ℝ) 1, G x t = 0 := by
  rw [sweptI_eq_swept] at hx
  obtain ⟨⟨t, ht⟩, h⟩ := (frontier_swept_subset_shell (continuous_onInterval hG) hx).2
  exact ⟨t, ht, h⟩

/-! ### One-sided derivatives at a least value -/

/-- A function that is least at `a` among the points just after `a` does not fall there. -/
theorem deriv_nonneg_of_min_right {h : ℝ → ℝ} {a h' : ℝ} (hd : HasDerivAt h h' a)
    (hmin : ∀ᶠ s in 𝓝[>] a, h a ≤ h s) : 0 ≤ h' := by
  have hs : Tendsto (slope h a) (𝓝[>] a) (𝓝 h') :=
    (hasDerivAt_iff_tendsto_slope.1 hd).mono_left
      (nhdsWithin_mono a fun s (hs : a < s) => hs.ne')
  refine ge_of_tendsto hs ?_
  filter_upwards [hmin, self_mem_nhdsWithin] with s hs1 hs2
  rw [slope_def_field]
  exact div_nonneg (sub_nonneg.2 hs1) (sub_nonneg.2 (le_of_lt hs2))

/-- A function that is least at `a` among the points just before `a` does not rise there. -/
theorem deriv_nonpos_of_min_left {h : ℝ → ℝ} {a h' : ℝ} (hd : HasDerivAt h h' a)
    (hmin : ∀ᶠ s in 𝓝[<] a, h a ≤ h s) : h' ≤ 0 := by
  have hs : Tendsto (slope h a) (𝓝[<] a) (𝓝 h') :=
    (hasDerivAt_iff_tendsto_slope.1 hd).mono_left
      (nhdsWithin_mono a fun s (hs : s < a) => hs.ne)
  refine le_of_tendsto hs ?_
  filter_upwards [hmin, self_mem_nhdsWithin] with s hs1 hs2
  rw [slope_def_field]
  exact div_nonpos_iff.2 (Or.inl ⟨sub_nonneg.2 hs1, sub_nonpos.2 (le_of_lt hs2)⟩)

/-- A function with a positive derivative at a zero is negative just before it. -/
theorem eventually_neg_left_of_deriv_pos {h : ℝ → ℝ} {a h' : ℝ} (hd : HasDerivAt h h' a)
    (h0 : h a = 0) (hpos : 0 < h') : ∀ᶠ s in 𝓝[<] a, h s < 0 := by
  have hs : Tendsto (slope h a) (𝓝[<] a) (𝓝 h') :=
    (hasDerivAt_iff_tendsto_slope.1 hd).mono_left
      (nhdsWithin_mono a fun s (hs : s < a) => hs.ne)
  filter_upwards [hs.eventually (lt_mem_nhds hpos), self_mem_nhdsWithin] with s hs1 hs2
  rw [slope_def_field, h0, sub_zero] at hs1
  rcases div_pos_iff.1 hs1 with ⟨-, h2⟩ | ⟨h1, -⟩
  · exact absurd h2 (not_lt.2 (sub_nonpos.2 (le_of_lt hs2)))
  · exact h1

/-- A function with a negative derivative at a zero is negative just after it. -/
theorem eventually_neg_right_of_deriv_neg {h : ℝ → ℝ} {a h' : ℝ} (hd : HasDerivAt h h' a)
    (h0 : h a = 0) (hneg : h' < 0) : ∀ᶠ s in 𝓝[>] a, h s < 0 := by
  have hs : Tendsto (slope h a) (𝓝[>] a) (𝓝 h') :=
    (hasDerivAt_iff_tendsto_slope.1 hd).mono_left
      (nhdsWithin_mono a fun s (hs : a < s) => hs.ne')
  filter_upwards [hs.eventually (gt_mem_nhds hneg), self_mem_nhdsWithin] with s hs1 hs2
  rw [slope_def_field, h0, sub_zero] at hs1
  have hsa : (0 : ℝ) < s - a := sub_pos.2 (show a < s from hs2)
  rcases div_neg_iff.1 hs1 with ⟨-, h2⟩ | ⟨h1, -⟩
  · exact absurd h2 (not_lt.2 hsa.le)
  · exact h1

/-! ### A function that is nowhere negative on `[0, 1]`, at a zero -/

/-- A function nowhere negative on `[0, 1]` has derivative zero at a zero within. -/
theorem deriv_eq_zero_of_nonneg {g : ℝ → ℝ} (hnn : ∀ s ∈ Icc (0 : ℝ) 1, 0 ≤ g s) {t : ℝ}
    (ht : t ∈ Ioo (0 : ℝ) 1) (h0 : g t = 0) {g' : ℝ} (hd : HasDerivAt g g' t) : g' = 0 := by
  have hmin : IsLocalMin g t := by
    change ∀ᶠ s in 𝓝 t, g t ≤ g s
    filter_upwards [Ioo_mem_nhds ht.1 ht.2] with s hs
    rw [h0]
    exact hnn s ⟨hs.1.le, hs.2.le⟩
  exact hmin.hasDerivAt_eq_zero hd

/-- A function nowhere negative on `[0, 1]` does not fall at a zero at `0`. -/
theorem deriv_nonneg_of_nonneg_start {g : ℝ → ℝ} (hnn : ∀ s ∈ Icc (0 : ℝ) 1, 0 ≤ g s)
    (h0 : g 0 = 0) {g' : ℝ} (hd : HasDerivAt g g' 0) : 0 ≤ g' := by
  refine deriv_nonneg_of_min_right hd ?_
  filter_upwards [Ioo_mem_nhdsGT (zero_lt_one : (0 : ℝ) < 1)] with s hs
  rw [h0]
  exact hnn s ⟨hs.1.le, hs.2.le⟩

/-- A function nowhere negative on `[0, 1]` does not rise at a zero at `1`. -/
theorem deriv_nonpos_of_nonneg_end {g : ℝ → ℝ} (hnn : ∀ s ∈ Icc (0 : ℝ) 1, 0 ≤ g s)
    (h0 : g 1 = 0) {g' : ℝ} (hd : HasDerivAt g g' 1) : g' ≤ 0 := by
  refine deriv_nonpos_of_min_left hd ?_
  filter_upwards [Ioo_mem_nhdsLT (zero_lt_one : (0 : ℝ) < 1)] with s hs
  rw [h0]
  exact hnn s ⟨hs.1.le, hs.2.le⟩

/-- A function nowhere negative on `[0, 1]` has second derivative not negative at a zero
within. -/
theorem deriv2_nonneg_of_nonneg {g : ℝ → ℝ} (hnn : ∀ s ∈ Icc (0 : ℝ) 1, 0 ≤ g s) {t : ℝ}
    (ht : t ∈ Ioo (0 : ℝ) 1) (h0 : g t = 0) (hcont : ContinuousAt g t) :
    0 ≤ deriv (deriv g) t := by
  have hmin : IsLocalMin g t := by
    change ∀ᶠ s in 𝓝 t, g t ≤ g s
    filter_upwards [Ioo_mem_nhds ht.1 ht.2] with s hs
    rw [h0]
    exact hnn s ⟨hs.1.le, hs.2.le⟩
  by_contra hneg
  rw [not_le] at hneg
  have hmax : IsLocalMax g t := isLocalMax_of_deriv_deriv_neg hneg hmin.deriv_eq_zero hcont
  have hzero : g =ᶠ[𝓝 t] fun _ => (0 : ℝ) := by
    have hmin' : ∀ᶠ s in 𝓝 t, g t ≤ g s := hmin
    have hmax' : ∀ᶠ s in 𝓝 t, g s ≤ g t := hmax
    filter_upwards [hmin', hmax'] with s h1 h2
    rw [h0] at h1 h2
    exact le_antisymm h2 h1
  have hd1 : deriv g =ᶠ[𝓝 t] fun _ => (0 : ℝ) := by
    have h := hzero.deriv
    simpa using h
  have hd2 : deriv (deriv g) t = 0 := by
    rw [hd1.deriv_eq]
    simp
  rw [hd2] at hneg
  exact lt_irrefl _ hneg

/-! ### The contact condition -/

/-- The contact condition at a point and an instant: the solid touches the point then.
Within the motion its distance from the point is level in time and the distance's second
derivative in time is not negative; at the start the distance is not falling; at the end it
is not rising. -/
def ContactAt (G : X → ℝ → ℝ) (x : X) (t : ℝ) : Prop :=
  G x t = 0 ∧ (t ∈ Ioo (0 : ℝ) 1 → deriv (G x) t = 0 ∧ 0 ≤ deriv (deriv (G x)) t) ∧
    (t = 0 → 0 ≤ deriv (G x) t) ∧ (t = 1 → deriv (G x) t ≤ 0)

/-- The candidate sheets of a sweep: the points that meet the contact condition at some
instant. -/
def contactSet (G : X → ℝ → ℝ) : Set X := {x | ∃ t ∈ Icc (0 : ℝ) 1, ContactAt G x t}

/-- The crossings of the candidate sheets: the points that meet the contact condition at two
instants. A sheet that crosses itself is counted. -/
def crossingSet (G : X → ℝ → ℝ) : Set X :=
  {x | ∃ t ∈ Icc (0 : ℝ) 1, ∃ s ∈ Icc (0 : ℝ) 1, t ≠ s ∧ ContactAt G x t ∧ ContactAt G x s}

/-- The folds of the candidate sheets: the contacts within the motion at which the second
derivative in time of the solid's distance is zero. -/
def foldSet (G : X → ℝ → ℝ) : Set X :=
  {x | ∃ t ∈ Ioo (0 : ℝ) 1, ContactAt G x t ∧ deriv (deriv (G x)) t = 0}

/-- The rims of the caps: the contacts at the motion's start or end at which the solid's
distance is level in time, where a cap meets a sheet of the envelope. -/
def rimSet (G : X → ℝ → ℝ) : Set X :=
  {x | (ContactAt G x 0 ∧ deriv (G x) 0 = 0) ∨ (ContactAt G x 1 ∧ deriv (G x) 1 = 0)}

omit [TopologicalSpace X] in
/-- Where the solid holds a point strictly inside at no instant, every instant it touches
the point meets the contact condition. -/
theorem contactAt_of_nonneg (hdiff : ∀ x t, DifferentiableAt ℝ (G x) t) {x : X}
    (hnn : ∀ s ∈ Icc (0 : ℝ) 1, 0 ≤ G x s) {t : ℝ} (h0 : G x t = 0) : ContactAt G x t := by
  refine ⟨h0, fun hin => ?_, fun h => ?_, fun h => ?_⟩
  · exact ⟨deriv_eq_zero_of_nonneg hnn hin h0 (hdiff x t).hasDerivAt,
      deriv2_nonneg_of_nonneg hnn hin h0 (hdiff x t).continuousAt⟩
  · subst h
    exact deriv_nonneg_of_nonneg_start hnn h0 (hdiff x 0).hasDerivAt
  · subst h
    exact deriv_nonpos_of_nonneg_end hnn h0 (hdiff x 1).hasDerivAt

omit [TopologicalSpace X] in
/-- Every point of the shell is on a candidate sheet. -/
theorem shell_subset_contactSet (hdiff : ∀ x t, DifferentiableAt ℝ (G x) t) :
    shell (onInterval G) ⊆ contactSet G := by
  rintro x ⟨hnn', ⟨t, ht⟩, h0⟩
  exact ⟨t, ht, contactAt_of_nonneg hdiff (fun s hs => hnn' ⟨s, hs⟩) h0⟩

omit [TopologicalSpace X] in
/-- **Every crease is a crossing of candidate sheets.** -/
theorem crease_subset_crossingSet (hdiff : ∀ x t, DifferentiableAt ℝ (G x) t) {x : X}
    {τ : Icc (0 : ℝ) 1} (hτ : G x τ = 0) (h : Crease (onInterval G) τ x) :
    x ∈ crossingSet G := by
  obtain ⟨hnn', ⟨t, ht⟩, hne, h0⟩ := h
  have hnn : ∀ s ∈ Icc (0 : ℝ) 1, 0 ≤ G x s := fun s hs => hnn' ⟨s, hs⟩
  refine ⟨t, ht, τ, τ.2, fun heq => hne (Subtype.ext heq), ?_, ?_⟩
  · exact contactAt_of_nonneg hdiff hnn h0
  · exact contactAt_of_nonneg hdiff hnn hτ

/-- **The contact condition.** Where the solid touches a point of the sweep's boundary at an
instant within the motion, the solid's distance from the point is not changing. -/
theorem contact_interior (hG : Continuous (Function.uncurry G)) {x : X}
    (hx : x ∈ frontier (sweptI G)) {t : ℝ} (ht : t ∈ Ioo (0 : ℝ) 1) (h0 : G x t = 0)
    {g' : ℝ} (hd : HasDerivAt (G x) g' t) : g' = 0 :=
  deriv_eq_zero_of_nonneg (frontier_sweptI_nonneg hG hx) ht h0 hd

/-- At the motion's start the solid is not coming toward a point of the sweep's boundary
that it touches. -/
theorem contact_start (hG : Continuous (Function.uncurry G)) {x : X}
    (hx : x ∈ frontier (sweptI G)) (h0 : G x 0 = 0) {g' : ℝ} (hd : HasDerivAt (G x) g' 0) :
    0 ≤ g' :=
  deriv_nonneg_of_nonneg_start (frontier_sweptI_nonneg hG hx) h0 hd

/-- At the motion's end the solid is not going away from a point of the sweep's boundary
that it touches. -/
theorem contact_end (hG : Continuous (Function.uncurry G)) {x : X}
    (hx : x ∈ frontier (sweptI G)) (h0 : G x 1 = 0) {g' : ℝ} (hd : HasDerivAt (G x) g' 1) :
    g' ≤ 0 :=
  deriv_nonpos_of_nonneg_end (frontier_sweptI_nonneg hG hx) h0 hd

/-- **The candidates are complete.** Every point of the sweep's boundary is on a candidate
sheet. -/
theorem frontier_sweptI_subset_contactSet (hG : Continuous (Function.uncurry G))
    (hdiff : ∀ x t, DifferentiableAt ℝ (G x) t) : frontier (sweptI G) ⊆ contactSet G := by
  intro x hx
  rw [sweptI_eq_swept] at hx
  exact shell_subset_contactSet hdiff
    (frontier_swept_subset_shell (continuous_onInterval hG) hx)

/-- **A contact on the boundary has not folded.** Where the solid touches a point of the
sweep's boundary at an instant within the motion, the second derivative in time of its
distance from the point is not negative. -/
theorem exposure_nonneg (hG : Continuous (Function.uncurry G)) {x : X}
    (hx : x ∈ frontier (sweptI G)) {t : ℝ} (ht : t ∈ Ioo (0 : ℝ) 1) (h0 : G x t = 0) :
    0 ≤ deriv (deriv (G x)) t :=
  deriv2_nonneg_of_nonneg (frontier_sweptI_nonneg hG hx) ht h0
    (hG.comp (continuous_const.prodMk continuous_id)).continuousAt

omit [TopologicalSpace X] in
/-- A point is outside the sweep exactly when the solid is strictly away from it at every
instant. -/
theorem notMem_sweptI_iff {x : X} : x ∉ sweptI G ↔ ∀ t ∈ Icc (0 : ℝ) 1, 0 < G x t := by
  constructor
  · intro h t ht
    exact not_le.1 fun hle => h ⟨t, ht, hle⟩
  · rintro h ⟨t, ht, hle⟩
    exact absurd (h t ht) (not_lt.2 hle)

/-! ### At an edge of the solid -/

/-- **A convex edge.** Where the solid is, near the point, the common part of two smooth
solids, and it touches a point of a sweep's boundary on their common edge, the two faces'
distances from the point are not both rising and not both falling. -/
theorem contact_convex_edge {h₁ h₂ : ℝ → ℝ} {t a b : ℝ} (h1 : HasDerivAt h₁ a t)
    (h2 : HasDerivAt h₂ b t) (z1 : h₁ t = 0) (z2 : h₂ t = 0)
    (hmin : ∀ᶠ s in 𝓝 t, 0 ≤ max (h₁ s) (h₂ s)) : min a b ≤ 0 ∧ 0 ≤ max a b := by
  constructor
  · by_contra hpos
    rw [not_le, lt_min_iff] at hpos
    have hboth := (eventually_neg_left_of_deriv_pos h1 z1 hpos.1).and
      ((eventually_neg_left_of_deriv_pos h2 z2 hpos.2).and
        (hmin.filter_mono nhdsWithin_le_nhds))
    obtain ⟨s, hs1, hs2, hs3⟩ := hboth.exists
    exact absurd hs3 (not_le.2 (max_lt hs1 hs2))
  · by_contra hneg
    rw [not_le, max_lt_iff] at hneg
    have hboth := (eventually_neg_right_of_deriv_neg h1 z1 hneg.1).and
      ((eventually_neg_right_of_deriv_neg h2 z2 hneg.2).and
        (hmin.filter_mono nhdsWithin_le_nhds))
    obtain ⟨s, hs1, hs2, hs3⟩ := hboth.exists
    exact absurd hs3 (not_le.2 (max_lt hs1 hs2))

/-- **A concave edge.** Where the solid is, near the point, the union of two smooth solids,
and it touches a point of a sweep's boundary on their common edge, both faces meet the
contact condition there. -/
theorem contact_concave_edge {h₁ h₂ : ℝ → ℝ} {t a b : ℝ} (h1 : HasDerivAt h₁ a t)
    (h2 : HasDerivAt h₂ b t) (z1 : h₁ t = 0) (z2 : h₂ t = 0)
    (hmin : ∀ᶠ s in 𝓝 t, 0 ≤ min (h₁ s) (h₂ s)) : a = 0 ∧ b = 0 := by
  have m1 : IsLocalMin h₁ t := by
    change ∀ᶠ s in 𝓝 t, h₁ t ≤ h₁ s
    filter_upwards [hmin] with s hs
    rw [z1]
    exact (le_min_iff.1 hs).1
  have m2 : IsLocalMin h₂ t := by
    change ∀ᶠ s in 𝓝 t, h₂ t ≤ h₂ s
    filter_upwards [hmin] with s hs
    rw [z2]
    exact (le_min_iff.1 hs).2
  exact ⟨m1.hasDerivAt_eq_zero h1, m2.hasDerivAt_eq_zero h2⟩

end BRep
