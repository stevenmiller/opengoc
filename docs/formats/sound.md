# Sounds: `Sound/Sound.dat`, `Sound/*.raw`, speech WAVs

Status: **verified** — loader `0x6A57B0` (Sound.dat), `0x733460` (.raw); `formats::sound` tests; samples
exported with `formats::sound::to_wav` / the snippet in PROGRESS sound well-formed (16-bit check: adjacent-sample
difference ≈ 0.2 × amplitude as s16 vs > 1 as u8).

## PCM format (all game sounds)
PCM, 16-bit signed little-endian, mono, 22 050 Hz. `0x733460` builds this `WAVEFORMATEX` inline
(`wFormatTag 1, nChannels 1, 22050, 44100 bytes/s, align 2, 16 bits`). The files have no headers.

## `.raw` files
`Sound/Bulldozer|Click|Excavator|Hammering|IncommingMessage|Jackhammer|NotValid|Saw.raw`: plain PCM as above.
Click, NotValid and IncommingMessage are loaded at startup (`0x6A57B0`); the construction noises by `0x702270`.

## `Sound.dat`

| Offset | Type | Field |
|--------|------|-------|
| 0x00 | u32 ×3 | 20, 20, 2 (`TODO(verify)`) |
| 0x0C | u32 | memory threshold 1 (30 000 000) |
| 0x10 | u32 | cache size below threshold 1 (512 KB) |
| 0x14 | u32 | memory threshold 2 (60 MB) |
| 0x18 | u32 | cache size below threshold 2 (2 MB) |
| 0x1C | u32 | cache size otherwise (4 MB) |
| 0x20 | u32 | `ns` number of samples (75) |
| 0x24 | u32 ×3 | 5, 4, 3 — `+0xC = [0x24]` = at most 5 ambient voices at once (0x6A86A0); `+0x50 = [0x28]*[0x24] + [0x2C]` (`TODO(verify)`) |
| 0x30 | u32 | `nr` number of 60-byte records (2) |
| 0x34 | 36 × ns | samples `{u32 offset, length, id; u8 priority, extra copies, looping, 0; u32 loudness 0..4999, max distance, full-volume distance, Doppler factor (byte), every-n-th scan}` (docs/systems/audio.md) |
| … | 60 × nr | records: looping samples with drifting volume / pan / frequency (u16 +0 sample = 7 / 8; objects 0x6AC800, tick 0x6AC9D0; field layout in `Sound_init_modulators` 0x6AB490) |
| 0xB38 | | PCM data; the samples tile the rest of the file exactly |

The game streams samples from the open file using the cache size chosen from `GlobalMemoryStatus` (rule above).
Startup also reads `Data\Log.dat` (10 000 bytes) into the sound object (`+0x6C`): a 5000-entry u16 curve, likely a
volume table: loudness 0..4999 → DirectSound hundredths of a dB (verified use in 0x6AABD0; `formats::sound::LogTable`).

## Speech
`Samples/{Male,Female}/*.wav` and `Tutorials/WAV/*.WAV` are ordinary RIFF WAV files.
