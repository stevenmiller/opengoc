# Release checklist: from this private repository to a clean public one

Status: working document for the release lane. The source repository is private and retains keep-out material (see
`docs/keep-out.md`). GPL-3.0-or-later is recorded in the tree, but the developer's written confirmation, permission
record and legal review remain open; the previous author's permission is informal.

**Nothing in this file makes anything public.** Every step marked OWNER needs the owner; the PM and agents prepare,
measure and record. The word *ready* below has one meaning: every gate in section 1 passes on a candidate tree built
by `tools/make_public_tree.py`, on the date and with the command written next to it. A green build is not a licence,
and a clean scan is not a legal review.

## Local release check (one command)

From the repository root, on Windows with Python 3, Rust/Cargo and PowerShell installed, run:

```powershell
powershell -ExecutionPolicy Bypass -File tools/release_check.ps1 `
  -GameDir "<path to your own game install>" `
  -Out "<new export folder outside this repository>" `
  -PrivateNames "<optional private name list outside this repository>"
```

Add `-CleanExport` to also test what a fresh clone sees: the script exports `HEAD` with `git archive` into a
temporary folder (none of the gitignored private fixtures are in it) and runs `cargo test --release --workspace
--no-fail-fast` there with `OPENGOC_GAME_DIR` pointing at the install. That tree carries no private game data, so its
goldens are empty stubs and the data-dependent tests print "skipped: ..." and pass; it must report 0 failed. The
step roughly doubles the run time (a full workspace build in the temporary folder) and is off by default.

Omit `-PrivateNames` if no private list is available; that means private-name coverage is incomplete, not that the
list-based check passed. The script requires a usable install for the source-text scan. It runs, in order: the public
guard on the working tree, the public-export dry run (including strict/quoted source scans and documentation checks),
the SPDX header check, then `tools/check_public_tree.ps1` on the exported candidate. The latter builds the game and
launcher variants and runs the tests designated as not needing game files with `OPENGOC_GAME_DIR` unset. Finally, it
stages both plain and mods-enabled test-only player packages under the temporary run folder and runs the launcher
self-test, mod-support probes, and non-interactive missing-install check. The two test package folders are only for
local validation and must not be distributed; `-TestOnly` always substitutes a conspicuous placeholder NOTICE,
even when the root NOTICE exists.
The export is written to `-Out`; build/test logs, report, and test packages are under a newly created system temporary
folder. Keep these outputs outside the repository and treat scan output as private. The script does not commit, push, configure a
remote, or publish anything. Any failing gate exits 1 and prints the output location; exit 0 means these local
automated checks passed only, not that owner/legal gates are closed. Re-run `python tools/public_guard.py --all`
before each commit as required by the project rules.

Measured 2026-11-28 on the updated candidate: the command exited 0. The export contained 870 files; public guard,
docs and SPDX checks were clean; the strict scan had 0 unreviewed candidates and the quoted-text report had 0
unreviewed spans. All three clean builds passed (143 s, 127 s and 4 s); no-game-data tests reported 305 passed,
0 failed and 8 ignored. Both test-only package variants passed launcher self-test, support probes and missing-install
checks; each used the conspicuous placeholder NOTICE. Separately, a versioned non-`-TestOnly` ZIP was built from the
public export, extracted and passed the launcher self-test, plain/mods support probes and missing-install exit-code
check. The ZIP and test outputs stayed outside the repository and were not distributed. No private-name list was
supplied, so private-name coverage was not tested. The clean-machine interactive launcher check remains outstanding.

## Player package layout

First run `python tools/make_launcher_art.py --blender <blender 5.2>` (about ten minutes) in the checkout you release
from. It leaves the launcher's two desk pictures in `target/launcher-art/`, and the launcher build embeds them. They
are not committed. Without them the scripts warn, and the launcher shows a plain drawn desk.

Then run `python tools/make_black_book_art.py --blender <blender 5.2>` (about a minute). It leaves the Little Black
Book's pencil sketches in `target/black-book-art/`, and the game build embeds them. They are not committed either.
Without them the package script warns, and the book has no drawings.

`tools/make_player_package.ps1 -Out <new folder outside every Git worktree>` builds and stages a minimal Windows
player folder without copying from the player's install. It copies only an allowlisted set:

```text
game.exe                 plain build
launcher.exe             optional Windows launcher (included in this package)
OpenGOC Mods.exe         only with -IncludeMods (left out of releases from 0.2.15)
mods/game.exe            only with -IncludeMods; select it in the launcher's Game program field
README.md
QUICKSTART.txt
LICENSE
AUTHORS.md
NOTICE
LICENSES/MIT-original-source.txt
LICENSES/OFL-1.1-fonts.txt
LICENSES/BSD-3-Clause-crypto.txt
```

The script builds the plain game and launcher, optionally builds the mod-enabled game into a separate target folder,
and tests the staged folder before moving it to `-Out`. It checks `launcher.exe --self-test` (exit 0 and `self-test:
ok`), `game.exe --mods-supported` (exit 0 and `mods-supported: no`), and, when included,
`mods/game.exe --mods-supported` (exit 0 and `mods-supported: yes`). It then starts the plain game with a unique
nonexistent path with `--game-dir` and `--no-message-box`; the flag keeps this automated probe non-interactive.
Packaging passes only if the friendly missing-install diagnostic is printed and the game exits 1. The final folder
is checked against the file allowlist, so no game data is copied. All generated files and build targets stay outside
the source tree except the normal ignored Cargo target folders.

The root `NOTICE` and `THIRD_PARTY.md` are present, but owner/developer confirmation and legal review remain open.
A normal package run requires a present, non-draft root `NOTICE`; the tool cannot establish that it has received
owner or legal approval. It never substitutes the draft in `docs/release/`. `-TestOnly` is solely for local validation:
it always writes a conspicuous placeholder NOTICE in the temporary package, runs the same clean-folder tests, and
warns that the output must not be distributed. Do not use that mode for a release. Example local validation:

```powershell
powershell -ExecutionPolicy Bypass -File tools/make_player_package.ps1 `
  -Out (Join-Path $env:TEMP 'opengoc-player-package-test') -IncludeMods -TestOnly
```

