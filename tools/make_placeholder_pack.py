#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Generate an independently created, partial sound and font asset pack."""
import argparse
import math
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


def cue_samples(seed, rate=22050, duration=0.24):
    """Create an original, short, identifiable tone from a stable path-derived seed."""
    count = int(rate * duration)
    frequency = 220 + seed * 17
    samples = bytearray()
    for i in range(count):
        envelope = min(1.0, i / 300, (count - i) / 900)
        value = int(9000 * envelope * math.sin(2 * math.pi * frequency * i / rate))
        samples.extend(struct.pack("<h", value))
    return bytes(samples)


GLYPHS = {
    "A": ("01110", "10001", "10001", "11111", "10001", "10001", "10001"),
    "B": ("11110", "10001", "10001", "11110", "10001", "10001", "11110"),
    "C": ("01111", "10000", "10000", "10000", "10000", "10000", "01111"),
    "D": ("11110", "10001", "10001", "10001", "10001", "10001", "11110"),
    "E": ("11111", "10000", "10000", "11110", "10000", "10000", "11111"),
    "F": ("11111", "10000", "10000", "11110", "10000", "10000", "10000"),
    "G": ("01111", "10000", "10000", "10111", "10001", "10001", "01111"),
    "H": ("10001", "10001", "10001", "11111", "10001", "10001", "10001"),
    "I": ("11111", "00100", "00100", "00100", "00100", "00100", "11111"),
    "J": ("00111", "00010", "00010", "00010", "10010", "10010", "01100"),
    "K": ("10001", "10010", "10100", "11000", "10100", "10010", "10001"),
    "L": ("10000", "10000", "10000", "10000", "10000", "10000", "11111"),
    "M": ("10001", "11011", "10101", "10101", "10001", "10001", "10001"),
    "N": ("10001", "11001", "10101", "10011", "10001", "10001", "10001"),
    "O": ("01110", "10001", "10001", "10001", "10001", "10001", "01110"),
    "P": ("11110", "10001", "10001", "11110", "10000", "10000", "10000"),
    "Q": ("01110", "10001", "10001", "10001", "10101", "10010", "01101"),
    "R": ("11110", "10001", "10001", "11110", "10100", "10010", "10001"),
    "S": ("01111", "10000", "10000", "01110", "00001", "00001", "11110"),
    "T": ("11111", "00100", "00100", "00100", "00100", "00100", "00100"),
    "U": ("10001", "10001", "10001", "10001", "10001", "10001", "01110"),
    "V": ("10001", "10001", "10001", "10001", "10001", "01010", "00100"),
    "W": ("10001", "10001", "10001", "10101", "10101", "10101", "01010"),
    "X": ("10001", "10001", "01010", "00100", "01010", "10001", "10001"),
    "Y": ("10001", "10001", "01010", "00100", "00100", "00100", "00100"),
    "Z": ("11111", "00001", "00010", "00100", "01000", "10000", "11111"),
    "0": ("01110", "10001", "10011", "10101", "11001", "10001", "01110"),
    "1": ("00100", "01100", "00100", "00100", "00100", "00100", "01110"),
    "2": ("01110", "10001", "00001", "00010", "00100", "01000", "11111"),
    "3": ("11110", "00001", "00001", "01110", "00001", "00001", "11110"),
    "4": ("00010", "00110", "01010", "10010", "11111", "00010", "00010"),
    "5": ("11111", "10000", "10000", "11110", "00001", "00001", "11110"),
    "6": ("01110", "10000", "10000", "11110", "10001", "10001", "01110"),
    "7": ("11111", "00001", "00010", "00100", "01000", "01000", "01000"),
    "8": ("01110", "10001", "10001", "01110", "10001", "10001", "01110"),
    "9": ("01110", "10001", "10001", "01111", "00001", "00001", "01110"),
    "?": ("01110", "10001", "00001", "00010", "00100", "00000", "00100"),
    "!": ("00100", "00100", "00100", "00100", "00100", "00000", "00100"),
    ".": ("00000", "00000", "00000", "00000", "00000", "00110", "00110"),
    ",": ("00000", "00000", "00000", "00000", "00110", "00110", "00100"),
    ":": ("00000", "00110", "00110", "00000", "00110", "00110", "00000"),
    ";": ("00000", "00110", "00110", "00000", "00110", "00110", "00100"),
    "-": ("00000", "00000", "00000", "11111", "00000", "00000", "00000"),
    "+": ("00000", "00100", "00100", "11111", "00100", "00100", "00000"),
    "/": ("00001", "00010", "00010", "00100", "01000", "01000", "10000"),
    "'": ("00100", "00100", "00010", "00000", "00000", "00000", "00000"),
    "(": ("00010", "00100", "01000", "01000", "01000", "00100", "00010"),
    ")": ("01000", "00100", "00010", "00010", "00010", "00100", "01000"),
    "=": ("00000", "11111", "00000", "11111", "00000", "00000", "00000"),
    "_": ("00000", "00000", "00000", "00000", "00000", "00000", "11111"),
    '"': ("01010", "01010", "01010", "00000", "00000", "00000", "00000"),
    "#": ("01010", "11111", "01010", "01010", "11111", "01010", "00000"),
    "$": ("00100", "01111", "10100", "01110", "00101", "11110", "00100"),
    "%": ("11001", "11010", "00100", "01000", "10110", "00110", "00000"),
    "&": ("01100", "10010", "10100", "01000", "10101", "10010", "01101"),
    "*": ("00000", "10101", "01110", "11111", "01110", "10101", "00000"),
    "<": ("00010", "00100", "01000", "10000", "01000", "00100", "00010"),
    ">": ("01000", "00100", "00010", "00001", "00010", "00100", "01000"),
    "@": ("01110", "10001", "10111", "10101", "10111", "10000", "01110"),
    "[": ("01110", "01000", "01000", "01000", "01000", "01000", "01110"),
    "\\": ("10000", "01000", "01000", "00100", "00010", "00010", "00001"),
    "]": ("01110", "00010", "00010", "00010", "00010", "00010", "01110"),
    "^": ("00100", "01010", "10001", "00000", "00000", "00000", "00000"),
    "`": ("01000", "00100", "00000", "00000", "00000", "00000", "00000"),
    "{": ("00010", "00100", "00100", "01000", "00100", "00100", "00010"),
    "|": ("00100", "00100", "00100", "00100", "00100", "00100", "00100"),
    "}": ("01000", "00100", "00100", "00010", "00100", "00100", "01000"),
    "~": ("00000", "00000", "01001", "10110", "00000", "00000", "00000"),
}


