# Source text scan

## Current numbers (strict scan, 2026-11-26, lane `source-scan`)

```
python tools/source_text_scan.py --game-dir "$OPENGOC_GAME_DIR" --private-out <private file>   # exit 0
```

- Public tree of 2026-11-26 (fourth run, 778 files): **1,544 match records = 0 content candidates** (1,059 reviewed,
  485 engine strings). Worktree of the same run: 1,547 records = 1,060 reviewed + 487 engine strings, 0 candidates.
  Before the third run, on the parked worktree: 1,519 records = 1,015 candidates at 499 locations (278 records / 156
  locations in `crates/game/src`), 406 engine strings, 98 reviewed.
- `tools/source_scan_reviewed.tsv`: 502 entries, one per `(path, sha1(literal)[:12])`, each with a reason; no `*`, no
  rule for a whole file or a shape of literal. `python tools/make_public_tree.py <out> --tree . --tracked-or-untracked`:
  **exit 0**.
- The tier-2 breakdown of the pre-pass candidates: 875 of 1,015 records were tier 2 (a single word shorter than 16
  characters, a drawn pattern, an install file or folder name, a sparse or constant-step integer run, a Windows
  multimedia API name). The tier-2 mark never decides the class: a tier-2 record is still a content candidate until a
  person reviews it.

### How to review a candidate (the recipe)

1. Run the scan to a private file (`--private-out` must be outside the repository; it contains the matched text).
2. Map each candidate record back to its literal **outside the repository**: a private script that imports
   `tools/source_text_scan.py`, calls `source_items(path, rel)` and `literal_hash(value)`, and collects **every**
   literal at the record's `file:line`, kind and length. One line can hold two literals of the same length (e.g. a
   list of CLI tokens or a list of registry names); keying by `(path, line, kind)` loses one of them. Integer arrays
   come from `integer_source_runs(cleaned_lines)` and hash through `run_hash(run)`.
3. For each `(path, hash)` decide:
   - **convert**: the literal is the original's text or one of its table keys: read it at run time (a virtual address
     in `selected executable` through `formats::tables::exe` / `ui_text` / `exe_news` with a plain fallback of our own, a
     row of an install table, a tooltip id, a save field), and keep a byte-identical check of the output;
   - **review**: the literal is our own wording, a path, a format token, an identifier of the install's files, an
     engine key, or a test value that equals a corpus text by chance: append
     `path<TAB>hash<TAB>reason` to `tools/source_scan_reviewed.tsv` (the hash comes from
     `python tools/source_text_scan.py --hash TEXT`). The reason says what the literal is, never the literal itself.
4. Re-run the scan until the report line `N unreviewed content candidate(s)` reads 0, then run
   `python tools/make_public_tree.py` in working-tree mode; zero exit is the gate.

### Quoted spans inside comments and docs (measured, not gated)

The scan compares a whole item: a whole line of a document, a whole comment, a whole literal. A sentence of the
original quoted *inside* a longer comment or doc line is therefore invisible to it. `--quoted-report` measures that
gap with the same corpus and matching rules (exact and substring, case-insensitive, at least 12 characters):

```
python tools/source_text_scan.py --quoted-report --game-dir "$OPENGOC_GAME_DIR" --private-out <private file>
```

First measurement (2026-11-26, before the cleanup): **651 record(s) at 345 location(s) (562 exact, 89 inside)** in
769 files, `crates/game/src` 408 and `crates/sim/src` 121 of them, `docs/systems` 53, `crates/formats/src` 29,
`docs/formats` 25, optional package material 7, the rest 8. Those spans were then reworded: a quotation became a description of
the box, label or message by role, with its handle, zone, address or table column kept (decision S25 in
`docs/decisions/source-scan.md`; comments and docs only, 0 changed code lines). Install paths and file names quoted as
examples stay and are reviewed in `tools/source_scan_reviewed.tsv` with a path reason.

