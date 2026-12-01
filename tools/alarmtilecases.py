# SPDX-License-Identifier: GPL-3.0-or-later
"""Emulator oracle for the tile virtuals of Person_alarm_tile 0x5DD420 (run 20, helper "alarm";
crates/sim/src/tick/tile_virtuals.rs, docs/systems/tick_stubs.md "Run 20"). 0x5DD420(5, 7, code 9, flags, mode)
runs for real on tiles with the REAL tile vtables, so slot +0x20 (kind: Tile_kind 0x61F7C0 / the linked part's
0x6B79A0) and slot +0xA8 (controller: Tile_controller 0x525700 / 0x6B7880 / the kind-6/7/8 controllers 0x52D030 /
0x55ED70 / 0x6FDAD0) are the original code. Two steps (ghidra.ps1 run from PowerShell):

    python -I tools/alarmtilecases.py spec > %TEMP%/alarmtile_spec.txt
    tools\\ghidra.ps1 -Proj 14 EmuCases.java re\\original %TEMP%\\alarmtile_spec.txt > %TEMP%\\alarmtile_out.txt
    python -I tools/alarmtilecases.py parse %TEMP%/alarmtile_out.txt > crates/sim/tests/alarm_tile_golden.txt

Layout: me 0x20000000 (class 0x1D, fake vtable 0x20105000: +0x5C -> stub 0x40102D, +0x60 -> stub 0x401032, both
logged with ECX and 2 args), tile T0 0x20600000 at (5, 7) with one person "obj" 0x20700000 (class 0x10) on its
list +0x20, tile T1 0x20601000 at (6, 7), controllers "ca" 0x20709000 (T0 +0x2C) and "cb" 0x2070A000 (T1 +0x2C),
class 0x1E. Map_tile_at 0x664D50 is overwritten by a routine: (5, 7) -> T0, (6, 7) -> T1, else 0; Tile_anchor
0x5C4610 by a routine that writes the case's anchor (ax, ay) and returns 1. A linked part's +0x6C = T1.

Golden line: "case <name> flags=<f> mode=<m> anchor=<ax>,<ay> t0=<class>,<kind>,<ctrl> t1=<class>,<kind>,<ctrl>
| calls=<who>/<slot>;..." with class plain / linked / anchored / street (tile_virtuals::TileClass), ctrl ca / cb /
- and t1=none when T1 is absent.
"""
import re
import sys

ME, VTP, OBJ = 0x20000000, 0x20105000, 0x20700000
T0, T1, CA, CB = 0x20600000, 0x20601000, 0x20709000, 0x2070A000
ST_5C, ST_60 = 0x40102D, 0x401032
MAP_TILE_AT, TILE_ANCHOR = 0x664D50, 0x5C4610

# class name -> a real vtable of it per kind
VT = {
    1: 0x77F710, 2: 0x781600, 3: 0x780AC0, 4: 0x781B58, 5: 0x77E140, 6: 0x77F8B0, 7: 0x77FAC8, 8: 0x781A10,
    9: 0x77FF68, 10: 0x7801B0, 0: 0x782040, 12: 0x780890,
}
LINKED = 0x781260


def cls_of(vt):
    if vt == LINKED:
        return "linked"
    kind = [k for k, v in VT.items() if v == vt][0]
    return {6: "anchored", 7: "anchored", 8: "anchored", 0: "street", 12: "street"}.get(kind, "plain")


# name, flags, mode, anchor, t0 (vt, kind byte, ctrl), t1 (vt, kind byte, ctrl) or None
CASES = []
for k in (1, 2, 3, 4, 5, 9, 10):
    CASES.append(("plain_k%d" % k, 1, 0, (5, 7), (VT[k], k, "ca"), None))
CASES += [
    ("plain_k3_noctrl", 1, 0, (5, 7), (VT[3], 3, "-"), None),
    ("plain_k3_mode1", 1, 1, (5, 7), (VT[3], 3, "ca"), None),
    ("plain_k3_flags2", 2, 0, (5, 7), (VT[3], 3, "ca"), None),
    ("linked_k3", 1, 0, (5, 7), (LINKED, 3, "ca"), (VT[3], 3, "cb")),
    ("linked_k9", 1, 0, (5, 7), (LINKED, 9, "ca"), (VT[9], 9, "cb")),
    ("linked_noctrl", 3, 1, (5, 7), (LINKED, 3, "ca"), (VT[3], 3, "-")),
    ("linked_anchor_street", 3, 0, (5, 7), (LINKED, 3, "ca"), (VT[0], 0, "cb")),
    ("linked_anchor_k12", 3, 0, (5, 7), (LINKED, 3, "ca"), (VT[12], 12, "cb")),
]
for k in (6, 7, 8):
    CASES += [
        ("anch_k%d_self" % k, 1, 0, (5, 7), (VT[k], k, "ca"), (VT[k], k, "cb")),
        ("anch_k%d_other" % k, 1, 0, (6, 7), (VT[k], k, "ca"), (VT[k], k, "cb")),
        ("anch_k%d_other_noctrl" % k, 1, 1, (6, 7), (VT[k], k, "ca"), (VT[k], k, "-")),
    ]
CASES += [
    ("anch_k8_to_plain", 1, 0, (6, 7), (VT[8], 8, "ca"), (VT[1], 1, "cb")),
    ("anch_k7_flags2", 2, 0, (6, 7), (VT[7], 7, "ca"), (VT[7], 7, "cb")),
]


