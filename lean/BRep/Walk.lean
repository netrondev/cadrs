/-
The walk through the motion's time that tells whether a point is bare.

A point's distance out of the body changes no faster than the point moves through the
body's frame. From an instant at which it is out of the body it therefore stays out for as
long as it takes to move that far, and a walk whose steps are no longer than that passes
over no instant that holds the point. A CAD kernel can run this walk to list the instants.
Brought over from the kernel's own library (`cadrs/lean`, library `Sweep`) and restated on this
library's definitions.
-/
import BRep.Contact

namespace BRep

open Set

section Rigid

variable {E T : Type*} [PseudoMetricSpace E]

/-- A solid, told by how far out of it each point is, carried by a rigid motion: the point's
distance out of the solid at an instant is that of the point brought back into the solid's
frame. -/
def outside (f : E → ℝ) (place : T → E ≃ᵢ E) (x : E) (t : T) : ℝ :=
  f ((place t).symm x)

/-- The sweep of a rigid motion is the union of the solid's places. -/
theorem swept_outside (f : E → ℝ) (place : T → E ≃ᵢ E) :
    swept (outside f place) = ⋃ t, place t '' {y | f y ≤ 0} := by
  ext x
  constructor
  · rintro ⟨t, ht⟩
    exact Set.mem_iUnion.mpr ⟨t, (place t).symm x, ht, by simp⟩
  · intro hx
    obtain ⟨t, y, hy, rfl⟩ := Set.mem_iUnion.mp hx
    exact ⟨t, by simpa [outside] using hy⟩

end Rigid

/-- The motion cut down to its span of time. -/
abbrev during {E : Type*} (g : E → ℝ → ℝ) (a b : ℝ) : E → Icc a b → ℝ := fun x t => g x t

/-- From an instant at which a point is out of the body it stays out for as long as it
takes to move that far. -/
theorem pos_of_near {L : NNReal} {g : ℝ → ℝ} (hg : LipschitzWith L g) {t s : ℝ}
    (h : L * |s - t| < g t) : 0 < g s := by
  have h1 := hg.dist_le_mul s t
  rw [Real.dist_eq, Real.dist_eq] at h1
  have h2 := (abs_le.mp h1).1
  linarith

/-- The walk from the instant `t` to the motion's end `b`: `some true` where the point is
out of the body all the way, `some false` where an instant holds it, `none` where `n` steps
do not reach the end. A step is the share `ρ` of how far the point is out of the body, over
the rate `L` at which that changes, and no shorter than `σ`. -/
noncomputable def walk (L σ ρ : ℝ) (g : ℝ → ℝ) (b : ℝ) : ℕ → ℝ → Option Bool
  | 0, _ => none
  | n + 1, t =>
    if g t ≤ 0 then some false
    else if b ≤ t then some true
    else walk L σ ρ g b n (min b (t + max σ (ρ * g t / L)))

