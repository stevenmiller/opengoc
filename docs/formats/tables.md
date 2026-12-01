# Game rules tables (`Data\*.txt` / `.xtx`, `Graphics\actions.txt`)

Status: **verified** for every table the exe loads — each loader was run in the p-code emulator (EmuCall, logs in
`the decoded output`, `emu_newgame.tsv`, `emu_constants.tsv`) and the Rust parsers in `formats::tables`
make the same reads at the same file offsets with the same values (test `tables::tests::reads_match_emulator_logs`).
Tokenizer and encryption: [xtx.md](xtx.md). Names for the loaders/globals: `re/names_tables.csv`.

Notation: `int` = `read_int` 0x701C60 (32-bit), `u8` = `read_byte` 0x701E00 (`read_int`, low byte stored),
`i16` = `read_short` 0x701DA0, `str` = `read_string` 0x701B70. `game` = the game object (0x86FC bytes, pointer in
`g_game` 0x7C0024, built by the constructor 0x650EE0). Offsets inside records are from the record start.

## Who loads what, when

| When | Function | Tables |
|------|----------|--------|
| Startup (0x72BA90) | `Constants_load` 0x72AED0 | Constants (a failure aborts startup) |
| Startup | `Game_ctor` 0x650EE0 (inline reads + helpers) | Business Suspicion, crime, graphics\actions, Hit Table + Damage Table (0x5A8200), Hoods, Character Generation (0x4F27D0) |
| Main menu (0x634B20) | 0x646FA0 only if `Data\Hall Of Fame.dat` is missing | DefaultHST → writes Hall Of Fame.dat |
| Main menu | 0x647C20, 0x648070, 0x648500 | Scenario, ScenarioMultiplayer, Tutorial |
| New game / new city (0x654C50, arg `Data\economics.txt`) | 0x437A50, 0x464A80, then 0x5330C0 | LastWeekReport, CART, economics + RunningCosts + Income Groups + Empty Land Cost + Market Share + Land Value Reductions + illegal economics + illegal profit (also `Data\street.ver/.hor`, see misc.md) |
| Loading a save (`Game_load` 0x450F80) | same economics loaders + 0x437A50 | the economy tables and LastWeekReport are **re-read from disk** on every load (they are not in the save) |

