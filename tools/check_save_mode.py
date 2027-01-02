# SPDX-License-Identifier: GPL-3.0-or-later
"""Replay a normal packed save and its unmarked control with the private runner."""
import argparse
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import uuid


def split_save(raw):
    """Keep the complete counted region, ignoring compression padding at EOF."""
    count, = struct.unpack_from("<I", raw)
    pos = 4
    for _ in range(count):
        size, = struct.unpack_from("<I", raw, pos + 5)
        pos += 9 + size
    if not count or pos > len(raw):
        raise ValueError("missing or truncated chunks")
    records = b""
    if raw.startswith(b"GXFAN\x001\x00", pos):
        length, = struct.unpack_from("<I", raw, pos + 8)
        records = raw[pos + 12:pos + 12 + length]
        if len(records) != length:
            raise ValueError("truncated optional block")
    return raw[:pos], records


def check_inputs(old, new):
    chunks, records = old
    current, marked = new
    if chunks != current:
        raise ValueError("counted input chunks differ")
    pos = 0
    while pos < len(records):
        tag, size = struct.unpack_from("<BI", records, pos)
        pos += 5 + size
        if tag == 0x35 or pos > len(records):
            raise ValueError("control already marked or malformed")
    prefix = records + struct.pack("<BIBB", 0x35, 34, 1, 0)
    if marked[:-32] != prefix:
        raise ValueError("expected only an appended normal save-mode record")


def replay(root, doors, save, week, boundary):
    run = "mode-" + uuid.uuid4().hex[:16]
    args = ["--ticks", "24000"] if week else ["--ticks", "0", "--checkpoint-only"]
    if week and boundary:
        args.append("--normal-boundary")
    subprocess.run([sys.executable, "run.py", "--id", run, "--doors", doors,
                    "--save", save.resolve(strict=True), *args], cwd=root, check=True)
    out = root / "out" / run
    log = (out / "driver.log").read_text(errors="replace")
    receipt = (out / "safety-post.txt").read_text()
    if "NATIVE_ORACLE_DONE" not in log or not receipt.startswith("INSTALL_BASELINE_PASS"):
        raise RuntimeError(f"incomplete native run {run}")
    return out / ("w1.sav" if week else "w0.sav")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--oracle", type=Path)
    parser.add_argument("--doors", type=Path)
    parser.add_argument("--normal-boundary", action="store_true",
                        help="close the organiser before the week (omit for street saves)")
    parser.add_argument("control", type=Path)
    parser.add_argument("marked", type=Path)
    a = parser.parse_args()
    if not a.oracle or not (a.oracle / "run.py").is_file():
        print("SKIP: private native runner unavailable")
        return
    if not a.doors:
        parser.error("--doors is required with the runner")
    root = a.oracle.resolve()
    unpack = root / "format-target/release/examples/unpack_save.exe"
    doors = a.doors.resolve(strict=True)

    def read(save):
        with tempfile.TemporaryDirectory() as temp:
            dest = Path(temp) / "raw.bin"
            subprocess.run([unpack, save, dest], check=True, stdout=subprocess.DEVNULL)
            return split_save(dest.read_bytes())

    pair = (a.control, a.marked)
    check_inputs(*(read(save) for save in pair))
    for week, stage in enumerate(("load", "week")):
        before, after = (read(replay(root, doors, save, week, a.normal_boundary))[0]
                         for save in pair)
        if before != after:
            raise SystemExit(f"{stage}: native counted chunks differ")
        print(f"{stage}: identical native counted chunks", flush=True)


if __name__ == "__main__":
    main()
