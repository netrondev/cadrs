/-
The walk through time that counts the spans through which the body holds a point, in the
form a program runs.

`BRep.walk` stops at the first instant that holds the point. This walk goes on to the
motion's end and counts: each time a sample falls below `-dip` after the point was out of
the body, a new span begins, and it ends at the first sample above `dip`. The definitions
run over any ordered field, so the same text is run over `ℚ` and stated over `ℝ`.
Brought over from the kernel's own library (`cadrs/lean`, library `Sweep`) and restated on this
library's definitions.
-/
import BRep.Walk

namespace BRep.Exec

open Set

variable {K : Type*} [Field K] [LinearOrder K]

/-- The walk from the instant `t` to the motion's end `b`, `n` steps at most. `g t` is how
far the point is out of the body at `t`, `next t d` the instant to step to from `t` where
the point is `d` from the body's boundary. `inside` tells whether the body holds the point
as far as the walk has seen: it turns true at a sample below `-dip` and false at one above
`dip`. `count` is the spans begun so far, `riding` the steps `still` in a row. `none` where
the steps run out, or more than `rides` in a row are `still`. -/
def spansFrom (next : K → K → K) (still : K → Bool) (rides : ℕ) (dip : K) (g : K → K) (b : K) :
    ℕ → K → Bool → ℕ → ℕ → Option ℕ
  | 0, _, _, _, _ => none
  | n + 1, t, inside, count, riding =>
    if b ≤ t then some count
    else
      let d := |g t|
      let riding := if still d then riding + 1 else 0
      if rides < riding then none
      else
        let t' := min b (next t d)
        let g' := g t'
        if inside then
          if dip < g' then spansFrom next still rides dip g b n t' false count riding
          else spansFrom next still rides dip g b n t' true count riding
        else
          if g' < -dip then spansFrom next still rides dip g b n t' true (count + 1) riding
          else spansFrom next still rides dip g b n t' false count riding

/-- The number of separate spans of time, from `a` to `b`, through which the body holds the
point. -/
def spans (next : K → K → K) (still : K → Bool) (rides : ℕ) (dip : K) (g : K → K) (a b : K)
    (fuel : ℕ) : Option ℕ :=
  spansFrom next still rides dip g b fuel a (decide (g a < 0)) (if g a < 0 then 1 else 0) 0

variable {next : K → K → K} {still : K → Bool} {rides : ℕ} {dip : K} {g : K → K} {a b : K}

/-- One step of the walk, written out. -/
theorem spansFrom_succ (n : ℕ) (t : K) (inside : Bool) (count riding : ℕ) :
    spansFrom next still rides dip g b (n + 1) t inside count riding =
      if b ≤ t then some count
      else if rides < (if still |g t| then riding + 1 else 0) then none
      else if inside then
        if dip < g (min b (next t |g t|)) then
          spansFrom next still rides dip g b n (min b (next t |g t|)) false count
            (if still |g t| then riding + 1 else 0)
        else
          spansFrom next still rides dip g b n (min b (next t |g t|)) true count
            (if still |g t| then riding + 1 else 0)
      else
        if g (min b (next t |g t|)) < -dip then
          spansFrom next still rides dip g b n (min b (next t |g t|)) true (count + 1)
            (if still |g t| then riding + 1 else 0)
        else
          spansFrom next still rides dip g b n (min b (next t |g t|)) false count
            (if still |g t| then riding + 1 else 0) := by
  rw [spansFrom]

/-- The count does not fall. -/
theorem le_of_spansFrom :
    ∀ (n : ℕ) (t : K) (inside : Bool) (count riding c : ℕ),
      spansFrom next still rides dip g b n t inside count riding = some c → count ≤ c := by
  intro n
  induction n with
  | zero => intro t inside count riding c h; simp [spansFrom] at h
  | succ n ih =>
    intro t inside count riding c h
    rw [spansFrom_succ] at h
    generalize (if still |g t| then riding + 1 else 0) = r at h
    split_ifs at h
    · exact (Option.some.inj h).le
    · exact ih _ _ _ _ _ h
    · exact ih _ _ _ _ _ h
    · exact (Nat.le_succ count).trans (ih _ _ _ _ _ h)
    · exact ih _ _ _ _ _ h

variable [IsStrictOrderedRing K]

/-! ### A count of zero -/

