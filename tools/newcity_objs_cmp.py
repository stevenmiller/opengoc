# SPDX-License-Identifier: GPL-3.0-or-later
"""Compare the emulator's new-city end dump (EmuNewCity7 `<prefix>.objs`) with the Rust build's
(`cargo test -p sim --test run32_newcity_pop dump_seed1 -- --ignored`, file `rust_seed1.objs`).

    python -I tools/newcity_objs_cmp.py <emulator .objs> <rust .objs> [--show N] [--no-dirs]

Tiles: look pieces, offsets, record +0x18, colours +0x1A / +0x1C. Furniture (`S` lines): per tile the list in order
(class byte +0xA, sprite +0xC, direction +0xE / +0x10, sub-tile +8 / +9); `--no-dirs` ignores the directions (the
emulator without sprite tables skips the `% 0`). Prints mismatch counts and the first N examples of each kind.

    python -I tools/newcity_objs_cmp.py --r33 <emulator .objs> <run33_newcity::dump_cities .robjs>

compares the object lists, tram queues and tile entity lists (`r33`) and (run 34 L) the train and carriages
(`train_cmp`), the gang objects and their tile lists from `<prefix>.gangs` (`gang_cmp`, `plist_cmp`), the economy
records (`econ_cmp`, EmuNewCity8 `ECON` lines) and the gang members from `<prefix>.members` (`member_cmp`).
"""
import sys
from collections import Counter, defaultdict


def load(path, emu):
    tiles, subs = {}, defaultdict(list)
    for line in open(path, encoding='utf-8', errors='replace'):
        f = line.split()
        if not f:
            continue
        if f[0] == 'T' and len(f) >= 9:
            x, y = int(f[1]), int(f[2])
            tiles[(x, y)] = (f[4], f[5], int(f[6]), int(f[7]), int(f[8]))
        elif f[0] == 'S':
            x, y = int(f[1]), int(f[2])
            if emu:
                # only the TileSub objects (vtable 0x7815A8); the list also holds the people / vehicles there
                if len(f) < 6 or f[5] == '-' or f[4] != '7815a8':
                    continue
                b = bytes.fromhex(f[5])
                subs[(x, y)].append((b[0xA], b[0xC] | b[0xD] << 8, b[0xE], b[0x10], b[8], b[9]))
            else:
                subs[(x, y)].append(tuple(int(v) for v in f[3:9]))
    return tiles, subs


def main():
    a = sys.argv[1:]
    show = 5
    if '--show' in a:
        i = a.index('--show')
        show = int(a[i + 1])
        del a[i:i + 2]
    nodirs = '--no-dirs' in a
    a = [v for v in a if v != '--no-dirs']
    et, es = load(a[0], True)
    rt, rs = load(a[1], False)
    bad = Counter()
    ex = defaultdict(list)
    for k in sorted(et):
        e, r = et[k], rt.get(k)
        if r is None:
            bad['tile missing'] += 1
            continue
        for name, i in (('record', 2), ('pieces', 0), ('offsets', 1), ('colours', 3)):
            ev, rv = (e[i], r[i]) if name != 'colours' else ((e[3], e[4]), (r[3], r[4]))
            if ev != rv:
                bad[name] += 1
                if len(ex[name]) < show:
                    ex[name].append((k, e, r))
    print('tiles', len(et), 'mismatch', dict(bad))
    for name, l in ex.items():
        for k, e, r in l:
            print(' ', name, k, 'emu', e, 'rust', r)
    strip = (lambda l: [s[:2] + s[4:] for s in l]) if nodirs else (lambda l: l)
    ne, nr = sum(len(v) for k, v in es.items() if k in et), sum(len(v) for k, v in rs.items() if k in et)
    sb = Counter()
    sx = []
    for k in sorted(k for k in set(es) | set(rs) if k in et):
        e, r = strip(es.get(k, [])), strip(rs.get(k, []))
        if e != r:
            sb['order or values' if sorted(e) == sorted(r) else 'different'] += 1
            if len(sx) < show:
                sx.append((k, e, r))
    print('furniture emu', ne, 'rust', nr, 'tiles differing', dict(sb))
    for k, e, r in sx:
        print(' ', k, 'emu', e, 'rust', r)


