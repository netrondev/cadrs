import Mathlib

/-! What may be skipped: the statements of `BRep/Prune.lean`. -/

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

/-! The definitions of `BRep/Search.lean`. -/

section


open Set

variable {B X : Type*}

/-- A point is bare where no instant holds it within the solid. -/
def Bare {E T : Type*} (g : E → T → ℝ) (x : E) : Prop := ∀ t, 0 ≤ g x t

/-- The search by halving. A box the bound clears is dropped, a box small enough is kept,
and any other is split and its parts searched, `n` deep at most. -/
def search (clear small : B → Bool) (split : B → List B) : ℕ → B → List B
  | 0, b => [b]
  | n + 1, b =>
    if clear b then []
    else if small b then [b]
    else (split b).flatMap (search clear small split n)

/-- The pairs of parameters, the first in `A` and the second in `B`, that the sheet `σ`
takes to one point: where the sheet's patch over `A` crosses its patch over `B`. -/
def twice {F : Type*} (σ : F → X) (A B : Set F) : Set (F × F) :=
  {p | p.1 ∈ A ∧ p.2 ∈ B ∧ p.1 ≠ p.2 ∧ σ p.1 = σ p.2}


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

/-! The definitions of `BRep/Exec/About.lean`. -/

section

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

end Exec

end

/-! The statements of `BRep/Prune.lean`. -/


open Set

variable {E T B : Type*}

/-- Some instant holds `x` deeper within the body than `n`. -/
def HeldDeeper (g : E → T → ℝ) (x : E) (n : ℝ) : Prop := ∃ t, g x t < -n

theorem buried_iff_heldDeeper {g : E → T → ℝ} {x : E} : x ∈ buried g ↔ HeldDeeper g x 0 := by
  sorry

/-- A point held deeper is held at every lesser depth. -/
theorem HeldDeeper.mono {g : E → T → ℝ} {x : E} {n m : ℝ} (h : HeldDeeper g x n) (hm : m ≤ n) :
    HeldDeeper g x m := by
  sorry

