module

public import Mathlib.Data.Finset.Card
public import Mathlib.Data.Finset.Filter
public import Mathlib.Tactic.Common

/-!
# Cuts with a loose end

Each cut is a stretch of two cells' crossing and is laid in both. The creases of one cell are
where it passes from bare to buried, and at a node off the cell's rim they come and go in
pairs: one alone has nowhere to end. So a cut that is the only one at such a node is no crease,
in that cell or, being one curve, in the other. Taking those out one after another, from both
cells at once, takes out no crease.
-/

@[expose] public section

namespace Sweep

variable {C F N : Type*} [DecidableEq C]

/-- The cut `c` ends in cell `f` at a node `n` off its rim to which no other cut of `S` comes.
`ends f c n`: the cut `c` is laid in `f` and ends at `n`. -/
def LooseIn (ends : F → C → N → Prop) (rim : F → N → Prop) (S : Finset C) (c : C) : Prop :=
  ∃ f n, ends f c n ∧ ¬ rim f n ∧ ∀ d ∈ S, ends f d n → d = c

/-- The creases among the cuts: in each cell, at each node off its rim, none is alone. -/
def Paired (ends : F → C → N → Prop) (rim : F → N → Prop) (K : Finset C) : Prop :=
  ∀ c ∈ K, ∀ f n, ends f c n → ¬ rim f n → ∃ d ∈ K, ends f d n ∧ d ≠ c

variable {ends : F → C → N → Prop} {rim : F → N → Prop}

omit [DecidableEq C] in
/-- **A loose cut is no crease**, in either of its cells. -/
theorem not_crease_of_loose {S K : Finset C} (hK : Paired ends rim K) (hKS : K ⊆ S) {c : C}
    (h : LooseIn ends rim S c) : c ∉ K := by
  obtain ⟨f, n, hc, hr, hall⟩ := h
  intro hcK
  obtain ⟨d, hd, hdn, hne⟩ := hK c hcK f n hc hr
  exact hne (hall d (hKS hd) hdn)

/-- The cuts left when loose ones are taken out one at a time, in any order. -/
inductive Pruned (ends : F → C → N → Prop) (rim : F → N → Prop) : Finset C → Finset C → Prop
  | refl (S) : Pruned ends rim S S
  | step {S T : Finset C} {c : C} : LooseIn ends rim S c → Pruned ends rim (S.erase c) T →
      Pruned ends rim S T

/-- **Pruning takes out no crease**, however many cuts it takes out after one another. -/
theorem creases_survive {S T K : Finset C} (hK : Paired ends rim K) (hKS : K ⊆ S)
    (h : Pruned ends rim S T) : K ⊆ T := by
  induction h with
  | refl => exact hKS
  | step hl _ ih =>
    exact ih fun d hd => Finset.mem_erase.mpr
      ⟨fun e => not_crease_of_loose hK hKS hl (e ▸ hd), hKS hd⟩

end Sweep
