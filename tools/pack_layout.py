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
LAW = 0x7ACEE8
LAW_R = 0x7AD460
GANGS = 0x7AEBC8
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


def sizes(offsets=False):
    # Only the frame dimensions of the project's artwork are needed (with `offsets`, the frames' draw offsets).
    table = {}
    for line in Path(__file__).with_name("ui_art").joinpath("sprites.tsv").read_text(encoding="ascii").splitlines():
        if line and not line.startswith("#"):
            res, file, index, w, h, dx, dy = line.split("\t")
            if file != "flags":
                table[int(res), int(file), int(index)] = (int(dx), int(dy)) if offsets else (int(w), int(h))
    return table


def stack_slot(width, i, team=False):
    """Shared column vector: align the key painted by fittings.rails with its loose cover."""
    from ui_art.layout import SIZES, rail_key

    res = str(width)
    bg = 114 if team else 107
    def origin(cover):
        dx, dy = SIZES[res, 2, cover or bg][2:]
        x, y, _ = rail_key(res, 2, bg, i, cover)
        return x + dx, y + dy

    x, y = origin(None)
    cx, cy = origin(bg+1)
    return x - cx, y - cy


# Every record the book writes, as (address, kind, book offset): kind "btn", "group" or "text" (filled by book()).
WRITTEN = []
# Where each kind keeps its help and tooltip ids (u16 each).
ID_FIELDS = {"btn": (0xA, 0xC), "group": (0xC, 0xE), "text": (0x10, 0x12)}


def twin(width, file, frame):
    """The frame number of an 800 sprite in the set of `width` (some 640 banks number their sprites differently)."""
    if width == 800:
        return frame
    import sys
    folder = str(Path(__file__).with_name("ui_art"))
    if folder not in sys.path:
        sys.path.insert(0, folder)
    from catalog import ALIGN_640
    back = {v: k for k, v in ALIGN_640.get(file, {}).items()}
    return back.get(frame, frame)


def staff_keys(put, frames, width, rail_x, orders, reports):
    """0x46FD00: two discs straddle the rail head. Keep their transparent hit margins apart."""
    rx = rail_x + (26 if width == 640 else 32)
    for addr, first, x in ((orders, 38, rx-frames[width, 0, 38][0]), (reports, 35, rx)):
        y = 58 if width == 640 else 68
        put(addr, "hh4B3H", x, y-frames[width, 0, first][1]//2,
            0, first, first+1, first+2, 0, 0, 0)


