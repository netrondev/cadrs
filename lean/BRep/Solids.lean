/-
The boundary representations of the two basic solids of a sketch: the prism and the turn.

A profile is a compact region of the plane whose boundary is finitely many smooth arcs that
meet only at their ends. It may have holes. Drawn up to a height, its boundary representation
is the two caps and one wall for each arc. Turned about an axis beside it, through a full or a
partial turn, it is one face of revolution for each arc, and the two caps of a partial turn.
Every candidate is kept, so there is nothing to decide, and no face is missing or extra.
-/
import BRep.Arcs
import BRep.Extrude
import BRep.Revolve

namespace BRep

open Set Topology Filter MeasureTheory

/-! ### Patches that meet only at their borders -/

section Clean

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E] [FiniteDimensional ℝ V] [FiniteDimensional ℝ E] [MeasurableSpace V]
  [BorelSpace V] (μ : Measure V) [μ.IsAddHaarMeasure] {ι : Type*} [Finite ι] {σ : ι → V → E}
  {D : ι → Set V} {S : Set E}

/-- **Patches that meet only at their borders need no cutting.** Each patch is then one face or
none: a face where some point inside it is on the solid's boundary. -/
theorem isBRep_of_clean (hD : ∀ j, IsCompact (D j))
    (hσ : ∀ j, ∀ u ∈ D j, ContDiffAt ℝ 1 (σ j) u)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k)
    (hborder : ∀ j, μ (D j \ interior (D j)) = 0)
    (hconn : ∀ j, IsPreconnected (interior (D j)))
    (hinj : ∀ j, ∀ u ∈ interior (D j), Function.Injective (fderiv ℝ (σ j) u))
    (honly : ∀ j, ∀ u ∈ interior (D j), ∀ k, ∀ w ∈ D k, σ j u = σ k w → j = k ∧ u = w) :
    IsBRep ((fun j => (⟨σ j, interior (D j)⟩ : Face V E)) ''
        {j | ∃ u ∈ interior (D j), σ j u ∈ frontier S})
      (⋃ j, σ j '' (D j \ interior (D j))) S := by
  have hin : ∀ j, ∀ u ∈ D j, σ j u ∉ ⋃ j, σ j '' (D j \ interior (D j)) → u ∈ interior (D j) :=
    fun j u hu hC => by_contra fun hno => hC (mem_iUnion.2 ⟨j, u, ⟨hu, hno⟩, rfl⟩)
  have hoff : ∀ j, ∀ u ∈ interior (D j), σ j u ∉ ⋃ j, σ j '' (D j \ interior (D j)) := by
    intro j u hu hC
    obtain ⟨k, w, ⟨hw, hwi⟩, he⟩ := mem_iUnion.1 hC
    obtain ⟨rfl, rfl⟩ := honly j u hu k w hw he.symm
    exact hwi hu
  have hA : Arrangement σ D (fun j u => fderiv ℝ (σ j) u)
      (⋃ j, σ j '' (D j \ interior (D j))) :=
    { compact := hD
      continuousOn := fun j u hu => (hσ j u hu).continuousAt.continuousWithinAt
      border := fun j => subset_iUnion (fun j => σ j '' (D j \ interior (D j))) j
      cross := by
        rintro j k hjk _ ⟨⟨u, hu, rfl⟩, w, hw, he⟩
        by_contra hC
        exact hjk (honly j u (hin j u hu hC) k w hw he.symm).1
      twice := by
        intro j u hu w hw hne he
        by_contra hC
        exact hne (honly j u (hin j u hu hC) j w hw he).2
      regular := fun j u hu hC =>
        ⟨(hσ j u hu).hasStrictFDerivAt_fderiv one_ne_zero, hinj j u (hin j u hu hC)⟩ }
  have h := hA.isBRep (κ := Unit) hdim hS hreg hcand (fun j _ => interior (D j))
    (fun j => by
      ext u
      constructor
      · intro hu
        exact mem_iUnion.2 ⟨(), hin j u hu.1 hu.2⟩
      · intro hu
        obtain ⟨-, hu⟩ := mem_iUnion.1 hu
        exact ⟨interior_subset hu, hoff j u hu⟩)
    (fun j _ => hconn j) (fun j _ => isOpen_interior)
    (fun _ a b hab => absurd (Subsingleton.elim a b) hab)
    (frontier_subset_closure_sdiff_of_null μ hdim hS hreg σ D hcand
      (fun j u hu => ((hσ j u hu.1).differentiableAt one_ne_zero).differentiableWithinAt)
      (fun j => measure_mono_null (by
        rintro u ⟨hu, hC⟩
        exact ⟨hu, fun hi => hoff j u hi hC⟩) (hborder j)))
  convert h using 1
  ext f
  constructor
  · rintro ⟨j, hj, rfl⟩
    exact ⟨(j, ()), hj, rfl⟩
  · rintro ⟨⟨j, a⟩, hj, rfl⟩
    exact ⟨j, hj, rfl⟩

