# The exact trim of a swept solid

*Mathematics for exact B-rep operations, with every stated theorem proved in Lean 4.*

## Summary

A solid moves. The set of points it passes over is the *sweep*. A B-rep kernel has to
produce the sweep's boundary exactly: which surfaces bound it, and which part of each
surface is kept. The second half is the *trim*, and it is where kernels go wrong, because
the surfaces that could bound the sweep cross each other and themselves, and most of what
they carry is inside the sweep.

This paper gives the trim as mathematics. The results, in order:

1. **One setting for every union.** A Boolean union, an extrusion, a revolution, a general
   sweep and a Minkowski sum are each the union of a family of solids over a compact set of
   parameters, and the first theorems are proved for such a family, once. Intersection and
   difference are not such unions; they have their own theorems, and the trim by sheets
   (item 7) covers them too.
2. **Where the boundary can be.** A boundary point of the union is touched by a member and
   strictly inside no member. For a sweep this gives the candidate surfaces as the solutions
   of equations: the contact condition, to first and second order, with the two ends of the
   motion and the solid's edges handled.
3. **Where a surface can change from kept to dropped.** Only across a *crease*, where a
   second member touches, or a *fold*, where the contact turns over in time. Both are
   solutions of equations, so the trim curves are too.
4. **One decision per piece.** A connected piece of a candidate surface that meets no
   crease and no fold is on the boundary all over, or inside the sweep all over.
5. **How to make the decision.** By one point of the piece, or by a witness point beside
   it. A piece is kept exactly when the solid is strictly away from its witness at every
   instant. Both rules are proved sound and complete.
6. **The result is a solid.** The sweep of a solid is closed and is the closure of its
   interior.
7. **Solids with edges, with no derivative anywhere.** Cut the candidate surfaces wherever
   they are not a single two-sided sheet: where two cross or touch, and where one ends.
   Each connected piece is then on the boundary all over or off it all over, and it is on
   the boundary exactly when, of two probe points across the sheet, one is in the sweep and
   the other is not.
8. **The trim in a kernel's terms.** For candidates given by equations, or by patches over
   regions of their parameters, the sheet condition becomes a gradient that is not zero or a
   derivative that is one to one, and the keep test becomes two membership tests a small step
   to either side. The result is a boundary representation: finitely many faces, each a
   surface over a region, with their edges and an outward side.
9. **The general trim.** For any finitely many smooth patches the cuts and the regions are
   given by definition. Crossings at an angle take no area, patches that lie on one another
   are merged, and what is asked of the data is a short list of generic conditions. For a
   solid with smooth faces under a smooth motion the patches themselves are constructed
   (Theorems 38 to 43).

Section 9 lists what is proved in Lean and what is not. Section 8 works seven cases from
start to finish, among them a ball swept through space, a box turned about an axis off it,
and a motion whose envelope folds and crosses itself; in each, every piece is kept or dropped
by a test that does not know the boundary.

Notation: $\partial S$ is the boundary of $S$ (Lean: `frontier`), $\operatorname{int} S$
its interior, $\overline{S}$ its closure. Names in `code` are Lean declarations in
`lean/BRep/`.

## 1. A compact family of solids

Let $X$ be a topological space (the space the solids live in; $\mathbb{R}^3$ in use), $T$ a
compact space of parameters, and $F : X \times T \to \mathbb{R}$ jointly continuous. The
member with parameter $t$ is

$$S_t = \{x : F(x,t) \le 0\},$$

so $F(\cdot,t)$ is negative strictly inside the member, zero where it is touched, positive
outside. A signed distance is one such function, and nothing below needs more than
continuity. The object of study is the union

$$S = \bigcup_{t \in T} S_t = \{x : \exists t,\ F(x,t) \le 0\}. \qquad \text{(`swept`)}$$

| $T$ | the family | $S$ |
|---|---|---|
| two points | two solids $A$, $B$ | the Boolean union $A \cup B$ |
| $[0,1]$ | a solid at each instant of a motion | a sweep; extrusion and revolution are cases |
| $[0,1]^2$ | a solid translated over a patch | a Minkowski sum with a surface |

Two more sets carry the theory:

$$\text{buried} = \{x : \exists t,\ F(x,t) < 0\}, \qquad
\text{shell} = \{x : \forall t,\ F(x,t) \ge 0 \ \text{and}\ \exists t,\ F(x,t) = 0\}.$$

With $m(x) = \min_t F(x,t)$, which exists because $T$ is compact, these are $\{m < 0\}$ and
$\{m = 0\}$, and $S = \{m \le 0\}$ is their disjoint union (`swept_eq_buried_union_shell`).

**Theorem 1** (`isClosed_swept`, `isOpen_buried`, `frontier_swept_subset_shell`,
`frontier_swept_eq`). $S$ is closed, the buried set is open and lies in
$\operatorname{int} S$, and

$$\partial S \subseteq \text{shell}, \qquad \partial S = \text{shell} \cap \overline{X \setminus S}.$$

*Proof.* $S$ is the projection to $X$ of the closed set $\{F \le 0\} \subseteq X \times T$,
and projection along a compact factor is a closed map. The buried set is the projection of
an open set. A boundary point is in $S$ because $S$ is closed, and not buried because the
buried set is open and inside $S$; so it is on the shell. $\square$

The shell can be larger than the boundary. Take the two half-planes $\{x \le 0\}$ and
$\{x \ge 0\}$: every point of the line $x = 0$ is on the shell, and the union is the whole
plane, which has no boundary. This is why a second fact is needed to keep a piece, and
Sections 3 and 4 supply it two ways.

## 2. Sheets, creases, folds

A **sheet** is a set $P \subseteq X$ with a choice $\tau : P \to T$ of a member that touches
each point: $F(x, \tau(x)) = 0$. For a sweep, $\tau(x)$ is the instant of contact.

Three conditions at a point $x$ of a sheet, with $\tau = \tau(x)$:

* **Crease** (`Crease`). $x$ is not buried, and a member other than $\tau$ also touches it:
  $\exists t \ne \tau,\ F(x,t) = 0$.
* **Unfolded along $P$** (`Unfolded`). There is a neighbourhood $W$ of $\tau$ such that the
  points of $P$ near $x$ are strictly inside no member of $W$: the members near the one in
  contact stay out of the sheet.
* **Outward** (`Outward`). There is a neighbourhood $W$ of $\tau$ such that points as close
  to $x$ as wished are strictly outside every member of $W$: the members near the one in
  contact do not fill a neighbourhood of $x$.

**Theorem 2** (`eventually_unburied`). Let $x \in P$ be not buried, not on a crease, and
unfolded along $P$. Then the points of $P$ near $x$ are not buried.

*Proof.* Take $W$ from the unfolded condition. Outside the interior of $W$ every member is
strictly away from $x$, since the only member touching $x$ is $\tau$ and $x$ is not buried.
That set of parameters is compact, so the same holds at every point near $x$. Inside $W$ the
points of $P$ near $x$ are strictly inside no member, by the condition. $\square$

**Theorem 3** (one decision per piece; `piece_buried_or_unburied`). A connected sheet that
meets no crease and is unfolded at each of its points that is not buried is buried all over
or not buried anywhere.

*Proof.* The buried points of $P$ are open in $P$ by Theorem 1, and the points that are not
buried are open in $P$ by Theorem 2. $P$ is connected. $\square$

This is the theorem the trim rests on. It says the only places a candidate surface can pass
from the boundary into the sweep are creases and folds, so cutting along those leaves pieces
that are decided whole.

## 3. Deciding a piece from one of its points

**Theorem 4** (`mem_frontier_swept_of_outward`). A point that a member touches, that is not
buried, not on a crease, and outward, is on $\partial S$.

