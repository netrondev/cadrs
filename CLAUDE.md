# CLAUDE.md — cadrs

The rules an agent working on this repository is most likely to break.

## No magic numbers in the kernel

Avoid magic numbers in `crates/cadrs_kernel` at all costs. A number in kernel code is either part
of a formula (the ½ of a midpoint, the 2 of a degree-two conic, the 1 − w² of a conic's
construction) or it is a constant.

- Every constant lives in one file, `crates/cadrs_kernel/src/native/tol.rs`, named for what it
  means and documented with why it has its value. Code reads it from there (`tol::point()`,
  `tol::REL`, a named multiple of one). Never write a bare tolerance, margin, factor, count,
  iteration bound or padding in place.
- A size comes from the geometry: a body's box, a curve's length, the tolerance. A sheet that must
  reach past a body is sized from the body's box (`ops::plane_sheet_across`), not by a large
  number.
- `tests/tolerance_literals.rs` holds the count of `1e-N` literals per source file and only lets it
  go down. Don't raise a count: name the constant in `tol.rs`.
- About 200 constants still live in other files. When you touch one of those files, move the
  constants you touch into `tol.rs`.

## Never overfit

Avoid overfitting to pass tests at all costs. Find the general, best answer.

- A fix follows from the geometry and holds for every input of its kind. Never key it on one case,
  one model, one family of the conformance suite or one bench file.
- Never tune a threshold until a test passes. If a fix needs a number, the number comes from the
  geometry or the tolerance model, and its derivation goes in the comment.
- Trace a failing case to its cause, and fix the cause where it is, not where it shows.
- Every fix gets a regression test that fails without it. Where possible the test checks a closed
  form or an identity (|a ∪ b| + |a ∩ b| = |a| + |b|), never a number the kernel printed.
- Run the whole kernel suite (`--no-fail-fast`) and the affected conformance families before
  committing. A fix that breaks other cases isn't general yet.
