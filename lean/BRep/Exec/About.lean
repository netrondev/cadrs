/-
The count across the pieces about an edge, and from piece to piece, in the form a program runs.

Across one piece of a sheet the count changes by one (`BRep.count_eq_add_one`), so going
round an edge the counts of the wedges between the pieces follow from which way each piece
faces, and each piece's count on its low side with them. A piece with zero on its low side
is boundary, and it tells the count of every other piece about each of its edges.
`about` is the first; `spread` carries a witness's count to the pieces that have no
witness of their own.
Brought over from the kernel's own library (`cadrs/lean`, library `Sweep`) and restated on this
library's definitions.
-/
import BRep.Count

namespace BRep.Exec

/-- The count on the low side of each piece about an edge, in order round it, from the
count `c` of the wedge before the first. `up` tells whether the count goes up by one across
the piece, else down by one. -/
def lowsFrom : ℤ → List Bool → List ℤ
  | _, [] => []
  | c, up :: ups =>
    let c' := if up then c + 1 else c - 1
    min c c' :: lowsFrom c' ups

/-- Each piece's count on its low side, above the count of the wedge before the first
piece. `none` where the pieces do not close up: going once round does not bring the count
back. -/
def about (ups : List Bool) : Option (List ℤ) :=
  if ups.foldl (fun c up => if up then c + 1 else c - 1) (0 : ℤ) = 0 then some (lowsFrom 0 ups)
  else none

