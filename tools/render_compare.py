# SPDX-License-Identifier: GPL-3.0-or-later
r"""Street view against the original's own rendering: per-pixel comparison, counts only.

    python tools/render_compare.py --game-dir GAME_DIR --manifest FILE [--out-dir DIR] [--tol N]

Manifest lines: `name | original surface | port frame (PNG) [| original call log | port draw list]`, `#` comments allowed.
The optional two columns compare the original's sprite calls (`<out>.<n>.calls`) with the port's `GOC_STREET_DRAWS` list.
  * the original surface is a `.surf` file written by `tools/oracle/render_oracle.py`: the original's own street drawing
    (StreetDraw_region 0x5C5400) as 8-bit palette indices, 800 x 600, the picture window-relative at (0, 0);
  * the port frame is the PNG of `game --res 800 --png F --view street` (the street picture over the whole 800 x 600).
The surface goes through `Graphics/game.pal` (read from GAME_DIR) and the picture is compared with the port frame. Output per frame: pixels compared, pixels differing, and the classes of the difference
(bounding boxes, rows / columns, whether the differing pixels are where the original drew colour index 0, how far
apart the colours are). With --out-dir the original's frame and a difference map are written as PNG files there
(keep that folder outside the repo: the pictures are the game's art).
"""
import argparse
import pathlib
import struct
import sys
import zlib

import numpy as np

SW, SH = 800, 600
WX, WY, WW, WH = 0, 0, 800, 600  # the street picture inside the surface: window-relative, the port's snapshot size


def load_palette(game_dir):
    """`Graphics/game.pal` (JASC text) as a 256 x 3 uint8 array."""
    text = (pathlib.Path(game_dir) / 'Graphics' / 'game.pal').read_text(errors='replace').split()
    assert text[0] == 'JASC-PAL', 'unexpected palette header'
    n = int(text[2])
    vals = [int(x) for x in text[3:3 + 3 * n]]
    pal = np.zeros((256, 3), np.uint8)
    pal[:n] = np.array(vals, np.uint8).reshape(n, 3)
    return pal


def load_bmp_palette(path):
    """An 8-bit BMP's own 256-entry palette (the file stores b, g, r, 0) as a 256 x 3 uint8 array."""
    d = pathlib.Path(path).read_bytes()
    n = struct.unpack_from('<I', d, 46)[0]
    pal = np.zeros((256, 3), np.uint8)
    for i in range(min(n, 256)):
        b, g, r = d[54 + 4 * i], d[54 + 4 * i + 1], d[54 + 4 * i + 2]
        pal[i] = (r, g, b)
    return pal


# The organiser's book picture by screen size (docs/ui-parity.md): the original loads the BMP and puts its palette on the
# display, so the frame's 8-bit indices must be read through the book's own palette, not `game.pal`. Measured difference:
# the 640 picture's palette differs from game.pal at 247 of 256 entries by up to 3 per channel; the 800 and 1024 ones are
# equal except the 800 entry 0 (colour key, unused by the picture); read back from the display by the oracle's palette log.
ORGANISER_BOOK = {640: 'Graphics/Interface/640/NEWSPAPER.bmp', 800: 'Graphics/Interface/800/newspaper.bmp',
                  1024: 'Graphics/Interface/800/newspaper1024.bmp'}


def organiser_palette(game_dir, res):
    """The palette the original's organiser screen shows at `res`: its book picture's, or game.pal if the file is absent."""
    rel = ORGANISER_BOOK.get(int(res))
    p = pathlib.Path(game_dir) / rel if rel else None
    if p is not None and p.exists():
        return load_bmp_palette(p)
    return load_palette(game_dir)


def write_png(path, rgb):
    h, w, _ = rgb.shape
    raw = b''.join(b'\0' + rgb[y].tobytes() for y in range(h))

    def chunk(t, d):
        c = struct.pack('>I', len(d)) + t + d
        return c + struct.pack('>I', zlib.crc32(t + d) & 0xFFFFFFFF)

    pathlib.Path(path).write_bytes(b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0))
                                   + chunk(b'IDAT', zlib.compress(raw, 6)) + chunk(b'IEND', b''))