Measured 2026-11-27: the launcher self-test exited 0; the plain and mods probes exited 0 and returned `no` / `yes`;
the missing-install case printed the expected diagnostic and exited 1. Both plain-only and optional-mod package layouts
were tested. The test folders are outside the repository and carry a test-only NOTICE, not an approved player package.

## One-command release preparation

`tools/release_publish.ps1` prepares a public-tree commit, version tag and a player ZIP in a new system temporary
folder. `-Version` must match `[workspace.package].version` in `Cargo.toml`; do not include the leading `v`. Run it
from a clean `main` checkout on Windows; the source tree itself is not modified. It requires the player's own
install for the strict scan (`-GameDir` or `OPENGOC_GAME_DIR`) and a release URL from `-ReleaseRepo` or
`git config opengoc.releaseremote`. It also requires `git config opengoc.privateremote` so it can refuse the current
`origin` and any target containing the configured private repository name. The optional `-PrivateNames` list must
remain outside the repository.

```powershell
powershell -ExecutionPolicy Bypass -File tools/release_publish.ps1 `
  -Version 0.1.0 -GameDir "<path to your own game install>"
```

The default is a dry run: it requires all public-tree/source gates to exit 0, builds the real allowlisted player
package with vanilla and mods-enabled programs, zips it outside every Git worktree, and creates a neutral-identity
commit/tag in a temporary clone of the release repository. It does not push or create a GitHub release. Only `-Push`
pushes the release branch and tag (non-force, atomic) to the validated target; `-Draft` requires `-Push` and asks
`gh` to attach the ZIP to a **draft** release. The script never changes repository visibility and never creates a
non-draft GitHub release. `-SimulatePushDraft -FakeGhPath <test command>` is a test-only seam: it skips the push,
accepts a local bare repo only for simulation, and can invoke only the supplied fake GH command. Run
`tools/test_release_publish.ps1 -GameDir "<path to your own game install>"` to exercise the whole flow in a temporary
public-source checkout and local bare repo; it verifies the bare refs remain unchanged and the fake GH receives the
draft arguments. This test uses no network. The `-SimulatePushDraft` mode supplies a successful PSCustomObject push result without
running `git push`, then sends draft arguments only to the supplied fake command. This catches the regression where
`$push` (case-insensitive with the `[switch]$Push` parameter) was assigned that result after the actual push, causing
PowerShell's SwitchParameter conversion error. The result now uses `$pushResult`, with a type guard, and the test
asserts the local bare branch/tag remain unchanged. Measured 2026-11-28: the test passed end to end (871-file public
candidate; package and extracted ZIP checks passed; fake GH received the draft command; no network or push). Do not
treat a successful dry run as closing the owner, developer or legal gates. The repo's visibility remains an owner
decision.

## Sounds page for each release and test build

Every release (and every private test build) gets a fresh page that lists every sound the game plays with the
sound pack that ships with it, so a player's "what was that noise?" can be answered by listening. After the pack is
built (`tools/make_art_pack.py ... --sound`), run:

```sh
python tools/sound_catalog.py <pack folder> <build folder>/sounds --install "<path to your own game install>"
```

It writes `sounds/index.html` and `sounds/media/`: one row per sound (every slot of the street bank, the interface
and loading sounds, the music, the voices), with a player for the pack's own sound, the file or slot, what plays it
and where (from the sound inventory and the code), the pack's source and licence (from
`tools/sound_samples/third_party/ATTRIBUTION.md` and the pack manifest) and which sounds still use the original
game's recording (the pack has no file there). Nothing from the install is copied: the install is only asked which
files exist. The page holds the pack's sounds, so it goes with the build, never into the repository. Add one line
about it to the build's README. `python -m unittest test_sound_catalog` (from `tools/`) checks the tool.

## 1. The gates (all must pass before anything is published)

| Gate | What passes | Checked by |
|---|---|---|
| G1 licence (GPL-3.0-or-later chosen 2026-11-25; LICENSE and Cargo.toml in place; the licensor name needs the developer's written confirmation) | A `LICENSE` file exists at the root, names the licensor, and the SPDX identifier matches every `Cargo.toml` | OWNER (chooses), PM (wires it in) |
| G2 developer's answers | Written answers to `docs/developer-questions.md` kept privately; `docs/permission-record.md` filled in | OWNER (asks, keeps evidence) |
| G3 legal review | A lawyer has read the licence claim, the NOTICE and the THIRD_PARTY file | OWNER |
| G4 content guard | `python tools/public_guard.py --all` prints OK on the tree that is published, `tools/make_public_tree.py` reports 0 guard problems and 0 unreviewed quoted spans (its bit 32), and every supported source file in the export has an SPDX header (bit 64) | agent |
| G5 source text scan | `tools/source_text_scan.py` against the owner's install reports **zero class C and zero class D** locations (the classes of `docs/source-scan.md`); its raw "content candidate" count is not the gate | PM (triage) + agent (scan) |
| G6 docs review | Every file in `docs/release/docs-review.md` is rewritten or excluded; `python tools/docs_privacy_scan.py <candidate> --private-names <file outside the repo>` reports **0 findings**; no private path, saved-game name, previous author's name or work-log chatter is published | PM + the lane that owns the doc |
| G7 build | `tools/check_public_tree.ps1 -Tree <candidate>` builds `-p game` (and `--features mods`) from an empty target folder; **passes on 2026-11-25** | agent |
| G8 tests without game data | The same script runs the formats, platform, mods, realmap and editor_core tests with `OPENGOC_GAME_DIR` unset; **213 passed, 0 failed, 8 ignored on 2026-11-25**; the install-needing ones skip | agent |
| G9 history | The public repository has a fresh history with no blob that ever held keep-out material (section 6) | OWNER approves, agent does it |
| G10 naming and credits | Project name, window title, registry key, author credit and the Fan Edition decision are written down (section 7) | OWNER |
| G11 final read | The candidate tree is read end to end once, by a person, on the day | OWNER or PM |

## 2. Steps in order

### Step 1: licence and notices (OWNER first, then PM)
1. OWNER: choose the licence. Do not let an agent pick one. The tree says `license = "MIT"` in the workspace
   `Cargo.toml` (9 packages inherit it) but **no licensor is named anywhere**; see `docs/release/licence-claims.md`.
   Two questions the choice answers: whose copyright the `LICENSE` names, and whether the given code may be
   relicensed at all (the previous author's informal answer does not say; `docs/developer-questions.md` asks).
2. OWNER: fill `docs/permission-record.md` (date, platform, paraphrase, where the evidence is kept) — privately,
   never in the repository.
3. PM: create `LICENSE` with the licensor line the owner gives; update `Cargo.toml` `[workspace.package] license`
   (and every `license.workspace = true` stays as it is) and `README-SOURCE.txt`'s licence line. Keep
   `LICENSES/MIT-original-source.txt` in the export and carry its MIT notice into the final `NOTICE`, as described
   in `docs/release/NOTICE.draft`; GPL SPDX headers do not replace that notice for original-source parts.
4. PM: turn `docs/release/NOTICE.draft` into the root `NOTICE` and `docs/release/THIRD_PARTY.draft.md` into
   `THIRD_PARTY.md`. Both drafts already say: unofficial, not affiliated with the rights holders of the original
   game, needs the player's own files, no logos and no box art.

### Blockers the tools found (2026-11-25)

1. ~~**The candidate tree does not build.**~~ **Fixed by this lane on 2026-11-25.** `cargo build --release -p game`
   in a public tree used to stop at `couldn't find file crates/sim/tests/reload_check/mod.rs`
   (`crates/game/src/playscript.rs:43`, a `#[path]` module the `reload` play-script command needs). The check's code
   now lives in `crates/game/src/reload_check.rs` (same code, the prose re-written without saved-game names or run
   notes) and playscript.rs declares it with `#[path]`. Proof: `tools/check_public_tree.ps1` builds the candidate
   tree and its no-game-data test packages pass; the `reload` command still prints `reload ok` on a save.
