# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for the street-order marker 0x521F90 (run 25 piece B): its tick 0x522EA0 (slot +0x10), slot +4
0x522570 (a person leaves) and slot +0xC 0x5226D0 (a person comes back to it), after street orders 0x6DA6D0 /
0x6DA370, on the real save "Week 25.011" (crates/sim/tests/run25_marker_golden.rs, `sim::tick::arrest_marker`).

    python -I tools/markercase.py spec crates/sim/tests/run25_marker/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 16 EmuMarker.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> Yre\notes\doors_r20.bin > emu.txt
    python -I tools/markercase.py golden emu.txt > crates/sim/tests/run25_marker/golden.txt

Case line: NAME seed=<hex> [mk=<id>] then steps separated by " ; ", the last one is measured, the others are set-up
calls ("pre", draws not counted, the seed runs on). Steps (ids are game ids, hex):
  a|s ids=<id,...> ty=<hex> fl=<hex> [place=<x>,<y>] [target=<id>]   0x6DA6D0 / 0x6DA370 (tools/streetsquadcase.py)
  q who=<id> ty=<hex> fl=<hex> [place=<x>,<y>]   a new order (Order_ctor 0x568670) given with Gangster_take_order 0x4C8A70
  c who=<id> m=<id>    slot +0xC 0x5226D0 of the marker +0x68 of m, argument who
  r who=<id> m=<id>    slot +4 0x522570 of the marker +0x68 of m, argument who
  t m=<id>             tick 0x522EA0 of the marker +0x68 of m
  d who=<id>           life state 2 (killed): +0x24 bits 27..29 = 2
  h who=<id> [st=<n>] [drop=1]   Hood1C_tick 0x4C3DD0 on who (run 26 D): his counter +0x44 = 1 (no slot +0xA0 / fix-refs
                       step), st: +0x150 bits 2..3 = n, drop: no order (+0x54 = 0, the order is leaked)
  x m=<id>             ArrestMarker_set_done 0x521E00 on the marker +0x68 of m
  o who=<id>           (run 27 A) no order: +0x54 = 0 (the order is leaked), no call
  k who=<id> fn=<hex>  the die slot +0x30 of who: fn = 4c7700 (Gangster_die, 0x1C) or 496ff0 (Lieutenant_die, 0x1F)
  L who=<id>           (run 30 G) Hood1F_tick 0x496DF0 on the lieutenant who (his +0x1A0 walk)
  W who=<id>           (run 30 G) Lieutenant_week 0x48E140 on the lieutenant who
  C                    (run 30 M) World_cleanup_week 0x663A00 on the game (list +0x2A8 marked -1, Week_fix_references
                       0x6635D0, the markers deleted); no mk= with it (the marker is freed)
  f fn=<hex> this=<id|gang> [args=<id|gang|0>,...]   (run 31 A) any thiscall, e.g. 6d8360 Gang_kill_member /
                       6d87a0 Gang_remove_member (this = gang, args = the person), 6f8f90 Hood_arrest (args = arrester)
  F who=<id> ids=<id,...>   (run 31 A) Lieutenant_form_squad 0x495C00 on lieutenant who with a list of schedule slots
                       (slot +0 = the person, +0x14 = car 0), one per id