/-- While the walk counts no span, no instant it passes over holds the point deeper than
twice `dip` and what a step can lose. -/
theorem spansFrom_zero {ρ ε : K} (hρ : ρ ≤ 1) (hε : 0 ≤ ε) (hdip : 0 ≤ dip)
    (hstep : ∀ t s, t ≤ s → s ≤ next t |g t| → |g s - g t| ≤ max (ρ * |g t|) ε) :
    ∀ (n : ℕ) (t : K) (riding : ℕ), -dip ≤ g t →
      spansFrom next still rides dip g b n t false 0 riding = some 0 →
      ∀ s ∈ Icc t b, -(2 * dip + ε) ≤ g s := by
  intro n
  induction n with
  | zero => intro t riding _ h; simp [spansFrom] at h
  | succ n ih =>
    intro t riding ht h s hs
    rw [spansFrom_succ] at h
    generalize (if still |g t| then riding + 1 else 0) = r at h
    simp only [Bool.false_eq_true, ite_false] at h
    split_ifs at h with hb hr hd
    · have hst : s = t := le_antisymm (hs.2.trans hb) hs.1
      rw [hst]
      linarith
    · exact absurd (le_of_spansFrom _ _ _ _ _ _ h) (by norm_num)
    · by_cases hcase : s ≤ next t |g t|
      · -- within the step the distance falls by no more than the step allows.
        have h1 := (abs_le.mp (hstep t s hs.1 hcase)).1
        have h2 : ρ * |g t| ≤ |g t| := mul_le_of_le_one_left (abs_nonneg _) hρ
        rcases max_cases (ρ * |g t|) ε with ⟨hm, -⟩ | ⟨hm, -⟩
        · rw [hm] at h1
          rcases abs_cases (g t) with ⟨ha, -⟩ | ⟨ha, -⟩
          · rw [ha] at h2 h1
            linarith
          · rw [ha] at h2 h1
            linarith
        · rw [hm] at h1
          linarith
      · exact ih _ r (not_lt.mp hd) h s ⟨min_le_of_right_le (not_le.mp hcase).le, hs.2⟩

/-- **A count of zero.** Where a step loses no more of the point's distance than the share
`ρ` of it, or `ε`, a walk that counts no span passed over no instant that holds the point
deeper than `2 * dip + ε`. -/
theorem spans_zero {ρ ε : K} (hρ : ρ ≤ 1) (hε : 0 ≤ ε) (hdip : 0 ≤ dip)
    (hstep : ∀ t s, t ≤ s → s ≤ next t |g t| → |g s - g t| ≤ max (ρ * |g t|) ε) {fuel : ℕ}
    (h : spans next still rides dip g a b fuel = some 0) :
    ∀ s ∈ Icc a b, -(2 * dip + ε) ≤ g s := by
  rw [spans] at h
  by_cases ha : g a < 0
  · simp only [ha, ite_true] at h
    exact absurd (le_of_spansFrom _ _ _ _ _ _ h) (by norm_num)
  · simp only [ha, ite_false, decide_false] at h
    exact spansFrom_zero hρ hε hdip hstep fuel a 0 (by linarith [not_lt.mp ha]) h

/-! ### A count above zero -/

/-- A walk whose count has gone up found an instant that holds the point. -/
theorem spansFrom_pos (hdip : 0 ≤ dip) (hmono : ∀ t d, t ≤ next t d) :
    ∀ (n : ℕ) (t : K) (inside : Bool) (count riding c : ℕ), t ≤ b →
      spansFrom next still rides dip g b n t inside count riding = some c → count < c →
      ∃ s ∈ Icc t b, g s < 0 := by
  intro n
  induction n with
  | zero => intro t inside count riding c _ h; simp [spansFrom] at h
  | succ n ih =>
    intro t inside count riding c htb h hc
    rw [spansFrom_succ] at h
    generalize (if still |g t| then riding + 1 else 0) = r at h
    have hle : t ≤ min b (next t |g t|) := le_min htb (hmono _ _)
    have hsub : ∀ s ∈ Icc (min b (next t |g t|)) b, s ∈ Icc t b :=
      fun s hs => ⟨hle.trans hs.1, hs.2⟩
    split_ifs at h with hb hr hi hd hd
    · exact absurd (Option.some.inj h) hc.ne
    · obtain ⟨s, hs, hgs⟩ := ih _ _ _ _ _ (min_le_left _ _) h hc
      exact ⟨s, hsub s hs, hgs⟩
    · obtain ⟨s, hs, hgs⟩ := ih _ _ _ _ _ (min_le_left _ _) h hc
      exact ⟨s, hsub s hs, hgs⟩
    · exact ⟨_, ⟨hle, min_le_left _ _⟩, by linarith⟩
    · obtain ⟨s, hs, hgs⟩ := ih _ _ _ _ _ (min_le_left _ _) h hc
      exact ⟨s, hsub s hs, hgs⟩