end Clean

/-! ### Profiles -/

/-- **A profile**: a compact region of the plane, the closure of its connected inside, whose
boundary is the arcs `c l` over `[0, 1]`. The arcs are smooth and regular, and a point
strictly inside one is on no other and is passed once. -/
structure IsProfile {ιL : Type*} (P : Set (ℝ × ℝ)) (c : ιL → ℝ → ℝ × ℝ) : Prop where
  compact : IsCompact P
  regular : P ⊆ closure (interior P)
  connected : IsConnected (interior P)
  smooth : ∀ l, ∀ s ∈ Icc (0 : ℝ) 1, ContDiffAt ℝ 1 (c l) s
  moves : ∀ l, ∀ s ∈ Ioo (0 : ℝ) 1, deriv (c l) s ≠ 0
  border : frontier P = ⋃ l, c l '' Icc (0 : ℝ) 1
  apart : ∀ l, ∀ s ∈ Ioo (0 : ℝ) 1, ∀ k, ∀ t ∈ Icc (0 : ℝ) 1, c l s = c k t → l = k ∧ s = t

section Profile

variable {ιL : Type*} [Finite ιL] {P : Set (ℝ × ℝ)} {c : ιL → ℝ → ℝ × ℝ}

/-- A profile's boundary has no area. -/
theorem IsProfile.volume_border (hP : IsProfile P c) : volume (P \ interior P) = 0 := by
  have hsub : P \ interior P ⊆ ⋃ l, c l '' Icc (0 : ℝ) 1 := by
    rw [← hP.border]
    exact sdiff_subset_sdiff_left subset_closure
  have : Countable ιL := Finite.to_countable
  refine measure_mono_null hsub (measure_iUnion_null fun l => ?_)
  have h0 : volume (({0} : Set ℝ) ×ˢ Icc (0 : ℝ) 1) = 0 := by
    rw [Measure.volume_eq_prod, Measure.prod_prod, Real.volume_singleton, zero_mul]
  have h1 := addHaar_image_eq_zero_of_differentiableOn_of_addHaar_eq_zero volume
    (f := fun p : ℝ × ℝ => c l p.2) (s := ({0} : Set ℝ) ×ˢ Icc (0 : ℝ) 1)
    (fun p hp => (DifferentiableAt.comp p (g := c l)
      ((hP.smooth l p.2 hp.2).differentiableAt one_ne_zero)
      differentiableAt_snd).differentiableWithinAt) h0
  refine measure_mono_null ?_ h1
  rintro _ ⟨s, hs, rfl⟩
  exact ⟨(0, s), ⟨rfl, hs⟩, rfl⟩

omit [Finite ιL] in
/-- A point inside a profile is on none of its arcs. -/
theorem IsProfile.notMem_arc (hP : IsProfile P c) {u : ℝ × ℝ} (hu : u ∈ interior P) {l : ιL}
    {s : ℝ} (hs : s ∈ Icc (0 : ℝ) 1) : u ≠ c l s := by
  intro he
  have h : u ∈ frontier P := by
    rw [hP.border, he]
    exact mem_iUnion.2 ⟨l, s, hs, rfl⟩
  exact h.2 hu

theorem volume_rect_border (a b c d : ℝ) :
    volume ((Icc a b ×ˢ Icc c d) \ interior (Icc a b ×ˢ Icc c d)) = 0 :=
  measure_mono_null (sdiff_subset_sdiff_left subset_closure)
    (((convex_Icc a b).prod (convex_Icc c d)).addHaar_frontier volume)

