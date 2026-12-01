# SPDX-License-Identifier: GPL-3.0-or-later
"""Decrypt .xtx files (docs/formats/xtx.md): each u32 LE word XOR 0xFADEDEAF; for the 1-3 leftover bytes the game
NOTs the FIRST leftover byte once per leftover byte (its loop never advances: original bug, reproduced here).

    python -I tools/xtx.py <file.xtx> [out.txt]
    python -I tools/xtx.py --all <game_dir> <out_dir>
"""
import os
import struct
import sys


def decrypt(data):
    n = len(data) // 4
    out = bytearray(struct.pack("<%dI" % n, *(w ^ 0xFADEDEAF for w in struct.unpack_from("<%dI" % n, data))))
    rest = bytearray(data[4 * n:])
    for _ in range(len(rest)):
        rest[0] ^= 0xFF
    return bytes(out + rest)


if __name__ == "__main__":
    if sys.argv[1] == "--all":
        game, out = sys.argv[2], sys.argv[3]
        for dp, _, fs in os.walk(game):
            for f in fs:
                if f.lower().endswith(".xtx"):
                    rel = os.path.relpath(os.path.join(dp, f), game)
                    dst = os.path.join(out, os.path.splitext(rel)[0] + ".txt")
                    os.makedirs(os.path.dirname(dst), exist_ok=True)
                    open(dst, "wb").write(decrypt(open(os.path.join(dp, f), "rb").read()))
                    print(rel)
    else:
        d = decrypt(open(sys.argv[1], "rb").read())
        if len(sys.argv) > 2:
            open(sys.argv[2], "wb").write(d)
        else:
            sys.stdout.buffer.write(d)
