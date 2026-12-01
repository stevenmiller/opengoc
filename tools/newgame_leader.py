# SPDX-License-Identifier: GPL-3.0-or-later
# Builds the front end's gang-leader record (the launch block's player record 0, 0x54 bytes) as hex text, for
# tools/newgame_emu.ps1. The layout is docs/systems/new_game.md: +0x21 first name, +0x2F second name, +0x3D nickname
# (each a NUL-terminated string in 13 bytes), +0x00 bit 0 sex, +0x01 bits 0-3 name group, +0x0C face bits 0-14;
# every other byte 0. The field values are arguments, so no game text enters the repo.
#
#   python tools\newgame_leader.py out.hex <first> <second> <nick> [sex] [group] [face-hex]
import sys

RECORD = 0x54
FIRST, SECOND, NICK = 0x21, 0x2F, 0x3D


def build(first, second, nick, sex=0, group=0, face=0):
    r = bytearray(RECORD)
    for off, s in ((FIRST, first), (SECOND, second), (NICK, nick)):
        b = s.encode("latin-1")
        if len(b) > 12:
            raise SystemExit(f"name longer than 12 characters: {s!r}")
        r[off:off + len(b) + 1] = b + b"\0"
    r[0] = sex & 1
    r[1] = group & 0xF
    r[0x0C:0x10] = (face & 0x7FFF).to_bytes(4, "little")
    return bytes(r)


def main(argv):
    if len(argv) < 4:
        raise SystemExit(__doc__ or "usage: newgame_leader.py out.hex first second nick [sex] [group] [face-hex]")
    out, first, second, nick = argv[0], argv[1], argv[2], argv[3]
    sex = int(argv[4]) if len(argv) > 4 else 0
    group = int(argv[5]) if len(argv) > 5 else 0
    face = int(argv[6], 16) if len(argv) > 6 else 0
    rec = build(first, second, nick, sex, group, face)
    with open(out, "w", encoding="ascii", newline="\n") as f:
        f.write(rec.hex())
    print(f"{out}: {len(rec)} bytes")


if __name__ == "__main__":
    main(sys.argv[1:])
