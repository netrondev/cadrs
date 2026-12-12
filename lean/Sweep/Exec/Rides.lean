/-
A walk with less patience.

A walk gives up where the point rides the body's boundary for too many steps in a row, and
such a walk costs the most of any. One that gives up sooner is cheaper, and where it answers
it answers the same: patience only turns "not told" into a count, never one count into
another. So the places a witness may stand can all be asked with little patience first, and
again with more only where none answered, and no answer is other than it was.
-/
module

public import Sweep.Exec.Spans

@[expose] public section

namespace Sweep.Exec

variable {K : Type*} [Field K] [LinearOrder K]
variable {next : K → K → K} {still : K → Bool} {rides rides' : ℕ} {dip : K} {g : K → K} {a b : K}

/-- A count a walk tells, a walk with more patience tells too, from any point on. -/
theorem spansFrom_patient (h : rides ≤ rides') :
    ∀ (n : ℕ) (t : K) (inside : Bool) (count riding c : ℕ),
      spansFrom next still rides dip g b n t inside count riding = some c →
        spansFrom next still rides' dip g b n t inside count riding = some c := by
  intro n
  induction n with
  | zero => intro t inside count riding c hc; simp [spansFrom] at hc
  | succ n ih =>
    intro t inside count riding c hc
    rw [spansFrom_succ] at hc ⊢
    by_cases hb : b ≤ t
    · simpa [hb] using hc
    · simp only [hb] at hc ⊢
      generalize (if still |g t| then riding + 1 else 0) = r at hc ⊢
      by_cases hr : rides < r
      · simp [hr] at hc
      · have hr' : ¬ rides' < r := fun h' => hr (lt_of_le_of_lt h h')
        simp only [hr] at hc
        simp only [hr']
        cases inside <;> simp only [Bool.false_eq_true, ite_true, ite_false] at hc ⊢ <;>
          split_ifs at hc ⊢ <;> exact ih _ _ _ _ _ hc

/-- **Patience changes no count.** What a walk tells, every more patient walk tells. -/
theorem spans_patient (h : rides ≤ rides') {fuel c : ℕ}
    (hc : spans next still rides dip g a b fuel = some c) :
    spans next still rides' dip g a b fuel = some c :=
  spansFrom_patient h _ _ _ _ _ _ hc

/-- Two walks of one point that both tell a count tell the same, whatever the patience of
each. -/
theorem spans_agree {fuel c c' : ℕ} (hc : spans next still rides dip g a b fuel = some c)
    (hc' : spans next still rides' dip g a b fuel = some c') : c = c' := by
  rcases le_total rides rides' with h | h
  · exact Option.some.inj ((spans_patient h hc).symm.trans hc')
  · exact Option.some.inj (hc.symm.trans (spans_patient h hc'))

/-- A count a walk tells, a walk of more steps tells too, from any point on. -/
theorem spansFrom_longer :
    ∀ (n n' : ℕ) (_ : n ≤ n') (t : K) (inside : Bool) (count riding c : ℕ),
      spansFrom next still rides dip g b n t inside count riding = some c →
        spansFrom next still rides dip g b n' t inside count riding = some c := by
  intro n
  induction n with
  | zero => intro n' _ t inside count riding c hc; simp [spansFrom] at hc
  | succ n ih =>
    intro n' hn t inside count riding c hc
    obtain ⟨m, rfl⟩ : ∃ m, n' = m + 1 := ⟨n' - 1, by omega⟩
    have hm : n ≤ m := by omega
    rw [spansFrom_succ] at hc ⊢
    split_ifs at hc ⊢ <;> first | exact hc | exact ih m hm _ _ _ _ _ hc

/-- **Length changes no count.** What a walk of few steps tells, every longer one tells: the
points a witness may stand at can be asked by short walks first, and by longer ones only
where none of them told. -/
theorem spans_longer {fuel fuel' c : ℕ} (h : fuel ≤ fuel')
    (hc : spans next still rides dip g a b fuel = some c) :
    spans next still rides dip g a b fuel' = some c :=
  spansFrom_longer _ _ h _ _ _ _ _ hc

end Sweep.Exec
