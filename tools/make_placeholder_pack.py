#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Generate an independently created, partial sound and font asset pack."""
import argparse
import pathlib
import re
import struct
import wave

ROOT = pathlib.Path(__file__).resolve().parents[1]


def section(text, start, end):
    return text.split(start, 1)[1].split(end, 1)[0]


def tile(number):
    digits = ("111101101101111", "010110010010111", "111001111100111", "111001111001111", "101101111001001", "111100111001111", "111100111101111", "111001001001001", "111101111101111", "111101111001111")
    pixels = bytearray([32]) * (32 * 32)
    for x in range(32):
        pixels[x] = pixels[31 * 32 + x] = 192
        pixels[x * 32] = pixels[x * 32 + 31] = 192
    for pos, char in enumerate(str(number)[-5:]):
        pattern = digits[int(char)]
        for y in range(5):
            for x in range(3):
                if pattern[y * 3 + x] == "1":
                    pixels[(13 + y) * 32 + 3 + pos * 5 + x] = 255
    return bytes(pixels)


def bitmap(width, height):
    stride = (width + 3) & ~3
    offset = 14 + 40 + 256 * 4
    size = stride * height
    header = struct.pack("<2sIHHI", b"BM", offset + size, 0, 0, offset)
    header += struct.pack("<IiiHHIIiiII", 40, width, height, 1, 8, 0, size, 0, 0, 256, 0)
    palette = b"".join(bytes((i, i, i, 0)) for i in range(256))
    return header + palette + bytes([48]) * size


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=pathlib.Path)
    args = parser.parse_args()
    audio = (ROOT / "crates/game/src/audio.rs").read_text(encoding="utf-8")
    phrases = (ROOT / "crates/sim/src/tick/sounds.rs").read_text(encoding="utf-8")
    gfx = (ROOT / "crates/game/src/gfx.rs").read_text(encoding="utf-8")
    street = (ROOT / "crates/game/src/street.rs").read_text(encoding="utf-8")
    org = (ROOT / "crates/game/src/org_art.rs").read_text(encoding="utf-8")
    menu = (ROOT / "crates/game/src/mainmenu.rs").read_text(encoding="utf-8")
    raw = re.findall(r'raw\("(Sound/[^"\n]+\.raw)"\)', audio)
    construction = re.findall(r'"([^"\n]+)"', section(audio, "pub const CONSTRUCTION_FILES:", "];"))
    names = re.findall(r'"([^"\n]+)"', section(phrases, "pub fn phrase_name", "];"))
    if not raw or not construction or not names:
        raise SystemExit("loader source did not contain the expected sound names")
    root = args.output
    root.mkdir(parents=True, exist_ok=True)
    (root / "manifest.toml").write_text('version = 1\nid = "opengoc-placeholder"\nlicence = "CC0-1.0"\ncategories = ["sound", "fonts", "graphics", "map-tiles", "music"]\n', encoding="utf-8")
    for rel in raw + [f"Sound/{name}.raw" for name in construction]:
        path = root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(bytes(2))
    wavs = ["Sound/Test.wav"] + [f"Samples/{gender}/{name}.wav" for gender in ("Male", "Female") for name in names]
    for rel in wavs:
        path = root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        with wave.open(str(path), "wb") as output:
            output.setnchannels(1)
            output.setsampwidth(2)
            output.setframerate(22050)
            output.writeframes(bytes(2))
    music = root / "Music"
    music.mkdir(parents=True, exist_ok=True)
    # MPEG-1 Layer III frames with zero side information and zero spectral data.
    silent_frame = bytes.fromhex("ff fb 90 00") + bytes(413)
    for track in range(8):
        (music / f"{track}.mp3").write_bytes(silent_frame * 40)
    palette = root / "Graphics/game.pal"
    palette.parent.mkdir(parents=True, exist_ok=True)
    palette.write_text("JASC-PAL\n0100\n256\n" + "".join(f"{i} {i} {i}\n" for i in range(256)), encoding="ascii")
    map_dir = root / "Graphics/Map Graphics"
    map_dir.mkdir(parents=True, exist_ok=True)
    for name in ("maptiles.tyl", "EcoOverlay.tyl"):
        (map_dir / name).write_bytes(b"".join(tile(i) for i in range(0x47)))
    (map_dir / "lowborders.tyl").write_bytes(struct.pack("<I", 256) + b"".join(tile(i) for i in range(256)))
    (map_dir / "locations.tyl").write_bytes(b"".join(tile(i) + bytes(4) for i in range(8192)))
    fonts = set(re.findall(r'"(Graphics/[^"\n]*Font\.spr)"', gfx))
    fonts.update("Graphics/Interface/800/" + name for name in re.findall(r'"(SP_[A-Z_]+_FONT\.spr)"', gfx))
    if not fonts:
        raise SystemExit("loader source did not contain the expected font names")
    count = 256
    table_end = 4 + 16 * count
    bank = struct.pack("<I", count)
    bank += b"".join(struct.pack("<hhhhhhI", 1, 1, 0, 0, 1, 1, table_end + i) for i in range(count))
    bank += bytes([1]) * count
    for rel in sorted(fonts):
        path = root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(bank)
    bitmaps = {}
    for width, height in ((640, 480), (800, 600)):
        bitmaps[f"Graphics/Interface/{width}/Newspaper.bmp"] = (width, height)
    bitmaps["Graphics/Interface/800/Newspaper1024.bmp"] = (1024, 768)
    for name in re.findall(r'"([^"\n/\\\\]+\.bmp)"', menu):
        bitmaps[f"Graphics/Menu/{name}"] = (640, 480)
    for width, height in ((640, 480), (800, 600), (1024, 768)):
        for prefix in ("Loading", "Prison"):
            bitmaps[f"Graphics/{prefix}{width}.bmp"] = (width, height)
    for rel, (width, height) in bitmaps.items():
        path = root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(bitmap(width, height))
    art_paths = set(re.findall(r'"(Graphics/[^"\n]+\.spr)"', gfx + street + menu)) - fonts
    org_names = re.findall(r'"([^"\n]+\.spr)"', section(org, "const FILES:", "];"))
    art_paths.update(f"Graphics/Interface/{size}/{name}" for size in (640, 800) for name in org_names)
    art_count = 256
    table_end = 4 + 16 * art_count
    art = struct.pack("<I", art_count)
    art += b"".join(struct.pack("<hhhhhhI", 32, 32, 0, 0, 32, 32, table_end + i * 1024) for i in range(art_count))
    art += b"".join(tile(i) for i in range(art_count))
    for rel in sorted(art_paths):
        path = root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(art)
    print(f"Generated {len(raw) + len(construction)} raw files, {len(wavs)} WAV files, {len(fonts)} fonts, and {len(art_paths)} art banks")


if __name__ == "__main__":
    main()