def people(path_e, path_r, show):
    """Civilians (list +0x04, type 0x10) and start vehicles (+0x23C trucks, +0x25C cars) in list order: position,
    sprite, facing bytes; vehicles also +0x48..+0x50, +0x54, +0x60, +0x64..+0x7C, +0x158, part count, plan."""
    import struct
    objs, lists = {}, {}
    for line in open(path_e, encoding='utf-8', errors='replace'):
        f = line.split()
        if f and f[0] == 'L':
            lists[f[1]] = f[3:]
        elif f and f[0] == 'O':
            objs[f[1]] = (int(f[3]), bytes.fromhex(f[4]))
    rust = defaultdict(list)
    for line in open(path_r, encoding='utf-8'):
        f = line.split()
        if f and f[0] in 'CKAMBG' and len(f[0]) == 1:
            rust[f[0]].append(f[2:])
    for tag, lst, ty in (('C', '4', 16), ('K', '244', 12), ('A', '264', 13), ('M', '224', 8), ('B', 'c4', 6), ('G', '44', 0x23)):
        emu = []
        for a in lists.get(lst, []):
            t, b = objs[a]
            if t != ty:
                continue
            x, y, sx, sy = struct.unpack_from('<hhBB', b, 4)
            r = [str(v) for v in (x, y, sx, sy, struct.unpack_from('<H', b, 0xC)[0], b[0xE], b[0xF], b[0x10])]
            if tag not in 'CBG':
                u = lambda o: struct.unpack_from('<I', b, o)[0]
                r += [b[0x48:0x51].hex(), '%x' % u(0x54), '%x' % u(0x60), ','.join('%x' % u(0x64 + 4 * i) for i in range(7)),
                      '%x' % u(0x158), str(b[0x18]), str(int(u(0x13C) != 0))]
            emu.append(r)
        rr = rust.get(tag, [])
        bad = Counter()
        ex = []
        for i, (e, r) in enumerate(zip(emu, rr)):
            for j, (ev, rv) in enumerate(zip(e, r)):
                if ev != rv:
                    bad[j] += 1
                    if len(ex) < show:
                        ex.append((i, j, ev, rv))
        print(tag, 'emu', len(emu), 'rust', len(rr), 'field mismatches', dict(bad))
        for x in ex:
            print('  #%d field %d emu %s rust %s' % x)


R33_LISTS = (('C', '4'), ('K', '244'), ('A', '264'), ('M', '224'), ('B', 'c4'), ('G', '44'), ('J', 'e4'), ('D', '104'),
             ('O', '27c'), ('F', 'R2a0'), ('X', 'K2a0d8'),
             # run 49 e3: the police object's (game +0x29C) policemen lists +0x118 .. +0x198 (Rust `type12.0` ..
             # `type12.4`), so the tiles holding policemen are comparable
             ('U', 'K29c118'), ('P', 'K29c138'), ('H', 'K29c158'), ('W', 'K29c178'), ('Y', 'K29c198'))
PERSON_TYPES = (0x10, 0x12, 0x13, 0x15, 0x16, 0x18, 0x19, 0x22)