**Theorem 5** (the trim of regular pieces; `piece_frontier_or_interior`, `trim_regular`).
Let the sheets be cut along a set $C$ into connected pieces $P_i$, disjoint from $C$,
that between them hold every boundary point off $C$. Suppose each piece meets no crease, and
at each of its points that is not buried is unfolded along itself and outward. Then every
piece lies in $\partial S$ or in $\operatorname{int} S$, and

$$\partial S \setminus C = \bigcup \{P_i : \text{some point of } P_i \text{ is not buried}\}.$$

So the test for a piece is: take any one point $x$ of it and ask whether
$\min_t F(x,t) \ge 0$. The value is zero when kept and negative when dropped.

## 4. Deciding a piece from a witness beside it

Testing a point that lies on the surface asks whether a minimum is exactly zero. A witness
off the surface asks a strict question instead.

A **collar** of a piece $P$ is a connected set $Q$ with $P \subseteq \overline{Q}$ that
meets no point of the shell. A thin one-sided layer beside the piece, tapering to nothing at
the piece's border, is the picture.

**Theorem 6** (`collar_subset`, `piece_subset_frontier_of_collar`,
`piece_subset_buried_of_collar`, `piece_trim`). Let $P$ be a sheet with a collar $Q$ and a
witness $w \in Q$.

* If $w \notin S$ then $P \subseteq \partial S$.
* If $w \in S$, and $P$ meets no crease, and $P$ is unfolded along $Q$ (the collar lies out
  of the members in contact with $P$), then $P$ is buried, so no point of it is on
  $\partial S$.

*Proof.* The collar is connected and misses the shell, so it lies wholly outside $S$ or
wholly in the buried set (it cannot be in $S$ and not buried without meeting the shell). In
the first case every point of $P$ is a limit of points outside $S$ and is in $S$. In the
second, a point of $P$ that were not buried would, by Theorem 2 applied along $Q$, have
points of $Q$ near it that are not buried. $\square$

**Theorem 7** (the trim by witnesses; `trim_correct`). Cut the sheets along a set $C$ that
holds every crease into pieces $P_i$ covering $\partial S \setminus C$, each with a collar
$Q_i$ out of its own members and a witness $w_i \in Q_i$. Then

$$\partial S \setminus C = \Big(\bigcup \{P_i : w_i \notin S\}\Big) \setminus C.$$

**Theorem 8** (one probe per piece; `piece_trim_probe`). For a regular piece as in
Theorem 5 the collar need not run beside the whole piece. One connected probe $Q$ from one
point $x$ of the piece out to a witness $w$ is enough, if it misses the shell and leaves $x$
out of the member in contact: if $w \notin S$ the whole piece is on $\partial S$, and if
$w \in S$ the whole piece is in $\operatorname{int} S$.

Theorem 8 is the rule a kernel runs: one sample point per piece, one short step off the
surface, one membership test of the witness. The hypothesis that the probe misses the shell
is the reason the step must be shorter than the distance to the next sheet.

**Theorem 9** (across a crease; `eventually_frontier_swept_iff_two_lobes`). Let every
parameter outside the interiors of two compact windows $K_1$, $K_2$ be strictly away from
$x$, and let
$L_j = \bigcup_{t \in K_j} S_t$ be the two lobes. Near $x$, off
$\partial L_1 \cap \partial L_2$,

$$y \in \partial S \iff y \in (\partial L_1 \setminus L_2) \cup (\partial L_2 \setminus L_1).$$

So a crease is locally the edge of a Boolean union of two solids: each sheet is kept up to
the crease and dropped beyond it, and the decision on one side of a crease fixes the
decision on the other.

**Theorem 10** (the union is a solid; `closure_interior_swept`, `closure_interior_sweep`).
If every point of $S$ is a limit of buried points then $S = \overline{\operatorname{int} S}$.
In particular the sweep of a solid $B = \overline{\operatorname{int} B}$ by a motion of the
whole space is the closure of its interior: it has no stray sheets or threads.

## 5. Sweeps: the candidates and the cuts as equations

Now $T = [0,1]$ and $G(x,t)$ is a function that is negative where the solid holds the point
$x$ strictly at the instant $t$, zero where it touches it and positive outside,
differentiable in $t$ (`sweptI`). Write $G_t$, $G_{tt}$ for time derivatives.

The theorems of this section that use derivatives ask for them at every point and instant,
not only on the surface. That suits a solid given by one smooth equation, such as a ball
by $|x - c(t)|^2 - r^2$. It excludes the signed distance itself, which has no gradient on
the solid's medial axis, and any solid with edges. For those, Section 6 is the trim to use:
it asks for derivatives only of the candidate surfaces, and only off the cuts.

**Contact** (`ContactAt`). The pair $(x,t)$ is a contact if $G(x,t) = 0$ and

* for $0 < t < 1$: $G_t(x,t) = 0$ and $G_{tt}(x,t) \ge 0$;
* for $t = 0$: $G_t(x,0) \ge 0$ (the solid is not coming toward $x$);
* for $t = 1$: $G_t(x,1) \le 0$ (the solid is not going away from $x$).

**Theorem 11** (the candidates are complete; `shell_subset_contactSet`,
`frontier_sweptI_subset_contactSet`, `exposure_nonneg`). Every point of the shell, and so
every point of $\partial S$, is a contact at some instant.

*Proof.* At a shell point $g(t) = G(x,t)$ is nowhere negative on $[0,1]$ and zero at some
$t$, so $t$ is a minimum: $g' = 0$ and $g'' \ge 0$ inside, and the one-sided conditions at
the ends. $\square$

The contact set is three kinds of surface: the part of the solid's boundary at the start
that the solid is leaving, the part at the end that it arrived with, and between them the
*envelope* $G = G_t = 0$. The second-order condition removes at once the part of the
envelope where the contact is a maximum in time.

Four sets cut the contact set, each given by equations:

| set | definition | what it is |
|---|---|---|
| `crossingSet` | contacts at two instants $t \ne s$ | sheets crossing each other or themselves |
| `foldSet` | $0 < t < 1$, contact, $G_{tt} = 0$ | the envelope's turning edge |
| `rimSet` | $t \in \{0,1\}$, contact, $G_t = 0$ | where a cap meets the envelope |
| `flatSet` | contact with zero gradient in $x$ | where a sheet has no normal |

In $\mathbb{R}^3$ the crossing set is the solution of four equations
$G(x,t) = G_t(x,t) = G(x,s) = G_s(x,s) = 0$ in the five unknowns $(x,t,s)$, and the fold
set of three equations in four unknowns: both are curves in general. These are the exact
trim curves. In the product of space and time they are the double curve and the cusp curve
of the outline of $\{G \le 0\} \subseteq X \times [0,1]$ seen along the time axis.

**Theorem 12** (`crease_subset_crossingSet`). Every crease is in the crossing set.

**Theorem 13** (`unfolded_of_convex`, `unfolded_of_exposure_pos`,
`unfolded_start_of_deriv_pos`, `unfolded_end_of_deriv_neg`). Along a piece whose instants of
contact vary continuously, a contact is unfolded where $G_{tt} > 0$ (inside the motion),
where $G_t > 0$ (start cap), where $G_t < 0$ (end cap). So a piece off the fold set and the
rims is unfolded.

**Theorem 14** (`outward_of_fderiv_ne_zero`). A point that is not buried, with a contact at
which the gradient of $G$ in $x$ is not zero, is outward.

**Theorem 15** (the trim of a smooth sweep; `trim_sweptI_smooth`). Let $G$ be continuous
with $G_t$, $G_{tt}$ and the gradient in $x$ continuous. Let $C$ contain the crossing, fold,
rim and flat sets. Let the contact set off $C$ be covered by connected pieces $P_i$ disjoint
from $C$, each with its instants of contact $\tau_i$ continuous on it. Then

