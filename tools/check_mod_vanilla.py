#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""The vanilla guarantee check (docs/mods-design.md section 8).

Runs one played week headless in three configurations and requires them identical:

  (a) the mod layer compiled out (no --features mods),
  (b) the layer built in with the empty `vanilla` profile,
  (c) the layer built in with every built-in mod enabled (minimap, unit info, economy, street zoom, Street camera,
      command palette, bottom HUD; none changes the simulation, so a played week is unchanged).

Compared, per played week: the week number, the save-file hash (the world dump), the tick
count and the final random seed. The seed is the Microsoft-CRT LCG state, which advances by
exactly one step per random draw from a fixed starting value, so two runs ending at the same
seed have made the same number and order of random draws. The wall-clock and cycle fields of
the printed line are deliberately not compared (they are timing noise).

The manager contract is also run on every invocation: `cargo test -p mods --test contract`.

The check does not touch the user's real configuration: (b) and (c) run with a fresh temp
profile directory behind OPEN_GOC_MODS_DIR / OPEN_GOC_MODS_PROFILE. The compiled-out build uses
`CARGO_TARGET_DIR`; the feature build uses its `-mods` sibling by default. Set
`OPEN_GOC_MODS_CHECK_MODS_TARGET_DIR` to choose the feature target explicitly.

Negative control (--negative): plays one week on two different saves in the same (compiled-out)
configuration and requires the comparison to differ. This proves the comparison is not vacuous:
a genuine world / random-draw difference is detected. (A literal mod cannot change the game's
random-draw count - mods never run during the sim tick loop and have no random access, which is
the property under test - so the negative control injects the difference at the harness level.)

Usage:
    python tools/check_mod_vanilla.py --game-dir <dir> --save <name> [--weeks N] [--dev]
    python tools/check_mod_vanilla.py --negative --game-dir <dir> --save <a> --save-b <b> [--weeks N] [--dev]