def r33_emu(path_e):
    """The emulator side of [`r33`]: (rows per list tag, tram queues as tags, tile entity lists as (addr, vt), tag
    of each object address)."""
    import struct
    objs, lists, queues, tiles = {}, {}, {}, defaultdict(list)
    for line in open(path_e, encoding='utf-8', errors='replace'):
        f = line.split()
        if not f:
            continue
        if f[0] == 'L':
            lists[f[1]] = f[3:]
        elif f[0] == 'O':
            try:
                objs[f[1]] = (f[2], int(f[3]), bytes.fromhex(f[4]))
            except (ValueError, IndexError):
                pass  # an unreadable object of a K list (EmuNewCity8)
        elif f[0] == 'Q':
            q, off = int(f[1]), int(f[2], 16)
            queues[(q % 4, (2 if q >= 4 else 0) + (1 if off else 0))] = f[4:]
        elif f[0] == 'S' and len(f) >= 5:
            tiles[(int(f[1]), int(f[2]))].append((f[3], f[4]))
        elif f[0] == 'R':
            lists['R' + f[1]] = [f[2]]
        elif f[0] == 'K':
            lists['K' + f[1] + f[2]] = f[4:]
    tag_of = {}
    emu = defaultdict(list)
    for tag, off in R33_LISTS:
        for i, a in enumerate(lists.get(off, [])):
            tag_of[a] = '%s:%d' % (tag, i)
            if a not in objs:
                continue
            vt, ty, b = objs[a]
            if tag == 'F':
                # the FBI object: a Garage first, the Civilian part at +0x48
                b = b[0x48:] + bytes(0x48)
                ty = b[0xA]
            x, y, sx, sy = struct.unpack_from('<hhBB', b, 4)
            r = [str(i)] + [str(v) for v in (x, y, sx, sy, struct.unpack_from('<H', b, 0xC)[0], b[0xE], b[0xF], b[0x10])]
            u = lambda o: struct.unpack_from('<I', b, o)[0]
            if ty in PERSON_TYPES:
                r += [str(u(0x40)), b[0x18:0x24].hex(), b[0x3C:0x3E].hex(), str(b[0x3E]), str(b[0x3F]), str(b[0x44]),
                      str(b[0x60]), '%x' % b[0x6C], '%x' % ty]
                if tag == 'X':
                    r += [b[0x70:0x74].hex()]  # run 34 B: the agents' law stats
            elif ty == 0x0F:
                # run 34 B: the owners' Actor_init values too (h/f/a, face, +0x44, body bits 0-14, +0x28 bits 0-4)
                r += [str(u(0x40)), b[0x18:0x24].hex(), b[0x3C:0x3E].hex(), str(b[0x44]), '%x' % (u(0x24) & 0x7FFF),
                      '%x' % (b[0x28] & 0x1F)]
            elif ty in (8, 12, 13):
                r += [str(u(0x80))]
            emu[tag].append(r)
    return emu, queues, tiles, tag_of


TRAIN_NAMES = ['x', 'y', 'sx', 'sy', 'sprite', '0e', '0f', '10', '11', '48..50', '54', '58', '5a', '5c', '5e', '60', '64..80',
               'tiles', '128', 'parts', '24', '12c x', '12c y', '12c sx', '12c sy', 'plan', '140', '144', 'waypoints', '158',
               '164', '168', '16c', '170', '172', '174', '175', '176', '178', '17c', '190']


def vehicle_row(b):
    """Run 34 L: the vehicle base fields of an in-memory vehicle (EmuNewCity8 TRAIN / CARRIAGE bytes) as the text
    `run33_newcity::dump` writes for the Rust train and carriages."""
    import struct
    u = lambda o: struct.unpack_from('<I', b, o)[0]
    x, y, sx, sy = struct.unpack_from('<hhBB', b, 4)
    r = [x, y, sx, sy, struct.unpack_from('<H', b, 0xC)[0], b[0xE], b[0xF], b[0x10], b[0x11], b[0x48:0x51].hex(), '%x' % u(0x54)]
    r += list(struct.unpack_from('<hhh', b, 0x58)) + [b[0x5E], '%x' % u(0x60), ','.join('%x' % u(0x64 + 4 * i) for i in range(8))]
    r += [';'.join('%x,%x,%d' % (b[0x84 + 12 * i], b[0x85 + 12 * i], int(u(0x88 + 12 * i) != 0)) for i in range(12))]
    px, py, psx, psy = struct.unpack_from('<hhBB', b, 0x12C)
    r += ['%x' % u(0x128), b[0x18], b[0x24], px, py, psx, psy, int(u(0x13C) != 0), u(0x140) & 0xFF, b[0x144],
          0 if u(0x114) == 0 else '?', '%x' % u(0x158)]
    return [str(v) for v in r]