After the cleanup the report is part of the gate: `tools/make_public_tree.py` runs it on the candidate tree and sets
**bit 32** when a span is not reviewed; current public tree: **19 record(s) at 6 location(s), 0 unreviewed**, the six
locations being those path examples. `--quoted-report` exits 4 while unreviewed spans remain, so a lane can drive its
own files to zero with one command. The report prints no text, only location, kind, length, corpus source and the
class, like the scan.

## Result

Scanned 866 `.rs`, `.py`, `.txt`, and `.md` files under `crates/`, `tools/`, and `docs/`, after excluding every path returned by `python tools/public_guard.py --list`.
The scan produced 2356 match records: 1959 classified as content candidates and 397 as engine strings. These are match records keyed by source file, line, kind, length, and corpus source; repeated source locations can occur when they match multiple install corpus files. The unique content-candidate location count and the integer-array count are in the run's private output (counts only); this page keeps the record totals.

The engine-string classification is a short heuristic allowlist for file names and paths, format placeholders, registry keys, PE section names, and recognizable Windows API names. Every other match is a content candidate; classification is not a claim that the text is safe or unsafe.

This scan (2026-11-25, lane `test-status`) followed two remediation steps that removed 35 class C records from `crates/sim` (see "Remediation status"); the scan before them recorded 2384 records / 1997 candidates over 833 files, so the file and record deltas mix those changes with other sessions' edits and are not an isolated delta.

## Corpus and method

The scanner reads the install at run time and keeps extracted material in memory. It handles every installed `.xtx` by applying the existing word-XOR format, including the 22 rules tables and other text tables; unpacks the name list and scenario/tutorial containers with the documented Huffman and RLE stages; reads plain street-name lists; follows the help and tooltip indexes into their text resources; and extracts printable strings from installed `.dat` resources. It scans initialized-data sections of the game executable for printable ASCII and UTF-16LE strings of at least six characters. Numeric corpus runs come from decoded `.xtx` tables and the fixed-width log table.

Source literals and comment text of length at least eight are checked for exact and case-insensitive matches, then substring matches against longer corpus text for literals of at least twelve characters. Bracketed integer-array runs of at least eight values are checked for an eight-integer contiguous match in a decoded numeric corpus run. The tool writes only `file:line`, kind, length, and corpus source to stdout and to the private output file; it never writes the matched text or numeric values.

## Counts by class

| Class | Match records | Unique file/line locations |
|---|---:|---:|
| Content candidate | 1997 | 983 |
| Engine string | 387 | n/a |
| Total | 2384 | n/a |

## Counts by target directory

Counts are match records; locations matching more than one corpus file count once per corpus source.

| Directory | Content candidate | Engine string | Total |
|---|---:|---:|---:|
| `crates/game/src/` | 528 | 122 | 650 |
| `crates/sim/src/` | 516 | 0 | 516 |
| `crates/game/src/organiser/` | 367 | 47 | 414 |
| `crates/editor/tests/` | 71 | 94 | 165 |
| `crates/formats/src/tables/` | 115 | 48 | 163 |
| `tools/` | 119 | 8 | 127 |
| `crates/formats/src/` | 34 | 35 | 69 |
| `crates/sim/src/tick/` | 64 | 2 | 66 |
| `crates/editor/src/` | 28 | 4 | 32 |
| `crates/sim/src/news/` | 28 | 0 | 28 |
| `crates/sim/src/building_window/` | 23 | 0 | 23 |
| `crates/editor_core/tests/` | 9 | 11 | 20 |
| `crates/sim/src/world/` | 16 | 0 | 16 |
| `crates/formats/src/save/objects/` | 13 | 0 | 13 |
| `tools/asset-viewer/src/` | 5 | 8 | 13 |
| `crates/formats/src/save/` | 10 | 0 | 10 |
| `crates/editor_core/src/` | 4 | 3 | 7 |
| `crates/formats/tests/` | 5 | 1 | 6 |
| `crates/platform/src/` | 5 | 1 | 6 |
| `crates/sim/src/patrol/` | 6 | 0 | 6 |
| `crates/sim/src/takings/` | 5 | 0 | 5 |
| `crates/sim/src/plans/` | 4 | 0 | 4 |
| `crates/realmap/src/` | 2 | 0 | 2 |
| `crates/sim/src/new_city/` | 2 | 0 | 2 |
| `docs/systems/` | 0 | 2 | 2 |
| `crates/realmap/tests/` | 0 | 1 | 1 |
| `tools/playtests/` | 1 | 0 | 1 |

