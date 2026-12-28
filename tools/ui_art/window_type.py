# SPDX-License-Identifier: GPL-3.0-or-later
"""Hand-cut office lettering. Only the optional cell geometry comes from the installation."""
from pathlib import Path
import struct
import unicodedata

from PIL import Image

from . import sans, typecase


WINDOW = 'Graphics/TextFont.spr'
TIP = 'Graphics/TooltipFont.spr'


def metrics(path):
    """Read just the 256 frame descriptors. Never load the pixel stream."""
    with path.open('rb') as f:
        if f.read(4) != struct.pack('<I', 256):
            raise ValueError(f'{path}: expected a 256-cell font')
        table = f.read(16 * 256)
    if len(table) != 16 * 256:
        raise ValueError(f'{path}: incomplete font header')
    cells = list(struct.iter_unpack('<6h4x', table))
    if any(not (0 < w <= 64 and 0 < h <= 64 and -64 <= y <= 64) for w, h, _, y, _, _ in cells):
        raise ValueError(f'{path}: invalid glyph extent')
    return cells


# Hand-hinted masters for the small cut. Each integer is a row of ink, high bit on the left.
# Omit the air outside the punch; the advance and baseline belong to the target cell.
SMALL = {
    'A': (4,10,10,31,17,17), 'B': (14,9,14,9,9,14), 'C': (7,8,8,8,8,7),
    'D': (14,9,9,9,9,14), 'E': (15,8,14,8,8,15), 'F': (15,8,14,8,8,8),
    'G': (14,17,16,23,17,14), 'H': (9,9,15,9,9,9), 'I': (7,2,2,2,2,7),
    'J': (7,2,2,2,18,12), 'K': (17,18,28,20,18,17), 'L': (8,8,8,8,8,15),
    'M': (17,27,21,21,17,17), 'N': (17,25,21,21,19,17), 'O': (14,17,17,17,17,14),
    'P': (14,9,9,14,8,8), 'Q': (14,17,17,21,18,13), 'R': (14,9,9,14,10,9),
    'S': (7,8,12,3,1,14), 'T': (31,4,4,4,4,4), 'U': (17,17,17,17,17,14),
    'V': (17,17,17,10,10,4), 'W': (17,17,21,21,27,10), 'X': (17,10,4,4,10,17),
    'Y': (17,17,10,4,4,4), 'Z': (31,2,4,8,16,31),
    'a': (14,7,9,7), 'b': (8,8,14,9,9,14), 'c': (7,8,8,7), 'd': (1,1,7,9,9,7),
    'e': (6,9,14,7), 'f': (1,2,3,2,2,2), 'g': (7,9,9,7,1,14), 'h': (8,8,14,9,9,9),
    'i': (1,0,1,1,1,1), 'j': (1,0,1,1,1,1,1,6), 'k': (8,8,9,14,10,9), 'l': (1,)*6,
    'm': (30,21,21,21), 'n': (14,9,9,9), 'o': (6,9,9,6), 'p': (14,9,9,14,8,8),
    'q': (7,9,9,7,1,1), 'r': (3,2,2,2), 's': (3,4,2,6), 't': (2,3,2,2,1),
    'u': (9,9,9,7), 'v': (5,5,5,2), 'w': (17,21,21,10), 'x': (9,6,6,9),
    'y': (5,5,5,3,1,6), 'z': (15,2,4,15),
    '0': (6,9,9,9,9,6), '1': (1,3,1,1,1,1), '2': (6,9,1,2,4,15), '3': (14,1,6,1,1,14),
    '4': (2,6,10,15,2,2), '5': (15,8,14,1,9,6), '6': (7,8,14,9,9,6), '7': (15,1,2,2,4,4),
    '8': (6,9,6,9,9,6), '9': (6,9,9,7,1,14), '$': (4,15,20,14,5,30,4),
}
# Original punches for the book and window faces. Hex rows, leftmost bit first.
# Keep the dark uprights two pixels wide and cut a single-pixel slit through
# joins. A little flare at the feet echoes the painted headings.
OFFICE = {
    'A': (56, 108, 108, 198, 198, 254, 387, 387, 387),
    'B': '7c6663667c6363637e', 'C': '1e336360606063331e',
    'D': '7c666363636363667c', 'E': '7f6060607e6060607f',
    'F': '7f6060607e60606060', 'G': '3e63c1c0cfc3c3633e',
    'H': '636363637f63636363', 'I': '0f060606060606060f',
    'J': '0f030303030333331e', 'K': '63666c78786c666363',
    'L': '30303030303030303f', 'M': (387,455,495,427,443,403,387,387,387),
    'N': 'c3e3e3f3dbcfc7c7c3', 'O': '3c66c3c3c3c3c3663c',
    'P': '3e3333333e30303030', 'Q': '3c66c3c3c3c3cb663d',
    'R': '3e3333333e3c363333', 'S': '3e6360703e0703633e',
    'T': '3f0c0c0c0c0c0c0c0c', 'U': '63636363636363633e',
    'V': '636363633636361c08', 'W': (387,387,387,403,443,238,238,198,198),
    'X': '6363361c081c366363', 'Y': '636336361c0c0c0c0c',
    'Z': '7f0303060c1830607f',
    'a': '1e031f33331f', 'b': '30303e333333333e', 'c': '1e333030331e',
    'd': '03031f333333331f', 'e': '1e333f30311e', 'f': '07060f0606060606',
    'g': '1f333333331f031e', 'h': '30303e3333333333', 'i': '0300030303030303',
    'j': '03000303030303030306', 'k': '303033363c3c3633', 'l': '0303030303030303',
    'm': 'f6dbdbdbdbdb', 'n': '3e3333333333', 'o': '1e333333331e',
    'p': '3e333333333e303030', 'q': '1f333333331f030303', 'r': '0b0e0c0c0c0c',
    's': '1f301c06033e', 't': '060f0606060603', 'u': '33333333331f',
    'v': '333333121e0c', 'w': 'c3c3dbdb7e66', 'x': '33331e1e3333',
    'y': '33333333331f031e', 'z': '3f03060c183f',
    '0': '1e333333333333331e', '1': '03070f03030303030f',
    '2': '1e330303060c18303f', '3': '1e3303030e0303331e',
    '4': '06060e1626263f0606', '5': '3f30303e030303331e',
    '6': '0e18303e3b3333331e', '7': '3f030306060c0c1818',
    '8': '1e3333121e3333331e', '9': '1e333333371f03061c',
    '$': '083e6b68380e0b0b6b3e08',
}
# Narrow and wide sorts get their own counters. Don't scale a dark stem
# up to three pixels, or lose a white column between the arches of m.
ALTERNATES = {
    ('a', 5): '0e031f13131f', ('m', 7): '7e6b6b6b6b6b',
    ('n', 5): '1e1b1b1b1b1b', ('u', 5): '1b1b1b1b1b0f',
    ('v', 5): '1b1b1b0a0e04', ('s', 5): '0f180e03031e',
    ('I', 2): '030303030303030303', ('1', 3): '030703030303030307',
    ('B', 8): 'fcc6c3c6fcc3c3c3fe', ('C', 8): '3e63c1c0c0c0c1633e',
    ('D', 8): 'f8ccc6c3c3c3c6ccf8', ('H', 8): 'c3c3c3c3ffc3c3c3c3',
    ('P', 7): '7e6363637e60606060', ('R', 7): '7e6363637e6c666363',
    ('T', 8): 'ff1818181818181818', ('U', 8): 'c3c3c3c3c3c3c3663c',
    ('0', 7): '3e636363636363633e', ('2', 7): '3e6303060c1830607f',
    ('5', 7): '7f60607e030303633e', ('w', 9): (387, 387, 443, 443, 238, 198),
    ('j', 4): '0300030303030303030e', ('Z', 9): (511, 3, 6, 12, 24, 48, 96, 192, 511),
    # The large book's sign: the bowls stand clear of the bar.
    ('$', 9): (16, 124, 214, 403, 400, 208, 124, 22, 19, 403, 214, 124, 16),
}
PUNCT = {'!': (1,1,1,1,1,0,1), '"': (9,9,9), "'": (3,3,2), ',': (3,3,2),
         '.': (1,), '-': (1,), ':': (1,0,0,1), ';': (3,0,0,3,2),
         '[': (3,2,2,2,2,3), ']': (3,1,1,1,1,3), '_': (1,), '|': (1,),
         '+': (4,4,31,4,4), '=': (15,0,15), '?': (14,17,1,2,4,0,4)}
