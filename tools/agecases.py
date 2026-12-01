# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator oracle for the list +0x24 part of Game_object_by_id 0x664E30 (the id lookup age filter, run 12 helper
"run12_age"; Rust: `sim::world::id_lookup_findable`). Two steps (ghidra.ps1 run directly from PowerShell):

    python -I tools/agecases.py spec > %TEMP%/age_spec.txt
    tools\\ghidra.ps1 -Proj 5 EmuCases.java re\\original %TEMP%\\age_spec.txt > %TEMP%\\age_out.txt
    python -I tools/agecases.py parse %TEMP%/age_out.txt > crates/sim/tests/id_lookup_age_golden.txt

The jump hook 0x664E3D -> 0x665143 skips the other lists (after the prologue: EDI = game, ESI = id), so only the
list +0x24 loop runs, with the real `Actor_is_active` 0x5A4710 (thunk 0x405BFF, byte +0x50).
Layout: game 0x20000000 (+0x24 -> nodes 0x20010000 + 0x10*i {object, next}), objects 0x20030000 + 0x100*k
(+0x0A type byte, +0x24 bit word, +0x40 id, +0x50 victim byte). Golden line:
name id | objects "type:bits24:victim:id" | index of the returned object (-1 = NULL).
"""
import sys

GAME, NODE, OBJ = 0x20000000, 0x20010000, 0x20030000

# name, id asked, objects [(type, +0x24, +0x50, id)]
CASES = [
    ("age0", 0x1555, [(0x1D, 0x0000001A, 0, 0x1555)]),
    ("age1", 0x1555, [(0x1D, 0x4000001A, 0, 0x1555)]),
    ("age2", 0x1555, [(0x1D, 0x8000001A, 0, 0x1555)]),
    ("age3", 0x1555, [(0x1D, 0xC000001A, 0, 0x1555)]),
    ("age2_victim", 0x1555, [(0x1D, 0x8000001A, 1, 0x1555)]),
    ("age2_victim_ff", 0x1555, [(0x1D, 0x8000001A, 0xFF, 0x1555)]),
    ("age2_life3", 0x1555, [(0x1D, 0x9800841A, 0, 0x1555)]),
    ("age1_life3", 0x1555, [(0x1D, 0x5800841A, 0, 0x1555)]),
    ("type_0e", 0x1555, [(0x0E, 0x00000000, 0, 0x1555)]),
    ("type_0f_age2", 0x1555, [(0x0F, 0x80000000, 0, 0x1555)]),
    ("type_0f_age0", 0x1555, [(0x0F, 0x00000000, 0, 0x1555)]),
    ("type_03", 0x1555, [(0x03, 0x00000000, 0, 0x1555)]),
    ("other_id", 0x1556, [(0x1D, 0x0000001A, 0, 0x1555)]),
    ("first_aged_second_ok", 0x1555, [(0x1D, 0x8000001A, 0, 0x1555), (0x1C, 0x4000001A, 0, 0x1555)]),
    ("three_aged", 0x1555, [(0x1D, 0x8000001A, 0, 0x1555), (0x1C, 0x8000001A, 0, 0x1555), (0x1D, 0x8000001A, 0, 0x1555)]),
    ("first_ok", 0x1555, [(0x1C, 0x0000001A, 0, 0x1555), (0x1D, 0x0000001A, 0, 0x1555)]),
    ("empty", 0x1555, []),
]


def w(addr, val, size):
    return "w %x %x %d" % (addr, val & ((1 << (8 * size)) - 1), size)


def spec():
    out = []
    for name, oid, objs in CASES:
        out += ["case " + name, "func 664e30", "this %x" % GAME, "arg %x" % oid, "jump J664e3d:665143"]
        out += [w(GAME + 0x24, NODE if objs else 0, 4)]
        for i, (t, b24, vic, i_d) in enumerate(objs):
            n, o = NODE + 0x10 * i, OBJ + 0x100 * i
            out += [w(n, o, 4), w(n + 4, NODE + 0x10 * (i + 1) if i + 1 < len(objs) else 0, 4)]
            out += [w(o + 0x0A, t, 1), w(o + 0x24, b24, 4), w(o + 0x40, i_d, 4), w(o + 0x50, vic, 1)]
        out += ["end"]
    print("\n".join(out))


def parse(path):
    import re
    ret, cur = {}, None
    for l in open(path, encoding="utf-8-sig", errors="replace"):
        l = l.strip()
        if l.startswith("case "):
            cur = l[5:]
        elif cur and l.startswith("returned"):
            m = re.search(r"returned (\w+) EAX=(\w+)", l)
            ret[cur] = int(m.group(2), 16) if m.group(1) == "true" else None
    print("# Game_object_by_id 0x664E30, list +0x24 part, in the emulator (tools/agecases.py)")
    for name, oid, objs in CASES:
        r = ret.get(name)
        if r is None:
            print("# %s FAILED" % name)
            continue
        idx = -1 if r == 0 else (r - OBJ) // 0x100
        ob = " ".join("%x:%x:%x:%x" % o for o in objs) or "none"
        print("%s %x | %s | %d" % (name, oid, ob, idx))


if __name__ == "__main__":
    spec() if sys.argv[1] == "spec" else parse(sys.argv[2])