$$\partial S \setminus C = \bigcup \{P_i : \exists x \in P_i,\ \forall t \in [0,1],\ G(x,t) \ge 0\}.$$

Every hypothesis here is a condition on $G$ and its derivatives or a statement that the
pieces are what is left after cutting. Nothing is assumed about the answer.

**Theorem 16** (`trim_sweptI_correct`, `sweptI_piece_probe`). The witness forms of the same:
a piece is kept exactly when

$$\forall t \in [0,1],\quad G(w_i, t) > 0,$$

that is, when the witness is in the solid during no span of time. A straight probe from one
point of a regular piece to the witness is enough, if it meets no candidate sheet on the way
and leaves the point out of the solid at the instants near the point's own.

**Deciding the test** (`pos_of_lipschitz_samples`, `ball_disjoint_sweptI`,
`ball_subset_interior_sweptI`). If $|G(w,s) - G(w,t)| \le L|s - t|$, the strict test is
settled by finitely many evaluations: sampled instants $s$ such that every $t$ has
$L|s - t| < G(w,s)$ for one of them. If $G$ changes in space no faster than $K$, a centre
with $G > Kr$ at every instant puts the whole ball of radius $r$ outside the sweep, and a
centre with $G < -Kr$ at one instant puts it inside; so a witness known only to within $r$
still decides.

## 6. Solids given by their faces

A B-rep solid has edges, and a function $G$ for it is not differentiable across them.
Sections 1 to 4 do not use derivatives, so the trim theorems hold as they stand. What
changes is how the candidates are found.

Let $\psi_t$ take a point of space to its place in the solid's frame at the instant $t$, so
the solid occupies $\psi_t^{-1}(B)$ and the sweep is
$\{x : \exists t,\ \psi_t(x) \in B\}$ (`sweep`). Any continuous maps are allowed: rotation
and translation together, or a deforming motion.

**Theorem 17** (`isClosed_sweep`, `frontier_sweep_subset`). The sweep of a closed solid is
closed, and its boundary is swept by the solid's boundary:
$\partial(\text{sweep } B) \subseteq \text{sweep}(\partial B)$.

**Theorem 18** (the lead is zero; `lead_eq_zero`, `lead_start`, `lead_end`). Where the solid
$\{\varphi \le 0\}$ touches a boundary point $x$ of the sweep at an instant inside the
motion, the gradient of $\varphi$ there is perpendicular to the velocity of $x$ through the
solid's frame. At the start the velocity points out of the solid or along it; at the end,
into it or along it.

**Theorem 19** (edges; `contact_convex_edge`, `contact_concave_edge`). On a convex edge,
where the solid is locally the common part of two smooth solids, a contact needs the two
faces' rates not both positive and not both negative: the velocity lies between the faces.
On a concave edge, where it is locally their union, both faces must meet the contact
condition at once.

**Theorem 20** (the boundary of an image; `frontier_image_subset`,
`frontier_parametric_sweep`). For a continuous map $\Phi$ and a compact set $M$,

$$\partial\,\Phi(M) \subseteq \Phi(\partial M) \cup \Phi(\text{crit}),$$

where crit is the set of points of $M$ at which $\Phi$ has no invertible derivative
(`criticalSet`). With $M = K \times [0,1]$ and $\Phi(u,t)$ the place of the point $u$ at the
instant $t$, the right side is the body at the start, the body at the end, the sweep of the
body's own boundary, and the envelope. This covers a face or an open shell swept through
space, not only a solid.

**Theorem 21** (the candidate sheets of a swept B-rep; `frontier_sweep_faces`). Let the
boundary of $B$ be covered by faces $\sigma_i(D_i)$ with $D_i$ compact, and let $M_t$ carry
the solid to its place at the instant $t$. Every boundary point of the sweep is, for some
face $i$: a point of the face at the start, a point of the face at the end, a point swept by
an edge of the face, or a point of the face's envelope, where $(u,t) \mapsto M_t\sigma_i(u)$
has no invertible derivative.

**Theorem 22** (`notMem_criticalSet_of_transversal`). At a point of a face where the face is
regular and the point's velocity does not lie along the moved face, the map of Theorem 21
has an invertible derivative. So a face's envelope lies where the velocity lies along the
face (the lead is zero) or the face's own parametrization is singular.

Theorems 21 and 22 give the candidate sheets of any B-rep under any motion with no
reference to a distance function. The rest of this section trims them, with no function at
all: only whether the sweep holds a point.

**Theorem 23** (a swept face is a solid; `regular_image`,
`regular_image_of_hasStrictFDerivAt`). Let $A \subseteq \overline{\operatorname{int} A}$,
and let $\Phi$ be continuous on $A$ with an invertible derivative at every point inside it.
Then $\Phi(A) \subseteq \overline{\operatorname{int} \Phi(A)}$, with equality when $A$ is
compact, since $\Phi(A)$ is then closed. With $A$ a face's region
times the motion's time, this covers the sweep of a face or of an open profile, which
Theorem 10 does not: it is a solid where the face is nowhere carried along itself.

### The trim by sheets

The trim can also be stated on the candidate surfaces alone, with no function $F$ and no
derivative.

Call a set $M$ of candidates a *single two-sided sheet* at a point $x$ if $x$ has an open
window $U$ in which what is left off $M$ is two connected sides, and every point of $M$ in
$U$ is a limit of both sides (`TwoSided`, `IsSheetAt`). A plane is one at each of its
points; so is a surface bent along an edge; so is a smooth surface near a regular point
(Theorem 27).
$M$ is not one where two candidate surfaces cross, or where three or more meet. At the open
end of a surface the two sides are one and the same set, and the definition allows it; such
a sheet is never boundary (`TwoSided.disjoint_frontier_of_sides_meet`), which is right, for
a solid's boundary has no free edge.

Let $S$ be a solid, closed and the closure of its interior, with $\partial S \subseteq M$.

**Theorem 24** (the parity rule; `TwoSided.mem_frontier_iff`). In a window, take one probe
point on each side of the sheet. A point of the sheet is on $\partial S$ exactly when one
probe is in $S$ and the other is not.

*Proof.* Each side is connected and misses $\partial S$, so it is wholly inside $S$ or
wholly outside (`piece_subset_interior_or_disjoint_closure`, the lemma under the Boolean
trim of Section 7). Both inside: the window is in $S$, so the point is interior. Both outside: $S$ has no interior in the window, so a solid has no point
there. One of each: every point of the sheet is a limit of points inside and of points
outside. $\square$

**Theorem 25** (one decision per piece; `TwoSided.subset_frontier`,
`TwoSided.sides_of_mem_frontier`, `piece_subset_frontier_or_disjoint`). Where $\partial S$
reaches a sheet it takes the whole sheet in the window, and then one side of the window
lies in $\operatorname{int} S$ and the other holds no point of $S$: the kept face has an
outward side, and it is the side whose probe is out. So a connected piece of $M$ that is a
single sheet at each of its points is wholly on $\partial S$ or wholly off it.

**Theorem 26** (the trim by sheets; `trim_sheets`, `trim_sheets_probes`,
`trim_sweep_sheets`, `trim_sweep_sheets_probes`, `piece_trim_two_probes`,
`frontier_eq_closure_kept`). Cut $M$ along a set $C$ off which it is everywhere a single
sheet, into connected pieces $P_i$. Give each piece one of its points, a window there, and
a probe on each side, $y_i^+$ and $y_i^-$. Then

$$\partial S \setminus C = \bigcup\,\{P_i : \text{exactly one of } y_i^+,\ y_i^- \text{ is in } S\}.$$