## Content-candidate locations

There are 983 unique content-candidate file/line locations. The list below gives the 200 longest by source-literal/comment/array length; the total includes all lengths and kinds.

- `crates/game/src/organiser/clipboard.rs:3010`
- `crates/game/src/session.rs:450`
- `crates/game/src/organiser/savename.rs:24`
- `crates/sim/src/news.rs:883`
- `crates/sim/src/news.rs:1132`
- `crates/sim/src/news.rs:885`
- `crates/sim/src/news.rs:886`
- `crates/game/src/mainmenu.rs:2368`
- `crates/sim/src/news.rs:876`
- `crates/sim/src/news/headlines.rs:322`
- `crates/formats/src/lib.rs:59`
- `crates/sim/src/building_window.rs:29`
- `crates/sim/src/building_window/text.rs:278`
- `crates/sim/src/news.rs:881`
- `crates/sim/src/news/headlines.rs:298`
- `crates/sim/src/news/headlines.rs:363`
- `crates/sim/src/building_window.rs:431`
- `crates/sim/src/news.rs:791`
- `crates/sim/src/building_window/text.rs:135`
- `crates/sim/src/news.rs:880`
- `crates/sim/src/building_window/text.rs:136`
- `crates/sim/src/news.rs:879`
- `crates/sim/src/news.rs:884`
- `crates/sim/src/news.rs:839`
- `crates/sim/src/news/headlines.rs:300`
- `crates/sim/src/news.rs:1193`
- `crates/sim/src/news.rs:882`
- `crates/sim/src/news/headlines.rs:266`
- `crates/sim/src/news.rs:790`
- `crates/sim/src/news/headlines.rs:267`
- `crates/formats/src/tables/constants.rs:406`
- `crates/formats/src/vehicles.rs:131`
- `crates/sim/src/building_window/text.rs:308`
- `crates/sim/src/news/headlines.rs:268`
- `crates/sim/src/news/headlines.rs:320`
- `crates/formats/src/tables/constants.rs:351`
- `crates/formats/src/vehicles.rs:69`
- `crates/sim/src/building_window/text.rs:250`
- `crates/sim/src/building_window/text.rs:314`
- `crates/sim/src/fan_qol.rs:227`
- `crates/sim/src/tick/gang_fight.rs:14`
- `crates/sim/src/tick/order_business.rs:572`
- `tools/asset-viewer/src/main.rs:76`
- `crates/formats/src/tables/constants.rs:352`
- `crates/game/src/mainmenu_tests.rs:316`
- `crates/game/src/organiser/confirm.rs:1647`
- `crates/sim/src/building_window.rs:28`
- `crates/sim/src/building_window/text.rs:274`
- `crates/sim/src/message_log.rs:90`
- `crates/sim/src/message_log.rs:91`
- `crates/sim/src/building_window/text.rs:317`
- `crates/formats/src/tables/constants.rs:331`
- `crates/formats/src/tables/constants.rs:377`
- `crates/formats/src/tables/constants.rs:410`
- `crates/sim/src/building_window/text.rs:248`
- `crates/sim/src/building_window/text.rs:312`
- `crates/formats/src/tables/constants.rs:332`
- `crates/formats/src/tables/constants.rs:337`
- `crates/formats/src/tables/constants.rs:378`
- `crates/formats/src/tables/constants.rs:398`
- `crates/formats/src/tables/constants.rs:402`
- `crates/game/src/organiser/clipboard.rs:77`
- `crates/sim/src/news.rs:775`
- `crates/sim/src/news.rs:776`
- `crates/sim/src/news.rs:789`
- `crates/sim/src/news.rs:792`
- `crates/formats/src/tables/constants.rs:325`
- `crates/formats/src/tables/constants.rs:338`
- `crates/formats/src/tables/constants.rs:382`
- `crates/formats/src/tables/constants.rs:392`
- `crates/formats/src/tables/constants.rs:405`
- `crates/formats/src/xtx.rs:193`
- `crates/game/src/organiser/clipboard.rs:74`
- `crates/game/src/prefs.rs:37`
- `crates/sim/src/building_window/text.rs:405`
- `crates/formats/src/tables/constants.rs:326`
- `crates/formats/src/tables/constants.rs:357`
- `crates/sim/src/building_window/text.rs:296`
- `crates/formats/src/tables/constants.rs:358`
- `crates/formats/src/tables/constants.rs:363`
- `crates/formats/src/tables/constants.rs:408`
- `crates/sim/src/message_log.rs:87`
- `crates/sim/src/news.rs:865`
- `crates/formats/src/tables/constants.rs:305`
- `crates/formats/src/tables/constants.rs:329`
- `crates/formats/src/tables/constants.rs:341`
- `crates/formats/src/tables/constants.rs:349`
- `crates/formats/src/tables/constants.rs:364`
- `crates/game/src/building_win.rs:264`
- `crates/game/src/organiser/confirm.rs:1374`
- `crates/platform/src/display.rs:941`
- `crates/sim/src/building_window.rs:30`
- `crates/sim/src/building_window/text.rs:262`
- `crates/sim/src/building_window/text.rs:263`
- `crates/sim/src/building_window/text.rs:282`
- `crates/sim/src/building_window/text.rs:318`
- `crates/sim/src/building_window/text.rs:319`
- `crates/sim/src/news.rs:841`
- `tools/playtests/summarize.py:24`
- `crates/formats/src/chunks.rs:82`
- `crates/formats/src/tables/constants.rs:306`
- `crates/formats/src/tables/constants.rs:311`
- `crates/formats/src/tables/constants.rs:330`
- `crates/formats/src/tables/constants.rs:342`
- `crates/formats/src/tables/constants.rs:350`
- `crates/formats/src/tables/constants.rs:386`
- `crates/formats/src/tables/constants.rs:400`
- `crates/formats/src/tables/constants.rs:404`
- `crates/formats/src/tables/constants.rs:409`
- `crates/game/src/org_art.rs:37`
- `crates/game/src/organiser/cardsel.rs:250`
- `crates/game/src/organiser/cardsel.rs:520`
- `crates/game/src/organiser/cardsel.rs:593`
- `crates/game/src/organiser/clipboard.rs:76`
- `crates/game/src/organiser/confirm.rs:97`
- `crates/sim/src/building_window/text.rs:294`
- `crates/sim/src/building_window/text.rs:298`
- `crates/sim/src/building_window/text.rs:305`
- `crates/sim/src/gang_ai_goals.rs:16`
- `crates/sim/src/news.rs:809`
- `crates/sim/src/news.rs:867`
- `crates/sim/src/news/headlines.rs:171`
- `crates/editor_core/src/owner.rs:73`
- `crates/formats/src/tables/constants.rs:312`
- `crates/formats/src/tables/constants.rs:335`
- `crates/formats/src/tables/constants.rs:384`
- `crates/formats/src/tables/constants.rs:394`
- `crates/formats/src/tables/constants.rs:396`
- `crates/formats/src/tables/constants.rs:397`
- `crates/formats/src/tables/constants.rs:401`
- `crates/game/src/mainmenu.rs:793`
- `crates/game/src/mainmenu_tests.rs:55`
- `crates/game/src/org_art.rs:35`
- `crates/game/src/org_art.rs:36`
- `crates/game/src/organiser/pages.rs:1804`
- `crates/game/src/organiser/reports.rs:324`
- `crates/sim/src/news.rs:64`
- `crates/sim/src/news/headlines.rs:105`
- `crates/editor/src/source.rs:438`
- `crates/editor_core/tests/round_trip.rs:17`
- `crates/formats/src/chunks.rs:91`
- `crates/formats/src/save/mod.rs:289`
- `crates/formats/src/save/objects/mod.rs:614`
- `crates/formats/src/save/objects/mod.rs:651`
- `crates/formats/src/tables/constants.rs:327`
- `crates/formats/src/tables/constants.rs:336`
- `crates/formats/src/tables/constants.rs:345`
- `crates/formats/src/tables/constants.rs:347`
- `crates/formats/src/tables/constants.rs:355`
- `crates/formats/src/tables/constants.rs:367`
- `crates/formats/src/tables/constants.rs:375`
- `crates/formats/src/tables/constants.rs:381`
- `crates/formats/src/tables/constants.rs:391`
- `crates/formats/tests/save_write.rs:16`
- `crates/game/src/gameover.rs:29`
- `crates/game/src/org_art.rs:34`
- `crates/game/src/org_art.rs:48`
- `crates/game/src/org_art.rs:49`
- `crates/game/src/organiser/cardsel.rs:606`
- `crates/game/src/organiser/cardsel.rs:1344`
- `crates/game/src/organiser/clipboard.rs:89`
- `crates/game/src/organiser/legal.rs:191`
- `crates/game/src/organiser/legal.rs:345`
- `crates/game/src/organiser/pages.rs:1720`
- `crates/game/src/organiser/reports.rs:365`
- `crates/game/src/organiser/reports.rs:1852`
- `crates/game/src/plan.rs:295`
- `crates/game/src/session.rs:66`
- `crates/sim/src/gang_ai_goals.rs:15`
- `tools/source_text_scan.py:200`
- `crates/formats/src/tables/constants.rs:328`
- `crates/formats/src/tables/constants.rs:333`
- `crates/formats/src/tables/constants.rs:346`
- `crates/formats/src/tables/constants.rs:348`
- `crates/formats/src/tables/constants.rs:356`
- `crates/formats/src/tables/constants.rs:368`
- `crates/formats/src/tables/constants.rs:376`
- `crates/game/src/legend.rs:86`
- `crates/game/src/org_art.rs:47`
- `crates/game/src/organiser/clipboard.rs:79`
- `crates/game/src/organiser/clipboard.rs:86`
- `crates/game/src/organiser/legal.rs:197`
- `crates/game/src/organiser/pages.rs:30`
- `crates/game/src/organiser/pages.rs:32`
- `crates/game/src/session.rs:419`
- `crates/sim/src/gang_ai_goals.rs:19`
- `crates/sim/src/message_log.rs:58`
- `crates/sim/src/message_log.rs:89`
- `crates/sim/src/news.rs:1169`
- `crates/sim/src/news/headlines.rs:249`
- `crates/sim/src/succession.rs:1393`
- `crates/sim/src/succession.rs:1407`
- `crates/editor/src/scenario.rs:24`
- `crates/editor/tests/scenario.rs:82`
- `crates/editor/tests/scenario.rs:172`
- `crates/formats/src/save/game.rs:92`
- `crates/formats/src/tables/constants.rs:303`
- `crates/formats/src/tables/constants.rs:315`
- `crates/formats/src/tables/constants.rs:323`
- `crates/formats/src/tables/constants.rs:334`