def lawyer_page(width, frames, sprite, button, label, put, left, right, top, height, pane):
    """The Lawyer page: the staff card, the column buttons, the report cards and the right page (800 units)."""
    def pic(addr, x, y, file, frame):
        sprite(addr, x, y, file, twin(width, file, frame))

    def key(addr, x, y, file, first, pressed, off):
        button(addr, x, y, file, tuple(twin(width, file, f) for f in (first, pressed, off)))

    def at(addr, x, y):
        put(addr, "hh", x * width // 800, y * width // 800)

    # The report card (crimes, orders): file card, Previous / Next on its edge, five rows, or a person's portrait,
    # plate and four rows; Retry, Edit and Close along its foot.
    ry = top+262
    pic(LAW+0x1AA, left-8, ry, 10, 0)
    key(LAW+0x1B0, left+236, ry+16, 9, 26, 27, 44)
    key(LAW+0x1BE, left+236, ry+78, 9, 24, 25, 43)
    # stationery.pad rules five lines above the rings. Both report
    # variants share the same paper. TextRec.at subtracts 3 at 640.
    def report_line(off, x, row, span):
        rule = round((.145 + row*.07)*frames[width, 10, 0][1])
        y = ry*width//800 + rule - (15 if width == 640 else 21)
        put(LAW+off, "4h6B", x*width//800, y, span*width//800, 16*width//800, 1, 0, 2, 0, 3, 0)

    for i in range(5):
        report_line(0x1F6+0x14*i, left+28, i, 204)
    at(LAW+0x4D4, left+14, ry+20)
    pic(LAW+0x4D8, left+10, ry+16, 1, 23)
    for i in range(4):
        report_line(0x524+0x14*i, left+100, i, 132)
    key(LAW+0x1DA, left+14, ry+140, 9, 37, 38, 39)
    key(LAW+0x1CC, left+56, ry+140, 9, 28, 29, 30)
    key(LAW+0x1E8, left+228, ry+140, 9, 40, 41, 42)

    # The second card (legal proceedings, a report's person): case file, Previous / Next, three rows, or a portrait
    # with three rows beside it.
    sy = top+168
    pic(LAW+0x44E, left+6, sy, 10, 17)
    key(LAW+0x454, left+236, sy+8, 9, 31, 32, 33)
    key(LAW+0x462, left+236, sy+66, 9, 34, 35, 36)
    for i in range(3):
        label(LAW+0x470+0x14*i, left+26, sy+20+16*i, 206)
        label(LAW+0x4E8+0x14*i, left+100, sy+20+16*i, 132)
    at(LAW+0x4DE, left+12, sy+8)

    # Election candidates: slots 1 and 2 on the left page, 3 to 6 on the right. Each box has the portrait between
    # two posts, the share above it and the name on a strip below.
    def candidate(portrait, posts, share, size, name, x, y):
        at(portrait, x+96, y+20)
        for addr, (dx, dy, frame) in zip(posts, ((36, 12, 1), (164, 12, 2), (0, 100, 5))):
            pic(addr, x+dx, y+dy, 10, frame)
        at(share, x+96, y)
        at(size, 64, 20)
        label(name, x+16, y+103, 212)

    pic(LAW+0x284, left+110, top+258, 10, 6)
    for k, o in enumerate((0x25A, 0x2AE)):
        # slot 1's name follows the shared percent digits (+0x284); slot 2's follows its size directly
        name = LAW+o+(0x38, 0x2A)[k]
        candidate(LAW+o, (LAW+o+4, LAW+o+0x10, LAW+o+0x1C), LAW+o+0x22, LAW+o+0x26, name, left+10, top+258+128*k)
    for k in range(4):
        o = 0x2F4 + 0x46*k
        candidate(LAW+o, (LAW+o+4, LAW+o+0x10, LAW+o+0x1C), LAW+o+0x22, LAW+o+0x26, LAW+o+0x2A, right+40, top+4+128*k)

    # Most Wanted's six boxes (portrait, three name rows).
    for k in range(6):
        x, y = right+40, top+10+84*k
        pic(LAW_R+0xFE+0x54*k, x, y, 3, 4)
        at(LAW_R+0xFA+0x54*k, x+4, y+1)
        for i in range(3):
            label(LAW_R+0x10A+0x54*k+0x14*i, x+92, y+12+20*i, 150)


def page_corners(put, frames, width):
    """Repeat page_art's leaf at the binding, not at the inset content origin."""
    from ui_art.layout import GUTTER, PAGES, SIZES
    x = PAGES[0]*width//800 + SIZES[str(width), 1, 0][2] + GUTTER[str(width)]
    y = PAGES[1]*width//800
    edge = x + frames[width, 3, 0][0] - frames[width, 0, 62][0]
    put(ACCOUNTANT_RIGHT+0xF4, "hh4B3H", edge, y, 0, 62, 62, 62, 0, 0, 0)
    for sheet, close in ((LAW_R, 0xC8), (POOL, 0x91E), (RECRUIT, 0x92C)):
        put(sheet, "hhBB", x, y, 3, 0)
        put(sheet+close, "hh4B3H", edge, y, 0, 62, 62, 62, 0, 0, 0)


def billfold(put, frames, width, xy, panel, cash, *, size=None, digits=None, window=False, informer=False):
    """Centre arrows and amounts on the same brass band in every editor.
    The building window has just one compact set, even in the large book.
    """
    x, y = xy
    bank, roll, up = (27, 0, 1) if window else (0, 97, 31)
    nw, nh = frames[width, bank, roll]
    put(panel, "hhBB", x, y, bank, roll)
    steps = () if informer else ((6, up, 16), (0x14, up+2, 146))
    for offset, first, centre in steps:
        w, h = frames[width, bank, first]
        # Centre on the raised ends of the band, including the clasp's overhang.
        edge = 0 if window else (2 if width == 640 else 3)
        bx = x + round(nw*centre/162) - w//2 + (edge if offset == 0x14 else -edge)
        by = y + round(nh*(86 if window else 87)/165) - h//2
        put(panel+offset, "hh4B3H", bx, by, bank, first, first+1, first, 0, 0, 0)

    def amount(pos, extent, face, centre, inset, file, first):
        pad, h = round(nw*inset/162), round(nh*24/165)
        left, top = x+pad, y+round(nh*centre/165)-h//2
        put(pos, "hh", left, top)
        put(extent, "hh", nw-2*pad, h)
        if face is not None:
            put(face, "hhBB", left, top, file, first)

    amount(panel+0x22, size or panel+0x26, digits, 86 if window else 87, 31, 1, 5)
    put(cash, "hhBB", x, y, 27 if window else 12, 19 if window else 0)
    amount(cash+6, cash+10, None if informer else cash+14, 120, 14, 12, 1)


def roll_origin(width):
    """Common foot of the page for the wage and market editors, in bank pixels."""
    return (342, 343) if width == 640 else (428, 430)


def wage_editors(put, frames, width):
    xy = roll_origin(width)
    for panel, cash, size, digits in (
            (LAW_R+6, LAW_R+0x8A, None, LAW_R+0x30),
            (ACCOUNTANT_RIGHT+0x32, ACCOUNTANT_RIGHT+0xB6, None, ACCOUNTANT_RIGHT+0x5C),
            (COMMON+0x10, COMMON+0x48, LT+0x716, COMMON+0x3A),
            (COMMON+0x86, COMMON+0xB0, LT+0x78C, None),
            (POOL+0x8C8, POOL+0x8F2, None, POOL+0x8BA)):
        billfold(put, frames, width, xy, panel, cash, size=size, digits=digits)


def gangs_page(width, frames, sprite, button, label, put, left, right, top, height):
    """The Gangs page: the boss card, the stance panel, the informer view and its price panel (800 units)."""
    def pic(addr, x, y, file, frame):
        sprite(addr, x, y, file, twin(width, file, frame))

    def at(addr, x, y):
        put(addr, "hh", x * width // 800, y * width // 800)

    # The boss card: the gang's short name on its top strip, portrait with its plate, three name rows.
    cx, cy = left+4, top-3
    pic(GANGS+0x10, left+3, top-3, 1, 0)
    pic(GANGS+0x26, cx, cy, 1, 29)
    at(GANGS+0x2C, cx+4, cy+26)
    pic(GANGS+0x30, cx+4, cy+26, 0, 28)
    pic(GANGS+0x36, cx, cy+30, 1, 23)
    for i in range(3):
        label(GANGS+0x3C+0x14*i, cx+92, cy+31+18*i, 112)
    label(GANGS+0x78, cx+40, cy+3, 190)

    # The stance panel over the card's foot: the gang's building, five stance keys, and above / below each key
    # the marks for the player's offer and the gang's stance. The informer view reuses the panel and the places.
    py = cy + (132 if width == 640 else 128)
    for off, frame in ((0xCC, 0), (0x230, 0)):
        pic(GANGS+off, cx, py, 25, frame)
    for off, frame in ((0xC6, 1), (0x22A, 2)):
        if width == 640:
            # The compact picture is as tall as the room above the boxes.
            put(GANGS+off, "hhBB", cx*width//800+8, py*width//800+1, 25, frame)
        else:
            pic(GANGS+off, cx+14, py+7, 25, frame)
    # The keys sit in the boxes that pieces.card paints; the compact frames have their own bearings.
    from ui_art.layout import SIZES, STANCE_KEYS
    lefts, key_y = STANCE_KEYS[str(width)]
    for k in range(5):
        x0, y0 = cx*width//800 + lefts[k], py*width//800 + key_y

        def seat(frame):
            dx, dy = SIZES[str(width), 24, frame][2:]
            return x0-dx, y0-dy

        for off in (0xD2, 0x118):
            put(GANGS+off+0xE*k, "hh4B3H", *seat(17+k), 24, 17+k, 17+k, 17+k, 0, 0, 0)
        put(GANGS+0x236+0xE*k, "hhBB", *seat(22+2*k), 24, 22+2*k)
        x, above, below = (x0-7, y0-13, y0+19) if width == 800 else (x0-(4 if k else 3), y0-10, y0+13)
        put(GANGS+0x15E+6*k, "hhBB", x, above, 24, 16)
        for g in range(4):
            put(GANGS+0x17C+0x1E*g+6*k, "hhBB", x, below, 24, 11+g)
        put(GANGS+0x29A+0x24*k, "hhBB", x, below, 24, 11+k)

    # The informer's report below the panel.
    pic(GANGS+0x3B0, cx-1, py+132, 25, 3)
    for i in range(7):
        label(GANGS+0x3B6+0x14*i, cx+18, py+136+16*i, 230)

    # The informer's price on the right page: title strip with Accept / Reject, the price, the cash below.
    px, qy = right+110, top+height-140
    pic(GANGS+0x488, px+16, qy-26, 1, 27)
    button(GANGS+0x48E, px+22, qy-22, 0, (101, 102, 103))
    button(GANGS+0x49C, px+111, qy-22, 0, (104, 105, 106))
    # Both counters borrow their digits from the lieutenant records.
    # Leaving generic card sprites here stamped one whole card per digit.
    pic(LT+0x71A, 0, 0, 1, 5)
    pic(LT+0x736, 0, 0, 12, 1)
    # Share the exact roll geometry, including rounding in the compact bank.
    billfold(put, frames, width, (px*width//800, qy*width//800), GANGS+0x442, GANGS+0x46C, informer=True)


def lieutenant_card(put, frames, width, x0, y0, hood_y, panel_y):
    """The lieutenant page's card, hood card and skills panel, in bank pixels.

    Positions follow the slots that ui_art.pieces.card paints on the card
    (file 1 #29): a header strip, the portrait square, the name field, the
    three icon stamps with their count slots and the action band.
    """
    cw, ch = frames[width, 1, 29]

    def at(x, y):
        # A point on the 260 x 158 card, scaled like the painted slots.
        return x0 + round(x * cw / 260), y0 + round(y * ch / 158)

    def sprite(addr, xy, file, frame):
        put(LT + addr, "hhBB", *xy, file, frame)

    def button(addr, xy, faces):
        put(LT + addr, "hh4B3H", *xy, 0, *faces, 0, 0, 0)

    def label(addr, xy, w, h):
        put(LT + addr, "4h6B", *xy, w, h, 1, 0, 2, 0, 3, 0)

    line = 16 if width == 800 else 12
    small = width != 800
    sprite(0x16, (x0, y0), 1, 29)
    # The team name has the strip above the portrait. Its record holds
    # the capacity in w and the width in h; the Resources page shows the
    # same name as static text (+0x70).
    head_y = y0 + (at(0, 25)[1] - y0 - line) // 2
    head_x = at(38, 0)[0]
    label(0x84, (head_x, head_y), 19, at(228, 0)[0] - head_x)
    label(0x70, (head_x, head_y), at(228, 0)[0] - head_x, line)
    side = 64 if small else 80
    face = (x0 + 2, y0 + 24) if small else (x0 + 3, y0 + 25)
    sprite(0x1C, face, 1, 1)
    sprite(0x20, face, 1, 1)
    # Rank badge at the right of the name field, names to its left.
    bw, bh = frames[width, 1, 30]
    fx0, fy0 = at(85, 25)
    fx1, fy1 = at(236, 86)
    # The dial lies in the nickel cup painted on the card, not inside the name field.
    from ui_art.layout import CUP
    badge = (round(x0 + CUP[0]*cw/260 - bw/2), round(y0 + CUP[1]*ch/158 - bh/2))
    sprite(0x26, badge, 1, 30)
    pitch = (fy1 - fy0 - 4) // 3
    for i in range(3):
        label(0x34 + 20*i, (fx0 + 5, fy0 + 3 + pitch*i), badge[0] - fx0 - 7, line)
    # Counts right of the hat, gun and car stamps, in small digits.
    r = ch * .083
    sprite(0xBE, (0, 0), 1, 43)
    for k in range(3):
        cx, cy = at(100 + 49*k, 99)
        put(LT + 0xCC + 4*k, "hh", round(cx + r), round(cy - r))
        put(LT + 0xD8 + 4*k, "hh", round(1.45 * r), round(2 * r))
    # Action band: five keys, then the pay box at its right end.
    bx0, by0 = at(4, 113)
    bx1, by1 = at(249, 154)
    pw, ph = frames[width, 1, 65]
    # The box runs past the band's end onto the card's rim, so that five
    # keys fit before it without touching.
    pay = (at(257, 0)[0] - pw, (by0 + by1 - ph) // 2)
    kw, kh = frames[width, 0, 6]
    step = min(31 if small else 39, (pay[0] - bx0 - 2 - kw) // 4)
    for i, first in enumerate((6, 9, 15, 12, 18)):
        button(0xE4 + 14*i, (bx0 + 2 + step*i, (by0 + by1 - kh) // 2), (first, first + 1, first + 2))
    row = 14 if pw < 50 else 18
    sprite(0x90, pay, 1, 65)
    for i in range(2):
        label(0x96 + 20*i, (pay[0] + 4, pay[1] + 3 + (row + 1)*i), pw - 8, line)

    # The squad hood card replaces the gap under the card (file 1 #54).
    hw, hh = frames[width, 1, 54]
    hx0 = x0

    def hat(x, y):
        return hx0 + round(x * hw / 248), hood_y + round(y * hh / 140)

    sprite(0x58E, (hx0, hood_y), 1, 54)
    face = hat(6, 6)
    for off, file, frame in ((0x594, 1, 1), (0x598, 1, 1), (0x64E, 0, 28), (0x654, 0, 29)):
        sprite(off, face, file, frame)
    # Keys along the foot; the pay box stands at the right above them.
    keys_y = hood_y + hh - kh - 8
    pay = (hx0 + hw - pw - 6, keys_y - ph - 2)
    nx = face[0] + side + 8
    for i in range(3):
        label(0x59E + 20*i, (nx, hat(0, 8)[1] + (line + 2)*i), pay[0] - nx - 4, line)
    sprite(0x5DA, pay, 1, 65)
    for i in range(2):
        label(0x5E0 + 20*i, (pay[0] + 4, pay[1] + 3 + (row + 1)*i), pw - 8, line)
    step = min(kw + 4, (hw - 12 - kw) // 4)
    for i, first in enumerate((22, 6, 9, 25, 18)):
        button(0x608 + 14*i, (hx0 + 6 + step*i, keys_y), (first, first + 1, first + 2))

    # Skills or squad panel (file 1 #2), with its toggle in the corner.
    sw, sh = frames[width, 1, 2]
    # The slip has an inset margin for the paperclip and the curled foot.
    sprite(0x12A, (x0 - (10 if small else 12), panel_y), 1, 2)
    tw, th = frames[width, 0, 21]
    # Keep the turn at the foot of the slip, not over the first star.
    button(0x4CC, (x0 + 2, panel_y + sh - th - (2 if small else 1)), (21, 21, 21))
    pitch = 13 if small else 16
    star_w, _ = frames[width, 1, 3]
    stars_x = x0 + sw - (89 if small else 115)
    for i in range(11):
        y = panel_y + (13 if small else 18) + pitch*i
        label(0x130 + 24*i, (x0 + tw + 2, y), stars_x - x0 - tw - 4, line)
        for star in range(10):
            sprite(0x238 + 60*i + 6*star, (stars_x + (star % 5) * (star_w + 1), y), 1, 3 if star < 5 else 4)
    for i in range(9):
        label(0x4DA + 20*i, (x0 + tw + 2, panel_y + 17 + pitch*i), sw - tw - (13 if small else 19),
              16 if small else 21)


RES_LEFT = 0x7AE6E0
RES_RIGHT = 0x7AE410


def resources(put, frames, width, page_x1, page_y1):
    """The Resources pages: the holder's sheet under the lieutenant card and
    the pool sheet on the right page, one row per weapon or vehicle model.

    A row holds the picture, its count and the arrow key. Drag actions use
    zone IDs as commands; a picture record's first six bytes are also its
    sprite, so it is written as a button that carries the zone.
    """
    def spr(addr, xy, file, frame):
        put(addr, "hhBB", *xy, file, frame)

    def key(addr, xy, file, faces, zone=0):
        put(addr, "hh4B3H", *xy, file, *faces, zone, 0, 0)

    def rows(sheet, xy, pics, nums, keys, faces, arrow, zone, size=None):
        sw, sh = frames[width, 17, sheet]
        x0, y0 = xy
        from ui_art.layout import SIZES, STOCK_PHOTOS
        bw, bh = frames[800, 17, sheet]
        # The pool's motor slips have the photo on the right, not the left.
        count_x, arrow_x = {12: (129, 166), 14: (144, 182), 15: (94, 40 if small else 44)}[sheet]
        dw, dh = frames[width, 17, 1]
        box = (3*dw + 4, dh)
        for k, (pic, num, btn, photo) in enumerate(zip(pics, nums, keys, STOCK_PHOTOS[sheet], strict=True)):
            l, t, r, b = photo
            y = y0 + round((t+b)*sh/(2*bh))

            def centred(x, frame):
                # A frame can have a non-zero drawing offset, even at rest.
                w, h, dx, dy = SIZES[str(width), 16, frame]
                return x0 + round(x*sw/bw) - w//2 - dx, y - h//2 - dy

            face = faces + 2 * k
            key(pic, centred((l+r)/2, face), 16, (face, face + 1, face), zone + 2 * k)
            put(num, "hh", x0 + round(count_x*sw/bw) - box[0]//2, y - box[1]//2)
            if size is None:
                put(num + 4, "hh", *box)
            ax, ay = centred(arrow_x, arrow)
            if sheet == 15:
                # The take key belongs below the number, just above the tear.
                ay += 18 if small else 22
            key(btn, (ax, ay), 16, (arrow, arrow + 1, arrow + 2))
        return box

    # Holder: the two stacks have different top margins.
    small = width == 640
    lx, ly = (44, 169) if small else (51, 210)
    spr(RES_LEFT, (lx, ly), 17, 12)
    rows(12, (lx, ly), [RES_LEFT + 6 + 0x1C*k for k in range(6)],
         [RES_LEFT + o for o in (0xAE, 0xC4, 0xCC, 0xD4, 0xDC, 0xE4)],
         [RES_LEFT + 0x14 + 0x1C*k for k in range(6)], 37, 34, 0xE9)
    spr(RES_LEFT + 0xB6, (0, 0), 17, 1)
    lx, ly = (49, 169) if small else (62, 210)
    spr(RES_LEFT + 0xEC, (lx, ly), 17, 14)
    rows(14, (lx, ly), [RES_LEFT + 0xF2 + 0xE*m for m in range(3)],
         [RES_LEFT + 0x146 + 8*m for m in range(3)],
         [RES_LEFT + 0x11C + 0xE*m for m in range(3)], 49, 55, 0xE9)

    # Pool (right page). One count size record serves every row.
    sheet_xy = (391, 48) if small else (496, 64)
    spr(RES_RIGHT + 6, sheet_xy, 17, 12)
    box = rows(12, sheet_xy, [RES_RIGHT + 0xC + 0x1C*k for k in range(6)],
               [RES_RIGHT + o for o in (0xB4, 0xCA, 0xD2, 0xDA, 0xE2, 0xEA)],
               [RES_RIGHT + 0x1A + 0x1C*k for k in range(6)], 37, 31, 0xF5, size=True)
    put(RES_RIGHT + 0xB8, "hh", *box)
    spr(RES_RIGHT + 0xBC, (0, 0), 17, 1)
    sheet_xy = (380, 45) if small else (474, 54)
    spr(RES_RIGHT + 0x1EC, sheet_xy, 17, 15)
    rows(15, sheet_xy, [RES_RIGHT + 0x1F2 + 0xE*m for m in range(3)],
         [RES_RIGHT + 0x22A + 8*m for m in range(3)],
         [RES_RIGHT + 0x242 + 0xE*m for m in range(3)], 70, 67, 0xF5, size=True)
    # Market and pool switches share the page's lower right corner.
    tw, th = frames[width, 16, 76]
    corner = (page_x1 - tw + (5 if small else 4), page_y1 - th + 5)
    for off in (0xF2, 0x26C):
        key(RES_RIGHT + off, corner, 16, (76, 77, 76))
    for off in (0x1D0, 0x2AA):
        key(RES_RIGHT + off, corner, 16, (78, 79, 78))
    # Market sheets: each item on the centre of its printed photograph (ui_art.layout.MARKET),
    # the same places the original's market screens show.
    from ui_art.layout import MARKET, MARKET_FACES, SIZES
    res = str(width)
    for sheet, at, offs in ((0, 0x100, (0x130, 0x106, 0x122, 0x114, 0x14C, 0x13E)), (13, 0x27A, (0x280, 0x28E, 0x29C))):
        (sx, sy), centres = MARKET[sheet][res]
        spr(RES_RIGHT + at, (sx, sy), 17, sheet)
        for off, (cx, cy), first in zip(offs, centres, MARKET_FACES[sheet], strict=True):
            w, h, dx, dy = SIZES[res, 16, first]
            key(RES_RIGHT + off, (sx + cx - w//2 - dx, sy + cy - h//2 - dy), 16, (first, first + 1, first + 2))

    # Price panel: the note roll (file 0 #97) at the foot of the page, the
    # dealer bar above it with Accept and Reject, the price on the roll's
    # band between the two knobs and the gang's cash on the paper below.
    nw = frames[width, 0, 97][0]
    px, py = roll_origin(width)
    billfold(put, frames, width, (px, py), RES_RIGHT+0x15A, RES_RIGHT+0x184)
    # The buttons sit on the ends of the clasp, not a second row of paper.
    ah = frames[width, 0, 101][1]
    bar_y = py - ah//2 - 3
    key_y = bar_y + (frames[width, 1, 27][1] - ah)//2
    spr(RES_RIGHT + 0x1A0, (px, bar_y), 0, 21)
    inset = 12 if width == 640 else 23
    key(RES_RIGHT + 0x1A6, (px + inset, key_y), 0, (101, 102, 103))
    key(RES_RIGHT + 0x1B4, (px + nw - inset - 2 - frames[width, 0, 104][0], key_y), 0, (104, 105, 106))


RECRUIT = 0x7ABDE8


def around(v, width):
    """The place, in 800 pixels, of a frame five bank pixels outside a portrait at `v` (file 1 #55, both sizes)."""
    return -(-(v * width // 800 - 5) * 800 // width)


def recruit(width, sprite, button, label, put, frames, right, top, height, pane):
    """The Recruit right page, in 800 pixels (the helpers scale them).

    Four candidate cards (file 3 #4) in a column beside the category rail:
    the portrait at the left, the names on the card's three ruled lines and
    the pay box at the right end. The scroll knobs sit under the cards and
    the skills panel under them. The selected candidate's actions go down
    the rail under the category tabs; Hire All sits at the rail's foot.
    """
    cw, ch = frames[800, 3, 4]
    x, pitch = right + 74, ch + 3
    pw, ph = frames[800, 1, 63]
    for row in range(4):
        y = top + 2 + row * pitch
        card = RECRUIT + row * 0xD6
        sprite(card + 6, x, y, 3, 4)
        sprite(card + 0x12, x + 4, y + 1, 3, 1)
        sprite(card + 0xC, around(x + 4, width), around(y + 1, width), 1, 55)
        sprite(card + 0xA8, x + 4, y + 1, 1, 23)
        # ui_art.pieces.card rules the baselines at 29.5, 54 and 79 per
        # cent of the card height, from 38.5 per cent of its width.
        for line, base in enumerate((.295, .54, .79)):
            label(card + 0x16 + 20*line, x + round(cw * .385) + 2, y + round(ch * base) - 15,
                  cw - round(cw * .385) - pw - 10)
        box = (x + cw - pw - 4, y + (ch - ph) // 2)
        sprite(card + 0xAE, *box, 1, 63)
        label(card + 0xC8, box[0] + 4, box[1] + ph // 2 - 2, pw - 8)
    # Scroll knobs; a knob that cannot move shows nothing (state 2).
    below = top + 2 + 4 * pitch
    for off, first, dx in ((0x950, 31, -31), (0x95E, 33, 4)):
        button(RECRUIT + off, x + cw // 2 + dx, below + 2, 0, (first, first + 1, 21))
    panel_y = below + 32
    sprite(RECRUIT + 0x4AE, x, panel_y, 1, 54)
    # Use the actual bank dimensions. Leave a line of text above each
    # rating and centre all five stars inside the same column.
    pw, ph = frames[width, 1, 54]
    sw, sh = frames[width, 1, 3]
    cell_w, cell_h = (pw - 8)//3, (ph - 2)//4
    for i in range(11):
        sx = x*width//800 + (pw - 3*cell_w)//2 + cell_w*(i % 3)
        sy = panel_y*width//800 + 1 + cell_h*(i // 3)
        put(RECRUIT + 0x4B4 + 24*i, "4h6B", sx, sy, cell_w, cell_h-sh, 1, 0, 2, 0, 3, 0)
        for star in range(10):
            cx = sx + round((star % 5 + .5)*cell_w/5)
            put(RECRUIT + 0x5BC + 60*i + 6*star, "hhBB", cx-sw//2, sy+cell_h-sh, 1, 3 if star < 5 else 4)

    # Centre every action on the category rail, including Hire All.
    from ui_art.layout import SIZES, rail_key
    rx, _, side = rail_key(str(width), 2, 107, 0)
    origin = 407 if width == 640 else right
    centre = origin*width//800 + SIZES[str(width), 2, 107][2] + rx + side//2
    for k, first in enumerate((25, 18, 12, 22, 12, 125)):
        bank = 2 if first == 125 else 0
        kw, kh = frames[width, bank, first]
        off = 0x9A4 if bank else 0x87A + 14*k
        cy = (522 if width == 640 else 509) if bank else top + 177 + 40*k
        put(RECRUIT + off, "hh4B3H", centre - kw//2, cy*width//800 - kh//2,
            bank, first, first+1, first if bank else first+2, 0, 0, 0)


POOL = 0x7AB460


def pool(width, sprite, button, label, put, frames, right, top, height, pane):
    """The hood pool's right page (crates/game/src/org_rec.rs `hoodlist`), in 800 pixels (the helpers scale them).

    Four cards beside the skill rail. Leave space for the next row's stars,
    with scroll arrows between the cards and the edge of the page.
    """
    small = width == 640
    x = right + (66 if small else 70)
    pitch = 86
    sw = frames[800, 1, 3][0]
    for row in range(4):
        y = top + 4 + row * pitch
        card = POOL + row * 0xD6
        sprite(card + 6, x, y, 3, 4)
        sprite(card + 0xC, around(x + 4, width), around(y + 1, width), 1, 55)
        put(card + 0x12, "hh", (x + 4) * width // 800, (y + 1) * width // 800)
        for off in (0x96, 0x9C, 0xA8):
            sprite(card + off, x + 4, y + 1, 1, 23)
        # The first line sits below the stars, not beside them.
        names, wage = x + (96 if small else 88), x + (199 if small else 196)
        for line in range(3):
            label(card + 0x16 + 20*line, names, y + 15 + 19*line, wage - names - 2)
        for k, off in enumerate((0xB4, 0xC8)):
            label(card + off, wage, y + 34 + 19*k, 42)
        for star in range(10):
            sprite(card + 0x52 + star*6, names + sw * (star % 5), y - 2, 1, 3 if star < 5 else 4)
    # The skills sheet: ui_art.pieces rules its rows 12 + 16 k from its top (organiser skill_line).
    py = top + 4 + 3*pitch + 81
    sprite(POOL + 0x4AE, x, py, 1, 53)
    kw, kh = frames[800, 0, 6]
    keys_x = right + pane - kw + (8 if small else 7)
    stars_x = keys_x - 5 - 5 * (sw + 1)
    for i in range(11):
        label(POOL + 0x4B4 + 24*i, x + 10, py + 12 + 16*i, stars_x - x - 14)
        for star in range(10):
            sprite(POOL + 0x5BC + 60*i + 6*star, stars_x + (sw + 1) * (star % 5), py + 12 + 16*i,
                   1, 3 if star < 5 else 4)
    # Sack, Kill, Promote, Pay, Send to the team.
    for k, first in enumerate((6, 9, 25, 18, 12)):
        key_y = py + (5 + 34*k if small else 1 + (kh + 2)*k)
        button(POOL + 0x85E + 14*k, keys_x, key_y, 0, (first, first + 1, first + 2))
    # The narrow vertical pair shares the resource picker arrows.
    x = 730 if small else 723
    for off, first, y in ((0x932, 7, 234 if small else 163), (0x940, 10, 304 if small else 232)):
        button(POOL + off, x, y, 16, (first, first + 1, first + 2))


ACCOUNTANT = 0x7AD758
ACCOUNTANT_RIGHT = 0x7ADFB0


def clipboard(put, frames, offs, width, x, y):
    """The wide board below the card (0x473150). Anchor everything to the paper, including the search line."""
    w, h = frames[width, 26, 244]

    small = width == 640

    def key(off, centre, faces):
        bw, bh = frames[width, 26, faces[0]]
        dx, dy = offs[width, 26, faces[0]]
        put(CLIP+off, "hh4B3H", centre[0]-bw//2-dx, centre[1]-bh//2-dy, 26, *faces, 0, 0, 0)

    put(CLIP, "hhBB", x, y, 26, 244)
    put(CLIP+6, "hhBB", x+round(.555*w)-frames[width, 26, 254][0]//2, y, 26, 254)
    buttons_x = x + (268 if small else 332)
    key(0x1CC, (buttons_x, y + (50 if small else 66)), (245, 246, 245))
    key(0x1DA, (buttons_x, y + (85 if small else 129)), (240, 242, 240))
    key(0x1E8, (buttons_x, y + (123 if small else 178)), (241, 243, 241))
    tx = x + (60 if small else 76)
    put(CLIP+0x1F6, "4h6B", tx, y+(57 if small else 63), 24, 168 if small else 224, 1, 0, 2, 0, 3, 0)
    pitch = 17 if small else 21
    for i in range(11):
        ty = y + (73 if small else 92) + i*pitch
        put(CLIP+0x202+20*i, "4h6B", tx, ty, 168 if small else 196, pitch, 1, 0, 2, 0, 3, 0)
        for off, frame in ((0x2DE, 252), (0x320, 253)):
            put(CLIP+off+6*i, "hhBB", x+round(.78*w), ty, 26, frame)

    # Two switches at the foot of the board, not the three-way narrow strip.
    sw, sh = frames[width, 26, 247]
    put(CLIP+12, "hh6B3H", x+w-sw, y+h-sh-(1 if small else 6), 8, 26, 247, 248, 250, 2, 0, 0, 0)
    xs, ys = VECTORS[8]
    for i in range(2):
        put(xs+2*i, "H", 11 if small else 2)
        put(ys+2*i, "H", sh-(72 if small else 99)+i*(36 if small else 45))


def job_card(put, frames, offs, width, base, x, y):
    """The job card of order placement (crates/game/src/organiser/jobcard.rs) with its paper's top-left at (x, y) in
    the set's own pixels: the paper (file 8 #3; at 800, 257x124 with four ruled lines, then a darker band) with its
    clip at the top-left corner, four text rows on the lines, the keys centred along the band and the Previous /
    Next arrows at the top right. The second layout (`base` = JOB + 0x104) has its card at `base` + 6 and no clip."""
    def s(n):
        return n * width // 800

    cw, ch = frames[width, 8, 3]
    put(base if base == JOB else base+6, "hhBB", x, y, 8, 3)
    if base == JOB:
        put(base+6, "hhBB", x-s(14), y-s(18), 8, 2)
    # Rows sit on the ruled lines; the top two leave room for the arrows.
    for line in range(4):
        put(base+0xA6+line*20, "4h6B", x+s(20), y+ch*(17+16*line)//124, s(175 if line < 2 else 225), s(15),
            1, 0, 2, 0, 3, 0)

    def key(off, cx, cy, faces, file=7):
        w, h = frames[width, file, faces[0]]
        dx, dy = offs[width, file, faces[0]]
        put(base+off, "hh4B3H", round(cx-w/2-dx), round(cy-h/2-dy), file, *faces, 0, 0, 0)

    # 0x4735E0: Cancel is above the band. The left socket alternates
    # between private and repeat. Manpower sits between priority and wait.
    small = width == 640
    band = y + (79 if small else 101)
    cancel = x + cw - (14 if small else 19)
    key(0xC, cancel, y + (13 if small else 18), (0, 5, 10))
    for off, faces in ((0x28, (2, 7, 12)), (0x44, (93, 94, 95))):
        key(off, x+s(19), band, faces)
    key(0x1A, x+s(62), band, (1, 6, 11))
    key(0x60, x+(87 if small else 106), band, (103, 103, 103))
    key(0x36, x+(122 if small else 151), band, (3, 8, 13))
    key(0x52, cancel, band, (4, 9, 14))
    key(0x98, x+s(197), band, (56, 57, 58))
    key(0x8A, cancel, band, (55, 54, 53))
    # Registration fits both directions into equal cells beside the first two lines.
    from ui_art.layout import job_arrow_size
    aw, ah = job_arrow_size(str(width))
    ax = x + cw - s(22) - aw//2
    for row, off in enumerate((0x6E, 0x7C)):
        put(base+off, "hh4B3H", ax, y+s(4)+row*(ah+2), 7, 47+row, 49+row, 51+row, 0, 0, 0)


def staff_card(put, frames, width, m, x0, y0):
    """The shared staff card (file 1 #85) and the panels under it.

    The staff card has the lieutenant card's slots with one stamp, the
    car, and five rating stars before it in the same band.
    """
    # The 640 bank lacks one sprite before this one (ui_art catalog ALIGN_640).
    card = 85 if width == 800 else 84
    cw, ch = frames[width, 1, card]

    def at(x, y):
        return x0 + round(x * cw / 260), y0 + round(y * ch / 158)

    # The lawyer omits the empty office and the fourth action. Map the
    # shared slots to StaffOffs before writing either bank.
    def addr(off):
        if m == LAW:
            if off >= 0x104:
                off -= 20
            elif off >= 0x26:
                off -= 6
        return m + off

    def spr(off, xy, file, frame):
        put(addr(off), "hhBB", *xy, file, frame)

    def key(off, xy, file, faces):
        put(addr(off), "hh4B3H", *xy, file, *faces, 0, 0, 0)

    def label(off, xy, w, h=None):
        put(addr(off), "4h6B", *xy, w, line if h is None else h, 1, 0, 2, 0, 3, 0)

    line = 16 if width == 800 else 12
    small = width != 800
    spr(0x16, (x0, y0), 1, card)
    face = (x0 + 2, y0 + 24) if small else (x0 + 3, y0 + 25)
    for off, file, frame in ((0x1C, 1, 1), (0x38, 1, 1), (0x26, 0, 28), (0x2C, 0, 29)):
        spr(off, face, file, frame)
    # Without an accountant the page shows the empty office in his place.
    if m == ACCOUNTANT:
        spr(0x20, face, 14, 3)
    bw, bh = frames[width, 1, 30]
    fx0, fy0 = at(85, 25)
    fx1, fy1 = at(236, 86)
    badge = (fx1 - bw - 2, (fy0 + fy1 - bh) // 2)
    spr(0x3E, badge, 1, 30)
    pitch = (fy1 - fy0 - 4) // 3
    for i, off in enumerate((0x62, 0x76, 0x8A)):
        label(off, (fx0 + 5, fy0 + 3 + pitch*i), badge[0] - fx0 - 7)
    # Rating stars, then the car stamp's count (pieces.card moves the stamp
    # right by 4 or 6 pixels on this card).
    r = ch * .083
    car = at(198, 99)[0] + (6 if small else 4), at(0, 99)[1]
    sw, sh = frames[width, 1, 3]
    sx = at(90, 0)[0]
    step = min(sw + 1, int(car[0] - r - 2 - sx) // 5)
    for k in range(5):
        for off in (0x104, 0x122):
            spr(off + 6*k, (sx + step*k, car[1] - sh // 2), 1, 3 if off == 0x104 else 4)
    spr(0x4C, (0, 0), 1, 43)
    put(addr(0x5A), "hh", round(car[0] + r), round(car[1] - r))
    put(addr(0x5E), "hh", round(1.45 * r), round(2 * r))
    # Action band: Sack, Kill, Pay, Evade Tax, then the pay box.
    bx0, by0 = at(4, 113)
    bx1, by1 = at(249, 154)
    pw, ph = frames[width, 1, 65]
    pay = (bx1 - pw, (by0 + by1 - ph) // 2)
    kw, kh = frames[width, 0, 6]
    step = kw + 4
    for i, (off, file, first) in enumerate(((0xCC, 0, 6), (0xDA, 0, 9), (0xE8, 0, 18), (0xF6, 13, 14))):
        if m == LAW and off == 0xF6:
            continue
        key(off, (bx0 + 2 + step*i, (by0 + by1 - kh) // 2), file, (first, first + 1, first + 2))
    row = 14 if pw < 50 else 18
    spr(0x9E, pay, 1, 65)
    for i, off in enumerate((0xA4, 0xB8)):
        label(off, (pay[0] + 4, pay[1] + 3 + (row + 1)*i), pw - 8)

    if m == LAW:
        return

    # Panels under the card, one at a time.
    py = y0 + ch + 6
    tw, th = frames[width, 14, 0]
    spr(0x29A, (x0, py), 14, 0)
    spr(0x2D4, (x0, py + th + 2), 14, 1)
    # pieces.tax_paper clips the first and last ruled bands at the paper edge.
    step, middle = (26, 8) if small else (34, 10)
    for k in range(8):
        start = max(0, middle + step*k - step//2)
        end = th if k == 7 else middle + step*k + step//2
        y = py + (start + end)//2 - (5 if small else 10)
        label(0x2E8 + 0x18*k, (x0 + 18, y), tw // 2 - 20)
        label(0x3A8 + 0x14*k, (x0 + tw // 2 + 4, y), tw // 2 - 22)
    bar_h = frames[width, 14, 1][1]
    baseline = py + th + 2 + bar_h//2 - (5 if small else 10)
    label(0x2A8, (x0 + 18, baseline), tw // 2 - 20)
    label(0x2C0, (x0 + tw // 2 + 4, baseline), tw // 2 - 22)
    xw, xh = frames[width, 13, 17]
    key(0x2DA, (x0 + tw - xw - 6, py + 6), 13, (17, 17, 17))
    # Audit: the target's card on a sheet with three figures on bars.
    aw, ah = frames[width, 14, 2]
    ax = x0 - (aw - cw) // 2
    spr(0x4D6, (ax, py), 14, 2)
    side = 64 if small else 80
    spr(0x44E, (ax + 12, py + 12), 1, 1)
    spr(0x452, (ax + 12, py + 12), 1, 1)
    tx = ax + 12 + side + 10
    for i, off in enumerate((0x46C, 0x480, 0x4C2, 0x4AE)):
        label(off, (tx, py + 16 + (line + 6)*i), ax + aw - tx - 12)
    lw, lh = frames[width, 14, 4]
    for k in range(3):
        y = py + 12 + side + 20 + (lh + 12)*k
        spr(0x4DC + 6*k, (ax + (aw - lw) // 2, y), 14, 4)
        label(0x4F0 + 0x18*k, (ax + (aw - lw) // 2 + 10, y + (lh - line) // 2), lw // 2 - 12)
        label(0x538 + 0x14*k, (ax + aw // 2 + 4, y + (lh - line) // 2), lw // 2 - 12)
    # The police officer's card (Police on Payroll).
    ow, oh = frames[width, 1, 62]
    spr(0x22C, (x0, py), 1, 62)
    spr(0x232, (x0 + 8, py + oh // 5), 1, 1)
    spr(0x236, (x0 + 8, py + oh // 5), 1, 1)
    tx = x0 + 8 + side + 10
    for i, off in enumerate((0x23C, 0x250, 0x264, 0x278)):
        label(off, (tx, py + oh // 5 + 2 + (line + 4)*i), x0 + ow - tx - 8)
    key(0x28C, (x0 + ow - kw - 8, py + oh - kh - 8), 0, (6, 7, 8))


# The compact safe has narrower spaces between its bottom keys. The two
# sound panels also sit further down than a scaled copy of the large safe.
SAFE_KEYS_640 = {
    16: (501, 43), 19: (501, 221), 42: (53, 403), 40: (221, 403),
    57: (389, 403), 64: (88, 76),
    60: (125, 333), 61: (165, 333), 67: (126, 373),
    47: (132, 274), 49: (204, 274), 51: (277, 274), 53: (124, 168), 55: (255, 168),
}


def options(put, width):
    """0x4780F0: the statement has paired name/date cells, not a two-column menu."""
    small = width == 640

    def sheet(off, large, compact, frame):
        put(OPTIONS+off, "hhBB", *(compact if small else large), 22, frame)

    def cell(off, x, y, w, h):
        # Text hits include the final pixel (0x62A800).
        put(OPTIONS+off, "4h6B", x, y, w-1, h-1, 1, 0, 2, 0, 3, 0)

    sheet(0x136, (112, 74), (75, 49), 26)
    for i in range(12):
        y = 90 + 22*i if small else 129 + 26*i
        h = 17 if small else 22
        cell(0x1BC+20*i, 139 if small else 187, y, 146, h)
        cell(0x2AC+20*i, 278 if small else 346, y, 61, h)

    sheet(0x196, (121, 76), (121, 76), 33)
    sheet(0x19C, (131, 104), (129, 86), 44)
    sheet(0x1A2, (164, 99), (158, 86), 45)
    put(OPTIONS+0x12E, "H", 215 if small else 243)
    sheet(0x1A8, (152, 172), (89, 164), 46)
    for i in range(4):
        if small:
            cell(0x3B0+20*i, 105, 211 + 13*i, 218, 17)
        else:
            cell(0x3B0+20*i, 175, 224 + 21*i, 257, 22)


def book():
    from pack_layout_ids import FIXED, IDS
    frames = sizes()
    offs = sizes(offsets=True)
    WRITTEN.clear()
    data = bytearray(LT + STRIDE - BASE)
    used = bytearray(len(data))
    kinds = {"hh4B3H": "btn", "hh6B3H": "group", "4h6B": "text"}
    for width in (800, 640):
        def scale(n):
            return n * width // 800

        def put(addr, fmt, *args):
            at = addr - BASE - (STRIDE if width == 640 else 0)
            if at < 0:
                raise ValueError("layout address below book")
            struct.pack_into("<" + fmt, data, at, *args)
            used[at:at + struct.calcsize("<" + fmt)] = b"\1" * struct.calcsize("<" + fmt)
            if fmt in kinds:
                WRITTEN.append((addr, kinds[fmt], at))
            return at

        # Pack tabs sit above two paper sheets. Keep live rows inside the
        # sheets; the outside strips take vertical tool and roster buttons.
        right = 800 - frames[800, 3, 0][0] - 52
        left = 800 - right - frames[800, 3, 0][0]
        top = frames[800, 0, 0][1] + 2
        height = frames[800, 3, 0][1] - 8
        pane = frames[800, 3, 0][0] - 8
        # 0x414BA0: keep the inset city window clear of the outer column.
        # Its compact right page has its own width, not 4/5 of the full one.
        small = width == 640
        plan_x = 325 if small else 410
        plan_y = 40 if small else 51
        for addr in (0x7AC7A0, 0x7AC840, 0x7AC7F0, 0x7AC890):
            x = scale(56) if addr in (0x7AC7A0, 0x7AC840) else plan_x
            put(addr, "4h", x, plan_y, (598 if small else 745) - x, (459 if small else 574) - plan_y)
        options(put, width)

        # render.strip seats both strips on the same grid. Pressed sprites
        # carry their own inset, just like their unpressed counterparts.
        from ui_art.layout import TAB_X, TAB_Y, side_slots
        from ui_art.layout import team_tabs as team_origins
        team_tabs = list(team_origins(str(width)))
        for k, (xs, ys) in enumerate(VECTORS):
            limit = min((ys - xs) // 2, 11)
            for i in range(limit):
                if k == 9:
                    x, y = stack_slot(width, i, team=True)
                elif k == 4:
                    if i >= len(TAB_X[str(width)]):
                        break
                    x, y = TAB_X[str(width)][i], TAB_Y[str(width)]
                elif k == 0:
                    if i >= len(team_tabs):
                        break
                    x, y = team_tabs[i]
                elif k in (7, 10):
                    # Match the painted gang tabs and the three closed
                    # informer wells in pieces.rail, including frame insets.
                    from ui_art.layout import SIZES
                    if i >= (5 if k == 7 else 3):
                        break
                    if k == 7:
                        x, y, _, _ = list(side_slots(*frames[width, 24, 0], 5))[i]
                        first = 1
                    else:
                        first = 39
                        tw, th = frames[width, 24, first]
                        gap = int(width == 800)
                        x = frames[width, 24, 35][0] - tw if gap else 0
                        y = gap + i*(th+gap)
                    dx, dy = SIZES[str(width), 24, first+i][2:]
                    x, y = x-dx, y-dy
                elif k == 5:
                    # Match the compact first-row inset in ui_art.layout.rail_key.
                    x, y = (20, 51+43*i) if width == 800 else (17, 39+34*i-int(i == 0))
                elif k == 6:
                    # Centre the blank covers on the discs as well as the
                    # pressed ones. Compact row zero has an extra bearing.
                    x, y = (2, 10+41*i) if width == 800 else (7+int(i > 0), 50+32*i+int(i > 0))
                elif k == 1:
                    # The painted seats of both map strips (ui_art.layout.map_socket): the spread's fixed step,
                    # which the inset map shares so one set of pressed covers fits both.
                    from ui_art.layout import map_socket
                    x, y = scale(3), map_socket(str(width), 0, i)[1]
                elif k == 2:
                    # The order, recruit and case columns: on the pictures their art paints.
                    x, y = stack_slot(width, i)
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
            on_right = member in (COMMON, 0x7AB460, 0x7ABDE8, CLIP, JOB, 0x7AD460, 0x7ADFB0, 0x7AE410)
            origin = (right if on_right else left) + 8
            for i, off in enumerate(offsets(spec)):
                addr = member + off
                if kind == "Text":
                    # Two columns of twenty rows on ledger pages.
                    x, y = origin + 136 * (i // 20), top + 42 + (i % 20) * 18
                    if member == CLIP:
                        x, y = origin + 18, top + 54 + i * 26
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

        card_x, card_y = (48, 40) if width == 640 else (56, 49)
        lieutenant_card(put, frames, width, card_x, card_y, scale(top + 164), 265 if small else 341)
        # The report and order keys sit on the staff column's blank head;
        # the clipboard key goes between its sockets and the mode group.
        spine = right - (105 if width == 640 else 103)
        rail_y = top + (2 if width == 640 else -2)
        rail_x = scale(spine)
        for orders, reports in ((LT+0x7DC, LT+0x7CE), (LAW+0x142, LAW+0x134),
                                (ACCOUNTANT+0x1D0, ACCOUNTANT+0x1C2)):
            staff_keys(put, frames, width, rail_x, orders, reports)
        # The painted well (pieces.rail_well) and clipboard face are both
        # inset within their frames. Align the circles, not the frame edges.
        from ui_art.layout import COLUMN, mode_key, round_key
        x, y, side = round_key(str(width), 99, 0)
        # Allow for the transparent margins of the last report hit box
        # (4 / 3 px) so a clipboard click cannot select that report.
        seat_x, seat_y = COLUMN[str(width)], 335 if width == 800 else 268
        put(LT + 0x81A, "hh4B3H", rail_x + seat_x - x - side//2, scale(top) + seat_y - y - side//2,
            0, 99, 100, 99, 0, 0, 0)
        # Each team tab's clock at the tab's lower right corner, so the lieutenant's face stays in view (report
        # 13-12-21): the tab is rail LT+0x660 + vector 0 + its frame's offset (file 0 #63).
        tab_x, tab_y = (13, 53) if width == 640 else (10, 49)
        clock = 67 if width == 800 else 66
        tw, th = frames[width, 0, 63]
        tdx, tdy = offs[width, 0, 63]
        kw, kh = frames[width, 1, clock]
        for i, (tx, ty) in enumerate(team_tabs):
            tx, ty = scale(tab_x) + tx + tdx, scale(tab_y) + ty + tdy
            put(LT+0x670+14*i, "hhBB", tx + tw - kw + 2, ty + th - kh - 3, 1, clock)
        pool(width, sprite, button, label, put, frames, right, top, height, pane)
        recruit(width, sprite, button, label, put, frames, right, top, height, pane)
        for member in (ACCOUNTANT, LAW):
            staff_card(put, frames, width, member, card_x, card_y)
        for off, frame in ((0x15E, 123), (0x16C, 121)):
            button(COMMON+off, right+pane+(8 if small else 7), 0 if frame == 121 else (555 if width == 800 else 534), 2, (frame, frame+1, frame))

        # The job card: on the Lieutenants, Accountant and Lawyer pages in the gap under the lieutenant's card, on
        # the other pages near the top of the left page.
        job_card(put, frames, offs, width, JOB, 45 if width == 640 else 56, card_y + frames[width, 1, 29][1])
        job_card(put, frames, offs, width, JOB+0x104, scale(left+24), scale(top+25))
        board_x, board_y = (42, 217) if small else (48, 272)
        clipboard(put, frames, offs, width, board_x, board_y)
        lawyer_page(width, frames, sprite, button, label, put, left, right, top, height, pane)
        page_corners(put, frames, width)
        wage_editors(put, frames, width)
        gangs_page(width, frames, sprite, button, label, put, left, right, top, height)

        # The finance sheet has two columns of payments at the top and
        # one wide summary below. Its compact version omits the header.
        ledger = ACCOUNTANT_RIGHT
        paper_x, paper_y = scale(right) - 2, scale(top - 3) + (42 if small else 0)
        sw = frames[width, 15, 1][0]
        # The close key is drawn between the base sheet and the overlay.
        put(ledger+0x2C, "hhBB", paper_x, paper_y, 15, 1)
        sprite(ledger+0x11C, right, top, 1, 1)
        # Leave the week on plain paper rather than squeezing it into a
        # single-number frame. The first ring projects into the margin.
        sprite(ledger+0x102, right, top, 1, 1)
        label(ledger+0x108, right+34, top+7, 150)

        def cell(offset, row, start, end):
            # Match pieces.ledger's fractional ruling without accumulating
            # round-off as the rows progress down the page.
            y = paper_y + (round(1 + 14.1*row) + 1 if small else round(35 + 17.32*row) - 2)
            put(ledger+offset, "4h6B", paper_x + round(sw*start), y, round(sw*(end-start)),
                14 if small else 17, 1, 0, 2, 0, 3, 0)

        cell(0x124, 0, .10, .45)
        cell(0x38C, 0, .47, .98)
        for row, key, amount in ((2, 0x13C, 0x154), (4, 0x168, 0x180)):
            cell(key, row, .023, .15)
            cell(amount, row, .17, .45)
        cell(0x194, 6, .023, .45)
        cell(0x1AC, 7, .023, .45)
        for row, key, amount in ((1, 0x3A4, 0x3BC), (3, 0x3D0, 0x3E8), (5, 0x3FC, 0x414), (7, 0x428, 0x440)):
            cell(key, row, .47, .75)
            cell(amount, row, .77, .99)
        cell(0x1C0, 9, .10, .46)
        cell(0x1D8, 10, .10, .46)
        cell(0x1EC, 10, .55, .98)
        for row, key, amount in ((12, 0x200, 0x218), (14, 0x22C, 0x244), (16, 0x258, 0x270),
                                 (18, 0x284, 0x29C), (19, 0x2B0, 0x2C8), (21, 0x2DC, 0x2F4),
                                 (22, 0x308, 0x320), (23, 0x334, 0x34C), (25, 0x360, 0x378)):
            cell(key, row, .09, .52)
            cell(amount, row, .55, .98)

        resources(put, frames, width, scale(right + pane), scale(top + height))

        def rail(addr, x, y, vector, file, bg, first, count, dim=None):
            if dim is None:
                dim = first+count
            put(addr, "hh6B3H", scale(x), scale(y), vector, file, bg, first, dim, count, 0, 0, 0)

        rail(LT, left, 0, 4, 0, 0, 1, 4, 1)
        rail(COMMON, right, 0, 4, 2, 0, 1, 4, 1)
        rail(LT+0x660, tab_x, tab_y, 0, 0, 30, 63, 8, 71)
        rail(LT+0x7EA, spine, rail_y, 5, 0, 82, 41, 6)
        rail(LT+0x7FA, spine, rail_y, 5, 0, 83, 53, 4)
        # Stack resources below the longest staff column. The normal
        # faces are painted into the rail, so move the whole group.
        # On the middle line of the column, like the keys above them.
        mode_x, _, side = mode_key(str(width), 0)
        put(LT+0x828, "hh6B3H", rail_x + COLUMN[str(width)] - mode_x - side//2, scale(410 if width == 800 else 359), 6, 16, 0, 1, 4, 3, 0, 0, 0)
        # Deaths and Other Gangs share the four hats painted on the map's left strip.
        # The pressed and blank covers use the same spacing as the order buttons.
        rail(COMMON+0xEE, right, top, 2, 2, 19, 20, 4, 24)
        rail(COMMON+0x10E, right+pane-42, top+204, 5, 2, 41, 11, 4, 11)
        # 0x471280: the short recruit strip replaces the foot of the personnel column, not a second map column.
        stack_x, stack_y = (407, 56) if small else (right, top)
        for i, (bg, first, n) in enumerate([(28, 93, 7), (29, 30, 5), (42, 43, 5), (53, 54, 6)]):
            rail(COMMON+0x11E+16*i, stack_x, stack_y, 2, 2, bg, first, n, 36 if bg == 29 else first+n)
        def rail_end(bg):
            return tuple(d+n for d, n in zip(offs[width, 2, bg], frames[width, 2, bg]))

        dx, dy = (a-b for a, b in zip(rail_end(29), rail_end(114)))
        put(COMMON+0x2BA, "hh6B3H", scale(stack_x)+dx, scale(stack_y)+dy, 9, 2, 114, 115, 118, 3, 0, 0, 0)
        rail(0x7ABDE8+0x940, stack_x, stack_y, 2, 2, 107, 108, 3)
        rail(0x7AB460+0x90E, stack_x, stack_y, 2, 2, 66, 67, 11)
        for addr in (0x7AC7F0, 0x7AC890):
            # Compact keys on the original's inset centres (64, 92, 121 and 161 .. 422, measured on its
            # screens) to within 2 px, the last one clear of the streets building below it.
            rail(addr+8, right+pane+8, top+(3 if small else 4), 1, 4, 0, 1, 3)
            rail(addr+24, right+pane+8, top+(124 if small else 126), 1, 4, 7, 8, 10)
            button(addr+40, 719 if small else 718, 50 if small else 48, 0, (62, 62, 62))
        # The selected tool needs an outline, not the default card background.
        sprite(0x7AC890+0x36, 0, 0, 4, 28)
        # The Lawyer page's report tabs and order kinds share the column; the crime kinds sit on the right page.
        rail(LAW+0x150, spine, rail_y, 5, 9, 0, 2, 6)
        rail(LAW+0x160, spine, rail_y, 5, 9, 1, 14, 4)
        rail(LAW_R+0xEA, right, top, 2, 11, 0, 1, 11)
        rail(0x7AD758+0x1DE, spine, rail_y, 5, 13, 0, 2, 5)
        rail(0x7AD758+0x1EE, spine, rail_y, 5, 13, 1, 12, 1)
        rail(0x7AEBC8+0x16, tab_x, 47 if small else 49, 7, 24, 0, 1, 5)
        rail(0x7AEBC8+0x360, spine, rail_y, 5, 24, 32, 33, 1)
        rail(0x7AEBC8+0x370, 14 if small else 11, top+(329 if small else 328), 10, 24, 35, 39, 3)

        # Each primary rail leaves its second half free for the current sub-group.
        def filters(off, file, bg, count, sub=False):
            if small:
                px, py = (board_x+28, board_y+49) if sub else (board_x+8, board_y+45)
            else:
                px, py = (board_x+34, board_y+64) if sub else (board_x+4, board_y+54)
            put(CLIP+off, "hh6B3H", px, py, 3, file, bg, bg+1, bg+count+1, count, 0, 0, 0)

        for off, bg, count, runs in [
            (0x1C, 0, 8, [(17, 7), (32, 3), (39, 1), (42, 7), (57, 4), (66, 1), (69, 4), (78, 3)]),
            (0xAC, 85, 7, [(100, 8), (117, 8), (134, 8), (151, 6), (164, 7), (179, 7), (194, 7)]),
            (0x12C, 209, 7, [(0, 6), (32, 3), (42, 7), (57, 4), (66, 1), (69, 4), (78, 3)]),
            (0x1AC, 224, 2, []), (0x1BC, 229, 5, []),
        ]:
            filters(off, 26, bg, count)
            for i, (start, n) in enumerate(runs):
                filters(off+16*(i+1), 29 if start == 0 else 26, start, n, True)

    # The small payment popover has one unpaired record set.
    width = 800
    # The market borrows this editor's offer digits; its own cash uses
    # the dark-on-paper face rather than a second brass inscription.
    billfold(put, frames, width, (0, 0), BASE, BASE+0x38, digits=BASE+0x2A, window=True)

    # The fixed-place pages' records, in both sets (the 640 twin at the scaled place), each on bytes no other
    # record uses.
    for addr, kind, x, y, pics, ids in FIXED:
        for width in (800, 640):
            at = addr - BASE - (STRIDE if width == 640 else 0)
            fmt = "<hh4B3H" if kind == "btn" else "<hh6B3H"
            size = struct.calcsize(fmt)
            if any(used[at:at + size]):
                raise ValueError(f"fixed record 0x{addr:X} overlaps another record")
            xy = x * width // 800, y * width // 800
            if width == 640 and kind == "btn" and pics[0] == 22:
                xy = SAFE_KEYS_640.get(pics[1], xy)
            struct.pack_into(fmt, data, at, *xy, *pics, *ids)
            used[at:at + size] = b"\1" * size

    # Hover help: the help and tooltip ids of each record, written only into its own id fields. A text record's
    # fields lie past the bytes it writes and can be the start of the next record; a button or group's fields can
    # be overlaid by a record written later. Bytes another record wrote are left alone.
    for addr, kind, at in WRITTEN:
        for off, value in zip(ID_FIELDS[kind], IDS.get(addr, ())):
            field = data[at + off:at + off + 2]
            free = not any(used[at + off:at + off + 2]) if kind == "text" else field == b"\0\0"
            if free:
                struct.pack_into("<H", data, at + off, value)
    return MAGIC + data
