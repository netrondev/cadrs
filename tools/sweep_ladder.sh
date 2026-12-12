#!/bin/bash
# The exact sweep's ladder: each part of the bench's boat tumbled by a share of the motion, one
# line a run.
#
#   tools/sweep_ladder.sh [-s] [-w <points>] [-B <mm>] [-u <until>,…] [-t <seconds>] [-b <test binary>] [<part> …]
#
# -s: the simple shapes (SHAPES, built by the test itself) in place of the boat's parts.
# -w: check each solid at this many points of its box, and as many of the body's, against
#     where the body itself goes (default 2000 with -s, else none).
# -B: hold each run's kept faces against the sweep by a band of grid cells this wide
#     (CADRS_SWEEP_BAND): the share of the boundary no kept face lies on, and how many of the
#     kept faces' points lie off it.
# -u: shares of the motion (default 0.002778,0.013889,1.0: 1°, 5°, all of it).
# -t: a run's time limit (default 120).
# -b: a kernel test binary to run, in place of building one.
# Parts default to all of PARTS; `whole` is the boat. Bodies and logs go to target/sweep_ladder/.
# A part's body is written by the bench's runner (BREP_BENCH, default ~/work/brep-bench).
set -u
cd "$(dirname "$0")/.."

PARTS="keel_glyph wall_glyph stern_glyph bridge0 bridge1 bridge_bore well_half stern_limit hull_sharp hull open_sharp open bow_support band rail_raw roof"
SHAPES="box cylinder ell torus washer cup rounded side_sharp side"
untils="0.002778,0.013889,1.0"
limit=120
binary=""
shapes=""
points=""
band=""
while getopts "su:t:b:w:B:" opt; do
  case $opt in
    s) shapes=1 ;;
    w) points=$OPTARG ;;
    B) band=$OPTARG ;;
    u) untils=$OPTARG ;;
    t) limit=$OPTARG ;;
    b) binary=$OPTARG ;;
    *) exit 2 ;;
  esac
done
shift $((OPTIND - 1))
if [ -n "$shapes" ]; then
  parts=${*:-$SHAPES}
  points=${points:-2000}
else
  parts=${*:-$PARTS}
  points=${points:-0}
fi

out=target/sweep_ladder
mkdir -p $out/logs
[ -n "$band" ] && export CADRS_SWEEP_BAND=$band
runner=${BREP_BENCH:-$HOME/work/brep-bench}/kernels/cadrs/target/release/brep-bench-cadrs

if [ -z "$binary" ]; then
  binary=$(timeout 1800 cargo test --profile kernel -p cadrs_kernel --test kernel --no-run --message-format=json 2>$out/logs/build.log \
    | jq -r 'select(.reason == "compiler-artifact" and .target.name == "kernel" and .executable != null) | .executable' | tail -1)
  [ -f "$binary" ] || { echo "the kernel's tests did not build (cargo test --profile kernel -p cadrs_kernel --test kernel --no-run)" >&2; exit 1; }
fi
[ -f "$binary" ] && [ -x "$binary" ] || { echo "no test binary at '$binary'" >&2; exit 1; }

for part in $parts; do
  body=$out/$part.body
  if [ -z "$shapes" ] && [ ! -s $body ]; then
    stage=$part
    [ $part = whole ] && stage=""
    BENCHY_STAGE=$stage BREP_BODY=$body timeout 300 $runner integration/benchy $out/logs/$part.stl >$out/logs/$part.body.log 2>&1
    [ -s $body ] || { echo "$part: the bench's runner wrote no body ($out/logs/$part.body.log)"; continue; }
  fi
  for until in ${untils//,/ }; do
    log=$out/logs/$part-$until.log
    start=$(date +%s.%N)
    if [ -n "$shapes" ]; then
      CADRS_UNTIL=$until CADRS_SHAPE=$part CADRS_WITNESSES=$points CADRS_SWEEP_ENVELOPE=first CADRS_SWEEP_DEBUG=1 \
        timeout $limit $binary sweep_shapes::shape --ignored --nocapture >$log 2>&1
    else
      CADRS_UNTIL=$until CADRS_BODY=$body CADRS_WITNESSES=$points CADRS_SWEEP_ENVELOPE=first CADRS_SWEEP_DEBUG=1 \
        timeout $limit $binary sweep_ladder::part --ignored --nocapture >$log 2>&1
    fi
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
    checked=$(grep -o 'witnesses: .*' $log | head -1 \
      | sed 's/witnesses: \([0-9]*\) points, [0-9]* within the solid; \([0-9]*\) the body passes through lie outside it, \([0-9]*\) within it the body never reaches/\1 points: \2 outside, \3 unreached/')
    banded=$(grep -o 'of its cells have no kept face, about [0-9.]* mm² of [0-9.]*, in [0-9]* holes' $log | head -1 \
      | sed 's/of its cells have no kept face, about \([0-9.]*\) mm² of \([0-9.]*\), in \([0-9]*\) holes/\1 of \2 mm² bare in \3 holes/')
    strays=$(grep -o "of the kept faces' [0-9]* points [0-9]* lie off it" $log | head -1 | sed "s/of the kept faces' \([0-9]*\) points \([0-9]*\) lie off it/\2 of \1 points off/")
    [ -n "$band" ] && checked="${checked:-unchecked} | band ${band} mm: ${banded:-none}, ${strays:--}"
    printf "%-12s %-8s %5s -> %5s | %6.1f s (sheets %s, cover %s, passings %s, trim by %s) | %5s sheets, %3s refused | %s | %s | %s | %s | %s\n" \
      "$part" "$until" "${faces:-?}" "${cut:-?}" "$took" "${sheets_s:--}" "${cover_s:--}" "${pass_s:--}" "${all_s:--}" \
      "${sheets:-?}" "$refused" "${kept:-no trim}" "${why:--}" "${volume:-no volume}" "${end:-?}" "${checked:-unchecked}"
  done
done
