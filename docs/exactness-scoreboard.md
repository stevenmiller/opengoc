# Exactness scoreboard

One dated table per measurement, with the definition and the command behind every figure. Counts, ids and addresses
only (no game names, values or save contents). **Measured** = run in this checkout by an OpenGOC maintainer, on the
machine and tree named below. **Claimed** = a statement in `docs/parity.md`, `docs/CONTINUE.md` or `docs/PROGRESS.md`
that has not been reproduced: a lead, not a figure. A status word has no meaning until a row below defines it.

## Current summary (lane measurements through 2026-11-28)

Exactness is limited to the named inputs and checkpoints; none of these measurements establishes full parity.

| Area | Measured exact | Open / not established | Evidence |
|---|---|---|---|
| Start saves | All 20 scenario/multiplayer starts and all 4 tutorial starts are field-equal. Five generated-city seeds each retain 5 differences in 5 fields (2 clock artefacts, 3 unresolved). | Those five city-start fields remain; the three non-clock fields are code-trace-bound. | [new-game comparison](newgame-compare.md), [AI lane](status/ai.md) |
| Week end | **100/100** reload checkpoints are 0/0: weeks 1–4 for 20 scenario/multiplayer starts and 5 generated cities. | Applies to saved-state `Week_end` checkpoints, not a complete played-week loop. | [sim-week lane](status/sim-week.md) |
| Proc weeks | **99/99** measured proc rows are 0/0: all 20 starts at week 1, five cities at weeks 1–3 and 4–6, all 40 scenario/multiplayer chained weeks 2–3, and Scenes 1/6/10 weeks 4–6. No masks. | Coverage beyond week 6 and for other selected starts remains open. | [sim-week lane](status/sim-week.md) |
| Tick chains | City-save live loop weeks 1–3 are 0/0; four scenario/multiplayer ticked week-1 checkpoints are also 0/0. | Tenth-save live-loop week 2 retains 13 differences in 8 fields; broader tick coverage is partial. | [sim-tick lane](status/sim-tick.md), [sim-week lane](status/sim-week.md) |
| Rendering | Street: 4,320,000 pixels, 0 differing; City Plan: 3,833,928 pixels, 0 differing. UI measured areas: 6,325,232 pixels, 0 differing. | Partial frame/area coverage; moving-person, organiser-content, other resolutions and unmeasured UI states remain open. | [render oracle](status/render-oracle.md), [UI lane](status/ui.md) |
| Weekly regression | The expanded 246-row private manifest passed: all rows are within baseline, 245/246 are 0/0. The tracked baseline has 270 rows, 269 at 0/0. No row increased. | `I11-end` retains 4/1 address-only difference; 24 baseline rows are outside the current manifest. | [sim-week lane](status/sim-week.md), [AI lane](status/ai.md) |

Historical measurements below retain their original tree/date context and may be superseded by this summary.

Historical base for rows through 2026-11-24: `0e7a2db` plus the uncommitted import (OpenGOC source import, 2026-11-24).
Machine: Windows 11, Rust 1.99.1. Date: 2026-11-24.

## 0. The words the previous author's `docs/parity.md` uses

| Word | What the document says | What it means in code and tests |
|---|---|---|
| matches original | "code read, Rust reproduces it" | A person read the original and wrote the Rust. No run against the original is implied. |
| verified | "compared against the running original or its saves" | A test compares against a golden (output recorded from the original in the author's emulator, or a save field). The golden, the emulator and the author's saves are not all present here (section 2). |
| partial / not started | not defined | Not defined beyond the word. |
| draw-exact (CONTINUE, PROGRESS) | whole weeks "draw-exact" | Per the review: random seed and serial match at probe sites; not a pooled field-by-field diff. TODO(verify) in the probe scripts under `tools/`. |
| "99.99 %" (parity.md, CONTINUE) | per-phase percentages | No formula found. Not a measurement; not used here. |

## 1. Build and test suite (the author's claim: 1,871 passed, 0 failed, 353 ignored, at `af278eb3`)

| Date | Scope | Command | Result |
|---|---|---|---|
| 2026-11-24 | build | `cargo build --release -p game` | **ok**: 2 m 31 s, 61 warnings, no external crates (Cargo.lock: 8 workspace packages, no registry entries), nothing downloaded |
| 2026-11-24 | crates formats, platform, realmap, editor_core | `cargo test --release -p formats -p platform -p realmap -p editor_core` | **all passed** (largest binaries: 61, 44 and 10 tests; 8 ignored). The formats unit tests do not need the game. |
| 2026-11-24 | sim, 6 named golden tests | see section 2 | see section 2 |
| not run | whole workspace | `cargo test --release` | **not run** (the author says it takes hours). The 1,871 figure is unreproduced. |

**Finding: a green test can be a skip.** 75 of the 359 `crates/sim/tests/*.rs` files print "skipped" and return when
their input is missing, and 244 look for a game folder. Without `OPENGOC_GAME_DIR`, or when the author's emulator output
or saves are absent, those tests pass without comparing anything. "1,871 passed" therefore cannot be read as 1,871
comparisons. Counting real comparisons needs one run with `-- --nocapture` and the "skipped" lines counted.
TODO: that run (hours; one row of its own).

## 2. Sample of golden tests, install present (`OPENGOC_GAME_DIR` set to the owner's install)

Command: `cargo test --release -p sim --no-fail-fast --test <name> -- --nocapture`, one `--test` per row.

| Parity claim | Test | What is compared | Result |
|---|---|---|---|
| Lieutenant orders: plan check, "all 30 emulator golden cases match" | `plans_golden` | `sim::plans::check` on the cases in `plan_cases/` against the recorded golden file (recorded by the author from the original in his emulator); needs a rules table from the install | **passed, not skipped** (without the install it skips). Case count not printed: TODO read it from the golden. We did not re-record the golden. |
| Elections: "vote shares verified" | `election_golden` | vote shares on recorded cases against a golden | **passed** (needs no install; the golden is the author's recording) |
| Police and courts: "verified against the emulator" | `run20_courts` (2 tests), `run20_courts_convict` (2) | court-case code on a named save against a golden | **not reproduced, 4 of 4 fail at the load step**: the save they load is not in the owner's install |
| FBI leader weekly: "verified" | `run35_fbi_leader` (3) | FBI leader weekly against a golden | **not reproduced, 3 of 3 fail at the load step**, same cause |
| "whole week end and processing field-equal on three saves" | `run35_week_fields` | field-by-field week result against the emulator's output | **not reproduced, 6 of 6 compare tests skipped** ("the emulator's save is not made") yet report ok. The 3 saves are the author's. |

To reproduce the "not reproduced" rows we need the author's saves (named in the tests) and his emulator outputs, or we
re-record goldens from the original exe with OpenGOC's `tools/pe_emu.py` (section 2b). Owner decision.

## 2b. Goldens re-recorded by us (2026-11-24)

**Method.** `tools/pe_emu.py` (new, written here) runs routines of the original exe in Unicorn straight from the owner's
install: the exe's sections are mapped, the import table is pointed at stand-in stubs, the allocator is a bump allocator,
a case's inputs are written into fabricated memory, the routine is called, and the result bytes are printed. No Ghidra
and no snapshot of a running game are used. It reads the same case files as the author's Java emulator
(`EmuCases.java`), so the author's generator scripts (`tools/electioncases.py`,
`tools/plancases.py`) feed it unchanged (`plancases.py` got three switches: `GOC_EMU=pe`, `OPENGOC_GAME_DIR`, and
`GOC_GOLDEN_OUT` so the committed golden is never overwritten). The recorded files stay in a private scratch folder, not
in the repo; this page carries counts only. A run that stops early (instruction limit, unmapped access, unstubbed import)
is reported as an error, never as a result.

| Golden | Input (cases) | Our emulator vs the author's committed golden | Command |
|---|---|---|---|
| Election enter / candidate check (routines 0x4BC040, 0x4BCCC0) | 440 cases | **440 of 440 identical** (byte for byte after line-end normalisation); 1.4 s | `python -I tools/electioncases.py spec D; python tools/pe_emu.py GAME D/spec.txt > D/out.txt; python -I tools/electioncases.py golden D` |
| Lieutenant plan check and area shrink (0x4917D0, 0x492E80) | 30 cases | **30 of 30 identical**; 2.8 s | `GOC_EMU=pe OPENGOC_GAME_DIR=GAME GOC_GOLDEN_OUT=OUT python tools/plancases.py` |

**Cross-check with the author's own emulator.** The Ghidra 12.1.4 Java emulator (JDK 21, on a copy of an analysed project
of the same exe) was run on 3 of the plan cases and gave the same results as his golden, so the golden is a faithful
record of his emulator and our independent emulator agrees with both.

