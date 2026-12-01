# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for report_spotted 0x4386E0 (with / without an order), patrol take_order 0x74A4C0 and Order_copy
0x567220 (run10 helper damage2g; crates/sim/tests/spot_order_golden.rs). Steps (ghidra.ps1 is run from PowerShell):

    python -I tools/spotcases.py spec > %TEMP%/spotc_spec.txt
    tools\ghidra.ps1 -Proj 13 EmuCases.java re\original %TEMP%\spotc_spec.txt > %TEMP%\spotc_out.txt
    python -I tools/spotcases.py parse %TEMP%/spotc_out.txt > crates/sim/tests/spot_order_golden.txt

Layout: holder (ECX of 0x4386E0; report list count +0x428, head +0x43C, tail +0x440) 0x20000000, spotter 0x20001000,
order 0x20002000, target 0x20003000, game image 0x21000000 (g_game 0x7C0024; +0x505 = the player's gang), order
counter 0x79D59C = 0x100. A preexisting entry (kind, order id) sits at 0x20004000 (cell 0x20004100, object 0x20004200).
Golden line (4386E0): name | spotter_has_74 flags84 g505 target(x,y,id) spotter_id order(id,id2,flags|-) preexisting(kind,id|-)
 | counter count kind v0 d e v4 obj(id,id2,flags|-).
"""
import struct
import sys

H, S, O, T, GAME = 0x20000000, 0x20001000, 0x20002000, 0x20003000, 0x21000000
PN, PC, PO = 0x20004000, 0x20004100, 0x20004200
COUNTER = 0x79D59C
HEAP = 0x10000000


def w(addr, val, size):
    return "w %x %x %d" % (addr, val & ((1 << (8 * size)) - 1), size)


# name, spotter +0x74 set, flags84, g505, target (x, y, id), spotter id, order (id, id2, flags) or None, pre (kind, id) or None
B = dict(has74=1, f84=2, g505=2, t=(7, 9, 0x55), sid=0x33, order=None, pre=None)
SPOT = [
    ("no74", dict(has74=0)),
    ("plain_own", {}),
    ("plain_other", dict(g505=3)),
    ("order_own", dict(order=(0x1234, 0x1234, 0x2A))),
    ("order_own_ids_differ", dict(order=(0x1234, 0x0456, 0x2A))),
    ("order_other", dict(g505=3, order=(0x1234, 0x1234, 0x2A))),
    ("order_dup", dict(order=(0x1234, 0x1234, 0x2A), pre=(2, 0x1234))),
    ("order_dup_other", dict(g505=3, order=(0x1234, 0x1234, 0x2A), pre=(2, 0x1234))),
    ("order_pre_diff_id", dict(order=(0x1234, 0x1234, 0x2A), pre=(2, 0x1235))),
    ("order_pre_kind6", dict(order=(0x1234, 0x1234, 0x2A), pre=(6, 0x1234))),
    ("plain_pre_same", dict(pre=(2, 0x1234))),
    ("order_flags_ff", dict(order=(0x1234, 0x1234, 0xFFFF))),
    ("no74_order", dict(has74=0, order=(0x1234, 0x1234, 0x2A))),
]


def order_obj(base, oid, oid2, flags):
    return [w(base, oid, 2), w(base + 2, oid2, 2), w(base + 8, flags, 4), w(base + 0x10, 0x00112233, 4),
            w(base + 0x44, 0xD, 1), w(base + 0x20, 0x10, 1)]


def spot_spec():
    out = []
    for name, over in SPOT:
        c = dict(B, **over)
        out += ["case " + name, "func 4386e0", "this %x" % H, "arg %x" % S, "arg %x" % T,
                "arg %x" % (O if c["order"] else 0), w(0x7C0024, GAME, 4), w(GAME + 0x505, c["g505"], 1),
                w(COUNTER, 0x100, 4), w(S + 0x74, 0x20009000 if c["has74"] else 0, 4), w(S + 0x84, c["f84"], 4),
                w(S + 0x40, c["sid"], 4), w(T + 4, c["t"][0], 1), w(T + 6, c["t"][1], 1), w(T + 0x40, c["t"][2], 4)]
        if c["order"]:
            out += order_obj(O, *c["order"])
        if c["pre"]:
            k, i = c["pre"]
            out += [w(H + 0x428, 1, 4), w(H + 0x43C, PN, 4), w(H + 0x440, PN, 4), w(H + 0x430, PN, 4), w(PN + 4, k, 4),
                    w(PN + 8, PC, 4), w(PC, PO, 4), w(PO, i, 2)]
        out += ["stub 566a50:0:0", "hit 566a50", "read %x 8" % COUNTER, "read %x 36" % (H + 0x428),
                "read %x 8" % (H + 0x43C), "read %x 512" % HEAP, "end"]
    return out


# 0x74A4C0: this = detective D, arg = source route (order head at +4: id +4, id2 +6, flags +0xC, type +0x14)
D, SRC, CUR = 0x20000000, 0x20002000, 0x20003000
T_CASES = [("take_noorder", None, 0x1234, 0x1234), ("take_noorder_ids_differ", None, 0x1234, 0x0456),
           ("take_cur_1a", 0x1A, 0x1234, 0x1234), ("take_cur_1", 1, 0x1234, 0x1234)]


def take_spec():
    out = []
    for name, cur, i1, i2 in T_CASES:
        out += ["case " + name, "func 74a4c0", "this %x" % D, "arg %x" % SRC, w(COUNTER, 0x100, 4),
                w(D, 0x20100000, 4), w(0x20100000 + 0xC8, 0x401005, 4), w(0x20100000 + 0x80, 0x40100F, 4),
                "stub 401005:0:0", "stub 40100f:0:0", "stub 563190:0:0", "stub 568f20:4:0",
                "stub 563150:0:0", "stub 563080:4:0", "hit 568f20", "hit 563190"]
        out += [w(SRC + 4, i1, 2), w(SRC + 6, i2, 2), w(SRC + 0xC, 0x2A, 4), w(SRC + 0x14, 0x1A, 1)]
        if cur is not None:
            out += [w(D + 0x54, CUR, 4), w(CUR + 0x10, cur, 1), w(CUR + 0xC, 0x1F, 4)]
        out += ["read %x 8" % COUNTER, "read %x 4" % (D + 0x54), "read %x 112" % HEAP, "end"]
    return out


def copy_spec():
    out = []
    for name, i1, i2 in [("copy_ids", 0x1234, 0x0456), ("copy_same", 0x1234, 0x1234)]:
        out += ["case " + name, "func 567220", "this %x" % D, "arg %x" % O, w(COUNTER, 0x100, 4),
                w(D, 0x7777, 2), w(D + 2, 0x7778, 2), w(D + 8, 0, 4)] + order_obj(O, i1, i2, 0x2A)
        out += ["read %x 8" % COUNTER, "read %x 76" % D, "end"]
    return out


# 0x43AB60 (report_burned): this = holder H, arg = person S, arg = byte (impact != 1). Person fields: class +0x0A,
# id +0x40, pos +4 / +6, +0x28 (bit 0 sex, bits 1-4 group), +0x3C / +0x3D face parts, +0x24 bit fields, hood byte +0x70.
BURN = [("civ_0", 0x10, 0, None), ("civ_1", 0x10, 1, None), ("gangster_1c", 0x1C, 1, None), ("gangster_1d", 0x1D, 0, None),
        ("lieutenant_1f", 0x1F, 1, None), ("other_1a", 0x1A, 1, None), ("dup_kind6", 0x10, 1, (6, 0x77)),
        ("pre_kind6_other", 0x10, 1, (6, 0x78)), ("pre_kind2_same", 0x10, 1, (2, 0x77)), ("police_11", 0x11, 0, None)]
BURN_BITS = 0x0000_7ABF  # bits 0-5 = 0x3F, 6-7 = 2, 8-10 = 2, 11 = 1, 12-14 = 7
BURN_BITS2 = 0x0000_3512


def burn_spec():
    out = []
    for name, cls, imp, pre in BURN:
        bits = BURN_BITS2 if name == "other_1a" else BURN_BITS
        out += ["case burn_" + name, "func 43ab60", "this %x" % H, "arg %x" % S, "arg %x" % imp,
                w(S + 0x40, 0x77, 4), w(S + 4, 7, 1), w(S + 6, 9, 1), w(S + 0x0A, cls, 1), w(S + 0x28, 0x15, 4),
                w(S + 0x3C, 0x21, 1), w(S + 0x3D, 0x22, 1), w(S + 0x24, bits, 4), w(S + 0x70, 0x5A, 1)]
        if pre:
            k, i = pre
            out += [w(H + 0x428, 1, 4), w(H + 0x43C, PN, 4), w(H + 0x440, PN, 4), w(H + 0x430, PN, 4), w(PN + 4, k, 4),
                    w(PN + 8, PC, 4), w(PC, PO, 4), w(PO, i, 2), w(PN, i, 4), w(PN + 8, PO, 4)]
        out += ["read %x 36" % (H + 0x428), "read %x 8" % (H + 0x43C), "read %x 512" % HEAP, "end"]
    return out


def burn_lines(res):
    for name, cls, imp, pre in BURN:
        r = res.get("burn_" + name)
        if r is None or r["err"]:
            print("# burn_%s FAILED %s" % (name, r and r["err"]))
            continue
        rd = r["read"]
        count = u(rd[H + 0x428], 0, "<I")
        ins = "%d %d %s" % (cls, imp, "%d,%d" % pre if pre else "-")
        out = str(count)
        if count > (1 if pre else 0):
            heap = rd[HEAP]
            mem = lambda a, n: heap[a - HEAP:a - HEAP + n]
            node = mem(u(rd[H + 0x43C], 4, "<I"), 0x24)
            v0, kind, objp, d, e = u(node, 0, "<I"), u(node, 4, "<I"), u(node, 8, "<I"), node[0xD], node[0xE]
            ob = mem(objp, 0x20)
            out += " %d %d %d %d | %s" % (kind, v0, d, e, " ".join(str(x) for x in ob))
        print("burn_%s | %s | %s" % (name, ins, out))


def parse_out(path):
    import re
    res, cur = {}, None
    for l in open(path, encoding="utf-8-sig", errors="replace"):
        l = l.strip()
        if l.startswith("case "):
            cur = l[5:]
            res[cur] = {"read": {}, "err": [], "hits": []}
        elif cur is None:
            continue
        elif l.startswith("read "):
            addr, b = l[5:].split(" =")
            res[cur]["read"][int(addr, 16)] = bytes(int(v) for v in b.split())
        elif l.startswith("hit "):
            res[cur]["hits"].append(int(l[4:].split()[0], 16))
        elif l.startswith("returned"):
            if "returned true" not in l:
                res[cur]["err"].append(l)
        elif "ERROR" in l or "Exception" in l or l.startswith("STOPPED") or l.startswith("unhandled"):
            res[cur]["err"].append(l)
    return res


def u(b, off, fmt):
    return struct.unpack_from(fmt, b, off)[0]


def entry_line(rd, c):
    """The new (last) list entry of a 4386E0 case: kind v0 d e v4 and its object (id, id2, flags) or -."""
    heap = rd[HEAP]
    mem = lambda a, n: heap[a - HEAP:a - HEAP + n]
    tail = u(rd[H + 0x43C], 4, "<I")
    node = mem(tail, 0x24) if HEAP <= tail < HEAP + len(heap) else None
    if node is None:
        return "preexisting-tail"
    v0, kind, cellp, d, e = u(node, 0, "<I"), u(node, 4, "<I"), u(node, 8, "<I"), node[0xD], node[0xE]
    v4, obj = -1, "-"
    if cellp:
        cell = mem(cellp, 8)
        objp, v4 = u(cell, 0, "<I"), u(cell, 4, "<I")
        if objp:
            ob = mem(objp, 0x4C)
            obj = "%d,%d,%d" % (u(ob, 0, "<H"), u(ob, 2, "<H"), u(ob, 8, "<I") & 0xFFFF)
        else:
            obj = "nil"
    return "%d %d %d %d %d %s" % (kind, v0, d, e, v4, obj)


def parse(path):
    res = parse_out(path)
    print("# 0x4386E0 / 0x74A4C0 / 0x567220 in the emulator (tools/spotcases.py); see the script for the columns")
    for name, over in SPOT:
        c = dict(B, **over)
        r = res.get(name)
        if r is None or r["err"]:
            print("# %s FAILED %s" % (name, r and r["err"]))
            continue
        rd = r["read"]
        counter, count = u(rd[COUNTER], 0, "<I"), u(rd[H + 0x428], 0, "<I")
        pre, o = c["pre"], c["order"]
        ins = "%d %d %d %d,%d,%d %d %s %s" % (c["has74"], c["f84"], c["g505"], *c["t"], c["sid"],
                                              "%d,%d,%d" % o if o else "-", "%d,%d" % pre if pre else "-")
        out = "%d %d" % (counter, count)
        if count > (1 if pre else 0):
            out += " " + entry_line(rd, c)
        print("spot_%s | %s | %s" % (name, ins, out))
    for name, cur, i1, i2 in T_CASES:
        r = res.get(name)
        if r is None or r["err"]:
            print("# %s FAILED %s" % (name, r and r["err"]))
            continue
        rd = r["read"]
        ob = rd[HEAP]
        # new route at HEAP; its order head is at +4: id +4, id2 +6, flags +0xC, type +0x14
        print("%s | %s %d %d | %d %d,%d,%d,%d new=%d freed=%d" % (
            name, "-" if cur is None else cur, i1, i2, u(rd[COUNTER], 0, "<I"), u(ob, 4, "<H"), u(ob, 6, "<H"),
            u(ob, 0xC, "<I") & 0xFFFF, ob[0x14], u(rd[D + 0x54], 0, "<I") == HEAP, 0x568F20 in r["hits"]))
    burn_lines(res)
    for name, i1, i2 in [("copy_ids", 0x1234, 0x0456), ("copy_same", 0x1234, 0x1234)]:
        r = res.get(name)
        if r is None or r["err"]:
            print("# %s FAILED %s" % (name, r and r["err"]))
            continue
        rd = r["read"]
        d = rd[D]
        print("%s | %d %d | %d %d,%d,%d" % (name, i1, i2, u(rd[COUNTER], 0, "<I"), u(d, 0, "<H"), u(d, 2, "<H"), u(d, 8, "<I") & 0xFFFF))


if __name__ == "__main__":
    if sys.argv[1] == "spec":
        print("\n".join(spot_spec() + take_spec() + copy_spec() + burn_spec()))
    else:
        parse(sys.argv[2])
