# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator oracle for the goal-tree handlers PoliceChief (38, 0x4B1FB0), Court Cases (34, 0x4B2E90) and Attack Enemy
(26, 0x73A3D0) (docs/systems/gang_ai_handlers2.md): a fabricated node of the type, run through GangTreeNode_expand
0x6773F0 with the child handlers stubbed to fixed results (EmuCases.java); writes the golden file of the Rust test
crates/sim/tests/gang_ai_handlers2.rs.

    python -I tools/handlers2case.py [proj] [-n]      (proj = read-only Ghidra copy, default 9; -n: print only)

Golden line: NAME in=<tree> res=<type=result,...> police=P me=M dets=<event idx|-,...> events=<g.t+g.t;...>
cases=<state.handled,...> cev=E verdict=V tgt=<present.flags,...> stance=S intel=I result=R ran=t,...
tree=<type:expanded:d8[:case](children)> present=t,... marks=<case +8 bytes>
Court-case lookups 0x4F79D0 / 0x5785E0 are stubbed to return event `cev` for every case; the verdict 0x485B10 is
stubbed to `verdict` (no draws).
Memory: game 0x20200000 (global 0x7C0024), police 0x20300000, gang 0x20100000, tree 0x20110000, nodes 0x20000000 +
0x100 i, target gangs 0x20600000 + 0x1000 t, detectives 0x20700000 + 0x100 i (list nodes 0x20800000 + 0x10 i),
events 0x20900000 + 0x200 i (person array at +0x100), persons 0x20A00000 + 0x100 i, cases 0x20B00000 + 0x10 k (list
nodes 0x20C00000 + 0x10 k).
"""
import os
import re
import subprocess
import os as _o, sys as _s; _s.path.insert(0, _o.path.dirname(_o.path.abspath(__file__))); import pe_emu  # GOC_EMU=pe switch
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
GOLDEN = os.path.join(ROOT, "crates", "sim", "tests", "job_cases", "handlers2_golden.txt")
NODE, GANG, TREE, VT = 0x20000000, 0x20100000, 0x20110000, 0x780F5C
GAME, POLICE = 0x20200000, 0x20300000
TGANG, DET, DLN, EV, PER, CASE, CLN = 0x20600000, 0x20700000, 0x20800000, 0x20900000, 0x20A00000, 0x20B00000, 0x20C00000
HEAP, HEAP_N = 0x10000000, 0x1800                # Emu.java bump allocator: new nodes
HANDLER = {26: 0x73A3D0, 34: 0x4B2E90, 36: 0x4B3970, 37: 0x4B35F0, 38: 0x4B1FB0, 40: 0x4B2150,
           54: 0x73C200, 55: 0x73C3B0, 56: 0x73D500, 57: 0x73DEE0, 58: 0x73ED70, 59: 0x73F0F0, 60: 0x740100}
REAL = (26, 34, 38)

BASE = dict(police=1, me=1, dets=(), events=(), cases=(), cev=0, verdict=2,
            tgt=((1, 0), (1, 0), (1, 0), (1, 0)), stance=4, intel=55)


def c(name, tree, res, **kw):
    d = dict(BASE)
    d.update(kw)
    return (name, tree, res, d)


def N(t, exp=0, rerun=0, kids=(), d8=0):
    return (t, exp, rerun, list(kids), d8)


PC = N(38)
CC = N(34)
EV_OURS = [(1, 0x1E)]                 # our boss
CASES = [
    # PoliceChief
    c("pc_bribe_kept", PC, {36: 1}),
    c("pc_bribe_done", PC, {36: 2}),
    c("pc_donate_kept", PC, {36: 0, 37: 1}),
    c("pc_donate_done", PC, {36: 0, 37: 2}),
    c("pc_both_fail", PC, {36: 0, 37: 0}),
    c("pc_no_police", PC, {36: 1}, police=0),
    c("pc_existing_child", N(38, 1, 0, [N(36)]), {36: 1}),
    # Court Cases: detectives
    c("cc_nothing", CC, {}),
    c("cc_det_ours", CC, {36: 1}, dets=(0, 1, None, 0), events=([(1, 0x1D)], [(2, 0x1D)])),
    c("cc_det_done", CC, {36: 2}, dets=(0,), events=([(1, 0x1D)],)),
    c("cc_det_fail", CC, {36: 0}, dets=(0, 0), events=([(2, 0x1D), (1, 0x1C)],)),
    # Court Cases: cases
    c("cc_case_boss", CC, {40: 1}, events=(EV_OURS,), cases=((1, 0), (0, 0))),
    c("cc_case_handled_closed", CC, {40: 1}, events=(EV_OURS,), cases=((1, 1), (3, 0), (2, 0))),
    c("cc_case_verdict1", CC, {40: 1}, events=(EV_OURS,), cases=((1, 0),), verdict=1),
    c("cc_case_last_person", CC, {40: 1}, events=([(1, 0x1E), (2, 0x1A), (1, 0x1B)],), cases=((1, 0),)),
    c("cc_case_nobody", CC, {40: 1}, events=([(2, 0x1E)],), cases=((1, 0),)),
    c("cc_case_other_type", CC, {40: 1, 36: 1}, dets=(0,), events=([(1, 0x1A), (1, 0x12)],), cases=((1, 0),)),
    c("cc_case_done", CC, {40: 2}, events=(EV_OURS,), cases=((1, 0),)),
    c("cc_case_fail", CC, {40: 0}, events=(EV_OURS,), cases=((1, 0),)),
    c("cc_full_replace", N(34, 0, 0, [N(36)] * 18 + [N(40, d8=3), N(40, d8=2)]), {40: 1, 36: 1},
      events=(EV_OURS,), cases=((1, 0), (1, 0))),
    c("cc_full_no_lower", N(34, 0, 0, [N(36)] * 19 + [N(40, d8=4)]), {40: 1, 36: 1}, events=(EV_OURS,), cases=((1, 0),)),
    c("cc_full_replace_fail", N(34, 0, 0, [N(36)] * 19 + [N(40, d8=1)]), {40: 0, 36: 1}, events=(EV_OURS,), cases=((1, 0),)),
    # the enemy-attack goal
    c("ae_war", N(26, d8=2), {}),
    c("ae_cease_fire_fails", N(26, d8=2), {60: 0, 55: 2, 58: 0, 59: 0}, stance=2),
    c("ae_aggression_intel56", N(26, d8=0), {60: 1, 56: 0}, stance=3, intel=56),
    c("ae_peace", N(26, 1, 1, [N(60, d8=2), N(58, d8=2)], d8=2), {}, stance=1),
    c("ae_alliance_empty", N(26, d8=2), {}, stance=0),
    c("ae_target_gone", N(26, d8=2), {}, tgt=((1, 0), (1, 0), (0, 0), (1, 0))),
    c("ae_target_dead", N(26, d8=2), {}, tgt=((1, 0), (1, 0), (1, 0x10000000), (1, 0))),
    c("ae_target_15", N(26, d8=15), {}),
    c("ae_existing", N(26, 1, 1, [N(60, d8=3), N(57, d8=3)], d8=3), {60: 1, 57: 1}, intel=57),
    c("ae_intel_zero", N(26, d8=3), {}, intel=0),
]


def w(addr, val, size):
    return "w %x %x %d" % (addr, val & ((1 << (8 * size)) - 1), size)


def build(tree):
    lines, nodes = [], []

    def put(n, parent):
        i = len(nodes)
        a = NODE + 0x100 * i
        nodes.append(a)
        t, exp, rerun, kids, d8 = n
        lines.extend([w(a, VT, 4), w(a + 4, t, 4), w(a + 8, d8, 4), w(a + 0x10, GANG, 4), w(a + 0x14, TREE, 4),
                      w(a + 0x18, parent, 4), w(a + 0x1C, i + 1, 4), w(a + 0x44, exp, 1), w(a + 0x45, len(kids), 1),
                      w(a + 0x46, rerun, 1)])
        lines.append(w(TREE + 0xC + t, 1, 1))
        lines.append(w(GANG + 0x394 + 4 * t, 1, 4))
        for k, ch in enumerate(kids):
            ca = put(ch, a)
            lines.append(w(a + 0x48 + 4 * k, ca, 4))
        return a

    root = put(tree, 0)
    lines += [w(TREE + 4, GANG, 4), w(TREE + 0x4C, root, 4)]
    return lines, root, nodes


def world(d):
    out = [w(0x7C0024, GAME, 4), w(GAME + 0x29C, POLICE if d["police"] else 0, 4), w(GANG + 0xF8, d["me"], 1)]
    # target gangs, our stance and intel
    for t, (present, flags) in enumerate(d["tgt"]):
        out.append(w(GAME + 0x1FC + 4 * t, TGANG + 0x1000 * t if present else 0, 4))
        out.append(w(TGANG + 0x1000 * t + 0x24, flags, 4))
        out.append(w(GANG + 0x4BB + t, d["stance"], 1))
        out.append(w(GANG + 0x5A4 + 0x94 * t, d["intel"], 4))
    # events and their people
    pi = 0
    for i, people in enumerate(d["events"]):
        e = EV + 0x200 * i
        out += [w(e + 0xC, len(people), 1), w(e + 0x10, e + 0x100, 4)]
        for k, (g, t) in enumerate(people):
            p = PER + 0x100 * pi
            pi += 1
            out += [w(e + 0x100 + 4 * k, p, 4), w(p + 0x84, g, 4), w(p + 0xA, t, 1)]
    # detectives (police list +0x158)
    dets = d["dets"]
    for i, ev in enumerate(dets):
        out.append(w(DET + 0x100 * i + 0xC0, 0 if ev is None else EV + 0x200 * ev, 4))
        out.append(w(DLN + 0x10 * i, DET + 0x100 * i, 4))
        out.append(w(DLN + 0x10 * i + 4, DLN + 0x10 * (i + 1) if i + 1 < len(dets) else 0, 4))
    if d["police"]:
        out.append(w(POLICE + 0x158, DLN if dets else 0, 4))
        out.append(w(POLICE + 0x15C, DLN + 0x10 * (len(dets) - 1) if dets else 0, 4))
        out.append(w(POLICE + 0x164, len(dets), 4))
    # court cases (game +0x6F20)
    cs = d["cases"]
    for k, (state, handled) in enumerate(cs):
        a = CASE + 0x10 * k
        out += [w(a, state, 1), w(a + 1, 4, 1), w(a + 2, 1, 1), w(a + 4, 100 + k, 4), w(a + 8, handled, 1)]
        out += [w(CLN + 0x10 * k, a, 4), w(CLN + 0x10 * k + 4, CLN + 0x10 * (k + 1) if k + 1 < len(cs) else 0, 4)]
    out.append(w(GAME + 0x6F20, CLN if cs else 0, 4))
    out.append(w(GAME + 0x6F24, CLN + 0x10 * (len(cs) - 1) if cs else 0, 4))
    return out


def spec():
    out = ["# generated by tools/handlers2case.py"]
    for name, tree, res, d in CASES:
        lines, root, nodes = build(tree)
        out += ["case " + name, "func 6773f0", "this %x" % root, "arg 0", "seed 1"]
        out += lines + world(d)
        cev = EV + 0x200 * d["cev"] if d["events"] else 0
        out += ["stub 4f79d0:4:%x" % cev, "stub 5785e0:4:%x" % cev, "stub 485b10:8:%x" % d["verdict"]]
        for t, addr in HANDLER.items():
            if t not in REAL:
                out.append("stub %x:4:%x" % (addr, res.get(t, 1)))
            out.append("hit %x" % addr)
        for a in nodes:
            out.append("read %x 152" % a)
        out.append("read %x 61" % (TREE + 0xC))
        out.append("read %x %d" % (CASE, 0x10 * max(1, len(d["cases"]))))
        out.append("read %x %d" % (HEAP, HEAP_N))
        out.append("end")
    return "\n".join(x for x in out if x) + "\n"


def u32(b, o):
    return int.from_bytes(bytes(b[o:o + 4]), "little")


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("-")]
    proj = args[0] if args else "9"
    with tempfile.NamedTemporaryFile("w", suffix=".txt", delete=False) as f:
        f.write(spec())
        path = f.name
    r = pe_emu.run(["powershell", "-File", os.path.join(ROOT, "tools", "ghidra.ps1"),
                        "-Proj", proj, "EmuCases.java", os.path.join(ROOT, "re", "original"), path],
                       capture_output=True, text=True)
    addr_type = {v: k for k, v in HANDLER.items()}
    res, cur = {}, None
    for line in r.stdout.splitlines():
        m = re.match(r"case (\S+)", line)
        if m:
            cur = m.group(1)
            res[cur] = {"ran": [], "reads": [], "ret": None, "draws": 0}
        elif cur and line.startswith("hit "):
            res[cur]["ran"].append(addr_type[int(line.split()[1], 16)])
        elif cur and line.startswith("returned"):
            res[cur]["ret"] = int(re.search(r"EAX=([0-9a-f]+)", line).group(1), 16) & 0xFF
        elif cur and line.startswith("read "):
            res[cur]["reads"].append([int(v) for v in line.split("=")[1].split()])
        elif cur and "rand" in line:
            res[cur]["draws"] += 1
    gold = []
    for name, tree, rs, d in CASES:
        cc = res.get(name)
        if not cc or cc["ret"] is None:
            print("case %s failed" % name, file=sys.stderr)
            print(r.stdout[-4000:], file=sys.stderr)
            sys.exit(1)
        if cc["draws"]:
            print("case %s: %d draws (expected none)" % (name, cc["draws"]), file=sys.stderr)
        _, root, nodes = build(tree)
        mem = {a: b for a, b in zip(nodes, cc["reads"][:-3])}
        heap = cc["reads"][-1]
        for k in range(0, HEAP_N - 0x98, 4):
            mem.setdefault(HEAP + k, heap[k:k + 0x98])

        def show(a):
            b = mem[a]
            kids = [u32(b, 0x48 + 4 * k) for k in range(b[0x45])]
            extra = ""
            if b[4] == 40:
                p = u32(b, 0xC)
                extra = ":%d" % ((p - CASE) // 0x10 if p else -1)
            return "%d:%d:%d%s(%s)" % (b[4], b[0x44], u32(b, 8), extra,
                                       ",".join(show(k) if k in mem else "?%x" % k for k in kids))

        present = [i for i, v in enumerate(cc["reads"][-3]) if v]
        marks = [cc["reads"][-2][0x10 * k + 8] for k in range(len(d["cases"]))]

        def spec_of(n):
            t, e, rr, kids, d8 = n
            return "%d:%d:%d:%d(%s)" % (t, e, rr, d8, ",".join(spec_of(k) for k in kids))
        results = ",".join("%d=%d" % kv for kv in sorted(rs.items())) or "-"
        dets = ",".join("-" if x is None else str(x) for x in d["dets"]) or "-"
        events = ";".join("+".join("%d.%d" % p for p in ev) for ev in d["events"]) or "-"
        cases = ",".join("%d.%d" % x for x in d["cases"]) or "-"
        tgt = ",".join("%d.%d" % x for x in d["tgt"])
        gold.append(("%s in=%s res=%s police=%d me=%d dets=%s events=%s cases=%s cev=%d verdict=%d tgt=%s stance=%d "
                     "intel=%d result=%d ran=%s tree=%s present=%s marks=%s") % (
            name, spec_of(tree), results, d["police"], d["me"], dets, events, cases, d["cev"], d["verdict"], tgt,
            d["stance"], d["intel"], cc["ret"], ",".join(map(str, cc["ran"])) or "-", show(root),
            ",".join(map(str, present)) or "-", ",".join(map(str, marks)) or "-"))
    print("\n".join(gold))
    if "-n" not in sys.argv:
        open(GOLDEN, "w").write("\n".join(gold) + "\n")


if __name__ == "__main__":
    main()