## Limits

This scan cannot find values renamed into different identifiers, copied with different formatting below the matching thresholds, split across expressions, computed by logic, embedded in unsupported binary containers, or encoded in tables the extractor does not understand. Numeric matching requires bracketed source arrays and contiguous integer tokens; it does not infer lookup tables implemented as branches, arithmetic, or generated structures. The executable pass covers the game executable data sections, not DLLs or code disassembly. Comments and Markdown prose are matched as whole extracted comment units/lines, so candidate classification is deliberately heuristic.

## Exact command

With `OPENGOC_GAME_DIR` set to the install and `SOURCE_SCAN_OUT` pointing to a private output path, run:

```powershell
python tools/source_text_scan.py --game-dir $env:OPENGOC_GAME_DIR --private-out $env:SOURCE_SCAN_OUT
```

The command writes the scanner matches to `SOURCE_SCAN_STDOUT` and the scanner also writes `SOURCE_SCAN_OUT`; both variables must point outside the repository.


## Remediation status

The earlier scan recorded 2,490 match records, including 2,105 content-candidate records and 1,035 unique candidate locations. The final scan recorded 2,384 match records, including 1,997 content-candidate records and 983 unique candidate locations: changes observed were -106 total records, -108 candidate records, and -52 candidate locations. The scan covered 816 files before and 833 files after because the checkout changed during concurrent work; counts are whole-checkout measurements, not an isolated per-file delta.

