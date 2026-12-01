#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Render supported headless UI states and compare them with a private PNG baseline.

Usage: python tools/screen_walk.py --game-dir DIR --save NAME [--exe PATH]
       python tools/screen_walk.py --game-dir DIR --save NAME --record

Baseline and frame PNGs are kept outside the repository. The game install and save are read-only.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

try:
    from PIL import Image, ImageChops
except ImportError:
    raise SystemExit("screen_walk.py requires Pillow (python -m pip install Pillow)")

DEFAULT_BASELINE = Path.home() / "Documents" / "Project" / "opengoc-private" / "rust-work" / "render-baseline"
RESOLUTIONS = (
    ("640x480", "640"),
    ("800x600", "800"),
    ("1024x768", "1024"),
)
ORGANISER_PAGES = (
    "news" + "paper",
    "graphs",
    "options",
    "maps",
    "lieu" + "tenants",
    "lawyer",
    "account" + "ant",
    "resources",
    "gangs",
)


def pixel_hash(path: Path) -> str:
    with Image.open(path) as img:
        pixels = img.convert("RGBA")
        h = hashlib.sha256()
        h.update(f"{pixels.width}x{pixels.height}:RGBA\0".encode("ascii"))
        h.update(pixels.tobytes())
        return h.hexdigest()


def safe_name(text: str) -> str:
    return "".join(c if c.isalnum() or c in "-_" else "_" for c in text)


def write_diff(old_path: Path, new_path: Path, diff_path: Path) -> None:
    with Image.open(old_path) as old, Image.open(new_path) as new:
        if old.size != new.size:
            diff = Image.new("RGBA", new.size, (255, 0, 255, 255))
        else:
            diff = ImageChops.difference(old.convert("RGBA"), new.convert("RGBA"))
        diff.save(diff_path)