2. **The docs were not ready.** Fixed for the public set by the allowlist: 89 `docs/**.md` files are published (the
   formats specs, the descriptive system docs and the measurement/reference/release docs), 113 stay private
   (`docs/release/docs-review.md`). Three allowlisted docs written by other lanes today are left for their lane.

### Step 2: publish a curated docs set (PM, agents of the doc-owning lanes)
1. The public documentation is the allowlist `docs/release/public-docs.txt`; `tools/make_public_tree.py` drops every
   other `docs/**.md` file. To publish another doc, clean it first and add its path to the list.
2. Rules for a rewrite are the project's own: machine paths become `<install>` / `<work folder>`, saved-game names
   become "save A", "save B", references to `re/` notes or analysis folders become plain wording, gold file names
   become "the recorded output". Iteration ids ("run 73") are allowed: they are ids, and the text rule is counts,
   ids and addresses only.
3. Do not rewrite files of a lane you do not own; hand the list to that lane and leave the doc out until it is done
   (today: `docs/exactness-scoreboard.md`, `docs/mods-design.md`, `docs/ui-parity.md`).
4. Root texts: `README.md` is the public one (rewritten on 2026-11-25), `RELEASE_NOTES.md` is cleaned, and
   `README-SOURCE.txt` is not published (the tree builder drops it).