The previously identified tracked-and-pushed class C locations were eight, and were removed in commit `473920d`; history was not rewritten. Before any public step, that historical commit must be removed by a history rewrite. The eight prior locations were:

- `crates/game/src/main.rs:1506` - C
- `crates/game/src/mainmenu.rs:926` - C
- `crates/game/src/mainmenu.rs:1312` - C
- `crates/game/src/mainmenu.rs:1313` - C
- `crates/game/src/mainmenu.rs:1314` - C
- `crates/game/src/organiser.rs:2662` - C
- `crates/game/src/organiser.rs:2663` - C
- `crates/game/src/organiser.rs:2664` - C

Forty additional class C locations outside `crates/sim` were updated in untracked imported files and were not staged. Twenty were test fixtures; twenty were game UI code switched to the existing executable-text reader. The registry location `crates/game/src/prefs.rs:37` is B (functional key) and was not treated as creative content. No class C locations remain outside `crates/sim` in the current triage; before the 2026-11-25 step below it was
87 C and 2 D locations in `crates/sim`, and after it 72 C and 2 D. No files under `crates/sim/src` were changed by
that earlier pass; the 2026-11-25 step changed two (`combat.rs`, `message_log.rs`).

Untracked class C fixture locations updated (before-change line references):

- `crates/formats/src/save/game.rs:102,106`
- `crates/formats/src/tables/combat.rs:131,132,137`
- `crates/formats/src/tables/crime.rs:101,102`
- `crates/formats/src/tables/economics.rs:428,430,431,459`
- `crates/formats/src/tables/text.rs:164,172,180,188`
- `crates/game/src/help_win.rs:217`
- `crates/game/src/organiser/bizcard.rs:1395`
- `crates/game/src/organiser/carbomb.rs:568`
- `crates/game/src/organiser/reports.rs:1769,1771`

