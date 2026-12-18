/-
The general trim: from smooth patches, and from a solid and its motion, to a boundary
representation, with the cuts and the regions given by definition.

The patches' least cut set leaves an open set of each patch's parameters. Its connected
components are the regions. Each is kept or dropped by two probes beside any one of its
points, and the kept ones are a boundary representation. For the sweep of a solid bounded by
smooth faces the patches are made from the faces and the motion.
-/
import BRep.Merge
import BRep.Envelope

namespace BRep

open Set Topology Filter MeasureTheory

section General

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E] {ι : Type*}

/-- What the cuts leave of patch `j`'s parameters. -/
def uncut (σ : ι → V → E) (D : ι → Set V) (j : ι) : Set V := D j \ σ j ⁻¹' cutsOf σ D

/-- The regions of patch `j`: the connected components of what the cuts leave. -/
noncomputable def regionsOf (σ : ι → V → E) (D : ι → Set V) (j : ι) : Set (Set V) :=
  (fun u => connectedComponentIn (uncut σ D j) u) '' uncut σ D j

/-- The face of patch `j` about the parameter `u`. -/
noncomputable def faceAt (σ : ι → V → E) (D : ι → Set V) (j : ι) (u : V) : Face V E :=
  ⟨σ j, connectedComponentIn (uncut σ D j) u⟩

/-- **The faces the trim keeps**: those with a point beside which, along some direction off
the tangent plane, exactly one of two probes is in the solid, however near the probes. -/
def keptFaces (σ : ι → V → E) (D : ι → Set V) (S : Set E) : Set (Face V E) :=
  {f | ∃ j, ∃ u ∈ uncut σ D j, f = faceAt σ D j u ∧ ∃ ν, (∀ w, fderiv ℝ (σ j) u w ≠ ν) ∧
    ∃ᶠ s in 𝓝[>] (0 : ℝ), (σ j u + s • ν ∈ S ↔ σ j u - s • ν ∉ S)}

variable [FiniteDimensional ℝ V] [FiniteDimensional ℝ E] [Finite ι] {σ : ι → V → E}
  {D : ι → Set V} {S : Set E}

/-- **A face is kept exactly when it reaches the boundary.** -/
theorem faceAt_mem_keptFaces_iff (hD : ∀ j, IsCompact (D j))
    (hσ : ∀ j, ∀ u ∈ D j, ContDiffAt ℝ 1 (σ j) u)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k) {j : ι} {u : V}
    (hu : u ∈ uncut σ D j) : faceAt σ D j u ∈ keptFaces σ D S ↔
      ∃ w ∈ connectedComponentIn (uncut σ D j) u, σ j w ∈ frontier S := by
  have hA := arrangement_cutsOf hD hσ
  have key : ∀ k, ∀ v ∈ uncut σ D k, ∀ ν, (∀ w, fderiv ℝ (σ k) v w ≠ ν) →
      ((∃ w ∈ connectedComponentIn (uncut σ D k) v, σ k w ∈ frontier S) ↔
        ∃ᶠ s in 𝓝[>] (0 : ℝ), (σ k v + s • ν ∈ S ↔ σ k v - s • ν ∉ S)) := fun k v hv ν hν =>
    hA.kept_iff_probes hdim hS hreg hcand isPreconnected_connectedComponentIn
      (connectedComponentIn_subset _ _) (mem_connectedComponentIn hv) hν
  constructor
  · rintro ⟨k, v, hv, he, ν, hν, hfr⟩
    obtain ⟨w, hw, hwf⟩ := (key k v hv ν hν).2 hfr
    have h1 : σ j = σ k := congrArg Face.surface he
    have h2 : connectedComponentIn (uncut σ D j) u = connectedComponentIn (uncut σ D k) v :=
      congrArg Face.region he
    exact ⟨w, by rw [h2]; exact hw, by rw [h1]; exact hwf⟩
  · intro h
    obtain ⟨ν, hν⟩ := exists_off_tangent (fderiv ℝ (σ j) u) hdim
    exact ⟨j, u, hu, rfl, ν, hν, (key j u hu ν hν).1 h⟩

