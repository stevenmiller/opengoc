# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 73 k: emulator oracle for the lieutenant card's team name box (owner report 2026-11-15 "crew name edit",
crates/game/src/organiser/teamname.rs, test `emulated_team_name_edit`).

    python -I tools/teamnamecase.py spec <out dir> > tn.spec
    tools\emuweeksave.ps1 -Proj 18 -Out tn.txt re\original "re\extract\state\Saved Games_Week 25.011.bin" tn.spec `
        Yre\notes\doors_r20.bin trig (python -I tools/teamnamecase.py args)
    python -I tools/teamnamecase.py golden tn.txt <out dir> > crates/game/tests/team_name/golden.txt

The organiser window loop is not run: a hand-built edit box (the fields 0x5FB5F0 / 0x5FAAF0 / 0x5FB110 / 0x5FB280 /
0x5FB400 / 0x5FB7A0 / 0x5FB580 use) and a hand-built organiser (slot `+0x13C` = 0, lieutenant `+0x158`, box
`+0x14B4`) on the loaded save "Week 25.011". The shown lieutenant is the first of the player's gang list `+0xFC`
("Collector 1"). Keys go through the real input ring (`[0x7C0008]`: empty flag `+0x20C`, tail `+0x210`, head
`+0x214`, 20 codes at `+0x220`, 0x765370). Graphics are stubbed: the glyph width 0x6A31E0 returns 8, the text draw
0x6A29A0, 0x738650, Window_update 0x7368C0, and the box surface's Blt / BltFast (vtable `+0x14` / `+0x1C` of a fake
surface, both pointing at the stub on 0x4AEC50). Every event post 0x714070 (event 9 on Backspace / Delete / an
accepted character) is an "R 714070" line. After the keys `Org_commit_name_edit` 0x687030(1) runs (the organiser's
handler does that on each event 9; once at the end gives the same text), then the original `Game_save` 0x65D320
("gamesave") writes the whole unpacked save.
"""
import os
import struct
import sys

BOX, TXT, OFFS, WID, SURF, VT, INP, ORG, LONG = (0x30010000, 0x30011000, 0x30011100, 0x30011200, 0x30012000,
                                                  0x30012100, 0x30013000, 0x30020000, 0x30011800)
LT = "g+210*+fc**"
STUBS = ["7368c0:0:0", "6a31e0:4:8", "6a29a0:28:0", "738650:8:0", "4aec50:24:0", "R714070"]
LONG_NAME = b"A very long team name indeed"
BS, DEL, ENTER, LEFT, RIGHT, HOME, END = 8, 0x89, 0x0D, 0x83, 0x84, 0x80, 0x85


def lets():
    return ["let box #%x" % BOX, "let org #%x" % ORG, "let lt %s" % LT]


def setup(name_ptr):
    s = ["w #7c0008 #%x 4" % INP, "w #7b3b70 0 4", "w #7b3b80 0 4"]
    for off, v in [(0x04, 0), (0x110, 0), (0x114, 0), (0x118, 0), (0x11c, 0), (0x120, 19), (0x124, "#%x" % TXT),
                   (0x128, 0), (0x12c, "#%x" % SURF), (0x130, 0), (0x134, 0), (0x140, "#%x" % OFFS),
                   (0x144, "#%x" % WID), (0x148, 0), (0x150, 0)]:
        s.append("w $box+%x %s 4" % (off, v if isinstance(v, str) else "%x" % v))
    s += ["w #%x #%x 4" % (SURF, VT), "w #%x #%x 4" % (VT + 0x14, 0x4aec50), "w #%x #%x 4" % (VT + 0x1c, 0x4aec50),
          "w $org+13c 0 4", "w $org+158 $lt 4", "w $org+14b4 $box 4"]
    s += ["pre 5fb5f0 $box %s" % name_ptr, "readpre $box+128 4", "readpre $box+148 4", "readpre #%x 20" % TXT]
    return s


def keys(codes):
    """The codes through the input ring, at most 19 per 0x5FAAF0 call."""
    s = []
    for i in range(0, len(codes), 19):
        part = codes[i:i + 19]
        s += ["fill #%x %s" % (INP + 0x220, bytes(part).hex()), "w #%x 0 4" % (INP + 0x20c),
              "w #%x %x 4" % (INP + 0x210, len(part)), "w #%x 0 4" % (INP + 0x214), "w $box+110 1 4",
              "w #7b3b80 1 4", "pre 5faaf0 $box", "readpre $box+110 4", "readpre $box+128 4", "readpre $box+148 4",
              "readpre #%x 20" % TXT]
    return s


def commit_and_save(out, name):
    return ["pre 687030 $org 1", "readpre $lt+160* 32", "gamesave " + os.path.join(out, name + ".bin")]


def press(x):
    """0x5FAAF0's press at box x (glyph width 8): mouse down, box zone 9, not focused."""
    return ["w $box+110 0 4", "w #7b3b80 0 4", "w #7b3b70 1 4", "w #7b3b7c 0 4", "w $box+c 1 4", "w $box+94 9 4",
            "w $box+48 0 4", "w $box+60 0 4", "w #80c9d0 %x 4" % x, "w #%x 1 4" % (INP + 0x20c), "pre 5faaf0 $box",
            "readpre $box+110 4", "readpre $box+128 4", "readpre #80c9d0 4", "readpre #%x 40" % OFFS]


def spec(out):
    s = []
    # the unchanged game: the base save
    s += ["case tn_base"] + commit_and_save(out, "base")[2:] + ["end"]
    # owner report: 11 x Backspace, "Gang 7", Enter
    s += ["case tn_rename"] + lets() + setup("$lt+160*") + keys([BS] * 11 + list(b"Gang 7") + [ENTER])
    s += commit_and_save(out, "rename") + ["end"]
    # a null +0x160 shows "No name" (0x7BA984), the commit writes it
    s += ["case tn_null"] + lets() + ["w $lt+160 0 4"] + setup("#7ba984") + commit_and_save(out, "null") + ["end"]
    # a name longer than 19 is cut by the load; the commit writes the cut text
    s += ["case tn_long"] + lets() + ["fill #%x %s00" % (LONG, LONG_NAME.hex()), "w $lt+160 #%x 4" % LONG] + setup("#%x" % LONG)
    s += commit_and_save(out, "long") + ["end"]
    # the key rules: Left at 0, apostrophe / '_' / Esc / 0x83 at 0 dropped, Home, Delete, End, Backspace, a full box,
    # Right past the end, Enter ends the focus and the keys after it stay in the ring
    s += ["case tn_keys"] + lets() + setup("$lt+160*")
    s += keys([HOME, LEFT, ord("'"), ord("_"), 0x1B, DEL, DEL, END, BS, ord("!"), ord("x")])
    s += keys(list(b"abcdefghijklmnop"))
    s += keys([HOME, RIGHT, RIGHT, ord("Z"), END, RIGHT, LEFT, BS, ord("e"), 0xE9, 0xA3, ord("a")])
    s += keys([ENTER, ord("q"), BS])
    s += ["pre 687030 $org 1", "readpre $lt+160* 32", "end"]
    # the press: caret at the first glyph boundary (8 px each) at or right of the press
    for x in [0, 1, 8, 9, 30, 88, 89, 200]:
        s += ["case tn_press_%d" % x] + lets() + setup("$lt+160*") + press(x) + ["end"]
    return "\n".join(s)


def chunks(path):
    d = open(path, "rb").read()
    n = struct.unpack_from("<I", d, 0)[0]
    p, out = 4, []
    for _ in range(n):
        cid, size = d[p], struct.unpack_from("<I", d, p + 5)[0]
        out.append((cid, d[p + 9:p + 9 + size]))
        p += 9 + size
    return out


def diff(a, b):
    """Per chunk: the first and last differing byte with the old / new bytes between them."""
    lines = []
    ca, cb = dict(chunks(a)), dict(chunks(b))
    for cid in sorted(set(ca) | set(cb)):
        x, y = ca.get(cid, b""), cb.get(cid, b"")
        if x == y:
            continue
        i = 0
        while i < min(len(x), len(y)) and x[i] == y[i]:
            i += 1
        j = 0
        while j < min(len(x), len(y)) - i and x[len(x) - 1 - j] == y[len(y) - 1 - j]:
            j += 1
        lines.append("diff chunk=%d at=%d old=%s new=%s" % (cid, i, x[i:len(x) - j].hex(), y[i:len(y) - j].hex()))
    return lines


def golden(path, out):
    lines, pending = [], []
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.strip()
        if line.startswith(("case ", "pre ", "R ", "error ", "gamesave ")):
            if line.startswith("gamesave "):
                line = "gamesave reached=" + line.split(" reached=")[1].split(" ")[0]
            if line.startswith("R "):
                line = line.split(" ret=")[0] + " ret=" + line.split(" ret=")[1].split()[0]
            if line.startswith("case "):
                # a case's output comes before its "case" line (the reads are printed at once)
                lines += [" ".join(line.split()[:2])] + pending
                pending = []
            else:
                pending.append(line)
    base = os.path.join(out, "base.bin")
    for name in ["rename", "null", "long"]:
        lines.append("save " + name)
        lines += diff(base, os.path.join(out, name + ".bin"))
    return "\n".join(lines)


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[0] == "spec":
        print(spec(a[1]))
    elif a[0] == "args":
        print(" ".join(STUBS))
    elif a[0] == "golden":
        sys.stdout.buffer.write((golden(a[1], a[2]) + "\n").encode())