def train_rows(path_e):
    """Run 34 L: the train's and its carriages' rows from the EmuNewCity8 TRAIN / CARRIAGE lines (none in older
    dumps): `TRAIN <fields>` (vehicle base, then +0x164 +0x168 +0x16C +0x170 +0x172 +0x174 +0x175 +0x176 +0x178
    +0x17C +0x190) and `CARRIAGE <i> <fields>`."""
    import struct
    rows = []
    for line in open(path_e, encoding='utf-8', errors='replace'):
        f = line.split()
        if f and f[0] == 'TRAIN':
            b = bytes.fromhex(f[2])
            t = list(struct.unpack_from('<IIIHHBBBxII', b, 0x164)) + [b[0x190]]
            rows.append(['TRAIN'] + vehicle_row(b) + [str(v) for v in t])
        elif f and f[0] == 'CARRIAGE':
            rows.append(['CARRIAGE', f[1]] + vehicle_row(bytes.fromhex(f[3])))
    return rows


def train_cmp(path_e, path_r):
    """Run 34 L: the train and carriages, field by field (emulator TRAIN / CARRIAGE lines against the Rust dump's)."""
    e = train_rows(path_e)
    r = [l.split() for l in open(path_r, encoding='utf-8') if l.startswith('TRAIN ') or l.startswith('CARRIAGE ')]
    print('train rows emu', len(e), 'rust', len(r))
    for ev, rv in zip(e, r):
        off = 1 if ev[0] == 'TRAIN' else 2
        for j, (a, b) in enumerate(zip(ev, rv)):
            if a != b:
                k = j - off
                print(' ', ' '.join(ev[:off]), TRAIN_NAMES[k] if 0 <= k < len(TRAIN_NAMES) else j, 'emu', a, 'rust', b)


GANG_FIELDS = [(0x04, 'pos'), (0x0A, 'u8'), (0x0C, 'u16'), (0x0E, 'u8'), (0x0F, 'u8'), (0x10, 'u8'), (0x11, 'u8'),
               (0x18, 'x32'), (0x1C, 'x32'), (0x20, 'x32'), (0x3C, 'u8'), (0x3D, 'u8'), (0x3E, 'u8'), (0x3F, 'u8'),
               (0x40, 'u32'), (0x44, 'u8'), (0x4C, 'u8'), (0x5C, 'x32'), (0x60, 'u8'), (0x6C, 'u8'), (0x70, 'u8'),
               (0x7C, 'u16'), (0x7E, 'u16'), (0x80, 'u8'), (0x84, 'x32'), (0x98, 'u8'), (0x9A, 'u16'), (0x9C, 'u8'),
               (0x9D, 'u8'), (0xA0, 'a0'), (0xA8, 'u8'), (0xF8, 'u8'), (0x2D0, 'pos'), (0x2D6, 'pos')] + \
              [(0x32C + 4 * k, 'i32') for k in range(6)] + [(0x394, 'b244'), (0x490, 'x32'), (0x4B4, 'b7')] + \
              [(o, 'x32') for o in (0x4BB, 0x4BF, 0x4C3, 0x4C7)] + [(0x4CB, 'u8'), (0x4CC, 'u8'), (0x4CD, 'u8')] + \
              [(o, 'i32') for o in (0x4D0, 0x4D4, 0x4D8, 0x4DC, 0x4E0, 0x4E8, 0x4EC) + tuple(range(0x4F0, 0x51C, 4)) +
               (0x520, 0x524, 0x528, 0x58C, 0x590, 0x81E, 0x824, 0x828, 0x82C, 0x830)] + \
              [(0x51C, 'u8'), (0x52C, 'b16'), (0x594, 'b16')]


