# SPDX-License-Identifier: GPL-3.0-or-later
r"""Measure the port's page pictures against the install's own art (docs/ui-parity.md, docs/ui-screens.md).

    python tools/ui_measure.py [--game-dir DIR] [--exe target/release/game.exe] [--out DIR]
        [--section menu,organiser] [--res 640,800,1024] [--max-diff-report 5]

What it does, per section:

`menu` -- every front-end page the buttons lead to (breadth first, one render per button). For each page it runs the
port headless (`--menu-png`, `--menu-rects`, `--menu-click`), reads the background's install-relative path from the
port's dump, loads that 8-bit BMP itself (own BMP + palette reader) and compares the port's picture with the BMP
`GetNearestPaletteIndex`-converted at (0, 0), outside the boxes the port says it draws its controls in. A page is
"background exact" when no pixel outside those boxes differs: the art, its palette, its place and the page's
background layer are then the install's own picture, pixel for pixel, measured (not by eye).

`organiser` -- each organiser page at each `--res` (`--png` + `--script "org PAGE / png / buttons"`). At 1024x768
the frame's desk picture (`Newspaper1024.bmp`) is compared outside the 800x600 book rectangle; at 640 / 800 the
frame IS the book picture, so the whole frame is compared and the differing pixels are split into "inside a button
box" (drawn on purpose) and "outside". The outer 16-pixel border (no page content reaches it) is reported on its
own: it must be exact.

`street` -- the street view's toolbar strip at each `--res`: the frame's sprite pixels compared with
`Graphics/WindowIcons.spr` (frame 0, the frame 8 tiles, the message-button base and the override) through
`Graphics/game.pal`, the same composition `toolbar.rs` draws.

`draws-views` / `draws` -- the street view's draw calls: the port's own list (`GOC_STREET_DRAWS`) against the
original's calls logged by `EmuStreetDraw.java` on the same save and camera (`--draw-manifest`, `--emu-log`).

`boxes` -- the week-end box and the quit box at each `--res`: the frame, the client fill and the buttons composed
from `Graphics/Sprites.spr` / `Graphics/Buttons.spr` at the box's own place (the port prints it when `GOC_MSGBOX` is
set), compared outside the text zone.

`scaling` -- the same frame (the street view at 800x600) presented at the owner's client size through the port's own
presenter (`--shown`), once per filter; prints the numbers `docs/ui-parity.md` quotes (a step-edge transition width
histogram over a synthetic pattern lives in the platform test `display::tests::scaling_uniformity_numbers`).

Only reads the install (no writes there); pictures and dumps go to `--out`.
"""
import argparse
import os
import pathlib
import re
import struct
import subprocess
import sys
import tempfile

try:
    from PIL import Image
except ImportError:  # pragma: no cover - the tool needs it
    print('ui_measure: needs Pillow (python -m pip install pillow)')
    raise SystemExit(2)

GAME = 'game'


# ---------------------------------------------------------------- install art

def bmp8(path):
    """(width, height, palette[(r, g, b)], pixels[bytes]) of an 8-bit Windows BMP, rows top-down."""
    d = pathlib.Path(path).read_bytes()
    if d[:2] != b'BM':
        raise ValueError(f'{path}: not a BMP')
    data_off = struct.unpack_from('<I', d, 0x0A)[0]
    w, h = struct.unpack_from('<ii', d, 0x12)
    bpp = struct.unpack_from('<H', d, 0x1C)[0]
    if bpp != 8:
        raise ValueError(f'{path}: {bpp} bpp, expected 8')
    ncol = struct.unpack_from('<I', d, 0x2E)[0] or 256
    pal = [tuple(d[0x36 + 4 * i: 0x36 + 4 * i + 3][::-1]) for i in range(min(ncol, 256))]
    top_down = h < 0
    h = abs(h)
    stride = (w + 3) & ~3
    rows = []
    for y in range(h):
        sy = y if top_down else h - 1 - y
        rows.append(d[data_off + sy * stride: data_off + sy * stride + w])
    return w, h, pal, b''.join(rows)


def jasc(path):
    """The 256 (r, g, b) triples of a JASC-PAL file (`Graphics/game.pal`)."""
    lines = pathlib.Path(path).read_text(errors='replace').splitlines()
    return [tuple(int(v) for v in l.split()) for l in lines[3:] if l.strip()]


def spr(path):
    """[(w, h, x, y, pixels)] of an `.spr` bank (the format `crates/formats/src/spr.rs` reads)."""
    d = pathlib.Path(path).read_bytes()
    n = struct.unpack_from('<I', d, 0)[0]
    out = []
    for i in range(n):
        e = 4 + 16 * i
        w, h, x, y, _fw, _fh, off = struct.unpack_from('<hhhhhhI', d, e)
        out.append((w, h, x, y, d[off:off + w * h]))
    return out