def read_png(path):
    """An 8-bit RGB / RGBA PNG as h x w x 3 (PIL when present, else not supported)."""
    from PIL import Image
    return np.array(Image.open(path).convert('RGB'))


def classify(orig, port, idx):
    """Counts of the difference between two h x w x 3 pictures; `idx` is the original's colour index per pixel."""
    diff = np.any(orig != port, axis=2)
    n = int(diff.sum())
    out = {'compared': int(diff.size), 'differing': n}
    if n == 0:
        return out
    ys, xs = np.nonzero(diff)
    out['bbox'] = (int(xs.min()), int(ys.min()), int(xs.max()) + 1, int(ys.max()) + 1)
    out['rows_touched'] = int(diff.any(axis=1).sum())
    out['cols_touched'] = int(diff.any(axis=0).sum())
    out['orig_index_0'] = int((diff & (idx == 0)).sum())  # the original left the pixel empty (never painted)
    delta = np.abs(orig.astype(int) - port.astype(int)).max(axis=2)[diff]
    out['small_delta_le_8'] = int((delta <= 8).sum())
    out['large_delta_gt_64'] = int((delta > 64).sum())
    # 16 x 16 blocks holding a difference: shows whether it is a few places or the whole picture
    bh, bw = (diff.shape[0] + 15) // 16, (diff.shape[1] + 15) // 16
    pad = np.zeros((bh * 16, bw * 16), bool)
    pad[:diff.shape[0], :diff.shape[1]] = diff
    blocks = pad.reshape(bh, 16, bw, 16).any(axis=(1, 3))
    out['blocks_16x16_with_difference'] = (int(blocks.sum()), int(blocks.size))
    return out