The test of a piece is the membership of two points in $S$ and nothing else; in particular
it does not ask whether any point is on $\partial S$. For a sweep, a probe is in $S$ when
the solid holds it at some instant, so a piece is kept exactly when the solid reaches one of
its probes and never reaches the other. If the cuts are thin in the boundary, $\partial S$
is the closure of the kept pieces. For a sweep the two hypotheses on $S$ are Theorems 10
and 17, so the statement holds for the sweep of any closed solid that is the closure of its
interior, by any continuous motion of space, with edges and corners.

**Theorem 27** (when the candidates are a sheet; `twoSided_of_chart`, `isSheetAt_of_chart`,
`isSheetAt_of_graph`, `IsSheetAt.image`, `isSheetAt_abs_graph`,
`isSheetAt_of_regular_patch`). Let a map, continuous on a box $W \times (-r, r)$ with $W$
connected, carry the box onto an open set and carry exactly the middle slice
$W \times \{0\}$ into $M$. Then $M$ is a single sheet along the slice, with the image of
the box for a window and the images of its two halves for the sides, so a probe is the image
of any point of a half. So $M$ is a single
sheet wherever, within a band, it is the graph of a continuous function over a connected
open set, in any coordinates that a homeomorphism of space gives; the function need not be
smooth, and the graph of $|x|$ is a single sheet at its corner. In particular, let
$\Psi(u, s)$ thicken a patch of $M$: $\Psi(u, 0)$ runs over the patch, and the derivative
of $\Psi$ at $(u_0, 0)$ is invertible, which says the patch is regular there and $s$ leads
off its tangent plane. If the candidates near $\Psi(u_0, 0)$ are the patch and nothing else,
$M$ is a single sheet there, by the inverse function theorem.

**Theorem 28** (the candidates as patches; `exists_twoSided_of_patches`,
`isSheetAt_of_patches`). Let the candidates be finitely many patches $\sigma_j(D_j)$ with
$D_j$ compact. At a point of one patch that is inside the patch's domain, on no other patch,
passed once by its own, and regular, the candidates are a single sheet. So Theorem 26
applies with

$$C \supseteq \bigcup_j \sigma_j(\partial D_j)\ \cup \bigcup_{j \ne k} \sigma_j(D_j) \cap \sigma_k(D_k)\ \cup\ \{\text{points a patch passes twice, or where it is not regular}\}.$$

Nothing is asked about how one
patch continues another across a border: the borders are cuts, and each piece then lies in
one patch.

**Theorem 29** (a search by exclusion misses no crossing, and closes in on them;
`disjoint_image_of_far`, `inter_image_subset_unexcluded`, `exists_dist_lt_mem`,
`kept_pairs_subset`, `search_complete`, `crossings_found`). Cover two patches by boxes. If
the image of one box lies within $\rho_1$ of a point, the image of another within $\rho_2$ of
a second point, and the points are more than $\rho_1 + \rho_2$ apart, the pair holds no
crossing. Every crossing lies on a box of the first patch in some pair not excluded this
way. The same holds for a search that halves boxes until they are small, whatever its bound,
so long as the bound clears only boxes that hold nothing sought. And the boxes left close in
on the crossings: for any open set $N$ of parameter pairs that holds every crossing there is
a size of box below which every pair left lies in $N$. This needs only that the patches are
compact and continuous. The patches may touch or overlap; nothing asks them to cross at an
angle.

The boxes left are where the crossings are, and not the cut. They have area, and a cut with
area hides the boundary under it: Theorem 26 stays true with such a $C$, but says nothing of
$\partial S$ on $C$, and Theorem 35 does not apply.

**Theorem 30** (only the cuts that show; `piece_subset_frontier_or_disjoint_of_shown`,
`trim_sheets_shown`). In Theorem 26 the pieces need be single sheets only at their points on
$\partial S$. A crossing inside the sweep may be left uncut: the pieces through it are still
decided whole. So the search of Theorem 29 may throw away every pair of patches it can show
to be buried (`disjoint_of_buried`), which for a long motion is most of them.

*Proof.* Where $\partial S$ meets the piece, it takes the piece's part of a window. So the
piece's points on $\partial S$ are open in the piece, and they are closed in it because
$\partial S$ is closed. $\square$

So the cut set is: the curves where two candidate surfaces cross, the borders of the patches,
and the points where a candidate's parametrization is singular, and of those only what lies
on $\partial S$. Against Theorem 15 this asks less of the data and more of the test. It needs
no derivative of $G$, no unfolded or outward condition and no flat set, and it holds across
an edge of the sweep's own boundary, where the sheet only bends. In return each piece needs
two probes classified against the sweep, by the tests of Sections 4 and 5, in place of one
inequality at a point of the piece.

### The trim in a kernel's terms

`Regular.lean` states the same trim for the two forms in which a kernel holds its
candidates, with every hypothesis a condition on the candidates and the test a pair of
membership tests.

**Theorem 31** (a sheet from an equation; `exists_twoSided_of_flattening`,
`exists_twoSided_of_implicit`, `isSheetAt_of_implicit`,
`eventually_mem_frontier_iff_probes`). Let the candidates near $x$ be the zero set of a
function $g$ together with a closed set that misses $x$. If $g$ has a strict derivative at
$x$ that is not zero, $M$ is a single sheet at $x$, and its two sides are where $g > 0$ and
where $g < 0$. Probes that come to $x$ from the two sides decide it once they are near
enough.

**Theorem 32** (the trim by equations; `trim_by_equations`). Cut the candidates along $C$
into connected pieces $P_i$. Let each piece lie on the zero set of its own $g_i$, with a
gradient nowhere zero on the piece, and miss the other candidates near each of its points.
Give each piece a point $x_i$ and a direction $n_i$ along which $g_i$ rises. Then

$$\partial S \setminus C = \bigcup \{P_i : \text{for arbitrarily small } s > 0,\
\text{exactly one of } x_i + s\,n_i,\ x_i - s\,n_i \text{ is in } S\}.$$

The test is stable: for all small $s$ it gives the same answer, so any one step that is
small enough decides the piece.

**Theorem 33** (the trim of an arrangement; `Arrangement.exists_twoSided`,
`Arrangement.trim`, `Arrangement.trim_probes`, `Arrangement.face_subset_frontier_or_disjoint`).
An *arrangement* (`Arrangement`) is a family of patches $\sigma_j$ over compact regions
$D_j$ with a cut set $C$ that holds each patch's border, the points on two patches, the
points one patch passes twice, and the points where a patch's derivative is not one to one.
Cut each $D_j$, off $C$, into connected regions $Q_{j,a}$. Then $\partial S \setminus C$ is
exactly the faces $\sigma_j(Q_{j,a})$ kept by two probes, $\sigma_j(u) \pm s\,\nu$ with
$\nu$ any direction off the patch's tangent plane at $u$.

**Theorem 34** (the result is a boundary representation; `Arrangement.isBRep`,
`Arrangement.kept_iff_probes`, `Arrangement.isBRep_probes`, `Arrangement.isBRep_steps`,
`Arrangement.exists_clear_step`). With finitely many patches and open regions, and cuts that
hide no boundary, the kept faces are a *boundary representation* of $S$ (`IsBRep`):

* there are finitely many faces, and $\partial S$ is the union of their surfaces over the
  closed regions;
* each region is open and connected, with compact closure; the surface is continuous on the
  closure, one to one and regular on the region;
* the borders of faces lie in the cut set and the insides off it, and the insides of two
  faces share no point; so off the edges a boundary point is inside exactly one face
  (`IsBRep.existsUnique_face`);
* at each point inside a face, every direction off the tangent plane leads out of the solid
  one way and strictly into it the other (`PointsOut`): the face has an outward side.