STAR = (8,8,127,62,28,54,34)
SHIELD = (8, 42, 127, 99, 107, 99, 54, 28, 8)


def punch(rows, size):
    width = max(rows).bit_length()
    if not width:
        return Image.new('L', size)
    image = Image.new('L', (width, len(rows)))
    image.putdata([255 if r >> i & 1 else 0 for r in rows for i in reversed(range(width))])
    return image.crop(image.getbbox()).resize(size, Image.Resampling.NEAREST)


def office(ch, size):
    rows = ALTERNATES.get((ch, size[0]), OFFICE[ch])
    if isinstance(rows, str):
        rows = bytes.fromhex(rows)
    # Add height in the straight parts of the strokes, not the dot gap
    # or the crossbar. Otherwise the taller face gets an uneven colour.
    if len(rows) >= 8:
        extra = size[1] - len(rows)
        if extra == 2:
            rows = rows[:3] + rows[2:-2] + rows[-3:]
        elif extra == 1:
            rows = rows[:3] + rows[2:]
    return punch(rows, size)


def glyph(code, tip, size):
    w, h = size
    if code in (0x8D, 0x8E) and tip:
        rows = STAR if code == 0x8E else tuple(r >> 3 for r in STAR)
        return punch(rows, size)
    if code == 0x8D:
        return punch(SHIELD, size)
    if code == 0x8E:
        return punch((1,), size)
    ch = bytes([code]).decode('cp1252', errors='replace')
    if code <= 32 or code in (127, 160) or ch == '\ufffd':
        return Image.new('L', size)
    base, *marks = unicodedata.normalize('NFD', ch)
    if ch == '$' and tip and h >= 9:
        return punch((4,15,20,20,14,5,5,30,4), size)
    if base in PUNCT:
        return punch(PUNCT[base], size)
    if base not in sans.PATHS:
        rows = list(typecase.SLUGS['-' if ch == '\xad' else base])
        rows.extend(typecase.TAILS.get(base, ()))
        shift = min((r & -r).bit_length()-1 for r in rows if r)
        return punch([r >> shift for r in rows], size)
    accent = marks and h > 3
    body_size = (w, h-2 if accent else h)
    if accent and base == 'i':
        body = punch((1,), body_size)
    elif tip:
        body = punch(SMALL[base], body_size)
    else:
        body = office(base, body_size)
    if not accent:
        return body
    image = Image.new('L', size)
    if marks[0] == '\u0327':
        image.paste(body)
        image.paste(punch((1,2), (2,2)), ((w-2)//2, h-2))
    else:
        image.paste(body, (0,2))
        a, b = typecase.ACCENTS[marks[0]]
        width = min(w, 4)
        image.paste(punch((a,b), (width, 1 if not b else 2)), ((w-width)//2, 0))
    return image


def own_cell(code, tip):
    """Independent proportional setting for builds without private layout information."""
    ch = unicodedata.normalize('NFD', chr(code))[0]
    if ch in SMALL:
        w = max(SMALL[ch]).bit_length() if tip else (8 if ch.isupper() else 6)
    else:
        w = 5 if tip else 6
    if ch in 'MWwm@%' and not tip:
        w += 2
    if ch in "il!|.,:;'":
        w = 1 if tip else 2
    if ch in 'I1fjrt()[]' and not tip:
        w = 4
    line, baseline = (13, 10) if tip else (15, 12)
    h = (4 if tip else 6) if ch.islower() and ch not in 'bdfhijklt' else (6 if tip else 9)
    if ch == '$':
        h += 1
    if ch != chr(code):
        h += 2
    y = baseline-h
    if ch in 'gjpqy':
        h += 2
    if ch in ',.':
        y, h = baseline-2, 2
    if ch in '-:;=':
        y, h = baseline-5, 3
    if ch in "'\"`^":
        h = 2
    if ch == '_':
        y, h = baseline, 1
    if code in (0x8D, 0x8E):
        w, h, y = (4 if tip and code == 0x8D else 7), 7, baseline-7
    if code == 32:
        h, y = line, 0
    return w, h, 0, y, w, line


def book_bank(framed_bank, res, reference=None):
    if reference:
        cells = metrics(Path(reference) / 'Graphics' / 'Interface' / res / 'Font.spr')
    else:
        cells = []
        for code in range(256):
            w, h, x, y, advance, line = own_cell(code, False)
            if res == '800':
                h += 2 if h >= 8 else 0
                y += 2 if h >= 10 else 4
                line += 6
            cells.append((w, h, x, y, advance, line))
    return framed_bank([(cell, glyph(i, False, cell[:2]).tobytes()) for i, cell in enumerate(cells)])


def window_cell(code):
    """Fit the independent title and dialog face, not the book or the smaller tips.

    Narrow the plain uprights and short arms; give diagonals and broad arches
    more space. This keeps long headings centred and dates on the log grid.
    """
    w, h, x, y, _, line = own_cell(code, False)
    ch = unicodedata.normalize('NFD', chr(code))[0]
    if ch in 'IJ/':
        w -= 2
    elif ch in 'LMPRSWjmz':
        w -= 1
    elif ch in 'AXZrvw':
        w += 1
    return w, h, x, y, w, line


def banks(framed_bank, reference=None):
    for name in (WINDOW, TIP):
        tip = name == TIP
        cells = metrics(Path(reference) / name) if reference else [
            own_cell(i, True) if tip else window_cell(i) for i in range(256)]
        yield name, framed_bank([(cell, glyph(i, tip, cell[:2]).tobytes()) for i, cell in enumerate(cells)])
