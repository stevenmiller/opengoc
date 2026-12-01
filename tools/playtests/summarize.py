#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Summary table of run_playtests.sh logs: python tools/playtests/summarize.py OUT_DIR"""
import collections, pathlib, re, sys

out = pathlib.Path(sys.argv[1])
print("| run | weeks ended | Give presses | given | refused (top) | boxes seen | Save/Load Accept presses | reload ok / fail | panics | exit |")
print("|---|---|---|---|---|---|---|---|---|---|")
for d in sorted(p for p in out.iterdir() if p.is_dir()):
    log = d / f"{d.name}.log"
    if not log.exists():
        continue
    L = log.read_text(encoding="utf-8", errors="replace").splitlines()
    res = collections.Counter()
    boxes = set()
    for i, l in enumerate(L):
        if l.startswith("[") and "press Ord(Give)" in l and i + 1 < len(L):
            m = re.search(r'organiser Some\(\w+\) "([^"]*)"', L[i + 1])
            res[(m.group(1) or "(none)") if m else "(no card)"] += 1
        if "| box [" in l and "| box [] |" not in l:
            boxes.add(" ".join(l.split("| box [", 1)[1].split()[:3]))
    given = sum(v for k, v in res.items() if k.startswith("Order given"))
    refused = [f"{k} {v}" for k, v in res.most_common() if not k.startswith("Order given") and k not in ("(none)", "(no card)")][:3]
    saves = sum("press Pg(Accept)" in l for l in L)
    loads = sum("Game loaded successfully" in l and "box [" in l for l in L if l.startswith("    week"))
    txt = "\n".join(L)
    print(f"| {d.name} | {txt.count('week ended')} | {sum(res.values())} | {given} | {'; '.join(refused)} | {len(boxes)} | {saves} | "
          f"{txt.count('reload ok')} / {txt.count('RELOAD FAIL')} | {txt.lower().count('panicked')} | {L[-1] if L else ''} |")
