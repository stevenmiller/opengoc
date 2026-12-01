# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator oracles of run 9 helper "export2" (golden files of crates/sim/tests/run9_export2.rs).

    python -I tools/run9_export2_cases.py <part> --spec=F      write the EmuCases spec file
    tools\\ghidra.ps1 -Proj 11 EmuCases.java re\\original F | Out-File -Encoding utf8 out.txt   (from PowerShell)
    python -I tools/run9_export2_cases.py <part> --out=out.txt [-n]   parse it and write the golden file

Parts:
  upd   the per-good delivery updates 0x41F3D0 (liquor) / 0x41F5D0 (stolen) / 0x41F7D0 (counterfeit), thiscall
        ledger, (item). Map_tile_at 0x664D50 stubbed to a fake tile (vt +0x20 = byte +0x30, +0x88 = +0x38, +0xC8 =
        byte +0x3C, +0xA8 = +0x34; code in dead space 0x73A8A0..), real stock adders (0x6EDBC0.., 0x6286C0..,
        0x52CC40..) with the illegal records at game +0xA2C and the legal records at *(game +0x9E0).
  est   IllegalBusiness_profit_estimate 0x6EC840 (fastcall kind-2 tile): fabricated game (block table at
        *(game), legal records *(game +0x9E0), income rows *(game +0x9F0), illegal records game +0xA2C, profit
        table rows game +0x11E8 / cells *(game +0x11F0)), Map_width_blocks 0x664E10 stubbed, real
        IllegalProfit_lookup 0x4FB880.