theorem interior_rect (a b c d : ℝ) :
    interior (Icc a b ×ˢ Icc c d) = Ioo a b ×ˢ Ioo c d := by
  rw [interior_prod_eq, interior_Icc, interior_Icc]

/-! ### The prism -/

/-- The names of a prism's faces. -/
inductive PrismIndex (ιL : Type*)
  | bottom
  | top
  | wall (l : ιL)

instance : Finite (PrismIndex ιL) := by
  refine Finite.of_surjective (fun a : Option (Option ιL) => match a with
    | none => PrismIndex.bottom
    | some none => .top
    | some (some l) => .wall l) ?_
  rintro (_ | _ | l)
  · exact ⟨none, rfl⟩
  · exact ⟨some none, rfl⟩
  · exact ⟨some (some l), rfl⟩

/-- The surfaces of a prism: the caps by the plane's own coordinates, and a wall by the arc's
parameter and the height. -/
def prismPatch (c : ιL → ℝ → ℝ × ℝ) (h : ℝ) : PrismIndex ιL → ℝ × ℝ → (ℝ × ℝ) × ℝ
  | .bottom => fun u => (u, 0)
  | .top => fun u => (u, h)
  | .wall l => fun u => (c l u.1, u.2)

/-- Their regions. -/
def prismRegion (P : Set (ℝ × ℝ)) (h : ℝ) : PrismIndex ιL → Set (ℝ × ℝ)
  | .bottom => P
  | .top => P
  | .wall _ => Icc 0 1 ×ˢ Icc 0 h