def compare(game_dir, surf_path, port_path, out_dir=None, name='frame', crop=None, exclude=(), size=None, orig_origin=None,
            palette=None):
    """`crop` = (x, y, w, h) of the frames to compare (default: the street picture); `exclude` = rectangles left out
    (parts the port draws over the picture: its clock, toolbar); `palette` = the palette the original's screen shows
    (default `Graphics/game.pal`; the organiser frames pass their book picture's, see `organiser_palette`)."""
    pal = load_palette(game_dir) if palette is None else palette
    port = read_png(port_path)
    sw, sh = size or (port.shape[1], port.shape[0])  # the surface has the screen's size, the port frame the same
    raw = pathlib.Path(surf_path).read_bytes()
    if len(raw) != sw * sh or port.shape[:2] != (sh, sw):
        return {'error': 'surface %d bytes, port frame %dx%d, expected %dx%d' % (len(raw), port.shape[1], port.shape[0], sw, sh)}
    surf = np.frombuffer(raw, np.uint8).reshape(sh, sw)
    cx, cy, cw, ch = crop or (0, 0, sw, sh)
    ox, oy = orig_origin or (cx, cy)  # where the same rectangle sits in the original's surface (window-relative: 0, 0)
    idx = surf[oy:oy + ch, ox:ox + cw]
    orig = pal[idx]
    port = port[cy:cy + ch, cx:cx + cw].copy()
    keep = np.ones(idx.shape, bool)
    for (x, y, w, h) in exclude:  # excluded pixels count as neither compared nor differing
        keep[max(y - cy, 0):max(y + h - cy, 0), max(x - cx, 0):max(x + w - cx, 0)] = False
    port[~keep] = orig[~keep]
    res = classify(orig, port, idx)
    res['compared'] = int(keep.sum())
    if out_dir:
        out = pathlib.Path(out_dir)
        out.mkdir(parents=True, exist_ok=True)
        write_png(out / f'{name}.original.png', orig)
        d = np.zeros_like(orig)
        d[...] = (orig // 4)
        d[np.any(orig != port, axis=2)] = (255, 0, 255)
        write_png(out / f'{name}.diff.png', d)
    return res


def compare_calls(calls_path, port_path, bounds=(SW, SH)):
    """The original's sprite calls against the port's `GOC_STREET_DRAWS` sprite rectangles (counts only).

    A line of the original's call log is `s a1..a6 w h idx` (the thunk 0x401500 into `Sprite_draw_under` 0x5CC720: arg 2 / 3
    the cell position, arg 4 the sprite record, arg 5 / 6 the offsets inside it; w, h the record's first two words, read by
    the oracle). From the routine's own use of them (TODO(verify) beyond this): the sprite's left edge is arg2 + arg5 and its
    bottom edge arg3 + arg6, so the rectangle is (arg2 + arg5, arg3 + arg6 - h, w, h). The original logs a call before it
    clips; the port drops what lies outside the picture, so the original's off-screen calls are counted apart."""
    from collections import Counter
    orig = [tuple(int(x) for x in l.split()[1:]) for l in pathlib.Path(calls_path).read_text().splitlines()
            if l.startswith('s ')]
    rects = Counter((a[1] + a[4], a[2] + a[5] - a[7], a[6], a[7]) for a in orig)
    port = Counter()
    plines = pathlib.Path(port_path).read_text(errors='replace').splitlines()
    for n in range(8, 1, -1):  # a play-script run draws the same frame several times and the list appends: use one copy
        if len(plines) % n == 0 and plines == plines[:len(plines) // n] * n:
            plines = plines[:len(plines) // n]
            break
    for l in plines:
        f = l.split()
        if len(f) >= 5 and not f[4].startswith('piece'):
            port[tuple(int(x) for x in f[:4])] += 1
    visible = lambda r: r[0] + r[2] > 0 and r[1] + r[3] > 0 and r[0] < bounds[0] and r[1] < bounds[1]
    only_orig, only_port = rects - port, port - rects
    return {'original_calls': len(orig), 'port_sprites': sum(port.values()), 'matched': sum((rects & port).values()),
            'original_only_visible': sum(c for r, c in only_orig.items() if visible(r)),
            'original_only_offscreen': sum(c for r, c in only_orig.items() if not visible(r)),
            'port_only': sum(only_port.values())}


def main(argv):
    ap = argparse.ArgumentParser()
    ap.add_argument('--game-dir')
    ap.add_argument('--manifest')
    ap.add_argument('--suite', help='a suite file (see tools/render_suite.py): port frames, the original run per save, all compared')
    ap.add_argument('--only', help='with --suite: frame names, comma separated')
    ap.add_argument('--no-oracle', action='store_true', help='with --suite: compare the last run of the original again')
    ap.add_argument('--table', help='with --suite: write the markdown table here')
    ap.add_argument('--out-dir')
    ap.add_argument('--crop', help='x,y,w,h of the frames to compare (default 0,0,800,600)')
    ap.add_argument('--exclude', action='append', default=[], help='x,y,w,h left out of the comparison (repeatable)')
    a = ap.parse_args(argv)
    if a.suite:
        import render_suite
        return render_suite.run_suite(a.suite, set(a.only.split(',')) if a.only else None, a.no_oracle, a.table)
    if not a.manifest:
        ap.error('--manifest or --suite is needed')
    if not a.game_dir:
        ap.error('--game-dir is needed with --manifest')
    rect = lambda s: tuple(int(v) for v in s.split(','))
    crop = rect(a.crop) if a.crop else None
    exclude = [rect(e) for e in a.exclude]
    tot_c = tot_d = frames = 0
    for raw in pathlib.Path(a.manifest).read_text().splitlines():
        f = [x.strip() for x in raw.split('|')]
        if len(f) < 3 or raw.lstrip().startswith('#'):
            continue
        name, surf, port = f[:3]
        r = compare(a.game_dir, surf, port, a.out_dir, name, crop, exclude)
        if 'error' in r:
            print(f'{name}: {r["error"]}')
            continue
        frames += 1
        tot_c += r['compared']
        tot_d += r['differing']
        extra = ''.join(f', {k} {v}' for k, v in r.items() if k not in ('compared', 'differing'))
        print(f'{name}: {r["compared"]} pixels compared, {r["differing"]} differing{extra}')
        if len(f) >= 5 and f[3] and f[4]:  # optional: original call log | port draw list
            c = compare_calls(f[3], f[4])
            print(f'{name}: sprite calls: ' + ', '.join(f'{k} {v}' for k, v in c.items()))
    print(f'render_compare: {frames} frame(s), {tot_c} pixels compared, {tot_d} differing')
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
