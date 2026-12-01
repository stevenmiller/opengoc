# `.xtx` encrypted text tables and the text-table reader

Status: **verified** — code read at `0x701470` (open), `0x701910` (skip blanks/comments), `0x701c60` (read int),
`0x701b70` (read string), `0x701a40` (skip line); all 29 `.xtx` files decrypt to readable, commented tables
(`tools/xtx.py` reads the install and a decoded output folder).

## Encryption

Process the file in 32-bit little-endian words: `word ^= 0xFADEDEAF`.
Leftover bytes (file size mod 4 = 1–3): the game runs `byte = ~byte` once per leftover byte, **but its pointer
never advances**, so only the first leftover byte is touched, 1–3 times (net effect: flipped if 1 or 3 leftover
bytes, unchanged if 2), and the other leftover bytes stay as stored. The shipped files were evidently produced
with the same routine (History.xtx ends `9B 65 72` → `d e r`). Encrypting is the same operation.

## File lookup (`TextFile::open`, 0x701470)

The code always asks for `Data\<name>.txt` (see table of names at `0x79D928`).

1. Try the name as given. If it exists: read it; if the name ends with `.xtx` (case-insensitive) decrypt it.
2. Otherwise, if the name ends with `.txt`: change the extension to `.xtx`, open and **decrypt**.
3. Otherwise (other extension): change it to `.txt`, open, no decryption.

So a plain `.txt` next to the `.xtx` overrides it — this is how the community fix `Data\Character Generation.txt`
works (the original `Character Generation.xtx` is not in the store install at all).

## Tokens

The reader is a byte stream with a position; every read function starts with **skip** (0x701910):
skip spaces/tabs/CR/LF; if the next char is `#`, skip to the end of the line (`\r\n` or `\n`) and repeat.

| Function | Reads |
|----------|-------|
| `read_int` 0x701c60 | sets the destination to 0; skip; optional `-`; decimal digits up to the next blank. A non-digit stops the number (the rest is left in the stream). Fails if no digit was read (then one character has been consumed and the destination stays 0). Value is built in 32-bit signed arithmetic (`v = v*10 + d`, wraps). After the number, blanks (not comments) are skipped. |
| `read_string` 0x701b70 | skip; then all characters up to TAB, CR or LF (**spaces are part of the string**), no length limit (the destination buffers are fixed-size, see tables.md). Fails if empty. Blanks after the string are skipped. |
| `skip_line` 0x701a40 | everything up to and including the line end |
| `read_short` 0x701da0, `read_byte` 0x701e00 / 0x701e20 | `read_int`, then store the low 16 / 8 bits |

Typical table line: `2000\t# number of civilians in city` — `read_int` gives 2000, the `#` comment is skipped by
the next read.
