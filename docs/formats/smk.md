# Smacker video (`Video\*.smk`, `Video\Cut\*.smk`)

Status: **verified** (run 35 J) — `formats::smk` decodes every frame (index buffer and palette) of the City
loading animations, Intro, Credits and prison bit-exactly as the original decoder does, and the sound of track 1 of
prison / Intro / Credits as its audio routine gives it (tests `frames_match_smackw32`,
`audio_matches_smackw32`; the oracle is a private script that is not in the repository: it runs in the 32-bit PowerShell from the game
folder).

The original plays them with RAD's `SMACKW32.DLL` (imports `_SmackOpen@12` .. `_SmackWait@4`); the game's player is
0x6B80A0 (ctor) / 0x6B81A0 (open) / 0x6B83B0 (step, Esc or the left button stops it) / 0x6B8730 (step without the
wait, the loading animation), docs/systems/frontend.md "Videos".

## Files

| File | Size | Frames | Rate | Sound |
|------|------|-------:|------|-------|
| `Video\City640.smk`, `City800.smk`, `City1024.smk` | 640×480 / 800×600 / 1024×768 | 20 | 29.98 fps | none |
| Opening logo video | 640×480 | 381 | 14.99 fps | 8-bit mono 11 025 Hz |
| `Video\Cut\CREDITS.SMK` | 320×240 | 927 | 19.98 fps | 8-bit mono 11 025 Hz |
| `Video\Cut\INTRO.SMK` and the 14 endings | 320×240 | 114..1510 | 14.99 fps | 16-bit mono 11 025 Hz |

All are version 2 (`SMK2`), no ring frame, no interlace / doubling flags.

## Layout

Header (104 bytes, little-endian): `SMK2`; width, height, frames (u32); frame rate (i32: > 0 milliseconds per frame,
< 0 tens of microseconds, 0 = 100 ms); flags (bit 0 ring frame, bit 1 Y-interlaced, bit 2 Y-doubled); 7 × largest
unpacked audio size; size of the tree data; unpacked sizes of the MMAP, MCLR, FULL, TYPE trees; 7 × audio rate
(bit 31 packed, bit 30 present, bit 29 16-bit, bit 28 stereo, bits 0..23 Hz); a reserved u32.

Then `frames` (+1 with a ring frame) u32 frame sizes (bit 0 key frame, `& ~3` the size), the same number of type
bytes (bit 0 palette chunk, bit 1 + k audio track k), the tree data, then the frames back to back.

**Bits** are read LSB first. An **8-bit tree** is a presence bit, then (if 1) a recursive tree — bit 1 a branch
(left subtree, then right), bit 0 a leaf with an 8-bit value — and a terminating 0 bit; decoding walks it with one
bit per branch (0 left, 1 right); an absent tree gives 0 without reading. A **16-bit tree** (the four header trees
in the order MMAP, MCLR, FULL, TYPE) is a presence bit, the low-byte and high-byte 8-bit trees, three 16-bit escape
values and the recursive tree whose leaves read `low | high << 8` through the two byte trees; a leaf equal to escape
k becomes cache slot k (value 0; unused escapes get extra slots). Every decoded value v that differs from slot 0
shifts the cache (slot 2 = slot 1, slot 1 = slot 0, slot 0 = v); the slots are 0 at the start of each frame.

**Frame**: the palette chunk (first byte × 4 = its length with that byte), the audio chunks of the tracks in the
type byte (u32 length with itself, then the data), the rest is video.

**Palette chunk**: until 256 entries: `0x80 | n` keeps n + 1 entries; `0x40 | n`, offset: copies n + 1 entries of
the previous palette from that offset; otherwise three 6-bit components r (this byte), g, b. 6-bit values become
8-bit as `v << 2 | v >> 4` (what `SMACKW32.DLL` stores at `SmackTag +0x6C`; a rounded `v · 255 / 63` differs from
48 on).

**Video**: 4×4 blocks left to right, top to bottom. A TYPE code: bits 0–1 the kind, bits 2–7 the run index (1..59,
then 128, 256, 512, 1024, 2048 blocks), bits 8–15 a fill colour. Kind 0 (two-colour): MCLR gives `hi << 8 | lo`,
MMAP 16 bits (bit 0 = top-left, rows of four, bit set = hi). Kind 1 (full): per row two FULL codes, the first the
right pixel pair (low byte left), the second the left pair. Kind 2: skip (the previous frame stays). Kind 3: fill
with bits 8–15. The frame buffer is kept between frames.

**Audio** (packed): u32 unpacked size in bytes, then bits: data present, stereo, 16-bit (must match the header), 1,
2 or 4 8-bit trees (`1 << (16-bit + stereo)`), the first samples (16-bit: per channel, right first, 16 bits with
the bytes swapped; 8-bit: 8 bits), then one delta per sample: 16-bit `low | high << 8` from the channel's tree pair
added with 16-bit wraparound, 8-bit a signed byte added with 8-bit wraparound. Unpacked tracks are plain PCM.