**What it took (lessons for the next goldens).** The first run matched 25 of 30. Three causes, all in our runner, none in
the author's cases: (1) the exe's imports were not stubbed, so a call through the import table ran garbage (2 cases:
endless recursion); (2) a silent 5-million-instruction cap cut large-grid cases short (3 cases); (3) no allocator. Setting
the x87 precision mode to 53 bits (the Java oracle does this) did not change any result here. The three failure modes now
report errors instead of results.

**What this does not show.** It shows these two goldens are exactly what the original's code produces for these inputs. It
does not show the Rust port is right for inputs outside the cases, and it does not touch the court, FBI and week-field
goldens (they need saves we do not have, section 2).

## 2c. Whole week against the original, on shipped saves (2026-11-24, re-measured)

**Definition.** For one saved game and one kind, the original's code (`Week_end`, and for "proc" also the week
processing, the human gang's turn and the AI turn of every other gang) is run in the Ghidra p-code emulator on the loaded
save, and the original's own save routine writes the result. The port loads the same save, starts from the same random
seed the original's loader ended with, runs the same steps and writes its save. Both files are parsed and flattened to
`path = value` leaves; a **difference** is a leaf whose value differs (byte-level for arrays, so one wrong plan or route
can count thousands). **Fields** are the distinct leaf paths with at least one difference. "0 / 0" means the two saves
are equal. Kinds: **end** = `Week_end` alone; **proc** = `Week_end` + processing + gang turns. This is the author's own
test (`run35_week_fields`) in a private copy with the save table edited; the original side is our run, not his files.

| Date | Tree | Save | Kind | Differences | Fields |
|---|---|---|---|---|---|
| 2026-11-24 | `adb2a6a` + working tree (week-end fixes in progress) | city save A (shipped, 4 gangs) | end | **0** | **0** |
| 2026-11-24 | same | city save A | proc | **0** | **0** |
| 2026-11-24 | same | the tenth week-save (4 gangs) | end | **3** | **3** |
| 2026-11-24 | same | the tenth week-save | proc | **35** | **6** |

So on a clean city save the whole week, with the processing and every gang's turn, is **field-equal**; on the tenth
week-save 3 and 35 bytes differ. (The 3 and 35 include the effect of two port fixes that were in the working tree and
not yet committed when this was measured: vehicle stop rows, lawyer-list bribe pairs; the figures before them were 117
and 149.)

