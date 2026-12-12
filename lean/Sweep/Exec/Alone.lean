/-
A walk that may stop early.

A witness tells a count only where its own sheet is the one turn its walk finds within
reach. A walk only ever adds to the turns it has found. So once it has found a second, or
one that is not the witness's own, the whole walk could tell nothing either, and it may stop
there: the answer is the same, for every walk and every way of telling a turn one's own.
-/
module

public import Mathlib.Data.List.Infix

@[expose] public section

namespace Sweep.Exec

variable {S Turn C : Type*}

/-- The walk: from a state step by step until a step ends it, `fuel` steps at most. -/
def walkOn (step : S → Option S) : ℕ → S → S
  | 0, s => s
  | fuel + 1, s =>
    match step s with
    | none => s
    | some s' => walkOn step fuel s'

/-- What a witness is told by a walk's count and its turns: the count, where there is one,
the turns are one, and that one is its own. -/
def alone (own : Turn → Bool) : Option C × List Turn → Option (C × Turn)
  | (some c, [t]) => if own t then some (c, t) else none
  | _ => none

/-- The turns found already rule the witness out: there are two, or one is not its own. -/
def crowded (own : Turn → Bool) (ts : List Turn) : Bool :=
  decide (2 ≤ ts.length) || ts.any fun t => !own t

/-- The walk that stops as soon as its turns rule the witness out. -/
def walkAlone (step : S → Option S) (turns : S → List Turn)
    (finish : S → Option C × List Turn) (own : Turn → Bool) : ℕ → S → Option (C × Turn)
  | 0, s => alone own (finish s)
  | fuel + 1, s =>
    if crowded own (turns s) then none
    else
      match step s with
      | none => alone own (finish s)
      | some s' => walkAlone step turns finish own fuel s'

/-- More turns do not bring a witness back. -/
theorem crowded_mono {own : Turn → Bool} {ts ts' : List Turn} (h : ts <+: ts')
    (hc : crowded own ts = true) : crowded own ts' = true := by
  simp only [crowded, Bool.or_eq_true, decide_eq_true_eq, List.any_eq_true] at hc ⊢
  rcases hc with hc | ⟨t, ht, ho⟩
  · exact Or.inl (hc.trans h.length_le)
  · exact Or.inr ⟨t, h.subset ht, ho⟩

/-- Where the turns rule the witness out it is told nothing, whatever the count. -/
theorem alone_eq_none {own : Turn → Bool} {c : Option C} {ts : List Turn}
    (h : crowded own ts = true) : alone own (c, ts) = none := by
  match c, ts with
  | none, _ => rfl
  | some _, [] => rfl
  | some _, _ :: _ :: _ => rfl
  | some _, [t] =>
    have ht : own t = false := by simpa [crowded] using h
    simp [alone, ht]

/-- The turns found at any point of a walk are among the first of those found by its end. -/
theorem turns_prefix {step : S → Option S} {turns : S → List Turn}
    (hstep : ∀ s s', step s = some s' → turns s <+: turns s') :
    ∀ (fuel : ℕ) (s : S), turns s <+: turns (walkOn step fuel s)
  | 0, s => List.prefix_refl _
  | fuel + 1, s => by
    rw [walkOn]
    cases h : step s with
    | none => exact List.prefix_refl _
    | some s' => exact (hstep s s' h).trans (turns_prefix hstep fuel s')

/-- **Stopping early changes no answer.** Where no step takes back a turn, nor the walk's
end, the walk that stops as soon as its turns rule the witness out tells what the whole walk
does. -/
theorem walkAlone_eq {step : S → Option S} {turns : S → List Turn}
    {finish : S → Option C × List Turn} {own : Turn → Bool}
    (hstep : ∀ s s', step s = some s' → turns s <+: turns s')
    (hfinish : ∀ s, turns s <+: (finish s).2) :
    ∀ (fuel : ℕ) (s : S),
      walkAlone step turns finish own fuel s = alone own (finish (walkOn step fuel s))
  | 0, s => rfl
  | fuel + 1, s => by
    by_cases hc : crowded own (turns s) = true
    · have h := (turns_prefix hstep (fuel + 1) s).trans (hfinish _)
      have h' : alone own (finish (walkOn step (fuel + 1) s)) = none :=
        alone_eq_none (crowded_mono h hc)
      rw [h']
      simp [walkAlone, hc]
    · rw [walkAlone, walkOn]
      simp only [hc]
      cases step s with
      | none => rfl
      | some s' => exact walkAlone_eq hstep hfinish fuel s'

end Sweep.Exec
