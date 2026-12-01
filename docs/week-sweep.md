# Whole-week sweep: every copied save, both kinds

Counts, ids, addresses and field paths only. I01-I13 label the copied install saves; P1-P3 label copied port-made saves. The mapping stays private.

## Definition and current measurement

Differences are unequal flattened save leaves; fields are paths with list keys removed. Field-equal means 0 differing leaves. End runs 0x65FA00 and saves; proc also runs processing and all four gang turns before saving. Both sides start from the same copied input and the original loader's seed.

The initial remeasurement used the frozen port built at `bea2505`, including fixes `5684430`, `bf7fee2` and `e6c94e9`: install end 11/13 and proc 8/13 were equal. N1, N3, N4 and N5 each repeated the 22 previously differing rows against immutable original outputs, carrying forward 10 prior zero rows. The current table includes PM2, V2 and PM1 corrections: the six port-made end/proc rows were remeasured with the port built after `4a50809` (install rows carried forward from the last full pass), and the three re-saved port-made inputs were compared against freshly made original outputs (load, end and proc each). See `docs/week-diff-triage.md` for the fixes and bounded original probes.

The private comparison harness now honors an explicit `WF_SEED` even for filenames matching an old built-in entry. The old P3 measurement used that stale built-in seed: its PM2 classification is withdrawn. With the correct loader seed, P3 has the same PM1-only signature as P1.

| Save | End: differences / fields | Proc: differences / fields | Remaining class |
|---|---:|---:|---|
| I01 | 0 / 0 | 0 / 0 | - |
| I02 | 0 / 0 | 0 / 0 | - |
| I03 | 0 / 0 | 0 / 0 | - |
| I04 | 0 / 0 | 0 / 0 | - |
| I05 | 0 / 0 | 0 / 0 | - |
| I06 | 0 / 0 | 0 / 0 | - |
| I07 | 0 / 0 | 0 / 0 | - |
| I08 | 0 / 0 | 0 / 0 | - |
| I09 | 0 / 0 | 0 / 0 | - |
| I10 | 0 / 0 | 0 / 0 | - |
| I11 | 4 / 1 | 0 / 0 | N2 (end) |
| I12 | 0 / 0 | 0 / 0 | - |
| I13 | 0 / 0 | 0 / 0 | - |
| P1 | 148 / 2 | 148 / 2 | PM1 residual (address; the re-saved input is 0/0) |
| P2 | 148 / 2 | 148 / 2 | PM1 residual (address) |
| P3 | 148 / 2 | 148 / 2 | PM1 residual (address) |

install: field-equal at end 12/13, proc 13/13.

port-made, stale inputs: field-equal at end 0/3, proc 0/3; 148 leaves in 2 fields each (one `+0x6C` word per affected tile). 25 of the 32 rows are field-equal: the 7 are I11 end (N2, 4 leaves) and these 6.

port-made, re-saved by the fixed writer: field-equal at end 3/3 and proc 3/3 (and load 3/3).

## Week-boundary chain and the full player loop

