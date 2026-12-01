# SPDX-License-Identifier: GPL-3.0-or-later
"""Graphics helpers: JASC palette, .spr sprite banks, 8-bit BMP, PNG writing (no third-party modules).

    python -I tools/gfx.py spr  <file.spr> [out.png]     contact sheet of every sprite in a bank
    python -I tools/gfx.py all  <game_dir> <out_dir>     sheets for every .spr under <game_dir>/Graphics

.spr format (docs/formats/spr.md): u32 count; count x {i16 w, h, x, y, frame_w, frame_h; u32 offset}; pixel data
(w*h bytes per sprite, row-major, 8-bit palette indices, 0 = transparent) at the absolute offsets.
"""
import os
import struct
import sys
import zlib

TRANSPARENT = 0


def load_jasc(path):
    lines = open(path, "r", encoding="latin-1").read().split()
    assert lines[0] == "JASC-PAL"
    n = int(lines[2])
    v = list(map(int, lines[3:3 + 3 * n]))
    return [tuple(v[3 * i:3 * i + 3]) for i in range(n)]


def read_spr(path):
    d = open(path, "rb").read()
    n = struct.unpack_from("<I", d)[0]
    out = []
    for i in range(n):
        w, h, x, y, fw, fh, off = struct.unpack_from("<6hI", d, 4 + 16 * i)
        out.append({"w": w, "h": h, "x": x, "y": y, "fw": fw, "fh": fh, "pix": d[off:off + w * h]})
    return out


def read_bmp8(path):
    """Returns (w, h, palette, rows top-down) for an uncompressed 8-bit BMP."""
    d = open(path, "rb").read()
    assert d[:2] == b"BM", path
    off = struct.unpack_from("<I", d, 10)[0]
    hsz, w, h, _, bpp, comp = struct.unpack_from("<IiiHHI", d, 14)
    assert bpp == 8 and comp == 0, (path, bpp, comp)
    ncol = struct.unpack_from("<I", d, 46)[0] or 256
    pal = [(d[14 + hsz + 4 * i + 2], d[14 + hsz + 4 * i + 1], d[14 + hsz + 4 * i]) for i in range(ncol)]
    stride = (w + 3) & ~3
    rows = [d[off + r * stride:off + r * stride + w] for r in range(abs(h))]
    if h > 0:
        rows.reverse()
    return w, abs(h), pal, rows


def write_png(path, w, h, rgba_rows):
    def chunk(t, data):
        c = struct.pack(">I", len(data)) + t + data
        return c + struct.pack(">I", zlib.crc32(t + data) & 0xFFFFFFFF)
    raw = b"".join(b"\0" + bytes(r) for r in rgba_rows)
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(raw, 6)) + chunk(b"IEND", b"")
    os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
    open(path, "wb").write(png)


def sheet(sprites, pal, max_w=1024, gap=2):
    """Lay sprites out left to right in rows; returns (w, h, rgba rows)."""
    x = y = row_h = W = 0
    places = []
    for s in sprites:
        if x and x + s["w"] > max_w:
            x, y, row_h = 0, y + row_h + gap, 0
        places.append((x, y))
        x += max(s["w"], 1) + gap
        row_h = max(row_h, s["h"])
        W = max(W, x)
    H = y + row_h
    W, H = max(W, 1), max(H, 1)
    img = [bytearray(b"\x40\x40\x40\xff" * W) for _ in range(H)]
    for s, (px, py) in zip(sprites, places):
        for r in range(s["h"]):
            line = s["pix"][r * s["w"]:(r + 1) * s["w"]]
            for c, v in enumerate(line):
                if v != TRANSPARENT:
                    rgb = pal[v]
                    img[py + r][4 * (px + c):4 * (px + c) + 4] = bytes((rgb[0], rgb[1], rgb[2], 255))
    return W, H, img


def main():
    cmd = sys.argv[1]
    if cmd == "spr":
        path = sys.argv[2]
        game = path[:path.lower().index("graphics")]
        pal = load_jasc(os.path.join(game, "Graphics", "game.pal"))
        out = sys.argv[3] if len(sys.argv) > 3 else os.path.splitext(os.path.basename(path))[0] + ".png"
        write_png(out, *sheet(read_spr(path), pal))
    elif cmd == "all":
        game, out = sys.argv[2], sys.argv[3]
        pal = load_jasc(os.path.join(game, "Graphics", "game.pal"))
        for dp, _, fs in os.walk(os.path.join(game, "Graphics")):
            for f in fs:
                if f.lower().endswith(".spr"):
                    rel = os.path.relpath(os.path.join(dp, f), game)
                    write_png(os.path.join(out, os.path.splitext(rel)[0] + ".png"), *sheet(read_spr(os.path.join(dp, f)), pal))
        print("done")


if __name__ == "__main__":
    if sys.argv[1] != "tyl":
        main()


def tiles(path, size, header=0, stride=None, limit=None):
    """Raw square tiles (size*size bytes each) after `header` bytes, `stride` bytes apart (default size*size)."""
    d = open(path, "rb").read()
    stride = stride or size * size
    n = (len(d) - header) // stride
    if limit:
        n = min(n, limit)
    return [{"w": size, "h": size, "pix": d[header + i * stride:header + i * stride + size * size]} for i in range(n)]


if __name__ == "__main__" and sys.argv[1] == "tyl":
    # python -I tools/gfx.py tyl <file> <size> <header> <stride> <out.png> [limit]
    game = sys.argv[2][:sys.argv[2].lower().index("graphics")]
    pal = load_jasc(os.path.join(game, "Graphics", "game.pal"))
    lim = int(sys.argv[7]) if len(sys.argv) > 7 else None
    write_png(sys.argv[6], *sheet(tiles(sys.argv[2], int(sys.argv[3]), int(sys.argv[4]), int(sys.argv[5]) or None, lim), pal, max_w=32 * 34))