/-- Going round from the count `c`, the count after the pieces is `c` and what the wedges'
counts `w` change by. -/
theorem foldl_about : ∀ (ups : List Bool) (w : ℕ → ℤ) (c : ℤ),
    (∀ i (h : i < ups.length), w (i + 1) = w i + if ups[i] then 1 else -1) →
      ups.foldl (fun c up => if up then c + 1 else c - 1) c = c + (w ups.length - w 0) := by
  intro ups
  induction ups with
  | nil => intro w c _; simp
  | cons up ups ih =>
    intro w c hw
    have h0 := hw 0 (by simp)
    have ih' := ih (fun i => w (i + 1)) (if up then c + 1 else c - 1) fun i h => by
      have h1 := hw (i + 1) (Nat.succ_lt_succ h)
      rwa [List.getElem_cons_succ] at h1
    rw [List.foldl_cons, ih']
    simp only [List.getElem_cons_zero] at h0
    simp only [List.length_cons]
    cases up <;> simp at h0 ⊢ <;> omega

/-- From the count `c`, each piece's low side is the lower of the two wedges beside it. -/
theorem lowsFrom_spec : ∀ (ups : List Bool) (w : ℕ → ℤ) (c : ℤ),
    (∀ i (h : i < ups.length), w (i + 1) = w i + if ups[i] then 1 else -1) →
      (lowsFrom c ups).length = ups.length ∧
        ∀ i < ups.length, (lowsFrom c ups)[i]? = some (c + (min (w i) (w (i + 1)) - w 0)) := by
  intro ups
  induction ups with
  | nil => intro w c _; simp [lowsFrom]
  | cons up ups ih =>
    intro w c hw
    have h0 := hw 0 (by simp)
    obtain ⟨hlen, hget⟩ := ih (fun i => w (i + 1)) (if up then c + 1 else c - 1) fun i h => by
      have h1 := hw (i + 1) (Nat.succ_lt_succ h)
      rwa [List.getElem_cons_succ] at h1
    simp only [List.getElem_cons_zero] at h0
    refine ⟨by simp [lowsFrom, hlen], fun i hi => ?_⟩
    cases i with
    | zero =>
      rw [lowsFrom, List.getElem?_cons_zero]
      cases up <;> simp at h0 ⊢ <;> omega
    | succ i =>
      rw [lowsFrom, List.getElem?_cons_succ, hget i (by simpa using hi)]
      cases up <;> simp at h0 ⊢ <;> omega

/-- **The count about an edge.** With `w i` the count in the wedge before piece `i`, the
pieces fail to close up exactly where the count does not come back, and each piece's entry
is the lower of the counts of the two wedges beside it, above the first wedge's. -/
theorem about_spec {ups : List Bool} {w : ℕ → ℤ}
    (hw : ∀ i (h : i < ups.length), w (i + 1) = w i + if ups[i] then 1 else -1) :
    (about ups = none ↔ w ups.length ≠ w 0) ∧
      ∀ l, about ups = some l → l.length = ups.length ∧
        ∀ i < ups.length, l[i]? = some (min (w i) (w (i + 1)) - w 0) := by
  have hfold := foldl_about ups w 0 hw
  have hlows := lowsFrom_spec ups w 0 hw
  rw [about]
  constructor
  · rw [hfold]
    constructor
    · intro h heq
      rw [heq] at h
      simp at h
    · intro h
      rw [ite_eq_right fun h0 => h (by omega)]
  · intro l hl
    split_ifs at hl
    · rw [← Option.some.inj hl]
      refine ⟨hlows.1, fun i hi => ?_⟩
      rw [hlows.2 i hi, zero_add]

/-- **The count about an edge, in space.** Go round an edge through the points `p 0`, `p 1`,
and so on, one in each wedge between the pieces. From `p i` to `p (i + 1)` a connected set
`Q i` leads across the sheet of the span `j i` and meets the sheet of no other span, and
`ups[i]` tells whether the solid holds the second point during that span and not the first, or
the first and not the second. Then `about` gives each piece the true count on its low side,
above the count at `p 0`; and if the way round ends where it began, it always gives an
answer. -/
theorem about_count {E T ι : Type*} [Fintype ι] [TopologicalSpace E] [TopologicalSpace T]
    {g : E → T → ℝ} (hg : Continuous (Function.uncurry g)) {W : ι → Set T}
    (hW : ∀ i, IsCompact (W i)) {ups : List Bool} {p : ℕ → E} {j : ℕ → ι} {Q : ℕ → Set E}
    (hQ : ∀ i < ups.length, IsPreconnected (Q i))
    (hclear : ∀ i < ups.length, ∀ k, k ≠ j i → Disjoint (Q i) (shell fun x (t : W k) => g x t))
    (hp : ∀ i < ups.length, p i ∈ Q i ∧ p (i + 1) ∈ Q i)
    (hup : ∀ i (h : i < ups.length), ups[i] = true →
      p i ∉ sweptOn g (W (j i)) ∧ p (i + 1) ∈ sweptOn g (W (j i)))
    (hdown : ∀ i (h : i < ups.length), ups[i] = false →
      p i ∈ sweptOn g (W (j i)) ∧ p (i + 1) ∉ sweptOn g (W (j i))) :
    (p ups.length = p 0 → about ups ≠ none) ∧
      ∀ l, about ups = some l → l.length = ups.length ∧ ∀ i < ups.length,
        l[i]? = some (min (count g W (p i) : ℤ) (count g W (p (i + 1))) - count g W (p 0)) := by
  have hw : ∀ i (h : i < ups.length), (count g W (p (i + 1)) : ℤ) =
      count g W (p i) + if ups[i] then 1 else -1 := by
    intro i h
    cases hb : ups[i]
    · obtain ⟨h1, h2⟩ := hdown i h hb
      have h3 := count_eq_add_one hg hW (hQ i h) (hclear i h) (hp i h).2 (hp i h).1 h2 h1
      simp only [Bool.false_eq_true, ite_false]
      omega
    · obtain ⟨h1, h2⟩ := hup i h hb
      have h3 := count_eq_add_one hg hW (hQ i h) (hclear i h) (hp i h).1 (hp i h).2 h1 h2
      simp only [ite_true]
      omega
  obtain ⟨h1, h2⟩ := about_spec (w := fun i => (count g W (p i) : ℤ)) hw
  refine ⟨fun hclose hnone => h1.1 hnone ?_, h2⟩
  show (count g W (p ups.length) : ℤ) = count g W (p 0)
  rw [hclose]

/-! ### From piece to piece -/

/-- The spread's state: each piece's count on its low side where it has been told, the
places where two pieces disagreed, and the pieces with zero on their low side that have yet
to tell the pieces about their edges. -/
structure Spread where
  low : Array (Option ℕ)
  torn : List (ℕ × ℕ × ℕ)
  queue : List ℕ

/-- What piece `k` (count zero on its low side, `base` its entry about edge `i`) tells the
piece of entry `r`. -/
def tell (i k : ℕ) (base : ℤ) (s : Spread) (r : ℕ × ℤ) : Spread :=
  let theirs := r.2 - base
  match s.low[r.1]? with
  | some (some low) =>
    if decide (low = 0) != decide (theirs = 0) then
      { s with torn := s.torn ++ [(i, min k r.1, max k r.1)] }
    else s
  | _ =>
    if theirs < 0 then { s with torn := s.torn ++ [(i, min k r.1, max k r.1)] }
    else
      { s with
        low := s.low.setIfInBounds r.1 (some theirs.toNat)
        queue := if theirs = 0 then s.queue ++ [r.1] else s.queue }

/-- The spread, `n` pieces deep at most: the first piece waiting tells the pieces about
each of its edges, in the edges' order and then in the order round the edge. -/
def spreadLoop (edges : Array (List (ℕ × ℤ))) : ℕ → Spread → Spread
  | 0, s => s
  | n + 1, s =>
    match s.queue with
    | [] => s
    | k :: rest =>
      spreadLoop edges n
        ((List.range edges.size).foldl
          (fun s i =>
            let l := edges.getD i []
            match l.find? (fun r => r.1 == k) with
            | none => s
            | some r0 => l.foldl (tell i k r0.2) s)
          { s with queue := rest })

/-- The spread of the count from the pieces told by a witness. `low[k]` is piece `k`'s
count on its low side where a witness told it, `edges[i]` the pieces about edge `i` with
their low counts above a common base (the answer of `about`), empty where the edge says
nothing. Gives every piece's count that follows, and the places `(edge, piece, piece)`
where two pieces disagree. -/
def spread (edges : Array (List (ℕ × ℤ))) (low : Array (Option ℕ)) :
    Array (Option ℕ) × List (ℕ × ℕ × ℕ) :=
  let seeds := (List.range low.size).filter fun k => low[k]? == some (some 0)
  let s := spreadLoop edges (low.size + 1) ⟨low, [], seeds⟩
  (s.low, s.torn)

/-- A state that agrees with the true counts: nothing is torn, each count told is the true
one, and each piece waiting has zero on its low side. -/
def Spread.Agrees (truth : ℕ → ℕ) (s : Spread) : Prop :=
  s.torn = [] ∧ (∀ (j v : ℕ), s.low[j]? = some (some v) → v = truth j) ∧
    ∀ k ∈ s.queue, truth k = 0

/-- A state that keeps what another told: as many pieces, and each count told. -/
def Spread.Keeps (s s' : Spread) : Prop :=
  s'.low.size = s.low.size ∧
    ∀ (j v : ℕ), s.low[j]? = some (some v) → s'.low[j]? = some (some v)

theorem Spread.Keeps.refl (s : Spread) : s.Keeps s :=
  ⟨rfl, fun _ _ h => h⟩

theorem Spread.Keeps.trans {s s' s'' : Spread} (h : s.Keeps s') (h' : s'.Keeps s'') :
    s.Keeps s'' :=
  ⟨h'.1.trans h.1, fun j v hj => h'.2 j v (h.2 j v hj)⟩

/-- A piece told its true count leaves the state in agreement. -/
theorem tell_agrees {truth : ℕ → ℕ} {i k : ℕ} {base : ℤ} {s : Spread} {r : ℕ × ℤ}
    (hr : (truth r.1 : ℤ) = r.2 - base) (hs : s.Agrees truth) :
    (tell i k base s r).Agrees truth := by
  obtain ⟨h1, h2, h3⟩ := hs
  unfold tell
  split
  · next low hlow =>
    have hl : low = truth r.1 := h2 _ _ hlow
    have hsame : (decide (low = 0) != decide (r.2 - base = 0)) = false := by
      rw [← hr, hl]
      simp
    simp only [hsame, Bool.false_eq_true, ite_false]
    exact ⟨h1, h2, h3⟩
  · have hneg : ¬ r.2 - base < 0 := by
      rw [← hr]
      exact not_lt.mpr (Int.natCast_nonneg _)
    simp only [hneg, ite_false]
    refine ⟨h1, fun j v hjv => ?_, fun k' hk' => ?_⟩
    · simp only [Array.getElem?_setIfInBounds] at hjv
      split_ifs at hjv with hj hlt
      · have hv := Option.some.inj (Option.some.inj hjv)
        rw [← hj, ← hv, ← hr, Int.toNat_natCast]
      · exact h2 j v hjv
    · split_ifs at hk' with h0
      · rcases List.mem_append.mp hk' with h | h
        · exact h3 _ h
        · rw [List.mem_singleton.mp h]
          rw [← hr] at h0
          exact_mod_cast h0
      · exact h3 _ hk'

/-- Telling a piece changes no count told before. -/
theorem tell_keeps (i k : ℕ) (base : ℤ) (s : Spread) (r : ℕ × ℤ) :
    s.Keeps (tell i k base s r) := by
  unfold tell
  split
  · dsimp only
    split_ifs
    · exact ⟨rfl, fun _ _ h => h⟩
    · exact Spread.Keeps.refl s
  · next hnot =>
    dsimp only
    by_cases hneg : r.2 - base < 0
    · rw [ite_eq_left hneg]
      exact ⟨rfl, fun _ _ h => h⟩
    · rw [ite_eq_right hneg]
      refine ⟨Array.size_setIfInBounds, fun j v hjv => ?_⟩
      simp only [Array.getElem?_setIfInBounds]
      split_ifs with hj hlt
      · rw [← hj] at hjv
        exact absurd hjv (hnot v)
      · rw [← hj] at hjv
        exact absurd hjv (hnot v)
      · exact hjv

/-- The spread leaves a state in agreement, where the edges' entries are the true counts
above a common base. -/
theorem spreadLoop_agrees {truth : ℕ → ℕ} {edges : Array (List (ℕ × ℤ))}
    (hedge : ∀ i (hi : i < edges.size), ∀ r ∈ edges[i], ∀ r' ∈ edges[i],
      truth r.1 = 0 → (truth r'.1 : ℤ) = r'.2 - r.2) :
    ∀ (n : ℕ) (s : Spread), s.Agrees truth → (spreadLoop edges n s).Agrees truth := by
  intro n
  induction n with
  | zero => intro s hs; rwa [spreadLoop]
  | succ n ih =>
    intro s hs
    rw [spreadLoop]
    split
    · exact hs
    · next k rest hq =>
      have hk : truth k = 0 := hs.2.2 k (by rw [hq]; exact List.mem_cons_self)
      refine ih _ (List.foldlRecOn _ _ ⟨hs.1, hs.2.1, fun j hj => hs.2.2 j ?_⟩ ?_)
      · rw [hq]
        exact List.mem_cons_of_mem _ hj
      · intro s' hs' i hi
        have hi' : i < edges.size := List.mem_range.mp hi
        have hget : edges.getD i [] = edges[i] := by simp [Array.getD, hi']
        simp only [hget]
        split
        · exact hs'
        · next r0 hfind =>
          have hr0 : r0.1 = k := by simpa using List.find?_some hfind
          exact List.foldlRecOn _ _ hs' fun s'' hs'' r hr =>
            tell_agrees (hedge i hi' r0 (List.mem_of_find?_eq_some hfind) r hr (hr0 ▸ hk)) hs''

/-- The spread changes no count told before. -/
theorem spreadLoop_keeps (edges : Array (List (ℕ × ℤ))) :
    ∀ (n : ℕ) (s : Spread), s.Keeps (spreadLoop edges n s) := by
  intro n
  induction n with
  | zero => intro s; rw [spreadLoop]; exact Spread.Keeps.refl s
  | succ n ih =>
    intro s
    rw [spreadLoop]
    split
    · exact Spread.Keeps.refl s
    · next k rest hq =>
      refine Spread.Keeps.trans ?_ (ih _)
      refine List.foldlRecOn (motive := fun s' => s.Keeps s') _ _ ⟨rfl, fun _ _ h => h⟩ ?_
      intro s' hs' i _
      dsimp only
      split
      · exact hs'
      · exact List.foldlRecOn (motive := fun s'' => s.Keeps s'') _ _ hs' fun s'' hs'' r _ =>
          hs''.trans (tell_keeps i k _ s'' r)

/-- **The spread is sound.** Where each count a witness told is the true one, and about
each edge the entries are the true counts above a common base, the spread tears nothing and
every count it tells is the true one. -/
theorem spread_sound {truth : ℕ → ℕ} {edges : Array (List (ℕ × ℤ))} {low : Array (Option ℕ)}
    (hseed : ∀ (j v : ℕ), low[j]? = some (some v) → v = truth j)
    (hedge : ∀ i (hi : i < edges.size), ∀ r ∈ edges[i], ∀ r' ∈ edges[i],
      truth r.1 = 0 → (truth r'.1 : ℤ) = r'.2 - r.2) :
    (spread edges low).2 = [] ∧
      ∀ (j v : ℕ), (spread edges low).1[j]? = some (some v) → v = truth j := by
  have h := spreadLoop_agrees hedge (low.size + 1)
    ⟨low, [], (List.range low.size).filter fun k => low[k]? == some (some 0)⟩
    ⟨rfl, hseed, fun k hk => (hseed k 0 (by simpa using (List.mem_filter.mp hk).2)).symm⟩
  exact ⟨h.1, h.2.1⟩

/-- **What a witness told stays.** The spread changes no count it was given, and gives as
many as it was given. -/
theorem spread_seeds (edges : Array (List (ℕ × ℤ))) (low : Array (Option ℕ)) :
    (spread edges low).1.size = low.size ∧
      ∀ (j v : ℕ), low[j]? = some (some v) → (spread edges low).1[j]? = some (some v) :=
  spreadLoop_keeps edges (low.size + 1)
    ⟨low, [], (List.range low.size).filter fun k => low[k]? == some (some 0)⟩

end BRep.Exec
