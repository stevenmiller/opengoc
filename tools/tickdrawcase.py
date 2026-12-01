# SPDX-License-Identifier: GPL-3.0-or-later
r"""Random draws of whole Game_tick runs, object by object (run 30 piece J): an EmuMarker.java spec that runs
`Game_tick` 0x663EF0 <n> times from the load of "Week 25.011" (with "fake=1" the fake people animation table of
tools/markercase.py and the emulator options "nocinit nosprites grids": the old set-up of golden.txt /
golden_hash.txt; without it the real sprite tables of run 32 B: golden_real.txt), and the "Q<addr>" seed probes
(per hit: pc, type at ECX+0xA, id, seed) at every top-level call of Game_tick and at the entries of the per-object
ticks. tests/run30_tick_draws.rs compares the Rust
tick's checkpoints (sim::draw_probe) with them.

    python -I tools/tickdrawcase.py spec <n> [fake=1] > t.spec
    python -I tools/tickdrawcase.py probes          the Q arguments (one line)
    tools\ghidra.ps1 -Proj 14 EmuMarker.java re\original "re\extract\state\Saved Games_Week 25.011.bin" t.spec Yre\notes\doors_r20.bin trig [nocinit nosprites grids] <probes>
    python -I tools/tickdrawcase.py golden <emulator output> > crates/sim/tests/run30_tick_draws/golden.txt

Golden lines: "tick <k> <seed before> <seed after>", then "Q <pc> <type> <id> <seed>" in hit order.
"grids" is needed: without it the bit grids of Vehicle_route_slow 0x5F6880 (built by a static constructor the
emulation never runs) are all 0 and the emulated router finds other routes (run 30 J: the old "1 540 draws short"
of tick 1). "W<id>" (draw-by-draw trace of one object's tick) and "L<addr>" (way-point queue at ECX while tracing)
help to find where a tick stops being draw-exact.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from tilelistcase import anim_table, read_text  # noqa: E402

# Game_tick call sites (the seed before each call; ECX = the object for the vt calls)
TOP = [0x663f88,  # rand (clock wobble, 0x504 == 0)
       0x663fc4,  # train vt +0x38
       0x663fcd, 0x663fd8, 0x663fe3, 0x663fee,  # 4 x Gang_tick_vehicles 0x6D7AD0
       0x663ff9, 0x664004,  # Police / Fbi_tick_vehicles
       0x664059, 0x6640c3, 0x664153, 0x6641bd, 0x66424d, 0x6642b7,  # trams / trucks / cars vt +0x38
       0x66430a,  # 4 x GoodsLedger_tick_deliveries 0x41DFA0
       0x664362,  # birds vt +0x30
       0x6644d1, 0x664416, 0x664568, 0x664616,  # sound bursts, effects 07 / 04, map markers
       0x6646d4, 0x664736, 0x664796, 0x664805, 0x664844, 0x664892, 0x6648e0, 0x66493c, 0x6649b2, 0x664a0a,
       0x664a78, 0x664b2e, 0x664bc2, 0x664c4a,  # people lists slot +0x4C, projectiles
       0x664c76, 0x664c85, 0x664c94, 0x664ca3, 0x664cb6, 0x664cc9, 0x664cdc,  # gangs, police, FBI, mayor
       0x664cdf, 0x664ceb,  # end of the slow half / first tick (0x86F8)
       # Gang_tick 0x6D7C80: accountant +0x488, lawyer +0x48C, hoods +0x13C / +0x15C (life state 1 only),
       # lieutenants +0xFC / +0x11C, list +0x1BC
       0x6d7c9a, 0x6d7ca9, 0x6d7d0c, 0x6d7dac, 0x6d7e2e, 0x6d7eae, 0x6d7efc,
       # Police_tick 0x56CDE0: the detectives of its 5 lists; Fbi_tick 0x4F3CC0: the leaders
       0x56cdf2, 0x56ce0e, 0x56ce2a, 0x56ce46, 0x56ce62, 0x4f3ccc]
# per-object ticks reached from anywhere: Vehicle_tick 0x611300 (trucks / cars), Tram08_tick 0x621020
OBJ = [0x611300, 0x621020]


def spec(n, first=1, load=None, save=None, fake=False, every=0):
    """Ticks first..n; "load": continue from a "savestate" file (written after tick first-1), "save": write one after
    tick n (run 32 A: a long run in several emulator runs, and W traces of a late tick without re-running the early).
    "fake": the fake people animation table of tools/markercase.py (goldens made before run 32 B, with the emulator
    options "nocinit nosprites": golden.txt / golden_hash.txt); without it EmuMarker's real sprite tables
    (golden_real.txt)."""
    out = ["case td"] + (anim_table() if fake else [])
    if load:
        out.append("loadstate %s" % load)
    for k in range(first, n + 1):
        out += ["tlist 0 0 -1 -1 b%d" % k, "pre 663ef0 g", "tlist 0 0 -1 -1 e%d" % k]
        # run 36 F2: "every=<c>" with a save name containing "{k}": a savestate after every c-th tick too (several
        # chunks of tools/tickchain.sh in one JVM)
        if every and save and "{k}" in save and k < n and (k - first + 1) % every == 0:
            out.append("savestate %s" % save.replace("{k}", str(k)))
    if save:
        out.append("savestate %s" % save.replace("{k}", str(n)))
    return "\n".join(out)


def probes():
    return " ".join("Q%x" % a for a in TOP + OBJ)


def golden(path):
    out, before = [], None
    for line in read_text(path).splitlines():
        line = line.strip()
        i = line.find("EmuMarker.java> ")
        if i >= 0:  # the raw analyzeHeadless log
            line = line[i + 16:].replace("(GhidraScript)", "").strip()
        if line.startswith("tlist b"):
            before = line.split("seed=")[1]
        elif line.startswith("tlist e"):
            out.append("tick %s %s %s" % (line.split()[1][1:], before, line.split("seed=")[1]))
        elif line.startswith("Q "):
            out.append(line)
    # the tick lines after their probes in the output: move each in front of its probes
    res, buf = [], []
    for line in out:
        if line.startswith("tick "):
            res.append(line)
            res += buf
            buf = []
        else:
            buf.append(line)
    return "\n".join(res + buf)


# as tests/run30_tick_draws.rs canon / id_compared: the probes the Rust side marks (pc, id or 0)
CANON = {0x6640c3: 0x664059, 0x6641bd: 0x664153, 0x6642b7: 0x66424d}
DROP = {0x664004, 0x664cc9, 0x664736, 0x664416, 0x664568, 0x664616, 0x664a0a, 0x664b2e, 0x664bc2, 0x664c4a}
IDS = {0x611300, 0x621020, 0x664059, 0x664153, 0x66424d, 0x6646d4, 0x664796, 0x664805, 0x664844, 0x664892, 0x6648e0,
       0x66493c, 0x6649b2, 0x664a78, 0x664cdc, 0x6d7c9a, 0x6d7ca9, 0x6d7d0c, 0x6d7dac, 0x6d7e2e, 0x6d7eae, 0x6d7efc,
       0x56cdf2, 0x56ce0e, 0x56ce2a, 0x56ce46, 0x56ce62, 0x4f3ccc}


def ticks(text):
    """Golden / dump text -> [(k, before, after, [(pc, id, seed) canonical])]."""
    out = []
    for line in text.splitlines():
        t = line.split()
        if not t:
            continue
        if t[0] == "tick":
            out.append((int(t[1]), int(t[2], 16), int(t[3], 16), []))
        elif t[0] == "Q":
            pc = int(t[1], 16)
            if pc in DROP:
                continue
            pc = CANON.get(pc, pc)
            out[-1][3].append((pc, int(t[3], 16) if pc in IDS else 0, int(t[4], 16)))
    return out


def fnv(probes):
    """FNV-1a 64 over (pc, id, seed) as little-endian u32s (tests/run30_tick_draws.rs `fnv`)."""
    h = 0xcbf29ce484222325
    for p in probes:
        for v in p:
            for b in v.to_bytes(4, "little"):
                h = ((h ^ b) * 0x100000001b3) & 0xffffffffffffffff
    return h


def compact(text):
    """Golden text -> the lines of golden_hash.txt: "tick <k> <before> <after> <checkpoints> <fnv64>"."""
    return "\n".join("tick %d %x %x %d %016x" % (k, b, a, len(p), fnv(p)) for k, b, a, p in ticks(text))


def diff(gold, dump):
    """First difference of a full golden (the "golden" output) and a Rust dump (TICKDRAWS_OUT)."""
    g = {k: (b, a, p) for k, b, a, p in ticks(read_text(gold))}
    for k, b, a, p in ticks(read_text(dump)):
        if k not in g:
            continue
        gb, ga, gp = g[k]
        for i in range(max(len(p), len(gp))):
            x, y = (p[i] if i < len(p) else None), (gp[i] if i < len(gp) else None)
            if x != y:
                def fmt(q):
                    return q and "%x %x %x" % q
                return "tick %d checkpoint %d: rust %s, original %s (previous %s)" % (k, i, fmt(x), fmt(y),
                                                                                   fmt(gp[i - 1]) if i else "-")
        if (b, a) != (gb, ga):
            return "tick %d seeds: rust %x -> %x, original %x -> %x" % (k, b, a, gb, ga)
    return "no difference"


if __name__ == "__main__":
    if sys.argv[1] == "spec":
        kw = dict(a.split("=", 1) for a in sys.argv[3:])
        print(spec(int(sys.argv[2]), int(kw.get("first", 1)), kw.get("load"), kw.get("save"), kw.get("fake") == "1",
                   int(kw.get("every", 0))))
    elif sys.argv[1] == "compact":
        print(compact(read_text(sys.argv[2])))
    elif sys.argv[1] == "diff":
        print(diff(sys.argv[2], sys.argv[3]))
    elif sys.argv[1] == "probes":
        print(probes())
    elif sys.argv[1] == "golden":
        print(golden(sys.argv[2]))
