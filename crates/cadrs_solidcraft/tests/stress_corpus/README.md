# Stress corpus, batch 01

Items S0001 to S0100 of the Dutchman stress corpus, <https://github.com/dutchman-cad/stress-corpus>
(Apache-2.0), at commit `b3fc8a3012bb07e998c68d9494838046e8ea76e7`:

- `batch-01.jsonl` is its `scripts/batch-01.jsonl`, unchanged: each item's `solidcraft-cli`
  command script and what it must build.
- `batch-01.solidcraft.jsonl` is the last outcome its `results/batch-01.jsonl` records for
  SolidCraft per item (the id, outcome and version of those lines), for `stress --baseline`.

The other 99 batches are written by the corpus's `scripts.py`; `.claude/commands/brep_dutchman.md`
runs them.