def gang_rows(path_g):
    """Run 34 L: the gang objects of an EmuNewCity8 `.gangs` file (`gang g <addr> <0x844 bytes hex>`) as the
    `GANG <g> <offset>=<value> ...` rows `run33_newcity::dump` writes (names and short name left out)."""
    import struct
    rows = []
    for line in open(path_g, encoding='utf-8', errors='replace'):
        f = line.split()
        if not f or f[0] != 'gang':
            continue
        b = bytes.fromhex(f[3])
        vals = []
        for o, t in sorted(GANG_FIELDS):
            if t == 'pos':
                v = '%d,%d,%d,%d' % struct.unpack_from('<hhBB', b, o)
            elif t == 'u8':
                v = str(b[o])
            elif t == 'u16':
                v = str(struct.unpack_from('<H', b, o)[0])
            elif t == 'u32':
                v = str(struct.unpack_from('<I', b, o)[0])
            elif t == 'i32':
                v = str(struct.unpack_from('<i', b, o)[0])
            elif t == 'x32':
                v = '%x' % struct.unpack_from('<I', b, o)[0]
            elif t == 'a0':
                v = str(b[o] & 0x1F)
            else:
                v = b[o:o + int(t[1:])].hex()
            vals.append('%x=%s' % (o, v))
        rows.append(['GANG', f[1]] + vals)
    return rows


MEMBER_FIELDS = [(0x04, 'pos'), (0x0A, 'u8'), (0x0C, 'u16'), (0x0E, 'u8'), (0x0F, 'u8'), (0x10, 'u8'), (0x11, 'u8'),
                 (0x18, 'x32'), (0x1C, 'x32'), (0x20, 'x32'), (0x3C, 'u8'), (0x3D, 'u8'), (0x3E, 'u8'), (0x3F, 'u8'),
                 (0x40, 'u32'), (0x44, 'u8'), (0x4C, 'u8'), (0x5C, 'x32'), (0x60, 'u8'), (0x6C, 'u8'), (0x70, 'u8'),
                 (0x7C, 'u16'), (0x7E, 'u16'), (0x80, 'u8'), (0x84, 'x32'), (0x98, 'u8'), (0x9A, 'u16'), (0x9C, 'u8'),
                 (0x9D, 'u8'), (0xA0, 'a0'), (0xA8, 'u8'), (0xAC, 'b10'), (0xB8, 'bit0'), (0xC4, 'u8'), (0xC6, 'u16'),
                 (0xC8, 'u16')]
MEMBER_1C = [(0x134, 'i32'), (0x138, 'i32'), (0x13C, 'i32'), (0x150, 'u8')]
MEMBER_1F = [(0x174, 'i32'), (0x178, 'u8'), (0x179, 'u8'), (0x27C, 'i32')] + [(0x184 + 4 * k, 'i32') for k in range(7)]


def field_text(b, o, t):
    import struct
    if t == 'pos':
        return '%d,%d,%d,%d' % struct.unpack_from('<hhBB', b, o)
    if t == 'u8':
        return str(b[o])
    if t == 'u16':
        return str(struct.unpack_from('<H', b, o)[0])
    if t == 'u32':
        return str(struct.unpack_from('<I', b, o)[0])
    if t == 'i32':
        return str(struct.unpack_from('<i', b, o)[0])
    if t == 'x32':
        return '%x' % struct.unpack_from('<I', b, o)[0]
    if t == 'a0':
        return str(b[o] & 0x1F)
    if t == 'bit0':
        return str(b[o] & 1)
    return b[o:o + int(t[1:])].hex()


def member_rows(path_m):
    """Run 34 L: the gang members of an EmuNewCity8 `.members` file (`M g <list> <obj> <type> <0x300 bytes>`) as the
    `MEMBER <g> <list> <offset>=<value> ...` rows of `run33_newcity::dump`."""
    rows = []
    for line in open(path_m, encoding='utf-8', errors='replace'):
        f = line.split()
        if len(f) < 6 or f[0] != 'M' or f[2] not in ('fc', 'lt1a0', '13c', '1bc'):
            continue
        b = bytes.fromhex(f[5])
        ty = int(f[4], 16)
        fields = MEMBER_FIELDS + (MEMBER_1C if ty in (0x1C, 0x1F) else []) + (MEMBER_1F if ty == 0x1F else [])
        rows.append(['MEMBER', f[1], f[2]] + ['%x=%s' % (o, field_text(b, o, t)) for o, t in sorted(fields)])
    return rows


