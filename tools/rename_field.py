# SPDX-License-Identifier: GPL-3.0-or-later
"""Rename one field of one Rust struct everywhere, guided by the compiler.

    python -I tools/rename_field.py <file> <Struct> <old> <new> [--protect GLOB ...] [--dry-run]

1. In <file>, the field `old` of `struct <Struct> { ... }` (plain or inside `record! { ... }`) becomes `new`, with a
   doc line "Was `old`." added above it.
2. `cargo check --workspace --all-targets` (CARGO_BUILD_JOBS=4) is run; every error that names the missing field
   (E0609 no field, E0560 struct has no field, E0026 pattern has no field, E0559 variant has no field) at a span
   whose text is `old` is fixed: `.old` -> `.new`, `old: x` -> `new: x`, shorthand `old` -> `new: old`.
   Repeats until no such error is left.
3. Files matching a --protect glob (e.g. other helpers' files) are not edited: the script stops, restores every
   file it changed and lists the places, so the rename can be done later.

Prints the files it changed. Other compile errors (someone else's half-done code) are ignored but reported.
"""
import fnmatch
import json
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CODES = {"E0609", "E0560", "E0026", "E0559"}


def read(p):
    with open(p, encoding="utf8", newline="") as f:
        return f.read()


def write(p, s):
    with open(p, "w", encoding="utf8", newline="") as f:
        f.write(s)


def rename_def(path, struct, old, new):
    s = read(path)
    m = re.search(r"\bstruct\s+%s\s*\{" % re.escape(struct), s)
    if not m:
        sys.exit(f"struct {struct} not found in {path}")
    depth, i = 1, m.end()
    while depth:
        depth += {"{": 1, "}": -1}.get(s[i], 0)
        i += 1
    body = s[m.end():i]
    fm = re.search(r"(?m)^(\s*)((?:pub(?:\([^)]*\))?\s+)?)%s(\s*:)" % re.escape(old), body)
    if not fm:
        sys.exit(f"field {old} not found in {struct}")
    nl = "\r\n" if "\r\n" in s else "\n"
    rep = f"{fm.group(1)}/// Was `{old}`.{nl}{fm.group(1)}{fm.group(2)}{new}{fm.group(3)}"
    body = body[: fm.start()] + rep + body[fm.end():]
    write(path, s[: m.end()] + body + s[i:])


def check():
    env = dict(os.environ, CARGO_BUILD_JOBS=os.environ.get("CARGO_BUILD_JOBS", "4"))
    r = subprocess.run(
        ["cargo", "check", "--workspace", "--all-targets", "--message-format=json"],
        cwd=ROOT, capture_output=True, text=True, encoding="utf8", env=env,
    )
    errs = []
    for line in r.stdout.splitlines():
        try:
            j = json.loads(line)
        except ValueError:
            continue
        msg = j.get("message")
        if j.get("reason") != "compiler-message" or not msg or msg.get("level") != "error":
            continue
        errs.append(msg)
    return errs


def main():
    args = [a for a in sys.argv[1:]]
    dry = "--dry-run" in args
    protect = []
    if "--protect" in args:
        k = args.index("--protect")
        protect = args[k + 1:]
        args = args[:k]
    args = [a for a in args if a != "--dry-run"]
    path, struct, old, new = args
    path = os.path.abspath(path)
    backups = {path: read(path)}
    rename_def(path, struct, old, new)
    changed = {path}
    others = []
    for _ in range(30):
        errs = check()
        fixes = {}
        others = []
        for e in errs:
            code = (e.get("code") or {}).get("code")
            spans = [sp for sp in e.get("spans", []) if sp.get("is_primary")]
            hit = False
            if code in CODES:
                for sp in spans:
                    text = sp["text"][0]["text"][sp["text"][0]["highlight_start"] - 1: sp["text"][0]["highlight_end"] - 1] if sp.get("text") else ""
                    if text == old:
                        f = os.path.normpath(os.path.join(ROOT, sp["file_name"]))
                        fixes.setdefault(f, set()).add((sp["byte_start"], sp["byte_end"]))
                        hit = True
            if not hit:
                others.append(e.get("rendered", e.get("message", "")).splitlines()[0])
        if not fixes:
            break
        blocked = [f for f in fixes if any(fnmatch.fnmatch(os.path.relpath(f, ROOT).replace("\\", "/"), g) for g in protect)]
        if blocked or dry:
            for f, b in backups.items():
                write(f, b)
            print("restored; places to change:")
            for f, spans in fixes.items():
                print(f"  {os.path.relpath(f, ROOT)}: {len(spans)}" + ("  (protected)" if f in blocked else ""))
            sys.exit(1 if blocked else 0)
        for f, spans in fixes.items():
            if f not in backups:
                backups[f] = read(f)
            b = read(f).encode("utf8")
            for start, end in sorted(spans, reverse=True):
                rest = b[end:].lstrip()
                shorthand = not rest.startswith(b":") or rest.startswith(b"::")
                # `.old` access: the span is just the identifier after the dot.
                before = b[:start].rstrip()
                if before.endswith(b"."):
                    shorthand = False
                rep = f"{new}: {old}" if shorthand else new
                b = b[:start] + rep.encode() + b[end:]
            write(f, b.decode("utf8"))
            changed.add(f)
    for f in sorted(changed):
        print("changed", os.path.relpath(f, ROOT))
    if others:
        print(f"{len(others)} other compile errors (not from this rename), e.g. {others[0]}")


if __name__ == "__main__":
    main()