Which faces are kept is decided by two membership tests each. The step of the probes has a
certificate: any length $r$ such that neither path $\sigma_j(u) \pm s\nu$, $0 < s \le r$,
meets a candidate. Such an $r$ exists for every region, every $u$ in it and every $\nu$ off
the tangent plane.

**Theorem 35** (cuts that hide no boundary; `frontier_subset_closure_sdiff_of_null`,
`frontier_subset_closure_sdiff`, `frontier_subset_closure_sdiff_of_finite`,
`frontier_eq_closure_of_cuts`). If each patch is differentiable at the parameters that go
into $C$, and those parameters have measure zero, then every point of $\partial S$ on $C$ is a
limit of points of $\partial S$ off $C$, so $\partial S$ is the closure of the kept pieces. So
curves hide no boundary in space, nor points in the plane.

*Proof.* Let $x \in \partial S$ and suppose that near $x$ all of $\partial S$ is in $C$. Take
$p$ strictly inside $S$ and $q$ outside it, both near $x$, and project space along $q - p$
onto a hyperplane. Every line parallel to $q - p$ close to that through $p$ starts inside
$S$ and ends outside, so it crosses $\partial S$, in $C$. So the image of $C$ under the
projection holds an open set. But it is the image, under differentiable maps between spaces
of one dimension, of sets of measure zero, and has measure zero. $\square$

**Theorem 36** (the count; `count`, `count_eq_zero_iff`, `count_eq_add_one`,
`TwoSided.mem_frontier_iff_count`). Divide the motion's time into spans and count the spans
in which the solid holds a point. The count is zero exactly outside the sweep. Across the
sheet of one span, and no other, it changes by one. So a piece is kept exactly when, of the
counts of its two probes, one is zero and the other is not. Round a cut where each piece
changes the count by one, up or down, the pieces' counts above that of the first wedge
follow from the directions alone (`Exec.about_spec`), and a program that spreads known
counts from cut to cut never tells a wrong one (`Exec.spread_sound`). The link between the
two is `Exec.about_count`: for a way round an edge in space, through one point of each wedge,
that crosses one span's sheet at a time, the integers the program gives are the true counts
of the solid. One walk through time can so settle many pieces.

### Deciding a probe

**Theorem 37** (every probe is decided; `walk`, `notMem_sweptI_of_walk`,
`mem_sweptI_of_walk`, `probe_decided`). Let $G(x,\cdot)$ change no faster than $L$. The walk
starts at the first instant, and from an instant $t$ with $G(x,t) = d > 0$ steps on by a
share $\rho < 1$ of $d/L$, or by a least step $\sigma$ if that is longer; it stops when it
finds an instant that holds $x$, or at the last instant. An answer "in" is always right; an
answer "out" is right when $\sigma = 0$. And if $x$ is on no sheet, then

* if $x$ is outside the sweep, the walk with $\sigma = 0$ ends and says so;
* if $x$ is in the sweep, the walk with any small enough $\sigma > 0$ ends and says so.

So the two, run in turn with $\sigma$ shrinking, always end with the right answer, with no
tolerance to choose. A probe of Theorem 26 or 32 is off the candidates by construction, so
where the candidates hold the shell the theorem applies to it.

*Proof.* Outside, $G(x,\cdot)$ has a least value $m > 0$ on $[0,1]$, and every step is at
least $\rho m / L$. Inside and off the shell, $G(x,s) = -d < 0$ at some $s$. With
$\sigma \le d/L$ the walk ends, since no step is shorter than $\sigma$, and it cannot say
"out", for that would put $G(x,s)$ above $-L\sigma \ge -d$ (`walk_true`, `walk_ends`).
$\square$

The rate $L$ is that of the motion (`outside_lipschitz_time`). Over the rationals the walk is
a program whose answers are about the reals (`Exec.spans_cast`), and for the extrusion of a
convex polyhedron the test is a finite rational computation
(`Exec.inSlide_iff_mem_extrude`).

### The general trim

So far the patches, their cut set and the regions are given, and it is for the user of
Theorem 33 to show that they form an arrangement with thin cuts. This part removes that. The
patches may be any finite family of $C^1$ maps $\sigma_j$ on compact $D_j$, with one parameter
fewer than space has dimensions.

**Theorem 38** (a crossing at an angle takes no area; `measure_crossing_eq_zero`). Two patches
cross *at an angle* at $(u, w)$ (`AtAngle`) when some direction along the first leads off the
tangent plane of the second. Of the parameters $u$ of the first patch, those at which it
crosses the second at an angle have measure zero. With the two patches the same, so have the
parameters of the points it passes twice at an angle.

*Proof.* Let $n$ be the direction. The map $(s, d) \mapsto s\,D\sigma_1(u)n - D\sigma_2(w)d$ is
one to one, so near $(u, w)$ no two crossings $(a, b)$, $(a', b')$ have $a - a'$ a multiple of
$n$. So the translates by $n, n/2, n/3, \dots$ of the crossing parameters near $u$ are
disjoint, infinitely many, of equal measure, and in a bounded set; that measure is zero. The
pairs $(u, w)$ have a countable subcover. $\square$

**Theorem 39** (the least cut set; `arrangement_cutsOf`, `cutsOf_subset`, `isClosed_cutsOf`,
`measure_cutsOf_eq_zero`). Let `cutsOf` be the set of the points at the patches' borders, on
two patches, passed twice by a patch, or where a patch's derivative is not one to one. With it
the patches are an arrangement. It is closed, and it lies in the cut set of every other
arrangement of the same patches. It takes no area from any patch if the borders, the singular
points and the tangential contacts do not.

**Theorem 40** (merging patches that lie on one another; `iUnion_merged`,
`merged_inter_overlap_subset`, `measure_transition_eq_zero`, `measure_merged_border`,
`measure_tangentialOf_merged`). Two patches may cover one surface: the tracks of an edge that
two faces share, the charts of one envelope, coincident faces. Put the patches in order and
let $D'_j$ be the closure of the part of $D_j$ that no earlier patch covers (`merged`). The
patches over the $D'_j$ hold the same points. If each overlap
$\{u \in D_j : \sigma_j(u) \in \sigma_k(D_k)\}$ has a border of measure zero, then the
$D'_j$ have null borders, and two merged patches touch without crossing at an angle only in
sets of measure zero.

*Proof.* What $D'_j$ keeps of its overlap with an earlier patch is a limit of points off the
overlap, so it is on the overlap's border. Seen from the earlier patch the same points are
the image of that null set by the change of parameters, which is $C^1$ where the earlier patch
is regular, and the image of a null set by such a map is null. $\square$

**Theorem 41** (the general trim; `solid_isBRep`, `solid_isBRep_merged`,
`faceAt_mem_keptFaces_iff_step`). Let $S$ be closed and the closure of its interior, with
$\partial S \subseteq \bigcup_j \sigma_j(D_j)$. Merge the patches, cut them along the least cut
set, and let the regions be the connected components of what is left of each $D'_j$. Keep the
regions with one probe of two in $S$. Suppose that

1. the borders of the $D_j$ and the singular parameters have measure zero;
2. no patch touches itself, without crossing at an angle, over a set of positive measure;
3. the overlaps of two patches have borders of measure zero;
4. the regions are finite in number.

Then the kept faces are a boundary representation of $S$. Any one parameter of a region, any
direction off the tangent plane and any step whose paths meet no candidate give the same
answer for that region.

Nothing here knows where $S$ came from: the theorem serves any operation, given patches that
hold the boundary and a membership test. For two solids whose boundaries the patches hold,
coincident faces included, it gives the union, the regularized difference and the regularized
intersection as boundary representations at once (`boolean_isBRep`), over the same cuts and
regions; only the probes' answers differ, and off the boundaries each is the plain Boolean of
two membership tests (`mem_boolean_iff_of_off`).

