/-
The search's shortcuts: each loses no crease, and each is the most its answer allows.

The search for creases asks of a patch whether the body holds it within itself whole, and of
a point whether any instant holds it. Each answer costs a walk through the whole motion. The
theorems here let one answer stand for the points and the instants around it, and say that
it stands for no more: a wider ball or a longer stride is wrong for some body that gives the
same answer. `visits_mono` says a bound that clears more never costs the search a box, and
`search_add` that the search may be made in two runs, the second of every box at once, and
`spread_step_skip` that the count is carried about an edge from that edge's pieces only.
-/
module

public import Sweep.Search
public import Sweep.Exec.About

@[expose] public section

namespace Sweep

open Set

variable {E T B : Type*}

/-- Some instant holds `x` deeper within the body than `n`. -/
def HeldDeeper (g : E → T → ℝ) (x : E) (n : ℝ) : Prop := ∃ t, g x t < -n

theorem buried_iff_heldDeeper {g : E → T → ℝ} {x : E} : x ∈ buried g ↔ HeldDeeper g x 0 := by
  simp [buried, HeldDeeper]

/-- A point held deeper is held at every lesser depth. -/
theorem HeldDeeper.mono {g : E → T → ℝ} {x : E} {n m : ℝ} (h : HeldDeeper g x n) (hm : m ≤ n) :
    HeldDeeper g x m := by
  obtain ⟨t, ht⟩ := h
  exact ⟨t, by linarith⟩

/-! ### A stand-in for the body -/