`--game-dir` may also come from $OPENGOC_GAME_DIR. `--save` names a save in the install's
Saved Games / Scenarios / Tutorials / Multiplayer Scenarios folders, or a path to a copied
save file (never the install's own file - pass a copy). Default is a release build.
"""

import argparse
import os
import re
import subprocess
import sys
import tempfile

GAME_PKG = "game"
MODS_PKG = "mods"
MODS_FEATURE = "mods"

# Deterministic fields of a `play-week <k>: week <w> hash <h> ticks <t> ... seed 0x<s>` line.
_LINE = re.compile(r"^play-week \d+: week (\d+) hash ([0-9a-f]+) ticks (\d+) .* seed (0x[0-9a-f]+)$")


def run(cmd, env=None):
    merged = dict(os.environ)
    if env:
        merged.update(env)
    print("+", " ".join(cmd), file=sys.stderr)
    return subprocess.run(cmd, env=merged, text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)


def require_ok(proc, step):
    if proc.returncode != 0:
        print(f"FAILED at {step}:\n{proc.stdout}\n{proc.stderr}", file=sys.stderr)
        sys.exit(proc.returncode or 1)


def play_week_rows(proc):
    """The deterministic (week, hash, ticks, seed) rows, one per played week."""
    rows = []
    for line in proc.stdout.splitlines():
        if line.startswith("play-week "):
            m = _LINE.match(line)
            if not m:
                print(f"unparsed play-week line: {line!r}", file=sys.stderr)
                sys.exit(4)
            rows.append((int(m.group(1)), m.group(2), int(m.group(3)), m.group(4)))
    return rows


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--game-dir", default=os.environ.get("OPENGOC_GAME_DIR"))
    ap.add_argument("--save", required=True)
    ap.add_argument("--weeks", type=int, default=1)
    ap.add_argument("--dev", action="store_true", help="dev profile instead of --release")
    ap.add_argument("--negative", action="store_true", help="negative control: two saves must differ")
    ap.add_argument("--save-b", default=None, help="second save for --negative")
    args = ap.parse_args()

    if not args.game_dir:
        print("need --game-dir or $OPENGOC_GAME_DIR", file=sys.stderr)
        sys.exit(2)

    cargo = os.environ.get("CARGO", "cargo")
    repo = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    # Keep the feature and standard artifacts separate. The standard target honors Cargo's normal
    # CARGO_TARGET_DIR; by default the feature target is its sibling with `-mods` appended. Both can be
    # redirected outside the repository for clean-room validation runs.
    target_standard = os.environ.get("CARGO_TARGET_DIR", os.path.join(repo, "target"))
    target_mods = os.environ.get("OPEN_GOC_MODS_CHECK_MODS_TARGET_DIR", target_standard + "-mods")
    profile = [] if args.dev else ["--release"]
    base = [cargo, "run", *profile, "-p", GAME_PKG]
    # `--play-weeks` is a sub-mode of the `--png` branch in `main`, so a dummy `--png` path is required to
    # enter it; the played-week branch returns before that file is written.
    png_out = os.path.join(tempfile.gettempdir(), "opengoc-mods-check.png")
    game_args = ["--", "--game-dir", args.game_dir, "--original-bugs", "--save", args.save, "--play-weeks", str(args.weeks), "--png", png_out]

    # The manager contract, on every invocation (builds only the mods crate; fast).
    contract = run([cargo, "test", "-p", MODS_PKG, "--test", "contract"])
    require_ok(contract, "manager contract test")

    if args.negative:
        if not args.save_b:
            print("--negative needs --save-b", file=sys.stderr)
            sys.exit(2)
        game_args_b = ["--", "--game-dir", args.game_dir, "--original-bugs", "--save", args.save_b, "--play-weeks", str(args.weeks), "--png", png_out]
        a = play_week_rows(run(base + game_args))
        b = play_week_rows(run(base + game_args_b))
        if a == b:
            print("NEGATIVE CONTROL FAILED: two different saves compared equal; the check is broken", file=sys.stderr)
            sys.exit(1)
        print(f"negative control OK: two saves differ ({len(a)} vs {len(b)} rows) - the comparison detects differences")
        print("  save A:", a)
        print("  save B:", b)
        return 0

    results = {}

    # (a) compiled out (normal target folder, incremental).
    proc = run(base + game_args)
    require_ok(proc, "(a) build/run compiled out")
    results["a"] = play_week_rows(proc)

    # (b) built in, empty vanilla profile (fresh temp dir, so the load falls back to vanilla).
    with tempfile.TemporaryDirectory(prefix="opengoc-mods-vanilla-") as td:
        menv = {"CARGO_TARGET_DIR": target_mods}
        benv = dict(menv, OPEN_GOC_MODS_DIR=td, OPEN_GOC_MODS_PROFILE="vanilla")
        proc = run(base + ["--features", MODS_FEATURE] + game_args, env=benv)
        require_ok(proc, "(b) build/run built in, empty vanilla")
        results["b"] = play_week_rows(proc)

        # (c) built in, every built-in mod enabled (including the bottom HUD). A played week makes no input
        # for them, so an unchanged week is the property under test.
        with open(os.path.join(td, "custom.toml"), "w", encoding="ascii") as f:
            f.write(
                '# mods profile "custom"\n\n[minimap]\nenabled = true\n\n[unitinfo]\nenabled = true\n'
                '\n[economy]\nenabled = true\n\n[streetzoom]\nenabled = true\n\n[streetcam]\nenabled = true\n'
                '\n[palette]\nenabled = true\n\n[bottomhud]\nenabled = true\n'
            )
        cenv = dict(menv, OPEN_GOC_MODS_DIR=td, OPEN_GOC_MODS_PROFILE="custom")
        proc = run(base + ["--features", MODS_FEATURE] + game_args, env=cenv)
        require_ok(proc, "(c) build/run built in, every built-in mod enabled")
        results["c"] = play_week_rows(proc)

    if not (results["a"] and results["b"] and results["c"]):
        print("no play-week lines produced; check --save / --game-dir", file=sys.stderr)
        sys.exit(3)

    if results["a"] == results["b"] == results["c"]:
        print(f"vanilla guarantee OK: {len(results['a'])} played week(s) identical across (a)/(b)/(c)")
        for row in results["a"]:
            print("  week %d hash %s ticks %d seed %s" % row)
        return 0

    print("MISMATCH:", file=sys.stderr)
    for key in ("a", "b", "c"):
        print(f"  ({key}):", results[key], file=sys.stderr)
    sys.exit(1)


if __name__ == "__main__":
    sys.exit(main())
