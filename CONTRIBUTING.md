# Contributing to OpenGOC

Thank you for helping. Bug reports and fixes are welcome.

## Reporting a problem

[Fill in the bug report form](https://github.com/OpenGOC/opengoc/issues/new/choose) with the OpenGOC version (`game.exe --version`), the steps to reproduce, and the exact error text. Do not attach the original game's files, extracted assets or tables, or saves.

## Sending a change

- By contributing you agree that your change is licensed under GPL-3.0-or-later, like the rest of the project.
- This repository is a published snapshot of the development tree, so a pull request cannot be merged here directly. Accepted changes are ported into the development tree with credit to you (a `Co-authored-by` line), and reach this repository in the next release. The pull request is closed with a pointer to that release.
- Keep the change small and focused, with a regression test. A test that needs the original game's files must be marked `#[ignore]` and read the install at run time (`OPENGOC_GAME_DIR`, `OPENGOC_GAME_EXE`). Never commit game files, extracted data, or values copied from them.
- Describe the original routine you matched by address and what you checked, not by quoting game text. Do not paste decompiled code: write the behaviour in your own words.
- Behaviour that matches the original belongs in the default (original) mode. A deliberate correction of an original bug needs a switch (`--keep-bug ID`) and an entry in `docs/BUGS.md`.
- AI-assisted changes are welcome. Say so in the pull request, review every line yourself, and follow the same rules (no game material, no decompiled code, no invented behaviour).