**Theorem 42** (the envelope as patches; `exists_patch_of_zero`, `exists_envelope_patch`,
`exists_finite_envelope_patches`, `criticalSet_subset_det`). Let $\Phi(u,t)$ be the place of a
face's point $u$ at the instant $t$. The envelope is the image of the zeros of
$g = \det D\Phi$ (in any coordinates). Where $g$ is $C^1$ and its gradient is not zero on its
zeros, finitely many $C^1$ patches over closed balls hold the image of all of them, by the
implicit function theorem and compactness. Each is regular wherever the contact does not fold
(`Unbent`): no direction but zero lies both along $g = 0$ and in the kernel of $D\Phi$.

**Theorem 43** (the trim of a general sweep; `sweepSheets_subset`, `exists_envelope_charts`,
`sweep_isBRep_general`, `sweep_isBRep`). Let $B$ be a solid, closed and the closure of its interior, bounded by
finitely many faces $\tau_i$ over compact regions with null borders, the borders held by
finitely many edges. Let a motion carry it, one to one and onto with a continuous way back at
each instant, with every $\Phi_i$ of class $C^1$, and let each face's envelope have a regular
equation as in Theorem 42. Then there are finitely many $C^1$ patches over compact regions
that hold the boundary of the sweep: the faces at the two ends, the tracks of the edges, and
the charts of the envelopes. Under conditions 1 (for singular parameters), 2, 3 and 4 of
Theorem 41 on those patches, the faces kept by two probes each are a boundary representation
of the sweep. A probe is in the sweep when the solid holds it at some instant, which Theorem
37 decides.

Conditions 1 to 4 are conditions on the candidate surfaces, not on the answer. They say the
data are in general position apart from overlaps, which are allowed. A face that slides along
itself has $\det D\Phi = 0$ everywhere and no regular equation; for it Theorem 43 does not
apply as stated, and one uses Theorem 41 with the surface it slides in as a patch, as the
turned box of Section 8 does.

## 7. Booleans, extrusion, revolution

These are the simple cases, proved first as a check on the setting.

**Booleans** (`Boolean.lean`). For closed $A$, $B$, off the common boundary
$\partial A \cap \partial B$:

$$\partial(A \cup B) = (\partial A \setminus B) \cup (\partial B \setminus A)
\qquad \text{(`frontier_union_diff_common`)},$$

with the matching statements for intersection and difference. A connected piece of anything
that does not meet $\partial B$ lies in $\operatorname{int} B$ or outside $B$
(`piece_subset_interior_or_disjoint_closure`), which gives the Boolean trim by pieces: cut
$\partial A$ along $\partial B$, and keep the pieces with a point outside $B$ for union and
difference, inside $B$ for intersection (`union_kept_pieces`, `inter_kept_pieces`,
`diff_kept_pieces`, `diff_kept_pieces_of_second`). The results are solids
(`closure_interior_union`, `closure_interior_closure_diff`), and the regularized
intersection $\overline{\operatorname{int} A \cap \operatorname{int} B}$ is trimmed the same
way as the plain one (`frontier_regularized_inter`, `regularized_inter_kept_pieces`). A
Boolean union is the family over two parameters (`swept_cond`), so Theorem 1 applies to it
(`frontier_iUnion_sublevel_subset_shell`).

On the common boundary itself, where a face of $A$ lies on a face of $B$, two cases cover a
point in the middle of the overlap:

| near the point | union | intersection | difference $\overline{A \setminus B}$ |
|---|---|---|---|
| the solids agree (faces the same way) | $A$'s boundary | $A$'s boundary | nothing |
| the solids fill the neighbourhood between them and their interiors do not meet (faces opposite ways) | no boundary | nothing (regularized) | $A$'s boundary |

(`mem_frontier_union_iff_of_same`, `mem_frontier_inter_iff_of_same`,
`notMem_closure_diff_of_same`, `notMem_frontier_union_of_cover`,
`notMem_closure_regularized_inter_of_opposite`, `mem_frontier_closure_diff_iff_of_opposite`.)
So a coincident face is kept once, from $A$, in exactly three of the six cases.

The Booleans are also cases of Theorem 26, with the two boundaries together as the
candidates (`union_trim_sheets`, `diff_trim_sheets`, `inter_trim_sheets`,
`frontier_regularized_inter_subset`). In that form the table above needs no rule of its
own: where a face of $A$ lies on a face of $B$ the two are one sheet, and the parity of two
probes across it gives each row.

**Extrusion** (`Extrude.lean`). The extrusion of $B$ along $v$ is the sweep by
$\psi_t(x) = x - tv$, and equals the Minkowski sum $B + [0, v]$
(`extrude_eq_add_segment`). On its side faces the solid's normal is perpendicular to $v$
(`extrude_side`); the start and end caps satisfy the one-sided conditions (`extrude_start`,
`extrude_end`). For a flat region $D$ the prism $D \times [0,h]$ is the extrusion of
$D \times \{0\}$ (`prism_eq_extrude`), its boundary is exactly the two caps and the sides,

$$\partial(D \times [0,h]) = D \times \{0,h\} \ \cup\ \partial D \times [0,h]
\qquad \text{(`frontier_prism`)},$$

and its volume is the area of $D$ times $h$ (`volume_prism`). Every candidate face is
wholly on the boundary, so a prism needs no trim. The same holds between any two heights
$a \le b$, for an extrusion to both sides of the sketch plane (`frontier_slab`), and along
any direction $(a, h)$ with $h \ne 0$, off the base plane: that prism is the image of the
right prism under a shear, which is a homeomorphism, so its boundary is the image of the
caps and the sides (`shear`, `shear_image_eq_extrude`, `frontier_oblique_prism`). With
$h = 0$ the shear is not invertible and the statement fails, which is why a kernel refuses a
direction that lies in the sketch plane.

**Revolution** (`Revolve.lean`). In $\mathbb{C} \times \mathbb{R}$ with the axis
$\{0\} \times \mathbb{R}$, the revolution of $B$ through the angle $\alpha$ is the sweep by
the turn through $-t\alpha$. A point is in it exactly when turning it back by some angle in
$[0,\alpha]$ lands in $B$ (`mem_revolve_iff`). The full turn of a profile $D$ in the
half-plane $H = \{r \ge 0\}$ is $\{(w,z) : (|w|, z) \in D\}$ (`revolve_meridian_full`), and
its boundary is the turn of the profile's boundary within $H$:

$$\partial(\text{revolve } D) = \{(w,z) : (|w|,z) \in \overline{D} \cap \overline{H \setminus D}\}
\qquad \text{(`frontier_revolve_meridian_full`)}.$$

A stretch of the axis that the profile covers is on the edge of $H$ and not of $D$, so it is
no part of the boundary; a kernel that turned every edge of the profile would get this
wrong. On the side faces the solid's normal is perpendicular to the direction of turning
(`revolve_side`).

A partial turn is the full turn cut by a sector. For $0 < \alpha < 2\pi$ and a profile in the
half-plane, the turn through $\alpha$ is the full turn's points whose angle is in
$[0, \alpha]$ (`sector`, `revolve_meridian`), and its boundary is the profile at the angles $0$
and $\alpha$, the two caps, with the part of the full turn's boundary over the sector
(`frontier_revolve_meridian`). A full turn has no caps. Turned far enough, any of its boundary
points has a contact strictly inside the motion, and such a contact is on the border of a face
or on an envelope (`border_or_critical_of_mem_frontier`); the turned box of Section 8 uses
this.

## 8. Seven worked cases