/-- A walk that ends out of the body passed over no dip into it deeper than its least step
allows: none at all where the least step is zero. -/
theorem walk_true {L : NNReal} (hL : 0 < L) {σ ρ : ℝ} (hσ : 0 ≤ σ) (hρ : ρ < 1) {g : ℝ → ℝ}
    (hg : LipschitzWith L g) {b : ℝ} :
    ∀ (n : ℕ) (t : ℝ), walk L σ ρ g b n t = some true → ∀ s ∈ Icc t b, -(L * σ) < g s := by
  have hL' : (0 : ℝ) < L := NNReal.coe_pos.mpr hL
  intro n
  induction n with
  | zero => intro t h; simp [walk] at h
  | succ n ih =>
    intro t h s hs
    rw [walk] at h
    split_ifs at h with h0 hb
    · simp at h
    · have hpos : 0 < g t := not_le.mp h0
      have hst : s = t := le_antisymm (hs.2.trans hb) hs.1
      rw [hst]
      have : 0 ≤ (L : ℝ) * σ := mul_nonneg hL'.le hσ
      linarith
    · have hpos : 0 < g t := not_le.mp h0
      have hLσ : 0 ≤ (L : ℝ) * σ := mul_nonneg hL'.le hσ
      set step := max σ (ρ * g t / L) with hstep
      by_cases hcase : s ≤ t + step
      · -- within the step: the point has not moved far enough to be deeper than `L * σ`.
        have h1 := hg.dist_le_mul s t
        rw [Real.dist_eq, Real.dist_eq] at h1
        have h2 := (abs_le.mp h1).1
        have habs : |s - t| ≤ step := by
          rw [abs_le]
          constructor
          · have : 0 ≤ step := le_max_of_le_left hσ
            linarith [hs.1]
          · linarith
        have h3 : (L : ℝ) * |s - t| ≤ L * step := mul_le_mul_of_nonneg_left habs hL'.le
        have h4 : (L : ℝ) * step < g t + L * σ := by
          rcases max_cases σ (ρ * g t / L) with ⟨hm, -⟩ | ⟨hm, -⟩
          · rw [hstep, hm]; linarith
          · rw [hstep, hm]
            have hLg : (L : ℝ) * (ρ * g t / L) = ρ * g t := by field_simp
            have hlt := mul_lt_mul_of_pos_right hρ hpos
            rw [hLg]; linarith
        linarith
      · refine ih _ h s ⟨?_, hs.2⟩
        exact min_le_of_right_le (not_le.mp hcase).le

/-- A walk that ends at an instant holding the point found one. -/
theorem walk_false {L σ ρ : ℝ} (hσ : 0 ≤ σ) {g : ℝ → ℝ} {b : ℝ} :
    ∀ (n : ℕ) (t : ℝ), t ≤ b → walk L σ ρ g b n t = some false → ∃ s ∈ Icc t b, g s ≤ 0 := by
  intro n
  induction n with
  | zero => intro t _ h; simp [walk] at h
  | succ n ih =>
    intro t htb h
    rw [walk] at h
    split_ifs at h with h0 hb
    · exact ⟨t, ⟨le_rfl, htb⟩, h0⟩
    · simp at h
    · have hpos : 0 < g t := not_le.mp h0
      have hstep : 0 ≤ max σ (ρ * g t / L) := le_max_of_le_left hσ
      have hle : t ≤ min b (t + max σ (ρ * g t / L)) := le_min htb (by linarith)
      obtain ⟨s, hs, hgs⟩ := ih _ (min_le_left _ _) h
      exact ⟨s, ⟨hle.trans hs.1, hs.2⟩, hgs⟩

/-- With a least step above zero the walk ends: in as many steps as that step goes into
the time left, and one more. -/
theorem walk_ends {L σ ρ : ℝ} (hσ : 0 < σ) {g : ℝ → ℝ} {b : ℝ} :
    ∀ (n : ℕ) (t : ℝ), b - t ≤ n * σ → walk L σ ρ g b (n + 1) t ≠ none := by
  intro n
  induction n with
  | zero =>
    intro t h
    have hb : b ≤ t := by simpa using h
    rw [walk]
    split_ifs <;> simp
  | succ n ih =>
    intro t h
    rw [walk]
    split_ifs with h0 hb
    · simp
    · simp
    · apply ih
      have hb' : t < b := not_le.mp hb
      rcases min_cases b (t + max σ (ρ * g t / L)) with ⟨hm, -⟩ | ⟨hm, -⟩
      · rw [hm]
        have : (0 : ℝ) ≤ n * σ := mul_nonneg (Nat.cast_nonneg n) hσ.le
        linarith
      · rw [hm]
        have h1 : σ ≤ max σ (ρ * g t / L) := le_max_left _ _
        push_cast at h
        linarith

variable {E : Type*}

/-- A walk from the motion's start that ends out of the body, with no least step, tells
that the point is clear of the sweep. -/
theorem not_mem_swept_of_walk {g : E → ℝ → ℝ} {a b : ℝ} {x : E} {L : NNReal} (hL : 0 < L)
    {ρ : ℝ} (hρ : ρ < 1) (hg : LipschitzWith L (g x)) {n : ℕ}
    (h : walk L 0 ρ (g x) b n a = some true) :
    x ∉ swept fun x (t : Icc a b) => g x t := by
  rintro ⟨⟨s, hs⟩, hle⟩
  have hpos := walk_true hL le_rfl hρ hg n a h s hs
  simp only [mul_zero, neg_zero] at hpos
  exact absurd hle (not_le.mpr hpos)