**Never loaded** (they appear only in the data-file checksum list `g_data_file_list` 0x79D928, which
`DataFiles_checksum` 0x5946E0 sums under a "Please wait" dialog and stores in the registry via 0x69E820; History is
not even there): `ReportMessages`, `ReportGroups`, `OrderFailed`, `Export Ratio`, `ProfitTableFactors`,
`Data\Names\Team Names`, `History`. The report texts are compiled into the exe instead (e.g. "I'm about to start
the %s order." at 0x79BAAC). No Rust parsers for these.

General quirks:
- Loaders AND the success flags of all reads and keep going after a failure; most callers ignore the result
  (Constants and the economy group are the exceptions: they show an error and stop).
- `read_int` zeroes its destination first, so a failed read leaves 0.
- Strings read straight into fixed buffers have no length check (sizes given below).
- Counts read with `read_byte` wrap at 256.

## Constants.txt — `Constants_load` 0x72AED0

138 `int`s, each into its own global (0x9026F0–0x902B54), in file order: line 4 (2000 civilians) → 0x902770 …
last (45, recruit test gang-size addition vs. highest skill) → 0x902AA8. The full list (field, global, line,
comment) is generated into `crates/formats/src/tables/constants.rs` (`Constants`, `GLOBALS`) and
`re/names_tables.csv` (`g_const_*`). Groups: city population (civilians, judges, attorneys, police, FBI), gang
start (hoods, explosives, businesses, vehicles, money), FEAR / HOSTILITY / SQUEAL range+base per person type
(owner, civilian, illegal person, hood, police, police chief, FBI, FBI head, attorney, judge, mayor, reporter,
religious leader), loyalty range/base, bribe base/multiplier tables, election, court case, gang splitting, order
timing, FBI suspicion of income, police allocation, recruit test.

## economics.txt — `Economics_load` 0x46E7D0 (this = game+0x998)

```
int total        -> +0x00; array of total × 0x84 allocated at +0x48 (no check that the groups fit)
int ngroups      -> local
ngroups × { int count; int id;            id 0..7, anything else: loader fails
            slot = id, except 3 <-> 4 swapped:  +0x04+4*slot = count, +0x24+4*slot = index of first record
            count × Business (reader 0x46DA80); record +0x4D = id }
```
The file numbers residential 3 / warehouse 4; the code's slots are the other way round.
Shipped: total 171 = 117 commercial + 33 industrial + 1 + 1 + 1 + 3 + 14 + 1.

Business record (0x84 bytes), in read order (column header of the file in brackets):

| Read | Dest | Column |
|------|------|--------|
| str | +0x00 char[32] | business type (pointers start at +0x20, so ≥ 32 chars would corrupt them) |
| u8 | +0x34 | Gp (profit group) |
| int ×4 | +0x58, +0x5C, +0x60, +0x64 | CC, CC Min, CC Max, **NP** — NP is overwritten with 0 at the end of the reader: never used |
| u8 ×4 | +0x35..+0x38 | RC (running cost group), LV Min, LV Max, Time |
| int | +0x68 | Ft Max |
| i16 | +0x3A | PR (protection) |
| u8 ×10 | +0x3C..+0x45 | CT, Pop, Prod, Type, Size, Clothes, IC, SV, IP, bref |
| int | +0x6C | Set up |
| u8 ×7 | +0x46..+0x4C | Union, mn Pl G, mx Pl G, mn Pl P, mx Pl P, FBI Grd, Capacit |
| u8 ×5 | +0x4E..+0x52 | Liquor, Stolen, C.feit, S.plier, Consumer |
| u8 ×2 | +0x80, +0x81 | Mn POut, Mx POut |
| str ×5 | new strings, pointers +0x20..+0x30 | An / The / At the / Of the / On the phrases |

Also `+0x64 = 0` at the end (see NP).

## RunningCosts.txt / Income Groups.txt / Empty Land Cost.txt — 0x46EA10 / 0x46EB10 / 0x46EC10

Same code, different fields of the economics object: `u8 columns` → +0x4C / +0x54 / +0x5C; then a 16-pointer
array at +0x50 / +0x58 / +0x60, each row `columns × i16`. **16 rows fixed** (land value / 16).
Shipped columns: 8 (running cost groups), 41 (income groups), 1.

## Market Share.txt — 0x46ED10

`u8 n` → +0x64; byte array of n at +0x68; n × { `int` number owned (read into a local, **ignored**), `u8`
factor → array[i] }. Shipped: 40 entries (100, 95, … 37).

## Land Value Reductions.txt — 0x46EDF0

5 × `u8` → +0x6D..+0x71: fires, bombs, kills, kidnaps, robberies (16 32 32 16 16).

## illegal economics.txt — 0x4FB6A0 (this = game+0xA2C)

**15 records, count fixed in code** (no count in the file), stride 0x84, reader 0x4FB0E0; the loader zeroes
record +0x6C after each one (the reader also does). Record:

| Read | Dest | Column |
|------|------|--------|
| str | +0x00 char[0x41] | type |
| u8 ×13 | +0x41..+0x4D | PG, CC Grp, RCG, Lvmin, Lvmax, Time, Content, Popul., IC, SV, Size, IP, bref |
| int | +0x68 | Set up |
| u8 ×7 | +0x4E..+0x54 | Union, Capacit, Liquor, Stolen, C.feit, S.plier, Consumer |
| str ×5 | pointers +0x70..+0x80 | a / The / At the / Of the / On the |

## illegal profit.txt — 0x4FB740 (same object)

`int rows` → +0x7BC (27), `int cols` → +0x7C0 (5), array rows×cols ints at +0x7C4. File row r, column c is
stored at `[c * rows + r]` (**transposed**). Row r = r+1 businesses of the type present; value = profit ratio×100.

## LastWeekReport.txt — 0x437A50

Object of 0x44C bytes (ctor 0x4372C0), pointer in `g_last_week_report` 0x7C0038 (a new one is allocated by
every new game / load). 13 × `str` into the temp buffer +0x32C, each copied to a new string, pointers at
+0x3F4 + 4i. Lines: the we-failed line … the lost-hoods line (`%s` = name).

## CART.txt — 0x464A80 (this = game+0x6F70)

```
int n -> +0x00; array of n × 0x14 at +0x04
n × { int id                       read into the loop counter's variable: ignored, file order is used
      u8 c0; c0 × Result -> list +0x04   (non-hit results from behind; count at +0)
      u8 c2; c2 × Result -> list +0x0C   (hit results from behind; count at +2)
      u8 c1; c1 × Result -> list +0x08   (non-hit results from front; count at +1)
      u8 c3; c3 × Result -> list +0x10   (hit results from front; count at +3) }
Result (4 bytes) = u8 id -> +0, u8 trigger frame -> +1, u8 wait time -> (local, ignored), u8 miss turns -> +2,
                   u8 damage -> +3
```
Shipped: 16 attack types.

## Business Suspicion.txt — inline in `Game_ctor` 0x650EE0

150 × 15 `u8` → game+0x25F8 (0x8CA bytes). Rows = commercial + industrial business types (117 + 33, order of
economics.txt), columns = the 15 illegal businesses.

## crime.txt — inline in `Game_ctor`, reader 0x4A5290

**61 records, count fixed in code**, at game+0x16F8 + 0x20·i:

| Read | Dest | Column |
|------|------|--------|
| int ×3 | +0x00, +0x04, +0x08 | order times (12000 = all week), manpower, max manpower |
| u8 ×6 | +0x0C, +0x0D, +0x0F, +0x10, +0x11, +0x1C | suspicion, sentence, investigation, risk (public), risk (private), AI priority |
| str ×2 | new strings, pointers +0x14, +0x18 | crime string, newspaper crime string ("0" = none) |

The last line (`fencing`) has an extra column, the handling-stolen-goods one, that is never read.

## graphics\actions.txt — 0x48A6B0 (this = game+0x1E98)

13 rows × 51 `i16` → this+4 (game+0x1E9C..0x23C7). Rows: standard, rifle, shotgun, violin & tommy, bbb, club, …,
knife, on fire; columns: walk, run, stand, flee, … (file header). Values are animation ids, -1 = none. The
`# name` at the end of each line is never reached by the reads.

## Hit Table.txt / Damage Table.txt — 0x5A8200 (this = game+0x11F4)

Each: `int n`, then n × { `int len`; len × `int` }. Hit: n → +0x04, lengths +0x08, row pointers +0x00;
damage: +0x0C, +0x14, +0x10. Shipped hit table: 9 weapons × 8 ranges. **Damage table says 8** but lists 9
weapons: the 9th (twin pistols) is never read.

## Hoods.txt — inline in `Game_ctor`, reader 0x6A23A0

`int n` → game+0x25E0 (40); array of n × 0x16 at game+0x25E4. Record, in read order:

| Read | Dest |
|------|------|
| u8 gender | +0x15 |
| u8 intelligence | +0x01 |
| u8 ×10 skills, file order Organisation, Business, Firearms, Fists, Knives, Arson, Explosives, Intimidation, Driving, Stealth | +0x0B, +0x05, +0x09, +0x03, +0x0A, +0x02, +0x07, +0x08, +0x04, +0x06 |
| u8 ×9 | +0x0C ethnic group, +0x0D first name, +0x0E second name, +0x0F nickname, +0x10 head, +0x11 hair, +0x12 eyes, +0x13 nose, +0x14 mouth |

The skill slots are `+0x02 + i` with i = 0 Arson, 1 Fists, 2 Driving, 3 Business, 4 Stealth, 5 Explosives,
6 Intimidation, 7 Firearms, 8 Knives, 9 Organisation — the same order as the UI (BUGS.md G1). This reader maps
the file's display-order rows to those slots explicitly, so predefined hoods are correct; the Character
Generation loader does not (G1).

## Character Generation.txt — `HoodGen_load` 0x4F27D0 (this = game+0x86EC)

`int n` → +0x04; old array freed; array n × 0x5C at +0x08; +0x00 = sum of weights. Record: `int` weight +0x00,
intelligence min +0x04, range +0x08; then 10 × (`int` min → +0x0C+4i, `int` range → +0x34+4i), row i → skill
slot i. Shipped store file: the community `.txt` (18 types), no `.xtx`.

## DefaultHST.txt — 0x646FA0

Called by the main menu (0x634B20) when `Data\Hall Of Fame.dat` cannot be opened; it builds that file and the
menu opens it again. `int n` (11); records are built in an **11-record stack buffer** (zeroed first; n > 11
overruns it). Per entry: `str` first → +0x14, `str` second → +0x22, `str` nick → +0x30 (char[14] each, no
check); `int` score +0x00, territory +0x04, manpower +0x08, money +0x0C, kills +0x10; then 7 `int`s packed:
gender → +0x40 bits 0–6, ethnic group → +0x41, head → +0x4C bits 0–5, hair 6–7, eyes 8–10, nose 11,
mouth 12–14. Constant fields: +0x40 |= 0x80, +0x42..+0x45 = 0, +0x48 = 30, +0x4C |= 0x8000, +0x50 = index,
+0x60 = 0, +0x64 = 1. Each 0x68-byte record is appended to a buffer (0x7012D0) that is written to
`Data\Hall Of Fame.dat` (0x7017F0, plain, not encrypted). The shipped Hall Of Fame.dat matches this byte for byte
(see misc.md for the record layout).

## Scenario.txt / ScenarioMultiplayer.txt / Tutorial.txt — 0x647C20 / 0x648070 / 0x648500

Three copies of the same code, called by the main menu. `int n`; per entry (12-byte node {title, description,
file} appended to a list in a menu object, `+0xF44`/`+0xF48`, owner TODO(verify)):
1. `str` title (copied).
2. `str` lines into a temporary list until a line **contains** `]` (anywhere).
3. Description = the lines joined: a leading `[` is dropped from each line; a line whose last char is `]` loses
   it and is appended as is; any other line is followed by one space (string at 0x7B8408). Buffer size is
   `Σ(len+1) − 2`, which fits exactly only when one line starts with `[`. Then every `~` becomes `\n`.
4. `str` file name (`Scene1.dat` …, `Tutorial1.dat` …).

Shipped: 10 scenarios, 10 multiplayer scenarios, 4 tutorials.

## How to re-check

```
the analysis runner -Proj 4 an analysis script 72aed0 <install> <decoded output> 0
the analysis runner -Proj 4 an analysis script 46e7d0 <install> <decoded output> 100 "s:Data\economics.txt"
   (same for 46ea10 46eb10 46ec10 46ed10 46edf0 with their file names; 4fb6a0 / 4fb740 with size 800;
    437a50 with 44c; 464a80 "s:Data\CART.txt"; 647c20 648070 648500 with 0; 646fa0 with stub 7017f0:4:1)
the analysis runner -Proj 4 an analysis script 650ee0 <install> <decoded output> 10000 i:1 76c000:0:0 6a0570:8:0 6af560:0:0
cargo test -p formats tables      # compares every read with these logs
```
