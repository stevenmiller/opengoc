# SPDX-License-Identifier: GPL-3.0-or-later
"""Two sizes of the kit sans, with five-bit punches for symbols and accents."""
import unicodedata

from . import sans


SLUGS = {
    ' ': (0,)*7, '!': (4,4,4,4,4,0,4), '"': (10,10,10,0,0,0,0),
    '#': (10,10,31,10,31,10,10),
    '%': (25,26,2,4,8,11,19), '&': (12,18,20,8,21,18,13), "'": (6,2,4,0,0,0,0),
    '(': (2,4,8,8,8,4,2), ')': (8,4,2,2,2,4,8), '*': (0,21,14,31,14,21,0),
    '+': (0,12,12,31,31,12,12), ',': (0,0,0,0,0,6,2), '-': (0,0,0,31,31,0,0),
    '.': (0,0,0,0,0,6,6), '/': (1,3,6,6,12,24,16), ':': (0,6,6,0,6,6,0),
    ';': (0,6,6,0,0,6,2), '<': (0,2,4,8,4,2,0), '=': (0,0,31,0,31,0,0),
    '>': (0,8,4,2,4,8,0), '?': (14,27,3,6,12,0,12), '@': (14,17,23,21,23,16,15),
    '[': (14,8,8,8,8,8,14), '\\': (16,8,8,4,2,2,1), ']': (14,2,2,2,2,2,14),
    '^': (4,10,17,0,0,0,0), '_': (0,0,0,0,0,0,31), '`': (8,4,0,0,0,0,0),
    '{': (6,4,4,8,4,4,6), '|': (4,4,4,4,4,4,4), '}': (12,4,4,2,4,4,12),
    '~': (0,0,8,21,2,0,0),
    # Extra keys on the European machine, including the C1 printing positions.
    '€': (7,8,30,8,30,8,7), '‚': (0,0,0,0,6,2,4), 'ƒ': (3,4,4,14,4,4,24),
    '„': (0,0,0,0,27,9,18), '…': (0,0,0,0,0,0,21), '†': (4,4,31,4,4,4,4),
    '‡': (4,31,4,4,4,31,4), 'ˆ': (4,10,0,0,0,0,0), '‰': (25,26,2,4,8,21,5),
    '‹': (0,0,2,4,8,4,2), 'Œ': (15,20,20,23,20,20,15), '‘': (2,4,6,0,0,0,0),
    '’': (6,2,4,0,0,0,0), '“': (9,18,27,0,0,0,0), '”': (27,9,18,0,0,0,0),
    '•': (0,0,14,14,14,0,0), '–': (0,0,0,14,0,0,0), '—': (0,0,0,31,0,0,0),
    '˜': (9,22,0,0,0,0,0), '™': (29,11,13,9,0,0,0), '›': (0,0,8,4,2,4,8),
    'œ': (0,0,10,21,23,20,11), '¡': (4,0,4,4,4,4,4), '¢': (4,14,20,20,20,14,4),
    '£': (6,9,8,30,8,8,31), '¤': (0,17,14,10,14,17,0), '¥': (17,10,4,31,4,31,4),
    '¦': (4,4,4,0,4,4,4), '§': (7,8,14,17,14,2,28), '¨': (10,0,0,0,0,0,0),
    '©': (14,17,21,25,21,17,14), 'ª': (6,10,6,0,14,0,0), '«': (0,5,10,20,10,5,0),
    '¬': (0,0,31,1,1,0,0), '®': (14,17,29,25,21,17,14), '¯': (31,0,0,0,0,0,0),
    '°': (4,10,4,0,0,0,0), '±': (0,4,14,4,0,31,0), '²': (12,2,4,14,0,0,0),
    '³': (14,6,2,14,0,0,0), '´': (2,4,0,0,0,0,0), 'µ': (0,0,17,17,17,27,21),
    '¶': (15,30,30,14,6,6,6), '·': (0,0,0,4,0,0,0), '¸': (0,0,0,0,0,4,8),
    '¹': (4,12,4,14,0,0,0), 'º': (14,10,14,0,14,0,0), '»': (0,20,10,5,10,20,0),
    '¼': (17,18,20,10,6,15,2), '½': (17,18,20,11,1,2,7), '¾': (25,10,28,10,6,15,2),
    '¿': (4,0,4,8,16,17,14), 'Æ': (15,20,20,31,20,20,23), 'Ð': (30,9,9,29,9,9,30),
    '×': (0,17,10,4,10,17,0), 'Ø': (15,19,21,21,21,25,30), 'Þ': (24,8,14,9,14,8,28),
    'ß': (12,18,18,20,18,17,22), 'æ': (0,0,10,5,31,20,15), 'ð': (10,4,10,1,15,17,14),
    '÷': (0,4,0,31,0,4,0), 'ø': (0,0,15,19,21,25,30), 'þ': (16,16,30,17,17,17,30),
}
TAILS = {',': (4,0), ';': (4,0), 'þ': (16,16), 'µ': (16,0)}
ACCENTS = {'\u0300': (8,4), '\u0301': (2,4), '\u0302': (4,10), '\u0303': (9,22),
           '\u0308': (10,0), '\u030a': (4,10), '\u030c': (10,4)}
# Preserve the kit's advances. CText adds its own gap and treats ordinary spaces separately.
NARROW = {**dict.fromkeys('!|', 1), **dict.fromkeys("'`,.:;", 2),
          **dict.fromkeys('"()1[]il{}', 3), **dict.fromkeys('<>jk', 4)}


def slug(code, compact):
    ch = bytes([code]).decode('cp1252', errors='replace')
    if code == 0x8D:
        # Nickname shield (organiser::nick_mark): raised boss, open field,
        # a solid chevron at the foot. Keep both advances and baselines.
        base, mark = '', ''
        rows = [21,31,17,21,17,14,4,0] if compact else [4,31,31,17,21,17,31,14,4,0]
    elif code < 32 or code == 127 or ch == '\ufffd':
        # Nonprinting control positions: individual punched labels in the specimen.
        # The engine consumes its tab and field codes before glyph lookup.
        base, mark = '', ''
        rows = [31, 17, code & 31, 17, 16 | (code >> 5), 17, 31]
    else:
        ch = {'\xa0': ' ', '\xad': '-'}.get(ch, ch)
        base, *marks = unicodedata.normalize('NFD', ch)
        mark = marks[0] if marks else ''
        if base in sans.PATHS:
            rows = list(sans.cut(base, compact, mark in ACCENTS))
            if mark == '\u0327':
                rows[7 if compact else 8:] = [8] if compact else [4, 8]
            elif mark:
                rows[:2] = ACCENTS[mark]
        else:
            rows = list(SLUGS[base])
    if len(rows) == 7:
        tail = TAILS.get(base, (0, 0))
        rows = [*rows, tail[1] or tail[0]] if compact else [0, *rows, *tail]
    w = 6 if compact else NARROW.get(ch, 5)
    if base in sans.PATHS and w < 5:
        shift = 5 - w
    else:
        shift = min((row & -row).bit_length()-1 for row in rows if row) if w < 5 else 0
    pixels = bytes(255 if x < 5 and row & (1 << (min(w, 5)-1-x+shift)) else 0
                   for row in rows for x in range(w))
    return (w, len(rows), 0, 0, w, len(rows)), pixels


def bank(framed_bank, compact):
    return framed_bank([slug(code, compact) for code in range(256)])
