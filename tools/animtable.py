# SPDX-License-Identifier: GPL-3.0-or-later
"""The fake people animation table for emulator cases (run 29: game +0x858 is 0 in the emulator, which loads no
sprite tables, so every animation read 0 directions / frames and every walk step was 0; see
re/notes/run29_marker_handover.md). Same table as tools/markercase.py: all 256 animations have 8 directions of 6
frames, each frame stepping STEP sub-units. The Rust goldens use
`PeopleAnims { anims: vec![vec![vec![4; 6]; 8]; 256] }`.
"""
import struct

ANIM = 0x30400000
STEP = 4


def image(base=ANIM):
    """The table as bytes to load at `base`: 256 x {u32 0, u32 8 dirs, u32 -> dirs} at +0, 8 x {u32 0, u32 6
    frames, u32 0, u32 -> steps} at +0x1000, 6 step bytes (+2 zero) at +0x2000."""
    dirs, steps_at = base + 0x1000, base + 0x2000
    b = bytearray(0x2008)
    for k in range(256):
        struct.pack_into("<III", b, 12 * k, 0, 8, dirs)
    for k in range(8):
        struct.pack_into("<IIII", b, 0x1000 + 16 * k, 0, 6, 0, steps_at)
    b[0x2000:0x2006] = bytes([STEP] * 6)
    return bytes(b)


def spec_lines(game="g"):
    """EmuSteps / EmuMarker / EmuSquad spec lines that write the table and point game +0x858 at it."""
    dirs, steps_at = ANIM + 0x1000, ANIM + 0x2000
    return ["fill #%x %s" % (ANIM, ("00000000" "08000000" + struct.pack("<I", dirs).hex()) * 256),
            "fill #%x %s" % (dirs, ("00000000" "06000000" "00000000" + struct.pack("<I", steps_at).hex()) * 8),
            "fill #%x %s" % (steps_at, ("%02x" % STEP) * 6 + "0000"), "w %s+858 #%x 4" % (game, ANIM)]
