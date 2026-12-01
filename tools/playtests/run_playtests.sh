#!/usr/bin/env bash
# Run 35 A play-tests: generates the scripts and runs them in parallel with the headless driver.
#   tools/playtests/run_playtests.sh GAME_EXE GAME_DIR OUT_DIR [WEEKS] [JOBS]
# JOBS (default 2): how many games run at once (each is one busy core; a week takes ~4 min).
# Each run works in OUT_DIR/<name>/ (its own `Saved Games`), log <name>.log; a summary of panics, reload checks,
# week ends and refused orders at the end. The game folder is only read.
set -u
exe=$(realpath "$1"); gd=$(realpath "$2"); out=$3; weeks=${4:-10}; jobs=${5:-2}
here=$(dirname "$(realpath "$0")")
mkdir -p "$out"; out=$(realpath "$out")
run() { # name weeks args...
  local name=$1 wk=$2; shift 2
  while [ "$(jobs -rp | wc -l)" -ge "$jobs" ]; do wait -n; done
  mkdir -p "$out/$name"
  python "$here/gen_playtest.py" "$name" "$wk" > "$out/$name/$name.txt"
  ( cd "$out/$name" && "$exe" --game-dir "$gd" --mute "$@" --png start.png --script "$name.txt" > "$name.log" 2>&1; echo "exit $?" >> "$name.log" ) &
}
# (weeks: WEEKS for the saves and seed 1, fewer for the other seeds; the tutorial ends after its week 1)
run tut1 2 --res 800 --menu-click "300,255;80,42;74,450"
run w25 "$weeks" --save "Week 25.011"
run sadasd "$weeks" --save sadasd.01
run new1 "$weeks" --res 800 --menu new --seed 1
run sds $((weeks * 3 / 4)) --save sds.02
run scene1 $((weeks * 3 / 4)) --res 800 --menu scenario Scene1.dat
run new2 $((weeks / 2)) --res 800 --menu new --seed 2
run new3 $((weeks / 2)) --res 800 --menu new --seed 3
wait
for d in "$out"/*/; do
  n=$(basename "$d"); l="$d/$n.log"
  printf '%-8s %s | weeks ended %s | reload ok %s fail %s | given %s | panics %s | %s\n' "$n" "$(tail -1 "$l")" \
    "$(grep -c 'week ended' "$l")" "$(grep -c 'reload ok' "$l")" "$(grep -c 'RELOAD FAIL' "$l")" \
    "$(grep -c '"Order given' "$l")" "$(grep -ci 'panicked' "$l")" "$(grep -o 'game over [^|]*' "$l" | tail -1)"
done