/-- **A count above zero.** A walk that counts a span found an instant that holds the point
within the body. -/
theorem spans_pos (hab : a ≤ b) (hdip : 0 ≤ dip) (hmono : ∀ t d, t ≤ next t d) {c fuel : ℕ}
    (h : spans next still rides dip g a b fuel = some (c + 1)) : ∃ s ∈ Icc a b, g s < 0 := by
  by_cases ha : g a < 0
  · exact ⟨a, ⟨le_rfl, hab⟩, ha⟩
  · rw [spans] at h
    simp only [ha, ite_false, decide_false] at h
    exact spansFrom_pos hdip hmono fuel a false 0 0 (c + 1) hab h (Nat.succ_pos c)

/-! ### The walk ends -/

/-- With a least step above zero that is never `still`, the walk ends: in as many steps as
that step goes into the time left, and one more. -/
theorem spansFrom_ends {σ : K} (hσ : 0 < σ) (hnext : ∀ t d, t + σ ≤ next t d)
    (hstill : ∀ d, still d = false) :
    ∀ (n : ℕ) (t : K) (inside : Bool) (count riding : ℕ), b - t ≤ n * σ →
      spansFrom next still rides dip g b (n + 1) t inside count riding ≠ none := by
  intro n
  induction n with
  | zero =>
    intro t inside count riding h
    have hb : b ≤ t := by simpa using h
    rw [spansFrom_succ, ite_eq_left hb]
    simp
  | succ n ih =>
    intro t inside count riding h
    rw [spansFrom_succ]
    simp only [hstill, Bool.false_eq_true, ite_false]
    split_ifs with hb hr hi hd hd
    · simp
    · exact absurd hr (Nat.not_lt_zero _)
    all_goals
      apply ih
      have hb' : t < b := not_le.mp hb
      rcases min_cases b (next t |g t|) with ⟨hm, -⟩ | ⟨hm, -⟩
      · rw [hm]
        have : (0 : K) ≤ n * σ := mul_nonneg (Nat.cast_nonneg n) hσ.le
        linarith
      · rw [hm]
        have h1 := hnext t |g t|
        push_cast at h
        linarith

/-- **The walk ends.** With a least step `σ` above zero that is never `still`, the walk
ends from any fuel above the number of such steps in the motion's time. -/
theorem spans_ends [FloorSemiring K] {σ : K} (hσ : 0 < σ) (hnext : ∀ t d, t + σ ≤ next t d)
    (hstill : ∀ d, still d = false) {fuel : ℕ} (hfuel : ⌈(b - a) / σ⌉₊ < fuel) :
    spans next still rides dip g a b fuel ≠ none := by
  obtain ⟨m, rfl⟩ := Nat.exists_eq_succ_of_ne_zero (Nat.ne_of_gt (Nat.zero_lt_of_lt hfuel))
  have h1 : (b - a) / σ ≤ m := Nat.ceil_le.mp (Nat.lt_succ_iff.mp hfuel)
  exact spansFrom_ends hσ hnext hstill m a _ _ _ ((div_le_iff₀ hσ).mp h1)

/-! ### The spans one by one -/