`Example.lean` takes the smallest sweep that needs a trim. On the line, the interval of
half-width 1 about $c(t) = 3t - 2t^2$ goes out from $0$ to $9/8$ and back to $1$:

$$G(x,t) = (x - c(t))^2 - 1.$$

The interval's two ends each give candidate points at the start, at the end, and at the
turn $t = 3/4$: six in all. The contact condition leaves three (`contactAt_cases`):

| point | instant | why it is a contact |
|---|---|---|
| $-1$ | $0$ | left end at the start; the interval is leaving it |
| $0$ | $1$ | left end at the end; the interval arrived with it |
| $17/8$ | $3/4$ | right end at the turn; $G_{tt} = 8 > 0$ |

The right end at the start and at the end fail the one-sided conditions, and the left end at
the turn, $1/8$, fails the second-order one, with $G_{tt} = -8$: the interval holds the point
just before and just after. The crossing, fold, rim and flat sets are
empty (`crossingSet_eq_empty` and three more), so nothing needs cutting.

The trim by witnesses (`frontier_by_witnesses`) takes witnesses $-2$, $-1/2$, $3$ in collars
$(-\infty,-1)$, $(-1,0)$, $(17/8,\infty)$. The solid is strictly away from $-2$ and from $3$
at every instant, and holds $-1/2$ at the start. So $-1$ and $17/8$ are kept and $0$ is
dropped. The trim of a smooth sweep (`frontier_by_smooth_trim`) tests one point of each
piece and gives the same. A direct computation (`sweptI_eq`, `frontier_direct`) gives the
sweep as $[-1, 17/8]$ with boundary $\{-1, 17/8\}$. Lean checks all three agree.

The case is one-dimensional so that every hypothesis can be discharged by arithmetic, but
it exercises each one: a start cap, an end cap, an envelope point, a candidate removed by the
second-order condition, a candidate dropped by its witness.

`Corner.lean` is a case in the plane with a crease. The family has two members, the
half-planes $\{x \le 0\}$ and $\{y \le 0\}$, so this is a Boolean union treated by the
same theorem as a sweep. The candidate sheets are the two axes; the crease is the origin,
the one point both members touch; cutting there leaves four half-lines. Theorem 5
(`trim_regular`) is applied as it stands: each half-line is connected, meets no crease, is
unfolded and outward, and the two with a point strictly inside neither half-plane are kept
(`Corner.frontier_by_trim`):

$$\partial S \setminus \{0\} = \{x = 0,\ y > 0\} \cup \{y = 0,\ x > 0\}.$$

The same case by Theorem 32 (`Corner.frontier_by_sheets`): the candidates are the two axes
whole, with no knowledge of which half of each matters, each the zero set of a coordinate.
The one cut is the origin, where they cross. Each half-line is decided by two probes, a
small step to either side of one of its points, and the proof asks of the union only whether
it holds a probe. The two with one probe in are kept; the other two have both in and are
dropped. Lean checks the two routes give the same set.

`Push.lean` is a sweep of a solid with corners: the unit square pushed half its own width
along the first axis. Its candidates are not assumed. Theorem 21 is applied to the square's
four edges (`Push.candidates`). An upright edge gives its place at the start, its place at
the end and the tracks of its two end points; it has no envelope, because it moves across
itself and the map from (point of the edge, instant) to the plane has an invertible
derivative everywhere. A level edge slides along itself and is its own envelope. That makes
six lines: uprights at $x = 0, \tfrac12, 1, \tfrac32$ and level lines at $y = 0, 1$. They
meet at eight points, the cuts, which leave ten open segments, each a single sheet by the
chart of Theorem 27. Each piece is then settled by two probes (`Push.upright_decided`,
`Push.level_decided`, `Push.kept_iff`): for the upright at $x = c$ the points
$(c \pm \tfrac14, \tfrac12)$, for a level piece the points half a step above and below
its middle. The only thing asked of the sweep is whether it holds a probe
(`Push.mem_S_iff`). The sweep holds one probe of each outer piece and both probes of the
uprights at $x = \tfrac12$ and $x = 1$, so Theorem 26 gives the boundary off the cuts as
every piece but those two (`Push.frontier_by_sheets`): the square's left edge where it
stopped and its right edge where it started. The sweep's boundary is not used anywhere in
that derivation. A direct computation of it (`Push.frontier_S`) gives the outline of the
rectangle $[0, \tfrac32] \times [0, 1]$, and Lean checks the two agree
(`Push.frontier_by_sheets_eq_direct`). This is also a case of sliding contact, the one
Theorem 15 cannot treat: the level edges touch at every instant, so every point of them is a
crossing. Theorem 26 sees the candidates as a set of points, in which an edge that slides
along itself is one line and needs no cut.

`Capsule.lean` is a sweep in space with curved faces: the unit ball pushed one unit along a
line, in $P \times \mathbb{R}$ with $P$ of two dimensions or more. The contact conditions
(Theorem 11) give the candidates: the ball's sphere at the start, its sphere at the end, and
the tube $|p| = 1$, $0 \le z \le 1$ its equator draws (`Capsule.frontier_subset_M`). Three
circles cut them, where the tube leaves each sphere and where the spheres cross, into seven
pieces (`Capsule.cover`), each connected (`Capsule.isPreconnected_Q`) and each on the zero
set of its sphere's or tube's equation, whose gradient is not zero there. Theorem 32 decides
each by two probes along the radius. The two outer caps and the tube are kept; the four
pieces inside the sweep are dropped (`Capsule.frontier_trimmed`). The cut circles are then
sorted one by one: the two ends of the tube are limits of it and so on the boundary, and the
circle where the spheres cross is strictly inside the ball midway (`Capsule.frontier_eq`):

$$\partial S = \{|p|^2 + z^2 = 1,\ z \le 0\} \cup \{|p|^2 + (z-1)^2 = 1,\ z \ge 1\} \cup
\{|p| = 1,\ 0 \le z \le 1\}.$$

`Orbit.lean` is a sweep with a turn: the unit disc with its centre carried half way round
the circle of radius $\tfrac35$ about the origin, a point the disc never leaves. The envelope
has two arcs, where the disc's far side and near side pass, of radii $\tfrac85$ and
$\tfrac25$. On the near one $G_{tt} < 0$, so the second-order contact condition leaves it
out, and the candidates are the disc's circle at the start, its circle at the end, and the
outer arc (`Orbit.frontier_subset_M`). They meet at $(\pm\tfrac85, 0)$, where the arc leaves
each circle touching it, and at $(0, \pm\tfrac45)$, where the circles cross. Those four points
cut them into seven arcs, of which two probes each keep three: the lower arc of each circle,
and the outer arc (`Orbit.frontier_trimmed`). Four points hide no boundary in the plane
(Theorem 35), so the boundary is the closure of the three (`Orbit.frontier_eq`).

The same arcs, drawn as seven patches over closed stretches of one parameter, satisfy every
condition of an arrangement (`Orbit.arrangement`). The candidates come from the contact
conditions, the cuts are four points, each arc is kept or dropped by its two probes, and
Theorem 34 then gives the boundary representation of the sweep (`Orbit.isBRep`), with no use
of the boundary computed above: exactly three faces,

| surface | region |
|---|---|
| $v \mapsto (v, -\sqrt{1 - (v - 3/5)^2})$ | $(0, 8/5)$ |
| $v \mapsto (v, -\sqrt{1 - (v + 3/5)^2})$ | $(-8/5, 0)$ |
| $v \mapsto (v, \sqrt{(8/5)^2 - v^2})$ | $(-8/5, 8/5)$ |