/-- **The keep test.** At any one parameter of the face, along any direction off the tangent
plane, with any step that meets no candidate on the way: the face is kept exactly when one of
the two probes is in the solid and the other is not. -/
theorem faceAt_mem_keptFaces_iff_step (hD : ∀ j, IsCompact (D j))
    (hσ : ∀ j, ∀ u ∈ D j, ContDiffAt ℝ 1 (σ j) u)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k) {j : ι} {u : V}
    (hu : u ∈ uncut σ D j) {ν : E} (hν : ∀ w, fderiv ℝ (σ j) u w ≠ ν) {r : ℝ} (hr : 0 < r)
    (hp : ∀ s ∈ Ioc (0 : ℝ) r, σ j u + s • ν ∉ ⋃ k, σ k '' D k)
    (hm : ∀ s ∈ Ioc (0 : ℝ) r, σ j u - s • ν ∉ ⋃ k, σ k '' D k) :
    faceAt σ D j u ∈ keptFaces σ D S ↔ (σ j u + r • ν ∈ S ↔ σ j u - r • ν ∉ S) := by
  have h := (arrangement_cutsOf hD hσ).kept_iff_probes hdim hS hreg hcand
    isPreconnected_connectedComponentIn (connectedComponentIn_subset (uncut σ D j) u)
    (mem_connectedComponentIn hu) hν
  exact (faceAt_mem_keptFaces_iff hD hσ hdim hS hreg hcand hu).trans
    (h.trans (frequently_probes_iff_of_clear hcand _ _ hr hp hm))

variable [MeasurableSpace V] [BorelSpace V] (μ : Measure V) [μ.IsAddHaarMeasure]