Untracked class C product-code locations updated (before-change line references):

- `crates/game/src/organiser/audit_card.rs:44`
- `crates/game/src/organiser/cardsel.rs:255,490,518`
- `crates/game/src/organiser/confirm.rs:81,82,83,84,85,86,87,90,91,95`
- `crates/game/src/organiser/legal.rs:172,173,175`
- `crates/game/src/person_popup.rs:256`
- `crates/game/src/quitbox.rs:16`
- `crates/game/src/setup.rs:79`

The tracked changes are limited to this report. The untracked file edits remain for the owner's later baseline commit. `cargo test --release -p formats` passed (63 passed, 0 failed, 3 ignored; 4 integration tests passed). `cargo test --release -p game` could not compile because the concurrent untracked `street_draw.rs` initializer at line 1134 is missing the `weapon` field; the baseline game suite had 9 known test failures, so a before/after failure-set comparison could not be made in this run.

The scan command used was:

```powershell
# Set OPENGOC_GAME_DIR to the install and both output variables to private paths outside the repository.
python tools/source_text_scan.py --game-dir $env:OPENGOC_GAME_DIR --private-out $env:SOURCE_SCAN_OUT | Out-File -Encoding ascii $env:SOURCE_SCAN_STDOUT
```

### Remediation step 2026-11-25 (lane `test-status`)

15 of the 87 class C locations were fixed in the untracked import; nothing was staged and no behaviour changed. The
decisions, the verification commands and the remaining kept items are in `docs/decisions/test-status.md`.