# ---------------------------------------------------------------- port runner

def run_port(exe, game_dir, args, out_dir, env=None):
    cmd = [str(exe), '--game-dir', str(game_dir), '--original-bugs', '--mute'] + [str(a) for a in args]
    e = dict(os.environ)
    e.update(env or {})
    p = subprocess.run(cmd, capture_output=True, text=True, cwd=str(out_dir), env=e)
    return p.returncode, p.stdout.splitlines(), p.stderr.splitlines()


def parse_dump(lines):
    """The `--menu-rects` dump: {page, bg, rects: [(x, y, w, h, kind, act)]}."""
    out = {'page': None, 'bg': None, 'rects': []}
    for l in lines:
        f = l.split()
        if f[:1] == ['page']:
            out['page'] = f[1]
        elif f[:1] == ['bg']:
            out['bg'] = l[3:].strip()
        elif f[:1] == ['rect'] and len(f) >= 6:
            out['rects'].append((int(f[1]), int(f[2]), int(f[3]), int(f[4]), f[5], f[6] if len(f) > 6 else ''))
    return out


def mask_of(rects, w, h):
    m = [[False] * w for _ in range(h)]
    for (x, y, rw, rh, *_rest) in rects:
        for yy in range(max(0, y), min(h, y + rh)):
            row = m[yy]
            for xx in range(max(0, x), min(w, x + rw)):
                row[xx] = True
    return m


def png_rgb(path):
    im = Image.open(path).convert('RGB')
    return im.size, im.load()


def compare(img_path, bmp_path, rects):
    """(compared, differ, [(x, y, port_rgb, art_rgb)], bmp_size) of a port picture against an 8-bit BMP outside
    the control boxes."""
    bw, bh, pal, pix = bmp8(bmp_path)
    (pw, ph), px = png_rgb(img_path)
    m = mask_of(rects, pw, ph) if rects else [[False] * pw for _ in range(ph)]
    diffs = []
    seen = 0
    for y in range(min(ph, bh)):
        for x in range(min(pw, bw)):
            if m[y][x]:
                continue
            seen += 1
            art = pal[pix[y * bw + x]]
            got = px[x, y]
            if got != art:
                if len(diffs) < 20000:
                    diffs.append((x, y, got, art))
    return seen, diffs, (bw, bh)


def boxes(diffs, limit=5):
    """A few distinct (x, y, w, h) boxes of the differing pixels, for the report (counted exactly, not guessed)."""
    if not diffs:
        return ''
    xs = sorted({d[0] for d in diffs})
    ys = sorted({d[1] for d in diffs})
    return f'x {xs[0]}..{xs[-1]} ({len(xs)} columns), y {ys[0]}..{ys[-1]} ({len(ys)} rows)'


# ---------------------------------------------------------------- menu section

def menu_section(exe, game_dir, out_dir, max_report):
    """Breadth-first over the front-end pages: one render per button, the background compared outside the controls."""
    results = {}
    queue = [([], None)]
    visited = set()
    tmp = out_dir / 'menu'
    tmp.mkdir(parents=True, exist_ok=True)
    while queue:
        clicks, _ = queue.pop(0)
        png = tmp / f'p{len(results):02d}.png'
        rc, out, err = run_port(exe, game_dir, ['--menu-png', png, '--menu-rects', '--menu-click', ';'.join(clicks) or 'x'], tmp)
        dump = parse_dump(out)
        if not dump['page'] or not png.exists():
            print(f'  (a run with {len(clicks)} click(s) gave no page: {err[-1] if err else rc})')
            continue
        page = dump['page']
        if page in visited:
            continue
        visited.add(page)
        row = {'page': page, 'clicks': len(clicks), 'bg': dump['bg'], 'rects': len(dump['rects']), 'measured': None}
        kinds = {}
        for r in dump['rects']:
            kinds[r[4]] = kinds.get(r[4], 0) + 1
        row['kinds'] = kinds
        bg = dump['bg']
        if bg:
            bmp = pathlib.Path(game_dir) / bg
            if bmp.exists():
                seen, diffs, size = compare(png, bmp, dump['rects'])
                row['measured'] = (seen, len(diffs), size, boxes(diffs))
        results[page] = row
        # follow every button once (the controls of this page, as drawn)
        for (x, y, w, h, kind, _act) in dump['rects']:
            if kind != 'button':
                continue
            click = f'{x + w // 2},{y + h // 2}'
            queue.append((clicks + [click], page))
    print(f'menu: {len(results)} pages')
    print(f'{"page":<16}{"bg":<22}{"size":<10}{"ctrl":>5}{"compared":>10}{"differ":>8}  where')
    for page, r in results.items():
        bg = (r['bg'] or '-').replace('Graphics/Menu/', '')
        if r['measured']:
            seen, nd, size, where = r['measured']
            print(f'{page:<16}{bg:<22}{size[0]}x{size[1]:<5}{r["rects"]:>5}{seen:>10}{nd:>8}  {where}')
        else:
            print(f'{page:<16}{bg:<22}{"-":<10}{r["rects"]:>5}{"-":>10}{"-":>8}  no background bitmap')
        if r['kinds']:
            print(' ' * 16 + 'controls: ' + ', '.join(f'{k} {v}' for k, v in sorted(r['kinds'].items())))
    return results