def w(addr, val, size):
    return "w %x %x %d" % (addr, val & ((1 << (8 * size)) - 1), size)


def le(v):
    return list((v & 0xFFFFFFFF).to_bytes(4, "little"))


def code(addr, bs):
    return [w(addr + i, b, 1) for i, b in enumerate(bs)]


def map_routine():
    # mov eax,[esp+4]; mov ecx,[esp+8]; cmp ecx,7; jne zero; cmp eax,5; jne not5; mov eax,T0; ret 8;
    # not5: cmp eax,6; jne zero; mov eax,T1; ret 8; zero: xor eax,eax; ret 8
    return ([0x8B, 0x44, 0x24, 0x04, 0x8B, 0x4C, 0x24, 0x08, 0x83, 0xF9, 0x07, 0x75, 0x1A, 0x83, 0xF8, 0x05,
             0x75, 0x08, 0xB8] + le(T0) + [0xC2, 0x08, 0x00, 0x83, 0xF8, 0x06, 0x75, 0x08, 0xB8] + le(T1)
            + [0xC2, 0x08, 0x00, 0x31, 0xC0, 0xC2, 0x08, 0x00])


def anchor_routine(ax, ay):
    # mov eax,[esp+4]; mov dword [eax],ax; mov eax,[esp+8]; mov dword [eax],ay; mov eax,1; ret 8
    return ([0x8B, 0x44, 0x24, 0x04, 0xC7, 0x00] + le(ax) + [0x8B, 0x44, 0x24, 0x08, 0xC7, 0x00] + le(ay)
            + [0xB8, 0x01, 0x00, 0x00, 0x00, 0xC2, 0x08, 0x00])


def tile(addr, pos, t, ctrl_obj, other):
    vt, kind, ctrl = t
    out = [w(addr, vt, 4), w(addr + 4, pos[0], 1), w(addr + 5, pos[1], 1), w(addr + 7, kind, 1)]
    if ctrl != "-":
        out.append(w(addr + 0x2C, ctrl_obj, 4))
    if vt == LINKED:
        out.append(w(addr + 0x6C, other, 4))
    return out


def spec():
    out = []
    for name, flags, mode, (ax, ay), t0, t1 in CASES:
        out += ["case " + name, "func 5dd420", "this %x" % ME, "arg 5", "arg 7", "arg 9", "arg %x" % flags,
                "arg %x" % mode, w(ME, VTP, 4), w(ME + 0x0A, 0x1D, 1), w(VTP + 0x5C, ST_5C, 4),
                w(VTP + 0x60, ST_60, 4), "hitargs %x 2" % ST_5C, "stub %x:8:0" % ST_5C, "hitargs %x 2" % ST_60,
                "stub %x:8:0" % ST_60]
        out += code(MAP_TILE_AT, map_routine()) + code(TILE_ANCHOR, anchor_routine(ax, ay))
        for o, cls in ((OBJ, 0x10), (CA, 0x1E), (CB, 0x1E)):
            out += [w(o, VTP, 4), w(o + 0x0A, cls, 1)]
        out += tile(T0, (5, 7), t0, CA, T1) + [w(T0 + 0x20, OBJ, 4)]
        if t1 is not None:
            out += tile(T1, (6, 7), t1, CB, T1)
        out.append("end")
    print("\n".join(out))


def who(addr):
    return {ME: "me", OBJ: "obj", CA: "ca", CB: "cb"}.get(addr, "%x" % addr)


def tdesc(t):
    return "none" if t is None else "%s,%d,%s" % (cls_of(t[0]), t[1], t[2])


def parse(path):
    res, cur = {}, None
    for l in open(path, encoding="utf-8-sig", errors="replace"):
        l = l.strip()
        if l.startswith("case "):
            cur = l[5:]
            res[cur] = {"calls": [], "err": [], "done": False}
        elif cur is None:
            continue
        elif l.startswith("returned"):
            res[cur]["done"] = "returned true" in l
        elif l.startswith("hit "):
            m = re.match(r"hit (\w+) ecx=(\w+) args (\w+) (\w+)", l)
            if m:
                slot = {ST_5C: "5c", ST_60: "60"}[int(m.group(1), 16)]
                frm, code_ = int(m.group(3), 16), int(m.group(4), 16) & 0xFF
                assert frm == ME and code_ == 9, l
                res[cur]["calls"].append("%s/%s" % (who(int(m.group(2), 16)), slot))
        elif "ERROR" in l or "Exception" in l or l.startswith("STOPPED") or l.startswith("unhandled"):
            res[cur]["err"].append(l)
    print("# tools/alarmtilecases.py (EmuCases: Person_alarm_tile 0x5DD420 on real tile vtables);"
          " crates/sim/tests/alarm_tile_golden.rs")
    for name, flags, mode, (ax, ay), t0, t1 in CASES:
        r = res.get(name)
        if r is None or r["err"] or not r["done"]:
            print("# %s NO RESULT %s" % (name, (r or {}).get("err", [])[:2]))
            continue
        print("case %s flags=%d mode=%d anchor=%d,%d t0=%s t1=%s | calls=%s" % (
            name, flags, mode, ax, ay, tdesc(t0), tdesc(t1), ";".join(r["calls"]) or "-"))


if __name__ == "__main__":
    if sys.argv[1] == "spec":
        spec()
    else:
        parse(sys.argv[2])
