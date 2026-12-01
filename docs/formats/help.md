# Help and tooltip texts (`Help/Help.idx/.dat`, `Help/Tooltips.idx/.dat`)

Status: **verified** — loader `0x589EA0` (index) and text fetch `0x589F90` read; `formats::help` tests.

`.idx`: `u16 count`, then `count + 1` entries `{u16 offset; u16 length}` for ids `0..=count` (547 in both files).
Entry 0 is never used and holds uninitialised memory (`CD CD 00 00`, i.e. offset 0xCDCD, length 0 — a debug-heap
fill pattern from the tool that wrote it).

`.dat`: the texts back to back, no terminators. The game copies `length` bytes from `offset`, adds a NUL and
replaces every `~` with a line feed. Help texts look like `TITLE.~Body …`; tooltips are short labels.
Help and tooltip ids are the same numbering (id 1 = Pause, 2 = Help, 3 = City Plan, 4 = Rooftop View …).
An id with length 0 (or out of range) shows "Sorry, No help available on this …" (string at `0x79D738`).