- `crates/sim/src/combat.rs` (9, before-change lines 391-400): the `#[cfg(test)]` fixture copied the Hit and Damage
tables; the tests now load `formats::tables::Tables` and skip with `skipped: missing input: the install\'s Hit and
Damage tables` when there is none. The recorded goldens still match this install's tables (6 tests pass).
- `crates/sim/src/message_log.rs` (6, before-change lines 86-92): the six plain message texts now come from
`Data\ReportMessages.xtx` through the new `formats::tables::text::ReportMessages` reader (loaded into
`Tables::report_messages`; `LogMessage::text` takes indices 35, 64, 55, 6, 8, 10 of its read order). Verified by
`crates/sim/tests/message_log.rs`, the `formats` table tests and the `sim` message-log unit test.

Second, `formats::tables::exe` was added: it reads the installed `selected executable` by virtual address into
`ExeTexts` (`Tables::load` fills it, `ExeTexts::install()` gives the same set to callers without a `Tables`), every
string has a plain fallback written here for a missing/other-version exe, and `building_window.rs` +
`building_window/text.rs` take their 19 strings from it (20 records; verified by the building-window test over every
tile of every install save, 4/4, and a `game` release build). The reader's design and the remaining conversions are in
`docs/decisions/test-status.md` (D11-D13).

The 2 D locations are in `crates/sim/src/tick/`, which the tick lane owns. The conversion of the remaining class C
records is the step below.

### Remediation step 2026-11-25 (lane `source-scan`): the last class C records

Scan after this step (`python tools/source_text_scan.py --game-dir <install> --private-out <private file>`): 2153 match
records (1761 content candidates at 888 locations, 392 engine strings), against 2351 records before it in the same
session; the five converted source areas went from 224 match records to 7 (`crates/sim/src/news.rs` 63 -> 0,
`news/headlines.rs` 28 -> 0, `fan_recruit.rs` 81 -> 0, `gang_ai_goals.rs` 43 -> 2, `new_game.rs` 9 -> 5). The
file count of this scan was not recounted; the two scans ran over a checkout other sessions were editing. Under the
triage rules of the earlier steps (exe or help text equal to a literal of at least 24 / 32 characters, or the
hand-listed locations) **0 class C locations remain in `crates/sim`** (was 46 records); 2 class D locations remain in `crates/sim/src/tick/` (tick lane) and 1 class C location appeared in a tool
that another lane is editing (`tools/oracle/render_oracle.py`, one string of 32 characters; not touched).

What was done (details, addresses and the checks are in `docs/decisions/source-scan.md`):

- `formats::tables::exe_news` (new): the whole weekly newspaper as one table of 170 strings, each an address in
  `selected executable` and a plain fallback; the exe text is accepted only when its `%` directives match the fallback's.
  `news.rs` and `news/headlines.rs` hold no newspaper text any more (all 42 remaining records, and the other format
  strings of the same pool, 0x7A2554..0x7A39E8, and the location formats and place names, 0x7B2938..0x7B3028).
  `SECTION_NAMES` / `PAPER_NAMES` keep their array use (`LIST[i]`, `.iter()`) as `static` lists that read the exe on
  first use; `default_headline` keeps its signature.
