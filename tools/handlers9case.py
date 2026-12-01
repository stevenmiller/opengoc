# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator oracles for the goal-tree handlers Elections (50, 0x6AFA90), Stop Winner (59, 0x73F0F0) and Assets (41,
0x4B3C50) (docs/systems/gang_ai_handlers9.md); writes the golden files of crates/sim/tests/gang_ai_handlers9.rs.

    python -I tools/handlers9case.py <part> [proj] [-n]     part = elections | stopwinner | assets
                                                            (proj = read-only Ghidra copy, default 13; -n: print only)

elections: a fabricated Elections node run through GangTreeNode_expand 0x6773F0, its children (26, 36, 37, 39)
stubbed to fixed results; the election object at game +0x2554 with fabricated candidates; the share computations
0x4BC1D0 / 0x4BC3F0 stubbed (the preset shares stay), Gang_campaign_land_value 0x6DD210 and BitGrid_count 0x4125C0
stubbed; real 0x4BCC50, 0x4BC170, 0x4BC1C0, Election_enter / withdraw / is_candidate, 0x6DDE60.
Golden line: NAME key=value ... (see the Rust test).
Memory: game 0x20200000 (global 0x7C0024), gangs 0x20600000 + 0x1000 k (ours = gang `me`), tree 0x20110000, nodes
0x20000000 + 0x100 i, civilians 0x20700000 + 0x100 k.
"""
import os
import re
import subprocess
import os as _o, sys as _s; _s.path.insert(0, _o.path.dirname(_o.path.abspath(__file__))); import pe_emu  # GOC_EMU=pe switch
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CASEDIR = os.path.join(ROOT, "crates", "sim", "tests", "job_cases")
NODE, TREE, VT, GAME, TGANG, CIV = 0x20000000, 0x20110000, 0x780F5C, 0x20200000, 0x20600000, 0x20700000
HEAP, HEAP_N = 0x10000000, 0x3000
ELEC = GAME + 0x2554


def w(addr, val, size):
    return "w %x %x %d" % (addr, val & ((1 << (8 * size)) - 1), size)


def N(t, exp=0, rerun=0, kids=(), d8=0):
    return (t, exp, rerun, list(kids), d8)


def build(tree, gang):
    lines, nodes = [], []

    def put(n, parent):
        i = len(nodes)
        a = NODE + 0x100 * i
        nodes.append(a)
        t, exp, rerun, kids, d8 = n
        lines.extend([w(a, VT, 4), w(a + 4, t, 4), w(a + 8, d8, 4), w(a + 0x10, gang, 4), w(a + 0x14, TREE, 4),
                      w(a + 0x18, parent, 4), w(a + 0x1C, i + 1, 4), w(a + 0x44, exp, 1), w(a + 0x45, len(kids), 1),
                      w(a + 0x46, rerun, 1)])
        lines.append(w(TREE + 0xC + t, 1, 1))
        lines.append(w(gang + 0x394 + 4 * t, 1, 4))
        for k, ch in enumerate(kids):
            ca = put(ch, a)
            lines.append(w(a + 0x48 + 4 * k, ca, 4))
        return a

    root = put(tree, 0)
    lines += [w(TREE + 4, gang, 4), w(TREE + 0x4C, root, 4)]
    return lines, root, nodes


def spec_of(n):
    t, e, rr, kids, d8 = n
    return "%d:%d:%d:%d(%s)" % (t, e, rr, d8, ",".join(spec_of(k) for k in kids))


def u32(b, o):
    return int.from_bytes(bytes(b[o:o + 4]), "little")


def i32(b, o):
    v = u32(b, o)
    return v - (1 << 32) if v >= 1 << 31 else v


def run_spec(text, proj):
    with tempfile.NamedTemporaryFile("w", suffix=".txt", delete=False) as f:
        f.write(text)
        path = f.name
    r = pe_emu.run(["powershell", "-File", os.path.join(ROOT, "tools", "ghidra.ps1"),
                        "-Proj", proj, "EmuCases.java", os.path.join(ROOT, "re", "original"), path],
                       capture_output=True, text=True)
    return parse_out(r.stdout)


def parse_out(stdout):
    res, cur = {}, None
    for line in stdout.splitlines():
        m = re.match(r"case (\S+)", line)
        if m:
            cur = m.group(1)
            res[cur] = {"hits": [], "reads": [], "ret": None, "draws": 0, "lists": []}
        elif cur and line.startswith("hit "):
            res[cur]["hits"].append(line.split()[1:])
        elif cur and line.startswith("returned"):
            res[cur]["ret"] = int(re.search(r"EAX=([0-9a-f]+)", line).group(1), 16) & 0xFF
        elif cur and line.startswith("list "):
            res[cur]["lists"].append([int(v, 16) for v in line.split("=")[1].split()])
        elif cur and line.startswith("read "):
            res[cur]["reads"].append([int(v) for v in line.split("=")[1].split()])
        elif cur and "rand" in line:
            res[cur]["draws"] += 1
    return res, stdout


def tree_mem(reads_nodes, nodes, heap):
    mem = {a: b for a, b in zip(nodes, reads_nodes)}
    for k in range(0, HEAP_N - 0x98, 4):
        mem.setdefault(HEAP + k, heap[k:k + 0x98])
    return mem


# ---------------------------------------------------------------------------------------------------------------
# Elections

EL_HANDLER = {26: 0x73A3D0, 36: 0x4B3970, 37: 0x4B35F0, 39: 0x676D60}
EL_BASE = dict(week=2, civs=(0x15, 0x15), gangs=(), shares=(0, 0, 0, 0, 0, 0), me=1, running=0, land=1003, div=4,
               minb=100, blocks=120, cash=5000, allow=3000, lawyer=1, stance=(1, 2, 3, 0), offer=(2, 2, 4, 1),
               last=(0, 0, 0, 0), weight=(9, 9, 9, 9), lawyer_in_tree=0)


def ec(name, res, tree=None, **kw):
    d = dict(EL_BASE)
    d.update(kw)
    return (name, tree or N(50), res, d)


EL_CASES = [
    ec("no_race", {}, week=0, running=1),
    ec("no_race_child", {}, N(50, 0, 1, [N(37)]), week=0, running=1),
    ec("run_leading", {}, running=1, gangs=(1,), shares=(20, 30, 50, 0, 0, 0)),
    ec("run_civ_leads", {36: 1, 37: 1}, running=1, gangs=(1,), shares=(60, 10, 30, 0, 0, 0)),
    ec("run_civ2_leads_fail", {36: 0, 37: 2}, running=1, gangs=(1,), shares=(10, 60, 30, 0, 0, 0)),
    ec("run_civ_bribe_done", {36: 2, 37: 0}, running=1, gangs=(1,), shares=(60, 10, 30, 0, 0, 0)),
    ec("run_gang_leads", {26: 1, 37: 1}, running=1, gangs=(1, 2), shares=(10, 10, 30, 50, 0, 0)),
    ec("run_gang_leads_me0", {26: 1, 37: 1}, running=1, me=0, gangs=(3, 0), shares=(10, 10, 50, 30, 0, 0)),
    ec("run_gang_leads_kids", {26: 1, 37: 1}, N(50, 0, 1, [N(26, d8=2), N(37)]), running=1, gangs=(1, 2),
       shares=(10, 10, 30, 50, 0, 0)),
    ec("run_gang_leads_fail", {26: 0, 37: 0}, running=1, gangs=(1, 2), shares=(10, 10, 30, 50, 0, 0)),
    ec("run_tie_first", {36: 1, 37: 1}, running=1, gangs=(1,), shares=(40, 20, 40, 0, 0, 0)),
    ec("late_civ_leads", {}, week=4, gangs=(2,), shares=(60, 10, 30, 0, 0, 0)),
    ec("late_gang_leads", {26: 1}, week=5, gangs=(2,), shares=(20, 10, 70, 0, 0, 0)),
    ec("few_blocks_gang", {26: 2}, blocks=99, gangs=(3,), shares=(20, 10, 70, 0, 0, 0)),
    ec("poor_civ", {}, cash=250, shares=(30, 70, 0, 0, 0, 0)),
    ec("poor_gang_in_subtree", {26: 1}, N(50, 0, 1, [N(37, kids=[N(26, d8=3)])]), cash=100, gangs=(3,),
       shares=(20, 10, 70, 0, 0, 0)),
    ec("no_lawyer", {39: 1}, lawyer=0, shares=(30, 70, 0, 0, 0, 0)),
    ec("no_lawyer_fail", {39: 0}, lawyer=0),
    ec("no_lawyer_in_tree", {39: 1}, lawyer=0, lawyer_in_tree=1),
    ec("enter_lead", {}, shares=(20, 20, 60, 0, 0, 0)),
    ec("enter_withdraw", {}, shares=(50, 40, 10, 0, 0, 0)),
    ec("enter_stay", {36: 1, 37: 1}, shares=(45, 20, 40, 0, 0, 0)),
    ec("enter_edge_withdraw", {36: 1, 37: 1}, shares=(45, 20, 36, 0, 0, 0)),
    ec("enter_second_gang_lead", {}, gangs=(2,), shares=(30, 10, 25, 35, 0, 0)),
    ec("enter_other_gang_leads", {26: 1, 37: 1}, gangs=(2,), shares=(10, 10, 50, 30, 0, 0)),
    ec("enter_other_gang_stay", {26: 1, 37: 1}, gangs=(2,), shares=(10, 10, 40, 35, 0, 0), me=3),
    ec("enter_week3_blocks_min", {}, week=3, blocks=100, shares=(20, 20, 60, 0, 0, 0)),
    ec("enter_cash_edge", {}, cash=251, shares=(20, 20, 60, 0, 0, 0)),
    ec("enter_one_civ", {}, civs=(0x15,), shares=(10, 90, 0, 0, 0, 0)),
    ec("enter_no_civ", {}, civs=(), shares=(0, 0, 0, 0, 0, 0)),
]


def el_spec():
    out = ["# generated by tools/handlers9case.py elections"]
    for name, tree, res, d in EL_CASES:
        gang = TGANG + 0x1000 * d["me"]
        lines, root, nodes = build(tree, gang)
        out += ["case " + name, "func 6773f0", "this %x" % root, "arg 0", "seed 1"] + lines
        out += [w(0x7C0024, GAME, 4), w(0x902814, d["div"], 4), w(0x902894, d["minb"], 4)]
        for k in range(4):
            g = TGANG + 0x1000 * k
            out += [w(g + 0xA, 0x1E, 1), w(g + 0xF8, k, 1), w(GAME + 0x1FC + 4 * k, g, 4)]
        out += [w(gang + 0x514, d["cash"], 4), w(gang + 0x518, d["allow"], 4), w(gang + 0x4CB, d["running"], 1),
                w(gang + 0x48C, 0x20750000 if d["lawyer"] else 0, 4)]
        for k in range(4):
            out += [w(gang + 0x4BB + k, d["stance"][k], 1), w(gang + 0x4BF + k, d["offer"][k], 1),
                    w(gang + 0x4C3 + k, d["last"][k], 1), w(gang + 0x4C7 + k, d["weight"][k], 1)]
        if d["lawyer_in_tree"]:
            out.append(w(TREE + 0xC + 39, 1, 1))
        count = len(d["civs"]) + len(d["gangs"])
        out += [w(ELEC + 1, d["week"], 1), w(ELEC + 8, count, 1)]
        for k, t in enumerate(d["civs"]):
            out += [w(ELEC + 0xC + 4 * k, CIV + 0x100 * k, 4), w(CIV + 0x100 * k + 0xA, t, 1)]
        for k, gi in enumerate(d["gangs"]):
            out.append(w(ELEC + 0x14 + 4 * k, TGANG + 0x1000 * gi, 4))
        for k, s in enumerate(d["shares"]):
            out.append(w(ELEC + 0x24 + 4 * k, s, 4))
        out += ["stub 6dd210:0:%x" % d["land"], "stub 4125c0:0:%x" % d["blocks"], "stub 4bc1d0:0:0",
                "stub 4bc3f0:0:0"]
        for t, addr in EL_HANDLER.items():
            out.append("stub %x:4:%x" % (addr, res.get(t, 1)))
            out.append("hit %x" % addr)
        for a in nodes:
            out.append("read %x 152" % a)
        out += ["read %x 61" % (TREE + 0xC), "read %x %d" % (ELEC, 0x40), "read %x 17" % (gang + 0x4BB),
                "read %x 4" % (gang + 0x518), "read %x %d" % (HEAP, HEAP_N), "end"]
    return "\n".join(out) + "\n"


def el_golden(res, stdout):
    addr_type = {v: k for k, v in EL_HANDLER.items()}
    gold = []
    for name, tree, rs, d in EL_CASES:
        cc = res.get(name)
        if not cc or cc["ret"] is None:
            print("case %s failed" % name, file=sys.stderr)
            print(stdout[-4000:], file=sys.stderr)
            sys.exit(1)
        if cc["draws"]:
            print("case %s: %d draws (expected none)" % (name, cc["draws"]), file=sys.stderr)
        gang = TGANG + 0x1000 * d["me"]
        _, root, nodes = build(tree, gang)
        reads = cc["reads"]
        k = len(nodes)
        mem = tree_mem(reads[:k], nodes, reads[-1])
        pres, el, gb, allow = reads[k], reads[k + 1], reads[k + 2], reads[k + 3]

        def tag(p):
            if CIV <= p < CIV + 0x1000:
                return 100 + (p - CIV) // 0x100
            return p

        def show(a):
            b = mem[a]
            kids = [u32(b, 0x48 + 4 * j) for j in range(b[0x45])]
            d8 = tag(u32(b, 8)) if b[4] == 36 else u32(b, 8)
            return "%d:%d:%d(%s)" % (b[4], b[0x44], d8, ",".join(show(x) if x in mem else "?%x" % x for x in kids))

        gslots = []
        for j in range(4):
            p = u32(el, 0x14 + 4 * j)
            gslots.append("-" if p == 0 else str((p - TGANG) // 0x1000))
        shares = ",".join(str(i32(el, 0x24 + 4 * j)) for j in range(6))
        present = ",".join(str(i) for i, v in enumerate(pres) if v) or "-"
        ran = ",".join(str(addr_type[int(h[0], 16)]) for h in cc["hits"]) or "-"
        resl = ",".join("%d=%d" % kv for kv in sorted(rs.items())) or "-"
        hx = lambda bs: ",".join(str(x) for x in bs)
        gold.append(
            ("%s in=%s res=%s week=%d civs=%s gangs=%s shares=%s me=%d running=%d land=%d div=%d minb=%d blocks=%d "
             "cash=%d allow=%d lawyer=%d stance=%s offer=%s last=%s weight=%s lit=%d | result=%d ran=%s tree=%s "
             "present=%s count=%d gslots=%s oshares=%s ostance=%s ooffer=%s olast=%s oweight=%s orunning=%d oallow=%d")
            % (name, spec_of(tree), resl, d["week"], hx(d["civs"]) or "-", hx(d["gangs"]) or "-", hx(d["shares"]),
               d["me"], d["running"], d["land"], d["div"], d["minb"], d["blocks"], d["cash"], d["allow"], d["lawyer"],
               hx(d["stance"]), hx(d["offer"]), hx(d["last"]), hx(d["weight"]), d["lawyer_in_tree"],
               cc["ret"], ran, show(root), present, el[8], ",".join(gslots), shares, hx(gb[0:4]), hx(gb[4:8]),
               hx(gb[8:12]), hx(gb[12:16]), gb[16], i32(allow, 0)))
    return gold


# ---------------------------------------------------------------------------------------------------------------
# Stop Winner (59): the real handler 0x73F0F0 called directly (ECX = node, arg = planning list); 0x6751F0 replaced
# by a bump allocator (as handlers5case.py), OrderList_add_unique 0x4B9D60, GangPlan_block_orders 0x6753B0,
# GangPlan_patrol_orders 0x675A30, BitGrid_alloc / scale_from / assign, Gang_net_worth 0x6DD2A0 and the Obtain Info
# handler 0x6761B0 stubbed; BitGrid_count 0x4125C0, GangTreeNode_find / ctor / expand / add_child run for real.
# Golden line: NAME <inputs> kids=<child types> | result exp prio draws info tree=<type:d8(children)> present
# orders=<B<type> block orders, P<n> patrols, <type>@x.y, K<6 lawyer bytes>@<target is the lawyer>, in order>

SW_GANG, SW_LIST, SW_DATA, SW_LN, SW_BIZ, SW_LAW = 0x20100000, 0x20F10000, 0x20400000, 0x20500000, 0x20520000, 0x20530000
BUMP, ORD = 0x20800000, 0x20810000
SW_BASE = dict(t=2, present=1, flags=0, mode=1, gblocks=100, gmoney=1000000, stance=4, tblocks=0, nw=0, running=0,
               lawyer=0, lweeks=0, lcount=0, icount=0, legal=0, illegal=0, iblocks=0, seed=1, r29=1, kids=())


def sc(name, **kw):
    d = dict(SW_BASE)
    d.update(kw)
    return (name, d)


SW_CASES = [
    sc("m1_cease_fire", stance=2, tblocks=81),
    sc("m1_at_threshold", stance=2, tblocks=80),
    sc("m1_peace", stance=1, tblocks=120),
    sc("m1_alliance", stance=0, tblocks=120),
    sc("m1_odd_stance", stance=7, tblocks=120),
] + [sc("m1_war_s%d" % sd, stance=4, tblocks=90, legal=2, illegal=3, seed=sd) for sd in (1, 2, 3, 4)] + [
    sc("m1_aggr_s%d" % sd, stance=3, tblocks=90, legal=0, illegal=2, seed=sd) for sd in (5, 6, 7)] + [
    sc("m1_war_cap_%d_%d_s%d" % (lg, il, sd), stance=4, tblocks=90, legal=lg, illegal=il, seed=sd)
    for (lg, il) in ((20, 10), (30, 2), (27, 1), (0, 0)) for sd in (2, 3, 9)] + [
    sc("m2_s%d" % sd, mode=2, nw=800001, gmoney=1000000, legal=3, illegal=1, seed=sd) for sd in (1, 2, 3, 4)] + [
    sc("m2_at_threshold", mode=2, nw=800000, gmoney=1000000, legal=3),
    sc("m2_cap_s3", mode=2, nw=900000, legal=25, illegal=5, seed=3),
    sc("m2_cap_s4", mode=2, nw=900000, legal=25, illegal=5, seed=4),
    sc("m3_nothing", mode=3, tblocks=120, nw=10 ** 8),
] + [sc("run_s%d" % sd, mode=0, running=1, lawyer=1, legal=2, illegal=2, seed=sd) for sd in range(1, 8)] + [
    sc("run_nolaw_s%d" % sd, mode=0, running=1, lawyer=0, legal=1, illegal=2, seed=sd) for sd in range(1, 8)] + [
    sc("weeks_s%d" % sd, mode=0, lweeks=3, legal=2, illegal=1, seed=sd) for sd in range(1, 8)] + [
    sc("all_s%d" % sd, mode=1, stance=3, tblocks=95, running=1, lawyer=1, lweeks=1, legal=4, illegal=2, seed=sd)
    for sd in range(1, 9)] + [
    sc("info_legal_r%d" % r, mode=0, lcount=3, legal=2, r29=r) for r in (0, 1, 2)] + [
    sc("info_illegal", mode=0, icount=1, illegal=0),
    sc("info_blocks", mode=0, tblocks=10, iblocks=9),
    sc("info_covered", mode=0, tblocks=10, iblocks=10, lcount=2, legal=2, icount=1, illegal=3),
    sc("info_in_subtree", mode=0, lcount=3, kids=(29,)),
    sc("info_other_child", mode=0, lcount=3, kids=(57,)),
    sc("dead_target", mode=1, flags=0x08000000, stance=2, tblocks=120, lcount=1),
    sc("dead_covered", mode=1, flags=0x10000000, stance=2, tblocks=0),
    sc("info_with_orders_r2", mode=1, stance=2, tblocks=120, iblocks=3, r29=2),
    sc("info_with_orders_r0", mode=1, stance=2, tblocks=120, iblocks=3, r29=0),
    sc("t0", t=0, mode=1, stance=2, tblocks=120, iblocks=120),
    sc("t3", t=3, mode=0, running=1, lawyer=1, seed=11),
]


def code(addr, bs):
    return [w(addr + i, b, 1) for i, b in enumerate(bs)]


def le(v):
    return list((v & 0xFFFFFFFF).to_bytes(4, "little"))


def sw_pos(kind, i):
    """business i of a list: legal (kind 0) at (10 + i, 40 + i), illegal at (100 + i, 140 - i)"""
    return (10 + i, 40 + i) if kind == 0 else (100 + i, 140 - i)


def bitgrid(addr, data_addr, nbits):
    """a BitGrid (+0 data, +0xC byte count) with the first nbits bits set (BitGrid_count counts bytes' bits)"""
    nbytes = 16
    out = [w(addr, data_addr, 4), w(addr + 4, 128, 4), w(addr + 8, 1, 4), w(addr + 0xC, nbytes, 4)]
    for k in range(nbytes):
        v = 0
        for b in range(8):
            if k * 8 + b < nbits:
                v |= 1 << b
        out.append(w(data_addr + k, v, 1))
    return out


def sw_spec():
    out = ["# generated by tools/handlers9case.py stopwinner"]
    for name, d in SW_CASES:
        t = d["t"]
        tg = TGANG + 0x1000 * t
        intel = SW_GANG + 0x5A4 + 0x94 * t
        out += ["case " + name, "func 73f0f0", "this %x" % NODE, "arg %x" % SW_LIST, "seed %x" % d["seed"]]
        out += [w(NODE, VT, 4), w(NODE + 4, 59, 4), w(NODE + 8, t, 4), w(NODE + 0x10, SW_GANG, 4),
                w(NODE + 0x14, TREE, 4), w(NODE + 0x1C, 1, 4), w(TREE + 4, SW_GANG, 4), w(TREE + 0x4C, NODE, 4),
                w(TREE + 0xC + 59, 1, 1), w(SW_GANG + 0x394 + 4 * 59, 1, 4), w(SW_GANG + 0xF8, 1, 1),
                w(0x7C0024, GAME, 4), w(BUMP, ORD, 4), w(NODE + 0x45, len(d["kids"]), 1)]
        for k, kt in enumerate(d["kids"]):
            a = NODE + 0x100 * (k + 1)
            out += [w(NODE + 0x48 + 4 * k, a, 4), w(a, VT, 4), w(a + 4, kt, 4), w(a + 8, t, 4),
                    w(a + 0x10, SW_GANG, 4), w(a + 0x14, TREE, 4), w(a + 0x18, NODE, 4), w(TREE + 0xC + kt, 1, 1)]
        out += [w(GAME + 0x25A8, d["mode"], 1), w(GAME + 0x25AC, d["gblocks"], 4), w(GAME + 0x25B0, d["gmoney"], 4)]
        if d["present"]:
            out.append(w(GAME + 0x1FC + 4 * t, tg, 4))
        out += [w(tg + 0x24, d["flags"], 4), w(tg + 0x4CB, d["running"], 1), w(tg + 0x4E8, d["lweeks"], 4),
                w(tg + 0x1E8, d["lcount"], 4), w(tg + 0x208, d["icount"], 4), w(SW_GANG + 0x4BB + t, d["stance"], 1)]
        out += bitgrid(tg + 0x54C, SW_DATA, d["tblocks"]) + bitgrid(intel + 4, SW_DATA + 0x100, d["iblocks"])
        if d["lawyer"]:
            out += [w(tg + 0x48C, SW_LAW, 4)] + code(SW_LAW + 4, [7, 9, 0x21, 0x43, 3, 5])
        for kind, (off, n) in enumerate(((0x34, d["legal"]), (0x14, d["illegal"]))):
            base = SW_LN + 0x1000 * kind
            for i in range(n):
                nd, biz = base + 0x10 * i, SW_BIZ + 0x1000 * kind + 0x10 * i
                x, y = sw_pos(kind, i)
                out += [w(nd, biz, 4), w(nd + 4, nd + 0x10 if i + 1 < n else 0, 4),
                        w(nd + 8, nd - 0x10 if i else 0, 4), w(biz + 4, x, 1), w(biz + 5, y, 1)]
            out += [w(intel + off, base if n else 0, 4), w(intel + off + 4, base + 0x10 * (n - 1) if n else 0, 4),
                    w(intel + off + 0xC, n, 4)]
        out += code(0x6751F0, [0xA1] + le(BUMP) + [0x83, 0x05] + le(BUMP) + [0x58, 0x8A, 0x54, 0x24, 0x04,
                    0x88, 0x50, 0x14, 0xC2, 0x04, 0x00])
        out += ["stub 4b9d60:4:0", "stub 6753b0:c:0", "stub 675a30:c:0", "stub 4124e0:8:0", "stub 412be0:4:0",
                "stub 4121d0:4:0", "stub 6dd2a0:0:%x" % d["nw"], "stub 6761b0:4:%x" % d["r29"],
                "hit 6751f0", "hitargs 6753b0 3", "hitargs 675a30 3", "hit 6761b0"]
        out += ["read %x 152" % NODE, "read %x 61" % (TREE + 0xC), "read %x %d" % (ORD, 0x58 * 64),
                "read %x %d" % (HEAP, HEAP_N), "end"]
    return "\n".join(out) + "\n"


def sw_golden(res, stdout):
    gold = []
    for name, d in SW_CASES:
        cc = res.get(name)
        if not cc or cc["ret"] is None:
            print("case %s failed" % name, file=sys.stderr)
            print(stdout[-4000:], file=sys.stderr)
            sys.exit(1)
        node, pres, ords, heap = cc["reads"]
        mem = {NODE: node}
        for k in range(0, HEAP_N - 0x98, 4):
            mem.setdefault(HEAP + k, heap[k:k + 0x98])
        for k, kt in enumerate(d["kids"]):
            mem[NODE + 0x100 * (k + 1)] = [0] * 4 + list(kt.to_bytes(4, "little")) + [d["t"], 0, 0, 0] + [0] * 0x8C

        def show(a):
            b = mem[a]
            kids = [u32(b, 0x48 + 4 * j) for j in range(b[0x45])]
            return "%d:%d(%s)" % (b[4], b[8], ",".join(show(x) if x in mem else "?%x" % x for x in kids))

        orders, k, info = [], 0, 0
        for h in cc["hits"]:
            a = int(h[0], 16)
            if a == 0x6751F0:
                o = ords[0x58 * k:0x58 * (k + 1)]
                k += 1
                kind = o[0x14]
                if kind == 26:
                    orders.append("K%s@%d" % (".".join(str(x) for x in o[0x18:0x1E]), int(u32(o, 0x20) == SW_LAW)))
                else:
                    orders.append("%d@%d.%d" % (kind, u32(o, 0x18) & 0xFFFF, u32(o, 0x18) >> 16))
            elif a == 0x6753B0:
                args = h[h.index("args") + 1:]
                orders.append("B%d" % int(args[1], 16))
            elif a == 0x675A30:
                args = h[h.index("args") + 1:]
                orders.append("P%d" % int(args[2], 16))
            elif a == 0x6761B0:
                info += 1
        present = ",".join(str(i) for i, v in enumerate(pres) if v) or "-"
        keys = ("t", "present", "flags", "mode", "gblocks", "gmoney", "stance", "tblocks", "nw", "running", "lawyer",
                "lweeks", "lcount", "icount", "legal", "illegal", "iblocks", "seed", "r29")
        inp = " ".join("%s=%d" % (key, d[key]) for key in keys)
        gold.append("%s %s kids=%s | result=%d exp=%d prio=%d draws=%d info=%d tree=%s present=%s orders=%s" % (
            name, inp, ",".join(map(str, d["kids"])) or "-", cc["ret"], node[0x44], i32(node, 0x40), cc["draws"],
            info, show(NODE), present, ",".join(orders) or "-"))
    return gold


# ---------------------------------------------------------------------------------------------------------------
# Assets (41): a fabricated Assets node run through GangTreeNode_expand 0x6773F0; the children 18 / 1 / 43 and the
# five upkeep steps 0x4B4AE0 / 0x4B4D40 / 0x4B5AF0 / 0x4B5DA0 / 0x4B4500 (returns `racket`) stubbed, Gang_wage_bill
# 0x6D3B20 stubbed (`wage`); 0x6751F0 a bump allocator, OrderList_add_unique stubbed; the reporter / religious lists
# (game +0x44 / +0x04), Actor_hostility, the grid steps (BitGrid_scale_from / clear / 0x413020 / and / count) real;
# the people's vt +0x64 (price) = a 6-byte routine `mov eax,[ecx+0x30]; ret 4` written over handler 20 (0x6918B0).
# Golden line: NAME <inputs> | result exp tree=<type:d8(children)> present allow ran orders=<17@pos6@person@price>

AS_GANG, AS_GDATA, AS_PERS, AS_PVT, AS_LN = 0x20100000, 0x20400000, 0x20600000, 0x20500000, 0x20540000
GETPRICE = 0x6918B0
AS_HANDLER = {18: 0x694DE0, 1: 0x695CE0, 43: 0x4B6320}
# person: (list 'r' reporters +0x44 / 'g' religious +0x04 / 'b' both, type, hostility to gang 1, price, x, y)
AS_BASE = dict(tree=None, res=None, racket=1, wage=0, illegal=0, legal=0, temper=0, allow=3000,
               blocks=((20, 16), (21, 16), (20, 17)), people=())
REP = ("r", 0x23, 200, 500, 102, 82)


def ac(name, **kw):
    d = dict(AS_BASE)
    d.update(kw)
    d["tree"] = d["tree"] or N(41)
    d["res"] = d["res"] or {}
    return (name, d)


AS_CASES = [
    ac("idle"),
    ac("protection_done", res={18: 2}),
    ac("protection_fail", res={18: 0}),
    ac("wage_gm", wage=0x1234, illegal=0x10, legal=0x20),
    ac("wage_gm_done", wage=0x1234, illegal=0x10, legal=0x20, res={1: 2}),
    ac("wage_gm_fail", wage=0x1234, illegal=0x10, legal=0x20, res={1: 0}),
    ac("wage_ga7_bytes", wage=0x10100, illegal=0x80, legal=0x80),
    ac("wage_gm_in_tree", wage=0x1234, tree=N(41, 0, 1, [N(1, d8=5000)])),
    ac("wage_big_in_tree", wage=900, tree=N(41, 0, 1, [N(18, kids=[N(1, d8=5000)])])),
    ac("rep_bribe", people=(REP,)),
    ac("rep_no_racket", racket=0, people=(REP,)),
    ac("rep_neg_racket", racket=-3, people=(REP,)),
    ac("rep_hostility_160", people=(("r", 0x23, 160, 500, 102, 82),)),
    ac("rep_hostility_161", people=(("r", 0x23, 161, 500, 102, 82),)),
    ac("rep_temper1", temper=1, people=(("r", 0x23, 200, 500, 102, 82),)),
    ac("rep_temper2", temper=2, people=(("r", 0x23, 200, 500, 102, 82),)),
    ac("rep_far", people=(("r", 0x23, 200, 500, 20, 20),)),
    ac("rep_edge_r50", people=(("r", 0x23, 200, 500, 50, 82),)),
    ac("rep_edge_r51", people=(("r", 0x23, 200, 500, 49, 82),)),
    ac("rel_r25", people=(("g", 0x18, 200, 700, 125, 82),)),
    ac("rel_r25_far", people=(("g", 0x18, 200, 700, 126, 82),)),
    ac("rel_wrong_type", people=(("g", 0x17, 250, 700, 102, 82),)),
    ac("rep_list_other_type", people=(("r", 0x18, 250, 700, 102, 82),)),
    ac("best_of_two", people=(("r", 0x23, 200, 500, 60, 82), ("g", 0x18, 220, 400, 102, 82))),
    ac("tie_first", people=(("r", 0x23, 200, 500, 102, 82), ("r", 0x23, 255, 100, 103, 83))),
    ac("both_lists_once", people=(("b", 0x18, 200, 300, 102, 82),)),
    ac("price_eq_allow", allow=500, people=(REP,)),
    ac("price_gm_kept", allow=400, people=(REP,), wage=0x55),
    ac("price_gm_done", allow=400, people=(REP,), wage=0x55, res={1: 2}),
    ac("price_gm_fail", allow=400, people=(REP,), wage=0x55, res={1: 0}),
    ac("bribe_and_wage", people=(REP,), wage=0x77),
    ac("no_territory", blocks=(), people=(REP,)),
    ac("corner", blocks=((0, 0),), people=(("r", 0x23, 200, 500, 2, 3),)),
    ac("negative_place", blocks=((0, 0),), people=(("r", 0x23, 200, 500, -30, -40),)),
]


def as_pos(x, y):
    return list((x & 0xFFFF).to_bytes(2, "little")) + list((y & 0xFFFF).to_bytes(2, "little")) + [3, 4]


def as_spec():
    out = ["# generated by tools/handlers9case.py assets"]
    for name, d in AS_CASES:
        lines, root, nodes = build(d["tree"], AS_GANG)
        out += ["case " + name, "func 6773f0", "this %x" % root, "arg %x" % 0x20F10000, "seed 1"] + lines
        out += [w(0x7C0024, GAME, 4), w(AS_GANG + 0xF8, 1, 1), w(AS_GANG + 0x4BA, d["temper"], 1),
                w(AS_GANG + 0x518, d["allow"], 4), w(AS_GANG + 0x4F0, d["legal"], 4),
                w(AS_GANG + 0x4F4, d["illegal"], 4), w(BUMP, ORD, 4),
                w(AS_GANG + 0x54C, AS_GDATA, 4), w(AS_GANG + 0x550, 40, 4), w(AS_GANG + 0x554, 32, 4),
                w(AS_GANG + 0x558, 160, 4), w(AS_PVT + 0x64, GETPRICE, 4)]
        out += code(GETPRICE, [0x8B, 0x41, 0x30, 0xC2, 0x04, 0x00])
        for (bx, by) in d["blocks"]:
            i = by * 40 + bx
            out.append(w(AS_GDATA + (i >> 3), 0, 1))
        bytes_ = {}
        for (bx, by) in d["blocks"]:
            i = by * 40 + bx
            bytes_[i >> 3] = bytes_.get(i >> 3, 0) | (0x80 >> (i & 7))
        out += [w(AS_GDATA + k, v, 1) for k, v in bytes_.items()]
        lists = {"r": [], "g": []}
        for k, (lst, t, host, price, x, y) in enumerate(d["people"]):
            p = AS_PERS + 0x100 * k
            out += [w(p, AS_PVT, 4), w(p + 0xA, t, 1), w(p + 0x18 + 1, host, 1), w(p + 0x30, price, 4)]
            out += code(p + 0x70, as_pos(x, y)) + code(p + 0xCC, as_pos(x, y))
            for key in ("r", "g"):
                if lst in (key, "b"):
                    lists[key].append(p)
        for key, (head, cnt) in (("r", (0x44, 0x50)), ("g", (0x04, 0x10))):
            objs = lists[key]
            base = AS_LN + (0x1000 if key == "g" else 0)
            for i, p in enumerate(objs):
                nd = base + 0x10 * i
                out += [w(nd, p, 4), w(nd + 4, nd + 0x10 if i + 1 < len(objs) else 0, 4),
                        w(nd + 8, nd - 0x10 if i else 0, 4)]
            out += [w(GAME + head, base if objs else 0, 4), w(GAME + head + 4, base + 0x10 * (len(objs) - 1) if objs else 0, 4),
                    w(GAME + cnt, len(objs), 4)]
        out += code(0x6751F0, [0xA1] + le(BUMP) + [0x83, 0x05] + le(BUMP) + [0x58, 0x8A, 0x54, 0x24, 0x04,
                    0x88, 0x50, 0x14, 0xC2, 0x04, 0x00])
        out += ["stub 4b9d60:4:0", "stub 4b4ae0:4:0", "stub 4b4d40:4:0", "stub 4b5af0:4:0", "stub 4b5da0:4:0",
                "stub 4b4500:4:%x" % (d["racket"] & 0xFFFFFFFF), "stub 6d3b20:0:%x" % d["wage"]]
        for t, addr in AS_HANDLER.items():
            out.append("stub %x:4:%x" % (addr, d["res"].get(t, 1)))
            out.append("hit %x" % addr)
        for a in nodes:
            out.append("read %x 152" % a)
        out += ["read %x 61" % (TREE + 0xC), "read %x 4" % (AS_GANG + 0x518), "read %x %d" % (ORD, 0x58 * 4),
                "read %x %d" % (HEAP, HEAP_N), "end"]
    return "\n".join(out) + "\n"


def as_golden(res, stdout):
    addr_type = {v: k for k, v in AS_HANDLER.items()}
    gold = []
    for name, d in AS_CASES:
        cc = res.get(name)
        if not cc or cc["ret"] is None:
            print("case %s failed" % name, file=sys.stderr)
            print(stdout[-4000:], file=sys.stderr)
            sys.exit(1)
        if cc["draws"]:
            print("case %s: %d draws (expected none)" % (name, cc["draws"]), file=sys.stderr)
        _, root, nodes = build(d["tree"], AS_GANG)
        reads = cc["reads"]
        k = len(nodes)
        mem = tree_mem(reads[:k], nodes, reads[-1])
        pres, allow, ords = reads[k], reads[k + 1], reads[k + 2]

        def show(a):
            b = mem[a]
            kids = [u32(b, 0x48 + 4 * j) for j in range(b[0x45])]
            return "%d:%d:%d(%s)" % (b[4], b[0x44], u32(b, 8), ",".join(show(x) if x in mem else "?%x" % x for x in kids))

        orders = []
        for j in range(4):
            o = ords[0x58 * j:0x58 * (j + 1)]
            if o[0x14]:
                p = u32(o, 0x20)
                orders.append("%d@%s@%d@%d" % (o[0x14], ".".join(str(x) for x in o[0x18:0x1E]), (p - AS_PERS) // 0x100,
                                               i32(o, 0x24)))
        present = ",".join(str(i) for i, v in enumerate(pres) if v) or "-"
        ran = ",".join(str(addr_type[int(h[0], 16)]) for h in cc["hits"]) or "-"
        people = ";".join("%s.%d.%d.%d.%d.%d" % p for p in d["people"]) or "-"
        blocks = ";".join("%d.%d" % b for b in d["blocks"]) or "-"
        resl = ",".join("%d=%d" % kv for kv in sorted(d["res"].items())) or "-"
        gold.append(("%s in=%s res=%s racket=%d wage=%d illegal=%d legal=%d temper=%d allow=%d blocks=%s people=%s | "
                     "result=%d tree=%s present=%s allow=%d ran=%s orders=%s") % (
            name, spec_of(d["tree"]), resl, d["racket"], d["wage"], d["illegal"], d["legal"], d["temper"], d["allow"],
            blocks, people, cc["ret"], show(root), present, i32(allow, 0), ran, ",".join(orders) or "-"))
    return gold


# ---------------------------------------------------------------------------------------------------------------
# Assets' HQ safety step 0x4B5DA0, called directly (ECX = node, arg = list). Kind-2 tiles are fabricated objects
# whose vtable slots +0x20 (kind +0x10), +0x88 (flag word +0x14), +0xC8 (state +0x18), +0x90(g) (known byte
# +0x1C + g) are small routines written over the dead Attack Buildings handler 0x73A8A0; Map_tile_at 0x664D50 is
# overwritten by a table lookup on x; 0x6DBC70 (move HQ) / 0x6DBC40 (move hideaway) and the New HQ handler
# 0x4B6320 stubbed. Golden line: NAME <inputs> | draws=D tree=<children> present moves=hq:<i|->,hide:<i|->
# Tiles: "kind.business.flags.state.knownmask"; hq / hide: a tile or '-' (none) or '=' (hideaway = the HQ tile).

HQ_TILES, HQ_TABLE, HQ_FVT, HQ_LN, HQ_CODE = 0x20300000, 0x20380000, 0x20390000, 0x203A0000, 0x73A8A0


def hq(name, hq_t="2.10.0.0.0", hide="-", lst=(), kids=(), seed=1, r43=1, me=1):
    return (name, dict(hq=hq_t, hide=hide, lst=list(lst), kids=list(kids), seed=seed, r43=r43, me=me))


def _rng_hits(n_wanted, mod, hit):
    """seeds whose first rand() % mod == 0 (hit) or != 0"""
    out, s = [], 1
    while len(out) < n_wanted:
        v = ((s * 214013 + 2531011) & 0xFFFFFFFF) >> 16 & 0x7FFF
        if (v % mod == 0) == hit:
            out.append(s)
        s += 1
    return out


HIT20 = _rng_hits(2, 20, True)
MISS20 = _rng_hits(2, 20, False)
C10 = "2.10.0.0.0"
HQ_CASES = [
    hq("ok"),
    hq("not_kind2", hq_t="3.10.32.1.4"),
    hq("no_tile", hq_t="-"),
    hq("flag20_move", hq_t="2.10.32.0.0", lst=("2.9.0.0.0", "2.10.32.0.0", C10, C10)),
    hq("state_move", hq_t="2.10.0.3.0", lst=("2.10.0.1.0", C10)),
    hq("flag20_none", hq_t="2.10.32.0.0", lst=("2.9.0.0.0",)),
    hq("flag20_none_r0", hq_t="2.10.32.0.0", r43=0),
    hq("flag20_none_r2", hq_t="2.10.32.0.0", r43=2),
    hq("flag20_new_in_subtree", hq_t="2.10.32.0.0", kids=(43,)),
    hq("flag20_movehq_in_subtree", hq_t="2.10.32.0.0", kids=(42,), lst=(C10,)),
    hq("known_self_only", hq_t="2.10.0.0.2", lst=(C10,)),
] + [hq("known_hit_s%d" % s, hq_t="2.10.0.0.4", lst=(C10,), seed=s) for s in HIT20] + [
    hq("known_miss_s%d" % s, hq_t="2.10.0.0.4", lst=(C10,), seed=s) for s in MISS20] + [
    hq("flag_and_known", hq_t="2.10.32.0.9", lst=(C10,)),
    hq("hide_ok", hide="2.10.0.0.0"),
    hq("hide_flag_move", hide="2.10.32.0.0", lst=("2.10.0.2.0", C10)),
    hq("hide_flag_hq_known", hq_t="2.10.0.0.8", hide="2.10.32.0.0", lst=(C10,), seed=MISS20[0]),
    hq("hide_same_tile", hq_t="2.10.32.0.0", hide="=", lst=(C10,)),
    hq("hide_guard", hide="2.10.32.0.0", kids=(44,), lst=(C10,)),
    hq("hide_none_new", hide="2.10.0.5.0", lst=("2.4.0.0.0",)),
    hq("both_none_new_once", hq_t="2.10.32.0.0", hide="2.10.0.5.0"),
    hq("both_none_r0", hq_t="2.10.32.0.0", hide="2.10.0.5.0", r43=0),
    hq("hide_known_hit", hide="2.10.0.0.1", lst=(C10,), seed=HIT20[0]),
    hq("both_known_hits", hq_t="2.10.0.0.1", hide="2.10.0.0.8", lst=(C10,), seed=HIT20[1]),
    hq("hq_not_kind2_hide_flag", hq_t="1.10.0.0.0", hide="2.10.32.0.0", lst=(C10,)),
    hq("me0_known_by_1", hq_t="2.10.0.0.2", lst=(C10,), seed=HIT20[0], me=0),
]


def hq_tile(spec):
    k, b, f, s, m = (int(x) for x in spec.split("."))
    return k, b, f, s, m


def hq_spec():
    out = ["# generated by tools/handlers9case.py hq"]
    for name, d in HQ_CASES:
        out += ["case " + name, "func 4b5da0", "this %x" % NODE, "arg %x" % 0x20F10000, "seed %x" % d["seed"]]
        out += [w(NODE, VT, 4), w(NODE + 4, 41, 4), w(NODE + 0x10, AS_GANG, 4), w(NODE + 0x14, TREE, 4),
                w(NODE + 0x1C, 1, 4), w(TREE + 4, AS_GANG, 4), w(TREE + 0x4C, NODE, 4), w(TREE + 0xC + 41, 1, 1),
                w(AS_GANG + 0xF8, d["me"], 1), w(0x7C0024, GAME, 4), w(NODE + 0x45, len(d["kids"]), 1),
                w(AS_GANG + 0x2D0, 3, 2), w(AS_GANG + 0x2D2, 7, 2), w(AS_GANG + 0x2D6, 5, 2), w(AS_GANG + 0x2D8, 7, 2)]
        for k, kt in enumerate(d["kids"]):
            a = NODE + 0x100 * (k + 1)
            out += [w(NODE + 0x48 + 4 * k, a, 4), w(a, VT, 4), w(a + 4, kt, 4), w(a + 0x10, AS_GANG, 4),
                    w(a + 0x14, TREE, 4), w(a + 0x18, NODE, 4), w(TREE + 0xC + kt, 1, 1)]
        out += code(HQ_CODE, [0x8A, 0x41, 0x10, 0xC3, 0x8B, 0x41, 0x14, 0xC3, 0x8A, 0x41, 0x18, 0xC3,
                              0x8B, 0x44, 0x24, 0x04, 0x0F, 0xB6, 0x44, 0x01, 0x1C, 0xC2, 0x04, 0x00])
        out += [w(HQ_FVT + 0x20, HQ_CODE, 4), w(HQ_FVT + 0x88, HQ_CODE + 4, 4), w(HQ_FVT + 0xC8, HQ_CODE + 8, 4),
                w(HQ_FVT + 0x90, HQ_CODE + 12, 4)]
        out += code(0x664D50, [0x8B, 0x44, 0x24, 0x04, 0x8B, 0x04, 0x85] + le(HQ_TABLE) + [0xC2, 0x08, 0x00])

        def put(a, spec):
            k, b, f, s, m = hq_tile(spec)
            return [w(a, HQ_FVT, 4), w(a + 0x10, k, 1), w(a + 0x14, f, 4), w(a + 0x18, s, 1), w(a + 0x54, b, 1)] + [
                w(a + 0x1C + g, (m >> g) & 1, 1) for g in range(4)]

        hq_a, hide_a = HQ_TILES, HQ_TILES + 0x100
        if d["hq"] != "-":
            out += put(hq_a, d["hq"]) + [w(HQ_TABLE + 4 * 3, hq_a, 4)]
        if d["hide"] == "=":
            out.append(w(HQ_TABLE + 4 * 5, hq_a, 4))
        elif d["hide"] != "-":
            out += put(hide_a, d["hide"]) + [w(HQ_TABLE + 4 * 5, hide_a, 4)]
        n = len(d["lst"])
        for i, spec in enumerate(d["lst"]):
            a, nd = HQ_TILES + 0x1000 + 0x100 * i, HQ_LN + 0x10 * i
            out += put(a, spec) + [w(nd, a, 4), w(nd + 4, nd + 0x10 if i + 1 < n else 0, 4),
                                   w(nd + 8, nd - 0x10 if i else 0, 4)]
        out += [w(AS_GANG + 0x1FC, HQ_LN if n else 0, 4), w(AS_GANG + 0x200, HQ_LN + 0x10 * (n - 1) if n else 0, 4),
                w(AS_GANG + 0x208, n, 4)]
        out += ["stub 6dbc70:4:0", "stub 6dbc40:4:0", "stub 4b6320:4:%x" % d["r43"], "hitargs 6dbc70 1",
                "hitargs 6dbc40 1", "hit 4b6320", "read %x 152" % NODE, "read %x 61" % (TREE + 0xC),
                "read %x %d" % (HEAP, HEAP_N), "end"]
    return "\n".join(out) + "\n"


def hq_golden(res, stdout):
    gold = []
    for name, d in HQ_CASES:
        cc = res.get(name)
        if not cc or cc["ret"] is None:
            print("case %s failed" % name, file=sys.stderr)
            print(stdout[-4000:], file=sys.stderr)
            sys.exit(1)
        node, pres, heap = cc["reads"]
        mem = {NODE: node}
        for k in range(0, HEAP_N - 0x98, 4):
            mem.setdefault(HEAP + k, heap[k:k + 0x98])
        for k, kt in enumerate(d["kids"]):
            mem[NODE + 0x100 * (k + 1)] = [0] * 4 + list(kt.to_bytes(4, "little")) + [0] * 0x90
        kids = [u32(node, 0x48 + 4 * j) for j in range(node[0x45])]
        tree = ",".join(str(mem[a][4]) if a in mem else "?" for a in kids) or "-"
        moves = {"6dbc70": "-", "6dbc40": "-"}
        for h in cc["hits"]:
            if h[0] in moves:
                arg = int(h[h.index("args") + 1], 16)
                moves[h[0]] = str((arg - HQ_TILES - 0x1000) // 0x100)
        present = ",".join(str(i) for i, v in enumerate(pres) if v) or "-"
        gold.append("%s hq=%s hide=%s lst=%s kids=%s seed=%d r43=%d me=%d | draws=%d rerun=%d tree=%s present=%s moves=hq:%s,hide:%s" % (
            name, d["hq"], d["hide"], ";".join(d["lst"]) or "-", ",".join(map(str, d["kids"])) or "-", d["seed"],
            d["r43"], d["me"], cc["draws"], node[0x46], tree, present, moves["6dbc70"], moves["6dbc40"]))
    return gold



# ---------------------------------------------------------------------------------------------------------------
# Election_block_filter 0x4BC9C0 (helper aihandlers9b): a fabricated 8 x 6 block map ([game +0] = the block pointer
# array 0x20802000,
# blocks 0x20800000 + 0x80 i with type +0x64), tram avenues at game +0x320 / +0x430 + 0x44 i, river table at
# game +0x1398; the argument (stack, not ECX) = a full BitGrid (0x20900000, data 0x20900100). Golden line: NAME types=.. av=.. river=..
# out=<hex bytes of the grid after the call>.

FB_W, FB_H, FB_BLK, FB_GRID = 8, 6, 0x20800000, 0x20900000
FB_CASES = [
    ("plain", dict(types=[1] * 48, av=[(9, 9)] * 4, river=[(0xFE, 0)] * 8)),
    ("type0_parks", dict(types=[0, 0x19, 0x21, 0x22, 0x3E, 0x43, 0x44, 0x18] + [5] * 40, av=[(9, 9)] * 4,
                         river=[(0xFE, 0)] * 8)),
    ("avenues", dict(types=[1] * 48, av=[(1, 2), (6, 4), (9, 9), (0, 0)], river=[(0xFE, 0)] * 8)),
    ("river_flat", dict(types=[1] * 48, av=[(9, 9)] * 4, river=[(3 << 1, 0)] * 8)),
    ("river_down", dict(types=[1] * 48, av=[(9, 9)] * 4,
                        river=[(1 << 1, 0), (1, 2), (0, 0), (1, 1), (1, 0), (0, 5), (1, -1), (1, -2)])),
    ("river_up_edge", dict(types=[1] * 48, av=[(9, 9)] * 4,
                           river=[(5 << 1 | 1, -3), (1, -2), (0, 0), (1, 1), (1, 1), (1, 1), (1, 1), (1, 1)])),
    ("river_off", dict(types=[1] * 48, av=[(9, 9)] * 4, river=[(6 << 1, 0), (1, -2)] + [(0, 0)] * 6)),
    ("mixed", dict(types=[(7 * i) % 0x45 for i in range(48)], av=[(3, 1), (3, 5), (7, 0), (9, 9)],
                   river=[(2 << 1 | 1, 1), (1, 1), (0, 0), (1, -1), (0, 0), (1, 2), (0, 0), (1, -1)])),
]


def fb_spec():
    out = []
    for name, d in FB_CASES:
        out += ["case " + name, "func 4bc9c0", "arg %x" % FB_GRID, w(0x7C0024, GAME, 4),
                w(GAME + 0x2C8, FB_W, 4), w(GAME + 0x2CC, FB_H, 4)]
        for i, t in enumerate(d["types"]):
            out += [w(FB_BLK + 0x2000 + 4 * i, FB_BLK + 0x80 * i, 4), w(FB_BLK + 0x80 * i + 0x64, t, 4)]
        out.append(w(GAME, FB_BLK + 0x2000, 4))
        for i, (c, r) in enumerate(d["av"]):
            out += [w(GAME + 0x320 + 0x44 * i, c, 4), w(GAME + 0x430 + 0x44 * i, r, 4)]
        for i, (v, st) in enumerate(d["river"]):
            out += [w(GAME + 0x1398 + 8 * i, v, 4), w(GAME + 0x139C + 8 * i, st, 1)]
        out += [w(FB_GRID, FB_GRID + 0x100, 4), w(FB_GRID + 4, FB_W, 4), w(FB_GRID + 8, FB_H, 4),
                w(FB_GRID + 0xC, FB_W * FB_H // 8, 4)]
        out += [w(FB_GRID + 0x100 + k, 0xFF, 1) for k in range(FB_W * FB_H // 8)]
        out += ["read %x %d" % (FB_GRID + 0x100, FB_W * FB_H // 8), "end"]
    return "\n".join(out) + "\n"


def fb_golden(res, stdout):
    gold = []
    for name, d in FB_CASES:
        r = res.get(name)
        if not r or not r["reads"]:
            raise SystemExit("case %s failed:\n%s" % (name, stdout[-3000:]))
        gold.append("%s types=%s av=%s river=%s out=%s" % (
            name, ",".join("%x" % t for t in d["types"]), ",".join("%d:%d" % a for a in d["av"]),
            ",".join("%x:%d" % rv for rv in d["river"]), "".join("%02x" % b for b in r["reads"][0])))
    return gold


# ---------------------------------------------------------------------------------------------------------------
# Assets' lawyer upkeep 0x4B4AE0 (helper aihandlers9c), called directly (ECX = node, arg = list). Gang 1 with the
# territory of the Assets part; the police object (game +0x29C) with its list +0x138 of fabricated policemen (pos
# +4 / +6, hostility +0x18 + g); the lawyer (+0x48C, +0x84 = gang 1) with its bribe list +0xCC (0x0C-byte entries,
# +4 = the person); real Actor_hostility, Lawyer_cancel_bribe 0x75D6E0, Actor_change_hostility 0x5A2B10 (person
# vt +0x6C), 0x51B390; free_wrapper stubbed. Golden line: NAME <inputs> | left=<entry indices kept> host=<persons'
# hostility to gang 1> pay=<persons' +0x90>
# police: (x, y, hostility); persons: (x, y, hostility, +0x90); bribes: person index per entry (None: no lawyer)

LW_POL, LW_PN, LW_LAW, LW_ENT, LW_LN, LW_PERS, LW_PVT = (0x20A00000, 0x20A80000, 0x20B00000, 0x20B10000, 0x20B20000,
                                                       0x20B40000, 0x20B80000)
LW_BASE = dict(blocks=((20, 16), (21, 16), (20, 17)), police=(), persons=(), bribes=(), me=1)


def lw(name, **kw):
    d = dict(LW_BASE)
    d.update(kw)
    return (name, d)


LW_CASES = [
    lw("no_lawyer", bribes=None, persons=((10, 10, 100, 2),)),
    lw("no_bribes"),
    lw("outside", persons=((10, 10, 100, 2),), bribes=(0,)),
    lw("inside_80", persons=((102, 82, 0x80, 2),), bribes=(0,)),
    lw("inside_81", persons=((102, 82, 0x81, 2),), bribes=(0,)),
    lw("inside_low", persons=((102, 82, 10, 2),), bribes=(0,)),
    lw("avg_keep", police=((101, 81, 200), (104, 84, 100)), persons=((102, 82, 150, 2),), bribes=(0,)),
    lw("avg_cancel", police=((101, 81, 200), (104, 84, 100)), persons=((102, 82, 151, 2),), bribes=(0,)),
    lw("police_block_out", police=((101, 81, 200), (108, 88, 100)), persons=((102, 82, 151, 2),), bribes=(0,)),
    lw("avg_trunc", police=((101, 81, 200), (104, 84, 101)), persons=((102, 82, 150, 2), (103, 83, 151, 6)),
       bribes=(0, 1)),
    lw("police_outside", police=((10, 10, 250), (101, 81, 140)), persons=((102, 82, 150, 2),), bribes=(0,)),
    lw("mix", police=((101, 81, 140),), persons=((102, 82, 150, 0xF), (10, 10, 20, 2), (103, 83, 120, 2),
                                                  (104, 87, 200, 3)), bribes=(0, 1, 2, 3)),
    lw("clamp", persons=((10, 10, 100, 2), (11, 10, 50, 2)), bribes=(0, 1)),
    lw("same_twice", persons=((102, 82, 0x81, 2),), bribes=(0, 0)),
    lw("same_twice_out", persons=((10, 10, 30, 2), (102, 82, 60, 2)), bribes=(1, 0, 1)),
    lw("edge_blocks", persons=((99, 80, 16, 2), (100, 79, 16, 2), (110, 80, 16, 2), (104, 89, 16, 2),
                               (105, 89, 16, 2), (109, 80, 16, 2)), bribes=(0, 1, 2, 3, 4, 5)),
    lw("negative_pos", blocks=((0, 16),), persons=((-4, 82, 0x10, 2), (-5, 82, 0x10, 2)), bribes=(0, 1)),
    lw("off_map", blocks=((39, 31),), persons=((199, 159, 0x10, 2), (200, 159, 0x10, 2), (199, 160, 0x10, 2)),
       bribes=(0, 1, 2)),
    lw("me0", me=0, persons=((102, 82, 0x90, 1), (10, 10, 3, 1)), bribes=(0, 1)),
]


def lw_spec():
    out = ["# generated by tools/handlers9case.py lawyer"]
    for name, d in LW_CASES:
        me = d["me"]
        out += ["case " + name, "func 4b4ae0", "this %x" % NODE, "arg %x" % 0x20F10000, "seed 1",
                w(NODE, VT, 4), w(NODE + 4, 41, 4), w(NODE + 0x10, AS_GANG, 4), w(0x7C0024, GAME, 4),
                w(AS_GANG + 0xF8, me, 1), w(AS_GANG + 0x54C, AS_GDATA, 4), w(AS_GANG + 0x550, 40, 4),
                w(AS_GANG + 0x554, 32, 4), w(AS_GANG + 0x558, 160, 4), w(GAME + 0x29C, LW_POL, 4)]
        bytes_ = {}
        for (bx, by) in d["blocks"]:
            i = by * 40 + bx
            bytes_[i >> 3] = bytes_.get(i >> 3, 0) | (0x80 >> (i & 7))
        out += [w(AS_GDATA + k, v, 1) for k, v in bytes_.items()]
        pol = d["police"]
        for k, (x, y, h) in enumerate(pol):
            p, nd = LW_POL + 0x1000 + 0x100 * k, LW_PN + 0x10 * k
            out += [w(p + 0xA, 0x12, 1), w(p + 4, x, 2), w(p + 6, y, 2), w(p + 0x18 + me, h, 1),
                    w(nd, p, 4), w(nd + 4, nd + 0x10 if k + 1 < len(pol) else 0, 4), w(nd + 8, nd - 0x10 if k else 0, 4)]
        out += [w(LW_POL + 0x138, LW_PN if pol else 0, 4), w(LW_POL + 0x13C, LW_PN + 0x10 * (len(pol) - 1) if pol else 0, 4),
                w(LW_POL + 0x144, len(pol), 4)]
        for k, (x, y, h, b90) in enumerate(d["persons"]):
            p = LW_PERS + 0x100 * k
            out += [w(p, LW_PVT, 4), w(p + 0xA, 0x11, 1), w(p + 4, x, 2), w(p + 6, y, 2), w(p + 0x18 + me, h, 1),
                    w(p + 0x90, b90, 4)]
        out.append(w(LW_PVT + 0x6C, 0x5A2B10, 4))
        br = d["bribes"]
        if br is not None:
            out += [w(AS_GANG + 0x48C, LW_LAW, 4), w(LW_LAW + 0x84, me, 4)]
            for j, k in enumerate(br):
                e, nd = LW_ENT + 0x10 * j, LW_LN + 0x10 * j
                out += [w(e, 0x100 + j, 4), w(e + 4, LW_PERS + 0x100 * k, 4), w(e + 8, 0x200 + j, 4),
                        w(nd, e, 4), w(nd + 4, nd + 0x10 if j + 1 < len(br) else 0, 4), w(nd + 8, nd - 0x10 if j else 0, 4)]
            out += [w(LW_LAW + 0xCC, LW_LN if br else 0, 4), w(LW_LAW + 0xD0, LW_LN + 0x10 * (len(br) - 1) if br else 0, 4),
                    w(LW_LAW + 0xD8, len(br), 4)]
        out += ["stub 76a250:0:0", "list %x 64" % (LW_LAW + 0xCC)]
        for k in range(len(d["persons"])):
            out.append("read %x 4" % (LW_PERS + 0x100 * k + 0x18))
            out.append("read %x 4" % (LW_PERS + 0x100 * k + 0x90))
        out += ["read %x 4" % (LW_LAW + 0xD8), "end"]
    return "\n".join(out) + "\n"

def lw_golden(res, stdout):
    gold = []
    for name, d in LW_CASES:
        cc = res.get(name)
        if not cc or cc["ret"] is None:
            print("case %s failed" % name, file=sys.stderr)
            print(stdout[-4000:], file=sys.stderr)
            sys.exit(1)
        left = [(e - LW_ENT) // 0x10 for e in cc["lists"][0]] if cc["lists"] else []
        r = cc["reads"]
        host = [r[2 * k][d["me"]] for k in range(len(d["persons"]))]
        pay = [u32(r[2 * k + 1], 0) for k in range(len(d["persons"]))]
        cnt = u32(r[-1], 0)
        if d["bribes"] is not None and cnt != len(left):
            print("case %s: count %d != %d" % (name, cnt, len(left)), file=sys.stderr)
        gold.append("%s me=%d blocks=%s police=%s persons=%s bribes=%s | left=%s host=%s pay=%s" % (
            name, d["me"], ";".join("%d.%d" % b for b in d["blocks"]) or "-",
            ";".join("%d.%d.%d" % p for p in d["police"]) or "-",
            ";".join("%d.%d.%d.%d" % p for p in d["persons"]) or "-",
            "none" if d["bribes"] is None else (",".join(map(str, d["bribes"])) or "-"),
            ",".join(map(str, left)) or "-", ",".join(map(str, host)) or "-", ",".join("%x" % v for v in pay) or "-"))
    return gold



# ---------------------------------------------------------------------------------------------------------------
# Assets' run-businesses step 0x4B5AF0 (helper aihandlers9c), called directly (ECX = node, arg = list). Gang lists
# +0x1DC (legal) / +0x1FC (kind 2) of fabricated tiles: pos bytes +4 / +5, flag word +0x14 (vt +0x88; 0x100 =
# open), controller +0x2C (vt +0xA8), profit +0x30 (legal: vt +0x154, a short; kind 2: 0x6EC840 overwritten by
# `mov eax,[ecx+0x30]`), business type +0x54 (kind 2); close / open (legal vt +0x120 / +0x124, kind 2 0x6ED950 /
# 0x6ED9B0) overwritten / pointed at routines that set byte +0x34 / +0x35. Scratch code over the dead handler 27.
# Golden line: NAME legal=<x.y.profit.flags.ctrl> k2=<x.y.profit.flags.ctrl.type> | closed=<L0,K1..> opened=<..>
# orders=<x.y,..>   (ctrl: g = our gang, o = another object, 0 = none)

RB_TILES, RB_LN, RB_FVT, RB_CODE, RB_OTHER = 0x20300000, 0x203A0000, 0x20390000, 0x73A8A0, 0x20C00000
RB_CASES = [
    ("empty", (), ()),
    ("legal_loss_open", ((10, 40, -5, 0x100, "g"),), ()),
    ("legal_loss_closed", ((10, 40, -5, 0, "g"),), ()),
    ("legal_zero_closed", ((10, 40, 0, 0, "o"),), ()),
    ("legal_open_gang", ((10, 40, 7, 0x100, "g"),), ()),
    ("legal_open_other", ((10, 40, 7, 0x120, "o"),), ()),
    ("legal_open_none", ((10, 40, 7, 0x100, "0"),), ()),
    ("legal_short_neg", ((10, 40, 0x1FFFF, 0x100, "g"),), ()),
    ("legal_short_pos", ((10, 40, 0x10000, 0, "g"),), ()),
    ("k2_hq_type", (), ((100, 140, -9, 0x100, "g", 10),)),
    ("k2_loss_open", (), ((100, 140, -9, 0x100, "g", 3),)),
    ("k2_loss_closed", (), ((100, 140, -9, 0x20, "g", 3),)),
    ("k2_closed_other", (), ((100, 140, 0, 0, "o", 3),)),
    ("k2_open_gang", (), ((100, 140, 3, 0x100, "g", 3),)),
    ("k2_open_other", (), ((100, 140, 3, 0x100, "o", 3),)),
    ("k2_open_none", (), ((100, 140, 3, 0x100, "0", 3),)),
    ("k2_int_profit", (), ((100, 140, 0x1FFFF, 0x100, "g", 3),)),
    ("mixed", ((10, 40, 5, 0, "0"), (11, 41, -1, 0x100, "g"), (12, 42, 1, 0x100, "g"), (13, 43, 1, 0x100, "o")),
     ((100, 140, 2, 0, "o", 1), (101, 139, 2, 0x100, "g", 10), (102, 138, -2, 0x100, "g", 4),
      (103, 137, 6, 0x100, "g", 5), (104, 136, 0, 0x300, "0", 2))),
]


def rb_spec():
    out = ["# generated by tools/handlers9case.py run"]
    for name, legal, k2 in RB_CASES:
        out += ["case " + name, "func 4b5af0", "this %x" % NODE, "arg %x" % 0x20F10000, "seed 1",
                w(NODE, VT, 4), w(NODE + 4, 41, 4), w(NODE + 0x10, AS_GANG, 4), w(0x7C0024, GAME, 4),
                w(AS_GANG + 0xF8, 1, 1), w(BUMP, ORD, 4)]
        out += code(RB_CODE, [0x0F, 0xBF, 0x41, 0x30, 0xC3, 0x8B, 0x41, 0x14, 0xC3, 0x8B, 0x41, 0x2C, 0xC3,
                              0xC6, 0x41, 0x34, 0x01, 0xC3, 0xC6, 0x41, 0x35, 0x01, 0xC3])
        out += [w(RB_FVT + 0x154, RB_CODE, 4), w(RB_FVT + 0x88, RB_CODE + 5, 4), w(RB_FVT + 0xA8, RB_CODE + 9, 4),
                w(RB_FVT + 0x120, RB_CODE + 13, 4), w(RB_FVT + 0x124, RB_CODE + 18, 4)]
        out += code(0x6EC840, [0x8B, 0x41, 0x30, 0xC3]) + code(0x6ED950, [0xC6, 0x41, 0x34, 0x01, 0xC3]) + code(
            0x6ED9B0, [0xC6, 0x41, 0x35, 0x01, 0xC3])
        out += code(0x6751F0, [0xA1] + le(BUMP) + [0x83, 0x05] + le(BUMP) + [0x58, 0x8A, 0x54, 0x24, 0x04,
                    0x88, 0x50, 0x14, 0xC2, 0x04, 0x00])
        for li, (lst, head) in enumerate(((legal, 0x1DC), (k2, 0x1FC))):
            for i, t in enumerate(lst):
                a, nd = RB_TILES + 0x1000 * li + 0x100 * i, RB_LN + 0x1000 * li + 0x10 * i
                ctrl = {"g": AS_GANG, "o": RB_OTHER, "0": 0}[t[4]]
                out += [w(a, RB_FVT, 4), w(a + 4, t[0], 1), w(a + 5, t[1], 1), w(a + 0x14, t[3], 4),
                        w(a + 0x2C, ctrl, 4), w(a + 0x30, t[2], 4), w(a + 0x54, t[5] if len(t) > 5 else 0, 1),
                        w(nd, a, 4), w(nd + 4, nd + 0x10 if i + 1 < len(lst) else 0, 4), w(nd + 8, nd - 0x10 if i else 0, 4)]
            n = len(lst)
            base = RB_LN + 0x1000 * li
            out += [w(AS_GANG + head, base if n else 0, 4), w(AS_GANG + head + 4, base + 0x10 * (n - 1) if n else 0, 4),
                    w(AS_GANG + head + 0xC, n, 4)]
        out += ["stub 4b9d60:4:0", "hit 4b9d60"]
        for li, lst in enumerate((legal, k2)):
            for i in range(len(lst)):
                out.append("read %x 2" % (RB_TILES + 0x1000 * li + 0x100 * i + 0x34))
        out += ["read %x %d" % (ORD, 0x58 * 8), "end"]
    return "\n".join(out) + "\n"


def rb_golden(res, stdout):
    gold = []
    for name, legal, k2 in RB_CASES:
        cc = res.get(name)
        if not cc or cc["ret"] is None:
            print("case %s failed" % name, file=sys.stderr)
            print(stdout[-4000:], file=sys.stderr)
            sys.exit(1)
        r = cc["reads"]
        tags = ["L%d" % i for i in range(len(legal))] + ["K%d" % i for i in range(len(k2))]
        closed = [t for t, b in zip(tags, r[:-1]) if b[0]]
        opened = [t for t, b in zip(tags, r[:-1]) if b[1]]
        ords = r[-1]
        orders = []
        for j in range(8):
            o = ords[0x58 * j:0x58 * (j + 1)]
            if o[0x14]:
                orders.append("%d:%d.%d" % (o[0x14], o[0x18] | o[0x19] << 8, o[0x1A] | o[0x1B] << 8))
        if len(cc["hits"]) != len(orders):
            print("case %s: %d adds, %d orders" % (name, len(cc["hits"]), len(orders)), file=sys.stderr)
        gold.append("%s legal=%s k2=%s | closed=%s opened=%s orders=%s" % (
            name, ";".join("%d.%d.%d.%x.%s" % t for t in legal) or "-",
            ";".join("%d.%d.%d.%x.%s.%d" % t for t in k2) or "-",
            ",".join(closed) or "-", ",".join(opened) or "-", ",".join(orders) or "-"))
    return gold



# ---------------------------------------------------------------------------------------------------------------
# Assets' racket-upkeep step 0x4B4500 (helper aihandlers9d), called directly (ECX = node, arg = list). Map 40 x 32
# blocks (game +0x2C8 / +0x2CC), block table [game +0] -> blocks whose 5 x 5 tile pointers start at +0 (index ty*5+tx);
# every inner tile of a territory block exists (filler kind 0). Fabricated tiles: pos bytes +4 / +5, vt +0x20 (kind
# +0x30), +0x11C (linked +0x38), +0xA8 (controller +0x2C), +0xB0 (owner +0x3C), +0x68 (gang-controller byte +0x31,
# default 0xF), +0xA4(g, v) (marker byte +0x34 = 1); Map_tile_at 0x664D50 overwritten by a table lookup (y*200+x).
# Controller persons: type +0x0A, hostility +0x18+g, fear +0x1C+g (real Actor_attitude). 0x60B040 stubbed (ret 4,
# hit counted), GangPlan_block_orders 0x6753B0 / OrderList_add_unique 0x4B9D60 stubbed, 0x6751F0 bump allocator.
# Tile spec "x.y.kind.linked.ctrl.host.fear.owner[.vt68]" (ctrl: person type byte or 0 = none; owner g / o).
# Golden line: NAME me caution temper blocks tiles | ret=N set=<x.y,..> a4=<x.y,..> block=<0|1> orders=<k@x.y,..>
#   snaps=N draws=N

RK_TILES, RK_TABLE, RK_FVT, RK_BT, RK_BLK, RK_PERS, RK_OTHER = (0x20300000, 0x20A00000, 0x20390000, 0x20C00000,
                                                                   0x20C10000, 0x20600000, 0x20E00000)
RK_CODE = 0x73A8A0
RK_BASE = dict(me=1, caution=0, temper=0, blocks=((20, 16),), tiles=(), seed=1)
T3 = "101.81.3.0.15.200.0.g"


def rk(name, **kw):
    d = dict(RK_BASE)
    d.update(kw)
    return (name, d)


RK_CASES = [
    rk("empty"),
    rk("no_blocks", blocks=(), tiles=(T3,)),
    rk("one_t0", tiles=(T3,)),
    rk("one_loyal", tiles=("101.81.3.0.15.10.0.g",)),
    rk("att_140", tiles=("101.81.3.0.15.24.0.g",)),
    rk("att_141", tiles=("101.81.3.0.15.26.0.g",)),
    rk("fear", tiles=("101.81.3.0.15.200.150.g",)),
    rk("caution2_146", caution=2, tiles=("101.81.3.0.15.36.0.g",)),
    rk("caution2_147", caution=2, tiles=("101.81.3.0.15.38.0.g",)),
    rk("ctrl_type_10", tiles=("101.81.3.0.16.200.0.g",)),
    rk("no_ctrl", tiles=("101.81.3.0.0.200.0.g",)),
    rk("owner_other", tiles=("101.81.3.0.15.200.0.o",)),
    rk("kinds", tiles=("101.81.1.0.15.200.0.g", "102.81.2.0.15.200.0.g", "103.81.4.0.15.200.0.g",
                       "101.82.5.0.15.200.0.g", "102.82.10.0.15.200.0.g", "103.82.11.0.15.200.0.g",
                       "101.83.12.0.15.200.0.g", "102.83.9.0.15.200.0.g", "103.83.9.1.15.200.0.g")),
    rk("linked3", tiles=("101.81.3.1.15.200.0.g",)),
    rk("me0", me=0, tiles=("101.81.3.0.15.200.0.g", "102.81.3.0.15.10.0.g")),
    rk("t1_one", temper=1, tiles=(T3,)),
    rk("t2_one", temper=2, tiles=(T3,)),
    rk("t3_one", temper=3, tiles=(T3,)),
    rk("t1_cluster", temper=1, tiles=("101.81.3.0.15.200.0.g", "103.83.3.0.15.200.0.g", "102.82.3.0.15.10.0.g")),
    rk("t2_spread", temper=2, blocks=((20, 16), (22, 16), (20, 18), (23, 19)),
       tiles=("101.81.3.0.15.200.0.g", "111.81.3.0.15.200.0.g", "103.93.3.0.15.200.0.g", "116.96.3.0.15.200.0.g")),
] + [rk("t1_spread_s%d" % s, temper=1, seed=s, blocks=((20, 16), (21, 16), (22, 16), (24, 16), (20, 18)),
        tiles=("101.81.3.0.15.200.0.g", "106.83.3.0.15.200.0.g", "113.81.3.0.15.200.0.g", "121.83.3.0.15.200.0.g",
               "103.91.3.0.15.200.0.g")) for s in (1, 2, 3, 7)] + [
    rk("t0_many", blocks=((20, 16), (21, 16), (22, 17)),
       tiles=("101.81.3.0.15.200.0.g", "106.83.3.0.15.200.0.g", "113.87.9.0.15.200.0.g", "112.86.3.0.15.10.0.g")),
    rk("t1_snap_gang", temper=1, tiles=("101.81.3.0.15.200.0.g.2",)),
]


def rk_tile(spec):
    p = spec.split(".")
    v = [int(p[i]) for i in (0, 1, 2, 3, 4, 5, 6)]
    return v + [p[7], int(p[8]) if len(p) > 8 else 0xF]


def rk_spec():
    out = ["# generated by tools/handlers9case.py racket"]
    for name, d in RK_CASES:
        me = d["me"]
        out += ["case " + name, "func 4b4500", "this %x" % NODE, "arg %x" % 0x20F10000, "seed %x" % d["seed"],
                w(NODE, VT, 4), w(NODE + 4, 41, 4), w(NODE + 0x10, AS_GANG, 4), w(0x7C0024, GAME, 4),
                w(AS_GANG + 0xF8, me, 1), w(AS_GANG + 0x4B4, d["caution"], 1), w(AS_GANG + 0x4BA, d["temper"], 1),
                w(AS_GANG + 0x54C, AS_GDATA, 4), w(AS_GANG + 0x550, 40, 4), w(AS_GANG + 0x554, 32, 4),
                w(AS_GANG + 0x558, 160, 4), w(GAME, RK_BT, 4), w(GAME + 0x2C8, 40, 4), w(GAME + 0x2CC, 32, 4),
                w(BUMP, ORD, 4)]
        out += code(RK_CODE, [0x8A, 0x41, 0x30, 0xC3, 0x8B, 0x41, 0x38, 0xC3, 0x8B, 0x41, 0x2C, 0xC3,
                              0x8B, 0x41, 0x3C, 0xC3, 0x8A, 0x41, 0x31, 0xC3, 0xC6, 0x41, 0x34, 0x01, 0xC2, 0x08, 0x00])
        out += [w(RK_FVT + 0x20, RK_CODE, 4), w(RK_FVT + 0x11C, RK_CODE + 4, 4), w(RK_FVT + 0xA8, RK_CODE + 8, 4),
                w(RK_FVT + 0xB0, RK_CODE + 12, 4), w(RK_FVT + 0x68, RK_CODE + 16, 4), w(RK_FVT + 0xA4, RK_CODE + 20, 4)]
        out += code(0x664D50, [0x8B, 0x44, 0x24, 0x04, 0x8B, 0x4C, 0x24, 0x08, 0x69, 0xC9, 0xC8, 0, 0, 0, 0x01, 0xC8,
                               0x8B, 0x04, 0x85] + le(RK_TABLE) + [0xC2, 0x08, 0x00])
        out += code(0x6751F0, [0xA1] + le(BUMP) + [0x83, 0x05] + le(BUMP) + [0x58, 0x8A, 0x54, 0x24, 0x04,
                    0x88, 0x50, 0x14, 0xC2, 0x04, 0x00])
        bytes_ = {}
        for (bx, by) in d["blocks"]:
            i = by * 40 + bx
            bytes_[i >> 3] = bytes_.get(i >> 3, 0) | (0x80 >> (i & 7))
        out += [w(AS_GDATA + k, v, 1) for k, v in bytes_.items()]
        tiles = {}
        for k, spec in enumerate(d["tiles"]):
            x, y, kind, linked, ctrl, host, fear, owner, v68 = rk_tile(spec)
            a = RK_TILES + 0x40 * k
            tiles[(x, y)] = a
            out += [w(a, RK_FVT, 4), w(a + 4, x, 1), w(a + 5, y, 1), w(a + 0x30, kind, 1), w(a + 0x31, v68, 1),
                    w(a + 0x38, linked, 4), w(a + 0x3C, AS_GANG if owner == "g" else RK_OTHER, 4)]
            if ctrl:
                p = RK_PERS + 0x100 * k
                out += [w(a + 0x2C, p, 4), w(p + 0xA, ctrl, 1), w(p + 0x18 + me, host, 1), w(p + 0x1C + me, fear, 1)]
            out.append(w(RK_TABLE + 4 * (y * 200 + x), a, 4))
        filler = RK_TILES + 0x8000
        out += [w(filler, RK_FVT, 4), w(filler + 0x31, 0xF, 1)]
        for j, (bx, by) in enumerate(d["blocks"]):
            b = RK_BLK + 0x80 * j
            out.append(w(RK_BT + 4 * (by * 40 + bx), b, 4))
            for ty in range(5):
                for tx in range(5):
                    x, y = bx * 5 + tx, by * 5 + ty
                    t = tiles.get((x, y))
                    if t is None and 1 <= tx <= 3 and 1 <= ty <= 3:
                        t = filler
                    if t is not None:
                        out.append(w(b + 4 * (ty * 5 + tx), t, 4))
        # GangPlan_block_orders: `ret 0xC` written over its entry (a stub plus hitargs on it let the real code run)
        out += code(0x6753B0, [0xC2, 0x0C, 0x00])
        out += ["stub 60b040:4:0", "hit 60b040", "hit 6753b0", "stub 4b9d60:4:0",
                "hit 4b9d60", "hitargs 405420 2", "list 20f10000 64"]
        for k in range(len(d["tiles"])):
            out.append("read %x 1" % (RK_TILES + 0x40 * k + 0x34))
        out += ["read %x %d" % (ORD, 0x58 * 16), "end"]
    return "\n".join(out) + "\n"


def rk_golden(res, stdout):
    gold = []
    for name, d in RK_CASES:
        cc = res.get(name)
        if not cc or cc["ret"] is None:
            print("case %s failed" % name, file=sys.stderr)
            print(stdout[-4000:], file=sys.stderr)
            sys.exit(1)
        hits = cc["hits"]
        sets = ["%d.%d" % (int(h[3], 16), int(h[4], 16)) for h in hits if h[0] == "405420"]
        snaps = sum(1 for h in hits if h[0] == "60b040")
        block = sum(1 for h in hits if h[0] == "6753b0")
        r = cc["reads"]
        a4 = []
        for k, spec in enumerate(d["tiles"]):
            if r[k][0]:
                t = rk_tile(spec)
                a4.append("%d.%d" % (t[0], t[1]))
        ords = r[-1]
        orders = []
        for j in range(16):
            o = ords[0x58 * j:0x58 * (j + 1)]
            if o[0x14]:
                orders.append("%d@%d.%d.%d.%d" % (o[0x14], o[0x18] | o[0x19] << 8, o[0x1A] | o[0x1B] << 8, o[0x1C],
                                                  o[0x1D]))
        gold.append("%s me=%d caution=%d temper=%d seed=%d blocks=%s tiles=%s | ret=%d set=%s a4=%s block=%d orders=%s "
                    "snaps=%d draws=%d" % (
                        name, d["me"], d["caution"], d["temper"], d["seed"],
                        ";".join("%d.%d" % b for b in d["blocks"]) or "-", ";".join(d["tiles"]) or "-", cc["ret"],
                        ",".join(sets) or "-", ",".join(a4) or "-", block, ",".join(orders) or "-", snaps,
                        cc["draws"]))
    return gold


PARTS = {"racket": (rk_spec, rk_golden, "handlers9_racket.txt"),
         "run": (rb_spec, rb_golden, "handlers9_run.txt"),
         "lawyer": (lw_spec, lw_golden, "handlers9_lawyer.txt"),
         "filter": (fb_spec, fb_golden, "handlers9_filter.txt"),
         "elections": (el_spec, el_golden, "handlers9_elections.txt"),
         "hq": (hq_spec, hq_golden, "handlers9_hq.txt"),
         "stopwinner": (sw_spec, sw_golden, "handlers9_stopwinner.txt"),
         "assets": (as_spec, as_golden, "handlers9_assets.txt")}


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("-")]
    part = args[0]
    proj = args[1] if len(args) > 1 else "13"
    spec, golden, fname = PARTS[part]
    # --spec=F: only write the case file (run EmuCases yourself when powershell -File is blocked by the execution
    # policy); --out=F: parse a saved EmuCases output instead of running Ghidra
    opt = dict(a[2:].split("=", 1) for a in sys.argv[1:] if a.startswith("--") and "=" in a)
    if "spec" in opt:
        open(opt["spec"], "w").write(spec())
        return
    if "out" in opt:
        res, stdout = parse_out(open(opt["out"], encoding="utf-8-sig", errors="replace").read())
    else:
        res, stdout = run_spec(spec(), proj)
    gold = golden(res, stdout)
    print("\n".join(gold))
    if "-n" not in sys.argv:
        open(os.path.join(CASEDIR, fname), "w").write("\n".join(gold) + "\n")


if __name__ == "__main__":
    main()