Memory: game 0x20500000 (global 0x7C0024), ledger 0x20200000, item 0x20220000, tile 0x20400000, tile vtable
0x20600000, controller 0x20700000.
"""
import os
import random
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CASEDIR = os.path.join(ROOT, "crates", "sim", "tests", "run9_export2_cases")
GAME, LREC, LEDGER, ITEM, TILE, TVT, CTRL = (0x20500000, 0x20540000, 0x20200000, 0x20220000, 0x20400000,
                                             0x20600000, 0x20700000)
BLKTAB, BLK, ROWS, ROW0, PROFIT = 0x20560000, 0x20570000, 0x20580000, 0x20590000, 0x205A0000
R_KIND, R_FLAGS, R_STATE, R_CTRL = 0x73A8A0, 0x73A8A8, 0x73A8B0, 0x73A8B8
FUNCS = {0: 0x41F3D0, 1: 0x41F5D0, 2: 0x41F7D0}


def w(addr, val, size):
    return "w %x %x %d" % (addr, val & ((1 << (8 * size)) - 1), size)


def code(addr, bs):
    return [w(addr + i, b, 1) for i, b in enumerate(bs)]


def s32(b, o):
    v = int.from_bytes(bytes(b[o:o + 4]), "little")
    return v - (1 << 32) if v >= 1 << 31 else v


def s16(b, o):
    v = b[o] | b[o + 1] << 8
    return v - 0x10000 if v >= 0x8000 else v


def parse_out(stdout):
    res, cur = {}, None
    for line in stdout.splitlines():
        m = re.match(r"case (\S+)", line)
        if m:
            cur = m.group(1)
            res[cur] = {"hits": [], "reads": [], "ret": None}
        elif cur and line.startswith("hit "):
            res[cur]["hits"].append(line.split()[1:])
        elif cur and line.startswith("returned"):
            res[cur]["ret"] = int(re.search(r"EAX=([0-9a-f]+)", line).group(1), 16)
        elif cur and line.startswith("read "):
            res[cur]["reads"].append([int(v) for v in line.split("=")[1].split()])
    return res


def tile_vt():
    out = [w(TVT + 0x20, R_KIND, 4), w(TVT + 0x88, R_FLAGS, 4), w(TVT + 0xC8, R_STATE, 4), w(TVT + 0xA8, R_CTRL, 4)]
    out += code(R_KIND, [0x0F, 0xB6, 0x41, 0x30, 0xC3]) + code(R_FLAGS, [0x8B, 0x41, 0x38, 0xC3])
    out += code(R_STATE, [0x0F, 0xB6, 0x41, 0x3C, 0xC3]) + code(R_CTRL, [0x8B, 0x41, 0x34, 0xC3])
    return out


# ---------------------------------------------------------------------------------------------------------------
# upd

LED_OFF = [0x58, 0x5C, 0x60, 0x7C, 0x80, 0x84]


def up_cases():
    rng = random.Random(0x41F3D0)
    cases = []
    for k in range(96):
        good = k % 3
        kind = rng.choice([1, 2, 2, 3, 3, 6, 6, 8, 8, 4, 5, 9, 0, 7, 10])
        flags = rng.choice([0x100, 0x100, 0x1FF, 0, 0xFF, 0x500, 0x300])
        state = rng.choice([0, 0, 0, 0, 1, 3])
        ctrl = rng.choice([0x1C, 0x1C, 0x1B, 0x1E, None])
        iflags = good | rng.choice([0, 0, 4]) | rng.choice([0, 0x10])
        amount = rng.choice([rng.randrange(256), 0, 255, 1, 50])
        t2, t3 = rng.randrange(15), rng.randrange(20)
        rec2 = [rng.choice([0, 1, 1, 7]) for _ in range(3)]
        rec3 = [rng.choice([0, 1, 1, 7]) for _ in range(3)]
        stock = [rng.randrange(-0x8000, 0x8000) for _ in range(5)]
        led = [rng.randrange(-1000, 100000) for _ in range(6)]
        cases.append(dict(name="upd_%d" % k, good=good, kind=kind, flags=flags, state=state, ctrl=ctrl, iflags=iflags,
                          amount=amount, to=(rng.randrange(256), rng.randrange(256)), t2=t2, t3=t3, rec2=rec2,
                          rec3=rec3, stock=stock, led=led))
    return cases


def up_spec():
    out = []
    for c in up_cases():
        out += ["case " + c["name"], "func %x" % FUNCS[c["good"]], "this %x" % LEDGER, "arg %x" % ITEM,
                w(0x7C0024, GAME, 4), w(GAME + 0x9E0, LREC, 4)]
        out += tile_vt()
        out += [w(ITEM, 0x20300000, 4), w(ITEM + 4, c["iflags"], 4), w(ITEM + 8, c["amount"], 1),
                w(ITEM + 0xB, c["to"][0], 1), w(ITEM + 0xC, c["to"][1], 1)]
        out += [w(TILE, TVT, 4), w(TILE + 0x30, c["kind"], 1), w(TILE + 0x38, c["flags"], 4),
                w(TILE + 0x3C, c["state"], 1), w(TILE + 0x34, CTRL if c["ctrl"] is not None else 0, 4),
                w(TILE + 0x44, c["t3"], 1), w(TILE + 0x54, c["t2"], 1)]
        if c["ctrl"] is not None:
            out.append(w(CTRL + 0xA, c["ctrl"], 1))
        for i, v in enumerate(c["stock"]):
            out.append(w(TILE + 0x64 + 2 * i, v, 2))
        for i in range(3):
            out.append(w(GAME + 0xA2C + 0x84 * c["t2"] + 0x50 + i, c["rec2"][i], 1))
            out.append(w(LREC + 0x84 * c["t3"] + 0x4E + i, c["rec3"][i], 1))
        for off, v in zip(LED_OFF, c["led"]):
            out.append(w(LEDGER + off, v, 4))
        out += ["stub 664d50:8:%x" % TILE, "hitargs 664d50 2", "read %x 48" % (LEDGER + 0x58), "read %x 10" % (TILE + 0x64),
                "end"]
    return "\n".join(out) + "\n"


def up_line(c):
    return ("%s good=%d kind=%d flags=%x state=%d ctrl=%s iflags=%x amount=%d to=%d.%d t2=%d t3=%d rec2=%s rec3=%s "
            "stock=%s led=%s" % (
                c["name"], c["good"], c["kind"], c["flags"], c["state"], "-" if c["ctrl"] is None else "%x" % c["ctrl"],
                c["iflags"], c["amount"], c["to"][0], c["to"][1], c["t2"], c["t3"], ",".join(map(str, c["rec2"])),
                ",".join(map(str, c["rec3"])), ",".join(map(str, c["stock"])), ",".join(map(str, c["led"]))))


def up_golden(res):
    gold = []
    for c in up_cases():
        r = res.get(c["name"])
        if not r or r["ret"] is None:
            sys.exit("case %s failed" % c["name"])
        led, st = r["reads"]
        lv = [s32(led, off - 0x58) for off in LED_OFF]
        sv = [s16(st, 2 * i) for i in range(5)]
        at = [h for h in r["hits"] if h[0] == "664d50"]
        a = "%d.%d" % (int(at[0][3], 16), int(at[0][4], 16)) if at else "-"
        gold.append("%s | ret=%d at=%s led=%s stock=%s" % (up_line(c), r["ret"], a, ",".join(map(str, lv)),
                                                          ",".join(map(str, sv))))
    return gold


# ---------------------------------------------------------------------------------------------------------------
# est

def es_cases():
    rng = random.Random(0x6EC840)
    cases = []
    for k in range(64):
        t = rng.randrange(15)
        np = rng.choice([0, 0, 1, 500, 0x10000, -3, rng.randrange(1, 100000)])
        bw = rng.choice([4, 10, 20])
        x, y = rng.randrange(5 * bw), rng.randrange(60)
        land = rng.randrange(256)
        col = rng.randrange(8)
        pg = rng.randrange(4)
        rows = rng.randrange(1, 7)
        u6c = rng.choice([0, 63, 64, 200, 1000, rng.randrange(0, 2000)])
        cells = [rng.choice([0, rng.randrange(-50, 500), rng.randrange(0, 20000)]) for _ in range(4 * rows)]
        income = [[rng.choice([rng.randrange(-200, 3000), 0, 100]) for _ in range(8)] for _ in range(16)]
        ctrl = rng.choice([0x1C, 0x1C, 0x1C, 0x1B, None])
        sk = (rng.randrange(256), rng.randrange(256))
        f138 = rng.choice([0, 1000, -50, rng.randrange(0, 1 << 20)])
        cases.append(dict(name="est_%d" % k, t=t, np=np, bw=bw, x=x, y=y, land=land, col=col, pg=pg, rows=rows, u6c=u6c,
                          cells=cells, income=income, ctrl=ctrl, sk=sk, f138=f138))
    return cases


def es_spec():
    out = []
    for c in es_cases():
        out += ["case " + c["name"], "func 6ec840", "this %x" % TILE, w(0x7C0024, GAME, 4), w(GAME, BLKTAB, 4),
                w(GAME + 0x9E0, LREC, 4), w(GAME + 0x9F0, ROWS, 4), w(GAME + 0x11E8, c["rows"], 4),
                w(GAME + 0x11F0, PROFIT, 4)]
        out += tile_vt()
        bi = (c["y"] // 5) * c["bw"] + c["x"] // 5
        out += [w(BLKTAB + 4 * bi, BLK, 4), w(BLK + 0x68, c["land"], 1)]
        out += [w(TILE, TVT, 4), w(TILE + 4, c["x"], 1), w(TILE + 5, c["y"], 1), w(TILE + 0x54, c["t"], 1),
                w(TILE + 0x34, CTRL if c["ctrl"] is not None else 0, 4)]
        out.append(w(LREC + 0x84 * c["t"] + 0x64, c["np"], 4))
        rec = GAME + 0xA2C + 0x84 * c["t"]
        out += [w(rec + 0x41, c["col"], 1), w(rec + 0x42, c["pg"], 1), w(rec + 0x6C, c["u6c"], 4)]
        for i, v in enumerate(c["cells"]):
            out.append(w(PROFIT + 4 * i, v, 4))
        for r, row in enumerate(c["income"]):
            out.append(w(ROWS + 4 * r, ROW0 + 0x100 * r, 4))
            for i, v in enumerate(row):
                out.append(w(ROW0 + 0x100 * r + 2 * i, v, 2))
        if c["ctrl"] is not None:
            out += [w(CTRL + 0xA, c["ctrl"], 1), w(CTRL + 0xAF, c["sk"][0], 1), w(CTRL + 0xB5, c["sk"][1], 1),
                    w(CTRL + 0x138, c["f138"], 4)]
        out += ["stub 664e10:0:%x" % c["bw"], "read %x 4" % (CTRL + 0x138), "end"]
    return "\n".join(out) + "\n"


def es_golden(res):
    gold = []
    for c in es_cases():
        r = res.get(c["name"])
        if not r or r["ret"] is None:
            sys.exit("case %s failed" % c["name"])
        v = r["ret"] - (1 << 32) if r["ret"] >= 1 << 31 else r["ret"]
        f = s32(r["reads"][0], 0)
        inc = c["income"][c["land"] >> 4][c["col"]]
        cell = c["cells"][c["pg"] * c["rows"] + min(c["u6c"] >> 6, c["rows"] - 1)]
        gold.append("%s t=%d np=%d land=%d income=%d cell=%d ctrl=%s sk=%d.%d f138=%d | ret=%d f138=%d" % (
            c["name"], c["t"], c["np"], c["land"], inc, cell, "-" if c["ctrl"] is None else "%x" % c["ctrl"],
            c["sk"][0], c["sk"][1], c["f138"], v, f))
    return gold


PARTS = {"upd": (up_spec, up_golden, "upd.txt"), "est": (es_spec, es_golden, "est.txt")}


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("-")]
    spec, golden, fname = PARTS[args[0]]
    opt = dict(a[2:].split("=", 1) for a in sys.argv[1:] if a.startswith("--") and "=" in a)
    if "spec" in opt:
        open(opt["spec"], "w").write(spec())
        return
    res = parse_out(open(opt["out"], encoding="utf-8-sig", errors="replace").read())
    gold = golden(res)
    print("\n".join(gold))
    if "-n" not in sys.argv:
        os.makedirs(CASEDIR, exist_ok=True)
        open(os.path.join(CASEDIR, fname), "w", newline="\n").write("\n".join(gold) + "\n")


if __name__ == "__main__":
    main()
