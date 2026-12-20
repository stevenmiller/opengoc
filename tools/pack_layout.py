# SPDX-License-Identifier: GPL-3.0-or-later
"""Independent book v1. No image of a program is read or emitted.

The record IDs and strides are the requests made by org_rec and the organiser
page loaders. Each entry is member, kind, hexadecimal offsets (optionally
:decimal-count:hex-stride). Aliases share storage; a button includes a sprite
and a group owns its whole slot. Positions below are a new flow layout.
"""
from pathlib import Path
import struct

MAGIC = b"OGBOOK1\n"
BASE = 0x7A5A68
STRIDE = 0x4CF0
LT = 0x7AA7B0
COMMON = 0x7AB000
CLIP = 0x7AC8E0
JOB = 0x7ACC48
OPTIONS = 0x7AF078
FIELDS = (
    (0x7AA7B0, "Btn", "e4:5:e 4cc 608:5:e 7ce 7dc 81a"),
    (0x7AA7B0, "Pos", "cc:6:4 716 78c"),
    (0x7AA7B0, "Spr", "16 1c 20 26 90 be 12a 238:110:6 58e 594 598 5da 64e 654 670:8:e 71a 736"),
    (0x7AA7B0, "Text", "34:5:14 96 aa 130:11:18 4da:9:14 59e:3:14 5e0 5f4"),
    (0x7AB000, "Btn", "16 24 8c 9a 15e 16c 180:10:e"),
    (0x7AB000, "Pos", "32 4e 52 a8 b6 ba"),
    (0x7AB000, "Spr", "10 3a:3:e 86 b0 be 17a"),
    (0x7AB000, "Text", "21a:8:14"),
    (0x7AB460, "Btn", "85e:5:e 8ce 8dc 91e 932 940"),
    (0x7AB460, "Pos", "8ea 8ee 8f8 8fc"),
    (0x7AB460, "Spr", "0:4:6 52:10:6 96 9c a8 dc:3:6 128:10:6 16c 172 17e 1b2:3:6 1fe:10:6 242 248 254 288:3:6 2d4:10:6 318 31e 32a 4ae 5bc:110:6 8ba 8c8 8f2 900"),
    (0x7AB460, "Text", "16:3:14 b4 c8 ec:3:14 18a 19e 1c2:3:14 260 274 298:3:14 336 34a 4b4:11:18"),
    (0x7ABDE8, "Btn", "87a:5:e 92c 950 95e 9a4"),
    (0x7ABDE8, "Spr", "0:4:6 a8 ae dc:3:6 17e 184 1b2:3:6 254 25a 288:3:6 32a 330 4ae 5bc:110:6"),
    (0x7ABDE8, "Text", "16:3:14 c8 ec:3:14 19e 1c2:3:14 274 298:3:14 34a 4b4:11:18"),
    (0x7AC7F0, "Btn", "28"),
    (0x7AC890, "Btn", "28"),
    (0x7AC890, "Spr", "36"),
    (0x7AC8E0, "Btn", "1cc:3:e"),
    (0x7AC8E0, "Spr", "0 6 2de:22:6"),
    (0x7AC8E0, "Text", "1f6 202:11:14"),
    (0x7ACC48, "Btn", "c:9:e 98 110:9:e 19c 27e 28c"),
    (0x7ACC48, "Pos", "21c 220 238 23c"),
    (0x7ACC48, "Spr", "0 6 10a 1fa 224 240 270"),
    (0x7ACC48, "Text", "a6:4:14 1aa:4:14"),
    (0x7ACEE8, "Btn", "c6:3:e 134 142 1b0:5:e 454 462"),
    (0x7ACEE8, "Pos", "54 58 27c 280 2d0 2d4 316 31a 35c 360 3a2 3a6 3e8 3ec"),
    (0x7ACEE8, "Spr", "10:3:6 20 26 32 38 46 98 f0:10:6 1aa 25a 25e:3:c 284 2ae 2b2:3:c 2f4 2f8:3:c 33a 33e:3:c 380 384:3:c 3c6 3ca:3:c 44e 4d4 4d8 4de"),
    (0x7ACEE8, "Text", "5c:3:14 9e b2 1f6:5:14 292:6:46 470:3:14 4e8:7:14"),
    (0x7AD460, "Btn", "c 1a c8"),
    (0x7AD460, "Pos", "28 2c 90 94"),
    (0x7AD460, "Spr", "0 6 30 8a 98 fa fe 14e 152 1a2 1a6 1f6 1fa 24a 24e 29e 2a2"),
    (0x7AD460, "Text", "10a:3:14 15e:3:14 1b2:3:14 206:3:14 25a:3:14 2ae:3:14"),
    (0x7AD758, "Btn", "cc:4:e 1c2 1d0 28c 2da"),
    (0x7AD758, "Pos", "5a 5e"),
    (0x7AD758, "Spr", "10:3:6 20:3:6 38 3e 4c 9e 104:10:6 22c 232 236 29a 2d4 44e 452 4d6:4:6"),
    (0x7AD758, "Text", "62:3:14 a4 b8 23c:4:14 2a8 2c0 2e8:9:18 3bc:7:14 46c 480 4ae 4c2 4f0:4:18 54c 560"),
    (0x7ADFB0, "Btn", "38 46 f4"),
    (0x7ADFB0, "Pos", "54 58 bc c0"),
    (0x7ADFB0, "Spr", "2c 32 5c b6 c4 102 11c 454 45a"),
    (0x7ADFB0, "Text", "108 124:3:18 168 180 194 1ac 1c0 1d8:3:14 218 22c 244 258 270 284 29c 2b0 2c8 2dc 2f4 308 320 334 34c 360 378 38c:3:18 3d0 3e8 3fc 414 428 440"),
    (0x7AE410, "Btn", "c:12:e f2 106:6:e 160 16e 1a6 1b4 1d0 1f2:3:e 242:4:e 280:4:e"),
    (0x7AE410, "Pos", "b4 b8 ca:5:8 17c 180 18a 18e 22a:3:8"),
    (0x7AE410, "Spr", "6 bc 100 15a 184:3:e 1ec 27a"),
    (0x7AE6E0, "Btn", "6:12:e f2:6:e"),
    (0x7AE6E0, "Pos", "ae b2 c4:10:4 146:6:4"),
    (0x7AE6E0, "Spr", "0 b6 ec"),
    (0x7AEBC8, "Btn", "d2:10:e 48e 49c"),
    (0x7AEBC8, "Pos", "464 468 472 476"),
    (0x7AEBC8, "Spr", "10 26 2c 30 36 c6 cc 15e:25:6 22a:3:6 244:4:e 29a:5:24 3b0 442 46c 488"),
    (0x7AEBC8, "Text", "3c:4:14 3b6:7:14"),
    (0x7AF078, "Spr", "136 19c 1a2"),
    (0x7AF078, "Text", "1bc:24:14 3b0:4:14"),
)
# Each pair names x and y vectors. List IDs are shared by both page sizes.
VECTORS = [(0x7AB2D0, 0x7AB2E8), (0x7AB300, 0x7AB320), (0x7AB340, 0x7AB358),
           (0x7AB370, 0x7AB388), (0x7AB3A0, 0x7AB3B0), (0x7AB3E8, 0x7AB3F8),
           (0x7AB408, 0x7AB418), (0x7AB3C8, 0x7AB3D8), (0x7AB438, 0x7AB43C),
           (0x7AB440, 0x7AB448), (0x7AB450, 0x7AB458)]


