#!/usr/bin/env bash
# Build the library, scan it for unfinished proofs, check that the challenges and the
# documents are in step with it, and have Lean judge every challenge.
# Usage: tools/check.sh   (from anywhere; needs elan's lake on PATH or in ~/.elan/bin)
set -u
cd "$(dirname "$0")/.." || exit 2
export PATH="$HOME/.elan/bin:$PATH"
logs=".lake/check-logs"
mkdir -p "$logs"
fail=0

echo "== build"
if lake build BRep > "$logs/build.log" 2>&1; then
  tail -1 "$logs/build.log"
else
  cat "$logs/build.log"; fail=1
fi
# The one warning let through is Lake's note that these files do not use the module system.
if grep -E "^(warning|error): BRep" "$logs/build.log" | grep -v "designed for use with the module system"; then fail=1; fi

echo "== unfinished proofs and added axioms in the library"
# The comparator is what rules these out for the theorems it judges; this scan covers the rest.
if grep -rnE "\b(sorry|admit|native_decide|sorryAx|ofReduceBool|unsafe|implemented_by|extern)\b|\baxiom\s" \
    --include='*.lean' BRep BRep.lean; then fail=1; else echo "none"; fi

echo "== challenges, notes and catalogue in step with the library"
python3 tools/make_challenges.py --check || fail=1

echo "== names cited in the documents"
python3 tools/check_citations.py || fail=1

echo "== comparator"
for cfg in ComparatorChallenges/*.json; do
  name="$(basename "$cfg" .json)"
  if lake comparator --config "$cfg" > "$logs/$name.log" 2>&1; then
    n="$(python3 -c 'import json,sys; print(len(json.load(open(sys.argv[1]))["theorem_names"]))' "$cfg")"
    echo "ok    $name ($n theorems)"
  else
    echo "FAIL  $name (exit $?)"; tail -20 "$logs/$name.log"; fail=1
  fi
done
echo "logs: lean/$logs"
exit $fail
