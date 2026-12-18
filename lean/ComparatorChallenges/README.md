# Comparator challenges

Each `Name.lean` here imports Mathlib only. It restates the definitions a family of results
needs and then the results themselves, with every proof replaced by `sorry`. Each
`Name.json` names the challenge, the library module that claims to prove it, the theorems
to compare, and the axioms a proof may use.

`lake comparator` (part of Lean since v4.35) builds both sides in a sandbox and accepts only
if, for every named theorem, the library's statement is the challenge's statement, the proof
uses none but the permitted axioms, and Lean's kernel accepts it. So a reader who trusts
Lean's kernel can read the challenge files alone: they say what is proved, and nothing in
the library's proofs needs to be taken on trust.

`Main` holds the general main results of the whole library and nothing else; it is the one to read
first. Every other challenge covers one file of the library, with all its public theorems.

From `lean/`:

```sh
lake comparator --config ComparatorChallenges/Trim.json
```

or all of them, with a build and a scan for unfinished proofs:

```sh
tools/check.sh
```

The sandbox needs `bubblewrap` (`bwrap`) with unprivileged user namespaces.

The challenge files are written by `tools/make_challenges.py`, which copies each statement
from the library's source. That keeps the two in step when the library changes; it is the
comparator, not the script, that establishes they agree.

Permitted axioms, the same in every configuration: `propext`, `Quot.sound`,
`Classical.choice`.