Option sq=<id> (run 30 G): after the measured step, the first 10 entries of lieutenant <id>'s +0x1A0 are read (id
+0x40, +0x24, gang +0x74, loyalty +0x9C / +0x9D, suspicion +0x7C, wage demand +0x9A, home +0x3E); past the end the
emulator prints "error" lines.
An id "g:<id>" is the first gangster in lieutenant <id>'s +0x1C0 (the game-id lookup 0x664E30 finds a retired copy
with the same id first). An id "e:<lt>:<k>" (run 31 A) is entry k (from 0) of lieutenant <lt>'s +0x1A0 (two living copies can share an id there
after Lieutenant_week). An id "x:<id>" (run 30 A, street order ids) is written as "@<id>" here and tells the Rust
test that the lookup finds the retired copy: a hood made a gangster by a meeting stays retired in his lieutenant's
+0x1A0, searched before the +0x1C0 gangsters (a player can not select it; s1_dbl_a passes it on purpose).
Run 29 B gave every case a fake animation table at game +0x858; since run 32 B the emulator loads the real one.
mk=<id>: the marker +0x68 of that person, taken just before the measured step, is printed after it ("mk m ...").
"""
import struct
import sys

LIST = 0x30000000
CELL = 0x30000800
ORDER = 0x30001000
SLOT = 0x30003000
ANIM = 0x30400000
STEP = 4


def parse(line):
    name, rest = line.split(None, 1)
    opts = {}
    while rest.split(None, 1)[0].split("=")[0] in ("seed", "mk", "sq"):
        o, rest = rest.split(None, 1)
        k, v = o.split("=")
        opts[k] = v
    steps = [s.strip() for s in rest.split(";")]
    out = []
    for s in steps:
        p = s.split()
        out.append((p[0], dict(a.split("=", 1) for a in p[1:])))
    return name, opts, out


def ref(v):
    """address expression of a person: "@<id>" or, for "g:<id>", the first object of <id>'s +0x1C0 list; "x:<id>"
    (run 30 A) is also "@<id>": the case says that the lookup finds the retired copy (see the doc above)"""
    if v.startswith("x:"):
        return "@" + v[2:]
    if v.startswith("g:"):
        return "@%s+1c0**" % v[2:]
    if v.startswith("e:"):
        lt, k = v[2:].split(":")
        return "@%s+1a0*%s*" % (lt, "+4*" * int(k))
    return "@" + v


def order(o, kv):
    out = ["pre 568670 #%x" % o, "w #%x %s 1" % (o + 0x10, kv["ty"]), "w #%x #%x+c*+%s 2" % (o + 0xC, o, kv["fl"])]
    if "place" in kv:
        x, y = (int(v) for v in kv["place"].split(","))
        out += ["w #%x %x 2" % (o + 0x14, x), "w #%x %x 2" % (o + 0x16, y), "w #%x 30 1" % (o + 0x18), "w #%x 30 1" % (o + 0x19)]
    if "target" in kv:
        out.append("w #%x @%s 4" % (o + 0x1C, kv["target"]))
    return out


def spec(path):
    out = ["limit 300"]
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        name, opts, steps = parse(line)
        out += ["case " + name, "let gang g+210*", "readpre #79d59c 4", "readpre #79d000 4"]
        # run 32 B: EmuMarker loads the real sprite tables (game +0x858 / +0x940) and runs the static constructors;
        # the fake animation table of run 29 B is gone (the Rust test uses the real PeopleSprites.dat table too)
        if "seed" in opts:
            out.append("seed " + opts["seed"])
        for k, (f, kv) in enumerate(steps):
            last = k + 1 == len(steps)
            if last and "mk" in opts:
                out.append("let mk %s+68*" % ref(opts["mk"]))
            lst, o = LIST + 0x40 * k, ORDER + 0x100 * k
            if f == "d":
                out.append("wm %s+24 c7ffffff 10000000" % ref(kv["who"]))
                continue
            if f == "o":
                out.append("w %s+54 0 4" % ref(kv["who"]))
                continue
            if f in ("a", "s"):
                out.append("fill #%x %s" % (lst, "00" * 0x20))
                for i, h in enumerate(kv["ids"].split(",")):
                    c = CELL + 0x10 * (k * 16 + i)
                    out += ["w #%x %s 4" % (c, ref(h)), "pre 435ed0 #%x #%x" % (lst, c)]
                out += order(o, kv)
                fn, this, args = ("6da6d0" if f == "a" else "6da370"), "$gang", ["#%x" % lst, "#%x" % (o + 4)]
            elif f == "q":
                out += order(o, kv)
                fn, this, args = "4c8a70", ref(kv["who"]), ["#%x" % o]
            elif f in ("c", "r"):
                fn, this, args = ("5226d0" if f == "c" else "522570"), ref(kv["m"]) + "+68*", [ref(kv["who"])]
            elif f == "t":
                fn, this, args = "522ea0", ref(kv["m"]) + "+68*", []
            elif f == "h":
                who = ref(kv["who"])
                out.append("w %s+44 1 1" % who)
                if "st" in kv:
                    out.append("wm %s+150 fffffff3 %x" % (who, int(kv["st"]) << 2))
                if kv.get("drop") == "1":
                    out.append("w %s+54 0 4" % who)
                fn, this, args = "4c3dd0", who, []
            elif f == "x":
                fn, this, args = "521e00", ref(kv["m"]) + "+68*", []
            elif f == "k":
                fn, this, args = kv["fn"], ref(kv["who"]), []
            elif f == "f":
                def arg(v):
                    return "$gang" if v == "gang" else ("0" if v == "0" else ref(v))
                fn, this = kv["fn"], arg(kv["this"])
                args = [arg(v) for v in kv["args"].split(",")] if "args" in kv else []
            elif f == "F":
                out.append("fill #%x %s" % (lst, "00" * 0x20))
                for i, h in enumerate(kv["ids"].split(",")):
                    c, slot = CELL + 0x10 * (k * 16 + i), SLOT + 0x100 * k + 0x20 * i
                    out += ["fill #%x %s" % (slot, "00" * 0x20), "w #%x %s 4" % (slot, ref(h)), "w #%x #%x 4" % (c, slot),
                            "pre 435ed0 #%x #%x" % (lst, c)]
                fn, this, args = "495c00", ref(kv["who"]), ["#%x" % lst]
            elif f == "C":
                fn, this, args = "663a00", "g", []
            elif f in ("L", "W"):
                fn, this, args = ("496df0" if f == "L" else "48e140"), ref(kv["who"]), []
            else:
                raise SystemExit("unknown step " + f)
            if not last:
                out.append(" ".join(["pre", fn, this] + args))
            else:
                out += ["func " + fn, "this " + this] + ["arg " + a for a in args]
        out += ["read #79d59c 4", "read #79d000 4", "tree g $gang"]
        if "mk" in opts:
            out.append("mk m $mk")
        if "sq" in opts:
            for k in range(10):
                node = "@%s+1a0*%s*" % (opts["sq"], "+4*" * k)
                for off, n in ((0x40, 4), (0x24, 4), (0x74, 4), (0x9C, 2), (0x7C, 2), (0x9A, 2), (0x3E, 2)):
                    out.append("read %s+%x %d" % (node, off, n))
        out.append("end")
    return "\n".join(out)


def golden(path):
    out = []
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.strip()
        if line.startswith(("case ", "read ", "pre ", "p ", "mk ", "error ")):
            out.append(line)
    return "\n".join(out)


if __name__ == "__main__":
    if sys.argv[1] == "spec":
        print(spec(sys.argv[2]))
    elif sys.argv[1] == "golden":
        print(golden(sys.argv[2]))
