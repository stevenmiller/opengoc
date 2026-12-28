# Developing OpenGOC

OpenGOC is a Rust reimplementation that loads game data at runtime. The original install and extracted game content are read-only and must not be added to Git. Keep private scan output, saves, and generated packages outside the worktree.

## Build and test

For performance comparisons, follow Measuring parity test performance. To help with the replacement art, see [the art pack guide](art-pack-guide.md).

From the repository root, with Rust and Cargo installed:

```powershell
cargo check --workspace --tests --release
cargo test --workspace --release
```

For tests that need the game install, set `OPENGOC_GAME_DIR` to a copy of an install you own. Do not include that path, game files, assets, or saves in commits or reports. Some private regression and screen-walk tools also require manifests and baselines that are not part of the public repository.

Before committing, run the repository checks relevant to the change:

```powershell
python tools/public_guard.py --all
python tools/check_docs.py
git diff --check
```

The public guard checks the export and scans for private or game-derived material. Do not add scan exceptions merely to silence a finding; review or rewrite the source. Preserve the original behavior unless a documented change explicitly calls for a fix.

## Project layout

- `crates/formats`: game data and save formats.
- `crates/sim`: deterministic game simulation.
- `crates/game`: game UI and runtime.
- `crates/launcher`: optional Windows launcher.
- `crates/editor` and `crates/editor_core`: map/scenario editor.
- `docs/formats/` and `docs/systems/`: implementation notes and specifications.
- `docs/parity.md` and `docs/status/`: parity results and lane status.

## Useful tools

- `tools/setup_game_dir.ps1` configures a local game-data path.
- `tools/week_regress.py` compares weekly simulation results with a private baseline.
- `tools/screen_walk.py` captures rendering checkpoints for comparison with a private baseline.
- `tools/release_check.ps1` runs release preparation checks. Generated package output must stay outside Git and test-only packages are not distributable.

Do not push or publish without explicit owner authorization. Distribution also requires owner/developer confirmation and legal review of the notices and third-party materials. A successful automated check does not satisfy those approvals.