- `gang_ai_goals::GOAL_NAMES` (61 names): 57 read from the exe (they are the AI log's `"<name> | "` strings at
  0x7BA1AC..0x7BA56C, not help text; the scanner's help-file hits are common words), the 4 bracketed names of
  handlers without one stay (ours, not game text).
- `new_game::LeaderDetails::default()`: the three default name strings read from the exe (0x7A1268, 0x7A12A0,
  0x7A12D8).
- `fan_recruit`: `POOR_FRONTS` / `RICH_FRONTS` are rows of the install's economics table (`FrontList`), names read at
  run time; 1197 (business, land value) cases classify as before.

Checks (all counts, from the private safety net and the recorded oracles): the news net (112,075 lines: 17 saves x 16
papers, every tile's place and building phrases of every save hashed, every block kind of the location text x every tile
of a synthetic map, 670 synthetic scenario kinds on each of 6 saves) is **byte-identical** before and after (same file size
13,877,696 bytes, same hash); the news goldens re-recorded with `tools/pe_emu.py` are identical to the committed
the news golden file; new-game bytes of the 10 scenarios identical; whole-week comparison city save and tenth save, `end`
and `proc`: 0 differences in 0 fields (x4); tick comparison at N=1000 on the same two saves: 0 differences in 0 fields.
Not reached by any save or synthetic input (6 of the 170 strings, reviewed by eye): the victim roles for a
businessman / businesswoman / accountant / lawyer, and the two Lucky texts. The succession sub-headline and the
construction item, which the first net missed, were checked afterwards against the old literals.

### Kept, with the reason

- `crates/sim/src/new_game.rs` `SAVED_VERSION` (5 records): the version token `Game_save` writes into chunk 24; the
  original reads it back, so it is a file-format token (class B), not content.
- `crates/sim/src/gang_ai_goals.rs` lines of two 10-value strategy tables (2 records, small-integer runs that equal
  runs of two rules tables): class A in the earlier triage; not text, not copied rows.
- Texts of the building window and the message-log titles that are below the triage threshold (shorter than 24
  characters, or tooltip words) and still in `crates/sim/src/building_window.rs`, `building_window/text.rs` and
  `message_log.rs` (16 match records): not class C by the rule, not converted; the same exe table would take them
  (follow-up).
- `crates/sim/src/tick/gang_fight.rs:14` and `order_business.rs:572` (class D): the tick lane's files.

### Remediation step 2026-11-25, second pass (lane `source-scan`): a scan clean enough for the baseline commit

**Source edits.** The building window's lines and the message log's four list titles (49 strings) moved to the same exe
table (`formats::tables::exe_news`, 0x7BBCA4..0x7BC730 and 0x79B650..0x79B6C0; the exe's spacer byte and newline
bytes are accepted by the reader): a private net of 8,458 lines (30,000 sampled field sets, every distinct output,
the real window of every tile of every save, the confirmations) is byte-identical before and after. The City Plan's
three pick prompts moved there too. The two class D arrays in `crates/sim/src/tick/` (`gang_fight.rs:14`,
`order_business.rs:572`) are one table, the exe's 64 bytes at 0x79D538 (the order-fight table and the 32 bytes after
it): they are exe data, not rows of an install table (the longest run they share with any rules table is 12 of 32
values, zeros), so they are now read from the exe at run time (`ExeTexts::order_fight`, zeros without an install);
tick comparison at N=1000 on the city save and the tenth save: 0 differences in 0 fields, both. Wording of comments
and test inputs that equalled a corpus text was changed (about 25 places, `crates/*`, `tools/handlers2case.py`); the
descriptive comments of `Constants.xtx` that `crates/formats/src/tables/constants.rs` copied into doc comments (138)
were removed (address and file line stay).

**Scanner (`tools/source_text_scan.py`).** Three new classes are not counted as content candidates, and each count is
still printed: `plain token` (one word shorter than 16 characters; hex digits, a drawn pattern, a run of consecutive
letters, a screen size), `trivial run` (an integer run with at most two distinct values, one value in 70 % of it, or a
constant step), `reviewed` (a person read the match: `tools/source_scan_reviewed.tsv`, key = file and the first 12
hex digits of the sha1 of the literal, `*` = a whole file of keys; the file holds hashes and reasons, no matched
text; `--hash TEXT` prints a key). Names of the install's files and folders, and paths made of them, are engine
strings. Weakening: a single word of 8-15 characters or a sparse integer run that really is copied would no longer be
reported; the rules were chosen from the 1755 candidate records of the public tree before the change (343 of the
locations were one-word tokens, 43 integer arrays).

**Result on the public tree** (`python tools/make_public_tree.py <out> --tree . --tracked-or-untracked`): content
candidates 1755 records / 885 locations -> 381 records / 266 locations, **all in `crates/game/src` (37 files: 158
product strings, 108 in tests), the ui lane's code**. 238 records are reviewed (two whole files of keys: the constants
table and the order-type names in `crates/sim/src/orders.rs`, plus 18 single matches with a reason each).

**Not done.** The 266 locations in `crates/game/src`: UI labels, menu and card text and test expectations that equal
exe or tooltip text. They need the table mechanism above, a UI change per string and a UI check; the game crate was
being edited by the ui lane, so it was left alone.