def glyph_bank(ink):
    """Pack 256 codepoints as 6x8 masks, with independently drawn printable ASCII."""
    sprites = []
    for code in range(256):
        char = chr(code)
        rows = GLYPHS.get(char, GLYPHS.get(char.upper(), GLYPHS["?"]))
        pixels = bytearray(6 * 8)
        if char == " ":
            pass
        elif 32 <= code <= 126:
            for y, row in enumerate(rows):
                for x, bit in enumerate(row):
                    if bit == "1":
                        pixels[(y + 1) * 6 + x] = ink
        sprites.append((6, 8, bytes(pixels)))
    table_end = 4 + 16 * len(sprites)
    out = bytearray(struct.pack("<I", len(sprites)))
    offset = table_end
    for w, h, pixels in sprites:
        out.extend(struct.pack("<hhhhhhI", w, h, 0, 0, w, h, offset))
        offset += len(pixels)
    for _, _, pixels in sprites:
        out.extend(pixels)
    return bytes(out), sprites


def bitmap(width, height):
    stride = (width + 3) & ~3
    offset = 14 + 40 + 256 * 4
    size = stride * height
    header = struct.pack("<2sIHHI", b"BM", offset + size, 0, 0, offset)
    header += struct.pack("<IiiHHIIiiII", 40, width, height, 1, 8, 0, size, 0, 0, 256, 0)
    palette = b"".join(bytes((i, i, i, 0)) for i in range(256))
    return header + palette + bytes([48]) * size