# ---------------------------------------------------------------- organiser

ORG_PAGES = ['news', 'lieutenants', 'recruit', 'accountant', 'lawyer', 'resources', 'gangs', 'maps', 'options', 'newspaper', 'graphs']


def find_save(game_dir):
    d = pathlib.Path(game_dir) / 'Saved Games'
    names = sorted(p.name for p in d.iterdir() if p.is_file()) if d.is_dir() else []
    return names


def organiser_section(exe, game_dir, out_dir, resolutions, max_report):
    tmp = out_dir / 'org'
    tmp.mkdir(parents=True, exist_ok=True)
    saves = find_save(game_dir)
    if not saves:
        print('organiser: no saves in the install; skipped')
        return
    art = {
        640: (pathlib.Path(game_dir) / 'Graphics/Interface/640/Newspaper.bmp', None),
        800: (pathlib.Path(game_dir) / 'Graphics/Interface/800/Newspaper.bmp', None),
        1024: (pathlib.Path(game_dir) / 'Graphics/Interface/800/Newspaper1024.bmp', (112, 84, 800, 600)),
    }
    print(f'organiser: {len(saves)} shipped saves, first that loads is used (not named here)')
    for res in resolutions:
        book, _ = art[res]
        if not book.exists():
            print(f'{res}: {book.name} missing')
            continue
        ok = None
        for name in saves:
            script = tmp / f's{res}_{ok or 0}.txt'
            png = tmp / f'p{res}_{ok or 0}.png'
            script.write_text(f'org news\npng {png}\n', encoding='ascii')
            rc, out, err = run_port(exe, game_dir, ['--save', name, '--res', res, '--png', png, '--script', script, '--at', '0,0'], tmp)
            if png.exists():
                ok = name
                break
            ok = (ok or 0) + 1
        if ok is None:
            print(f'{res}: no save loaded')
            continue
        for page in ORG_PAGES:
            png = tmp / f'{res}_{page}.png'
            script = tmp / f'{res}_{page}.txt'
            script.write_text(f'org {page}\npng {png}\nbuttons\n', encoding='ascii')
            rc, out, err = run_port(exe, game_dir, ['--save', ok, '--res', res, '--png', png, '--script', script, '--at', '0,0'], tmp)
            if not png.exists():
                print(f'{res} {page}: no picture ({err[-1] if err else rc})')
                continue
            rects = []
            for l in out:
                f = l.split()
                # the `buttons` step: "x,y WxH Name" (x, y are the centre)
                if len(f) == 3 and ',' in f[0] and 'x' in f[1]:
                    try:
                        cx, cy = (int(v) for v in f[0].split(','))
                        w, h = (int(v) for v in f[1].split('x'))
                    except ValueError:
                        continue
                    rects.append((cx - w // 2, cy - h // 2, w, h, 'button', f[2]))
            w, h, pal, pix = bmp8(book)
            (pw, ph), px = png_rgb(png)
            m = mask_of(rects, pw, ph)
            book_r = art[res][1]
            border = 8
            stats = {'cmp': 0, 'diff': 0, 'in_btn': 0, 'border_cmp': 0, 'border_diff': 0, 'book_cmp': 0, 'book_diff': 0}
            for y in range(min(ph, h)):
                for x in range(min(pw, w)):
                    if book_r and book_r[0] <= x < book_r[0] + book_r[2] and book_r[1] <= y < book_r[1] + book_r[3]:
                        stats['book_cmp'] += 1
                        continue
                    stats['cmp'] += 1
                    art_px = pal[pix[y * w + x]]
                    got = px[x, y]
                    if got == art_px:
                        continue
                    stats['diff'] += 1
                    if m[y][x]:
                        stats['in_btn'] += 1
                    if x < border or y < border or x >= pw - border or y >= ph - border:
                        stats['border_diff'] += 1
            for y in range(min(ph, h)):
                for x in range(min(pw, w)):
                    if x < border or y < border or x >= pw - border or y >= ph - border:
                        if book_r and book_r[0] <= x < book_r[0] + book_r[2] and book_r[1] <= y < book_r[1] + book_r[3]:
                            continue
                        stats['border_cmp'] += 1
            if book_r:
                print(f'{res:>4} {page:<11} outside the book: {stats["cmp"]:>7} compared, {stats["diff"]:>3} differ;'
                      f' the {border}-pixel frame border {stats["border_cmp"]} compared, {stats["border_diff"]} differ')
            else:
                print(f'{res:>4} {page:<11} frame against the book picture: {stats["diff"]:>7} of {stats["cmp"]} differ'
                      f' (page content over it is unmasked; {stats["in_btn"]} in a button box)')


# ---------------------------------------------------------------- street

def street_section(exe, game_dir, out_dir, resolutions):
    """The street view's toolbar strip against `Graphics/WindowIcons.spr`: frame 0 (288 x 24) at (4, 21), then frame
    8 (32 x 24) every 32 pixels to the client width, the message-button base (frame 5) at (client x + client width -
    0x84, client y - 0x18) and the override (frame 0x35) 96 pixels right of it (toolbar.rs draw order; a log with
    messages draws its own frame 0x31 + i / 0x39 + i over the base, which the tool reports as differing pixels)."""
    tmp = out_dir / 'street'
    tmp.mkdir(parents=True, exist_ok=True)
    saves = find_save(game_dir)
    if not saves:
        print('street: no saves; skipped')
        return
    icons = spr(pathlib.Path(game_dir) / 'Graphics/WindowIcons.spr')
    rgb = jasc(pathlib.Path(game_dir) / 'Graphics/game.pal')
    name = None
    for cand in saves:
        png = tmp / 'probe.png'
        rc, out, err = run_port(exe, game_dir, ['--save', cand, '--res', 800, '--png', png, '--in-street'], tmp)
        if png.exists():
            name = cand
            break
    if name is None:
        print('street: no save loaded')
        return
    # (name, --in-street?, strip frame index, strip width in pixels) for the two views' toolbars
    for view, in_street, strip, strip_w in [('street', ['--in-street'], 0, 288), ('plan', [], 2, 480)]:
        for res in resolutions:
            png = tmp / f'{view}_{res}.png'
            args = ['--save', name, '--res', res, '--png', png] + in_street
            rc, out, err = run_port(exe, game_dir, args, tmp)
            if not png.exists():
                print(f'{view} {res}: no picture ({err[-1] if err else rc})')
                continue
            (w, h), px = png_rgb(png)
            if (w, h) != (res, res * 3 // 4):
                print(f'{view} {res}: picture is {w}x{h}')
                continue
            ref = [0] * (w * h)

            def draw(x, y, s):
                sw, sh, sx, sy, pix = s
                for r in range(sh):
                    for c in range(sw):
                        v = pix[r * sw + c]
                        if v:
                            xx, yy = x + sx + c, y + sy + r
                            if 0 <= xx < w and 0 <= yy < h:
                                ref[yy * w + xx] = v

            cw = w - 8
            # the strip and its buttons are clipped at the client's right edge (`+0xB0`)
            keep = slice(0, 4 + cw)
            strip_ref = [0] * (w * h)

            def draw_strip(x, y, s_):
                sw, sh, sx, sy, pix = s_
                for r in range(sh):
                    for c in range(sw):
                        v = pix[r * sw + c]
                        if v and 4 + cw > x + sx + c >= 0 and 0 <= y + sy + r < h:
                            strip_ref[(y + sy + r) * w + x + sx + c] = v

            draw_strip(4, 21, icons[strip])
            for k in range(strip_w // 32, (cw // 32) + (0 if cw % 32 == 0 else 1)):
                draw_strip(4 + 32 * k, 21, icons[8])
            mx, my = 4 + cw - 0x84, 45 - 0x18
            draw_strip(mx, my, icons[5])
            draw_strip(mx + 96, my, icons[0x35])
            tot = diff = 0
            xs = []
            for y in range(21, 45):
                for x in range(w):
                    v = strip_ref[y * w + x]
                    if v == 0:
                        continue
                    tot += 1
                    if rgb[v] != px[x, y]:
                        diff += 1
                        xs.append(x)
            where = '' if not diff else f' (differing columns {min(xs)}..{max(xs)}: a message log has messages)'
            print(f'{view:<6} {res:>4} strip rows 21..44: {tot} sprite pixels compared, {diff} differ{where}')

            # the window frame around it (`Window_draw_frame` 0x736FA0 -> winframe.rs `pieces`: corner style 2, frame
            # 1 / 5 / 6 corners, frame 3 / 4 sides, frame 2 / 7 edges), against `Graphics/Sprites.spr`; the title
            # bar's text span (x 68 .. r - 36, rows 0..20) is the port's own drawing and is left out
            sprites = spr(pathlib.Path(game_dir) / 'Graphics/Sprites.spr')
            ch = h - 25

            def frame_pieces(x, y, cw, chh):
                r, b = x + 4 + cw, y + 21 + chh
                out = [(0x11, x, y, None), (1, r - 32, y, None), (5, x, b - 32, None), (6, r - 32, b - 32, None)]
                sides = chh // 32 - 1 if chh % 32 == 0 else chh // 32
                for i in range(max(sides, 0)):
                    out.append((3, x, y + 21 + 32 * i, None))
                    out.append((4, r, y + 21 + 32 * i, None))
                n = cw // 32 - 2 if cw % 32 == 0 else cw // 32 - 1
                for i in range(max(n, 0)):
                    xx = x + 4 + 32 + 32 * i
                    if i > 0:
                        out.append((2, xx, y, r - 32))
                    out.append((7, xx, b, r - 32))
                return out

            seen = [[False] * w for _ in range(h)]
            ref = [0] * (w * h)
            for fr, xx, yy, clip in frame_pieces(0, 0, cw, ch):
                sw, sh, sx, sy, pix = sprites[fr]
                for r in range(sh):
                    for c in range(sw):
                        v = pix[r * sw + c]
                        if not v:
                            continue
                        X, Y = xx + sx + c, yy + sy + r
                        if 0 <= X < w and 0 <= Y < h and (clip is None or X < clip):
                            ref[Y * w + X] = v
                            seen[Y][X] = True
            title = (68, 0, 4 + cw - 32, 21)
            tot = diff = 0
            for y in range(h):
                for x in range(w):
                    if not seen[y][x]:
                        continue
                    if title[1] <= y < title[3] and title[0] <= x < title[2]:
                        continue
                    tot += 1
                    if rgb[ref[y * w + x]] != px[x, y]:
                        diff += 1
            print(f'{view:<6} {res:>4} window frame outside the title bar: {tot} sprite pixels compared, {diff} differ')


# ---------------------------------------------------------------- boxes

def parse_msgbox(lines):
    """The `GOC_MSGBOX` dump of msgbox.rs: (x, y, w, h, style, button_y, [(frame, x)])."""
    for l in lines:
        if not l.startswith('msgbox '):
            continue
        f = dict(part.split('=', 1) for part in l.split()[1:] if '=' in part)
        buttons = []
        for item in f.get('buttons', '').split(','):
            if ':' in item:
                fr, bx = item.split(':')
                buttons.append((int(fr), int(bx)))
        return (int(f['x']), int(f['y']), int(f['w']), int(f['h']), int(f['style']), int(f['button_y']), buttons)
    return None


def boxes_section(exe, game_dir, out_dir, resolutions):
    """The message boxes whose text does not matter for the art: the week-end box (`--week-box`) and the quit box
    (Ctrl+Q in the street view). Frame (`Graphics/Sprites.spr`), fill colour and buttons (`Graphics/Buttons.spr`) are
    composed from the install's files at the box's own place; the text zone (client rows above the buttons) is left
    out because the port draws the text with its own routine."""
    tmp = out_dir / 'boxes'
    tmp.mkdir(parents=True, exist_ok=True)
    saves = find_save(game_dir)
    if not saves:
        print('boxes: no saves; skipped')
        return
    name = None
    for cand in saves:
        png = tmp / 'probe.png'
        rc, out, err = run_port(exe, game_dir, ['--save', cand, '--res', 800, '--png', png], tmp)
        if png.exists():
            name = cand
            break
    if name is None:
        print('boxes: no save loaded')
        return
    sprites = spr(pathlib.Path(game_dir) / 'Graphics/Sprites.spr')
    faces = spr(pathlib.Path(game_dir) / 'Graphics/Buttons.spr')
    rgb = jasc(pathlib.Path(game_dir) / 'Graphics/game.pal')

    for res in resolutions:
        sdir = tmp / f'quit_{res}.txt'
        # the street view's close box (zone 400) opens the quit box; `png` in a script is relative to the run's cwd
        sdir.write_text("street" + chr(10) + "click 10,10" + chr(10) + "png " + f'quit_{res}.png' + chr(10), encoding='ascii')
        shots = [
            ('week-end', ['--png', tmp / f'weekend_{res}.png', '--week-box'], tmp / f'weekend_{res}.png'),
            ('quit', ['--png', tmp / f'quit_{res}.png', '--in-street', '--script', sdir], tmp / f'quit_{res}.png'),
        ]
        for label, args, png in shots:
            env_run = run_port(exe, game_dir, ['--save', name, '--res', res] + [str(a) for a in args], tmp, env={'GOC_MSGBOX': '1'})
            rc, out, err = env_run
            box = parse_msgbox(out)
            if not png.exists() or box is None:
                print(f'boxes {res} {label}: no box ({err[-1] if err else rc})')
                continue
            (w, h), px = png_rgb(png)
            (x, y, bw, bh, style, by, buttons) = box
            ref = [None] * (w * h)

            def put(X, Y, v, clip=None):
                if 0 <= X < w and 0 <= Y < h and (clip is None or X < clip):
                    ref[Y * w + X] = v

            r, b = x + 4 + bw, y + 21 + bh
            corner = 0x11 if style == 2 else (0x10 if style == 0 else (0x12 if style > 2 else 0))
            pieces = [(corner, x, y, None), (1, r - 32, y, None), (5, x, b - 32, None), (6, r - 32, b - 32, None)]
            sides = bh // 32 - 1 if bh % 32 == 0 else bh // 32
            for i in range(max(sides, 0)):
                pieces.append((3, x, y + 21 + 32 * i, None))
                pieces.append((4, r, y + 21 + 32 * i, None))
            n = bw // 32 - 2 if bw % 32 == 0 else bw // 32 - 1
            for i in range(max(n, 0)):
                xx = x + 4 + 32 + 32 * i
                if i > 0:
                    pieces.append((2, xx, y, r - 32))
                pieces.append((7, xx, b, r - 32))
            for fr, xx, yy, clip in pieces:
                sw, sh, sx, sy, pix = sprites[fr]
                for rr in range(sh):
                    for cc in range(sw):
                        v = pix[rr * sw + cc]
                        if v:
                            put(xx + sx + cc, yy + sy + rr, v, clip)
            # the client fill (`+0x148`) and the buttons (`Buttons.spr`), the frame drawn over nothing inside
            for rr in range(bh):
                for cc in range(bw):
                    put(x + 4 + cc, y + 21 + rr, 0xF5)
            for fr, bx in buttons:
                sw, sh, sx, sy, pix = faces[fr]
                for rr in range(sh):
                    for cc in range(sw):
                        v = pix[rr * sw + cc]
                        if v:
                            put(x + 4 + bx + sx + cc, y + 21 + by + sy + rr, v)
            tot = diff = 0
            for Y in range(h):
                for X in range(w):
                    v = ref[Y * w + X]
                    if v is None:
                        continue
                    # the text zone: client rows above the buttons
                    if y + 21 <= Y < y + 21 + max(by, 0) and x + 4 <= X < x + 4 + bw:
                        continue
                    tot += 1
                    if rgb[v] != px[X, Y]:
                        diff += 1
            print(f'boxes {res:>4} {label:<9} frame {bw + 8}x{bh + 25} at {x},{y}: {tot} pixels compared outside the text zone, {diff} differ')


# ---------------------------------------------------------------- street draw calls

def parse_emu_draws(path):
    """The emulator's street draw log (EmuStreetDraw.java): {view spec: [(x, y, w, h, source)]}, in call order."""
    views = {}
    cur = None
    for line in pathlib.Path(path).read_text(errors='replace').splitlines():
        f = line.split()
        if not f:
            continue
        if f[0] == 'view' and len(f) >= 3:
            cur = ' '.join(f[2:])
            views.setdefault(cur, [])
        elif f[0] == 'd' and cur is not None and len(f) >= 7:
            views[cur].append((f[1], f[2], f[3], f[4], ' '.join(f[5:])))
    return views


def parse_port_draws(path):
    """A `GOC_STREET_DRAWS` file: [(x, y, w, h, source)] in drawing order (back to front)."""
    out = []
    for line in pathlib.Path(path).read_text(errors='replace').splitlines():
        f = line.split()
        if len(f) >= 5:
            out.append((f[0], f[1], f[2], f[3], ' '.join(f[4:])))
    return out


def kind_of(src):
    """`piece` or `sprite`: the original logs pieces as `piece n` and sprites as `spr n` / `under n`, the port as
    `piece n` / `veh n` / `people n` / `shadow` / `damage b f`."""
    return 'piece' if src.startswith('piece') else 'sprite' 


def compare_draws(emu, port):
    """(piece counts equal, sprite counts equal, first difference) of one view. The original draws front to back,
    the port collects the same calls back to front, so the port's list is compared reversed."""
    ep = [d for d in emu if kind_of(d[4]) == 'piece']
    pp = [d for d in port if kind_of(d[4]) == 'piece']
    es = [d for d in emu if kind_of(d[4]) != 'piece']
    ps = [d for d in port if kind_of(d[4]) != 'piece']
    same_pieces = sorted(ep) == sorted(pp)
    same_sprites = sorted(d[:4] for d in es) == sorted(d[:4] for d in ps)
    first = None
    rev = list(reversed(port))
    for i in range(min(len(rev), len(emu))):
        a, b = emu[i], rev[i]
        if (a[0], a[1], kind_of(a[4])) != (b[0], b[1], kind_of(b[4])):
            first = f'call {i}: original {(a[0], a[1], a[4])} port {(b[0], b[1], b[4])}'
            break
    if first is None and len(emu) != len(rev):
        first = f'call counts differ (original {len(emu)}, port {len(rev)})'
    return (len(ep), len(pp), same_pieces), (len(es), len(ps), same_sprites), first


def draws_views_section(exe, game_dir, out_dir, manifest):
    """Phase 1 of the street draw audit: render each view in the manifest with `GOC_STREET_DRAWS` on and write
    `views_<group>.txt` (EmuStreetDraw.java's input, one group per save), `<name>.port` (the port's own draw calls)
    and `manifest.txt` (`name | view spec | port file`). Manifest lines: `name | save path | tx,ty or - | flip`."""
    tmp = out_dir / 'draws'
    tmp.mkdir(parents=True, exist_ok=True)
    groups = {}
    lines = []
    for raw in pathlib.Path(manifest).read_text().splitlines():
        f = [x.strip() for x in raw.split('|')]
        if len(f) < 3 or raw.strip().startswith('#') or not raw.strip():
            continue
        name, save = f[0], f[1]
        at = f[2] if len(f) > 2 and f[2] not in ('-', '') else None
        flip = len(f) > 3 and f[3].lower() in ('1', 'yes', 'true', 'flip')
        port_file = tmp / f'{name}.port'
        if port_file.exists():
            port_file.unlink()
        args = ['--save', save, '--res', 800, '--png', tmp / f'{name}.png', '--view', 'street']
        if at:
            args += ['--at', at]
        if flip:
            args += ['--flip']
        rc, out, err = run_port(exe, game_dir, args, tmp, env={'GOC_STREET_DRAWS': str(port_file)})
        scroll = next((l for l in out if 'scroll' in l), '')
        m = re.search(r'scroll (-?\d+),(-?\d+)', scroll)
        if not m or not port_file.exists():
            print(f'{name}: no picture ({err[-1] if err else rc})')
            continue
        spec = f'{m.group(1)} {m.group(2)} 792 551 {1 if flip else 0} 1 1 1'
        lines.append(f'{name} | {spec} | {port_file}')
        groups.setdefault(save, []).append((name, spec))
        print(f'{name}: scroll {spec} -> {port_file} ({sum(1 for _ in open(port_file))} calls)')
    (tmp / 'manifest.txt').write_text(chr(10).join(lines) + chr(10))
    for i, (save, vs) in enumerate(groups.items()):
        vf = tmp / f'views_{i}.txt'
        vf.write_text(''.join(spec + chr(10) for _n, spec in vs))
        print(f'group {i}: {save} -> {vf} ({len(vs)} view(s))')


def draws_section(exe, game_dir, out_dir, emu_log):
    """Compare the port's `GOC_STREET_DRAWS` lists with the original's own draw calls (EmuStreetDraw.java). The
    view specs must be the same on both sides: phase `draws-views` writes them (and the port's lists)."""
    tmp = out_dir / 'draws'
    tmp.mkdir(parents=True, exist_ok=True)
    if not emu_log:
        print('draws: --emu-log is needed (EmuStreetDraw.java output)')
        return
    emu = parse_emu_draws(emu_log)
    if not emu:
        print(f'draws: no views in {emu_log}')
        return
    manifest = tmp / 'manifest.txt'
    if not manifest.exists():
        print(f'draws: {manifest} missing (run --section draws-views)')
        return
    ok = 0
    for line in manifest.read_text().splitlines():
        f = [x.strip() for x in line.split('|')]
        if len(f) < 4 or f[0].startswith('#'):
            continue
        name, spec, port_file = f[0], f[1], f[2]
        port = parse_port_draws(port_file)
        if spec not in emu:
            print(f'{name}: not in the emulator log (spec {spec})')
            continue
        (pe, pp, same_p), (se, ss, same_s), first = compare_draws(emu[spec], port)
        state = 'identical' if (same_p and same_s and first is None) else 'DIFFERENT'
        print(f'{name}: {state}: pieces {pp} vs {pe} ({"same set" if same_p else "SET DIFFERS"}), sprites {ss} vs {se} ({"same set" if same_s else "SET DIFFERS"})'
              + ('' if first is None else f'  first difference: {first}'))
        ok += state == 'identical'
    print(f'draws: {ok} view(s) identical')


# ---------------------------------------------------------------- scaling

def column_steps(img_path):
    """(mean |d| between neighbouring columns, the share of column pairs whose difference is the full local
    contrast) of a scaled picture: rows every 7th to keep it quick."""
    (w, h), px = png_rgb(img_path)
    tot = 0
    steps = 0
    pairs = 0
    for y in range(0, h, 7):
        row = [px[x, y] for x in range(w)]
        for x in range(1, w):
            a, b = row[x - 1], row[x]
            d = abs(a[0] - b[0]) + abs(a[1] - b[1]) + abs(a[2] - b[2])
            tot += d
            pairs += 1
            if d > 100:
                steps += 1
    return tot / max(pairs, 1), steps / max(pairs, 1)


def compare_pictures(a_path, b_path):
    """(pixels that differ, mean |d| over all pixels) of two pictures of one size."""
    (w, h), pa = png_rgb(a_path)
    (w2, h2), pb = png_rgb(b_path)
    if (w, h) != (w2, h2):
        return None
    n = 0
    tot = 0
    for y in range(h):
        for x in range(w):
            a, b = pa[x, y], pb[x, y]
            d = abs(a[0] - b[0]) + abs(a[1] - b[1]) + abs(a[2] - b[2])
            if d:
                n += 1
                tot += d
    return n, tot / max(w * h, 1)


def scaling_section(exe, game_dir, out_dir, resolutions):
    tmp = out_dir / 'scale'
    tmp.mkdir(parents=True, exist_ok=True)
    saves = find_save(game_dir)
    if not saves:
        print('scaling: no saves; skipped')
        return
    name = saves[0]
    for (cw, ch) in [(1390, 1042), (1280, 960)]:
        pics = {}
        for filt in ['sharp', 'smooth', 'linear']:
            png = tmp / f'street_{cw}x{ch}_{filt}.png'
            rc, out, err = run_port(exe, game_dir, ['--save', name, '--res', 800, '--png', png, '--view', 'street',
                                                    '--shown', f'{cw}x{ch}', f'--{filt}'], tmp)
            if not png.exists():
                print(f'scaling {cw}x{ch} {filt}: no picture ({err[-1] if err else rc})')
                continue
            shown = next((l for l in out if l.startswith('shown ')), '')
            mean, steps = column_steps(png)
            print(f'scaling {cw}x{ch} {filt:<7} mean |d| per column pair {mean:.3f}, full-contrast steps {100 * steps:.2f}%  {shown[:80]}')
            pics[filt] = png
        if len(pics) == 3:
            for a, b in [('smooth', 'linear'), ('sharp', 'smooth')]:
                r = compare_pictures(pics[a], pics[b])
                if r:
                    print(f'  {a} vs {b}: {r[0]} pixels differ, mean |d| {r[1]:.3f} (0..765)')


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    ap.add_argument('--game-dir', default=os.environ.get('OPENGOC_GAME_DIR'))
    ap.add_argument('--exe', default=str(pathlib.Path('target/release/game.exe')))
    ap.add_argument('--out', default=None)
    ap.add_argument('--section', default='menu,organiser,street,boxes')
    ap.add_argument('--res', default='640,800,1024')
    ap.add_argument('--max-diff-report', type=int, default=5)
    ap.add_argument('--draw-manifest', default=None)
    ap.add_argument('--emu-log', default=None)
    a = ap.parse_args()
    if not a.game_dir:
        print('ui_measure: --game-dir or OPENGOC_GAME_DIR is needed')
        return 2
    out_dir = pathlib.Path(a.out or tempfile.mkdtemp(prefix='ui_measure_'))
    out_dir.mkdir(parents=True, exist_ok=True)
    sections = [s.strip() for s in a.section.split(',') if s.strip()]
    exe = pathlib.Path(a.exe).resolve()
    if not exe.exists():
        print(f'ui_measure: {exe} not built (cargo build --release -p game)')
        return 2
    if 'menu' in sections:
        menu_section(exe, a.game_dir, out_dir, a.max_diff_report)
    if 'organiser' in sections:
        organiser_section(exe, a.game_dir, out_dir, [int(r) for r in a.res.split(',')], a.max_diff_report)
    if 'draws-views' in sections:
        if not a.draw_manifest:
            print('draws-views: --draw-manifest FILE is needed')
        else:
            draws_views_section(exe, a.game_dir, out_dir, a.draw_manifest)
    if 'draws' in sections:
        draws_section(exe, a.game_dir, out_dir, a.emu_log)
    if 'boxes' in sections:
        boxes_section(exe, a.game_dir, out_dir, [int(r) for r in a.res.split(',')])
    if 'street' in sections:
        street_section(exe, a.game_dir, out_dir, [int(r) for r in a.res.split(',')])
    if 'scaling' in sections:
        scaling_section(exe, a.game_dir, out_dir, None)
    print(f'pictures and dumps: {out_dir}')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