/-- A walk from the motion's start that ends at an instant holding the point tells that the
point is in the sweep. -/
theorem mem_swept_of_walk {g : E → ℝ → ℝ} {a b : ℝ} {x : E} {L σ ρ : ℝ} (hσ : 0 ≤ σ)
    (hab : a ≤ b) {n : ℕ} (h : walk L σ ρ (g x) b n a = some false) :
    x ∈ swept fun x (t : Icc a b) => g x t := by
  obtain ⟨s, hs, hle⟩ := walk_false hσ n a hab h
  exact ⟨⟨s, hs⟩, hle⟩

/-- A body's distance function changes along a point's path through the body's frame no
faster than the point moves: the rate the walk steps by. -/
theorem outside_lipschitz_time [PseudoMetricSpace E] {K v : NNReal} {f : E → ℝ}
    (hf : LipschitzWith K f) (place : ℝ → E ≃ᵢ E) (x : E)
    (hv : LipschitzWith v fun t => (place t).symm x) :
    LipschitzWith (K * v) fun t => outside f place x t :=
  hf.comp hv

/-- **The probe test, run.** A walk over the instants `[0, 1]` that ends out of the solid
tells that the point is not in the sweep. -/
theorem notMem_sweptI_of_walk {G : E → ℝ → ℝ} {x : E} {L : NNReal} (hL : 0 < L) {ρ : ℝ}
    (hρ : ρ < 1) (hg : LipschitzWith L (G x)) {n : ℕ}
    (h : walk L 0 ρ (G x) 1 n 0 = some true) : x ∉ sweptI G := by
  rintro ⟨s, hs, hle⟩
  have hpos := walk_true hL le_rfl hρ hg n 0 h s hs
  simp only [mul_zero, neg_zero] at hpos
  exact absurd hle (not_le.mpr hpos)

/-- A walk over the instants `[0, 1]` that ends at an instant holding the point tells that
the point is in the sweep. -/
theorem mem_sweptI_of_walk {G : E → ℝ → ℝ} {x : E} {L σ ρ : ℝ} (hσ : 0 ≤ σ) {n : ℕ}
    (h : walk L σ ρ (G x) 1 n 0 = some false) : x ∈ sweptI G := by
  obtain ⟨s, hs, hle⟩ := walk_false hσ n 0 zero_le_one h
  exact ⟨s, hs, hle⟩

/-- With no least step the walk still ends where the point keeps a margin from the solid:
each step is at least the share `ρ` of the margin over the rate. -/
theorem walk_ends_of_margin {L ρ m : ℝ} (hL : 0 < L) (hρ : 0 < ρ) {g : ℝ → ℝ}
    {b : ℝ} : ∀ (n : ℕ) (t : ℝ), b - t ≤ n * (ρ * m / L) → (∀ s ∈ Icc t b, m ≤ g s) →
      walk L 0 ρ g b (n + 1) t ≠ none := by
  intro n
  induction n with
  | zero =>
    intro t h _
    have hb : b ≤ t := by simpa using h
    rw [walk]
    split_ifs <;> simp
  | succ n ih =>
    intro t h hmg
    rw [walk]
    split_ifs with h0 hb
    · simp
    · simp
    · have htb : t ≤ b := (not_le.mp hb).le
      have hpos : 0 < g t := not_le.mp h0
      have hmt : m ≤ g t := hmg t ⟨le_rfl, htb⟩
      have hstep : ρ * m / L ≤ max 0 (ρ * g t / L) :=
        le_max_of_le_right (by gcongr)
      have hstep0 : 0 ≤ max 0 (ρ * g t / L) := le_max_left _ _
      apply ih
      · rcases min_cases b (t + max 0 (ρ * g t / L)) with ⟨h1, -⟩ | ⟨h1, -⟩
        · rw [h1, sub_self]
          by_cases hm : 0 ≤ ρ * m / L
          · positivity
          · push_cast at h
            nlinarith [not_le.mp hm, not_le.mp hb, (Nat.cast_nonneg n : (0 : ℝ) ≤ n)]
        · rw [h1]
          push_cast at h
          linarith
      · intro s hs
        exact hmg s ⟨(le_min htb (by linarith)).trans hs.1, hs.2⟩

