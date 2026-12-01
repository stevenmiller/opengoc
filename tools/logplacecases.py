# SPDX-License-Identifier: GPL-3.0-or-later
r"""run 50 d4: EmuCases spec / result for 0x60C590 (the message log place text; thiscall ECX = &short[2] {x, y}, arg
buffer) on the 120 fabricated maps of tools/newscases.py; prints name ok|text, '#' = buffer not written.

    python -I tools/logplacecases.py spec <out spec>
    python -I tools/logplacecases.py gold <EmuCases output>   (crates/sim/src/log_place_gold.txt is made from it)
Run:  powershell -File tools\ghidra.ps1 -Proj N EmuCases.java re\original <spec> > out.txt"""
import sys
sys.path.insert(0, __import__("os").path.dirname(__import__("os").path.abspath(__file__)))
import newscases as n

POS = 0x27000000

def spec(path):
    out = []
    for c in n.CASES:
        if c["kind"] != "loc":
            continue
        out.append("case " + c["name"])
        w, h = c["w"], c["h"]
        out.append("func 60c590")
        out.append("this %x" % POS)
        n.wr(out, POS, c["x"], 2)
        n.wr(out, POS + 2, c["y"], 2)
        n.wr(out, 0x7C0024, n.GAME, 4)
        n.wr(out, n.GAME, n.BLOCKS, 4)
        n.wr(out, n.GAME + 0x2C8, w, 4)
        n.wr(out, n.GAME + 0x2CC, h, 4)
        n.wr(out, n.GAME + 0x2D0, w * 5, 4)
        n.wr(out, n.GAME + 0x2D4, h * 5, 4)
        for i, t in enumerate(c["types"]):
            b = n.BLOCK + 0x100 * i
            n.wr(out, n.BLOCKS + 4 * i, b, 4)
            n.wr(out, b + 0x64, t, 4)
            for k in range(25):
                n.wr(out, b + 4 * k, n.TILE, 4)
        n.wr(out, n.TILE, 0x780890, 4)
        a = n.NAMES
        for i in range(h + 1):
            n.wr(out, n.GAME + 0x14E8 + 4 * i, a, 4)
            n.wstr(out, a, "H%d ST" % i)
            a += 16
        for i in range(w + 1):
            n.wr(out, n.GAME + 0x156C + 4 * i, a, 4)
            n.wstr(out, a, "V%d AVE" % i)
            a += 16
        for i, r in enumerate(c["trams"]):
            n.wr(out, n.GAME + 0x430 + 0x44 * i, r, 4)
        n.wstr(out, n.BUF, "#")
        out.append("arg %x" % n.BUF)
        out.append("read %x 120" % n.BUF)
        out.append("end")
    open(path, "w").write("\n".join(out) + "\n")

def gold(path):
    res, cur = {}, None
    for line in open(path, encoding="utf-8-sig", errors="replace"):
        p = line.split()
        if not p:
            continue
        if p[0] == "case":
            cur = res.setdefault(p[1], {})
        elif cur is not None and p[0] == "returned":
            cur["ok"] = p[1] == "true"
        elif cur is not None and p[0] == "read":
            b = bytes(int(v) for v in line.split("=")[1].split())
            cur["s"] = b.split(b"\0")[0].decode("latin-1")
    for c in n.CASES:
        if c["kind"] == "loc":
            r = res.get(c["name"], {})
            print("%s %s|%s" % (c["name"], r.get("ok"), r.get("s")))

n.define()
spec(sys.argv[2]) if sys.argv[1] == "spec" else gold(sys.argv[2])