/-- **The general trim.** Let the boundary of a solid lie on finitely many smooth patches over
compact regions, of whatever origin, crossing each other and themselves as they may. Cut them
along their least cut set, and keep each connected component by two probes. If the borders,
the singular points and the places where patches touch without crossing at an angle take no
area, and the components are finite in number, the kept faces are a boundary representation
of the solid. -/
theorem solid_isBRep (hD : ∀ j, IsCompact (D j))
    (hσ : ∀ j, ∀ u ∈ D j, ContDiffAt ℝ 1 (σ j) u)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k)
    (hborder : ∀ j, μ (D j \ interior (D j)) = 0)
    (hsing : ∀ j, μ {u | u ∈ D j ∧ ¬ Function.Injective (fderiv ℝ (σ j) u)} = 0)
    (htan : ∀ j k, μ (tangentialOf σ D j k) = 0) (hfin : ∀ j, (regionsOf σ D j).Finite) :
    IsBRep (keptFaces σ D S) (cutsOf σ D) S := by
  have hA := arrangement_cutsOf hD hσ
  have hfin' : (⋃ j, regionsOf σ D j).Finite := finite_iUnion hfin
  have : Finite ↥(⋃ j, regionsOf σ D j) := hfin'
  let Q : ι → ↥(⋃ j, regionsOf σ D j) → Set V := fun j a => {v | v ∈ a.1 ∧ a.1 ∈ regionsOf σ D j}
  have hQof : ∀ j a, ∀ u ∈ Q j a, u ∈ uncut σ D j ∧
      Q j a = connectedComponentIn (uncut σ D j) u := by
    rintro j a u ⟨hua, haj⟩
    have haj' := haj
    obtain ⟨v, hv, hva⟩ := haj'
    have hva' : connectedComponentIn (uncut σ D j) v = a.1 := hva
    rw [← hva'] at hua
    refine ⟨connectedComponentIn_subset _ _ hua, ?_⟩
    rw [← connectedComponentIn_eq hua, hva']
    ext w
    exact ⟨fun h => h.1, fun h => ⟨h, haj⟩⟩
  have hQin : ∀ j, ∀ u ∈ uncut σ D j, ∃ a, u ∈ Q j a := fun j u hu =>
    ⟨⟨connectedComponentIn (uncut σ D j) u, mem_iUnion.2 ⟨j, u, hu, rfl⟩⟩,
      mem_connectedComponentIn hu, u, hu, rfl⟩
  have hopen : ∀ j, IsOpen (uncut σ D j) := hA.isOpen_uncut (isClosed_cutsOf hD hσ)
  have h := hA.isBRep hdim hS hreg hcand Q
    (fun j => by
      ext u
      rw [mem_iUnion]
      exact ⟨fun hu => hQin j u hu, fun ⟨a, ha⟩ => (hQof j a u ha).1⟩)
    (fun j a => by
      rcases (Q j a).eq_empty_or_nonempty with he | ⟨u, hu⟩
      · rw [he]
        exact isPreconnected_empty
      · rw [(hQof j a u hu).2]
        exact isPreconnected_connectedComponentIn)
    (fun j a => by
      rcases (Q j a).eq_empty_or_nonempty with he | ⟨u, hu⟩
      · rw [he]
        exact isOpen_empty
      · rw [(hQof j a u hu).2]
        exact (hopen j).connectedComponentIn)
    (fun j a b hab => by
      rw [Set.disjoint_left]
      intro u ha hb
      apply hab
      have e : Q j a = Q j b := (hQof j a u ha).2.trans (hQof j b u hb).2.symm
      have ea : Q j a = a.1 := by
        ext w
        exact ⟨fun h => h.1, fun h => ⟨h, ha.2⟩⟩
      have eb : Q j b = b.1 := by
        ext w
        exact ⟨fun h => h.1, fun h => ⟨h, hb.2⟩⟩
      exact Subtype.ext (by rw [← ea, ← eb, e]))
    (frontier_subset_closure_sdiff_of_null μ hdim hS hreg σ D hcand
      (fun j u hu => ((hσ j u hu.1).differentiableAt one_ne_zero).differentiableWithinAt)
      (measure_cutsOf_eq_zero μ hD hσ hborder hsing htan))
  have heq : faceOf σ Q '' {p | ∃ u ∈ Q p.1 p.2, σ p.1 u ∈ frontier S} = keptFaces σ D S := by
    ext f
    constructor
    · rintro ⟨⟨j, a⟩, ⟨u, hu, huf⟩, rfl⟩
      obtain ⟨hu1, hQe⟩ := hQof j a u hu
      have hf : faceOf σ Q (j, a) = faceAt σ D j u :=
        congrArg (fun R => (⟨σ j, R⟩ : Face V E)) hQe
      rw [hf]
      exact (faceAt_mem_keptFaces_iff hD hσ hdim hS hreg hcand hu1).2
        ⟨u, mem_connectedComponentIn hu1, huf⟩
    · intro hf
      have hf' := hf
      obtain ⟨j, u, hu, rfl, -⟩ := hf'
      obtain ⟨w, hw, hwf⟩ := (faceAt_mem_keptFaces_iff hD hσ hdim hS hreg hcand hu).1 hf
      obtain ⟨a, ha⟩ := hQin j u hu
      have hQe := (hQof j a u ha).2
      refine ⟨(j, a), ⟨w, ?_, hwf⟩, congrArg (fun R => (⟨σ j, R⟩ : Face V E)) hQe⟩
      show w ∈ Q j a
      rw [hQe]
      exact hw
  rwa [heq] at h

/-- **The general trim, with patches that lie on one another.** As `solid_isBRep`, but the
patches may cover one another over areas, as the charts of one envelope or two coincident
faces do. Put them in order and merge them: the only conditions left are that the overlaps
have null borders, that no patch lies on itself over an area, and that borders and singular
points take no area. -/
theorem solid_isBRep_merged [LinearOrder ι] (hD : ∀ j, IsCompact (D j))
    (hσ : ∀ j, ∀ u ∈ D j, ContDiffAt ℝ 1 (σ j) u)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k)
    (hborder : ∀ j, μ (D j \ interior (D j)) = 0)
    (hsing : ∀ j, μ {u | u ∈ D j ∧ ¬ Function.Injective (fderiv ℝ (σ j) u)} = 0)
    (hself : ∀ j, μ (tangentialOf σ D j j) = 0)
    (hover : ∀ j k, k < j → μ (frontier (overlap σ D j k)) = 0)
    (hfin : ∀ j, (regionsOf σ (merged σ D) j).Finite) :
    IsBRep (keptFaces σ (merged σ D) S) (cutsOf σ (merged σ D)) S := by
  have hc : ∀ j, ContinuousOn (σ j) (D j) := fun j u hu =>
    (hσ j u hu).continuousAt.continuousWithinAt
  exact solid_isBRep μ (isCompact_merged hD) (fun j u hu => hσ j u (merged_subset hD j hu)) hdim
    hS hreg (by rw [iUnion_merged hD]; exact hcand) (measure_merged_border μ hD hc hborder hover)
    (fun j => measure_mono_null (by
      rintro u ⟨h1, h2⟩
      exact ⟨merged_subset hD j h1, h2⟩) (hsing j))
    (measure_tangentialOf_merged μ hD hσ hsing hself hover) hfin

/-! ### Booleans -/

omit [FiniteDimensional ℝ V] [FiniteDimensional ℝ E] [NormedSpace ℝ E] [Finite ι]
  [NormedAddCommGroup V] [NormedSpace ℝ V] [MeasurableSpace V] [BorelSpace V] in
/-- Off both boundaries the regularized difference and intersection are the plain ones, so a
probe is classified by asking each solid in turn. -/
theorem mem_boolean_iff_of_off {A B : Set E} (hB : IsClosed B) {x : E}
    (hxA : x ∉ frontier A) (hxB : x ∉ frontier B) :
    (x ∈ closure (A \ B) ↔ x ∈ A ∧ x ∉ B) ∧
      (x ∈ closure (interior A ∩ interior B) ↔ x ∈ A ∧ x ∈ B) := by
  have inside : ∀ {T : Set E}, x ∉ frontier T → x ∈ closure T → x ∈ interior T :=
    fun hT hc => by_contra fun h => hT ⟨hc, h⟩
  constructor
  · constructor
    · intro h
      refine ⟨interior_subset (inside hxA (closure_mono sdiff_subset h)), fun hb => ?_⟩
      obtain ⟨y, hy, hyd⟩ := mem_closure_iff.1 h _ isOpen_interior (inside hxB (subset_closure hb))
      exact hyd.2 (interior_subset hy)
    · exact fun h => subset_closure h
  · constructor
    · intro h
      exact ⟨interior_subset (inside hxA
          (closure_mono (inter_subset_left.trans interior_subset) h)),
        hB.closure_subset (closure_mono (inter_subset_right.trans interior_subset) h)⟩
    · exact fun h => subset_closure ⟨inside hxA (subset_closure h.1), inside hxB (subset_closure h.2)⟩

/-- **The Booleans of two solids as boundary representations.** Let smooth patches hold the
boundaries of two solids, coincident faces included, and meet the conditions of
`solid_isBRep_merged`. Then for the union, the regularized difference and the regularized
intersection alike, the faces kept by two probes each are a boundary representation. The
patches, the cuts and the regions are the same for all three; only the probes' answers
differ. -/
theorem boolean_isBRep [LinearOrder ι] {A B : Set E} (hA : IsClosed A) (hB : IsClosed B)
    (hrA : A ⊆ closure (interior A)) (hrB : B ⊆ closure (interior B))
    (hD : ∀ j, IsCompact (D j)) (hσ : ∀ j, ∀ u ∈ D j, ContDiffAt ℝ 1 (σ j) u)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E)
    (hcand : frontier A ∪ frontier B ⊆ ⋃ k, σ k '' D k)
    (hborder : ∀ j, μ (D j \ interior (D j)) = 0)
    (hsing : ∀ j, μ {u | u ∈ D j ∧ ¬ Function.Injective (fderiv ℝ (σ j) u)} = 0)
    (hself : ∀ j, μ (tangentialOf σ D j j) = 0)
    (hover : ∀ j k, k < j → μ (frontier (overlap σ D j k)) = 0)
    (hfin : ∀ j, (regionsOf σ (merged σ D) j).Finite) :
    IsBRep (keptFaces σ (merged σ D) (A ∪ B)) (cutsOf σ (merged σ D)) (A ∪ B) ∧
      IsBRep (keptFaces σ (merged σ D) (closure (A \ B))) (cutsOf σ (merged σ D))
        (closure (A \ B)) ∧
      IsBRep (keptFaces σ (merged σ D) (closure (interior A ∩ interior B)))
        (cutsOf σ (merged σ D)) (closure (interior A ∩ interior B)) :=
  ⟨solid_isBRep_merged μ hD hσ hdim (hA.union hB) (closure_interior_union hA hB hrA hrB).ge
      (Subset.trans (fun _ hx => (frontier_union_subset_of_closed hA hB hx).elim
        (fun h => Or.inl h.1) fun h => Or.inr h.1) hcand) hborder hsing hself hover hfin,
    solid_isBRep_merged μ hD hσ hdim isClosed_closure (closure_interior_closure_diff hB hrA).ge
      (Subset.trans (fun _ hx => (frontier_closure_diff_subset hA hB hx).elim
        (fun h => Or.inl h.1) fun h => Or.inr h.1) hcand) hborder hsing hself hover hfin,
    solid_isBRep_merged μ hD hσ hdim isClosed_closure
      (closure_mono (interior_maximal subset_closure (isOpen_interior.inter isOpen_interior)))
      ((frontier_regularized_inter_subset hA hB).trans hcand) hborder hsing hself hover hfin⟩