Separate measurements, same comparison harness: four and eight consecutive weekly turns in one session per save (a
save after every week, both sides continuing live) and, on the city save, one week of the full player loop (24,000 ticks to the
end-of-week flag, then the weekly turn). After the CH1 fix (the week's tile changes onto the live tiles) the chain is
0/0 on the city save for all four *and* eight weeks (the tenth save's eight weeks are 6/8 field-equal, the third
save's 3/8 -- its week 1 holds one open F.B.I.-agent field, its weeks 4-8 follow from its week-3 state), 2 leaves in 1 field on the tenth save's weeks 2-3 (an officer's packed
`+0x90` byte) and 1 leaf on the third save's week 3 (a crime event's investigator reference), and the ticked week is
0/0; the third save's week 4 follows from that state. Counts, fields and the open
residuals: `docs/week-diff-triage.md` "Week-boundary chain"; the scoreboard 2j. The single-week rows above are
unchanged by the fix.

## Classes

| Id | Field path | Rows | Evidence / next probe |
|---|---|---|---|
| N1, fixed | `objects.chunk5.t24[].f_90` | I06 end/proc, 0 each (previously 3 each) | Six fabricated 0x630D80 -> 0x630E50 round trips confirm normalization. The saved-game builder now keeps the normalized representation; the scenario path is unchanged. |
| N3, fixed | `objects.chunk6/9.gang*.t1f_a[].plans_b[].head.grid_38.{w,h,data}` and `.head.f_08` | I08 and I11 proc, 0 each (previously 4,004 each) | At 0x4912EB the original passes the real weekly head to 0x4C8BB0; at 0x496A49 it passes a temporary copy. The port now retains source mutations only for the direct path. |
| N4, fixed | `objects.chunk7.gang.t1f_a[].base.base.base.routes[].head.{f_48,f_49,pos_4a}` and corresponding `plans_b[].head` | I05 and I13 proc, 0 each (previously 8 each) | At 0x6D4C88 the original passes the planning head's business metadata to 0x48F860. The port retained it in the handler output but dropped it during card construction. |
| N2, address-only | `objects.chunk7.gang.tree.root...children[].head.f_08[]` | I11 end, 4 | Node #120 has type 40. Loader 0x674C80 resolves its court-case pointer; writer 0x674BA0 serializes that address while 0x675040 writes the stable case reference. Two fabricated reference round trips and a changed-allocation original run establish address dependence. Raw counts remain unmodified. |
| N5, fixed | `objects.chunk5.actors[].f_4c` | I13 proc, 0 (previously 1) | Sale routine 0x626FA0 constructs a fresh owner through 0x5A1580. The port cloned an actor and retained its pending-message byte. |
| PM2, fixed | People, order-serial and plan fields after the first unlinked pool hood | P2 end/proc | At 0x4603A9 the original takes the civilian weekly for a hood with null `+0x74`. The port returned without updating the hood or consuming its draws. |
| PM1, fixed | `game.city.blocks[].tiles[].{a,b,kind}`, `body.v_6c`, `body.k2.w_62[]`, hood `flags` | P1-P3 end/proc: 30,872/26, 30,893/27, 30,934/28 -> 148/2 each (plus the re-saved inputs, 0/0) | `Block_write` 0x54F460 writes `-1 / -1` for every tile that is not a linked kind-3/9 part and the anchor's kind/column/row for the parts (`7e20748`, 30,679 load leaves), and `HoodBase_save` 0x460d00 masks the runtime-only flag bits 12-17 (`4a50809`, 45 leaves). The last 148 leaves are one word, `+0x6C`: `Block_read` 0x54EE90 calls `TileLinked_set_anchor` 0x6B7A30 (which stores its argument at `this + 0x6C`) for every tile whose stored `a` is not `-1`, so the loader replaces that word with the anchor tile's heap address on kinds 2 and 6 too. The stale files carry `a = b = 0` on those parts from the old writer; an address cannot match by construction. Re-saved with the fixed writer, load/end/proc are 0/0. | None; the writer fixes are committed. |
| V2, fixed | `objects.chunk7.gang.vehicles[].base{,.base}.pos.x` and `game.city.blocks[].tiles[].body.bits_2c[]` | P2 proc, 0 (previously 3) | At 0x4B79B0 -> 0x614E10 -> 0x6161E0 the purchase must see an earlier stop reservation. The port now uses the pending map. |

PM1's writer/loader representation is fixed in the two commits above. What is left in the three stale port-made inputs is 148 leaves of one word (`+0x6C`) on 148 tiles that the old writer marked as linked parts of kind-2 and kind-6 buildings; the original's loader replaces that word with the anchor tile's heap address, which no port value can reproduce. The same three worlds re-saved with the fixed writer are field-equal at load, end and proc (7 comparisons, 0/0 each), so no new port save carries the class. See `docs/week-diff-triage.md` ("Sweep continuation: PM1").

PM2's large people/order-serial remainder in P2 is fixed: 0x460300 runs the civilian weekly for an unlinked hood in a gang's pool, whereas the port returned immediately. Raw end changed from 48,476/291 to 30,893/27 and proc from 50,152/421 to 30,937/31. V2 then removed 3 proc leaves in 3 fields: one car's current and stop x coordinates, and one street reservation bit, leaving 30,934/28. The other 31 raw rows retained their counts. The previous P3 PM2 figures are withdrawn.

A separate P2 diagnostic substitutes only independently measured native load-normalization fields and reports 0/0 at both end and proc after V2. These substituted results are excluded from the table. PM1's remaining 148 leaves per input are the anchor-address word described above; no behaviour beyond the current evidence is claimed, and the loader's pointer write is `TODO(verify)` for any input that still carries `a != -1` on a kind-2, kind-4 or kind-6 tile.

## Commands and provenance

The original sweep used `tools/run_week_sweep.ps1` on 16 copied inputs with two emulator lanes; all 32 original runs completed. Its original elapsed times were 62-97 seconds at end and 93-265 seconds at proc. The driver accepts private save folders, a frozen compare executable, a copied analyzed project, install/tool paths and `-Lanes 2`; see its header.

For the current port remeasurement, build and freeze the private harness, set `WF_SAVEDIR`, `WF_SAVE`, `WF_SEED`, `WF_KIND`, and `WF_FILE` from the private mapping/reference records, clear filters, then run each selected pair:

```powershell
cargo test --release -q -p sim --test wf_install --no-run
COMPARE_EXE --ignored show --nocapture
```

The final 32 selected comparisons completed with 0 crashes and 0 skips; the executable and raw logs remain private. Original outputs, copied saves and field values are never committed. These rows each cover one week from one input; several inputs are related weeks, not independent games.