/-- **Every probe off the sheets is decided.** Let the point be on no sheet (not on the
shell), and let its distance from the solid change no faster than `L`. If the sweep does not
hold it, the walk with no least step ends, and says so. If the sweep holds it, the walk with
some least step ends, and says so. Both answers are right whenever they are given
(`notMem_sweptI_of_walk`, `mem_sweptI_of_walk`), so the two walks run in turn, the second
with ever shorter least steps, always end with the right answer. -/
theorem probe_decided {X : Type*} {G : X → ℝ → ℝ} {x : X} {L : NNReal} (hL : 0 < L) {ρ : ℝ}
    (hρ : 0 < ρ) (hg : LipschitzWith L (G x)) (hx : x ∉ shell (onInterval G)) :
    (x ∉ sweptI G → ∃ n, walk L 0 ρ (G x) 1 n 0 = some true) ∧
      (x ∈ sweptI G → ∃ σ₀ > 0, ∀ σ, 0 < σ → σ ≤ σ₀ →
        ρ < 1 → ∃ n, walk L σ ρ (G x) 1 n 0 = some false) := by
  have hL' : (0 : ℝ) < L := NNReal.coe_pos.mpr hL
  constructor
  · intro hout
    have hpos : ∀ s ∈ Icc (0 : ℝ) 1, 0 < G x s := fun s hs =>
      not_le.mp fun hle => hout ⟨s, hs, hle⟩
    obtain ⟨s₀, hs₀, hmin⟩ := isCompact_Icc.exists_isMinOn (nonempty_Icc.2 zero_le_one)
      hg.continuous.continuousOn
    have hm : 0 < G x s₀ := hpos s₀ hs₀
    have hq : 0 < ρ * G x s₀ / L := by positivity
    obtain ⟨n, hn⟩ := exists_nat_ge ((1 : ℝ) / (ρ * G x s₀ / L))
    refine ⟨n + 1, ?_⟩
    have hend := walk_ends_of_margin hL' hρ (g := G x) (b := 1) (m := G x s₀) n 0
      (by rw [sub_zero]; exact (div_le_iff₀ hq).1 hn) (fun s hs => hmin hs)
    cases hw : walk L 0 ρ (G x) 1 (n + 1) 0 with
    | none => exact absurd hw hend
    | some r =>
      cases r with
      | true => rfl
      | false => exact absurd (mem_sweptI_of_walk le_rfl hw) hout
  · intro hin
    rw [sweptI_eq_swept, swept_eq_buried_union_shell] at hin
    obtain ⟨⟨s, hs⟩, hlt⟩ := hin.resolve_right hx
    have hlt' : G x s < 0 := hlt
    refine ⟨-G x s / L, div_pos (neg_pos.2 hlt') hL', fun σ hσ hle hρ1 => ?_⟩
    obtain ⟨n, hn⟩ := exists_nat_ge ((1 : ℝ) / σ)
    refine ⟨n + 1, ?_⟩
    have hend := walk_ends (L := L) (ρ := ρ) hσ (g := G x) (b := 1) n 0
      (by rw [sub_zero]; exact (div_le_iff₀ hσ).1 hn)
    cases hw : walk L σ ρ (G x) 1 (n + 1) 0 with
    | none => exact absurd hw hend
    | some r =>
      cases r with
      | false => rfl
      | true =>
        have h1 := walk_true hL hσ.le hρ1 hg (n + 1) 0 hw s hs
        have h2 : L * σ ≤ -G x s := by
          rw [mul_comm]
          exact (le_div_iff₀ hL').1 hle
        linarith

end BRep