**Corrections to earlier versions of this table (kept for the record).** (1) The tenth-save figures first given
(52,814 / 999,079) came from a port test build with the wrong starting seed. (2) The "proc" runs used the oracle's
default of 2 AI turns (gangs 1 and 2) while these saves have 4 gangs, so the port ran 2 AI turns the original did not: that
inflated every earlier "proc" figure (49,099 and 319,404). `tools/run_week_oracle.ps1 -Gangs <n>` now takes the number of
gangs. (3) The first week-save used in earlier rows no longer exists: the install's save folder changes while the owner
plays (the game's autosave slot is replaced), so the saves are now **copied** to a private folder first and every
measurement reads the copies (`-SaveDir`, `WF_SAVEDIR`). Those earlier rows can not be repeated and are withdrawn.

**Commands.** `tools/run_week_oracle.ps1 -Save <name> -Kind end|proc -Gangs <n> -SaveDir <folder of copies>` (prints the
loader seed: the port's start seed) and, in a private copy of `crates/sim/tests/run35_week_fields.rs` with the save table
edited and a `WF_SAVEDIR` override: `WF_SAVE=<save> WF_KIND=<end|proc> WF_FILE=<original's save> WF_GOLDEN=<out> cargo
test --release -p sim --test <copy> -- --ignored show --nocapture`. The original's saves and the copy stay out of the repo.
Emulator run: about 1 minute for end, about 5 for proc. The emulator is deterministic (a second run gave a byte-identical
file).

## 2d. Courts and FBI leader re-recorded on a shipped save (2026-11-24)

Same method as 2b but with the original's loaded save in the Ghidra emulator (`EmuSteps.java`) and the generators
`tools/run20_courts.py`, `tools/run35_fbi_leader_cases.py`, `tools/run53b_cases.py` (ids now parameters, defaults unchanged).
Result: courts staff top-up 2 of 2, case removal 1 of 1, conviction 1 of 1, FBI leader weekly 21 of 21, dead leader 4 of 4,
hand-over report 5 of 5: **34 of 34 identical**, with a negative control (a shifted seed) that makes the harness fail, so it
can fail. Limits: the three-perpetrator event and the racket event kind are fabricated (no shipped save has them); the pool
hood stays unconvicted in both programs. Details and commands: `docs/court-fbi-goldens.md`.

## 2e. Routine coverage of one week (2026-11-24)

**Definition.** Every function of the original that runs is counted over 4 week-boundary runs (end and proc, two saves) and
2 runs of 24,000 game ticks (`docs/routine-manifest.md`). A routine is **named** when the port's source or tests cite its
address; that says someone wrote something for it, not that it was compared. Library code (entry >= 0x769000) is excluded.

| Measure | Value |
|---|---|
| distinct routines run (all) / non-library | 1,245 / 1,228 |
| named in the port | **893 of 1,228 (72.7 %)**, 78.0 % of calls |
| week boundary only / ticks only | 68.3 % of routines (99.0 % of calls) / 86.7 % (76.4 %) |
| not named (unknown, not "missing": may be inlined) | 330 routines; a few tiny hot ones are 20.3 % of calls |
| entries of goldens re-run here | 5 routines (461 more merely have a mention in a test or generator) |

What it means: coverage by name, in one week and 24,000 ticks on two saves. It is not a correctness figure; correctness is
sections 2b-2d (goldens) and 2c (whole week).

## 2f. Whole-week sweep over every available save (2026-11-24, re-measured after fixes)

Original's end and proc on 13 install saves and 3 port-made saves (`docs/week-sweep.md`, `tools/run_week_sweep.ps1`; 32
pairs, no timeouts, no failed loads, no port crash or hang). Definitions as in 2c.

| Input class | Kind | Before the fixes | After the measured fixes (`docs/week-diff-triage.md`) |
|---|---|---|---|
| install saves (13) | end | 6 field-equal | **12 of 13 field-equal** (the 4 remaining leaves are allocation-dependent pointer bytes, noise class) |
| install saves (13) | proc | 4 field-equal | **13 of 13 field-equal** |
| port-made saves (3), stale inputs | end / proc | week-0 save equal; later weeks 17k-29k bytes | 148 leaves in 2 fields each (one `+0x6C` word on 148 tiles the old save writer marked as linked parts; the original's loader replaces it with an anchor address, noise class): PM1, PM2 and V2 resolved |
| the same 3 worlds, re-saved by the port's fixed writer | load / end / proc | - | **7 of 7 field-equal** (P1 load, end, proc; P2 end, proc; P3 end, proc) |

All 32 rows were repeated with the port built after `4a50809`: 25 of 32 field-equal, the 7 remaining being I11 end (4
address leaves) and the 6 stale port-made rows (148 address leaves each); no other row changed. The tick comparison of
the tenth save at ticks 6,000 and 24,000 is **0 differences in 0 fields** after the chunk-20 marker-people writer fix
(`docs/tick-compare.md`, `docs/BUGS.md` GZ3).

Each fix names the original's routine address, has a hand-made unit test, and was proved by the comparison counts. "Field-
equal" means the two saves, parsed and flattened, have no differing leaf; allocation-dependent pointer bytes are the one
class that cannot be matched by construction and are listed, not hidden.

## 2g. Street phase (per-tick simulation) against the original (2026-11-24, fixes measured 2026-11-25)

**Definition.** The original's per-tick routine `Game_tick` (0x663EF0) is called N times in the Ghidra emulator on a loaded
save, then its own `Game_save` writes the state; the port runs N `run_tick` calls from the same seed and saves the same way;
both saves are flattened and compared leaf by leaf (as 2c). The game seed is also compared after every tick
(`docs/tick-compare.md`, `tools/run_tick_oracle.ps1`). Two saves, up to 24,000 ticks (one game week).

| Measure | Before the fixes (2026-11-24) | After the fixes (2026-11-25) |
|---|---|---|
| game seed equal after every tick | 24,000 of 24,000 on both saves | 24,000 of 24,000 on both saves |
| city save A, N = 1 .. 24,000 | 4,020 .. 4,084 differences (classes A, B) | **0 differences at every checkpoint** |
| tenth save, N = 1 .. 5,825 | 6 .. 4,208 (A, B, C, D) | **0 at every checkpoint** |
| tenth save, N = 5,850 .. 24,000 | not comparable (E stopped the parser) | **3 differences in 2 fields**: the chunk-20 markers' people, which the port's save writer does not write yet (one line in another lane's file, `docs/tick-compare.md`) |

Fixes (each with the original's routine read, a hand-made unit test and these counts): A `Civilian_new_walk` 0x5D25A0 order
ids, B `Vehicle_set_pos` 0x615E80 trams, C `Hood_start_goal` 0x6F65C0 without an order, D `HoodBase_tick` 0x460AE0 without an
order, E the uncounted marker people of `Save_write_refs` 0x65F460 (0x5215D0; parser) and the plan-id global in a lieutenant
promoted on arrest. Re-measured after them: whole week end / proc on both saves 0 differences; sweep rows (2f) unchanged.

## 3. Every claim in `docs/parity.md`, the systems table (23 rows)

"Reproduced here": **yes** = section 2; **blocked** = tried, needs something we lack; **not tried** = nothing run.
The roughly 80 "Session N" rows after it are a change log, not claims about one system: **not audited**.

| # | System | Their status | What would be measured | Reproduced here |
|---|---|---|---|---|
| 1 | File formats: graphics | matches original | all shipped files parse; images "checked by eye" | not tried (an eye check is not a measurement) |
| 2 | File formats: rules tables | verified | every table value against the original's loaders in the emulator | not tried; needs a golden dump per table |
| 3 | File formats: saves | matches original | 25 chunks round-trip on 28 files | not tried; the install has 13 saves, 28 are the author's |
| 4 | Sounds | matches original | PCM format from code | not tried (no comparison exists) |
| 5 | RNG (game) | matches original | `sim::rng::GameRng` vs original | not tried |
| 6 | RNG (C runtime) | matches original | generator and 144 call sites, read | not tried (code-read claim) |
| 7 | Trig tables | matches original | f64 against x87; their own note says "verify with a memory dump" | open by their own note |
| 8 | Main loop / tick timing | partial | clock and half ticks; `run_tick` deterministic on all saves | not tried |
| 9 | Economy | partial | weekly drift, profit, goods, gang money vs emulator | not tried |
| 10 | Hoods / orders | partial | generation, wage, loyalty, takings vs emulator | not tried |
| 11 | Police, FBI, courts, elections | verified | section 2 | elections **yes**, re-recorded 440 of 440 (section 2b); courts and FBI leader **yes**, re-recorded on a shipped save: 34 of 34 cases identical (`docs/court-fbi-goldens.md`; 2 case kinds are fabricated, no save has them); whole week: section 2c |
| 12 | Rival gang AI | partial | handlers vs goldens; "weeks 2-208 of three saves draw-exact" | not tried; the weeks claim is **blocked** (author's saves) |
| 13 | Combat and hits | partial | "41 runs" and "590 runs" of goldens | not tried |
| 14 | Net worth / territory | verified | against saved history rows of 4 saves | not tried; needs the author's saves |
| 15 | Vehicles | partial | goldens (29, 180, 40, 60, 80, 39 cases) | not tried |
| 16 | Map and path finding | partial | people path finder 107 runs, router 180 runs | not tried |
| 17 | World model | matches original | `sim::world` loads all saves | not tried (13 saves available) |
| 18 | UI screens | partial | draw order on 3 frames, news text 135 runs | not tried; the owner's play screenshots are the check that matters (goal 1) |
| 19 | Audio / music / video | partial | positional volume, 10 runs | not tried |
| 20 | Per-tick people | partial | die/shoot 104 runs, hood search 192 runs, whole weeks draw-exact | not tried |
| 21 | Police / FBI on the street | partial | 20 runs | not tried |
| 22 | Lieutenant orders | partial | plans, 30 cases | **yes** (section 2); re-recorded by us: 30 of 30 identical (section 2b) |
| 23 | Save writing | verified | 25 chunks byte-identical on 28 files; load, save, load again | not tried |
| end | Phase percentages (99.99 % total) | none | no formula | **not a measurement**; not reproducible |

Next measurements, in order, each a dated row of its own: (1) whole suite with skips counted; (2) load all 13 saves, run
one week of each, record crash or no crash; (3) one real week played by the owner (private screenshots); (4) a
draw-by-draw comparison against the original exe in an emulator we run ourselves.

## 2i. Week-boundary chain, four consecutive weeks (2026-11-25)

**Definition.** One emulator session runs the weekly turn four times in a row (Week_end 0x65FA00, the processing, the
human turn and every AI turn) and saves with the original's own writer after each week; the port does the same in one
session and both continue live from week to week. The four checkpoint pairs are flattened and compared as in 2c. The
24,000-tick play phase between weeks is not part of this measurement; it is 0 differences in 0 fields on two saves
with the seed equal after every tick (2g). Full counts, the field families and the open finding:
`docs/week-diff-triage.md` ("Week-boundary chain").

| Save | Week 1 | Week 2 | Week 3 | Week 4 |
|---|---:|---:|---:|---:|
| city save | **0 / 0** | 170 / 14 | 174 / 14 | 207 / 16 |
| tenth save | **0 / 0** | 266 / 27 | 299 / 28 | 320 / 26 |
| a third install save | **0 / 0** | 222 / 14 | 237 / 15 | 437,836 / 1,123 |

The game seed agrees after every week on all three saves. Week 1 reproduces the recorded single-week proc outputs
exactly (0/0 on all three), so the chain's week 1 is the same measurement as 2f. The first divergence is week 2 and
it is one family in all three saves: the police detectives' / F.B.I. leaders' cars (heading, position, direction and
frame bytes, route field) and the tiles' taken-by-a-vehicle bit; the next probes are named there, `TODO(verify)`.

## 2j. Week-boundary chain and the full player loop, after CH1 (2026-11-25)

**Definition.** As 2i (one emulator session and one port session per save, the weekly turn four times in a row, a
save after every week, both continuing live), now with the week's pending tile changes applied to the live tiles
before each save (CH1's fix, `docs/week-diff-triage.md` "Week-boundary chain"). The full player loop adds 24,000
`Game_tick` calls (to the end-of-week flag) before each week's turn.

| Measurement | Save | Week 1 | Week 2 | Week 3 | Week 4 |
|---|---|---:|---:|---:|---:|
| week-boundary chain | city save | **0 / 0** | **0 / 0** | **0 / 0** | **0 / 0** |
| week-boundary chain | tenth save | **0 / 0** | 2 / 1 | 2 / 1 | **0 / 0** |
| week-boundary chain | a third install save | **0 / 0** | **0 / 0** | 1 / 1 | 437,608 / 1,110 |
| full player loop | city save | **0 / 0** | (from checkpoint) | - | - |

The game seed agrees after every week on all three chain saves and after the ticked week. The two chain residuals
(one officer's packed seen byte on the tenth save, one chunk-12 reference of the police event list on the third) and
the third save's week-4 cascade are open, `docs/week-diff-triage.md`; the single-week sweep (2f) and the tick
comparison (2g) are unchanged by the fix (0/0 rows keep their counts).

## 2k. Week chain after CH1, the ticked loop and the residual classes (2026-11-25)

Definitions as 2i/2j (four weekly turns in one session per save, a save after every week, both sides continuing
live), now with the week's tile changes on the live tiles (CH1's fix, commit `5d1701c`). New in this block: a
fabricated-World-free unit test of the tile-flag writer the fix uses, and a copy of the emulator script whose
`gamesave` lets `Game_save` return (`tools/oracle/EmuWeekSaveLoop.java`), which allows ticks after a checkpoint.

| Measurement | Result |
|---|---|
| week chain, city save, weeks 1-4 | **0/0, 0/0, 0/0, 0/0** |
| week chain, tenth save, weeks 1-4 | **0/0**, 2/1, 2/1, **0/0** |
| week chain, a third install save, weeks 1-4 | **0/0, 0/0**, 1/1, 437,608/1,110 |
| full player loop (24,000 ticks + turn), city save, week 1 | **0/0**, game seed equal |
| ticked loop, week 1 (port vs `EmuWeekSaveLoop`) | **0/0** |
| single-week sweep, all 32 rows | 25/32 field-equal, the same rows as 2f |
| tick comparison, city save, N = 1,000 | **0/0** |

The two residuals are one field each and different causes, both `TODO(verify)` in `docs/week-diff-triage.md`: an
F.B.I. agent's packed `+0x90` byte on the tenth save (`bits_90[1]`/`[2]`, original 33 vs port 1; `Fbi_agent_cool_down`
0x429750 via the F.B.I. weekly 0x4F4C60) and the investigator reference of one police crime event on the third save
(`refs.t21.events[23].f_2c`). The third save's week 4 follows from its week-3 state.

## 2l. Eight-week chain and the ticked loop (2026-11-25, appended to 2k)

Definitions as 2i/2j/2k. Two extensions of this block: eight consecutive weeks on two saves, and the full player loop
(24,000 `Game_tick` calls to the end-of-week flag, then the weekly turn) for three weeks in one emulator session
(`tools/oracle/EmuWeekSaveLoop.java`, whose `gamesave` lets `Game_save` return).

| Measurement | Weeks 1-8 |
|---|---|
| week chain, city save | **0/0, 0/0, 0/0, 0/0, 0/0, 0/0, 0/0, 0/0** |
| week chain, tenth save | **0/0**, 2/1, 2/1, **0/0, 0/0, 0/0**, 1/1, 1/1 |
| ticked loop, city save | **0/0**, 80,212/946, 901,058/3,196 |

The ticked loop's week 1 is 0/0 with the seed equal; week 2 diverges with the game seed already different, so the
port's *live* state after a ticked week differs from the original's in something a save does not show (tick map lane
counters and marks are the candidates; details and the next probe in `docs/week-diff-triage.md`). The week-chain
residuals are one field each (an F.B.I. agent's packed `+0x90` byte on the tenth save's weeks 2-3, a police event's
investigator reference on the third save's week 3, and two new ones on the tenth save's weeks 7-8).

## 2m. Third save, eight weeks (2026-11-25, appended to 2k/2l)

Definitions as 2i-2l (one emulator session per save, a weekly turn and a save per week, both sides continuing live).

| Save | Weeks 1-8 |
|---|---|
| city save (2l) | **0/0** x 8 |
| tenth save (2l) | **0/0**, 2/1, 2/1, **0/0, 0/0, 0/0**, 1/1, 1/1 |
| third install save | 3/1, **0/0**, 1/1, 437,608/1,110, 908,752/2,818, 1,161,427/2,598, 1,257,080/1,961, 1,505,005/1,874 |

The third save's week-1 leaves are one field (`objects.chunk15.objects[#10221].base.bits_90[]`, a T14 whose low
nibble the port rotates and the original does not); they were 0/0 in the earlier four-week run of the same day, and
the intervening commits by other lanes to `crates/sim` are the difference to check. The four one-field residuals of
the week chains are open, with one disproved hypothesis and the next probes recorded in `docs/week-diff-triage.md`.

## 2h. New-game starts against the original (2026-11-25, lane newgame)

**Definition.** The original's own start path runs in the Ghidra p-code emulator (`tools/newgame_emu.ps1`,
`tools/oracle/EmuNewGameSave.java`): start-up, then either a scenario start (the scenario loader 0x450F80 on an unpacked
shipped scenario file, then `Launch_apply_leaders` 0x669190 with the front end's default player record) or a new city
(`Game_new_city` 0x654C50 with the front end's Game Options defaults as the launch block, then `StreetNames_assign`
0x654AD0), and the original's own `Game_save` 0x65D320 writes the state. The port's side is the player-facing start
(`game --new <scenario> --save-out` / `--new-city <seed> --save-out`, which then runs `start_scenario` /
`Session::new_city_gangs`). Both saves are parsed and flattened to `path = value` leaves (as 2c); a **difference** is a
leaf whose value differs or exists on one side only, **fields** are the distinct paths with a difference, the **first
divergence** is the first differing leaf in parse order. Command: `NG_EMU=.. NG_PORT=.. cargo run --release -q -p sim --example
newgame_fields -- show` (or `NG_DIR=..` for a whole folder). Details, classes and the
open items: `docs/newgame-compare.md`.

| Date | Input | Differences | Fields | First divergence | Status |
|---|---|---:|---:|---|---|
| 2026-11-25 | shipped scenario file 1 | 12 660 | 217 | object id counter (original 18965 / port 18938) | open |
| 2026-11-25 | shipped scenario file 2 | 20 867 | 174 | a street tile's stop flag (0 / 128) | open |
| 2026-11-25 | shipped scenario file 3 | 440 | 61 | object id counter (6510 / 6491) | open |
| 2026-11-25 | shipped scenario file 4 | 21 930 | 230 | object id counter (8004 / 7968) | open |
| 2026-11-25 | shipped scenario file 5 | 8 772 | 200 | object id counter (8080 / 8076) | open |
| 2026-11-25 | shipped scenario file 6 | 17 065 | 201 | object id counter (7498 / 7488) | open |
| 2026-11-25 | shipped scenario file 7 | 9 678 | 187 | object id counter (15807 / 15806) | open |
| 2026-11-25 | shipped scenario file 8 | 19 927 | 214 | object id counter (11866 / 11857) | open |
| 2026-11-25 | shipped scenario file 9 | 15 343 | 236 | object id counter (10190 / 10186) | open |
| 2026-11-25 | shipped scenario file 10 | 300 | 53 | object id counter (8696 / 8676) | open |
| 2026-11-25 | generated city, seed 1 | 13 567 | 755 | the name pool's used flags (0 / 1) | open |
| 2026-11-25 | generated city, seed 2 | 13 598 | 760 | the name pool's used flags (0 / 1) | open |
| 2026-11-25 | generated city, seed 3 | 13 652 | 760 | the name pool's used flags (0 / 1) | open |
| 2026-11-25 | generated city, seed 4 | 13 576 | 761 | the name pool's used flags (0 / 1) | open |

So neither half of the claimed new-game exactness holds **as a whole-save comparison**: no scenario start and no
generated city is field-equal after the start. What does hold on the compared seeds, measured leaf by leaf: the
generated map (blocks, tiles, building records and their set-ups), the four gangs, the object id counter, and the seed
the save stores (`game.city.seed` 19516 = 19516 on seed 1); the new city's remaining leaves are the people's initial
route heads / attitudes (~10 000), the CART lists (880) and 8 of 74 street names. On the scenario files the port creates
1-36 fewer objects than the original, which moves every id-keyed leaf after it. Two artefact classes are listed there,
not counted as port differences: the virtual clock (`Game_reset_clock` 0x5C3C50 is not run in the emulator) and, before
`EMU_WSPRINTF=1`, the gang short name.

**The first week after a start** (section 7 of that page; `crates/formats/examples/pack_save.rs` +
`crates/sim/examples/week_from_save.rs`, then the same leaf comparison), both sides starting from the original's own
start state:

| State | Step | Differences | Fields | Status |
|---|---|---:|---:|---|
| 2026-11-25 | generated city, seed 1 | week end | **0** | **0** | equal (2 021 935 leaves) |
| 2026-11-25 | generated city, seed 1 | 1 000 ticks | 2 263 | 1 | open: only the street tiles' `+0x2C` flag byte |
| 2026-11-25 | shipped scenario file 10 | week end | **0** | **0** | equal (2 238 574 leaves) |
| 2026-11-25 | shipped scenario file 10 | 1 000 ticks | 2 610 | 1 | open: only the street tiles' `+0x2C` flag byte |

**Fixed on the way, with evidence.** `StreetNames_assign` 0x654AD0/0x6548A0 draws the game RNG: 78, 78 and 79 draws on
three seeds. The port drew none, so every tick of a new city started from a different seed; `sim::new_city::streets::assign`
is that pick now and the port's stored seed equals the original's. Two unit tests. The Fan large city keeps its old
fill (no game draws), documented in `docs/decisions/newgame.md`.

## Street view and city plan against the original's own rendering (task render-oracle, 2026-11-25)

Definition. **Equal** = for every pixel of the compared rectangle, the original's palette index (the original's own
drawing routine run in Unicorn on the install's art, `tools/oracle/render_oracle.py`) expanded through `Graphics/game.pal`
gives the same RGB as the port's PNG (`game --res 800 --png F --view street`, or the plan frame). Pixels in a rectangle
the port draws other things over (its clock box on the plan frame) are left out and not counted. Tree: HEAD plus the
uncommitted working tree of 2026-11-25; install: the owner's; saves: three shipped saves. Command:
`python tools/render_compare.py --game-dir GAME --manifest CMP.txt [--crop ... --exclude ...]`.

| Date | What | Frames | Pixels compared | Pixels differing | Status |
|---|---|---:|---:|---:|---|
| 2026-11-25 | street view 800 x 600, default cut-away state (3 saves; scrolled; scrolled + flipped) | 5 | 2,400,000 | 0 | equal |
| 2026-11-25 | street view 800 x 600, cut-away variants (Remove Buildings, B off) on 2 views | 4 | 1,920,000 | 0 | equal |
| 2026-11-25 | city plan, client 792 x 551 at (4, 45), 3 saves x 3 scrolls, clock box excluded | 9 | 3,833,928 | 0 | equal |
| 2026-11-25 | street view drawn at the real client size 792 x 551 by the original vs the port's 800 x 600 frame (top-left 792 x 551 compared) | 5 | 2,181,960 | 172,794 (the 2 scrolled frames: 90,715 and 82,079; the other 3: 0) | not a port defect: different view size (the cut rectangle follows the height); see `docs/ui-parity.md` |

Classes of difference: only the last row; equal rows have none. Sprite calls: the original's `Sprite_draw_under` calls
against the port's `GOC_STREET_DRAWS` sprite rectangles, 9 frames: every port sprite rectangle is a call of the original
(0 port-only), the original's remaining calls are wholly off the picture (0 visible original-only). Not covered: other
resolutions, person popups, plan overlays, people / vehicles at other ticks.

## Street view, City Plan and organiser against the original's own rendering, second round (task render-oracle, 2026-11-25)

Definition as in the section above (equal = same RGB per pixel, original's palette indices through `Graphics/game.pal`; the
port's clock box left out on plan frames; counts only). Command: `python tools/render_compare.py --suite SUITE.txt`
(`tools/render_suite.py`); tree: HEAD `963edcf` plus the uncommitted working tree; install and three saves as before.

| Date | What | Frames | Pixels compared | Pixels differing | Status |
|---|---|---:|---:|---:|---|
| 2026-11-25 | street 800 x 600 (5 states) + 640 x 480 + 1024 x 768 | 7 | 3,493,632 | 0 | equal |
| 2026-11-25 | street in the port's window client (792 x 551 at 800; also 640, 1024) | 5 | 2,260,072 | 0 | equal |
| 2026-11-25 | City Plan, 640 / 800 / 1024, 3 saves, ticks 0 / 100 / 1,000 | 7 | 3,112,056 | 0 | equal |
| 2026-11-25 | street at ticks 0 (w11, city1), 100 (w10) | 3 | 1,440,000 | 0 | equal |
| 2026-11-25 | street after N ticks: w10 1,000 / 3,000 / 10,000; w11 100 / 1,000 | 5 | 2,400,000 | 213 / 10,261 / 8,247 / 441 / 755 | open: one or a few moving people with other animation pieces (sim lead) |
| 2026-11-25 | street after N ticks: city1 100 / 1,000 | 2 | 960,000 | 0 | equal |
| 2026-11-25 | City Plan after 10,000 ticks; window client after 1,000 | 2 | 851,984 | 0 | equal |
| 2026-11-25 | organiser pages at 800 x 600 (News, Graphs, City Maps, Options, Lawyer, Diplomacy, Lieutenants) | 7 | 3,360,000 | 39,250 .. 358,915 per page (1,068,561 in all) | open: state (graph mode, disabled panel), composition (maps), text layout (news); Options rows 574..576 fixed (-2,079) |
| 2026-11-25 | organiser News / Options at 640 and 1024 | 4 | 2,187,264 | 305,976 / 259,884 / 169,254 / 16,512 | open: not isolated |

Not measured (blocked, see `docs/ui-parity.md`): organiser Resources and Accountant pages (the original's text routine does not
finish in the emulator), the front-end screens (GDI dialogs), person popup, building window, order buttons, fire / weather.
"Equal" for the organiser rows would also need the book picture's placement (`TODO(verify)`).

## 2i. New-game starts, second pass: fixes and the remaining classes (2026-11-25, lane newgame)

**Definition** as 2h (the original's start in the emulator, the original's own `Game_save`, the port's player-facing
start, both flattened to `path = value` leaves). New here: the ten `Multiplayer Scenarios` and four `Tutorials` files
(2h had the ten `Scenarios` and the generated cities only), new-city seed 6 next to 1-4, and three port fixes measured
against the same goldens. Details, classes and the next step per class: `docs/newgame-compare.md`.

| Input | Differences | Fields | First divergence |
|---|---:|---:|---|
| 2026-11-25 | `Scenarios` 1-10 | 279 .. 21 893 | 51 .. 235 | a street tile's `+0x2C` stop flag (9 of 10; file 8 a tile's `sub_count`) |
| 2026-11-25 | `Multiplayer Scenarios` 1-10 | 249 .. 33 415 | 51 .. 222 | a street tile's `+0x2C` stop flag (all 10) |
| 2026-11-25 | `Tutorials` 1 / 2 | **0 / 0** | **0 / 0** | — (2 305 317 / 2 313 609 leaves) |
| 2026-11-25 | `Tutorials` 3 / 4 | 9 / 9 | 9 / 9 | `game.report.pairs[0][4]` |
| 2026-11-25 | generated city, seeds 1 / 2 / 3 / 4 / 6 | 12 582 / 12 565 / 12 604 / 12 541 / 12 498 | 748 / 748 / 748 / 749 / 749 | one illegal-business record's racket column (one leaf) |

**Fixed against this measurement** (each proved by the same comparison): the gang vehicles' new object ids
(9 of the 10 `Scenarios` files' first divergence; Scene1 12 660 → 12 632, Scene10 300 → 279); the cart-attack table of
a generated city (`Cart_load` 0x464A80; 13 567 → 12 590, 977 leaves gone); each resident's own order serial and the
serial's reset for a new city (6 000 leaves from "one prototype serial for all" to "one each, 715 off"; section 7.2 of
`docs/newgame-compare.md`); and the 40 `Hoods.txt` "entered" bytes cleared for a new city (`Game_clear`; the port kept
the template's 13 and added its own 10 - the first divergence of every generated city, 10 leaves: 12 592 → 12 582).

**Still open, by size** (generated city seed 1): the residents' serial offset (6 000), the policemen's attitudes /
animation (1 526 + 777), the patrol squads' and groups' attitudes (385), the name pool's used flags (10, the first
divergence), 8 of 74 street names; (scenario files): the vehicles' stop search `Vehicle_find_stop` 0x6161E0, which
explains their whole class list, blocked on the loader's draw order (the original draws it between each vehicle's
constructor draws, draws 1 402..1 468 of 1 789 on Scene1, while the port's draw model sums in another order). Artefacts,
not counted as port differences: the virtual clock (`Game_reset_clock` 0x5C3C50), `wsprintfA`, and the text drawing
call in `Economy_new` (0x5D0850, stubbed).

**The week after a start** (the same method as 2c, both sides from the original's start state): week end **0**
differences on the generated city (2 021 935 leaves) and on `Scenarios` 10 (2 238 574); 1 000 ticks differ in **one
field only** (the street tiles' `+0x2C`, 2 263 / 2 610 leaves). Unchanged by the three fixes above.

Addendum (2026-11-25, same day, organiser): with the Graphs default fixed (bar graph of all data, as the original's `+0x3C7B..+0x3C7E`
= 0, 1, 0, 1) the Graphs page is **2,373** of 480,000 pixels differing (was 39,250); Resources 237,849 and Accountant 212,153 now measured
(stand-in text metrics, `TODO(verify)`). Whole organiser suite: 13 frames, 6,507,264 pixels compared, 2,233,312 differing. The Graphs
edit sits in an untracked UI-lane file (not committed by this lane).

## 2j. New-game starts, third pass: the person order and the illegal-business table (2026-11-25, lane newgame)

**Definition** as 2h/2i (the original's start in the emulator, the original's own `Game_save`, the port's player-facing
start, both flattened to `path = value` leaves). Two port fixes this pass, both measured against the same goldens, plus
the first full table of the scenario / tutorial / generated-city starts after them.

| Measure | Before this pass | After |
|---|---|---|
| generated city, seed 1 / 2 / 3 / 4 / 6 (differences) | 12 582 / 12 565 / 12 604 / 12 541 / 12 498 | **5 668 / 5 653 / 5 681 / 5 635 / 5 569** in 723-724 fields |
| generated city, first divergence | one illegal-business record's racket column | the virtual clock (`game.city.g_16dc`, an emulator artefact) |
| `Scenarios` 1-10 (differences) | 12 632 .. 21 893 | unchanged: 279 .. 21 893 in 51 .. 235 fields |
| `Multiplayer Scenarios` 1-10 | 17 989 .. 33 415 | unchanged: 249 .. 33 415 in 51 .. 222 fields |
| `Tutorials` 1-4 | 0 / 0 / 9 / 9 | **0 / 0 / 0 / 0** (2 305 317 / 2 313 609 / 2 407 047 / 2 408 058 leaves) |
| `Tutorials` 3 / 4 | 9 / 9 | **0 / 0** (2 407 047 / 2 408 058 leaves) |
| week end after a start (city seed 1 / `Scenarios` 10) | 0 / 0 | **0 / 0** (2 021 935 / 2 238 574 leaves) |
| 1 000 ticks after a start (city seed 1 / `Scenarios` 10) | one field (street tiles' `+0x2C`) | one field, unchanged (2 263 / 2 610 leaves) |

**Fixed** (each with the counts above): the four type-0x23 groups' and the civilians' order serials, taken in the
original's person order (`Person_init` 0x4A4380; the emulated new city's serials: groups 0..35, civilians 36..2035,
court staff 2036..2059, mayor 2060) — the port had the groups last, copying one prototype route, and its civilians 715
serials high; and the illegal-business records loaded from `illegal economics.txt` (reader 0x4FB0E0) with `+0x6C` zeroed
by the loader, instead of the template's (the first divergence of every generated city).

**Still open** (details and the next step per class: `docs/newgame-compare.md` section 7): five order serials (the
port's counter 2 936 against 2 941, and `Population_week` / the gang members / the police / the FBI / the type-0x18s /
the gangs are created in a different order than the original's — the emulated serial table is in that section); the
policemen's stored attitude (1 008 leaves: the original keeps the one `Civilian_init` wrote, the port recomputes it in
`build_policeman` and the police weekly drifts it); their animation (259 + 259); the scenario files' `Vehicle_find_stop`
0x6161E0 draw order (the whole class list of the 20 scenario files, blocked on the loader's draw order); one tutorial
report leaf and eight face leaves on Tutorials 3 / 4.

**Second pass (same day, the person order and the police weekly).** Five more port fixes measured the same way: the groups'
and civilians' order serials in the original's person order (`Person_init` 0x4A4380; generated cities 12 582 → 8 464 on
seed 1), the illegal-business records from `illegal economics.txt` (reader 0x4FB0E0, `+0x6C` zeroed: the first
divergence of every generated city, gone), the tutorial start applying all four launch records
(`Launch_apply_leaders` 0x669190 after `Game_load_saved`'s 0x65D200 rewrite: Tutorials 3 / 4 9 → 1 leaf), the
policemen's weekly in the new-city build (class squeal + `week_anim`: 8 463 → 5 946) and the group members' squeal base
(`reporter_squeal_base`: 5 946 → 5 838). `News_build`'s tip ageing 0x43B130 — which `App_start_game` runs when the
organiser opens — was missing from the emulator run: with it **all four tutorials are field-equal (0 / 0 / 0 / 0;
2 305 317 / 2 313 609 / 2 407 047 / 2 408 058 leaves)**. The cities' first divergence is now the virtual-clock artefact.

## Organiser pages, third round: the palette per screen size and the classes per page (task render-oracle, 2026-11-25)

Same machine as the two sections above (`tools/oracle/render_oracle.py`, `Organiser_open` + `Organiser_draw` on the fake
DirectDraw; the port's `--organiser PAGE` snapshot; counts only). One correction and one classification round.

**Correction: the organiser's screen palette is the book picture's.** The 640 book (`Graphics/Interface/640/NEWSPAPER.bmp`)
differs from `Graphics/game.pal` at 247 of its 256 entries by up to 3 per channel; the 800 one differs at index 0 only (the
colour key, unused by the picture) and the 1024 one not at all. Read through `game.pal`, almost every pixel of a 640
organiser frame differed, which hid the real differences. `tools/render_compare.py` now has
`organiser_palette(game_dir, res)` and `compare(..., palette=...)`; `tools/render_suite.py` prints and applies it per
organiser screen size. Re-measured counts:

| Frame (800 x 600 unless said) | Pixels compared | Differing through game.pal | Differing, palette-corrected |
|---|---:|---:|---:|
| org-news-640 (640 x 480) | 307,200 | 305,976 | **35,303** |
| org-options-640 (640 x 480) | 307,200 | 259,884 | **12,885** |
| 13 organiser frames in all | 6,507,264 | 2,233,312 | **1,715,640** |

**Per page, 800 x 600** (of 480,000; text-class = components at most 24 px tall or at most 400 px, i.e. glyphs / text
lines; area-class = the rest, attributed to state or composition with the bounding boxes in `docs/ui-parity.md`):

| Page (left, right) | Differing | text-class | area-class | Dominant class |
|---|---:|---:|---:|---|
| News (0xB, 0xB) | 162,239 | 7,618 | 154,621 | text-layout (article columns, headline, sub-headline) |
| Graphs (0xC, 0xC) | 2,373 | 2,373 | 0 | text (title, gang tabs) + state (which gang per tab) |
| City Maps (2, 2) | 358,915 | 81 | 358,834 | composition (the plan drawn inside the page) |
| Game Options (0xD, 0xD) | 16,512 | 62 | 16,450 | state (the right panel disabled in the original) |
| Lawyer (8, 8) | 213,236 | 1,271 | 211,965 | composition (a City Plan map page over the right page) |
| Diplomacy / Gangs (0xE, 0xE) | 101,503 | 7,932 | 93,571 | composition (the left page's name list missing) + state |
| Lieutenants (3, 4) | 176,906 | 1,477 | 175,429 | composition (the map page over the right page) |
| Resources (0xA, 0xA) | 237,849 | 1,585 | 236,264 | state (the port's weapon / vehicle panels, the original's pages empty) |
| Accountant (7, 7) | 212,153 | 1,347 | 210,806 | composition (the map page where the original has the money table) |

**640 x 480 and 1024 x 768:**

| Page | Differing | text-class | area-class | Dominant class |
|---|---:|---:|---:|---|
| News 640 | 35,303 | 28,296 | 7,007 | text-layout (the same as 800) + state (portrait) + composition (one top tab, a different picture) |
| Options 640 | 12,885 | 138 | 12,747 | state (the disabled panel, 10,432) + composition (one top tab, 2,315) |
| News 1024 | 169,254 | 8,096 | 161,158 | the same classes as 800, moved by the desk's origin (112, 84) |
| Options 1024 | 16,512 | 62 | 16,450 | the same state panel at (767, 371); the desk composition is otherwise equal |

No port code was changed this round: every area-class difference is the port's *page state* or a page content the UI lane
owns (`organiser/lawyer.rs`, `accountant.rs`, `pages.rs` — the first two untracked in this checkout, and the working tree
does not compile while that lane's edits are in progress), so the classes are handed off with counts and bounding boxes
(`docs/ui-parity.md`, `docs/decisions/render-oracle.md`). Total after the palette correction: **1,715,640 of 6,507,264**
pixels differ over the 13 organiser frames, of which text-class 60,338 and area-class 1,655,302.

**Third pass (same day, the order counter).** Two allocations were missing from the port's order counter (`+0x16F4`'s
sibling `+0x79D59C`): the **police object's** own route (`Type21_ctor` 0x56BCD0 → `Person_init` 0x4A4380) and the **four
gang objects'** (`Gang_ctor` 0x6CAB20), which the port took from the prototype (serial 37 and 543 four times). With both
the counter ends at **2 941**, exactly the emulated original's (2 936 before), and the class it feeds — the serial
stamped on every saved order head, 2 000 leaves on seed 1 — is equal. Generated cities, seeds 1 / 2 / 3 / 4 / 6:
**2 990 / 2 975 / 3 003 / 2 967 / 2 922** differences in 703-704 fields (from 5 668 / 5 653 / 5 681 / 5 635 / 5 569 at
the start of this pass). The first divergence remains the virtual clock; that is settled as an artefact by nature:
`Game_reset_clock` 0x5C3C50 makes exactly three writes, `game + 0x120C = 0xFFFFFFFF / game + 0x86E4` and `+0x16DC` =
`+0x944` = **`GetTickCount()`**, so the two saved fields are a real-time snapshot that no port save can equal (the
emulator's start run does not call the routine: 0; the new `clock` option calls it and both read the emulator's 1 000
stub — the two runs differ in exactly those two leaves). The remaining classes are the creation order of the police
persons / the gangs' people / the FBI (2 990 -> item 2 of the lane's backlog: the original makes 400 police persons
2 062-2 461 — 76 squads with their 65 members first, then the 259 policemen — then the FBI 2 462-2 562, then the four
type-0x18s, then the gangs 2 567-2 570 and their people) and the scenario files' vehicle stop search.

**Organiser pages, fourth pass (render-oracle lane, 2026-11-25): the page's entry state.** The third pass compared page
pairs the game never shows: `Organiser_set_pages` 0x414BA0's tail rewrites the right page for left pages 7 and 8
(measured on the original's organiser: `(8, 8)` and `(8, 2)` render the same bytes, `(7, 7)` and `(7, 2)` the same), so
the "map over the right page" class it reported on Lawyer / Lieutenants / Accountant was the harness, not the port. With
the port's entry code fixed to the measured state (`law_entry` right page 8, `acc_entry` right page 7 with Finances on)
and the Options page's Load panel drawn in its disabled face, **1,715,640 -> 1,312,887** differing of 6,507,264 pixels
over the 13 organiser frames, and **two pages are pixel-identical at two sizes** (Game Options 800 x 600 and 1024 x 768:
0 differing; the 640 one is 17,935, open — the 640 face set). Per frame: lawyer 213,236 -> 26,483, accountant 212,153 ->
23,395, options 800 16,512 -> 0, options 1024 16,512 -> 0, options 640 12,885 -> 17,935, lieutenants 176,906 -> 177,638
(the real `(3, 2)` pair), the rest unchanged (graphs 2,373, news 162,239 / 35,303 / 169,254, maps 358,915, gangs
101,503, resources 237,849). What is left on the map pages and on Resources is the harness's missing map-window state,
not a page composition the port lacks (`docs/ui-parity.md`, fourth round).

**Organiser pages, fifth pass (render-oracle lane, 2026-11-25): the Gangs rows and the 640 face position.** The Gangs
left page's member list rows are now drawn (the selected tab's people sorted by "surname, first name", 11 rows 21 pixels
apart from (124, 364), ink 227): Gangs 800 **101,503 -> 98,022**. `OrgArt::draw_keyed` + `rec_btn_rec` look a button's
640 position up under its *record's* first face (the 640 and 800 record sets are parallel tables; the drawn disabled face
has no entry of its own): Game Options 640 x 480 **17,935 -> 2,316** and News 640 **35,303 -> 33,413**, with Options
800 x 600 and 1024 x 768 staying **0 differing**. Total over the 13 organiser frames: **1,340,861 -> 1,291,897 of
6,507,264**. Open: the list's panel / scroll arrow / corner icons (no sprite bank matched; likely the window frame
manager), the 11th row (the port's walk gives 10 for this save), the one 640 top tab (2,315 px), the map-window state,
Resources' entry state and the News text layout.

**Newspaper, sixth pass (render-oracle lane, 2026-11-25): the SP font advance.** The organiser's SP texts share the
CText pen walk (a glyph advances by its width + 1); the port advanced by the width alone, so the shipped save's
sub-headline measured under its 579-pixel box and stayed on one line where the original wraps it into two, moving the
printed article block (record `+0x140`, a 509 x 384 sprite 19 #7, at (128, 310) = 249 + 3 + 30) and every line below.
With spacing 1: **News 800 x 600 162,239 -> 48,715**, **News 1024 x 768 169,254 -> 60,724**, News 640 x 480 33,413 ->
52,825 (worse: the port's 640 SP text is drawn unscaled, see `docs/ui-parity.md`), and the 13 organiser frames
**1,291,897 -> 1,089,255** differing of 6,507,264. Options 800 x 600 and 1024 x 768 stay 0.

**Newspaper, seventh pass (render-oracle lane, 2026-11-25): the SP text objects' three spacings.** The line breaks
(`Text_flow` 0x6A3380) use the +1 glyph advance (with 0 the shipped save's sub-headline stayed on one line where the
original wraps it into two and the article block moved), the draw (`0x6A2F60`) uses the SP fonts' own spacing 0
(`0x6A3310`), and the centring offset `+0x2C` follows the *drawn* width. Result: **News 800 x 600 162,239 -> 29,958**,
**News 1024 x 768 169,254 -> 41,967**, News 640 x 480 33,428 (the sixth round's +1-draw regression, 52,825, gone), and
the 13 organiser frames **1,291,897 -> 1,034,344** differing of 6,507,264. The 640 pen mapping the brief asked for was
implemented and measured at 53,438 against 33,428 unmapped and reverted: the original does not compress the 640 text.
Open on the News page: the paper-versus-desk strip at y 578..600 (~13,000 pixels) and the sub-headline rows.

**Newspaper, seventh pass addendum (same round): the page clip and the sub-headline's offset.** The organiser's page
clip (`PAGE_ART_H` = 529, y 48..577) cut the Newspaper page's bottom edge (NewsScreen1 #11 at (57, 575)); the Newspaper
page now clips to the book's height and only that page (the others' artworks end at 577). The wrapped sub-headline keeps
the centred layout's offset computed in the wide box (+0x2C = (664 - drawn width) / 2). Final numbers for the round:
**News 800 x 600 162,239 -> 11,789**, **News 1024 x 768 169,254 -> 38,292**, **News 640 x 480 33,413 -> 22,414**, and
the 13 organiser frames **1,291,897 -> 1,000,796** differing of 6,507,264. Open on the News page: the sub-headline's
word-spacing drift (218 components, ~11.8 k pixels; a space advance of 5 measured worse) and the two top corners.

**Organiser pages, eighth pass (render-oracle lane, 2026-11-25): the Gangs list's artwork, the newspaper sub-headline.**
The Gangs member list's panel and icons were identified by tracing the original's draw (`ClipboardB.spr` #244, 357 x 338
at (48, 272), plus #241 / #247 / #248 at (367, 430) / (355, 495) / (357, 504)) and are now drawn: **Gangs 800 x 600
98,022 -> 15,399**. The newspaper's wrapped sub-headline is drawn in the portrait record (x 135), unjustified, from the
wide box: **News 800 11,789 -> 9,743**, 640 22,414 -> 18,267, 1024 38,292 -> 36,246. Both the Newspaper and the Gangs
pages now clip to the book's bottom (y 600) instead of 577 (measured: the Gangs page's last 23 rows held 14,132
differing pixels). Totals: 13 organiser frames **1,000,796 -> 908,624** differing of 6,507,264; Options 800 x 600 and
1024 x 768 remain **0**.

**Person popup, tenth pass (render-oracle lane, 2026-11-25).** The popup's client is the whole square below the title bar
(the strip overlaps it, measured: `StreetDraw_region` gets (8, 68, 124, 155) and the port's 24-pixels-shorter client put
the same picture 12 pixels lower, a 1.000 match at dy = 12): the client now compares **16,244 pixels, 0 differing** at
800 x 600 with both engines on the same person (`civK`), and the frame/title/strip's background another 7,516 / 2,975
(the strip's button rows, whose state the oracle cannot set). The oracle needed the street drawing state for the popup
(`Scene.street_state`). The organiser's 13 frames stay at **908,624 of 6,507,264**.

**Eleventh pass (render-oracle lane, 2026-11-25): the 640 nav tabs and the building window.** The 640 nav tabs are
drawn at the 640 record's own positions (record (327, 0), list 4 = (0, 68, 136, 204) with y 2, so the fourth right tab
is (531, 2) — exactly the original's): **Game Options at 640 x 480 2,316 -> 0**, News at 640 18,267 -> 15,893. New
640 suite, all nine pages: 2,764,800 compared / **608,529 differing** (Options 0, Graphs 2,605, Accountant 14,593, News
15,893, Lawyer 18,469, Gangs 59,945, Lieutenants 114,469, Resources 150,534, City Maps 232,021). The building window is
reachable in both engines now (`Popups_add_location` 0x752BD0 on the oracle side, `--building X,Y` in the port) and its
client's common area at 800 x 600 compares 42,336 / 7,989, with the differences named (the title, the header's person
and portrait, the client height). The 13-frame organiser suite: **6,507,264 compared / 903,934 differing**.

**Building window, fourteenth pass (render-oracle lane, 2026-11-25).** Measured on the original's own window: client
224 x 189 for the `Office` tile, body lines at the client-relative 102 with a **15**-pixel pitch, height = 24 (strip) +
75 (body top) + 15 x (body lines + 1) - the tenement tiles 219 = 24 + 75 + 15 x 8. The port used a 14-pixel line and no
bottom line (client 259 for both), and its header (keyed on `+0x170`, the portrait's flag) printed the nobody-running-it
text where the original names the gang (its recorded boss name, no portrait). Both fixed: the client's common area for
the `Office` tile is **7,989 -> 5,040** at 800 (6,063 -> 5,040 at 640, 7,989 -> 5,040 at 1024) and the two
`Tenement block` tiles **9,286 -> 8,040** each at 800. What is left is the header's portrait/name *state* and the body's
small vertical offset.

**Building window, fifteenth pass (render-oracle lane, 2026-11-25, final).** The header's shop-front frame
(`BuildingWindow.spr` frame 9) is drawn only for a tile with **no** controller: the original's own window for a
gang-controlled `Office` (tile 102, 42) has plain paper in the header area (ink 546 pixels against the port's 2,586).
The client's common area for that tile is **7,989 -> 1,322** at 800 / 640 / 1024 (the earlier passes this session: the
title 4,704 / 118, the 15-pixel line and one-line bottom padding with the gang's name in the header, then this). The two
`Tenement block` tiles at 800 stay at **8,040** (another header state, to identify).

**Newgame lane, ninth pass (2026-11-26): the first week after a new-game start is exact; the second is not.** Two
new-game states were carried through the week chain of `tools/week_chain.py` (`--weeks 2 --kind end`, the emulator's own
`Game_save` after each week, the Week_end UI jumps of `tools/weeksavecase.py args`): the generated city of seed 1 and the
start state of shipped scenario file 1. **Week 1 is equal on both** (2 021 867 and 2 906 837 leaves); **week 2 diverges**
(12 385 differences in 115 fields, and 22 705 in 249). The emulator's checkpoints are unpacked containers, so the port's
second week ran from its own save of the equal week-1 state; the scenario's week-2 classes are the street tiles' subs
(2 410 / 2 400 / 1 958) and `residents[].base.route.head` (1 996), the next probe. Also measured: a ticked chain
(`--ticks 24000`) costs about 25 minutes per game week in the p-code emulator, so it was left to the frozen guard
(`chain-week10012-w4`).

**Newgame lane, tenth pass (2026-11-26): the week chain through week 4 is exact when both sides load the same state.**
The ninth pass's "week 2 diverges" was a comparison artefact: the original's save does not carry all of its memory, so
its in-memory chain and a load of its own save part ways from week 2. With both sides loading the same saved checkpoint
each week, the weekly turn is **equal for weeks 2, 3 and 4** on a generated city (2 035 613 / 2 033 761 / 2 033 347
leaves) and on shipped scenario 1's start state (2 923 138 / 1 949 587 / 1 949 515), on top of the equal week 1s. The
live-only remainder, measured with the new `NG_STEPS` harness option (two week steps in one process against the
emulator's in-memory chain), is **185 differences in 14 fields** after week 2: 16 tiles' stop mark (port 0x80, original
0) and 4 of the police's 16 patrol cars (position, axis, `+0x54` bit 7, route words), the next item.

**Newgame lane, twelfth pass (2026-11-26): scenario starts keep the file's territory planes.** An emulated Scene 1 start
calls neither `Plan_territory_edges` 0x5C3C80 nor `Organiser_open` 0x5FD8A0 (measured: 0 hits of both), so a fresh
scenario's chunk 3 is the file's; the port's organiser opening rewrote it from its own claim model. `Session::file_planes`
keeps the file's planes at the start and rebuilds them from the first later opening, with
`scenario_planes_tests::a_scenario_start_keeps_the_files_planes`. The scenario / multiplayer start counts are
**113 / 104 / 81 / 184 / 96 / 116 / 100 / 3 881 / 5 130 / 168** and **102 / 104 / 105 / 90 / 104 / 108 / 98 / 174 /
102 / 89** (from 184 / 203 / 137 / 187 / 130 / 146 / 103 / 3 950 / 5 142 / 226 and 109 / 107 / 138 / 93 / 113 / 134 /
101 / 206 / 252 / 92); the generated cities are unchanged.

## 2n. Week 8 and whole-week proc remeasurement (2026-11-26)

The eighth weekly-chain checkpoint and three selected whole-week processing rows were remeasured against recorded
original outputs on the merged tree. Each result is differences / distinct fields; row identifiers are from the private
regression manifest.

| Row | Differences / fields |
|---|---:|
| `chain-week10012-w8` | **0 / 0** |
| `I01-proc` | **0 / 0** |
| `I05-proc` | **0 / 0** |
| `I12-proc` | **0 / 0** |

The full `week_regress` guard passed all 43 rows with none above baseline.
