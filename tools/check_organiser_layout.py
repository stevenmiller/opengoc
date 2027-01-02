# SPDX-License-Identifier: GPL-3.0-or-later
"""Audit the independent organiser against a read-only overlay with a copied save.

Run with --game EXE --pack INDEPENDENT --overlay ART --install DIR --save FILE --out DIR.
Use a save with staff and candidates. Unavailable controls are reported as skips.
Position differences are review items: the independent paper can have different
dimensions. Use --strict to fail on review items as well as geometry errors.
"""
import argparse
from collections import defaultdict
import os
from pathlib import Path
import re
import struct
import subprocess

import pack_layout as layout


PAGES = "lieutenants recruit accountant lawyer gangs resources newspaper graphs maps options".split()
(LIEUTENANTS, RECRUIT, ACCOUNTANT, LAWYER, GANGS, RESOURCES,
 NEWSPAPER, GRAPHS, MAPS, OPTIONS) = PAGES


def views():
    for page in PAGES:
        yield page, ()
    for page, group, count in (
            (LIEUTENANTS, "Rep(Tab", 6), (ACCOUNTANT, "Clip(AccTab", 5),
            (LAWYER, "Law(Tab", 6), (GANGS, "GangTab", 5), (GANGS, "Informer", 3),
            (RECRUIT, "RecCat", 3), (NEWSPAPER, "Pg(Section", 7),
            (GRAPHS, "Pg(GraphCat", 7), (MAPS, "Pg(MapOverlay", 10)):
        for i in range(count):
            yield page, (f"{group}({i})",)
    for panel in ("Save", "Load", "Volume", "Cd", "Info", "Screen", "Quit"):
        yield OPTIONS, (f"OptPanel({panel})",)
    for page, prefix in ((LAWYER, "Law"), (LIEUTENANTS, "Rep")):
        for i in range(4):
            yield page, (prefix+"(Orders", f"{prefix}(Cat({i})")
    for i in range(3):
        yield LIEUTENANTS, (f"Mode({i})",)
    yield RECRUIT, ("candidate",)
    yield ACCOUNTANT, ("Acc(CloseTab)",)
    for i in range(11):
        yield GANGS, (f"GangSkill({i})",)
    yield RESOURCES, ("Mode(1)", "Market(true)", "Res(Pick(")
    yield ACCOUNTANT, ("Clip(AccTab(0)", "Acc(CloseTab)")


def script(width, book):
    # The buttons step forces a render and then enumerates the actual hit
    # records. Keep a separate section for each view, even for disabled tabs.
    lines, sections = [], {}
    for page, actions in views():
        lines.append("org " + page)
        for action in actions:
            if action == "candidate":
                # The first Person button belongs to the squad on the left.
                shift = layout.STRIDE if width == 640 else 0
                offset = len(layout.MAGIC) + layout.RECRUIT + 0x12 - layout.BASE - shift
                x, y = struct.unpack_from("<hh", book, offset)
                dx, dy = (112, 84) if width == 1024 else (0, 0)
                lines.append(f"click {x+dx+24},{y+dy+24}")
            else:
                lines.append("press " + action)
        lines.append("buttons")
        sections[len(lines)] = "/".join((page, *actions))
    return "\n".join(lines)+"\n", sections


def parse(log, sections):
    controls = defaultdict(dict)
    issues = set()
    boxes = {}
    sprites = defaultdict(set)
    missing = []
    checked = 0
    view = None
    for line in log.splitlines():
        step = re.match(r"\[(\d+)\] (\w+)", line)
        if step:
            view = sections.get(int(step[1]))
            boxes.clear()
            if view:
                controls[view] = {}
            continue
        if "(no button " in line:
            missing.append(line.strip())
        if not view:
            continue
        button = re.match(r"    (-?\d+),(-?\d+) \d+x\d+ (.+)", line)
        if button:
            controls[view][button[3]] = (int(button[1]), int(button[2]))
        if line.startswith("CONTROL "):
            _, name, x, y = line.split()
            sprites[view, name].add((int(x), int(y)))
        if line.startswith("BOX "):
            x, y, w, h = map(int, line.split()[1:])
            # The editable team name stores character capacity then pixel
            # width (pack_layout.lieutenant_card), unlike static text.
            boxes[x, y] = (h, 16) if w == 19 and h > 100 else (w, h)
        if line.startswith("INK "):
            x, y, left, top, right, bottom = map(int, line.split()[1:])
            if (x, y) not in boxes:
                continue
            checked += 1
            w, h = boxes[x, y]
            # TextRec.at gives the pen origin. The positive font bearing
            # above the ink is not part of the line's printed height.
            if left < 0 or top < 0 or right > w or bottom-top > h:
                issues.add(f"{view} overflow at {x},{y} box {w}x{h} ink {left},{top}..{right},{bottom}")
    # A disabled key can lack a hit record. Include its draw position
    # when the sprite identifies just one control on this view.
    for (page, name), points in sprites.items():
        if len(points) == 1:
            controls[page][name] = next(iter(points))
    return controls, issues, missing, checked


def shifts(actual, normal):
    seen = set()
    for view, buttons in actual.items():
        reference = normal[view]
        for name, pos in buttons.items():
            if name in reference and reference[name] != pos:
                key = name, pos, reference[name]
                if key not in seen:
                    seen.add(key)
                    yield f"{view} {name} independent {pos} normal {reference[name]}"