def member_cmp(path_m, path_r):
    """Run 34 L: the gang members field by field (emulator `.members` against the Rust dump's MEMBER rows)."""
    e = member_rows(path_m)
    r = [l.split() for l in open(path_r, encoding='utf-8') if l.startswith('MEMBER ')]
    print('member rows emu', len(e), 'rust', len(r))
    from collections import Counter
    bad = Counter()
    ex = {}
    for ev, rv in zip(e, r):
        for a, b in zip(ev[3:], rv[3:]):
            if a != b:
                k = (ev[2], a.split('=')[0])
                bad[k] += 1
                ex.setdefault(k, (ev[1], a.split('=', 1)[1], b.split('=', 1)[1]))
    for k, n in sorted(bad.items()):
        print('  list', k[0], '+0x' + k[1], n, 'e.g. gang', ex[k][0], 'emu', ex[k][1][:60], 'rust', ex[k][2][:60])


def econ_rows(path_e):
    """Run 34 L: the economy's business records of EmuNewCity8 `ECON <i> <0x84 bytes>` lines as the `ECON` rows of
    `run33_newcity::dump` (+0x34..+0x38, +0x3A, +0x3C..+0x4D, +0x4E..+0x52, +0x53/+0x54, +0x58..+0x6C, +0x70,
    +0x78, +0x80/+0x81)."""
    import struct
    rows = []
    for line in open(path_e, encoding='utf-8', errors='replace'):
        f = line.split()
        if not f or f[0] != 'ECON':
            continue
        b = bytes.fromhex(f[2])
        i58 = ','.join(str(v) for v in struct.unpack_from('<6i', b, 0x58))
        rows.append(['ECON', f[1]] + [str(v) for v in (b[0x34], b[0x35], b[0x36], b[0x37], b[0x38],
                                                       struct.unpack_from('<H', b, 0x3A)[0])] +
                    [b[0x3C:0x4E].hex(), b[0x4E:0x53].hex(), b[0x53:0x55].hex(), i58, b[0x70:0x78].hex(),
                     b[0x78:0x80].hex(), b[0x80:0x82].hex()])
    return rows


ECON_NAMES = ['34', '35', '36', '37', '38', '3a', '3c..4d', '4e..52', '53/54', '58..6c', '70', '78', '80/81']


def econ_cmp(path_e, path_r):
    """Run 34 L: the business records field by field (emulator ECON lines against the Rust dump's)."""
    e = econ_rows(path_e)
    r = [l.split() for l in open(path_r, encoding='utf-8') if l.startswith('ECON ')]
    if not e:
        return
    from collections import Counter
    bad = Counter()
    ex = {}
    for ev, rv in zip(e, r):
        for j, (a, b) in enumerate(zip(ev[2:], rv[2:])):
            if a != b:
                bad[ECON_NAMES[j]] += 1
                ex.setdefault(ECON_NAMES[j], []).append((ev[1], a, b))
    print('econ records emu', len(e), 'rust', len(r), 'field mismatches', dict(bad))
    for k, l in ex.items():
        for x in l[:3]:
            print('  record', x[0], k, 'emu', x[1], 'rust', x[2])