5. `docs/keep-out.md` and `tools/public_guard.py` stay: they are the mechanism and they describe policy, not data.
6. Measure: `python tools/docs_privacy_scan.py <candidate> --private-names <file outside the repo>`. It counts
   machine paths, keep-out references, hand-over notes and save-name shapes per file and never prints the matched
   line; the private list adds names that must not be published (the developer's saves, the previous author's name).
   0 findings is the mechanical half of gate G6; a person still reads the tree (G11).

### Step 3: build and scan the candidate tree (agent)
```powershell
# from the repository root; the output folder must be empty/absent and outside every git work tree
python tools/make_public_tree.py <candidate> --tree . --tracked-or-untracked --game-dir "<install>" `
    --private-names <file outside the repo> --report <log>
# after the baseline commit, the same from the commit itself:
python tools/make_public_tree.py <candidate> --game-dir "<install>" --report <log>
```
What the tool does (details in its docstring): `git archive` of HEAD (or the working tree's tracked plus untracked,
non-ignored files), drops every keep-out path, every game-data file type, every numbered-save name and the whole
`docs/release/` working folder (its final documents are created at the repository root), writes the rest into
`<candidate>`, adds SPDX headers to supported source files there, checks those headers, then runs the guard rules,
the docs check and the source text scan over the written tree. Headering never touches the development checkout.
Exit code
0 is the only "ready" outcome; 1 = guard problem, 2 = refused folder, 4 = the strict scan found content candidates,
8 = a scan could not run, 16 = the docs check found text that must not go public, 32 = a sentence of the original is
quoted inside a longer comment or doc line and no line in `tools/source_scan_reviewed.tsv` covers it (the quoted-text
report, which the whole-item scan cannot see). Its own unit tests: `python tools/test_make_public_tree.py` and
`python tools/test_source_text_scan.py`; the docs check has its own: `python tools/test_docs_privacy_scan.py`.

In the working-tree mode the keep-out filter usually drops **nothing** today, because `.gitignore` already hides the
keep-out paths from `git ls-files --others`; the drop rules still matter for the HEAD mode and for the day a
keep-out file is tracked (the unit tests cover each rule).

Then the scan itself, for the record (the same command the tool runs internally):
```powershell
# OPENGOC_GAME_DIR and both output variables point at the install (read-only) and a private path outside the repo
python tools/source_text_scan.py --game-dir $env:OPENGOC_GAME_DIR --private-out $env:SOURCE_SCAN_OUT
```
G5 is met only when the triage of the matches leaves **0 class C and 0 class D**; the last recorded triage
(`docs/source-scan.md`) left 87 C and 2 D, all in `crates/sim`.

And the guard:
```powershell
python tools/public_guard.py --all
```

### Step 4: build and test the candidate tree (agent)
```powershell
powershell -ExecutionPolicy Bypass -File tools/check_public_tree.ps1 -Tree <candidate>
```
It copies the tree to a work folder, uses its own `CARGO_TARGET_DIR` (the one deliberate exception to the shared
target folder: a release candidate must compile from nothing but published files), removes `OPENGOC_GAME_DIR` from the
environment, builds `--release -p game` and then with `--features mods`, runs the no-game-data test packages, prints
counts and exits 1 on any failure. What each test package needs, and which ones cannot even compile without the
kept-out fixtures, is in `docs/release/test-inputs.md`. The script's refusals have their own fast test:
`powershell -ExecutionPolicy Bypass -File tools/test_check_public_tree.ps1` (6 cases, no build).

### Step 5: history (OWNER approves, agent executes)
Never publish this repository's history. One earlier commit (`473920d`) is recorded as having carried eight class-C
locations and was later fixed forward, so its blobs remain in history; and the import's provenance is not settled.
Default plan (lowest risk): a **new, empty repository** with **one commit** whose tree is exactly the candidate tree,
with a commit message checked by `python tools/public_guard.py --text`. Optional plan: a filtered clone
(`git filter-repo --path ...` for the same file list) when the owner wants history; it needs every commit message and
blob reviewed, a `git filter-repo` install, and an explicit owner decision. In both plans this repository stays
private: it is not pushed anywhere and its setting is not changed.

### Step 6: publish (OWNER)
Only after G1-G11. Order: create the empty public repository (owner's account) → push the one-commit history → add
the topics/description and the release notes → tag the version → attach the packaged player build if the owner
wants one (the package must not contain the original game's files; check with the same guard). Then, and only then,
the owner may consider making this private repository's content final; nothing here makes it public.

The tool `tools/make_public_repo.ps1` executes the one-commit plan: it copies the candidate tree into the empty
folder, runs `git init` and `git add -A` there, makes the single commit with the identity **given on the command
line** (never the owner's or an agent's default; the two parameters are required), and then checks the new
repository and prints one row per gate:

```powershell
# 1. build the candidate tree (working-tree mode; the folder must be empty and outside every repository)
python tools/make_public_tree.py <candidate> --tree . --tracked-or-untracked `
    --game-dir "<install>" --private-names <file outside the repo> --report <log>
# 2. one commit with a neutral identity, then the gates on the new repository
powershell -ExecutionPolicy Bypass -File tools/make_public_repo.ps1 `
    -Source <candidate> -Out <work folder> `
    -AuthorName "<neutral name>" -AuthorEmail "<neutral address>" `
    -GameDir "<install>" -PrivateOut <folder outside both trees>
