#!/bin/bash
# The exact sweep's ladder: each part of the bench's boat tumbled by a share of the motion, one
# line a run (docs/work/kernel.md, "The bench's tumbling benchy is a faceted stand-in").
#
#   tools/sweep_ladder.sh [-u <until>,…] [-t <seconds>] [-b <test binary>] [<part> …]
#
# -u: shares of the motion (default 0.002778,0.013889,1.0: 1°, 5°, all of it).
# -t: a run's time limit (default 120).
# -b: a kernel test binary to run, in place of building one.
# Parts default to all of PARTS; `whole` is the boat. Bodies and logs go to target/sweep_ladder/.
# A part's body is written by the bench's runner (BREP_BENCH, default ~/work/brep-bench).
set -u
cd "$(dirname "$0")/.."

PARTS="keel_glyph wall_glyph stern_glyph bridge0 bridge1 bridge_bore well_half stern_limit hull_sharp hull open_sharp open bow_support band rail_raw roof"
untils="0.002778,0.013889,1.0"
limit=120
binary=""
while getopts "u:t:b:" opt; do
  case $opt in
    u) untils=$OPTARG ;;
    t) limit=$OPTARG ;;
    b) binary=$OPTARG ;;
    *) exit 2 ;;
  esac
done
shift $((OPTIND - 1))
parts=${*:-$PARTS}

out=target/sweep_ladder
mkdir -p $out/logs
runner=${BREP_BENCH:-$HOME/work/brep-bench}/kernels/cadrs/target/release/brep-bench-cadrs

if [ -z "$binary" ]; then
  binary=$(timeout 1800 cargo test --profile kernel -p cadrs_kernel --test kernel --no-run --message-format=json 2>$out/logs/build.log \
    | jq -r 'select(.reason == "compiler-artifact" and .target.name == "kernel" and .executable != null) | .executable' | tail -1)
  [ -f "$binary" ] || { echo "the kernel's tests did not build (cargo test --profile kernel -p cadrs_kernel --test kernel --no-run)" >&2; exit 1; }
fi
[ -f "$binary" ] && [ -x "$binary" ] || { echo "no test binary at '$binary'" >&2; exit 1; }

for part in $parts; do
  body=$out/$part.body
  if [ ! -s $body ]; then
    stage=$part
    [ $part = whole ] && stage=""
    BENCHY_STAGE=$stage BREP_BODY=$body timeout 300 $runner integration/benchy $out/logs/$part.stl >$out/logs/$part.body.log 2>&1
    [ -s $body ] || { echo "$part: the bench's runner wrote no body ($out/logs/$part.body.log)"; continue; }
  fi
  for until in ${untils//,/ }; do
    log=$out/logs/$part-$until.log
    start=$(date +%s.%N)
    CADRS_UNTIL=$until CADRS_BODY=$body CADRS_SWEEP_ENVELOPE=first CADRS_SWEEP_DEBUG=1 \
      timeout $limit $binary sweep_ladder::part --ignored --nocapture >$log 2>&1
    code=$?
    took=$(echo "$(date +%s.%N) - $start" | bc)
    faces=$(grep -o 'part: [0-9]* faces' $log | grep -o '[0-9]* faces' | grep -o '[0-9]*' | head -1)
    cut=$(grep -o 'cut into [0-9]* and' $log | grep -o '[0-9]*' | head -1)
    sheets=$(grep -o '[0-9]* sheets to fit' $log | grep -o '^[0-9]*' | head -1)
    refused=$(grep 'cells, .* shared curves; refused' $log | grep -o '"[^"]*"' | wc -l)
    kept=$(grep -o '[0-9]* kept on [0-9]* edges, [0-9]* of them without two faces' $log | tail -1 | sed 's/ of them without two faces/ open/')
    why=$(grep -o 'edges with one kept piece, by why[^.]*' $log | tail -1 | sed 's/edges with one kept piece, by why:* *//')
    stage_time() { grep -o "$1[^0-9]* [0-9.]* s" $log | tail -1 | grep -o '[0-9.]* s$' | grep -o '^[0-9.]*'; }
    sheets_s=$(stage_time 'contact set: the sheets fitted in')
    cover_s=$(stage_time 'crossings: the cover at .* by')
    pass_s=$(stage_time "crossings: the faces' passings found by")
    all_s=$(stage_time 'of them without two faces, by')
    volume=$(grep -o 'part: swept in [^,]*, [0-9]* faces, volume [0-9.-]*' $log | grep -o 'volume [0-9.-]*' | head -1)
    end=$(grep -o 'part: swept in\|part: refused in [0-9.a-zµ]*: [A-Za-z]*("[^"]\{0,90\}\|panicked at [^,]*' $log | head -1 \
      | sed 's/part: swept in/ok/; s/part: refused in [0-9.a-zµ]*: [A-Za-z]*("sweep by makers: /refused: /')
    [ $code = 124 ] && end="over ${limit} s"
    printf "%-12s %-8s %5s -> %5s | %6.1f s (sheets %s, cover %s, passings %s, trim by %s) | %5s sheets, %3s refused | %s | %s | %s | %s\n" \
      "$part" "$until" "${faces:-?}" "${cut:-?}" "$took" "${sheets_s:--}" "${cover_s:--}" "${pass_s:--}" "${all_s:--}" \
      "${sheets:-?}" "$refused" "${kept:-no trim}" "${why:--}" "${volume:-no volume}" "${end:-?}"
  done
done
