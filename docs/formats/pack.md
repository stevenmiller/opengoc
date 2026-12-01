# Huffman + RLE packed files ("pack")

Status: **verified** — decoders read in the exe (Huffman `0x42CBD0`, RLE `0x42D2C0`, driver `0x42C8F0`); all 28
save/scenario/tutorial files and Names.dat decode, and the result splits exactly into chunks (save.md).
Encoder: `TODO(verify)` (not needed for loading).

Used by: `Saved Games/*` (any extension `.01`, `.011` …), `Scenarios/Scene*.dat`, `Multiplayer Scenarios/Scene*.dat`,
`Tutorials/Tutorial*.dat`, `Data/Names/Names.dat`.

Two stages; the file holds stage 1, decoding it gives stage 2, decoding that gives the real data.

## Stage 1: Huffman

The file starts with the code tree, written depth-first:

```
node := 0x00 <byte>                      leaf: decodes to <byte>
      | 0x02 'L'(0x4C) node 'R'(0x52) node 0x00     internal node: left child, right child
```

The rest of the file (straight after the tree, no length field) is the bit stream: bytes read in order, bits
**most-significant first**, bit 0 = left, 1 = right. Every leaf reached emits its byte and restarts at the root.
Trees seen so far are complete (Kraft sum exactly 1), with 102 leaves (Names.dat) or all 256 (saves).

There is no length field and no end symbol: the game decodes **every** bit of the file, so the unused low bits of
the last byte decode to a few junk symbols. They end up after the real data and are ignored by the chunk reader.

## Stage 2: signed run-length

Read a signed byte `n`:

| n | meaning |
|---|---------|
| 1…127 | copy the next `n` bytes literally |
| −1…−128 | repeat the next byte `−n` times |
| 0 | nothing (only seen at the very end = Huffman padding) |

At the end of the input the game ignores failed reads: a code whose bytes are missing still writes its full count,
reusing the last byte value read. Only the padding junk is affected (e.g. Scenarios/Scene2.dat).

Example from Names.dat: `02 'I' 's'  FE 'a'  01 'c'  E5 00` → `"Isaac"` followed by 27 zero bytes (a 32-byte name field).

## Sizes seen

| File | packed | after stage 1 | after stage 2 |
|------|-------:|--------------:|--------------:|
| Data/Names/Names.dat | 32 845 | 47 942 | 163 196 |
| Saved Games/save A | 1 383 818 | 2 025 016 | 3 253 273 |
| Saved Games/save B | 1 384 157 | 2 024 443 | 3 245 824 |
| Scenarios/Scene1.dat | 1 675 179 | 2 327 976 | 3 054 521 |
| Tutorials/Tutorial1.dat | 1 351 916 | 1 961 940 | 2 665 300 |

The unpacked state sizes differ between saves, so a save is not a fixed-size dump; the layout is the subject of
`docs/formats/save.md` (TODO).
