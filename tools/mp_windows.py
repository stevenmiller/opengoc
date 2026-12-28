#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Two real game windows on one PC, walked through a multiplayer game by the game's `--drive` test aid.

Usage: python tools/mp_windows.py --exe target/release/game.exe --out DIR [--weeks 1]

The game install comes from OPENGOC_GAME_DIR (or --game-dir). Each window runs in its own folder under DIR (its
multiplayer checkpoints go there), writes its screenshots and `drive.log` there, and DIR must be outside the
repository. Use a fresh DIR for every run. Both use 127.0.0.1 and the LAN port. The script walks: Multiplayer,
Host / Join by address and code, a gang each, Ready, Start, one planning week with
organiser changes, Hit the streets, the week's end and OK, for --weeks weeks; then both windows' logs must show the
same shared game at the start of the next week, and nobody stuck.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import re
import subprocess
import sys
import time

REPO = Path(__file__).resolve().parent.parent

# One planning week: organiser changes through the real buttons, then the streets.
WEEK = """\
phase planning
wait 1500
pressif BoxBtn(
shot {seat}-w{week}-1-organiser
page lieutenants
press LtPay
press PayStep({pay})
press LtPay
shot {seat}-w{week}-2-lieutenants
page gangs
press GangTab({gang})
press Offer({gang}, 1)
shot {seat}-w{week}-3-gangs
page lieutenants
press HitStreets
wait 500
shot {seat}-w{week}-3b-confirm
press BoxBtn(
shot {seat}-w{week}-4-after-streets
phase running
wait 3000
shot {seat}-w{week}-5-streets
{speed}phase results
wait 1500
shot {seat}-w{week}-6-week-end
ok
wait 1000
shot {seat}-w{week}-7-after-ok
week {done}
phase planning
log
"""

HOST = """\
menu Multiplayer
wait 500
shot host-01-lan
menu Lan(Host)
menutext Waiting for a second player
sharecode
shot host-02-waiting
menutext Other player   /   Gang 3
shot host-03-lobby
menu Lan(Prepared)
menutext Press Start
shot host-04-lobby-ready
menu Lan(Start)
"""

CLIENT = """\
menu Multiplayer
wait 500
shot client-01-lan
menu Lan(Code)
typecode
menu Lan(Join)
menu Lan(Gang)
wait 500
shot client-02-lobby
menu Lan(Prepared)
menutext Waiting for the host to press Start
shot client-03-lobby-ready
"""

END = """\
wait 2000
shot {seat}-w{week}-start
wait 4000
quit
"""


def script(seat: str, weeks: int) -> str:
    text = HOST if seat == "host" else CLIENT
    for w in range(weeks):
        # the players take turns with the clock's speed: + (numpad) four times, to the top speed
        speed = "key 0x6B\nwait 300\n" * 4 + "shot {seat}-w{week}-5b-fast\n" if (seat == "host") == (w % 2 == 0) else ""
        text += WEEK.format(seat=seat, week=w + 1, done=w + 1, pay=1 if w % 2 == 0 else -1, gang=1 if seat == "host" else 0, speed=speed.format(seat=seat, week=w + 1))
    text += END.format(seat=seat, week=weeks + 1)
    return text


def state_lines(log: Path) -> list[str]:
    if not log.exists():
        return []
    return [l for l in log.read_text(encoding="utf-8", errors="replace").splitlines() if " state " in l or "STUCK" in l]


def agreed(host: list[tuple], client: list[tuple], weeks: int) -> bool:
    """Exactly one settled planning phase per completed week, with both players' pay and offer edits."""
    if len(host) != weeks or host != client:
        return False
    previous = 0
    for i, (done, phase, count, _windows, _game, _all) in enumerate(host, 1):
        if int(done) != i or phase != "Planning" or int(count) < previous + 4:
            return False
        previous = int(count)
    return True


def listening(d: Path) -> bool:
    log = d / "drive.log"
    return log.exists() and "Waiting for a second player" in log.read_text(encoding="utf-8", errors="replace")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--exe", required=True, type=Path)
    ap.add_argument("--out", required=True, type=Path)
    ap.add_argument("--game-dir")
    ap.add_argument("--weeks", type=int, default=1)
    ap.add_argument("--timeout", type=int, default=300, help="seconds one step may wait")
    ap.add_argument("--extra", default="", help="more game options, space separated")
    a = ap.parse_args()
    out = a.out.resolve()
    if REPO in out.parents or out == REPO:
        print("--out must be outside the repository", file=sys.stderr)
        return 2
    if a.weeks < 1 or a.timeout < 1:
        ap.error("--weeks and --timeout must be positive")
    if any((out / seat).exists() for seat in ("host", "client")):
        print("--out must not already contain host or client folders", file=sys.stderr)
        return 2
    env = dict(os.environ)
    if a.game_dir:
        env["OPENGOC_GAME_DIR"] = str(Path(a.game_dir).resolve())
    if "OPENGOC_GAME_DIR" not in env:
        print("set OPENGOC_GAME_DIR or --game-dir", file=sys.stderr)
        return 2
    procs = {}
    codes = {}
    try:
        for seat in ("host", "client"):
            d = out / seat
            d.mkdir(parents=True)
            (d / "script.txt").write_text(script(seat, a.weeks), encoding="utf-8")
            cmd = [str(a.exe.resolve()), "--windowed", "--mute", "--no-video", "--no-intro", "--ui-scale", "1",
                   "--drive", str(d / "script.txt"), "--drive-out", str(d), "--drive-timeout", str(a.timeout)]
            with (d / "stderr.txt").open("w", encoding="utf-8") as log:
                procs[seat] = subprocess.Popen(cmd + a.extra.split(), cwd=d, env=env, stdout=log, stderr=subprocess.STDOUT)
            if seat == "host":
                # Never dial a different game if our host could not take the LAN port.
                deadline = time.monotonic() + a.timeout
                while not listening(d):
                    if procs[seat].poll() is not None or time.monotonic() >= deadline:
                        print("Host did not start listening; see", d, file=sys.stderr)
                        return 1
                    time.sleep(0.5)
        deadline = time.monotonic() + a.timeout * 4 + a.weeks * 600
        while len(codes) < 2 and time.monotonic() < deadline:
            for seat, proc in procs.items():
                if proc.poll() is not None:
                    codes[seat] = proc.returncode
            if any(codes.values()):
                break
            time.sleep(0.5)
    finally:
        for seat, proc in procs.items():
            if proc.poll() is None:
                proc.kill()  # only the handle this script started
            codes[seat] = proc.wait()
        # The host folder was created just for this walk. Do not keep a copy of its code.
        (out / "host" / "join-code.tmp").unlink(missing_ok=True)
    ok = True
    states = {}
    for seat in ("host", "client"):
        lines = state_lines(out / seat / "drive.log")
        print(f"{seat}: exit {codes[seat]}")
        for l in lines:
            print(f"  {l.strip()}")
        stuck = [l for l in lines if "STUCK" in l]
        ok &= codes[seat] == 0 and not stuck
        m = [re.search(r"weeks (\d+) phase (\w+) commands (\d+) windows (\d+) game (\w+) all (\w+)", l) for l in lines]
        states[seat] = [x.groups() for x in m if x]
    if states["host"] and states["client"]:
        h, c = states["host"][-1], states["client"][-1]
        print(f"weeks completed: {h[0]} vs {c[0]}, final hashes: {h[5]} / {c[5]}")
        ok &= agreed(states["host"], states["client"], a.weeks)
    else:
        ok = False
    print("PASS" if ok else "FAIL", "- pictures and logs in", out)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
