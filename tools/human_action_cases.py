#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Render one private binding into an EmuOrg direct-call spec; no save IDs or paths are committed.

Binding JSON shape:
  {"action":"hit", "selected_id":"1a2", "target_id":"2b3",
   "amount":500, "writes":{"3150":{"value":0,"size":4}},
   "area_hex":"...", "tile":[12,34], "output":"private-output.bin"}
"""
import argparse
import json
from pathlib import Path

MANIFEST = Path(__file__).with_name("oracle") / "human_action_cases.json"


def hx(value):
    if isinstance(value, int):
        if value < 0:
            return f"-{abs(value):x}"
        return f"{value:x}"
    return str(value).removeprefix("0x").lower()


def render(binding):
    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    rows = {row["id"]: row for row in manifest["cases"]}
    action = binding["action"]
    row = rows[action]
    call = row["direct_call"]
    out = binding["output"]
    lines = [f"# Direct original issue case: {action}", f"case {action}"]

    if "selected_id" in binding:
        lines += [f"let selected @{hx(binding['selected_id'])}", f"w $org+2e2c $selected 4"]
    verify_issue = binding.get("verify_issue", False)
    card_call = call["func"].lower() == "0x5b9c00"
    if verify_issue and (not card_call or call.get("card_mode") != 1 or "selected_id" not in binding):
        raise ValueError("verify_issue currently requires a mode-1 card and selected_id")
    if card_call:
        lines.append("readpre #79d59c 4")
        if verify_issue:
            sid = hx(binding["selected_id"])
            lines += [f"countlistpre @{sid}+200 4", "readpre #79be28 4"]
    if "card_mode" in call:
        lines.append(f"w $org+3170 {call['card_mode']:x} 4")
    if "card_class" in row:
        lines.append(f"w $org+2dd0 {hx(row['card_class'])} 4")
    if "target_id" in binding:
        lines += [f"let target @{hx(binding['target_id'])}", "w $org+3164 $target 4"]
    if "tile" in binding:
        x, y = binding["tile"]
        lines += [f"tile target {x} {y}", "w $org+3164 $target 4"]
    if "amount" in binding:
        lines.append(f"w $org+3144 {hx(binding['amount'])} 4")
    if "manpower" in binding:
        # Org_jobcard_head reads the UI slider at +0x2DBA and stores value + 1 in RouteHead +0x0D.
        lines.append(f"w $org+2dba {hx(int(binding['manpower']) - 1)} 1")
    for offset, item in binding.get("writes", {}).items():
        lines.append(f"w $org+{hx(offset)} {hx(item['value'])} {int(item['size'])}")
    if "area_hex" in binding:
        data = "".join(binding["area_hex"].split()).lower()
        if len(data) % 2:
            raise ValueError("area_hex must contain whole bytes")
        lines.append(f"fill $org+2dd8* {data}")

    if call["func"].lower() == "0x5b9c00":
        # Org_jobcard_confirm copies the active card at +0x3AD4; the stubbed-open pilot must first
        # build it through the same statically decoded Org_jobcard_head routine.
        lines.append("pre 5b8dc0 $org")
    lines.append(f"func {hx(call['func'])}")
    lines.append(f"this {call['this']}")
    for arg in call.get("args", []):
        if arg == "tile_x":
            lines.append(f"arg {int(binding['tile'][0]):x}")
        elif arg == "tile_y":
            lines.append(f"arg {int(binding['tile'][1]):x}")
        else:
            lines.append(f"arg {arg}")
    if card_call:
        lines.append("read #79d59c 4")
        if verify_issue:
            sid = hx(binding["selected_id"])
            lines += [f"countlist @{sid}+200 4", "read #79be28 4"]
    lines += ["end", f"gamesave {out}"]
    return "\n".join(lines) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binding", type=Path, help="private JSON with the selected IDs/coordinates and output path")
    parser.add_argument("--out", type=Path, required=True, help="private EmuOrg spec output")
    args = parser.parse_args()
    binding = json.loads(args.binding.read_text(encoding="utf-8"))
    args.out.write_text(render(binding), encoding="utf-8")


if __name__ == "__main__":
    main()