/-! ### The patches of a sweep -/

/-- The names of a sweep's patches: each face at the start and at the end, each edge's track,
and the patches of the envelope. -/
inductive SweepIndex (ιB ιL ιE : Type*)
  | start (i : ιB)
  | finish (i : ιB)
  | track (l : ιL)
  | envelope (e : ιE)

instance {ιB ιL ιE : Type*} [Finite ιB] [Finite ιL] [Finite ιE] :
    Finite (SweepIndex ιB ιL ιE) := by
  let f : ιB ⊕ ιB ⊕ ιL ⊕ ιE → SweepIndex ιB ιL ιE := fun a => match a with
    | .inl i => .start i
    | .inr (.inl i) => .finish i
    | .inr (.inr (.inl l)) => .track l
    | .inr (.inr (.inr e)) => .envelope e
  refine Finite.of_surjective f ?_
  rintro (i | i | l | e)
  · exact ⟨.inl i, rfl⟩
  · exact ⟨.inr (.inl i), rfl⟩
  · exact ⟨.inr (.inr (.inl l)), rfl⟩
  · exact ⟨.inr (.inr (.inr e)), rfl⟩

section Sweep

variable {ιB ιL ιE : Type*}

/-- **The patches of a sweep.** The motion `M` carries the faces `τ i`. Edge `l`, on the face
`fc l`, is given by `β l`, which gives a point of the face's border and an instant. The
patches `ε e` hold the envelope. -/
def sweepPatch (M : ℝ → E → E) (τ : ιB → V → E) (fc : ιL → ιB) (β : ιL → V → V × ℝ)
    (ε : ιE → V → E) : SweepIndex ιB ιL ιE → V → E
  | .start i => fun u => M 0 (τ i u)
  | .finish i => fun u => M 1 (τ i u)
  | .track l => fun v => M (β l v).2 (τ (fc l) (β l v).1)
  | .envelope e => ε e

