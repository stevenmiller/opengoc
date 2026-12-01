# Weekly / AI goldens on `save A` (a working session, 2026-10-28)

Oracle: `an analysis script` (loads the save in the p-code emulator, loader seed -1506190143);
Rust side: `crates/sim/tests/goldens_aiweek.rs`. Each emulator run takes ~33 min (mostly the loader); run
`the analysis runner` from PowerShell.

New EmuWeek options: `Ng<slot>` (this = a new zeroed goal-tree node whose `+0x10` = the gang in game+slot),
`An` (stack argument = a new empty list), `Dn` (print that list's orders and the cells of their area grid),
`F<func>:g<off>+<add>` (a further function with this = object + add), `BL…` (an `L` list dump before the calls).

| Check | Original | Rust | Test |
|---|---|---|---|
| Recruit node 0x6760B0, gang 1 (whole handler) | result 2, 25 draws, seed 246573016, 5 orders | same, same cells | `recruit_node_golden` |
| `Fbi_week` 0x4F4340 (this = FBI `+0x48`): leaders' and pool weeklies | first 101 draws (0x609CF0 via 0x5D1EC0) | 101 draws, same seed | `fbi_leaders_week_golden` |
| `Fbi_week` rest: `Fbi_investigations` 0x4F5AE0 | 424 draws | not compared | — |
| Succession 0x6D1410, gang 1 out of the game | not qualified, 0 draws | same | `succession_golden` |
| Succession 0x6D1410, gang 2 (qualified, too small) | 551 draws (+0x1DC 2, +0x1FC 2, +0x21C 547), seed after -1331250619 (emulator with `__ftol` truncating; 547 before) | same | `succession_golden` |

Notes:
- The Recruit node needs the look records (`C727660:7b8` with the stubs `727db0:0:1 72e160:0:1 5ce720:16:0
  5cee30:8:0`) and the static grid guard of `BitGrid_not` 0x412380 preset (`X7c4708:1:4`): otherwise its
  `atexit` call stops the emulator (`HeapSize` import) and the node returns at once. (Run 26: an analysis script now stubs
  `HeapSize` with the size of its own blocks, 0 for others, so such `atexit` calls run on.)
- `Fbi_week` must be called with this = the FBI's civilian part (`+0x48`); with the FBI object itself it jumps
  to address 2.
- Succession gang 2, +0x21C sort 543 vs 547 draws (2026-10-28): **emulator artifact, the port is right** — fixed: an analysis script
  now truncates in `__ftol` (emu_ftol.md) and the rerun gives 551 draws and the port's seed. History: The emulated
  list (`BLg204:21c`, new EmuWeek option) equals `tiles_21c` (822 tiles, same order). `Pos_distance` 0x60ACF0 ends
  in `__ftol` 0x76B32C (FSTCW, `OR AH,0xC` = round toward zero, FLDCW, FISTP); Ghidra's p-code FISTP ignores the
  rounding control and rounds to nearest. With `round()` instead of truncation the port's `list_sort` gives exactly 543
  draws with the same draw values and the same recursion call sites (0x4BA2C1 / 0x4BA2E7 / 0x4FA7B1 / 0x4FA7D7 /
  0x4FA855) for every draw; with truncation the first difference is draw 204.
  Comparator 0x6D3860, 0x4BA140 and 0x4FA550 disassembly match the port. **Every emulator golden whose code reaches
  `__ftol` can be off the same way**: compare with the port on round-to-nearest before suspecting the port.
  Command: `EmuWeek <install> <save> 6d1410 Tg200 S63a0f48c C5c1d80 C727660:7b8 727db0:0:1 72e160:0:1 5ce720:16:0
  5cee30:8:0 X7c4708:1:4 Xg200+4cd:1:1 Xg204+4cd:1:1 F6d1410:g204 q O<log> BLg204:21c`.
- Not done: Population_week rerun (command in population.md, ~1 h), custody (police `+0xB8` / FBI `+0xF8`,
  not modelled).