def centred(book, width):
    # Check the shipped records, including editors that depend on who is hired.
    bank = min(width, 800)
    base = layout.BASE - len(layout.MAGIC) + (layout.STRIDE if bank == 640 else 0)
    frames = layout.sizes()

    def xy(addr):
        return struct.unpack_from("<hh", book, addr-base)

    for panel, size, cash in (
            (layout.GANGS+0x442, None, layout.GANGS+0x46C),
            (layout.RES_RIGHT+0x15A, None, layout.RES_RIGHT+0x184),
            (layout.COMMON+0x10, layout.LT+0x716, layout.COMMON+0x48),
            (layout.COMMON+0x86, layout.LT+0x78C, layout.COMMON+0xB0),
            (layout.ACCOUNTANT_RIGHT+0x32, None, layout.ACCOUNTANT_RIGHT+0xB6),
            (layout.LAW_R+6, None, layout.LAW_R+0x8A),
            (layout.POOL+0x8C8, None, layout.POOL+0x8F2)):
        x, y = xy(panel)
        w, h = frames[bank, 0, 97]
        for pos, extent, row in ((panel+0x22, size or panel+0x26, 87), (cash+6, cash+10, 120)):
            a, b = xy(pos)
            sw, sh = xy(extent)
            if abs(a+sw/2-x-w/2) > .5 or abs(b+sh/2-y-round(h*row/165)) > .5:
                yield f"off-centre money label {pos:#x}"
    # Both columns follow the eight bands on pieces.tax_paper.
    top = xy(layout.ACCOUNTANT+0x29A)[1]
    step, centre, bearing = (26, 8, 5) if bank == 640 else (34, 10, 10)
    for i in range(8):
        start = max(0, centre + i*step - step//2)
        end = frames[bank, 14, 0][1] if i == 7 else centre + i*step + step//2
        for off in (0x2E8+24*i, 0x3A8+20*i):
            if abs(xy(layout.ACCOUNTANT+off)[1] + bearing - top - (start+end)/2) > .5:
                yield f"off-centre tax row {i+1} at {off:#x}"
    for off, first in ((0x1A6, 101), (0x1B4, 104)):
        cy = xy(layout.RES_RIGHT+0x1A0)[1] + frames[bank, 1, 27][1]/2
        if abs(xy(layout.RES_RIGHT+off)[1] + frames[bank, 0, first][1]/2 - cy) > .5:
            yield f"off-centre dealer button {first}"


def render(args, width, independent, book):
    mode = "independent" if independent else "normal"
    root = args.out / f"{mode}-{width}"
    root.mkdir(parents=True, exist_ok=True)
    commands, sections = script(width, book)
    plan = root / "walk.txt"
    plan.write_text(commands, encoding="ascii")
    env = dict(os.environ, GOC_ORG_DRAWS="1", OPENGOC_NO_CRASH_DIALOG="1",
               OPENGOC_ASSET_PACK=str(args.pack if independent else args.overlay))
    cmd = [str(args.game), "--save-dir", str(args.save.parent), "--save", args.save.name,
           "--mute", "--res", str(width), "--ui-scale", "1", "--script", str(plan),
           "--png", str(root/"last.png")]
    if independent:
        env["OPENGOC_ASSET_MODE"] = mode
        for key in ("OPENGOC_GAME_DIR", "OPENGOC_GAME_EXE", "GANGSTERS_DIR"):
            env.pop(key, None)
    else:
        env.pop("OPENGOC_ASSET_MODE", None)
        cmd += ["--game-dir", str(args.install)]
    path = root/"draw.log"
    with path.open("wb") as log:
        subprocess.run(cmd, env=env, stdout=log, stderr=subprocess.STDOUT, check=True)
    controls, issues, missing, checked = parse(path.read_text(errors="replace"), sections)
    if set(controls) != set(sections.values()) or not checked or any(not controls[p] for p in PAGES):
        raise RuntimeError(f"Missing organiser trace in {path}. Rebuild game first.")
    print(mode, width, len(controls), "views,", checked, "text runs,", len(missing), "unavailable actions", flush=True)
    return controls, issues, missing


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("game", "pack", "overlay", "install", "save", "out"):
        parser.add_argument("--"+name, type=Path, required=True)
    parser.add_argument("--width", type=int, choices=(640, 800, 1024))
    parser.add_argument("--strict", action="store_true")
    args = parser.parse_args()
    book = (args.pack/"world/book.bin").read_bytes()
    if not book.startswith(layout.MAGIC):
        parser.error("expected an independent book")
    failed = False
    widths = (args.width,) if args.width else (640, 800, 1024)
    for width in widths:
        controls, errors, skips = render(args, width, True, book)
        normal, _, _ = render(args, width, False, book)
        errors.update(centred(book, width))
        close = "Acc(CloseTab)"
        for entry, after in ((ACCOUNTANT, "accountant/Acc(CloseTab)"),
                             ("accountant/Clip(AccTab(0)", "accountant/Clip(AccTab(0)/Acc(CloseTab)")):
            if close in controls[entry] and close in controls[after]:
                errors.add("finance close left the sheet open in " + entry)
        moved = list(shifts(controls, normal))
        report = sorted(errors) + moved + skips
        (args.out/f"{width}.txt").write_text("\n".join(report)+"\n", encoding="utf-8")
        print(width, len(errors), "geometry errors,", len(moved), "position differences")
        failed |= bool(errors or (args.strict and (moved or skips)))
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