```

The table it prints uses the same exit-bit scheme as the tree builder; its own bits are 1 the public guard over every
tracked file (`--all`), 4 the strict source text scan, 8 a scan that could not run (no install, or `-SkipBuild` for
the build row), 16 the docs privacy scan, 32 the quoted-text report and 64 the build and the no-game-data tests
(`tools/check_public_tree.ps1 -Tree <work folder>`). It checks afterwards that the repository has exactly one commit
and no remote, and it refuses (exit 1) when any gate failed unless `-Force` is given; a failing run leaves the
repository in place for inspection. Nothing is pushed: this repository's `pre-push` hook refuses any remote other than
the private one, and the new folder has no remote at all; the owner adds the public URL and pushes from that folder
only. `tools/test_make_public_tree.py` covers the builder and the tool's gate bits with mocked gates; there is no
test for the copy-and-commit part beyond the end-to-end run recorded below.
```powershell
# 3. owner: create the empty public repository, then push from the NEW folder only
cd <work folder>; git remote add origin <public url>; git push -u origin main
```

This repository's `pre-push` hook refuses any remote other than the private one, so a push from here cannot publish
anything by accident; it checks every changed file's content at each commit in the supplied push range, including
intermediate commits that a checkout-only check would miss. Dry-run the guard without pushing by running
`python tools/public_guard.py --range <remote-sha> <local-sha>` (or `--range-all <local-sha>` for a new remote ref);
the hook itself can be exercised with a pre-push stdin row piped to `.githooks/pre-push` and the private remote URL.
The new folder has no hook unless the owner copies `.githooks` there (recommended: run
`python tools/public_guard.py --all` there, as above, before the push).

## 3. NOTICE, THIRD_PARTY, README (who, what)
- `NOTICE`: unofficial, not affiliated with the rights holders of the original game; the player needs their own
  installed copy; no logos, no box art, no extracted art or sound in the repository. Draft: `docs/release/NOTICE.draft`.
- `THIRD_PARTY.md`: every third-party data source and its licence. Today the only one is OpenStreetMap / ODbL for the
  `realmap` crate (`crates/realmap`), whose preview picture carries the credit line; the crate has no external
  dependencies and the repository holds no real map data, only a hand-made synthetic fixture
  (`crates/realmap/tests/fixtures/synthetic_city.json`). Draft: `docs/release/THIRD_PARTY.draft.md`.
- Root `README.md` is the player quick start: using an existing install, selecting it, launcher and mods, saves,
  command-line options, missing-install behavior, troubleshooting, and a player-level summary of known issues.

## 4. Who does what

| Step | OWNER | PM | agent |
|---|---|---|---|
| Licence choice, licensor name, permission evidence | yes | records it | wires `LICENSE`/`Cargo.toml` |
| Developer's written answers | yes (sends, keeps) | drafts (done) | - |
| Lawyer | yes | - | - |
| Docs review and rewrite | - | hands out | rewrites its own lane's docs |
| Candidate tree + scans | - | reads the counts | builds, runs, fixes the tooling |
| Build and test of the candidate | - | checks counts | runs and fixes |
| History rewrite / fresh repository | approves | checks | executes, never pushes this repo |
| Public repository, description, release | yes | - | - |

## 5. What is still open today (measured 2026-11-25)

| Item | State |
|---|---|
| Guard on the current index | `python tools/public_guard.py --all`: OK (the index is shared with other lanes, so re-run rather than quote a count) |
| Candidate tree from the working tree | `tools/make_public_tree.py --tree . --tracked-or-untracked --game-dir "<install>" --private-names <private file>`: 907 files read, 794 written, 113 dropped (104 docs not on the allowlist, 8 release working files, 1 source note), 14.3 MB; guard OK |
| Docs check on that candidate tree | 3 files with findings (7 lines): `docs/exactness-scoreboard.md` 4, `docs/mods-design.md` 2, `docs/ui-parity.md` 1 (all written by other lanes today; recorded in `docs/release/docs-review.md`). The allowlisted docs this lane may edit report 0 findings after 63 files / 158 lines were cleaned |
| Source text scan | 755 files scanned: 2,354 records (1,959 content candidates, 395 engine strings), 1,218 unique locations; gate G5 is **not** met (see `docs/source-scan.md` for the triage) |
| Full candidate run | **exit 20** = scan 4 + docs 16 (guard clear, build now fine); not releasable |
| Build and no-game-data tests | **pass**: `tools/check_public_tree.ps1` builds `--release -p game` (198 s) and `--features mods` (88 s); 213 passed, 0 failed, 8 ignored; the `reload` play-script command was run on a save |
| Docs review | 88 published docs (allowlist), 104 excluded, 3 left to their lanes (`docs/release/docs-review.md`) |
| Licence | not chosen; no `LICENSE`; no licensor named (`Cargo.toml` says MIT for 9 packages) |
| Developer's written answers | not received; questions drafted |
| History | not rewritten; one commit known to carry class-C blobs |