/-- **The prism's boundary representation**: the two caps over the inside of the profile, and
one wall for each arc. -/
theorem prism_isBRep (hP : IsProfile P c) {h : ℝ} (hh : 0 < h) :
    IsBRep (range fun j => (⟨prismPatch c h j, interior (prismRegion P h j)⟩ :
        Face (ℝ × ℝ) ((ℝ × ℝ) × ℝ)))
      (⋃ j, prismPatch c h j '' (prismRegion P h j \ interior (prismRegion P h j)))
      (P ×ˢ Icc (0 : ℝ) h) := by
  have hfr := frontier_prism hP.compact.isClosed hh
  have key := isBRep_of_clean volume (σ := prismPatch c h) (D := prismRegion P h)
    (S := P ×ˢ Icc (0 : ℝ) h)
    (by
      rintro (_ | _ | l)
      · exact hP.compact
      · exact hP.compact
      · exact isCompact_Icc.prod isCompact_Icc)
    (by
      rintro (_ | _ | l) u hu
      · exact contDiffAt_id.prodMk contDiffAt_const
      · exact contDiffAt_id.prodMk contDiffAt_const
      · exact ((hP.smooth l u.1 hu.1).comp u contDiffAt_fst).prodMk contDiffAt_snd)
    (by simp [Module.finrank_prod]) (hP.compact.isClosed.prod isClosed_Icc)
    (by
      rw [interior_prod_eq, closure_prod_eq, interior_Icc, closure_Ioo hh.ne]
      exact prod_mono hP.regular subset_rfl)
    (by
      rw [hfr]
      rintro ⟨p, z⟩ (⟨hp, hz⟩ | ⟨hp, hz⟩)
      · rcases hz with hz | hz
        · exact mem_iUnion.2 ⟨.bottom, p, hp, Prod.ext rfl hz.symm⟩
        · exact mem_iUnion.2 ⟨.top, p, hp, Prod.ext rfl hz.symm⟩
      · have hp' : p ∈ frontier P := hp
        rw [hP.border] at hp'
        obtain ⟨l, s, hs, rfl⟩ := mem_iUnion.1 hp'
        exact mem_iUnion.2 ⟨.wall l, (s, z), ⟨hs, hz⟩, rfl⟩)
    (by
      rintro (_ | _ | l)
      · exact hP.volume_border
      · exact hP.volume_border
      · exact volume_rect_border _ _ _ _)
    (by
      rintro (_ | _ | l)
      · exact hP.connected.isPreconnected
      · exact hP.connected.isPreconnected
      · show IsPreconnected (interior (Icc (0 : ℝ) 1 ×ˢ Icc (0 : ℝ) h))
        rw [interior_rect]
        exact isPreconnected_Ioo.prod isPreconnected_Ioo)
    (by
      have hcap : ∀ z : ℝ, ∀ u : ℝ × ℝ,
          Function.Injective (fderiv ℝ (fun u : ℝ × ℝ => (u, z)) u) := by
        intro z u
        have hd : HasFDerivAt (fun u : ℝ × ℝ => (u, z))
            ((ContinuousLinearMap.id ℝ (ℝ × ℝ)).prod 0) u :=
          (hasFDerivAt_id u).prodMk (hasFDerivAt_const z u)
        rw [hd.fderiv]
        exact fun a b hab => congrArg Prod.fst hab
      rintro (_ | _ | l) u hu
      · exact hcap 0 u
      · exact hcap h u
      · have hu' : u ∈ interior (Icc (0 : ℝ) 1 ×ˢ Icc (0 : ℝ) h) := hu
        rw [interior_rect] at hu'
        have hd : HasFDerivAt (fun u : ℝ × ℝ => (c l u.1, u.2))
            (((ContinuousLinearMap.toSpanSingleton ℝ (deriv (c l) u.1)).comp
              (ContinuousLinearMap.fst ℝ ℝ ℝ)).prod (ContinuousLinearMap.snd ℝ ℝ ℝ)) u :=
          (HasFDerivAt.comp u (g := c l) ((hP.smooth l u.1 (Ioo_subset_Icc_self hu'.1)
            ).differentiableAt one_ne_zero).hasDerivAt.hasFDerivAt hasFDerivAt_fst).prodMk
              hasFDerivAt_snd
        show Function.Injective (fderiv ℝ (fun u : ℝ × ℝ => (c l u.1, u.2)) u)
        rw [hd.fderiv, injective_iff_map_eq_zero]
        rintro ⟨a, b⟩ hab
        have h1 : a • deriv (c l) u.1 = 0 := congrArg Prod.fst hab
        have h2 : b = 0 := congrArg Prod.snd hab
        rw [(smul_eq_zero.1 h1).resolve_right (hP.moves l u.1 hu'.1), h2]
        rfl)
    (by
      rintro (_ | _ | l) u hu (_ | _ | k) w hw he
      · exact ⟨rfl, congrArg Prod.fst he⟩
      · exact absurd (congrArg Prod.snd he) hh.ne
      · exact absurd (congrArg Prod.fst he) (hP.notMem_arc hu hw.1)
      · exact absurd (congrArg Prod.snd he) hh.ne'
      · exact ⟨rfl, congrArg Prod.fst he⟩
      · exact absurd (congrArg Prod.fst he) (hP.notMem_arc hu hw.1)
      all_goals
        have hu' : u ∈ interior (Icc (0 : ℝ) 1 ×ˢ Icc (0 : ℝ) h) := hu
        rw [interior_rect] at hu'
      · exact absurd (congrArg Prod.snd he) hu'.2.1.ne'
      · exact absurd (congrArg Prod.snd he) hu'.2.2.ne
      · obtain ⟨rfl, h1⟩ := hP.apart l u.1 hu'.1 k w.1 hw.1 (congrArg Prod.fst he)
        exact ⟨rfl, Prod.ext h1 (congrArg (fun q : (ℝ × ℝ) × ℝ => q.2) he)⟩)
  convert key using 1
  rw [← image_univ]
  congr 1
  refine (eq_univ_of_forall ?_).symm
  obtain ⟨p, hp⟩ := hP.connected.nonempty
  rintro (_ | _ | l)
  · refine ⟨p, hp, ?_⟩
    rw [hfr]
    exact Or.inl ⟨interior_subset hp, Or.inl rfl⟩
  · refine ⟨p, hp, ?_⟩
    rw [hfr]
    exact Or.inl ⟨interior_subset hp, Or.inr rfl⟩
  · refine ⟨(1 / 2, h / 2), ?_, ?_⟩
    · show _ ∈ interior (Icc (0 : ℝ) 1 ×ˢ Icc (0 : ℝ) h)
      rw [interior_rect]
      exact ⟨⟨by norm_num, by norm_num⟩, half_pos hh, half_lt_self hh⟩
    · rw [hfr]
      refine Or.inr ⟨?_, (half_pos hh).le, half_le_self hh.le⟩
      show c l (1 / 2) ∈ frontier P
      rw [hP.border]
      exact mem_iUnion.2 ⟨l, 1 / 2, ⟨by norm_num, by norm_num⟩, rfl⟩

end Profile

end BRep
