module

public import Mathlib.Logic.Relation
public import Mathlib.Data.Set.Finite.Basic

/-!
# Following a crossing from cell to cell

A crossing left at an edge or a corner goes on in the cells beyond, each a new start. The
starts are followed until none is left that was not followed before. These say that nothing is
lost by passing over a start followed already, and that stopping sooner may lose some.
-/

@[expose] public section

namespace Sweep

open Relation

variable {S : Type*} {next : S → S → Prop}

/-- **Every start is come to.** Starts followed until each one they lead to is among them
hold all that the first leads to, however far. -/
theorem followed_complete {D : Set S} {s : S} (hs : s ∈ D)
    (hclosed : ∀ a ∈ D, ∀ b, next a b → b ∈ D) {b : S} (h : ReflTransGen next s b) : b ∈ D := by
  induction h with
  | refl => exact hs
  | tail _ hab ih => exact hclosed _ ih _ hab

/-- The starts followed so far, `D`, and those waiting, `W`: what `D` leads to is in one or
the other. With none waiting all are followed. -/
theorem followed_of_none_waiting {D W : Set S} {s : S} (hs : s ∈ D)
    (h : ∀ a ∈ D, ∀ b, next a b → b ∈ D ∪ W) (hW : W = ∅) {b : S}
    (hb : ReflTransGen next s b) : b ∈ D :=
  followed_complete hs (fun a ha b hab => by simpa [hW] using h a ha b hab) hb

/-- A start still waiting that was not followed is one the crossing leads to and the trace
lacks: a limit on how many are followed is sound only where it is not reached. -/
theorem lost_of_waiting {D : Set S} {s a b : S} (ha : ReflTransGen next s a) (hab : next a b)
    (hb : b ∉ D) : ∃ c, ReflTransGen next s c ∧ c ∉ D :=
  ⟨b, ha.tail hab, hb⟩

end Sweep
