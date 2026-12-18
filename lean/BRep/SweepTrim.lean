/-
The trim of a sweep over the instants `[0, 1]`, in terms a kernel can check: the candidate
sheets are the contact set, a contact that is convex in time has not folded, and a piece is
kept exactly when its witness is strictly out of the solid at every instant.
-/
import BRep.Trim
import BRep.Contact

namespace BRep

open Set Topology Filter

/-- A function on an open interval whose second derivative is nowhere negative is least
where its derivative is zero. -/
theorem le_of_deriv_eq_zero_of_deriv2_nonneg {f : ℝ → ℝ} {a b τ : ℝ} (hτ : τ ∈ Ioo a b)
    (hf : DifferentiableOn ℝ f (Ioo a b)) (hf' : DifferentiableOn ℝ (deriv f) (Ioo a b))
    (h2 : ∀ t ∈ Ioo a b, 0 ≤ deriv (deriv f) t) (h1 : deriv f τ = 0) {t : ℝ}
    (ht : t ∈ Ioo a b) : f τ ≤ f t := by
  have hmono : MonotoneOn (deriv f) (Ioo a b) :=
    monotoneOn_of_deriv_nonneg (convex_Ioo a b) hf'.continuousOn
      (by rw [interior_Ioo]; exact hf') (by rw [interior_Ioo]; exact h2)
  rcases le_total τ t with hle | hle
  · have hsub : Icc τ t ⊆ Ioo a b := fun s hs =>
      ⟨lt_of_lt_of_le hτ.1 hs.1, lt_of_le_of_lt hs.2 ht.2⟩
    have hm : MonotoneOn f (Icc τ t) :=
      monotoneOn_of_deriv_nonneg (convex_Icc τ t) (hf.continuousOn.mono hsub)
        (by rw [interior_Icc]; exact hf.mono (Ioo_subset_Icc_self.trans hsub))
        (by
          rw [interior_Icc]
          intro s hs
          have h := hmono hτ (hsub (Ioo_subset_Icc_self hs)) hs.1.le
          rwa [h1] at h)
    exact hm (left_mem_Icc.2 hle) (right_mem_Icc.2 hle) hle
  · have hsub : Icc t τ ⊆ Ioo a b := fun s hs =>
      ⟨lt_of_lt_of_le ht.1 hs.1, lt_of_le_of_lt hs.2 hτ.2⟩
    have hm : AntitoneOn f (Icc t τ) :=
      antitoneOn_of_deriv_nonpos (convex_Icc t τ) (hf.continuousOn.mono hsub)
        (by rw [interior_Icc]; exact hf.mono (Ioo_subset_Icc_self.trans hsub))
        (by
          rw [interior_Icc]
          intro s hs
          have h := hmono (hsub (Ioo_subset_Icc_self hs)) hτ hs.2.le
          rwa [h1] at h)
    exact hm (left_mem_Icc.2 hle) (right_mem_Icc.2 hle) hle

section General

variable {X : Type*} [TopologicalSpace X] {G : X → ℝ → ℝ}

/-- **A contact that is convex in time has not folded.** Along `P` near `x`, every point has
an instant in a window about `t₀` at which its distance from the solid is level and not
negative, and through the window the distance's second derivative in time is not negative.
Then no instant in the window holds a point of `P` near `x` strictly inside.
With `P` a piece of a sheet the level instant is the piece's own, where the distance is
zero. With `P` a collar it is the instant the solid comes nearest the collar's point, where
the distance is positive. -/
theorem unfolded_of_convex {P : Set X} {x : X} {t₀ : Icc (0 : ℝ) 1} {a b : ℝ}
    (hab : (t₀ : ℝ) ∈ Ioo a b)
    (hconv : ∀ᶠ y in 𝓝[P] x, ∃ τ ∈ Ioo a b, 0 ≤ G y τ ∧ deriv (G y) τ = 0 ∧
      DifferentiableOn ℝ (G y) (Ioo a b) ∧ DifferentiableOn ℝ (deriv (G y)) (Ioo a b) ∧
      ∀ t ∈ Ioo a b, 0 ≤ deriv (deriv (G y)) t) :
    Unfolded (onInterval G) P t₀ x := by
  refine ⟨{t : Icc (0 : ℝ) 1 | (t : ℝ) ∈ Ioo a b}, ?_, ?_⟩
  · exact (isOpen_Ioo.preimage continuous_subtype_val).mem_nhds hab
  · filter_upwards [hconv] with y hy t ht
    obtain ⟨τ, hτ, h0, h1, hf, hf', h2⟩ := hy
    exact le_trans h0 (le_of_deriv_eq_zero_of_deriv2_nonneg hτ hf hf' h2 h1 ht)

/-- **A contact with positive exposure has not folded.** Along a piece `P` whose points
have their contacts at instants `τ` that vary continuously, at a point where the second
derivative in time of the solid's distance is positive, the contact has not folded. -/
theorem unfolded_of_exposure_pos {P : Set X} {x : X} {τ : X → Icc (0 : ℝ) 1}
    (hτ : ContinuousWithinAt τ P x)
    (hlevel : ∀ᶠ y in 𝓝[P] x, 0 ≤ G y (τ y) ∧ deriv (G y) (τ y) = 0)
    (hd1 : ∀ y t, DifferentiableAt ℝ (G y) t)
    (hd2 : ∀ y t, DifferentiableAt ℝ (deriv (G y)) t)
    (hc2 : ContinuousAt (fun p : X × ℝ => deriv (deriv (G p.1)) p.2) (x, (τ x : ℝ)))
    (hpos : 0 < deriv (deriv (G x)) (τ x)) : Unfolded (onInterval G) P (τ x) x := by
  have hev : ∀ᶠ p in 𝓝 (x, (τ x : ℝ)), 0 < deriv (deriv (G p.1)) p.2 :=
    Filter.Tendsto.eventually (p := fun r => 0 < r) hc2 (lt_mem_nhds hpos)
  obtain ⟨U, hU, V, hV, hUV⟩ := mem_nhds_prod_iff.1 hev
  obtain ⟨a, b, hab, hVab⟩ := mem_nhds_iff_exists_Ioo_subset.1 hV
  refine unfolded_of_convex (a := a) (b := b) hab ?_
  have hτ' : ContinuousWithinAt (fun y => (τ y : ℝ)) P x :=
    continuous_subtype_val.continuousAt.comp_continuousWithinAt hτ
  have h1 : ∀ᶠ y in 𝓝[P] x, (τ y : ℝ) ∈ Ioo a b :=
    Filter.Tendsto.eventually_mem hτ' (Ioo_mem_nhds hab.1 hab.2)
  have h2 : ∀ᶠ y in 𝓝[P] x, y ∈ U := mem_nhdsWithin_of_mem_nhds hU
  filter_upwards [h1, h2, hlevel] with y hy1 hy2 hy3
  exact ⟨τ y, hy1, hy3.1, hy3.2, fun t _ => (hd1 y t).differentiableWithinAt,
    fun t _ => (hd2 y t).differentiableWithinAt,
    fun t ht => (show 0 < deriv (deriv (G y)) t from hUV (mk_mem_prod hy2 (hVab ht))).le⟩

/-- A cap at the motion's start has not folded where the solid's distance does not fall
through the first instants. -/
theorem unfolded_start_of_monotone {P : Set X} {x : X} {ε : ℝ} (hε : 0 < ε)
    (hmono : ∀ᶠ y in 𝓝[P] x, 0 ≤ G y 0 ∧ MonotoneOn (G y) (Icc 0 ε)) :
    Unfolded (onInterval G) P ⟨0, left_mem_Icc.2 zero_le_one⟩ x := by
  refine ⟨{t : Icc (0 : ℝ) 1 | (t : ℝ) < ε}, ?_, ?_⟩
  · exact (isOpen_lt continuous_subtype_val continuous_const).mem_nhds hε
  · filter_upwards [hmono] with y hy t ht
    exact le_trans hy.1 (hy.2 (left_mem_Icc.2 hε.le) ⟨t.2.1, le_of_lt ht⟩ t.2.1)

/-- A cap at the motion's end has not folded where the solid's distance does not rise
through the last instants. -/
theorem unfolded_end_of_antitone {P : Set X} {x : X} {ε : ℝ} (hε : 0 < ε)
    (hanti : ∀ᶠ y in 𝓝[P] x, 0 ≤ G y 1 ∧ AntitoneOn (G y) (Icc (1 - ε) 1)) :
    Unfolded (onInterval G) P ⟨1, right_mem_Icc.2 zero_le_one⟩ x := by
  refine ⟨{t : Icc (0 : ℝ) 1 | 1 - ε < (t : ℝ)}, ?_, ?_⟩
  · exact (isOpen_lt continuous_const continuous_subtype_val).mem_nhds
      (show (1 : ℝ) - ε < 1 by linarith)
  · filter_upwards [hanti] with y hy t ht
    exact le_trans hy.1
      (hy.2 ⟨le_of_lt ht, t.2.2⟩ (right_mem_Icc.2 (by linarith)) t.2.2)

/-- **A cap at the start that the solid is leaving has not folded.** Along a piece whose
points have their contacts at instants `τ` that vary continuously, at a point of the start
cap where the solid's distance is rising. -/
theorem unfolded_start_of_deriv_pos {P : Set X} {x : X} {τ : X → Icc (0 : ℝ) 1}
    (hτ : ContinuousWithinAt τ P x) (hτx : (τ x : ℝ) = 0)
    (hcontact : ∀ y ∈ P, ContactAt G y (τ y))
    (hd1 : ∀ y t, DifferentiableAt ℝ (G y) t)
    (hc1 : ContinuousAt (fun p : X × ℝ => deriv (G p.1) p.2) (x, 0))
    (hpos : 0 < deriv (G x) 0) : Unfolded (onInterval G) P (τ x) x := by
  have hτx' : τ x = ⟨0, left_mem_Icc.2 zero_le_one⟩ := Subtype.ext hτx
  rw [hτx']
  have hev : ∀ᶠ p in 𝓝 (x, (0 : ℝ)), 0 < deriv (G p.1) p.2 :=
    Filter.Tendsto.eventually (p := fun r => 0 < r) hc1 (lt_mem_nhds hpos)
  obtain ⟨U, hU, V, hV, hUV⟩ := mem_nhds_prod_iff.1 hev
  obtain ⟨a, b, hab, hVab⟩ := mem_nhds_iff_exists_Ioo_subset.1 hV
  have hε : 0 < min (b / 2) (1 / 2) := lt_min (half_pos hab.2) (by norm_num)
  have hεb : min (b / 2) (1 / 2) < b := lt_of_le_of_lt (min_le_left _ _) (half_lt_self hab.2)
  have hε1 : min (b / 2) (1 / 2) < 1 := lt_of_le_of_lt (min_le_right _ _) (by norm_num)
  refine unfolded_start_of_monotone hε ?_
  have hτ' : ContinuousWithinAt (fun y => (τ y : ℝ)) P x :=
    continuous_subtype_val.continuousAt.comp_continuousWithinAt hτ
  have hnh : ∀ᶠ s in 𝓝 (τ x : ℝ), s < min (b / 2) (1 / 2) := by
    rw [hτx]
    exact gt_mem_nhds hε
  have h1 : ∀ᶠ y in 𝓝[P] x, (τ y : ℝ) < min (b / 2) (1 / 2) :=
    Filter.Tendsto.eventually (p := fun s => s < min (b / 2) (1 / 2)) hτ' hnh
  have h2 : ∀ᶠ y in 𝓝[P] x, y ∈ U := mem_nhdsWithin_of_mem_nhds hU
  filter_upwards [h1, h2, self_mem_nhdsWithin] with y hy1 hy2 hyP
  have hcon := hcontact y hyP
  have hder : ∀ t ∈ Ico (0 : ℝ) b, 0 < deriv (G y) t := fun t ht =>
    hUV (mk_mem_prod hy2 (hVab ⟨lt_of_lt_of_le hab.1 ht.1, ht.2⟩))
  have hτy : (τ y : ℝ) = 0 := by
    by_contra hne
    have hpos' : 0 < (τ y : ℝ) := lt_of_le_of_ne (τ y).2.1 (Ne.symm hne)
    have hzero := (hcon.2.1 ⟨hpos', lt_trans hy1 hε1⟩).1
    have hlt := hder (τ y) ⟨hpos'.le, lt_trans hy1 hεb⟩
    rw [hzero] at hlt
    exact lt_irrefl _ hlt
  refine ⟨?_, ?_⟩
  · have h0 := hcon.1
    rw [hτy] at h0
    exact h0.ge
  · refine monotoneOn_of_deriv_nonneg (convex_Icc _ _)
      (fun t _ => (hd1 y t).continuousAt.continuousWithinAt)
      (fun t _ => (hd1 y t).differentiableWithinAt) ?_
    intro t ht
    rw [interior_Icc] at ht
    exact (hder t ⟨ht.1.le, lt_trans ht.2 hεb⟩).le

/-- **A cap at the end that the solid is coming to has not folded.** Along a piece whose
points have their contacts at instants `τ` that vary continuously, at a point of the end cap
where the solid's distance is falling. -/
theorem unfolded_end_of_deriv_neg {P : Set X} {x : X} {τ : X → Icc (0 : ℝ) 1}
    (hτ : ContinuousWithinAt τ P x) (hτx : (τ x : ℝ) = 1)
    (hcontact : ∀ y ∈ P, ContactAt G y (τ y))
    (hd1 : ∀ y t, DifferentiableAt ℝ (G y) t)
    (hc1 : ContinuousAt (fun p : X × ℝ => deriv (G p.1) p.2) (x, 1))
    (hneg : deriv (G x) 1 < 0) : Unfolded (onInterval G) P (τ x) x := by
  have hτx' : τ x = ⟨1, right_mem_Icc.2 zero_le_one⟩ := Subtype.ext hτx
  rw [hτx']
  have hev : ∀ᶠ p in 𝓝 (x, (1 : ℝ)), deriv (G p.1) p.2 < 0 :=
    Filter.Tendsto.eventually (p := fun r => r < 0) hc1 (gt_mem_nhds hneg)
  obtain ⟨U, hU, V, hV, hUV⟩ := mem_nhds_prod_iff.1 hev
  obtain ⟨a, b, hab, hVab⟩ := mem_nhds_iff_exists_Ioo_subset.1 hV
  have hε : 0 < min ((1 - a) / 2) (1 / 2) :=
    lt_min (half_pos (sub_pos.2 hab.1)) (by norm_num)
  have hεa : a < 1 - min ((1 - a) / 2) (1 / 2) := by
    have h := min_le_left ((1 - a) / 2) (1 / 2)
    linarith [hab.1]
  have hε1 : 0 < 1 - min ((1 - a) / 2) (1 / 2) := by
    have h := min_le_right ((1 - a) / 2) (1 / 2)
    linarith
  refine unfolded_end_of_antitone hε ?_
  have hτ' : ContinuousWithinAt (fun y => (τ y : ℝ)) P x :=
    continuous_subtype_val.continuousAt.comp_continuousWithinAt hτ
  have hnh : ∀ᶠ s in 𝓝 (τ x : ℝ), 1 - min ((1 - a) / 2) (1 / 2) < s := by
    rw [hτx]
    exact lt_mem_nhds (by linarith)
  have h1 : ∀ᶠ y in 𝓝[P] x, 1 - min ((1 - a) / 2) (1 / 2) < (τ y : ℝ) :=
    Filter.Tendsto.eventually (p := fun s => 1 - min ((1 - a) / 2) (1 / 2) < s) hτ' hnh
  have h2 : ∀ᶠ y in 𝓝[P] x, y ∈ U := mem_nhdsWithin_of_mem_nhds hU
  filter_upwards [h1, h2, self_mem_nhdsWithin] with y hy1 hy2 hyP
  have hcon := hcontact y hyP
  have hder : ∀ t ∈ Ioc a (1 : ℝ), deriv (G y) t < 0 := fun t ht =>
    hUV (mk_mem_prod hy2 (hVab ⟨ht.1, lt_of_le_of_lt ht.2 hab.2⟩))
  have hτy : (τ y : ℝ) = 1 := by
    by_contra hne
    have hlt : (τ y : ℝ) < 1 := lt_of_le_of_ne (τ y).2.2 hne
    have hzero := (hcon.2.1 ⟨lt_trans hε1 hy1, hlt⟩).1
    have hlt' := hder (τ y) ⟨lt_trans hεa hy1, hlt.le⟩
    rw [hzero] at hlt'
    exact lt_irrefl _ hlt'
  refine ⟨?_, ?_⟩
  · have h0 := hcon.1
    rw [hτy] at h0
    exact h0.ge
  · refine antitoneOn_of_deriv_nonpos (convex_Icc _ _)
      (fun t _ => (hd1 y t).continuousAt.continuousWithinAt)
      (fun t _ => (hd1 y t).differentiableWithinAt) ?_
    intro t ht
    rw [interior_Icc] at ht
    exact (hder t ⟨lt_trans hεa ht.1, ht.2.le⟩).le

/-- **The trim of a sweep, by witnesses.** The candidate sheets (the contact set) are cut
along a set `C` that holds every crossing of them, into pieces `P i`. Each piece has a
connected collar `Q i` beside it that meets no candidate sheet and lies out of the solid at
the piece's own instants, and a witness `w i` in the collar. Off `C`, the sweep's boundary
is exactly the pieces whose witness is strictly out of the solid at every instant. -/
theorem trim_sweptI_correct (hG : Continuous (Function.uncurry G))
    (hdiff : ∀ x t, DifferentiableAt ℝ (G x) t) {ι : Type*} (C : Set X) (P Q : ι → Set X)
    (τ : ι → X → Icc (0 : ℝ) 1) (w : ι → X)
    (hC : crossingSet G ⊆ C)
    (hcover : contactSet G \ C ⊆ ⋃ i, P i)
    (htouch : ∀ i, ∀ x ∈ P i, G x (τ i x) = 0)
    (hQ : ∀ i, IsPreconnected (Q i))
    (hclear : ∀ i, Disjoint (Q i) (contactSet G))
    (hadj : ∀ i, P i ⊆ closure (Q i))
    (hout : ∀ i, ∀ x ∈ P i, x ∉ C → Unfolded (onInterval G) (Q i) (τ i x) x)
    (hw : ∀ i, w i ∈ Q i) :
    frontier (sweptI G) \ C =
      (⋃ i ∈ {i | ∀ t ∈ Icc (0 : ℝ) 1, 0 < G (w i) t}, P i) \ C := by
  have hkept : {i | ∀ t ∈ Icc (0 : ℝ) 1, 0 < G (w i) t} =
      {i | w i ∉ swept (onInterval G)} := by
    ext i
    rw [mem_ofPred_eq, mem_ofPred_eq, ← sweptI_eq_swept, notMem_sweptI_iff]
  rw [hkept, sweptI_eq_swept]
  refine trim_correct (continuous_onInterval hG) C P Q τ w ?_ ?_ ?_ hQ ?_ hadj hout hw
  · rintro x ⟨hx, hxC⟩
    refine hcover ⟨?_, hxC⟩
    rw [← sweptI_eq_swept] at hx
    exact frontier_sweptI_subset_contactSet hG hdiff hx
  · intro i x hx
    exact ⟨τ i x, (htouch i x hx).le⟩
  · intro i x hx hxC hcr
    exact hxC (hC (crease_subset_crossingSet hdiff (htouch i x hx) hcr))
  · intro i
    exact (hclear i).mono_right (shell_subset_contactSet hdiff)

/-- **The trim of a sweep, regular pieces.** The candidate sheets are cut along a set `C`
that holds every crossing of them, into connected pieces `P i` clear of `C`, on which the
contact has not folded and the solid's lobe fills no neighbourhood of a point. Off `C`, the
sweep's boundary is exactly the pieces with one point that the solid holds strictly inside
at no instant: one point of a piece tells for all of it. -/
theorem trim_sweptI_regular (hG : Continuous (Function.uncurry G))
    (hdiff : ∀ x t, DifferentiableAt ℝ (G x) t) {ι : Type*} (C : Set X) (P : ι → Set X)
    (τ : ι → X → Icc (0 : ℝ) 1)
    (hC : crossingSet G ⊆ C)
    (hcover : contactSet G \ C ⊆ ⋃ i, P i)
    (hP : ∀ i, IsPreconnected (P i)) (hPC : ∀ i, Disjoint (P i) C)
    (htouch : ∀ i, ∀ x ∈ P i, G x (τ i x) = 0)
    (hfold : ∀ i, ∀ x ∈ P i, (∀ t ∈ Icc (0 : ℝ) 1, 0 ≤ G x t) →
      Unfolded (onInterval G) (P i) (τ i x) x)
    (hout : ∀ i, ∀ x ∈ P i, (∀ t ∈ Icc (0 : ℝ) 1, 0 ≤ G x t) →
      Outward (onInterval G) (τ i x) x) :
    frontier (sweptI G) \ C =
      ⋃ i ∈ {i | ∃ x ∈ P i, ∀ t ∈ Icc (0 : ℝ) 1, 0 ≤ G x t}, P i := by
  have hkept : {i | ∃ x ∈ P i, ∀ t ∈ Icc (0 : ℝ) 1, 0 ≤ G x t} =
      {i | ∃ x ∈ P i, ∀ t, 0 ≤ onInterval G x t} := by
    ext i
    constructor
    · rintro ⟨x, hx, h⟩
      exact ⟨x, hx, fun t => h t t.2⟩
    · rintro ⟨x, hx, h⟩
      exact ⟨x, hx, fun t ht => h ⟨t, ht⟩⟩
  rw [hkept, sweptI_eq_swept]
  refine trim_regular (continuous_onInterval hG) C P τ ?_ hP hPC htouch ?_
    (fun i x hx hun => hfold i x hx fun t ht => hun ⟨t, ht⟩)
    (fun i x hx hun => hout i x hx fun t ht => hun ⟨t, ht⟩)
  · rintro x ⟨hx, hxC⟩
    refine hcover ⟨?_, hxC⟩
    rw [← sweptI_eq_swept] at hx
    exact frontier_sweptI_subset_contactSet hG hdiff hx
  · intro i x hx hcr
    exact Set.disjoint_left.1 (hPC i) hx
      (hC (crease_subset_crossingSet hdiff (htouch i x hx) hcr))

end General

/-! ### When a lobe fills no neighbourhood: the face is regular there -/

section Outward

variable {E T : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] [TopologicalSpace T]
  {F : E → T → ℝ}

/-- A point no member holds strictly inside, from which a step along `n` takes every member
near `τ` strictly farther: its lobe fills no neighbourhood of it. -/
theorem outward_of_increasing {x : E} {τ : T} (hx : ∀ t, 0 ≤ F x t) (n : E) {W : Set T}
    (hW : W ∈ 𝓝 τ) (hinc : ∀ᶠ ε in 𝓝[>] (0 : ℝ), ∀ t ∈ W, F x t < F (x + ε • n) t) :
    Outward F τ x := by
  refine ⟨W, hW, ?_⟩
  have htend : Tendsto (fun ε : ℝ => x + ε • n) (𝓝[>] 0) (𝓝 x) := by
    have h : Tendsto (fun ε : ℝ => x + ε • n) (𝓝 0) (𝓝 (x + (0 : ℝ) • n)) :=
      (continuous_const.add (continuous_id.smul continuous_const)).tendsto 0
    rw [zero_smul, add_zero] at h
    exact h.mono_left nhdsWithin_le_nhds
  have hfreq : ∃ᶠ ε in 𝓝[>] (0 : ℝ), ∀ t ∈ W, 0 < F (x + ε • n) t :=
    (hinc.mono fun ε h t ht => lt_of_le_of_lt (hx t) (h t ht)).frequently
  exact htend.frequently hfreq

/-- **A regular face has an outside.** A point no member holds strictly inside, with a
direction `n` along which every member near `τ` has slope at least `c > 0` over a short
step: its lobe fills no neighbourhood of it. For a solid with a smooth face there, `n` is
the face's normal at the instant of contact. -/
theorem outward_of_deriv_pos {x : E} {τ : T} (hx : ∀ t, 0 ≤ F x t) (n : E) {W : Set T}
    (hW : W ∈ 𝓝 τ) {ε₀ c : ℝ} (hε₀ : 0 < ε₀) (hc : 0 < c)
    (hcont : ∀ t ∈ W, ContinuousOn (fun s : ℝ => F (x + s • n) t) (Icc 0 ε₀))
    (hdiff : ∀ t ∈ W, DifferentiableOn ℝ (fun s : ℝ => F (x + s • n) t) (Ioo 0 ε₀))
    (hder : ∀ t ∈ W, ∀ s ∈ Ioo 0 ε₀, c ≤ deriv (fun s : ℝ => F (x + s • n) t) s) :
    Outward F τ x := by
  refine outward_of_increasing hx n hW ?_
  filter_upwards [Ioc_mem_nhdsGT hε₀] with ε hε t ht
  have h := (convex_Icc (0 : ℝ) ε₀).mul_sub_le_image_sub_of_le_deriv (hcont t ht)
    (by rw [interior_Icc]; exact hdiff t ht) (by rw [interior_Icc]; exact hder t ht)
    0 (left_mem_Icc.2 hε₀.le) ε ⟨hε.1.le, hε.2⟩ hε.1.le
  simp only [zero_smul, add_zero, sub_zero] at h
  have hpos : 0 < c * ε := mul_pos hc hε.1
  linarith

end Outward

/-! ### A smooth sweep: every hypothesis is an equation -/

section Smooth

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] {G : E → ℝ → ℝ}

/-- Where a candidate sheet has no normal: the contacts at which the solid's distance has no
slope in space. -/
def flatSet (G : E → ℝ → ℝ) : Set E :=
  {x | ∃ t ∈ Icc (0 : ℝ) 1, ContactAt G x t ∧ fderiv ℝ (fun y => G y t) x = 0}

/-- **A sheet with a normal has an outside.** At a point the solid holds strictly inside at
no instant, where the solid's distance has a slope in space at the instant `τ`, the solid's
lobe fills no neighbourhood of the point. -/
theorem outward_of_fderiv_ne_zero {x : E} {τ : Icc (0 : ℝ) 1}
    (hx : ∀ t ∈ Icc (0 : ℝ) 1, 0 ≤ G x t)
    (hdx : ∀ y t, DifferentiableAt ℝ (fun z => G z t) y)
    (hcx : Continuous fun p : E × ℝ => fderiv ℝ (fun z => G z p.2) p.1)
    (hne : fderiv ℝ (fun z => G z τ) x ≠ 0) : Outward (onInterval G) τ x := by
  obtain ⟨m, hm⟩ : ∃ m, fderiv ℝ (fun z => G z τ) x m ≠ 0 := by
    by_contra h
    push Not at h
    exact hne (ContinuousLinearMap.ext fun m => by simpa using h m)
  obtain ⟨n, hn⟩ : ∃ n, 0 < fderiv ℝ (fun z => G z τ) x n := by
    rcases lt_or_gt_of_ne hm with h | h
    · exact ⟨-m, by rw [map_neg]; linarith⟩
    · exact ⟨m, h⟩
  have hDc : Continuous fun q : ℝ × ℝ => fderiv ℝ (fun z => G z q.2) (x + q.1 • n) n := by
    have h1 : Continuous fun q : ℝ × ℝ => (x + q.1 • n, q.2) := by fun_prop
    exact (hcx.comp h1).clm_apply continuous_const
  have hD0 : fderiv ℝ (fun z => G z τ) (x + (0 : ℝ) • n) n = fderiv ℝ (fun z => G z τ) x n := by
    rw [zero_smul, add_zero]
  have hlt : fderiv ℝ (fun z => G z τ) x n / 2 <
      (fun q : ℝ × ℝ => fderiv ℝ (fun z => G z q.2) (x + q.1 • n) n) (0, (τ : ℝ)) := by
    show _ < fderiv ℝ (fun z => G z τ) (x + (0 : ℝ) • n) n
    rw [hD0]
    linarith
  have hev : ∀ᶠ q in 𝓝 ((0 : ℝ), (τ : ℝ)), fderiv ℝ (fun z => G z τ) x n / 2 <
      fderiv ℝ (fun z => G z q.2) (x + q.1 • n) n :=
    Filter.Tendsto.eventually (p := fun r => fderiv ℝ (fun z => G z τ) x n / 2 < r)
      hDc.continuousAt (lt_mem_nhds hlt)
  obtain ⟨S, hS, V, hV, hSV⟩ := mem_nhds_prod_iff.1 hev
  obtain ⟨a, b, hab, hSab⟩ := mem_nhds_iff_exists_Ioo_subset.1 hS
  have hline : ∀ s : ℝ, HasDerivAt (fun s : ℝ => x + s • n) n s := fun s => by
    have h := ((hasDerivAt_id s).smul_const n).const_add x
    simpa using h
  have hcomp : ∀ (t s : ℝ), HasDerivAt (fun s : ℝ => G (x + s • n) t)
      (fderiv ℝ (fun z => G z t) (x + s • n) n) s :=
    fun t s => by
      have h := HasFDerivAt.comp_hasDerivAt (l := fun z => G z t) s
        (hdx (x + s • n) t).hasFDerivAt (hline s)
      exact h
  refine outward_of_deriv_pos (F := onInterval G) (fun t => hx t t.2) n
    (continuous_subtype_val.continuousAt.preimage_mem_nhds hV) (half_pos hab.2)
    (c := fderiv ℝ (fun z => G z τ) x n / 2) (by linarith) ?_ ?_ ?_
  · intro t _ s _
    exact (hcomp t s).continuousAt.continuousWithinAt
  · intro t _ s _
    exact (hcomp t s).differentiableAt.differentiableWithinAt
  · intro t ht s hs
    have hd : deriv (fun s : ℝ => onInterval G (x + s • n) t) s =
        fderiv ℝ (fun z => G z t) (x + s • n) n := (hcomp t s).deriv
    rw [hd]
    exact (show fderiv ℝ (fun z => G z τ) x n / 2 < fderiv ℝ (fun z => G z t) (x + s • n) n
      from hSV (mk_mem_prod
        (hSab ⟨lt_trans hab.1 hs.1, lt_trans hs.2 (half_lt_self hab.2)⟩) ht)).le

/-- **The trim of a smooth sweep.** Every hypothesis is a condition on the function and its
derivatives. Cut the candidate sheets along a set `C` that holds their crossings, their
folds, the rims of the caps and the points where a sheet has no normal, into connected
pieces `P i` clear of `C`, each with its instants of contact `τ i` varying continuously.
Off `C`, the sweep's boundary is exactly the pieces with one point that the solid holds
strictly inside at no instant. -/
theorem trim_sweptI_smooth (hG : Continuous (Function.uncurry G))
    (hd1 : ∀ x t, DifferentiableAt ℝ (G x) t)
    (hd2 : ∀ x t, DifferentiableAt ℝ (deriv (G x)) t)
    (hc1 : Continuous fun p : E × ℝ => deriv (G p.1) p.2)
    (hc2 : Continuous fun p : E × ℝ => deriv (deriv (G p.1)) p.2)
    (hdx : ∀ x t, DifferentiableAt ℝ (fun y => G y t) x)
    (hcx : Continuous fun p : E × ℝ => fderiv ℝ (fun y => G y p.2) p.1)
    {ι : Type*} (C : Set E) (P : ι → Set E) (τ : ι → E → Icc (0 : ℝ) 1)
    (hC : crossingSet G ∪ foldSet G ∪ rimSet G ∪ flatSet G ⊆ C)
    (hcover : contactSet G \ C ⊆ ⋃ i, P i)
    (hP : ∀ i, IsPreconnected (P i)) (hPC : ∀ i, Disjoint (P i) C)
    (hτ : ∀ i, ContinuousOn (τ i) (P i))
    (hcontact : ∀ i, ∀ x ∈ P i, ContactAt G x (τ i x)) :
    frontier (sweptI G) \ C =
      ⋃ i ∈ {i | ∃ x ∈ P i, ∀ t ∈ Icc (0 : ℝ) 1, 0 ≤ G x t}, P i := by
  refine trim_sweptI_regular hG hd1 C P τ
    (fun x hx => hC (Or.inl (Or.inl (Or.inl hx)))) hcover hP hPC
    (fun i x hx => (hcontact i x hx).1) ?_ ?_
  · intro i x hx _
    have hxC : x ∉ C := fun h => Set.disjoint_left.1 (hPC i) hx h
    have hcon := hcontact i x hx
    rcases eq_or_lt_of_le (τ i x).2.1 with h0 | h0
    · have hcon0 : ContactAt G x 0 := by
        have h := hcon
        rwa [← h0] at h
      have hpos : 0 < deriv (G x) 0 :=
        lt_of_le_of_ne (hcon0.2.2.1 rfl) fun heq =>
          hxC (hC (Or.inl (Or.inr (Or.inl ⟨hcon0, heq.symm⟩))))
      exact unfolded_start_of_deriv_pos (hτ i x hx) h0.symm (hcontact i) hd1
        hc1.continuousAt hpos
    · rcases eq_or_lt_of_le (τ i x).2.2 with h1 | h1
      · have hcon1 : ContactAt G x 1 := by
          have h := hcon
          rwa [h1] at h
        have hneg : deriv (G x) 1 < 0 :=
          lt_of_le_of_ne (hcon1.2.2.2 rfl) fun heq =>
            hxC (hC (Or.inl (Or.inr (Or.inr ⟨hcon1, heq⟩))))
        exact unfolded_end_of_deriv_neg (hτ i x hx) h1 (hcontact i) hd1
          hc1.continuousAt hneg
      · have hpos : 0 < deriv (deriv (G x)) (τ i x) :=
          lt_of_le_of_ne (hcon.2.1 ⟨h0, h1⟩).2 fun heq =>
            hxC (hC (Or.inl (Or.inl (Or.inr ⟨τ i x, ⟨h0, h1⟩, hcon, heq.symm⟩))))
        have hτ' : ContinuousWithinAt (fun y => (τ i y : ℝ)) (P i) x :=
          continuous_subtype_val.continuousAt.comp_continuousWithinAt (hτ i x hx)
        have hint : ∀ᶠ y in 𝓝[P i] x, (τ i y : ℝ) ∈ Ioo (0 : ℝ) 1 :=
          Filter.Tendsto.eventually_mem hτ' (Ioo_mem_nhds h0 h1)
        refine unfolded_of_exposure_pos (hτ i x hx) ?_ hd1 hd2 hc2.continuousAt hpos
        filter_upwards [hint, self_mem_nhdsWithin] with y hy hyP
        exact ⟨(hcontact i y hyP).1.ge, ((hcontact i y hyP).2.1 hy).1⟩
  · intro i x hx hun
    have hxC : x ∉ C := fun h => Set.disjoint_left.1 (hPC i) hx h
    exact outward_of_fderiv_ne_zero hun hdx hcx fun heq =>
      hxC (hC (Or.inr ⟨τ i x, (τ i x).2, hcontact i x hx, heq⟩))

/-- **One probe tells for a regular piece of a sweep.** From one point `x` of a regular
piece, a straight probe runs to a witness `w`, meeting no candidate sheet after it leaves
`x`, and leaving `x` out of the solid at the instants near the point's own. If the solid is
strictly away from the witness at every instant, the whole piece is on the sweep's
boundary; if the solid holds the witness at some instant, the whole piece is inside. -/
theorem sweptI_piece_probe (hG : Continuous (Function.uncurry G))
    (hdiff : ∀ x t, DifferentiableAt ℝ (G x) t) {P : Set E} (τ : E → Icc (0 : ℝ) 1)
    (hP : IsPreconnected P) (htouch : ∀ x ∈ P, G x (τ x) = 0)
    (hcross : Disjoint P (crossingSet G))
    (hfold : ∀ x ∈ P, (∀ t ∈ Icc (0 : ℝ) 1, 0 ≤ G x t) → Unfolded (onInterval G) P (τ x) x)
    (hout : ∀ x ∈ P, (∀ t ∈ Icc (0 : ℝ) 1, 0 ≤ G x t) → Outward (onInterval G) (τ x) x)
    {x w : E} (hx : x ∈ P)
    (hclear : ∀ s ∈ Ioc (0 : ℝ) 1, x + s • (w - x) ∉ contactSet G)
    (hprobe : Unfolded (onInterval G) ((fun s : ℝ => x + s • (w - x)) '' Ioc 0 1) (τ x) x) :
    ((∀ t ∈ Icc (0 : ℝ) 1, 0 < G w t) → P ⊆ frontier (sweptI G)) ∧
      ((∃ t ∈ Icc (0 : ℝ) 1, G w t ≤ 0) → P ⊆ interior (sweptI G)) := by
  have hc : Continuous fun s : ℝ => x + s • (w - x) := by fun_prop
  have hQ : IsPreconnected ((fun s : ℝ => x + s • (w - x)) '' Ioc 0 1) :=
    isPreconnected_Ioc.image _ hc.continuousOn
  have hclearQ : Disjoint ((fun s : ℝ => x + s • (w - x)) '' Ioc 0 1)
      (shell (onInterval G)) := by
    rw [Set.disjoint_left]
    rintro _ ⟨s, hs, rfl⟩ hsh
    exact hclear s hs (shell_subset_contactSet hdiff hsh)
  have hadj : x ∈ closure ((fun s : ℝ => x + s • (w - x)) '' Ioc 0 1) := by
    have h0 : (0 : ℝ) ∈ closure (Ioc (0 : ℝ) 1) := by
      rw [closure_Ioc (by norm_num)]
      exact left_mem_Icc.2 zero_le_one
    have h := image_closure_subset_closure_image hc (mem_image_of_mem _ h0)
    convert h using 1
    simp
  have hw : w ∈ (fun s : ℝ => x + s • (w - x)) '' Ioc 0 1 :=
    ⟨1, ⟨zero_lt_one, le_rfl⟩, by simp⟩
  have h := piece_trim_probe (continuous_onInterval hG) τ hP htouch
    (fun y hy hcr =>
      Set.disjoint_left.1 hcross hy (crease_subset_crossingSet hdiff (htouch y hy) hcr))
    (fun y hy hun => hfold y hy fun t ht => hun ⟨t, ht⟩)
    (fun y hy hun => hout y hy fun t ht => hun ⟨t, ht⟩) hx hQ hclearQ hadj hprobe hw
  rw [sweptI_eq_swept]
  refine ⟨fun hpos => h.1 ?_, fun hin => h.2 ?_⟩
  · rw [← sweptI_eq_swept]
    exact notMem_sweptI_iff.2 hpos
  · rw [← sweptI_eq_swept]
    exact hin

end Smooth

end BRep