`Turn.lean` is a sweep in space of a solid with edges that turns: the box
$[1,2] \times [-1,1] \times [0,1]$ taken a full circle about the $z$ axis, which passes beside it.
The candidates come from the box's six faces by Theorem 21 (`Turn.frontier_subset_M`). The
near face $x = 1$ is flat, and its envelope is the cylinder of radius $1$; that of the far face
$x = 2$ is the cylinder of radius $2$. The upright edges draw the cylinders of radii $\sqrt2$
and $\sqrt5$. The top and bottom slide along themselves, and cover the flat ring between radii
$1$ and $\sqrt5$ at each height. There are no caps, since the motion closes. That is ten
patches: four cylinders, and three rings at each height, where the cylinders cut them
(`Turn.arrangement`). Each is decided by two probes a tenth of a unit to either side, with a
proof that their paths meet no candidate (`Turn.clear`, `Turn.kept_iff`). Eight faces are kept
and are the boundary representation of the sweep (`Turn.isBRep`). The cylinders of radii
$\sqrt2$ and $2$, the track of the near edges and the envelope of the far face, have both
probes inside and are dropped: here an envelope is true and still no part of the boundary.
The case also satisfies every condition of Theorem 41, with the least cut set and the
connected components in place of the cuts and regions above (`Turn.isBRep_general`).

`Swallow.lean` is an envelope that folds twice and crosses itself. The solid is a half-plane,
moved rigidly (`Swallow.rigid`) so that at the time $t \in [-2, 2]$ its edge is the line
$y = 2t^2 - t^4 - xt$. The lines touch the curve $(4t - 4t^3,\ 3t^4 - 2t^2)$, which has cusps at
$t = \pm 1/\sqrt3$ and passes $(0, 1)$ at $t = -1$ and at $t = 1$. The second-order contact
condition leaves out the stretch between the cusps. The cuts are five points, each found from
its equations: the crossing (`Swallow.crossing_subset`), the two folds
(`Swallow.folds_subset`), and the two rims where the edge at the start and at the end leaves the
curve (`Swallow.rims_subset`). They leave six pieces, and Theorem 15 decides each by one point
(`Swallow.kept_iff`). The two flaps between the crossing and the cusps satisfy every contact
condition and are dropped, because the solid holds each of their points at another time. The
boundary is the closure of the other four (`Swallow.frontier_trimmed`, `Swallow.frontier_eq`):
the edge at the start, the two arms of the curve as far as the crossing, and the edge at the
end. This is the swallow's tail, the standard way in which a sweep's envelope meets itself.

## 9. What is proved, and what is not

**Proved in Lean.** Every theorem numbered above, under the names given. The library is
`lean/BRep/`, about 15,400 lines, with no `sorry` and no axiom beyond Lean's three standard
ones. Each file has a challenge under `lean/ComparatorChallenges/` that restates its
definitions and every one of its public theorems from Mathlib alone with the proofs left
out, and `lake comparator` confirms that the library proves those exact statements; see
`lean/BRep/README.md`.

**Not proved, and needed by an implementation.**

1. *Drawing the cuts and the regions.* The cut set is given by definition (Theorem 39), shown
   to be closed and, under the conditions of Theorem 41, of no area, and a search is proved to
   close in on the crossings as finely as wished (Theorem 29). What is not given is an
   algorithm that returns the crossing curves themselves in order, or that splits a patch's
   region along them and lists the components. That is the surface-surface intersection problem
   with one more unknown. A crossing that is missed on the boundary leaves a piece that is part
   kept and part dropped, and the test then gives the wrong answer for one of the parts.
2. *Finiteness.* That the regions are finite in number is a hypothesis of Theorems 41 and 43.
   It holds for semi-algebraic or analytic data, and this is not formalized; the worked cases
   show it for theirs by listing the regions.
3. *The generic conditions.* That singular parameters, self-contacts and the borders of
   overlaps have measure zero is a hypothesis as well. It is proved where patches cross at an
   angle (Theorem 38) and in the worked cases. It is not proved that a general motion satisfies
   it.
4. *Faces that slide along themselves.* Theorem 43 asks for a regular equation of each
   envelope, which a sliding face does not have. Theorems 26, 32, 33 and 41 treat such a face,
   given the surface it slides in as a patch (`Push.lean`, `Turn.lean`); finding that patch is
   not automated.
5. *Arithmetic.* The theorems are about real numbers. The certificates of Section 5 show
   what a bound on the error has to be for a test to stay valid; they do not model floating
   point.

## 10. Method and earlier work

The layout follows the method of the `openai/math` collection [11]: a manuscript, a Lean
library that proves it, and for each result a statement-only challenge checked against the
library by Lean's `comparator`, so that a reader who trusts Lean's kernel needs to read only
the statements.

The mathematics of the envelope of a moving solid is classical; [1] surveys it, and [2] is an
early use in solid modelling. The boundary of the sweep as a B-rep, its faces, edges and
orientation and the self-crossing of its envelope, is worked out for smooth solids in [3] and
[4], and for solids with sharp edges in [5]; [4] in particular treats the trimming of the
envelope by a function on the contact set. The description by the least of $G$ over time, with
the contact curve followed through space and time together, is that of [6]. Regularized Booleans
and their boundary evaluation by classifying pieces are from [7]. Formal proofs near this work
are of a triangle-mesh intersection over the rationals in Lean [8], and of the genus theorem
and the discrete Jordan curve theorem for hypermaps, the topological half of a B-rep, in
Coq [9, 10].

The difference from [3] to [5] is in the hypotheses and in what is checked. Those works
analyse the envelope of a solid by its own differential geometry. Here the trim is a statement
about any candidates that hold the boundary, whichever surfaces they are, with each hypothesis
a condition on the candidates; it covers solids with edges and faces that overlap; and the
proofs are checked by machine. In the searches we made, which were not exhaustive, we found no
formal proof of the trim of a swept solid, or of a B-rep with curved faces.

## References

1. K. Abdel-Malek, J. Yang, D. Blackmore, K. Joy. Swept volumes: foundation, perspectives, and
   applications. *International Journal of Shape Modeling* 12(1), 87–127, 2006.
   <https://doi.org/10.1142/S0218654306000858>
2. R. R. Martin, P. C. Stephenson. Sweeping of three-dimensional objects. *Computer-Aided
   Design* 22(4), 223–234, 1990. <https://doi.org/10.1016/0010-4485(90)90051-D>
3. B. Adsul, J. Machchhar, M. Sohoni. A computational framework for boundary representation of
   solid sweeps. <https://arxiv.org/abs/1404.0119>
4. B. Adsul, J. Machchhar, M. Sohoni. Local and global analysis of parametric solid sweeps.
   <https://arxiv.org/abs/1305.7351>
5. B. Adsul, J. Machchhar, M. Sohoni. Incorporating sharp features in the general solid sweep
   framework. <https://arxiv.org/abs/1405.7457>
6. S. Sellán, N. Aigerman, A. Jacobson. Swept volumes via spacetime numerical continuation.
   *ACM Transactions on Graphics* 40(4), article 55, 2021.
   <https://doi.org/10.1145/3450626.3459780>
7. A. A. G. Requicha, H. B. Voelcker. Boolean operations in solid modeling: boundary
   evaluation and merging algorithms. *Proceedings of the IEEE* 73(1), 30–44, 1985.
   <https://doi.org/10.1109/PROC.1985.13108>
8. Verified 3D mesh intersection, a Lean 4 library.
   <https://github.com/schildep/verified-3d-mesh-intersection>
9. J.-F. Dufourd. Discrete Jordan curve theorem: a proof formalized in Coq with hypermaps.
   STACS 2008. <https://arxiv.org/abs/0802.2853>
10. Genus theorem and Euler formula for polyhedra with hypermaps, a Coq library.
    <https://rocq-prover.org/p/coq-euler-formula/8.6.0>
11. <https://github.com/openai/math>