/-- **A stand-in for the body.** Where `g'` strays from `g` by `e` at most (the kernel's
mesh of the body, by its deflection), a point the stand-in holds deeper than `n + e` the body
holds deeper than `n`. -/
theorem HeldDeeper.of_standIn {g g' : E → T → ℝ} {e : ℝ} (he : ∀ x t, |g' x t - g x t| ≤ e) {x : E} {n : ℝ}
    (h : HeldDeeper g' x (n + e)) : HeldDeeper g x n := by
  obtain ⟨t, ht⟩ := h
  have h1 := (abs_le.mp (he x t)).1
  exact ⟨t, by linarith⟩

/-- **The stand-in says no, too.** A point the stand-in holds no deeper than `n - e` at any
instant the body holds no deeper than `n`. -/
theorem not_heldDeeper_of_standIn {g g' : E → T → ℝ} {e : ℝ} (he : ∀ x t, |g' x t - g x t| ≤ e) {x : E} {n : ℝ}
    (h : ¬ HeldDeeper g' x (n - e)) : ¬ HeldDeeper g x n := by
  rintro ⟨t, ht⟩
  apply h
  have h1 := (abs_le.mp (he x t)).2
  exact ⟨t, by linarith⟩

/-! ### One answer for the points around it -/

section Space

variable [PseudoMetricSpace E] {g g' : E → T → ℝ} {K : NNReal}

/-- **One answer tells the points around it.** A point held deeper than `n` has every point
within `d` of it held deeper than `n - K * d`, by the same instant. -/
theorem HeldDeeper.near (hg : ∀ t, LipschitzWith K fun x => g x t) {c x : E} {n d : ℝ}
    (h : HeldDeeper g c n) (hx : dist x c ≤ d) : HeldDeeper g x (n - K * d) := by
  obtain ⟨t, ht⟩ := h
  refine ⟨t, ?_⟩
  have h1 := (hg t).dist_le_mul x c
  rw [Real.dist_eq] at h1
  have h2 : (K : ℝ) * dist x c ≤ K * d := mul_le_mul_of_nonneg_left hx K.coe_nonneg
  have h3 := (abs_le.mp h1).2
  linarith

/-- **And tells where there is no answer to be had.** A point no instant holds deeper than
`n` has none within `d` of it held deeper than `n + K * d`: the walk through the motion is
saved for them too. -/
theorem not_heldDeeper_near (hg : ∀ t, LipschitzWith K fun x => g x t) {c x : E} {n d : ℝ}
    (h : ¬ HeldDeeper g c n) (hx : dist x c ≤ d) : ¬ HeldDeeper g x (n + K * d) := by
  intro hd
  apply h
  have h1 := hd.near hg (x := c) (d := d) (by rwa [dist_comm])
  simpa using h1

/-- A patch within `r` of a point held deeper than `K * r` is buried whole. -/
theorem subset_buried_of_heldDeeper (hg : ∀ t, LipschitzWith K fun x => g x t) {c : E}
    {r : ℝ} (h : HeldDeeper g c (K * r)) {A : Set E} (hA : A ⊆ Metric.closedBall c r) :
    A ⊆ buried g := by
  obtain ⟨t, ht⟩ := h
  exact hA.trans (closedBall_subset_buried hg ht)

/-- **The shortcut loses no crease.** A pair is cleared where one of its patches lies within
`r` of a point the stand-in holds deeper than `K * r + e`: the point may be the patch's own
middle, the middle of the patch it was halved from, or the place the pair's two patches
cross. -/
theorem disjoint_of_heldDeeper (hg : ∀ t, LipschitzWith K fun x => g x t) {e : ℝ}
    (he : ∀ x t, |g' x t - g x t| ≤ e) {c : E} {r : ℝ} (h : HeldDeeper g' c (K * r + e))
    {A : Set E} (hA : A ⊆ Metric.closedBall c r) (A' : Set E) :
    Disjoint (A ∩ A') {x | Bare g x} :=
  Set.disjoint_left.mpr fun _ hx hb =>
    not_bare_iff.mpr (subset_buried_of_heldDeeper hg (h.of_standIn he) hA hx.1) hb

end Space

/-- **No wider ball.** A point held at the depth `d` clears the ball of every radius under
`d / K` about it (`closedBall_subset_buried`). Some body that gives the same answer has a
bare point at `d / K`: the answer clears no wider ball. -/
theorem ball_widest {K : NNReal} (hK : 0 < K) (d : ℝ) :
    ∃ g : ℝ → Unit → ℝ,
      (∀ t, LipschitzWith K fun x => g x t) ∧ g 0 () = -d ∧ Bare g (d / K) := by
  have hK' : (0 : ℝ) < K := by exact_mod_cast hK
  refine ⟨fun x _ => K * |x| - d, fun _ => LipschitzWith.of_dist_le_mul fun x y => ?_,
    by simp, fun _ => ?_⟩
  · rw [Real.dist_eq, Real.dist_eq]
    have h1 : (K : ℝ) * |x| - d - (K * |y| - d) = K * (|x| - |y|) := by ring
    rw [h1, abs_mul, abs_of_nonneg K.coe_nonneg]
    exact mul_le_mul_of_nonneg_left (abs_abs_sub_abs_le_abs_sub x y) K.coe_nonneg
  · have h1 : (K : ℝ) * |d / K| = |d| := by
      rw [abs_div, abs_of_pos hK']
      field_simp
    show 0 ≤ (K : ℝ) * |d / K| - d
    rw [h1]
    linarith [le_abs_self d]

/-! ### One answer for the instants around it -/

section Time

variable {g : E → ℝ → ℝ} {L : NNReal} {x : E}

/-- **A stride through the motion.** Where an instant leaves `x` shallower than the depth
`n` by `m`, and `x` moves in the body no faster than `L`, no instant within `m / L` of it
holds `x` deeper than `n`: the walk steps over them all. -/
theorem no_hold_near (hL : LipschitzWith L (g x)) {s n m : ℝ} (h : -n + m ≤ g x s) {t : ℝ}
    (ht : L * |t - s| ≤ m) : -n ≤ g x t := by
  have h1 := hL.dist_le_mul t s
  rw [Real.dist_eq, Real.dist_eq] at h1
  have h3 := (abs_le.mp h1).1
  linarith

end Time

/-- **No longer stride.** Some motion that gives the same answer under the same bound holds
the point deeper than `n` at every instant farther off than `m / L`: the stride is the
longest the answer allows. -/
theorem stride_longest {L : NNReal} (hL : 0 < L) (n m : ℝ) :
    ∃ g : ℝ → ℝ, LipschitzWith L g ∧ g 0 = -n + m ∧ ∀ t, m / L < |t| → g t < -n := by
  have hL' : (0 : ℝ) < L := by exact_mod_cast hL
  refine ⟨fun t => -n + m - L * |t|, LipschitzWith.of_dist_le_mul fun s t => ?_, by simp,
    fun t ht => ?_⟩
  · rw [Real.dist_eq, Real.dist_eq]
    have h1 : -n + m - L * |s| - (-n + m - L * |t|) = L * (|t| - |s|) := by ring
    rw [h1, abs_mul, abs_of_nonneg L.coe_nonneg, abs_sub_comm s t]
    exact mul_le_mul_of_nonneg_left (abs_abs_sub_abs_le_abs_sub t s) L.coe_nonneg
  · have h1 : m < L * |t| := by
      rw [div_lt_iff₀ hL'] at ht
      linarith
    show -n + m - L * |t| < -n
    linarith

/-! ### What a bound that clears more costs -/

section Visits

variable {clear clear' small : B → Bool} {split : B → List B}

/-- The boxes the search looks at. -/
def visits (clear small : B → Bool) (split : B → List B) : ℕ → B → ℕ
  | 0, _ => 1
  | n + 1, b =>
    if clear b then 1
    else if small b then 1
    else 1 + ((split b).map (visits clear small split n)).sum

/-- **A bound that clears more costs no box.** -/
theorem visits_mono (h : ∀ b, clear b = true → clear' b = true) :
    ∀ (n : ℕ) (b : B), visits clear' small split n b ≤ visits clear small split n b := by
  intro n
  induction n with
  | zero =>
    intro b
    simp [visits]
  | succ n ih =>
    intro b
    rw [visits, visits]
    rcases h1 : clear b with _ | _
    · rcases h2 : clear' b with _ | _
      · rcases h3 : small b with _ | _
        · simpa using List.sum_le_sum fun c _ => ih c
        · simp
      · rcases h3 : small b with _ | _ <;> simp
    · simp [h b h1]

/-- **And keeps no box more.** -/
theorem search_mono (h : ∀ b, clear b = true → clear' b = true) :
    ∀ (n : ℕ) (b : B), ∀ c ∈ search clear' small split n b, c ∈ search clear small split n b := by
  intro n
  induction n with
  | zero =>
    intro b c hc
    simpa [search] using hc
  | succ n ih =>
    intro b c hc
    rw [search] at hc ⊢
    rcases h1 : clear b with _ | _
    · rcases h2 : clear' b with _ | _
      · rw [h2] at hc
        rcases h3 : small b with _ | _
        · rw [h3] at hc
          simp only [Bool.false_eq_true, ↓reduceIte] at hc ⊢
          obtain ⟨d, hd, hcd⟩ := List.mem_flatMap.mp hc
          exact List.mem_flatMap.mpr ⟨d, hd, ih d c hcd⟩
        · rw [h3] at hc
          simpa using hc
      · rw [h2] at hc
        simp at hc
    · rw [h b h1] at hc
      simp at hc

/-- A box the search keeps for being small it keeps at any depth. -/
theorem search_of_small {b : B} (hc : clear b = false) (hs : small b = true) (m : ℕ) :
    search clear small split m b = [b] := by
  cases m with
  | zero => rfl
  | succ m => simp [search, hc, hs]

/-- **The search in two runs.** The search `n + m` deep is the search `n` deep and then the
search `m` deep of each box that one kept: the first run is made in turn and the second of
every box at once, to the same end. -/
theorem search_add (clear small : B → Bool) (split : B → List B) (n m : ℕ) :
    ∀ b : B, search clear small split (n + m) b =
      (search clear small split n b).flatMap (search clear small split m) := by
  induction n with
  | zero =>
    intro b
    simp [search]
  | succ n ih =>
    intro b
    rw [Nat.add_right_comm, search, search]
    rcases h1 : clear b with _ | _
    · rcases h2 : small b with _ | _
      · simp only [Bool.false_eq_true, ↓reduceIte, List.flatMap_assoc]
        exact List.flatMap_congr fun c _ => ih c
      · simp [search_of_small h1 h2]
    · simp

/-- The search in runs at most `top` deep, as the kernel makes it (`Cells::run`): a run of
the box, then a run of every box it kept, until `left` levels are spent. Each run's boxes
are held only while it is searched. -/
def runs (clear small : B → Bool) (split : B → List B) (top : ℕ) (left : ℕ) (b : B) :
    List B :=
  if _h : left ≤ top ∨ top = 0 then search clear small split left b
  else (search clear small split top b).flatMap fun c => runs clear small split top (left - top) c
termination_by left
decreasing_by omega

/-- **The search in runs is the search.** However deep each run, the boxes kept are those
of the one search `left` deep, in the same order. -/
theorem runs_eq_search (clear small : B → Bool) (split : B → List B) (top : ℕ) :
    ∀ (left : ℕ) (b : B), runs clear small split top left b = search clear small split left b := by
  intro left
  induction left using Nat.strong_induction_on with
  | _ left ih =>
    intro b
    rw [runs]
    split_ifs with h
    · rfl
    · have hlt : left - top < left := by omega
      have hsum : left = top + (left - top) := by omega
      rw [List.flatMap_congr fun c _ => ih (left - top) hlt c]
      conv_rhs => rw [hsum]
      exact (search_add clear small split top (left - top) b).symm

end Visits

/-! ### An edge looked at from its own pieces -/

/-- A fold that leaves its state as it is at the entries failing a test is the fold over the
entries that pass it. -/
theorem foldl_skip {α β : Type*} (p : α → Bool) (f : β → α → β)
    (h : ∀ s a, p a = false → f s a = s) (l : List α) (s : β) :
    (l.filter p).foldl f s = l.foldl f s := by
  induction l generalizing s with
  | nil => rfl
  | cons a l ih =>
    rcases hp : p a with _ | _
    · simp [List.filter, hp, h s a hp, ih]
    · simp [List.filter, hp, ih]

/-- **An edge is looked at only from its own pieces.** What a piece `k` on the boundary
tells about every edge (`Exec.spreadLoop`'s step) it tells about the edges that hold `k`:
the others are passed over, which the kernel does by a list of each piece's edges. -/
theorem spread_step_skip (edges : Array (List (ℕ × ℤ))) (k : ℕ) (s : Exec.Spread) :
    (((List.range edges.size).filter fun i => (edges.getD i []).any fun r => r.1 == k).foldl
        (fun s i =>
          match (edges.getD i []).find? (fun r => r.1 == k) with
          | none => s
          | some r0 => (edges.getD i []).foldl (Exec.tell i k r0.2) s) s) =
      (List.range edges.size).foldl
        (fun s i =>
          match (edges.getD i []).find? (fun r => r.1 == k) with
          | none => s
          | some r0 => (edges.getD i []).foldl (Exec.tell i k r0.2) s) s := by
  refine foldl_skip _ _ (fun s i hi => ?_) _ s
  have : (edges.getD i []).find? (fun r => r.1 == k) = none := by
    rw [List.find?_eq_none]
    intro r hr
    have := List.any_eq_false.mp hi r hr
    simpa using this
  simp only [this]

/-! ### A fold told by the first theta that is not below zero -/

/-- **One theta tells a patch is not folded.** A patch's contact is taken for folded in all
over it where each theta asked of it, raised by the patch's bend, is below zero
(`Patch::folded`). The bend is not below zero, so one theta that is not tells the answer:
the thetas after it are not asked. -/
theorem not_folded_of_nonneg {ι : Type*} {s : Finset ι} {θ : ι → ℝ} {bend : ℝ}
    (hb : 0 ≤ bend) {i : ι} (hi : i ∈ s) (h : 0 ≤ θ i) : ¬ ∀ j ∈ s, θ j + bend < 0 := by
  intro H
  have := H i hi
  linarith

/-! ### Two triangles a plane parts -/

section Side

variable {V : Type*} [AddCommGroup V] [Module ℝ V]

/-- **A triangle on one side of another's plane.** Where the corners `X` of one flat piece
all lie on one side of a plane (`c < f x`) that holds the corners `Y` of another, the two
pieces have no point in common: no side of either passes through the other, and the test of
each side against each triangle is not made (`Patch::pierced`). -/
theorem disjoint_of_side (f : V →ₗ[ℝ] ℝ) (c : ℝ) {X Y : Set V} (hX : ∀ x ∈ X, c < f x)
    (hY : ∀ y ∈ Y, f y = c) : Disjoint (convexHull ℝ X) (convexHull ℝ Y) := by
  have h1 : convexHull ℝ X ⊆ {x | c < f x} :=
    convexHull_min (fun x hx => hX x hx) (convex_halfSpace_gt f.isLinear c)
  have h2 : convexHull ℝ Y ⊆ {x | f x = c} :=
    convexHull_min (fun y hy => hY y hy) (convex_hyperplane f.isLinear c)
  refine Set.disjoint_left.mpr fun x hx hy => ?_
  have a : c < f x := h1 hx
  have b : f x = c := h2 hy
  linarith

end Side

/-! ### A depth asked without the nearest point -/

section Near

variable {P : Type*} [PseudoMetricSpace P] {G : P → ℝ}

/-- **A boundary point nearer than the depth says no.** `G` is how far a point is out of
the body in the body's own frame. A point with a point of the boundary nearer than `n` is
not held deeper than `n`: the search stops at the first such point it meets, without looking
for the nearest (`MeshDistance::deeper`). -/
theorem not_deeper_of_near (hG : LipschitzWith 1 G) {p q : P} {n : ℝ} (hq : G q = 0)
    (hp : dist p q < n) : ¬ G p < -n := by
  have h1 := hG.dist_le_mul p q
  rw [Real.dist_eq, hq] at h1
  have h2 := (abs_le.mp h1).1
  simp only [NNReal.coe_one, one_mul, sub_zero] at h2
  intro h
  linarith

/-- **A stride by how far the point has moved.** Where a point seated at `p` in the body's
frame is no deeper than `n` less `m`, it is not deeper than `n` at any seat nearer `p` than
`m`: the samples of the motion at which it sits so near are passed over, however many
(`Env::next_within`). -/
theorem no_hold_within (hG : LipschitzWith 1 G) {p q : P} {n m : ℝ} (h : -n + m ≤ G p)
    (hq : dist q p < m) : -n < G q := by
  have h1 := hG.dist_le_mul q p
  rw [Real.dist_eq] at h1
  have h2 := (abs_le.mp h1).1
  simp only [NNReal.coe_one, one_mul] at h2
  linarith

end Near

/-! ### The walk finds the first deep sample, whatever its strides -/

section Stride

variable {deep : ℕ → Bool} {next next' : ℕ → ℕ} {N : ℕ}

/-- The walk through the samples of the motion (`Env::held_deeper`): from `k`, the first
sample found deep, each sample not deep followed by the one `next` gives. -/
def stride (deep : ℕ → Bool) (next : ℕ → ℕ) (N : ℕ) : ℕ → ℕ → Option ℕ
  | 0, _ => none
  | fuel + 1, k =>
    if N ≤ k then none else if deep k then some k else stride deep next N fuel (next k)

/-- What the walk finds is deep, and no sample before it from where it set out is. -/
theorem stride_some (hs : ∀ k j, deep k = false → k < j → j < next k → deep j = false) :
    ∀ (fuel k i : ℕ), stride deep next N fuel k = some i →
      i < N ∧ deep i = true ∧ ∀ j, k ≤ j → j < i → deep j = false := by
  intro fuel
  induction fuel with
  | zero =>
    intro k i h
    simp [stride] at h
  | succ fuel ih =>
    intro k i h
    rw [stride] at h
    by_cases h1 : N ≤ k
    · simp [h1] at h
    · by_cases h2 : deep k = true
      · simp only [h1, h2, ↓reduceIte, Option.some.injEq] at h
        subst h
        exact ⟨by omega, h2, fun j hj hji => by omega⟩
      · simp only [h1, h2, ↓reduceIte, Bool.false_eq_true] at h
        have h2' : deep k = false := by simpa using h2
        obtain ⟨hi, hd, hall⟩ := ih (next k) i h
        refine ⟨hi, hd, fun j hj hji => ?_⟩
        by_cases hjk : j = k
        · subst hjk
          exact h2'
        · by_cases hjn : j < next k
          · exact hs k j h2' (by omega) hjn
          · exact hall j (by omega) hji

/-- Where the walk finds none, no sample from where it set out is deep. -/
theorem stride_none (hn : ∀ k, k < next k)
    (hs : ∀ k j, deep k = false → k < j → j < next k → deep j = false) :
    ∀ (fuel k : ℕ), N ≤ k + fuel → stride deep next N fuel k = none →
      ∀ j, k ≤ j → j < N → deep j = false := by
  intro fuel
  induction fuel with
  | zero =>
    intro k hk _ j hj hjN
    omega
  | succ fuel ih =>
    intro k hk h j hj hjN
    rw [stride] at h
    by_cases h1 : N ≤ k
    · omega
    · by_cases h2 : deep k = true
      · simp [h1, h2] at h
      · simp only [h1, h2, ↓reduceIte, Bool.false_eq_true] at h
        have h2' : deep k = false := by simpa using h2
        have hk' : N ≤ next k + fuel := by have := hn k; omega
        by_cases hjk : j = k
        · subst hjk
          exact h2'
        · by_cases hjn : j < next k
          · exact hs k j h2' (by omega) hjn
          · exact ih (next k) hk' h j (by omega) hjN

/-- **The walk's answer does not hang on its strides.** Two walks, each passing over only
samples that are not deep, find the same sample: the first that is deep. So a longer stride
(`no_hold_within`) changes what the walk costs and not what it tells. -/
theorem stride_eq (hn : ∀ k, k < next k)
    (hs : ∀ k j, deep k = false → k < j → j < next k → deep j = false)
    (hn' : ∀ k, k < next' k)
    (hs' : ∀ k j, deep k = false → k < j → j < next' k → deep j = false) :
    stride deep next N N 0 = stride deep next' N N 0 := by
  rcases h : stride deep next N N 0 with _ | i <;>
    rcases h' : stride deep next' N N 0 with _ | i'
  · rfl
  · obtain ⟨hi, hd, _⟩ := stride_some hs' N 0 i' h'
    have := stride_none hn hs N 0 (by omega) h i' (by omega) hi
    simp [this] at hd
  · obtain ⟨hi, hd, _⟩ := stride_some hs N 0 i h
    have := stride_none hn' hs' N 0 (by omega) h' i (by omega) hi
    simp [this] at hd
  · obtain ⟨_, hd, ha⟩ := stride_some hs N 0 i h
    obtain ⟨_, hd', ha'⟩ := stride_some hs' N 0 i' h'
    rcases Nat.lt_trichotomy i i' with hlt | heq | hgt
    · have := ha' i (by omega) hlt
      simp [this] at hd
    · rw [heq]
    · have := ha i' (by omega) hgt
      simp [this] at hd'

end Stride

/-! ### A bound asked first -/

/-- **The bounds in any order.** A pair one of two bounds clears is cleared whichever is
asked first: the cheaper is asked first (`Cells::tell`, the plane before the patches'
places in their sheets). -/
theorem clear_comm (a b : Bool) : (a || b) = (b || a) := Bool.or_comm a b

/-! ### A square about each cell, by rows and then by columns -/

/-- **A square stamped is a spread along rows, then along columns.** A cell `(i, j)` of a
raster lies in the square `m` wide about some marked cell exactly where some row within `m`
of `j` has a marked cell within `m` of `i`: the squares are not stamped one by one
(`Outline::of`). -/
theorem square_iff_rows_cols (S : Set (ℤ × ℤ)) (m i j : ℤ) :
    (∃ c ∈ S, |i - c.1| ≤ m ∧ |j - c.2| ≤ m) ↔
      ∃ j', |j - j'| ≤ m ∧ ∃ c ∈ S, c.2 = j' ∧ |i - c.1| ≤ m := by
  constructor
  · rintro ⟨c, hc, hi, hj⟩
    exact ⟨c.2, hj, c, hc, rfl, hi⟩
  · rintro ⟨j', hj, c, hc, rfl, hi⟩
    exact ⟨c, hc, hi, hj⟩

end Sweep