def btile_rows(path_map):
    """Run 34 T: the business fields of every kind-3 / kind-9 tile of an EmuNewCity8 `.map` (raw tile bytes, the
    longest field of a `T` line; `B` lines give the block) as the `BT` rows of `run33_newcity::dump`: `BT x y kind
    b34 +0x44 +0x48 +0x4C +0x4E +0x50 +0x51 +0x52 +0x54 +0x56 +0x58 +0x5A +0x5C +0x5E`, sorted by (y, x)."""
    import struct
    rows = []
    bx = by = None
    for line in open(path_map, encoding='utf-8', errors='replace'):
        f = line.split()
        if not f:
            continue
        if f[0] == 'B':
            bx, by = int(f[1]), int(f[2])
        elif f[0] == 'T' and bx is not None and f[4] in ('3', '9'):
            raw = bytes.fromhex(max(f, key=len))
            if len(raw) < 0x60:
                continue
            x, y = bx * 5 + int(f[1]), by * 5 + int(f[2])
            v = [raw[0x34], raw[0x44], struct.unpack_from('<i', raw, 0x48)[0], raw[0x4c], struct.unpack_from('<H', raw, 0x4e)[0],
                 raw[0x50], raw[0x51], raw[0x52]] + list(struct.unpack_from('<6h', raw, 0x54))
            rows.append(((y, x), ['BT', str(x), str(y), f[4]] + [str(t) for t in v]))
    rows.sort()
    return [r[1] for r in rows]


BT_NAMES = ['kind', 'b34', '44', '48', '4c', '4e', '50', '51', '52', '54', '56', '58', '5a', '5c', '5e']


def btile_cmp(path_map, path_r):
    """Run 34 T: the business tiles field by field (emulator map against the Rust dump's BT rows)."""
    e = btile_rows(path_map)
    r = [l.split() for l in open(path_r, encoding='utf-8') if l.startswith('BT ')]
    from collections import Counter
    bad = Counter()
    ex = {}
    for ev, rv in zip(e, r):
        if ev[1:3] != rv[1:3]:
            bad['position'] += 1
            continue
        for j, (a, b) in enumerate(zip(ev[3:], rv[3:])):
            if a != b:
                bad[BT_NAMES[j]] += 1
                ex.setdefault(BT_NAMES[j], []).append((ev[1], ev[2], ev[3], a, b))
    print('business tiles emu', len(e), 'rust', len(r), 'field mismatches', dict(bad))
    for k, l in ex.items():
        for x in l[:3]:
            print('  tile', x[0], x[1], 'kind', x[2], '+0x' + k, 'emu', x[3], 'rust', x[4])


def plist_cmp(path_g, path_r):
    """Run 34 L: the gangs' tile lists (`.gangs` plist lines against the Rust dump's PLIST lines)."""
    e = [l.split()[1:] for l in open(path_g, encoding='utf-8', errors='replace') if l.startswith('plist ')]
    r = [l.split()[1:] for l in open(path_r, encoding='utf-8') if l.startswith('PLIST ')]
    if not e:
        return
    bad = [(a, b) for a, b in zip(e, r) if a != b]
    print('gang tile lists emu', len(e), 'rust', len(r), 'differing', len(bad))
    for a, b in bad[:6]:
        print('  emu', ' '.join(a), '| rust', ' '.join(b))


def gang_cmp(path_g, path_r):
    """Run 34 L: the gang objects field by field (emulator `.gangs` against the Rust dump's GANG rows)."""
    e = gang_rows(path_g)
    r = [l.split() for l in open(path_r, encoding='utf-8') if l.startswith('GANG ')]
    print('gang rows emu', len(e), 'rust', len(r))
    for ev, rv in zip(e, r):
        bad = [(a.split('=')[0], a.split('=', 1)[1], b.split('=', 1)[1]) for a, b in zip(ev[2:], rv[2:]) if a != b]
        for k, a, b in bad:
            print('  gang', ev[1], '+0x' + k, 'emu', a[:80], 'rust', b[:80])


