#!/bin/bash
# Whole Game_tick runs from the load of "Week 25.011" in several emulator runs (run 32 A): runs of <chunk> ticks on
# Ghidra copy <proj>, each continuing from the state the previous one saved (EmuMarker savestate / loadstate).
#   tools/tickchain.sh <proj> <first> <last> <chunk> <state dir, Windows path without spaces> [fake]
# "fake": the old set-up of golden.txt / golden_hash.txt (fake people table, "nocinit nosprites grids"); without it
# the real sprite tables and static constructors (golden_real.txt).
# Tick <first> needs s<first-1>.st in the state dir (none for first = 1). Per chunk (run 34 O): the full golden
# g<a>.txt.gz (tools/tickdrawcase.py golden; `zcat` of the g*.txt.gz in tick order is the old full.txt), its compact
# lines appended to compact.txt (the format of crates/sim/tests/run30_tick_draws/golden_real*.txt: append the new
# ticks there), one line per chunk to chain.log.
# Run 33 A: SAVEBIN=<unpacked save .bin> runs another save (default re/extract/state/Saved Games_Week 25.011.bin).
# Run 34 O: EMUSCRIPTS=<dir> runs EmuMarker.java from a frozen copy of the scripts (`git archive HEAD
# tools/ghidra_scripts | tar -x -C <dir>`, then <dir>/tools/ghidra_scripts as Windows path), so other helpers'
# edits of Emu*.java cannot break a long chain (they did in run 34: "loader: false", a bogus golden and a bad state
# that the next chunk loaded). A chunk without "loader: true", a savestate or all its ticks stops the chain; a file
# STOP in the state dir ends it before the next chunk (killing the bash loop is not needed).
# Run 36 F2: JVMCHUNKS=<k> runs k chunks in one emulator run (one Ghidra start-up, save load and translation for k
# chunks; a savestate after each chunk, the golden split per chunk; same files and chain.log lines as k = 1).
cd "$(dirname "$0")/.."
P=$1; a=$2; last=$3; C=$4; W=$5
fk=""; opts="trig"; [ "$6" = fake ] && { fk="fake=1"; opts="trig nocinit nosprites grids"; }
sd=(); [ -n "$EMUSCRIPTS" ] && sd=(-ScriptDir "$EMUSCRIPTS")
D=$(cygpath -u "$W" 2>/dev/null || echo "$W")
probes=$(python -I tools/tickdrawcase.py probes | tr -d '\r')
K=${JVMCHUNKS:-1}
if [ "$K" -gt 1 ]; then
  while [ "$a" -le "$last" ]; do
    if [ -f "$D/STOP" ]; then echo "stopped before $a" >> "$D/chain.log"; exit 0; fi
    b=$((a + K * C - 1)); [ $b -gt "$last" ] && b=$last
    load=""; [ "$a" -gt 1 ] && load="load=$W\s$((a-1)).st"
    python -I tools/tickdrawcase.py spec $b first=$a $load "save=$W\s{k}.st" every=$C $fk | tr -d '\r' > "$D/c$a.tmp"
    { head -1 "$D/c$a.tmp"; echo nodraws; tail -n +2 "$D/c$a.tmp"; } > "$D/c$a.spec"
    start=$(date +%s)
    powershell.exe -ExecutionPolicy Bypass -File tools/emustream.ps1 -Proj $P -Out "$W\c${a}_$b.out" "${sd[@]}" re/original \
      "${SAVEBIN:-re/extract/state/Saved Games_Week 25.011.bin}" "$W\c$a.spec" "Yre/notes/doors_r20.bin" $opts $probes
    o="$D/c${a}_$b.out"
    all="$D/g$a-$b.all"
    if ! grep -q "^loader: true" "$o"; then echo "chunks $a-$b FAILED (no loader: true)" >> "$D/chain.log"; exit 1; fi
    python -I tools/tickdrawcase.py golden "$o" | tr -d '\r' > "$all"
    secs=$(( $(date +%s) - start ))
    a0=$a
    while [ "$a" -le "$b" ]; do
      e=$((a + C - 1)); [ $e -gt "$b" ] && e=$b
      if ! grep -q "^savestate .*s$e\.st " "$o"; then echo "chunk $a-$e FAILED (no savestate)" >> "$D/chain.log"; exit 1; fi
      awk -v lo=$a -v hi=$e '$1 == "tick" { k = $2 + 0 } k >= lo && k <= hi' "$all" > "$D/g$a.txt"
      n=$(grep -c "^tick " "$D/g$a.txt")
      if [ "$n" -ne $((e - a + 1)) ]; then echo "chunk $a-$e FAILED ($n tick lines)" >> "$D/chain.log"; exit 1; fi
      python -I tools/tickdrawcase.py compact "$D/g$a.txt" | tr -d '\r' >> "$D/compact.txt"
      gzip -f "$D/g$a.txt"
      echo "chunk $a-$e done (one JVM for $a0-$b: $secs s)" >> "$D/chain.log"
      a=$((e + 1))
    done
    rm -f "$o" "$all" "$D/c$a0.tmp" "$D/c$a0.spec"
  done
  exit 0
fi
while [ "$a" -le "$last" ]; do
  if [ -f "$D/STOP" ]; then echo "stopped before $a" >> "$D/chain.log"; exit 0; fi
  b=$((a + C - 1)); [ $b -gt "$last" ] && b=$last
  load=""; [ "$a" -gt 1 ] && load="load=$W\s$((a-1)).st"
  python -I tools/tickdrawcase.py spec $b first=$a $load "save=$W\s$b.st" $fk | tr -d '\r' > "$D/c$a.tmp"
  { head -1 "$D/c$a.tmp"; echo nodraws; tail -n +2 "$D/c$a.tmp"; } > "$D/c$a.spec"
  start=$(date +%s)
  powershell.exe -ExecutionPolicy Bypass -File tools/emustream.ps1 -Proj $P -Out "$W\c${a}_$b.out" "${sd[@]}" re/original \
    "${SAVEBIN:-re/extract/state/Saved Games_Week 25.011.bin}" "$W\c$a.spec" "Yre/notes/doors_r20.bin" $opts $probes
  o="$D/c${a}_$b.out"
  if ! grep -q "^loader: true" "$o"; then echo "chunk $a-$b FAILED (no loader: true)" >> "$D/chain.log"; exit 1; fi
  if ! grep -q "^savestate" "$o"; then echo "chunk $a-$b FAILED (no savestate)" >> "$D/chain.log"; exit 1; fi
  python -I tools/tickdrawcase.py golden "$o" | tr -d '\r' > "$D/g$a.txt"
  n=$(grep -c "^tick " "$D/g$a.txt")
  if [ "$n" -ne $((b - a + 1)) ]; then echo "chunk $a-$b FAILED ($n tick lines)" >> "$D/chain.log"; exit 1; fi
  python -I tools/tickdrawcase.py compact "$D/g$a.txt" | tr -d '\r' >> "$D/compact.txt"
  gzip -f "$D/g$a.txt"
  rm -f "$o" "$D/c$a.tmp" "$D/c$a.spec"
  echo "chunk $a-$b done $(( $(date +%s) - start )) s" >> "$D/chain.log"
  a=$((b + 1))
done