/-- The patches' regions: the face's own, twice; the edge's parameters and instants; and the
region of each patch of the envelope. -/
def sweepRegion (K : ιB → Set V) (L : ιL → Set V) (G : ιE → Set V) :
    SweepIndex ιB ιL ιE → Set V
  | .start i => K i
  | .finish i => K i
  | .track l => L l
  | .envelope e => G e

omit [FiniteDimensional ℝ V] [FiniteDimensional ℝ E] [MeasurableSpace V] [BorelSpace V] in
/-- **These patches hold every candidate sheet**, when the edges hold each face's border and
the envelope's patches hold the places where a face's points move along the face. -/
theorem sweepSheets_subset {M : ℝ → E → E} {τ : ιB → V → E} {K : ιB → Set V} {fc : ιL → ιB}
    {β : ιL → V → V × ℝ} {L : ιL → Set V} {ε : ιE → V → E} {G : ιE → Set V}
    (hedges : ∀ i, frontier (K i) ×ˢ Icc (0 : ℝ) 1 ⊆ ⋃ l ∈ {l | fc l = i}, β l '' L l)
    (henv : ∀ i, (fun p : V × ℝ => M p.2 (τ i p.1)) ''
      criticalSet (fun p : V × ℝ => M p.2 (τ i p.1)) (K i ×ˢ Icc (0 : ℝ) 1) ⊆ ⋃ e, ε e '' G e)
    (i : ιB) : sweepSheets M (τ i) (K i) ⊆
      ⋃ j, sweepPatch M τ fc β ε j '' sweepRegion K L G j := by
  rintro x (((⟨⟨u, t⟩, ⟨hu, ht⟩, rfl⟩ | ⟨⟨u, t⟩, ⟨hu, ht⟩, rfl⟩) | ⟨p, hp, rfl⟩) | hx)
  · have ht' : t = 0 := ht
    subst ht'
    exact mem_iUnion.2 ⟨.start i, u, hu, rfl⟩
  · have ht' : t = 1 := ht
    subst ht'
    exact mem_iUnion.2 ⟨.finish i, u, hu, rfl⟩
  · obtain ⟨l, hl, v, hv, rfl⟩ := mem_iUnion₂.1 (hedges i hp)
    have hl' : fc l = i := hl
    subst hl'
    exact mem_iUnion.2 ⟨.track l, v, hv, rfl⟩
  · obtain ⟨e, he⟩ := mem_iUnion.1 (henv i hx)
    exact mem_iUnion.2 ⟨.envelope e, he⟩

