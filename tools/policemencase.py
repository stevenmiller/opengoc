# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 35 F: the new policemen of `Police_week` 0x56D5E0 in the emulator (EmuMarker.java), for
crates/sim/tests/run35_policemen.rs (re/notes/run35_aipaths_handover.md).

    python -I tools/policemencase.py spec > pm.spec
    tools\emustream.ps1 -Proj 16 -Out pm.out -ScriptDir <frozen scripts with the X-probe object dump> re\original \
        "re\extract\state\r34_week4_sadasd.01.bin" pm.spec Yre\notes\doors_r20.bin trig \
        J65fa4a:65fa4f J65fa55:65fa5a J65fa79:65fa7e J65fbe9:65fc21 J66071f:66072d X45cc70
    python -I tools/policemencase.py golden pm.out crates/sim/tests/run35_policemen/created.txt

The case runs `Week_end` 0x65FA00 whole (UI calls jumped over, as tools/week3case.py) on the kept file of the second
played week of sadasd.01. The X probe at the pool append 0x45CC70 needs a private EmuMarker patch (not committed):
after the X line's registers, " obj=" and the 0x98 bytes of the object `*[ESP+4]` (the list add gets a pointer to
the policeman pointer). "golden": the first dump of every object of type 0x11 whose id is new (not in `--ids`
before, default: 0x1D20..0x1D2F), decoded into the saved fields (the loaders 0x7126D0 / 0x5A3140 / 0x4A44A0 /
0x5D20C0 / 0x5194B0: actor bit bytes 0-12, `+0x64` bytes 0-11).
"""
import re
import struct
import sys

SPEC = """case pm
nodraws
readpre #9008e4 4
readpre #79d59c 4
pre 65fa00 g
readpre #9008e4 4
readpre #79d59c 4
func 573720
this g+29c*
read #9008e4 4
end"""


def fields(b):
    u32 = lambda o: struct.unpack_from("<I", b, o)[0]
    a24, a28, c64 = u32(0x24), u32(0x28), u32(0x64)
    bits = [a24 & 0x3F, a24 >> 6 & 3, a24 >> 8 & 7, a24 >> 11 & 1, a24 >> 12 & 7, a24 >> 15 & 1, a24 >> 24 & 7,
            a24 >> 16 & 0xF, a24 >> 20 & 0xF, a24 >> 30 & 3, a28 >> 7 & 1, a28 & 1, a28 >> 1 & 0xF]
    b64 = [c64 & 1, c64 >> 1 & 1, c64 >> 2 & 0x1F, c64 >> 8 & 7, c64 >> 11 & 1, c64 >> 12 & 1, c64 >> 13 & 7,
           c64 >> 16 & 1, c64 >> 17 & 1, c64 >> 18 & 1, c64 >> 19 & 1, c64 >> 20 & 3]
    j = lambda v: ",".join(str(x) for x in v)
    x, y = struct.unpack_from("<hh", b, 4)
    return ("pm id=%x kind=%x spr=%d e=%s pos=%d,%d,%d,%d h=%s f=%s att=%s face=%d,%d home=%d,%d tick=%d f4c=%d "
            "life=%d bits=%s route=%d f58=%d anim=%d f60=%d b64=%s street=%d f70=%s b90=%d") % (
        u32(0x40), b[0xA], struct.unpack_from("<H", b, 0xC)[0], j(b[0xE:0x12]), x, y, b[8], b[9], j(b[0x18:0x1C]),
        j(b[0x1C:0x20]), j(b[0x20:0x24]), b[0x3C], b[0x3D], b[0x3E], b[0x3F], b[0x44], b[0x4C], a24 >> 27 & 7, j(bits),
        int(u32(0x54) != 0), b[0x58], b[0x59], b[0x60], j(b64), b[0x6C], j(b[0x70:0x74]), b[0x90])


def golden(emu, dst, lo=0x1D20, hi=0x1D30):
    out, seen = [], set()
    for ln in open(emu, errors="replace"):
        m = re.search(r"obj=([0-9a-f]+)", ln)
        if not ln.startswith("X ") or not m:
            continue
        b = bytes.fromhex(m.group(1))
        i = struct.unpack_from("<I", b, 0x40)[0]
        if b[0xA] == 0x11 and lo <= i < hi and i not in seen:
            seen.add(i)
            out.append(fields(b))
    open(dst, "w", newline="\n").write("\n".join(out) + "\n")
    print(len(out), "policemen")


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[0] == "spec":
        print(SPEC)
    elif a[0] == "golden":
        golden(a[1], a[2])