def art_bank():
    art_count = 256
    table_end = 4 + 16 * art_count
    art = struct.pack("<I", art_count)
    art += b"".join(struct.pack("<hhhhhhI", 32, 32, 0, 0, 32, 32, table_end + i * 1024) for i in range(art_count))
    return art + b"".join(tile(i) for i in range(art_count))


def raw_paths():
    audio = (ROOT / "crates/game/src/audio.rs").read_text(encoding="utf-8")
    raw = re.findall(r'raw\("(Sound/[^"\n]+\.raw)"\)', audio)
    construction = re.findall(r'"([^"\n]+)"', section(audio, "pub const CONSTRUCTION_FILES:", "];"))
    return raw, construction


def main(*, voice_placeholders=True, licence="CC0-1.0"):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=pathlib.Path)
    args = parser.parse_args()
    phrases = (ROOT / "crates/sim/src/tick/sounds.rs").read_text(encoding="utf-8")
    gfx = (ROOT / "crates/game/src/gfx.rs").read_text(encoding="utf-8")
    street = (ROOT / "crates/game/src/street.rs").read_text(encoding="utf-8")
    org = (ROOT / "crates/game/src/org_art.rs").read_text(encoding="utf-8")
    menu = (ROOT / "crates/game/src/mainmenu.rs").read_text(encoding="utf-8")
    raw, construction = raw_paths()
    names = re.findall(r'"([^"\n]+)"', section(phrases, "pub fn phrase_name", "];"))
    if not raw or not construction or not names:
        raise SystemExit("loader source did not contain the expected sound names")
    root = args.output
    root.mkdir(parents=True, exist_ok=True)
    # Remove older generated overrides so rebuilding a pack cannot retain fake simulation rules.
    (root / "actors.json").unlink(missing_ok=True)
    (root / "actors.toml").unlink(missing_ok=True)
    provenance = ("Generated from scratch by tools/make_placeholder_pack.py; no external sources"
                  if voice_placeholders else "Generated placeholder assets; see sound_provenance for audio credits")
    (root / "manifest.toml").write_text(f'version = 1\nid = "opengoc-placeholder"\nlicence = "{licence}"\nprovenance = "{provenance}"\ncategories = ["sound", "fonts", "graphics", "map-tiles", "music"]\n', encoding="utf-8")
    # Deliberately omit actor descriptions: they override simulation metadata. Preserve the
    # install's actor rules while using the pack's replacement sprite pixels.
    raw_cues = raw + [f"Sound/{name}.raw" for name in construction]
    for cue_id, rel in enumerate(raw_cues):
        path = root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(cue_samples(cue_id))
    wavs = ["Sound/Test.wav"] + [f"Samples/{gender}/{name}.wav" for gender in ("Male", "Female") for name in names]
    for cue_id, rel in enumerate(wavs, start=len(raw_cues)):
        path = root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        if not voice_placeholders and rel.startswith("Samples/"):
            # A previous default build may have left a tone here.
            if path.is_file():
                with wave.open(str(path), "rb") as old:
                    generated = old.readframes(old.getnframes()) == cue_samples(cue_id)
                if generated:
                    path.unlink()
            continue
        with wave.open(str(path), "wb") as output:
            output.setnchannels(1)
            output.setsampwidth(2)
            output.setframerate(22050)
            output.writeframes(cue_samples(cue_id))
    if not voice_placeholders:
        wavs = ["Sound/Test.wav"]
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
    for rel in sorted(fonts):
        ink = 255 if "Interface/" in rel or "SP_" in rel else 1
        bank, _ = glyph_bank(ink)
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
    art = art_bank()
    for rel in sorted(art_paths):
        path = root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(art)
    print(f"Generated {len(raw) + len(construction)} raw files, {len(wavs)} WAV files, {len(fonts)} fonts, and {len(art_paths)} art banks")


if __name__ == "__main__":
    main()
