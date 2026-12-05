we will run this current branch against the dutchman stress corpus.

the corpus is https://github.com/dutchman-cad/stress-corpus (10,000 modelling tasks, each a
solidcraft-cli command script with the bodies and volume it must build, and the outcomes
SolidCraft got in results/).

clone it to ~/work/stress-corpus, or pull main if it is there.

write the scripts of the batches we run: `python3 scripts.py --batch N` writes
scripts/batch-NN.jsonl (`python3 scripts.py` writes scripts.jsonl, every item). read what
scripts.py and gen.py do before running them. batch 01 is committed, so start there if they
can't be run.

if the scripts use a command or an option our replayer does not translate yet
(crates/cadrs_solidcraft/src/recipe/script.rs, `SCRIPT_COMMANDS`), add it. an item it can't
translate comes out `skipped` with "not translated yet".

run them from this branch, in release:

cargo run -r -p cadrs_solidcraft -- stress ~/work/stress-corpus/scripts/batch-NN.jsonl \
  --baseline ~/work/stress-corpus/results/batch-NN.jsonl \
  --results target/dutchman/batch-NN.jsonl

(`--jobs`, `--timeout` and `--only S0001,S0002` as needed; several scripts files and several
--baseline files can be given at once.)

run all 100 batches unless i name some.

show me the totals beside SolidCraft's, the items that are good in SolidCraft and not in cadrs,
and each wrong-result, wrong-refusal, crash and hang grouped by what went wrong.

for each group say whether it is our kernel, our replayer or the corpus's expectation. fix the
replayer's. for the kernel's, fix the ones that are quick and list the rest for the work list.

record the totals in crates/cadrs_solidcraft/README.md ("Stress corpus").