def r33(path_e, path_r, show):
    """Run 33 C (EmuNewCity8 `.objs` against `run33_newcity::dump_cities` `.robjs`): every object of the lists in
    list order (position, sprite, facing; persons: id +0x40, hostility / fear / attitude, face, home, +0x44, +0x60,
    +0x6C, type; owners: id; vehicles: id +0x80), the tram line queues (Q) and the tiles' entity lists (N, head
    first; the street furniture left out)."""
    emu, queues, tiles, tag_of = r33_emu(path_e)
    rust = defaultdict(list)
    rq, rt = {}, {}
    for line in open(path_r, encoding='utf-8'):
        f = line.split()
        if not f:
            continue
        if f[0] == 'Q':
            rq[(int(f[1]), int(f[2]))] = f[4:]
        elif f[0] == 'N':
            rt[(int(f[1]), int(f[2]))] = f[3:]
        elif len(f[0]) == 1:
            rust[f[0]].append(f[1:])
    names = ['idx', 'x', 'y', 'sx', 'sy', 'sprite', '0e', '0f', '10', 'id', 'h/f/a', 'face', 'home x', 'home y', '44',
             '60', '6c', 'type', 'law 70..73']
    for tag, _ in R33_LISTS:
        e, r = emu.get(tag, []), rust.get(tag, [])
        bad = Counter()
        ex = []
        for i, (ev, rv) in enumerate(zip(e, r)):
            for j, (a, b) in enumerate(zip(ev, rv)):
                if a != b:
                    nm = names[j] if j < len(names) else str(j)
                    if tag in 'KAMO' and j == 9:
                        nm = 'id'
                    if tag == 'O' and j > 9:
                        nm = ['h/f/a', 'face', '44', 'body', 'flags'][j - 10] if j < 15 else str(j)
                    bad[nm] += 1
                    if len(ex) < show:
                        ex.append((i, nm, a, b))
        print(tag, 'emu', len(e), 'rust', len(r), 'field mismatches', dict(bad))
        for x in ex:
            print('  #%d %s emu %s rust %s' % x)
    qb = 0
    for k in sorted(set(queues) | set(rq)):
        e = [tag_of.get(a, '?' + a) for a in queues.get(k, [])]
        if e != rq.get(k, []):
            qb += 1
            if qb <= show:
                print('  queue', k, 'emu', e[:6], len(e), 'rust', rq.get(k, [])[:6], len(rq.get(k, [])))
    print('tram queues', len(queues), 'differing', qb)
    nb, nn, kinds = 0, 0, Counter()
    for k in sorted(set(tiles) | set(rt)):
        e = [tag_of.get(a, '?' + vt) for a, vt in tiles.get(k, []) if vt not in ('7815a8', '780988')]
        r = rt.get(k, [])
        if not e and not r:
            continue
        if any(x.startswith('?') for x in e + r):
            # an object of a list neither dump names (policemen, hoods, members, ...): not comparable
            kinds['not comparable'] += 1
            continue
        nn += 1
        if e != r:
            nb += 1
            kinds['same set, other order' if sorted(e) == sorted(r) else 'different'] += 1
            if nb <= show:
                print('  tile', k, 'emu', e[:8], 'rust', r[:8])
    print('tile entity lists compared', nn, 'differing', nb, dict(kinds))


if __name__ == '__main__':
    if '--r33' in sys.argv:
        a = [v for v in sys.argv[1:] if v != '--r33']
        r33(a[0], a[1], 8)
        train_cmp(a[0], a[1])
        import os
        g = a[0][:-len('.objs')] + '.gangs' if a[0].endswith('.objs') else None
        if g and os.path.exists(g):
            gang_cmp(g, a[1])
            plist_cmp(g, a[1])
        econ_cmp(a[0], a[1])
        mp = a[0][:-len('.objs')] + '.map' if a[0].endswith('.objs') else None
        if mp and os.path.exists(mp):
            btile_cmp(mp, a[1])
        m = a[0][:-len('.objs')] + '.members' if a[0].endswith('.objs') else None
        if m and os.path.exists(m):
            member_cmp(m, a[1])
        sys.exit()
    if '--people' in sys.argv:
        a = [v for v in sys.argv[1:] if v != '--people']
        people(a[0], a[1], 6)
        sys.exit()
    main()