omit [FiniteDimensional ℝ E] [MeasurableSpace V] [BorelSpace V] in
/-- **The patches of a regular envelope.** Let `Φ` carry a face's points over the compact region
`K`, and let `g` vanish where `Φ` has no invertible derivative, with a gradient that is not
zero where `g` vanishes. Then finitely many smooth patches `Φ ∘ γ k` over closed balls hold the
face's envelope; they run through zeros of `g`, and are regular where the contact does not
fold. They serve as the patches `ε` of `sweepPatch`. -/
theorem exists_envelope_charts {Φ : V × ℝ → E} {K : Set V} (hK : IsCompact K)
    (hΦ : ∀ p ∈ K ×ˢ Icc (0 : ℝ) 1, ContDiffAt ℝ 1 Φ p) {g : V × ℝ → ℝ}
    (hg : ∀ p ∈ K ×ˢ Icc (0 : ℝ) 1, ContDiffAt ℝ 1 g p)
    (hgc : criticalSet Φ (K ×ˢ Icc (0 : ℝ) 1) ⊆ {p | g p = 0})
    (hg' : ∀ p ∈ K ×ˢ Icc (0 : ℝ) 1, g p = 0 → fderiv ℝ g p ≠ 0) :
    ∃ (n : ℕ) (γ : Fin n → V → V × ℝ) (r : Fin n → ℝ), (∀ k, 0 < r k) ∧
      Φ '' criticalSet Φ (K ×ˢ Icc (0 : ℝ) 1) ⊆
        ⋃ k, (Φ ∘ γ k) '' Metric.closedBall (0 : V) (r k) ∧
      ∀ k, ∀ u ∈ Metric.closedBall (0 : V) (r k),
        g (γ k u) = 0 ∧ ContDiffAt ℝ 1 (Φ ∘ γ k) u ∧ (Unbent Φ g (γ k u) →
          HasStrictFDerivAt (Φ ∘ γ k) (fderiv ℝ (Φ ∘ γ k) u) u ∧
            Function.Injective (fderiv ℝ (Φ ∘ γ k) u)) := by
  have hZ : IsCompact {p | p ∈ K ×ˢ Icc (0 : ℝ) 1 ∧ g p = 0} :=
    (hK.prod isCompact_Icc).of_isClosed_subset
      (ContinuousOn.preimage_isClosed_of_isClosed
        (fun p hp => (hg p hp).continuousAt.continuousWithinAt)
        (hK.prod isCompact_Icc).isClosed isClosed_singleton) fun _ hp => hp.1
  obtain ⟨n, γ, r, hr, hcov, hγ⟩ := exists_finite_envelope_patches (V := V) (Φ := Φ) hZ
    (fun p hp => hΦ p hp.1) (fun p hp => hg p hp.1) (fun p hp => hp.2)
    (fun p hp => hg' p hp.1 hp.2) (by simp [Module.finrank_prod])
  exact ⟨n, γ, r, hr, (image_mono (by
    intro p hp
    exact ⟨hp.1, hgc hp⟩)).trans hcov, hγ⟩

/-- **The trim of a general sweep.** A solid `B`, closed and the closure of its interior, is
bounded by finitely many smooth faces `τ i` over compact regions `K i`, whose borders the edges
`β l` hold; a smooth motion `M`, with way back `ψ`, carries it through the instants `[0, 1]`.
The patches `ε e` hold the envelope: for a face with a regular envelope they are those of
`exists_envelope_charts`, and for a face that slides along itself they are the surface it
slides in. The patches of the sweep are then `sweepPatch`, over the regions `sweepRegion`.
Merge them where they lie on one another, cut them along their least cut set, and keep each
region by two probes. Where borders and singular points take no area, no patch lies on itself
over an area, the overlaps have null borders and the regions are finite in number, the kept
faces are a boundary representation of the sweep. A probe is in the sweep when the solid holds
it at some instant. -/
theorem sweep_isBRep_general [Finite ιB] [Finite ιL] [Finite ιE]
    [LinearOrder (SweepIndex ιB ιL ιE)] {B : Set E} {ψ M : ℝ → E → E} {τ : ιB → V → E}
    {K : ιB → Set V} {fc : ιL → ιB} {β : ιL → V → V × ℝ} {L : ιL → Set V} {ε : ιE → V → E}
    {G : ιE → Set V} (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E)
    (hB : IsClosed B) (hreg : B ⊆ closure (interior B))
    (hψ : Continuous fun p : E × ℝ => ψ p.2 p.1) (hopen : ∀ t, IsOpenMap (ψ t))
    (hMψ : ∀ t x, M t (ψ t x) = x) (hψM : ∀ t y, ψ t (M t y) = y)
    (hfaces : frontier B ⊆ ⋃ i, τ i '' K i) (hsub : ∀ i, τ i '' K i ⊆ B)
    (hK : ∀ i, IsCompact (K i))
    (hΦ : ∀ i, ∀ p ∈ K i ×ˢ Icc (0 : ℝ) 1, ContDiffAt ℝ 1 (fun p : V × ℝ => M p.2 (τ i p.1)) p)
    (hL : ∀ l, IsCompact (L l))
    (hβ : ∀ l, ∀ v ∈ L l, ContDiffAt ℝ 1 (β l) v ∧ β l v ∈ K (fc l) ×ˢ Icc (0 : ℝ) 1)
    (hedges : ∀ i, frontier (K i) ×ˢ Icc (0 : ℝ) 1 ⊆ ⋃ l ∈ {l | fc l = i}, β l '' L l)
    (hG : ∀ e, IsCompact (G e)) (hε : ∀ e, ∀ v ∈ G e, ContDiffAt ℝ 1 (ε e) v)
    (henv : ∀ i, (fun p : V × ℝ => M p.2 (τ i p.1)) ''
      criticalSet (fun p : V × ℝ => M p.2 (τ i p.1)) (K i ×ˢ Icc (0 : ℝ) 1) ⊆ ⋃ e, ε e '' G e)
    (hborder : ∀ j, μ (sweepRegion K L G j \ interior (sweepRegion K L G j)) = 0)
    (hsing : ∀ j, μ {u | u ∈ sweepRegion K L G j ∧
      ¬ Function.Injective (fderiv ℝ (sweepPatch M τ fc β ε j) u)} = 0)
    (hself : ∀ j, μ (tangentialOf (sweepPatch M τ fc β ε) (sweepRegion K L G) j j) = 0)
    (hover : ∀ j k, k < j →
      μ (frontier (overlap (sweepPatch M τ fc β ε) (sweepRegion K L G) j k)) = 0)
    (hfin : ∀ j, (regionsOf (sweepPatch M τ fc β ε)
      (merged (sweepPatch M τ fc β ε) (sweepRegion K L G)) j).Finite) :
    IsBRep (keptFaces (sweepPatch M τ fc β ε)
        (merged (sweepPatch M τ fc β ε) (sweepRegion K L G)) (sweep B ψ))
      (cutsOf (sweepPatch M τ fc β ε) (merged (sweepPatch M τ fc β ε) (sweepRegion K L G)))
      (sweep B ψ) := by
  have hcand : frontier (sweep B ψ) ⊆
      ⋃ j, sweepPatch M τ fc β ε j '' sweepRegion K L G j :=
    (frontier_sweep_faces hB hψ hMψ hψM hfaces hsub hK fun i p hp =>
      (hΦ i p hp).continuousAt.continuousWithinAt).trans
        (iUnion_subset (sweepSheets_subset hedges henv))
  refine solid_isBRep_merged μ ?_ ?_ hdim (isClosed_sweep hB hψ)
    (closure_interior_sweep hB hreg hψ hopen).superset hcand hborder hsing hself hover hfin
  · rintro (i | i | l | e)
    · exact hK i
    · exact hK i
    · exact hL l
    · exact hG e
  · rintro (i | i | l | e) u hu
    · exact ContDiffAt.comp u (g := fun p : V × ℝ => M p.2 (τ i p.1))
        (hΦ i (u, 0) ⟨hu, left_mem_Icc.2 zero_le_one⟩) (contDiffAt_id.prodMk contDiffAt_const)
    · exact ContDiffAt.comp u (g := fun p : V × ℝ => M p.2 (τ i p.1))
        (hΦ i (u, 1) ⟨hu, right_mem_Icc.2 zero_le_one⟩) (contDiffAt_id.prodMk contDiffAt_const)
    · exact ContDiffAt.comp u (g := fun p : V × ℝ => M p.2 (τ (fc l) p.1))
        (hΦ (fc l) (β l u) (hβ l u hu).2) (hβ l u hu).1
    · exact hε e u hu

end Sweep

end General

end BRep