def discover_menu_pages(exe: Path, repo: Path, env: dict[str, str], temp_dir: Path) -> list[tuple[str, list[str]]]:
    """Walk menu buttons by reading their live hit rectangles; no UI coordinates are hard-coded."""
    pending = [""]
    visited_paths: set[str] = set()
    visited_pages: set[str] = set()
    results: list[tuple[str, list[str]]] = []
    while pending and len(visited_pages) < 40:
        clicks = pending.pop(0)
        if clicks in visited_paths:
            continue
        visited_paths.add(clicks)
        out = temp_dir / f"menu-probe-{len(visited_paths)}.png"
        cmd = [str(exe), "--original-bugs", "--menu-png", str(out), "--menu-rects"]
        if clicks:
            cmd += ["--menu-click", clicks]
        done = subprocess.run(cmd, cwd=repo, env=env, text=True, capture_output=True, check=False)
        if done.returncode or not out.is_file():
            continue
        text = done.stdout
        page_match = re.search(r"^page (.+)$", text, re.MULTILINE)
        if not page_match:
            continue
        page = page_match.group(1).strip()
        if page not in visited_pages:
            visited_pages.add(page)
            if clicks:
                label = safe_name(page).lower()
                results.append((f"menu-{label}", ["--menu-png", "--menu-click", clicks]))
            for rect in re.finditer(r"^rect (-?\d+) (-?\d+) (\d+) (\d+) button \w+", text, re.MULTILINE):
                x, y, w, h = map(int, rect.groups())
                path = f"{x + w // 2},{y + h // 2}"
                pending.append(f"{clicks};{path}" if clicks else path)
    return results


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--game-dir", required=True, type=Path)
    p.add_argument("--save", required=True, help="Installed save name, without copying it into this repository")
    p.add_argument("--exe", type=Path, default=Path("target/release/game.exe"))
    p.add_argument("--baseline", type=Path, default=DEFAULT_BASELINE)
    p.add_argument("--record", action="store_true", help="write/replace private PNG and hash baseline")
    p.add_argument("--menu-clicks", action="append", default=[], metavar="LABEL=CLICKS",
                   help="extra menu state; semicolon-separated frame-space click script, e.g. load=120,90")
    p.add_argument("--skip-menu", action="store_true")
    p.add_argument("--building", metavar="X,Y", help="also walk a building window at this tile; auto selectors are always included")
    p.add_argument("--popup", default="civ1", help="person popup selector (default: civ1)")
    p.add_argument("--ui-clicks", action="append", default=[], metavar="LABEL=CLICKS",
                   help="extra in-game state; semicolon-separated --click script, e.g. save=120,90")
    args = p.parse_args()

    repo = Path(__file__).resolve().parents[1]
    exe = args.exe if args.exe.is_absolute() else repo / args.exe
    if not exe.is_file():
        raise SystemExit(f"game executable not found: {exe}; build with cargo build --release -p game --bin game")
    if not args.game_dir.is_dir():
        raise SystemExit(f"game install not found: {args.game_dir}")
    baseline = args.baseline.resolve()
    if baseline == repo or repo in baseline.parents:
        raise SystemExit(f"baseline must be outside the repository: {baseline}")
    baseline.mkdir(parents=True, exist_ok=True)
    frames_dir = baseline / "frames"
    frames_dir.mkdir(exist_ok=True)
    run_dir = baseline / "current"
    run_dir.mkdir(exist_ok=True)

    # These are independent render invocations: no UI state leaks from one frame to another.
    frames: list[tuple[str, list[str]]] = []
    if not args.skip_menu:
        frames.append(("menu-main", ["--menu-png"]))
        frames.extend(discover_menu_pages(exe, repo, env={**os.environ, "OPENGOC_GAME_DIR": str(args.game_dir.resolve())}, temp_dir=run_dir))
        for entry in args.menu_clicks:
            label, sep, clicks = entry.partition("=")
            if not sep or not label or not clicks:
                raise SystemExit(f"invalid --menu-clicks value {entry!r}; expected LABEL=CLICKS")
            frames.append((f"menu-{safe_name(label)}", ["--menu-png", "--menu-click", clicks]))
    for res, res_arg in RESOLUTIONS:
        for page in ORGANISER_PAGES:
            frames.append((f"{res}-organiser-{page}", ["--save", args.save, "--res", res_arg,
                                                        "--organiser", page, "--png"]))
        frames.append((f"{res}-save-panel", ["--save", args.save, "--res", res_arg,
                                              "--organiser", "options", "--keys", "0x10053", "--png"]))
        frames.extend([
            (f"{res}-plan", ["--save", args.save, "--res", res_arg, "--png"]),
            (f"{res}-street", [
                "--save", args.save, "--res", res_arg,
                "--view", "street", "--png",
            ]),
            (f"{res}-popup", [
                "--save", args.save, "--res", res_arg,
                "--popup", args.popup, "--png",
            ]),
            (f"{res}-week-end", [
                "--save", args.save, "--res", res_arg,
                "--week-box", "--png",
            ]),
        ])
        for auto_kind in ("auto-controlled", "auto-plain"):
            frames.append((f"{res}-building-{auto_kind.removeprefix('auto-')}", ["--save", args.save,
                                                                                  "--res", res_arg, "--building", auto_kind, "--png"]))
        if args.building:
            frames.append((f"{res}-building-explicit-{safe_name(args.building)}", ["--save", args.save,
                                                                                    "--res", res_arg, "--building", args.building, "--png"]))
        for entry in args.ui_clicks:
            label, sep, clicks = entry.partition("=")
            if not sep or not label or not clicks:
                raise SystemExit(f"invalid --ui-clicks value {entry!r}; expected LABEL=CLICKS")
            frames.append((f"{res}-{safe_name(label)}", ["--save", args.save, "--res", res_arg,
                                                          "--organiser", "news" + "paper", "--click", clicks, "--png"]))

    records: dict[str, dict[str, str]] = {}
    env = os.environ.copy()
    env["OPENGOC_GAME_DIR"] = str(args.game_dir.resolve())
    for name, switches in frames:
        out = run_dir / f"{safe_name(name)}.png"
        if "--menu-png" in switches:
            at = switches.index("--menu-png")
            cmd = [str(exe), "--original-bugs", *switches[:at + 1], str(out), *switches[at + 1:]]
        else:
            # The baselines are parity/regression references: isolate the original rules explicitly rather than
            # letting a launcher's or future game's default bug-fix policy change the pictures.
            cmd = [str(exe), "--original-bugs", *switches, str(out)]
        # The menu path consumes its output immediately after --menu-png; game snapshots take it after --png.
        try:
            done = subprocess.run(cmd, cwd=repo, env=env, text=True, capture_output=True, check=False)
        except OSError as exc:
            raise SystemExit(f"could not launch {exe}: {exc}")
        if done.returncode or not out.is_file():
            detail = (done.stderr or done.stdout).strip()
            raise SystemExit(f"frame {name} failed (exit {done.returncode}): {detail}")
        records[name] = {"sha256": pixel_hash(out), "png": f"frames/{safe_name(name)}.png"}
        if args.record:
            (frames_dir / out.name).write_bytes(out.read_bytes())
        print(f"rendered {name}: {records[name]['sha256']}")

    manifest = baseline / "baseline.json"
    if args.record:
        manifest.write_text(json.dumps({"version": 1, "frames": records}, indent=2) + "\n", encoding="utf-8")
        print(f"recorded {len(records)} frame hashes and PNGs in {baseline}")
        return 0
    if not manifest.is_file():
        raise SystemExit(f"private baseline not found: {manifest}; run once with --record")
    old = json.loads(manifest.read_text(encoding="utf-8"))
    prior = old.get("frames", {})
    changed = 0
    for name, current in records.items():
        before = prior.get(name)
        if before and before.get("sha256") == current["sha256"]:
            continue
        changed += 1
        if before:
            old_png = baseline / before["png"]
            if old_png.is_file():
                write_diff(old_png, run_dir / f"{safe_name(name)}.png", baseline / f"diff-{safe_name(name)}.png")
        state = "new frame" if not before else "changed"
        print(f"{state}: {name} old={before.get('sha256') if before else '-'} new={current['sha256']} "
              f"diff={baseline / ('diff-' + safe_name(name) + '.png') if before else '-'}")
    missing = sorted(set(prior) - set(records))
    for name in missing:
        changed += 1
        print(f"missing frame: {name}")
    print(f"screen walk: {len(records)} frames, {changed} changed/missing")
    return 1 if changed else 0


if __name__ == "__main__":
    sys.exit(main())
