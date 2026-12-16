# Keep-out list and guard

This repo is private. It was imported with material derived from the original game; none of it may reach a public
repo, and none of it may be committed here either (so that a later public split starts from a clean history).

**What is kept out** (single source of truth: `KEEP_OUT` in `tools/public_guard.py`; `python tools/public_guard.py --list`):
the `re/` notes and logs; the test fixtures that hold per-tick state, census and chunk data from the original; the
generated `*_gold` tables and text includes; tools that drive the decompiler or oracles; agent hand-over notes with local
paths. Also blocked anywhere: game-data file types, numbered saves, files over 1 MB, disassembly-like and
table-dump-like text, secrets and local-machine paths.

**How it is enforced**
- `.gitignore` lists the same paths, so `git add` does not pick them up.
- `python tools/public_guard.py` checks what is staged; `--all` checks everything tracked; `--base REF` checks what a push
  would publish; `--text FILE|-` checks an issue, commit message or report.
- Hooks in `.githooks/` (enable once per clone: `git config core.hooksPath .githooks`): `pre-commit` runs the guard;
  `pre-push` also refuses any remote other than the private `opengoc` repo.

**Consequence the owner should know:** the tests need some of the kept-out files (the `*_gold` tables and
text are included by the test modules). They stay in the working folder only, so the tests that compare against them skip with a message on a fresh clone instead of failing (confirmed on a fresh clone
of `828c6a0`: build and `cargo test` pass, with and without an install; `docs/status/fresh-clone.md` lists exactly which
tests skip). Nothing has been moved or deleted.
