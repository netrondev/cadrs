import Mathlib

/-! Runs: the count about a cut: the statements of `BRep/Exec/About.lean`. -/

namespace BRep

/-! The definitions of `BRep/Family.lean`. -/

section


open Set Topology Filter

variable {X T : Type*} {F : X → T → ℝ}

/-- The union of the family: the points some member holds. -/
def swept (F : X → T → ℝ) : Set X := {x | ∃ t, F x t ≤ 0}

/-- The points some member holds strictly inside. -/
def buried (F : X → T → ℝ) : Set X := {x | ∃ t, F x t < 0}

/-- The points no member holds strictly inside and some member touches. -/
def shell (F : X → T → ℝ) : Set X := {x | (∀ t, 0 ≤ F x t) ∧ ∃ t, F x t = 0}

/-- The union of the members with parameters in `W` alone. -/
def sweptOn (F : X → T → ℝ) (W : Set T) : Set X := {x | ∃ t ∈ W, F x t ≤ 0}

variable [TopologicalSpace X] [TopologicalSpace T]


end

/-! The definitions of `BRep/Boolean.lean`. -/

section


open Set Topology Filter

variable {X : Type*} [TopologicalSpace X] {A B : Set X}


end

/-! The definitions of `BRep/Trim.lean`. -/

section


open Set Topology Filter

variable {X T : Type*} [TopologicalSpace X] [TopologicalSpace T] {F : X → T → ℝ}

/-- `x` is on a crease: no member holds it strictly inside, and a member other than `τ`
touches it. Two sheets of the union's boundary meet there. -/
def Crease (F : X → T → ℝ) (τ : T) (x : X) : Prop :=
  (∀ t, 0 ≤ F x t) ∧ ∃ t, t ≠ τ ∧ F x t = 0

/-- The contact at `x` with the member `τ` has not folded along `P`: at the points of `P`
near `x`, no member near `τ` holds the point strictly inside. -/
def Unfolded (F : X → T → ℝ) (P : Set X) (τ : T) (x : X) : Prop :=
  ∃ W ∈ 𝓝 τ, ∀ᶠ y in 𝓝[P] x, ∀ t ∈ W, 0 ≤ F y t

/-- The lobe of `τ` does not fill a neighbourhood of `x`: points as near `x` as wished are
held strictly away by every member near `τ`. -/
def Outward (F : X → T → ℝ) (τ : T) (x : X) : Prop :=
  ∃ W ∈ 𝓝 τ, ∃ᶠ y in 𝓝 x, ∀ t ∈ W, 0 < F y t


end

/-! The definitions of `BRep/Count.lean`. -/

section


open Set

variable {E T : Type*}

open Classical in
/-- In how many of the spans of time `W i` the body holds the point. Where each span holds
one stretch at most of the instants that hold the point, and no stretch runs from one span
into the next, this is the number of those stretches. -/
noncomputable def count {ι : Type*} [Fintype ι] (g : E → T → ℝ) (W : ι → Set T) (x : E) : ℕ :=
  (Finset.univ.filter fun i => x ∈ sweptOn g (W i)).card


end

/-! The statements of `BRep/Exec/About.lean`. -/

namespace Exec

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
  sorry

/-- From the count `c`, each piece's low side is the lower of the two wedges beside it. -/
theorem lowsFrom_spec : ∀ (ups : List Bool) (w : ℕ → ℤ) (c : ℤ),
    (∀ i (h : i < ups.length), w (i + 1) = w i + if ups[i] then 1 else -1) →
      (lowsFrom c ups).length = ups.length ∧
        ∀ i < ups.length, (lowsFrom c ups)[i]? = some (c + (min (w i) (w (i + 1)) - w 0)) := by
  sorry

/-- **The count about an edge.** With `w i` the count in the wedge before piece `i`, the
pieces fail to close up exactly where the count does not come back, and each piece's entry
is the lower of the counts of the two wedges beside it, above the first wedge's. -/
theorem about_spec {ups : List Bool} {w : ℕ → ℤ}
    (hw : ∀ i (h : i < ups.length), w (i + 1) = w i + if ups[i] then 1 else -1) :
    (about ups = none ↔ w ups.length ≠ w 0) ∧
      ∀ l, about ups = some l → l.length = ups.length ∧
        ∀ i < ups.length, l[i]? = some (min (w i) (w (i + 1)) - w 0) := by
  sorry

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
  sorry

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

theorem Spread.Keeps.refl (s : Spread) : s.Keeps s := by
  sorry

theorem Spread.Keeps.trans {s s' s'' : Spread} (h : s.Keeps s') (h' : s'.Keeps s'') :
    s.Keeps s'' := by
  sorry

/-- A piece told its true count leaves the state in agreement. -/
theorem tell_agrees {truth : ℕ → ℕ} {i k : ℕ} {base : ℤ} {s : Spread} {r : ℕ × ℤ}
    (hr : (truth r.1 : ℤ) = r.2 - base) (hs : s.Agrees truth) :
    (tell i k base s r).Agrees truth := by
  sorry

/-- Telling a piece changes no count told before. -/
theorem tell_keeps (i k : ℕ) (base : ℤ) (s : Spread) (r : ℕ × ℤ) :
    s.Keeps (tell i k base s r) := by
  sorry

/-- The spread leaves a state in agreement, where the edges' entries are the true counts
above a common base. -/
theorem spreadLoop_agrees {truth : ℕ → ℕ} {edges : Array (List (ℕ × ℤ))}
    (hedge : ∀ i (hi : i < edges.size), ∀ r ∈ edges[i], ∀ r' ∈ edges[i],
      truth r.1 = 0 → (truth r'.1 : ℤ) = r'.2 - r.2) :
    ∀ (n : ℕ) (s : Spread), s.Agrees truth → (spreadLoop edges n s).Agrees truth := by
  sorry

/-- The spread changes no count told before. -/
theorem spreadLoop_keeps (edges : Array (List (ℕ × ℤ))) :
    ∀ (n : ℕ) (s : Spread), s.Keeps (spreadLoop edges n s) := by
  sorry

/-- **The spread is sound.** Where each count a witness told is the true one, and about
each edge the entries are the true counts above a common base, the spread tears nothing and
every count it tells is the true one. -/
theorem spread_sound {truth : ℕ → ℕ} {edges : Array (List (ℕ × ℤ))} {low : Array (Option ℕ)}
    (hseed : ∀ (j v : ℕ), low[j]? = some (some v) → v = truth j)
    (hedge : ∀ i (hi : i < edges.size), ∀ r ∈ edges[i], ∀ r' ∈ edges[i],
      truth r.1 = 0 → (truth r'.1 : ℤ) = r'.2 - r.2) :
    (spread edges low).2 = [] ∧
      ∀ (j v : ℕ), (spread edges low).1[j]? = some (some v) → v = truth j := by
  sorry

/-- **What a witness told stays.** The spread changes no count it was given, and gives as
many as it was given. -/
theorem spread_seeds (edges : Array (List (ℕ × ℤ))) (low : Array (Option ℕ)) :
    (spread edges low).1.size = low.size ∧
      ∀ (j v : ℕ), low[j]? = some (some v) → (spread edges low).1[j]? = some (some v) := by
  sorry

end Exec

end BRep