/-- **A stand-in for the body.** Where `g'` strays from `g` by `e` at most (a
mesh of the body, by its deflection), a point the stand-in holds deeper than `n + e` the body
holds deeper than `n`. -/
theorem HeldDeeper.of_standIn {g g' : E → T → ℝ} {e : ℝ} (he : ∀ x t, |g' x t - g x t| ≤ e) {x : E} {n : ℝ}
    (h : HeldDeeper g' x (n + e)) : HeldDeeper g x n := by
  sorry

/-- **The stand-in says no, too.** A point the stand-in holds no deeper than `n - e` at any
instant the body holds no deeper than `n`. -/
theorem not_heldDeeper_of_standIn {g g' : E → T → ℝ} {e : ℝ} (he : ∀ x t, |g' x t - g x t| ≤ e) {x : E} {n : ℝ}
    (h : ¬ HeldDeeper g' x (n - e)) : ¬ HeldDeeper g x n := by
  sorry

section Space

variable [PseudoMetricSpace E] {g g' : E → T → ℝ} {K : NNReal}

/-- **One answer tells the points around it.** A point held deeper than `n` has every point
within `d` of it held deeper than `n - K * d`, by the same instant. -/
theorem HeldDeeper.near (hg : ∀ t, LipschitzWith K fun x => g x t) {c x : E} {n d : ℝ}
    (h : HeldDeeper g c n) (hx : dist x c ≤ d) : HeldDeeper g x (n - K * d) := by
  sorry

/-- **And tells where there is no answer to be had.** A point no instant holds deeper than
`n` has none within `d` of it held deeper than `n + K * d`: the walk through the motion is
saved for them too. -/
theorem not_heldDeeper_near (hg : ∀ t, LipschitzWith K fun x => g x t) {c x : E} {n d : ℝ}
    (h : ¬ HeldDeeper g c n) (hx : dist x c ≤ d) : ¬ HeldDeeper g x (n + K * d) := by
  sorry

/-- **An answer known before it is asked.** Where some point `q` is held no deeper than `m`,
a point within `d` of it is held no deeper than any `n` from `m + K * d` up: the walk that asks
must fail, and need not be made. A patch is asked by its middle, so one bare point of it, kept
from the patch it was halved from, spares it the walk. -/
theorem not_heldDeeper_of_point (hg : ∀ t, LipschitzWith K fun x => g x t) {q c : E}
    {m n d : ℝ} (h : ¬ HeldDeeper g q m) (hc : dist c q ≤ d) (hn : m + K * d ≤ n) :
    ¬ HeldDeeper g c n := by
  sorry

/-- A patch within `r` of a point held deeper than `K * r` is buried whole. -/
theorem subset_buried_of_heldDeeper (hg : ∀ t, LipschitzWith K fun x => g x t) {c : E}
    {r : ℝ} (h : HeldDeeper g c (K * r)) {A : Set E} (hA : A ⊆ Metric.closedBall c r) :
    A ⊆ buried g := by
  sorry

/-- **The shortcut loses no crease.** A pair is cleared where one of its patches lies within
`r` of a point the stand-in holds deeper than `K * r + e`: the point may be the patch's own
middle, the middle of the patch it was halved from, or the place the pair's two patches
cross. -/
theorem disjoint_of_heldDeeper (hg : ∀ t, LipschitzWith K fun x => g x t) {e : ℝ}
    (he : ∀ x t, |g' x t - g x t| ≤ e) {c : E} {r : ℝ} (h : HeldDeeper g' c (K * r + e))
    {A : Set E} (hA : A ⊆ Metric.closedBall c r) (A' : Set E) :
    Disjoint (A ∩ A') {x | Bare g x} := by
  sorry

end Space

/-- **No wider ball.** A point held at the depth `d` clears the ball of every radius under
`d / K` about it (`closedBall_subset_buried`). Some body that gives the same answer has a
bare point at `d / K`: the answer clears no wider ball. -/
theorem ball_widest {K : NNReal} (hK : 0 < K) (d : ℝ) :
    ∃ g : ℝ → Unit → ℝ,
      (∀ t, LipschitzWith K fun x => g x t) ∧ g 0 () = -d ∧ Bare g (d / K) := by
  sorry

section Time

variable {g : E → ℝ → ℝ} {L : NNReal} {x : E}

/-- **A stride through the motion.** Where an instant leaves `x` shallower than the depth
`n` by `m`, and `x` moves in the body no faster than `L`, no instant within `m / L` of it
holds `x` deeper than `n`: the walk steps over them all. -/
theorem no_hold_near (hL : LipschitzWith L (g x)) {s n m : ℝ} (h : -n + m ≤ g x s) {t : ℝ}
    (ht : L * |t - s| ≤ m) : -n ≤ g x t := by
  sorry

end Time

/-- **No longer stride.** Some motion that gives the same answer under the same bound holds
the point deeper than `n` at every instant farther off than `m / L`: the stride is the
longest the answer allows. -/
theorem stride_longest {L : NNReal} (hL : 0 < L) (n m : ℝ) :
    ∃ g : ℝ → ℝ, LipschitzWith L g ∧ g 0 = -n + m ∧ ∀ t, m / L < |t| → g t < -n := by
  sorry

section Visits

variable {clear clear' small : B → Bool} {split : B → List B}

/-- The boxes the search looks at. -/
def visits (clear small : B → Bool) (split : B → List B) : ℕ → B → ℕ
  | 0 => fun _ => 1
  | n + 1 => fun b =>
    if clear b then 1
    else if small b then 1
    else 1 + ((split b).map (visits clear small split n)).sum

/-- **A bound that clears more costs no box.** -/
theorem visits_mono (h : ∀ b, clear b = true → clear' b = true) :
    ∀ (n : ℕ) (b : B), visits clear' small split n b ≤ visits clear small split n b := by
  sorry

/-- **And keeps no box more.** -/
theorem search_mono (h : ∀ b, clear b = true → clear' b = true) :
    ∀ (n : ℕ) (b : B), ∀ c ∈ search clear' small split n b, c ∈ search clear small split n b := by
  sorry

/-- A box the search keeps for being small it keeps at any depth. -/
theorem search_of_small {b : B} (hc : clear b = false) (hs : small b = true) (m : ℕ) :
    search clear small split m b = [b] := by
  sorry

/-- **The search in two runs.** The search `n + m` deep is the search `n` deep and then the
search `m` deep of each box that one kept: the first run is made in turn and the second of
every box at once, to the same end. -/
theorem search_add (clear small : B → Bool) (split : B → List B) (n m : ℕ) :
    ∀ b : B, search clear small split (n + m) b =
      (search clear small split n b).flatMap (search clear small split m) := by
  sorry

end Visits

/-- A fold that leaves its state as it is at the entries failing a test is the fold over the
entries that pass it. -/
theorem foldl_skip {α β : Type*} (p : α → Bool) (f : β → α → β)
    (h : ∀ s a, p a = false → f s a = s) (l : List α) (s : β) :
    (l.filter p).foldl f s = l.foldl f s := by
  sorry

/-- **An edge is looked at only from its own pieces.** What a piece `k` on the boundary
tells about every edge (`Exec.spreadLoop`'s step) it tells about the edges that hold `k`:
the others are passed over, which a list of each piece's edges gives. -/
theorem spread_step_skip (edges : Array (List (ℕ × ℤ))) (k : ℕ) (s : Exec.Spread) :
    (((List.range edges.size).filter fun i => (edges.getD i []).any fun r => r.1 == k).foldl
        (fun s i => ((edges.getD i []).find? fun r => r.1 == k).elim s
          fun r0 => (edges.getD i []).foldl (Exec.tell i k r0.2) s) s) =
      (List.range edges.size).foldl
        (fun s i => ((edges.getD i []).find? fun r => r.1 == k).elim s
          fun r0 => (edges.getD i []).foldl (Exec.tell i k r0.2) s) s := by
  sorry


end BRep