def offsets(spec):
    for field in spec.split():
        start, *run = field.split(":")
        count, step = (int(run[0]), int(run[1], 16)) if run else (1, 0)
        for i in range(count):
            yield int(start, 16) + i * step


def sizes():
    # Only the frame dimensions of the project's artwork are needed.
    table = {}
    for line in Path(__file__).with_name("ui_art").joinpath("sprites.tsv").read_text(encoding="ascii").splitlines():
        if line and not line.startswith("#"):
            res, file, index, w, h, _, _ = line.split("\t")
            if file != "flags":
                table[int(res), int(file), int(index)] = int(w), int(h)
    return table


def book():
    frames = sizes()
    data = bytearray(LT + STRIDE - BASE)
    for width in (800, 640):
        def scale(n):
            return n * width // 800

        def put(addr, fmt, *args):
            at = addr - BASE - (STRIDE if width == 640 else 0)
            if at < 0:
                raise ValueError("layout address below book")
            struct.pack_into("<" + fmt, data, at, *args)

        # Pack tabs sit above two paper sheets. Keep live rows inside the
        # sheets; the outside strips take vertical tool and roster buttons.
        right = 800 - frames[800, 3, 0][0] - 52
        left = 800 - right - frames[800, 3, 0][0]
        top = frames[800, 0, 0][1] + 2
        height = frames[800, 3, 0][1] - 8
        pane = frames[800, 3, 0][0] - 8
        for addr in (0x7AC7A0, 0x7AC840, 0x7AC7F0, 0x7AC890):
            x = left if addr in (0x7AC7A0, 0x7AC840) else right
            put(addr, "4h", *map(scale, (x, top, right + pane - x, height)))
        put(OPTIONS + 0x12E, "H", scale(height // 2))

        # The two strips have different tab widths. Use cumulative frame
        # widths, not a uniformly scaled approximation of the large strip.
        for k, (xs, ys) in enumerate(VECTORS):
            limit = min((ys - xs) // 2, 11)
            for i in range(limit):
                if k in (4, 9):
                    x, y = sum(frames[width, 0 if k == 4 else 2, j][0] for j in range(1, min(i, 4) + 1)), 0
                elif k in (0, 7, 10):
                    # Side tabs stack vertically, including the three
                    # unattached slots under the five diplomacy tabs.
                    pitch = {0: 65, 7: 66, 10: 68}[k] if width == 800 else 53
                    x, y = (3, 3+i*pitch) if width == 800 else (6, 5+i*pitch)
                elif k == 5:
                    # Staff sockets in ui_art/pieces.stack. Allow room
                    # for the full pressed frame, including its border.
                    x, y = (20, 49+44*i) if width == 800 else (17, 34+37*i)
                elif k == 6:
                    # The compact resource art has a transparent header.
                    x, y = (3, 9+41*i) if width == 800 else (6, 48+32*i)
                elif k == 1:
                    x, y = scale(3), scale(10+36*i)
                elif k == 2:
                    x, y = (26, 6+44*i) if width == 800 else (26, 2+36*i)
                else:
                    file, frame = {3: (26, 1), 8: (7, 0)}[k]
                    x, y = 0, i * (frames[width, file, frame][1] + scale(1))
                put(xs + 2*i, "H", x)
                put(ys + 2*i, "H", y)

        def sprite(addr, x, y, file, frame):
            put(addr, "hhBB", scale(x), scale(y), file, frame)

        def button(addr, x, y, file, faces):
            put(addr, "hh4B3H", scale(x), scale(y), file, *faces, 0, 0, 0)

        def label(addr, x, y, w, h=16):
            put(addr, "4h6B", *map(scale, (x, y, w, h)), 1, 0, 2, 0, 3, 0)

        for member, kind, spec in FIELDS:
            on_right = member in (COMMON, 0x7AB460, 0x7ABDE8, CLIP, JOB, 0x7AD460, 0x7ADFB0, 0x7AE410, OPTIONS)
            origin = (right if on_right else left) + 8
            for i, off in enumerate(offsets(spec)):
                addr = member + off
                if kind == "Text":
                    # Two columns of twenty rows on ledger pages.
                    x, y = origin + 136 * (i // 20), top + 42 + (i % 20) * 18
                    if member == CLIP:
                        x, y = origin + 18, top + 54 + i * 26
                    if member == OPTIONS:
                        x, y = left + 120 + (i % 2) * 220, top + 30 + (i // 2) * 24
                    label(addr, x, y, 128)
                elif kind == "Btn":
                    # Shared command bar: six keys per line, centred on a page.
                    col, row = i % 6, i // 6
                    x, y = origin + col * 42, top + height - 40 - 32 * row
                    # The compact bank omits six frames before the arrows.
                    file, first = 0, (117 if width == 800 else 111) + 3*(i % 2)
                    faces = (first, first + 1, first + 2)
                    if member == JOB:
                        key = (off - (0x110 if off >= 0x110 else 0xC)) // 14
                        if 0 <= key < 6:
                            first = (0, 1, 2, 3, 93, 4)[key]
                            file, faces = 7, (first, first + 5, first + 10) if first < 5 else (93, 94, 95)
                            x, y = origin + key * 42, top + height - 46
                    if member in (0x7AB460, 0x7ABDE8):
                        # Five actions and three list controls below the cards.
                        # The pay popup has its own pair of arrows.
                        popup = (0x8CE, 0x8DC) if member == 0x7AB460 else (0x92C,)
                        if off not in popup:
                            slot = i if i < 5 else i - len(popup)
                            x, y = right+72+slot*32, top+498
                    button(addr, x, y, file, faces)
                elif kind == "Pos":
                    size = off in (0xD8, 0xDC, 0xE0) if member == LT else i % 2 == 1
                    xy = (80, 18) if size else (origin + 8, top + 64 + 20 * i)
                    put(addr, "hh", *map(scale, xy))
                else:
                    # Shared card furniture: a paper base and small markers.
                    x, y = origin + (i % 10) * 23, top + 12 + ((i // 10) % 18) * 20
                    frame = 25 if i == 0 else 23
                    if member == LT and 0x238 <= off < 0x4CC:
                        star = (off - 0x238) // 6
                        x, y = origin + 122 + star % 5 * 20, top + 202 + star // 10 * 18
                        frame = 3 if star % 10 < 5 else 4
                    sprite(addr, x, y, 1, frame)

        # Main card: portrait and identity, pay strip, tools, skills and rows.
        for off, x, y, file, frame in [(0x16, 8, 8, 1, 25), (0x1C, 14, 13, 1, 1),
                                      (0x20, 10, 10, 0, 5), (0x26, 66, 59, 1, 30),
                                      (0x90, 12, 104, 1, 22), (0xBE, 16, 108, 1, 5),
                                      (0x12A, 8, 190, 1, 2), (0x58E, 8, 8, 1, 25)]:
            sprite(LT + off, left+x, top+y, file, frame)
        for i in range(5):
            # Only three name records. A fifth would overwrite the
            # first half-word of the pay strip at +0x90.
            if i < 3:
                label(LT + 0x34 + 20*i, left+122, top+18+16*i, 136)
            first = (6, 9, 15, 12, 18)[i]
            button(LT + 0xE4 + 14*i, left+16+44*i, top+148, 0, (first, first+1, first+2))
        # Counters on one line, wages on the strip beneath them.
        for i in range(3):
            put(LT + 0xCC + 4*i, "hh", scale(left+124+42*i), scale(top+70))
            put(LT + 0xD8 + 4*i, "hh", scale(38), scale(24))
        for i in range(2):
            label(LT + 0x96 + 20*i, left+36+104*i, top+114, 90)
        for i in range(11):
            label(LT+0x130+24*i, left+16, top+202+18*i, 106)
        for i in range(9):
            label(LT+0x4DA+20*i, left+20, top+204+i*22, 218)
        for i in range(8):
            sprite(LT+0x670+14*i, 12, top+19+65*i, 1, 67 if width == 800 else 66)
        # The detail panel is drawn even without a selection. Leave the
        # portraits exposed and put skills in three columns below them.
        for member in (0x7AB460, 0x7ABDE8):
            x = right + 72
            sprite(member, right, top, 3, 0)
            sprite(member+0x4AE, x, top+367, 1, 54)
            for i in range(11):
                sx, sy = x+96*(i%3), top+368+32*(i//3)
                label(member+0x4B4+24*i, sx, sy, 94, 13)
                for star in range(10):
                    sprite(member+0x5BC+60*i+6*star, sx+19*(star%5), sy+13, 1, 3 if star < 5 else 4)
            for row in range(4):
                y = top + 2 + row * 91
                card = member + row * 0xD6
                sprite(card+6, x, y, 3, 4)
                sprite(card+12, x, y, 1, 55)
                sprite(card+18, x+4, y+4, 3, 1)
                for line in range(3):
                    label(card+0x16+20*line, x+106, y+4+16*line, 138)
                sprite(card+0xA8, x+4, y+4, 3, 1)
                label(card+0xC8, x+164, y+54, 74)
                if member == 0x7AB460:
                    label(card+0xB4, x+106, y+54, 56)
                    for star in range(10):
                        sprite(card+0x52+star*6, x+106+star%5*20, y+72, 1, 3 if star < 5 else 4)
                else:
                    sprite(card+0xAE, x+106, y+50, 1, 27)

        for off, frame in ((0x15E, 123), (0x16C, 121)):
            button(COMMON+off, right+pane+6, 0 if frame == 121 else (554 if width == 800 else 532), 2, (frame, frame+1, frame))
        for i in range(2):
            sprite(OPTIONS+0x19C+6*i, left+104+i*74, top+104, 0, 31)

        # Each jobs view shares the same sheet and button order.
        for base in (JOB, JOB+0x104):
            sprite(base if base == JOB else base+6, right+12, top+height-186, 7, 46)
            if base == JOB:
                sprite(base+6, right+114, top+height-194, 3, 2)
            for line in range(4):
                label(base+0xA6+line*20, right+26, top+height-170+22*line, 212)
        sprite(CLIP, right+6, top+14, 5, 154)
        sprite(CLIP+6, right+136, top+8, 3, 2)
        for i in range(11):
            label(CLIP+0x202+i*20, right+152, top+56+i*22, 132)
        for member, off, file, frame in [
            (0x7AD758, 0x29A, 14, 0), (0x7AD758, 0x2D4, 14, 1),
            (0x7AE6E0, 0, 17, 0),
            (0x7AEBC8, 0x10, 25, 0), (0x7AD460, 0, 10, 17),
        ]:
            sprite(member+off, right if member in (0x7ADFB0, 0x7AD460) else left, top, file, frame)

        # The ledger's narrow header is drawn last. Keep the paper behind
        # the figures and pair each amount with its own description.
        ledger = 0x7ADFB0
        sprite(ledger+0x2C, right, top, 15, 1)
        sprite(ledger+0x11C, right, top, 15, 0)
        sprite(ledger+0x102, right+8, top+4, 15, 2)
        label(ledger+0x108, right+24, top+12, 150)
        rows = [(0x124, None), (0x13C, 0x154), (0x168, 0x180), (0x194, 0x1AC),
                (0x1C0, 0x1D8), (None, 0x1EC), (0x200, 0x218), (0x22C, 0x244),
                (0x258, 0x270), (0x2DC, 0x2F4), (0x308, 0x320), (0x38C, None),
                (0x3A4, 0x3BC), (0x3D0, 0x3E8), (0x3FC, 0x414), (0x334, 0x34C),
                (0x360, 0x378), (0x428, 0x440), (0x284, 0x29C), (0x2B0, 0x2C8)]
        for row, (what, value) in enumerate(rows):
            y = top + 50 + row * ((height-84) // len(rows))
            if what is not None:
                label(ledger+what, right+34, y, 122)
            if value is not None:
                label(ledger+value, right+176, y, 124)
        button(ledger+0xF4, right+pane-34, top+8, 13, (17, 17, 17))

        # Drag actions use zone IDs as commands. Both views of an item
        # share a row; the record's first six bytes are also its picture.
        for member, start, vehicle, zone, x in ((0x7AE6E0, 6, 0xF2, 0xE9, left), (0x7AE410, 12, 0x1F2, 0xF5, right)):
            for row in range(6):
                for base, stride, face in [(start, 28, 37+row*2), (vehicle, 14, 49+row*2)]:
                    if base == vehicle and row >= 3:
                        continue
                    addr = member + base + row*stride
                    button(addr, x+48, top+52+row*66, 16, (face, face+1, face))
                    put(addr+8, "H", zone+row*2)

        def rail(addr, x, y, vector, file, bg, first, count, dim=None):
            if dim is None:
                dim = first+count
            put(addr, "hh6B3H", scale(x), scale(y), vector, file, bg, first, dim, count, 0, 0, 0)

        rail(LT, left, 0, 4, 0, 0, 1, 4, 1)
        rail(COMMON, right, 0, 9, 2, 0, 1, 4, 1)
        rail(LT+0x660, 4, top+2, 0, 0, 30, 63, 8, 71)
        rail(LT+0x7EA, right-88, top, 5, 0, 82, 41, 6)
        rail(LT+0x7FA, right-88, top, 5, 0, 83, 53, 4)
        # Stack resources below the longest staff column. The normal
        # faces are painted into the rail, so move the whole group.
        rail(LT+0x828, right-70, 390 if width == 800 else 342, 6, 16, 0, 1, 3)
        rail(COMMON+0xEE, right+pane-42, top, 5, 2, 41, 20, 4, 20)
        rail(COMMON+0x10E, right+pane-42, top+204, 5, 2, 41, 11, 4, 11)
        for i, (bg, first, n) in enumerate([(28, 93, 7), (29, 30, 5), (42, 43, 5), (53, 54, 6)]):
            rail(COMMON+0x11E+16*i, right+pane-68, top, 2, 2, bg, first, n, 36 if bg == 29 else first+n)
        for addr in (COMMON+0x2BA, 0x7ABDE8+0x940):
            rail(addr, right, top+2, 2, 2, 107, 108, 3)
        rail(0x7AB460+0x90E, right, top, 2, 2, 66, 67, 11)
        for addr in (0x7AC7F0, 0x7AC890):
            rail(addr+8, right+pane+10, top, 1, 4, 0, 1, 3)
            rail(addr+24, right+pane+10, top+108, 1, 4, 7, 8, 10)
            button(addr+40, right+pane-46, top+4, 0, (41, 42, 41))
        # The selected tool needs an outline, not the default card background.
        sprite(0x7AC890+0x36, 0, 0, 4, 28)
        rail(0x7ACEE8+0x150, right-88, top, 5, 9, 0, 2, 6)
        rail(0x7ACEE8+0x160, right-88, top, 5, 9, 1, 14, 4)
        rail(0x7AD460+0xEA, right, top, 2, 11, 0, 1, 11)
        rail(0x7AD758+0x1DE, right-88, top, 5, 13, 0, 2, 5)
        rail(0x7AD758+0x1EE, right-88, top, 5, 13, 1, 12, 1)
        rail(0x7AEBC8+0x16, 4, top+2, 7, 24, 0, 1, 5)
        rail(0x7AEBC8+0x360, right-88, top, 5, 24, 32, 33, 1)
        rail(0x7AEBC8+0x370, 4, top+334, 10, 24, 35, 39, 3)

        # Filter groups share the pack's wide clipboard art. The sub-rails
        # are alternatives on a single strip, not consecutive rows.
        rail(CLIP+12, right, top, 3, 5, 195, 196, 3)
        for off, bg, count, runs in [
            (0x1C, 0, 8, [(17, 7), (32, 3), (39, 1), (42, 7), (57, 4), (66, 1), (69, 4), (78, 3)]),
            (0xAC, 85, 7, [(100, 8), (117, 8), (134, 8), (151, 6), (164, 7), (179, 7), (194, 7)]),
            (0x12C, 209, 7, [(0, 6), (32, 3), (42, 7), (57, 4), (66, 1), (69, 4), (78, 3)]),
            (0x1AC, 224, 2, []), (0x1BC, 229, 5, []),
        ]:
            rail(CLIP+off, right+42, top, 3, 26, bg, bg+1, count)
            for i, (start, n) in enumerate(runs):
                rail(CLIP+off+16*(i+1), right+112, top, 3, 29 if start == 0 else 26, start, start+1, n)

    # The small payment popover has one unpaired record set.
    width = 800
    sprite(BASE, 0, 0, 12, 0)
    button(BASE+6, 8, 8, 12, (12, 13, 12))
    button(BASE+20, 8, 48, 12, (14, 15, 14))
    sprite(BASE+56, 0, 0, 12, 0)
    for off in (0x22, 0x3E):
        put(BASE+off, "4h", 32, 20, 86, 26)
        sprite(BASE+off+8, 32, 20, 12, 1)
    return MAGIC + data