/-- The spans the walk counts from an instant on, each with an instant that holds the
point deeper than `dip`, and between each two an instant at which the point is farther out
than `dip`. -/
theorem spansFrom_witnesses (hdip : 0 ≤ dip) (hmono : ∀ t d, t ≤ next t d) :
    ∀ (n : ℕ) (t : K) (inside : Bool) (count riding c : ℕ), t ≤ b →
      spansFrom next still rides dip g b n t inside count riding = some c →
      ∃ l : List K, count + l.length = c ∧ (∀ s ∈ l, s ∈ Icc t b ∧ g s < -dip) ∧
        l.IsChain (fun s s' => ∃ u, s < u ∧ u < s' ∧ dip < g u) ∧
        (inside = true → ∀ s ∈ l.head?, ∃ u, t ≤ u ∧ u < s ∧ dip < g u) := by
  intro n
  induction n with
  | zero => intro t inside count riding c _ h; simp [spansFrom] at h
  | succ n ih =>
    intro t inside count riding c htb h
    rw [spansFrom_succ] at h
    generalize (if still |g t| then riding + 1 else 0) = r at h
    have hle : t ≤ min b (next t |g t|) := le_min htb (hmono _ _)
    have hsub : ∀ s ∈ Icc (min b (next t |g t|)) b, s ∈ Icc t b :=
      fun s hs => ⟨hle.trans hs.1, hs.2⟩
    split_ifs at h with hb hr hi hd hd
    · exact ⟨[], by simpa using Option.some.inj h, by simp, List.isChain_nil, by simp⟩
    · -- the span the walk was in ends here.
      obtain ⟨l, hlen, hmem, hchain, -⟩ := ih _ _ _ _ _ (min_le_left _ _) h
      refine ⟨l, hlen, fun s hs => ⟨hsub s (hmem s hs).1, (hmem s hs).2⟩, hchain, ?_⟩
      intro _ s hs
      have hs' := hmem s (List.mem_of_mem_head? hs)
      refine ⟨_, hle, lt_of_le_of_ne hs'.1.1 fun heq => ?_, hd⟩
      rw [heq] at hd
      linarith [hs'.2]
    · obtain ⟨l, hlen, hmem, hchain, hhead⟩ := ih _ _ _ _ _ (min_le_left _ _) h
      refine ⟨l, hlen, fun s hs => ⟨hsub s (hmem s hs).1, (hmem s hs).2⟩, hchain, ?_⟩
      intro _ s hs
      obtain ⟨u, hu1, hu2, hu3⟩ := hhead rfl s hs
      exact ⟨u, hle.trans hu1, hu2, hu3⟩
    · -- a new span begins here.
      obtain ⟨l, hlen, hmem, hchain, hhead⟩ := ih _ _ _ _ _ (min_le_left _ _) h
      refine ⟨min b (next t |g t|) :: l, ?_, ?_, ?_, fun h => absurd h hi⟩
      · rw [List.length_cons]
        omega
      · intro s hs
        rcases List.mem_cons.mp hs with rfl | hs
        · exact ⟨⟨hle, min_le_left _ _⟩, hd⟩
        · exact ⟨hsub s (hmem s hs).1, (hmem s hs).2⟩
      · refine hchain.cons fun s hs => ?_
        obtain ⟨u, hu1, hu2, hu3⟩ := hhead rfl s hs
        refine ⟨u, lt_of_le_of_ne hu1 fun heq => ?_, hu2, hu3⟩
        rw [← heq] at hu3
        linarith
    · obtain ⟨l, hlen, hmem, hchain, -⟩ := ih _ _ _ _ _ (min_le_left _ _) h
      exact ⟨l, hlen, fun s hs => ⟨hsub s (hmem s hs).1, (hmem s hs).2⟩, hchain,
        fun h => absurd h hi⟩

/-- **The spans one by one.** A walk that counts `c` spans passed, in order, `c` instants
that hold the point within the body, and between each two of them an instant at which the
point is farther out of the body than `dip`. -/
theorem spans_witnesses (hab : a ≤ b) (hdip : 0 ≤ dip) (hmono : ∀ t d, t ≤ next t d)
    {c fuel : ℕ} (h : spans next still rides dip g a b fuel = some c) :
    ∃ l : List K, l.length = c ∧ (∀ s ∈ l, s ∈ Icc a b ∧ g s < 0) ∧
      l.IsChain fun s s' => ∃ u, s < u ∧ u < s' ∧ dip < g u := by
  rw [spans] at h
  by_cases ha : g a < 0
  · simp only [ha, ite_true, decide_true] at h
    obtain ⟨l, hlen, hmem, hchain, hhead⟩ := spansFrom_witnesses hdip hmono _ _ _ _ _ _ hab h
    refine ⟨a :: l, ?_, ?_, ?_⟩
    · rw [List.length_cons]
      omega
    · intro s hs
      rcases List.mem_cons.mp hs with rfl | hs
      · exact ⟨⟨le_rfl, hab⟩, ha⟩
      · exact ⟨(hmem s hs).1, by linarith [(hmem s hs).2]⟩
    · refine hchain.cons fun s hs => ?_
      obtain ⟨u, hu1, hu2, hu3⟩ := hhead rfl s hs
      refine ⟨u, lt_of_le_of_ne hu1 fun heq => ?_, hu2, hu3⟩
      rw [← heq] at hu3
      linarith
  · simp only [ha, ite_false, decide_false] at h
    obtain ⟨l, hlen, hmem, hchain, -⟩ := spansFrom_witnesses hdip hmono _ _ _ _ _ _ hab h
    exact ⟨l, by omega, fun s hs => ⟨(hmem s hs).1, by linarith [(hmem s hs).2]⟩, hchain⟩

/-! ### The walk with a bound on the body's speed -/

/-- **The step.** Where the point's distance out of the body changes no faster
than `L`, a step of the share `ρ` of that distance over `L`, and no shorter than `σ`, goes
forward and loses no more of the distance than its share `ρ`, or `L * σ`. -/
theorem stepBound_of_lipschitz {L : NNReal} (hL : 0 < L) {σ ρ : ℝ} (hσ : 0 ≤ σ) {g : ℝ → ℝ}
    (hg : LipschitzWith L g) :
    (∀ t d : ℝ, t ≤ t + max σ (ρ * d / L)) ∧
      ∀ t s : ℝ, t ≤ s → s ≤ t + max σ (ρ * |g t| / L) →
        |g s - g t| ≤ max (ρ * |g t|) (L * σ) := by
  have hL' : (0 : ℝ) < L := NNReal.coe_pos.mpr hL
  refine ⟨fun t d => le_add_of_nonneg_right (le_max_of_le_left hσ), fun t s hts hs => ?_⟩
  have h1 := hg.dist_le_mul s t
  rw [Real.dist_eq, Real.dist_eq, abs_of_nonneg (sub_nonneg.mpr hts)] at h1
  have h2 : (L : ℝ) * (s - t) ≤ L * max σ (ρ * |g t| / L) :=
    mul_le_mul_of_nonneg_left (by linarith) hL'.le
  have h3 : (L : ℝ) * max σ (ρ * |g t| / L) = max (ρ * |g t|) (L * σ) := by
    rw [mul_max_of_nonneg _ _ hL'.le, max_comm]
    congr 1
    field_simp
  linarith

variable {E : Type*}

/-- A walk that counts no span tells that no instant holds the point deeper than
`2 * dip + ε`: the point is not within the sweep of the body shrunk by that much. -/
theorem not_mem_buried_of_spans {g : E → ℝ → ℝ} {a b : ℝ} {x : E} {next : ℝ → ℝ → ℝ}
    {still : ℝ → Bool} {rides : ℕ} {dip ρ ε : ℝ} (hρ : ρ ≤ 1) (hε : 0 ≤ ε) (hdip : 0 ≤ dip)
    (hstep : ∀ t s, t ≤ s → s ≤ next t |g x t| → |g x s - g x t| ≤ max (ρ * |g x t|) ε)
    {fuel : ℕ} (h : spans next still rides dip (g x) a b fuel = some 0) :
    x ∉ buried fun x (t : Icc a b) => g x t + (2 * dip + ε) := by
  rintro ⟨⟨s, hs⟩, hlt⟩
  have h1 := spans_zero hρ hε hdip hstep h s hs
  simp only at hlt
  linarith

/-- The same for that step: the point is not within the sweep of the body shrunk
by `2 * dip + L * σ`. -/
theorem not_mem_buried_of_spans_lipschitz {g : E → ℝ → ℝ} {a b : ℝ} {x : E} {L : NNReal}
    (hL : 0 < L) {σ ρ dip : ℝ} (hσ : 0 ≤ σ) (hρ : ρ ≤ 1) (hdip : 0 ≤ dip)
    (hg : LipschitzWith L (g x)) {still : ℝ → Bool} {rides fuel : ℕ}
    (h : spans (fun t d => t + max σ (ρ * d / L)) still rides dip (g x) a b fuel = some 0) :
    x ∉ buried fun x (t : Icc a b) => g x t + (2 * dip + L * σ) :=
  not_mem_buried_of_spans hρ (mul_nonneg L.coe_nonneg hσ) hdip
    (stepBound_of_lipschitz hL hσ hg).2 h

/-- A walk that counts a span tells that an instant holds the point within the body. -/
theorem mem_buried_of_spans {g : E → ℝ → ℝ} {a b : ℝ} {x : E} {next : ℝ → ℝ → ℝ}
    {still : ℝ → Bool} {rides : ℕ} {dip : ℝ} (hab : a ≤ b) (hdip : 0 ≤ dip)
    (hmono : ∀ t d, t ≤ next t d) {c fuel : ℕ}
    (h : spans next still rides dip (g x) a b fuel = some (c + 1)) :
    x ∈ buried fun x (t : Icc a b) => g x t := by
  obtain ⟨s, hs, hlt⟩ := spans_pos hab hdip hmono h
  exact ⟨⟨s, hs⟩, hlt⟩

/-- A walk that counts a span tells that the point is in the sweep. -/
theorem mem_swept_of_spans {g : E → ℝ → ℝ} {a b : ℝ} {x : E} {next : ℝ → ℝ → ℝ}
    {still : ℝ → Bool} {rides : ℕ} {dip : ℝ} (hab : a ≤ b) (hdip : 0 ≤ dip)
    (hmono : ∀ t d, t ≤ next t d) {c fuel : ℕ}
    (h : spans next still rides dip (g x) a b fuel = some (c + 1)) :
    x ∈ swept fun x (t : Icc a b) => g x t :=
  buried_subset_swept (mem_buried_of_spans hab hdip hmono h)

/-! ### The walk over the rationals is the walk over the reals -/

/-- The walk run over `ℚ` goes as the walk over `ℝ` does. -/
theorem spansFrom_cast {nextq : ℚ → ℚ → ℚ} {nextr : ℝ → ℝ → ℝ} {stillq : ℚ → Bool}
    {stillr : ℝ → Bool} {gq : ℚ → ℚ} {gr : ℝ → ℝ} (hnext : ∀ t d : ℚ, nextr t d = nextq t d)
    (hstill : ∀ d : ℚ, stillr d = stillq d) (hg : ∀ q : ℚ, gr q = gq q) (rides : ℕ)
    (dip b : ℚ) :
    ∀ (n : ℕ) (t : ℚ) (inside : Bool) (count riding : ℕ),
      spansFrom nextr stillr rides (dip : ℝ) gr (b : ℝ) n (t : ℝ) inside count riding =
        spansFrom nextq stillq rides dip gq b n t inside count riding := by
  intro n
  induction n with
  | zero => intro t inside count riding; rw [spansFrom, spansFrom]
  | succ n ih =>
    intro t inside count riding
    have hd : |gr t| = ((|gq t| : ℚ) : ℝ) := by rw [hg, Rat.cast_abs]
    have ht : min (b : ℝ) (nextr t |gr t|) = ((min b (nextq t |gq t|) : ℚ) : ℝ) := by
      rw [hd, hnext, Rat.cast_min]
    rw [spansFrom_succ, spansFrom_succ, ht, hd, hstill, hg]
    simp only [ih, Rat.cast_le, Rat.cast_lt, ← Rat.cast_neg]

/-- **The walk over the rationals is the walk over the reals.** What is run over `ℚ` is
what the theorems over `ℝ` are about. -/
theorem spans_cast {nextq : ℚ → ℚ → ℚ} {nextr : ℝ → ℝ → ℝ} {stillq : ℚ → Bool}
    {stillr : ℝ → Bool} {gq : ℚ → ℚ} {gr : ℝ → ℝ} (hnext : ∀ t d : ℚ, nextr t d = nextq t d)
    (hstill : ∀ d : ℚ, stillr d = stillq d) (hg : ∀ q : ℚ, gr q = gq q) (rides : ℕ)
    (dip a b : ℚ) (fuel : ℕ) :
    spans nextr stillr rides (dip : ℝ) gr (a : ℝ) (b : ℝ) fuel =
      spans nextq stillq rides dip gq a b fuel := by
  rw [spans, spans, spansFrom_cast hnext hstill hg, hg]
  simp only [Rat.cast_lt_zero]

end BRep.Exec
