#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Find literal source text and integer runs that match data from a local game install.

The scanner never emits the matched text or numbers. Its corpus is decoded in memory;
optional output contains only source location, kind, length, and corpus source.

With `--quoted-report` it instead lists the quoted spans of comment and doc lines that equal
install text: the default scan compares a whole item (a line, a comment, a literal), so a quoted
span inside a longer line is invisible to it. The report is a measurement, not a gate, and it
prints no text either.
"""

from __future__ import annotations

import argparse
import ast
import hashlib
import os
import fnmatch
import re
import struct
import subprocess
import sys
from collections import Counter
from dataclasses import dataclass
from pathlib import Path

MIN_TEXT = 8
MIN_SUBSTRING = 12
MIN_NUMBERS = 8
TEXT_EXTS = {".rs", ".py", ".txt", ".md"}
NUM_RE = re.compile(r"(?<![A-Za-z0-9_])([+-]?(?:0[xX][0-9a-fA-F_]+|0[bB][01_]+|[0-9][0-9_]*)(?:[iu](?:8|16|32|64|128|size))?)")
SEP_RE = re.compile(r"^[\s,;:|]+$")
FILEISH_RE = re.compile(r"(?:[A-Za-z0-9_. -]+[\\/])*[A-Za-z0-9_. -]+\.(?:xtx|txt|dat|idx|exe|dll|ini|spr|wav|bmp|smk|tyl|hor|ver|vs|png|docx?)", re.I)
FORMAT_RE = re.compile(r"%(?:[-+#0 ]*\d*(?:\.\d+)?[hlLzjt]*[diuoxXfFeEgGaAcspn%]|\{(?:\d+|[A-Za-z_][A-Za-z0-9_]*)\}|\{\})")
REGISTRY_RE = re.compile(r"^(?:HKEY_[A-Z_]+|HKLM|HKCU|HKCR|HKU|HKCC)(?:\\|$)", re.I)
WINDOWS_API_RE = re.compile(r"^(?:Get|Set|Create|Destroy|Find|Open|Close|Load|Free|Register|Unregister|Send|Post|Def|Dispatch|Translate|Peek|Wait|Initialize|CoInitialize|SHGet|Path|Is|Enum|Message|OutputDebug|Virtual|Global|Local|MultiByte|WideChar)[A-Z][A-Za-z0-9]*(?:A|W)?$")
WEAK_API_RE = re.compile(r"^(?:mixer|mci|time|wave|midi|joy)[A-Z][A-Za-z0-9]*$")
TOKEN_RE = re.compile(r"[A-Za-z][A-Za-z0-9_\-]*")
QUOTED_RE = re.compile(r'"([^"\n]{%d,})"' % MIN_SUBSTRING)
MAX_TOKEN = 16  # a single word shorter than this is a plain token, not text
REVIEWED_FILE = "tools/source_scan_reviewed.tsv"
SECTION_RE = re.compile(r"^\.(?:text|data|rdata|bss|rsrc|reloc|pdata|idata|edata|tls|debug)$", re.I)


@dataclass(frozen=True)
class CorpusText:
    source: str
    text: str


@dataclass(frozen=True)
class Match:
    path: str
    line: int
    kind: str
    length: int
    corpus: str
    classification: str
    tier2: bool = False


def xtx_decrypt(data: bytes) -> bytes:
    n = len(data) // 4
    out = bytearray()
    for (word,) in struct.iter_unpack("<I", data[: n * 4]):
        out.extend(struct.pack("<I", word ^ 0xFADEDEAF))
    tail = bytearray(data[n * 4 :])
    for _ in tail:
        tail[0] ^= 0xFF
    return bytes(out + tail)


def _read_huff_tree(data: bytes) -> tuple[list[tuple[int, int] | int], int]:
    nodes: list[tuple[int, int] | int] = [0]
    stack: list[tuple[int, int]] = []
    pos = 0
    slot = 0
    while True:
        if pos >= len(data):
            raise ValueError("truncated pack tree")
        tag = data[pos]
        if tag == 0:
            if pos + 1 >= len(data):
                raise ValueError("truncated leaf")
            nodes[slot] = data[pos + 1]
            pos += 2
        elif tag == 2 and pos + 1 < len(data) and data[pos + 1] == ord("L"):
            pos += 2
            left, right = len(nodes), len(nodes) + 1
            nodes.extend((0, 0))
            nodes[slot] = (left, right)
            stack.append((slot, 0))
            slot = left
            continue
        else:
            raise ValueError(f"invalid pack tree at {pos}")
        while True:
            if not stack:
                return nodes, pos
            parent, state = stack[-1]
            left, right = nodes[parent]  # type: ignore[misc]
            if state == 0:
                if pos >= len(data) or data[pos] != ord("R"):
                    raise ValueError("missing R marker")
                pos += 1
                stack[-1] = (parent, 1)
                slot = right
                break
            if pos >= len(data) or data[pos] != 0:
                raise ValueError("missing node close")
            pos += 1
            stack.pop()


def unpack_pack(data: bytes) -> bytes:
    nodes, start = _read_huff_tree(data)
    if isinstance(nodes[0], int):
        raise ValueError("pack tree root is a leaf")
    huff = bytearray()
    node = 0
    for byte in data[start:]:
        for shift in range(7, -1, -1):
            inner = nodes[node]
            left, right = inner  # type: ignore[misc]
            node = left if (byte >> shift) & 1 == 0 else right
            leaf = nodes[node]
            if isinstance(leaf, int):
                huff.append(leaf)
                node = 0
    out = bytearray()
    i = 0
    last = 0
    while i < len(huff):
        n = huff[i] if huff[i] < 128 else huff[i] - 256
        i += 1
        if n > 0:
            for _ in range(n):
                if i < len(huff):
                    last = huff[i]
                i += 1
                out.append(last)
        elif n < 0:
            if i < len(huff):
                last = huff[i]
            i += 1
            out.extend([last] * (-n))
    return bytes(out)


def printable_runs(data: bytes, source: str, *, wide: bool = True, minimum: int = 6) -> list[CorpusText]:
    found: list[CorpusText] = []
    for m in re.finditer(rb"[\x20-\x7e]{%d,}" % minimum, data):
        found.append(CorpusText(source, m.group().decode("ascii", "replace")))
    if wide:
        for m in re.finditer(rb"(?:[\x20-\x7e]\x00){%d,}" % minimum, data):
            found.append(CorpusText(source, m.group()[::2].decode("ascii", "replace")))
    return found


def pe_data_strings(path: Path) -> list[CorpusText]:
    data = path.read_bytes()
    if len(data) < 0x40 or data[:2] != b"MZ":
        return []
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    if data[pe : pe + 4] != b"PE\0\0":
        return []
    count = struct.unpack_from("<H", data, pe + 6)[0]
    opt_size = struct.unpack_from("<H", data, pe + 20)[0]
    section_at = pe + 24 + opt_size
    texts: list[CorpusText] = []
    for i in range(count):
        off = section_at + 40 * i
        name = data[off : off + 8].split(b"\0", 1)[0].decode("ascii", "replace")
        raw_size, raw_ptr = struct.unpack_from("<II", data, off + 16)
        flags = struct.unpack_from("<I", data, off + 36)[0]
        if not (flags & 0x00000040) or raw_size == 0 or raw_ptr + raw_size > len(data):
            continue
        texts.extend(printable_runs(data[raw_ptr : raw_ptr + raw_size], "exe string", minimum=6))
    return texts


def selected_executable(game: Path) -> Path | None:
    """Use the explicitly selected executable, or accept a supplied folder with one matching 32-bit PE."""
    env_exe = os.environ.get("OPENGOC_GAME_EXE")
    if env_exe:
        path = Path(env_exe)
        return path if path.is_file() else None
    matches = []
    for path in game.glob("*.exe"):
        try:
            size = path.stat().st_size
            if not 1_000_000 <= size <= 16_000_000:
                continue
            with path.open("rb") as f:
                head = f.read(0x200)
            if len(head) < 0x9A or head[:2] != b"MZ":
                continue
            pe = int.from_bytes(head[0x3C:0x40], "little")
            if pe + 26 > len(head) or head[pe:pe + 4] != b"PE\0\0":
                continue
            if int.from_bytes(head[pe + 4:pe + 6], "little") != 0x14C or int.from_bytes(head[pe + 24:pe + 26], "little") != 0x10B:
                continue
            matches.append(path)
        except OSError:
            continue
    return matches[0] if len(matches) == 1 else None


def corpus_from_install(game: Path, executable: Path | None = None) -> tuple[list[CorpusText], list[tuple[str, tuple[int, ...]]]]:
    texts: list[CorpusText] = []
    numbers: list[tuple[str, tuple[int, ...]]] = []

    for path in sorted((game / "Data").rglob("*.xtx")):
        rel = path.relative_to(game).as_posix()
        raw = xtx_decrypt(path.read_bytes())
        texts.extend(printable_runs(raw, rel, wide=False, minimum=1))
        numbers.extend((rel, run) for run in integer_runs(raw.decode("latin1")))

    for path in sorted(game.rglob("*.xtx")):
        if path.is_relative_to(game / "Data"):
            continue
        rel = path.relative_to(game).as_posix()
        raw = xtx_decrypt(path.read_bytes())
        texts.extend(printable_runs(raw, rel, wide=False, minimum=1))
        numbers.extend((rel, run) for run in integer_runs(raw.decode("latin1")))

    names = game / "Data" / "Names" / "Names.dat"
    if names.is_file():
        decoded = unpack_pack(names.read_bytes())
        texts.extend(printable_runs(decoded, "Data/Names/Names.dat", wide=False, minimum=1))

    for rel in ("Data/Street.hor", "Data/Street.ver", "Graphics/actions.txt"):
        path = game / Path(rel)
        if path.is_file():
            raw = path.read_bytes()
            texts.extend(printable_runs(raw, rel, wide=False, minimum=1))
            numbers.extend((rel, run) for run in integer_runs(raw.decode("latin1")))

    for base in (game / "Scenarios", game / "Multiplayer Scenarios", game / "Tutorials"):
        if not base.is_dir():
            continue
        for path in sorted(base.glob("*.dat")):
            rel = path.relative_to(game).as_posix()
            try:
                raw = unpack_pack(path.read_bytes())
            except (ValueError, IndexError):
                continue
            texts.extend(printable_runs(raw, rel, wide=False, minimum=6))

    for base in (game / "Help",):
        for stem in ("help", "tooltips"):
            idx, dat = base / f"{stem}.idx", base / f"{stem}.dat"
            if not (idx.is_file() and dat.is_file()):
                continue
            index, payload = idx.read_bytes(), dat.read_bytes()
            if len(index) < 2:
                continue
            n = struct.unpack_from("<H", index)[0]
            for i in range(n + 1):
                entry = 2 + i * 4
                if entry + 4 > len(index):
                    break
                off, length = struct.unpack_from("<HH", index, entry)
                chunk = payload[off : off + length]
                if chunk:
                    texts.extend(printable_runs(chunk.replace(b"~", b"\n"), f"Help/{stem}.dat", wide=False, minimum=1))

    executable = executable or selected_executable(game)
    if executable is not None:
        texts.extend(pe_data_strings(executable))

    # Remaining installed .dat resources can have embedded literal text even when
    # their containing format is binary; decoded, known text containers above take
    # precedence and simply add a second path-qualified corpus source here.
    for path in sorted(game.rglob("*.dat")):
        rel = path.relative_to(game).as_posix()
        texts.extend(printable_runs(path.read_bytes(), rel, minimum=6))

    log_table = game / "Data" / "Log.dat"
    if log_table.is_file():
        raw = log_table.read_bytes()
        if len(raw) % 2 == 0:
            values = struct.unpack("<" + "H" * (len(raw) // 2), raw)
            numbers.extend(("Data/Log.dat", run) for run in contiguous_runs(values))

    return texts, numbers


def integer_runs(text: str) -> list[tuple[int, ...]]:
    matches = list(NUM_RE.finditer(text))
    out: list[tuple[int, ...]] = []
    active: list[int] = []
    prev_end = None
    for m in matches:
        if prev_end is None or not SEP_RE.fullmatch(text[prev_end : m.start()]):
            if len(active) >= MIN_NUMBERS:
                out.append(tuple(active))
            active = []
        token = m.group(1)
        token = re.sub(r"[iu](?:8|16|32|64|128|size)$", "", token)
        sign = -1 if token.startswith("-") else 1
        bare = token.lstrip("+-").replace("_", "")
        try:
            value = sign * (int(bare, 16) if bare.lower().startswith("0x") else int(bare, 2) if bare.lower().startswith("0b") else int(bare, 10))
        except ValueError:
            active = []
            prev_end = m.end()
            continue
        active.append(value)
        prev_end = m.end()
    if len(active) >= MIN_NUMBERS:
        out.append(tuple(active))
    return out


def contiguous_runs(values: tuple[int, ...] | list[int]) -> list[tuple[int, ...]]:
    vals = list(values)
    return [tuple(vals)] if len(vals) >= MIN_NUMBERS else []


def _rust_unescape(s: str) -> str:
    out = []
    i = 0
    while i < len(s):
        if s[i] != "\\" or i + 1 >= len(s):
            out.append(s[i])
            i += 1
            continue
        c = s[i + 1]
        simple = {"n": "\n", "r": "\r", "t": "\t", "0": "\0", "\\": "\\", '"': '"', "'": "'"}
        if c in simple:
            out.append(simple[c])
            i += 2
        elif c == "x" and i + 3 < len(s):
            try:
                out.append(chr(int(s[i + 2 : i + 4], 16)))
            except ValueError:
                out.extend(s[i : i + 4])
            i += 4
        elif c == "u" and i + 2 < len(s) and s[i + 2] == "{":
            end = s.find("}", i + 3)
            if end >= 0:
                digits = s[i + 3 : end].replace("_", "").split()[0]
                try:
                    out.append(chr(int(digits, 16)))
                except (ValueError, OverflowError):
                    out.append(s[i : end + 1])
                i = end + 1
            else:
                out.append(s[i : i + 2])
                i += 2
        elif c == "\n":
            i += 2
            while i < len(s) and s[i] in " \t\r\n":
                i += 1
        else:
            out.extend(("\\", c))
            i += 2
    return "".join(out)


def source_items(path: Path, rel: str) -> tuple[list[tuple[int, str, str]], list[str]]:
    """The items of a source file (string literals and comments of code, whole lines of a document)."""
    return source_items_text(path.read_text(encoding="utf-8", errors="replace"), rel)


def source_items_text(text: str, rel: str) -> tuple[list[tuple[int, str, str]], list[str]]:
    """The items of a source text: `rel` decides how it is parsed (its suffix). Used by the fast gate, which hands
    over the text of another branch's version of a file instead of the working tree's."""
    ext = Path(rel).suffix.lower()
    items: list[tuple[int, str, str]] = []
    code = list(text)
    if ext in {".md", ".txt"}:
        for n, line in enumerate(text.splitlines(), 1):
            if line.strip():
                items.append((n, "comment", line.strip()))
        return items, text.splitlines()

    i, line, n = 0, 1, len(text)
    while i < n:
        c = text[i]
        if c == "\n":
            line += 1
            i += 1
            continue
        # Python comments and Rust line comments.
        if c == "#" and ext == ".py" or text.startswith("//", i) and ext == ".rs":
            start, start_line = i, line
            end = text.find("\n", i)
            if end < 0:
                end = n
            raw = text[i + (1 if c == "#" else 2) : end].strip()
            if raw:
                items.append((start_line, "comment", raw))
            for j in range(i, end):
                code[j] = " "
            i = end
            continue
        # Rust nested block comments.
        if text.startswith("/*", i) and ext == ".rs":
            start, start_line, depth, j = i, line, 1, i + 2
            while j < n and depth:
                if text.startswith("/*", j):
                    depth += 1
                    j += 2
                elif text.startswith("*/", j):
                    depth -= 1
                    j += 2
                else:
                    if text[j] == "\n":
                        line += 1
                    j += 1
            raw = text[start + 2 : max(start + 2, j - 2)].strip()
            if raw:
                items.append((start_line, "comment", raw))
            for k in range(start, j):
                if code[k] != "\n":
                    code[k] = " "
            i = j
            continue

        # Rust raw strings: r###"..."### and br###"..."###.
        raw_start = i
        if ext == ".rs":
            prefix = re.match(r"(?:br|r)(#*)\"", text[i:])
            if prefix:
                hashes = prefix.group(1)
                content_at = i + prefix.end()
                close = '"' + hashes
                end = text.find(close, content_at)
                end = n if end < 0 else end
                literal = text[content_at:end]
                items.append((line, "string", literal))
                for k in range(raw_start, min(n, end + len(close))):
                    if code[k] != "\n":
                        code[k] = " "
                line += text[i : min(n, end + len(close))].count("\n")
                i = min(n, end + len(close))
                continue

        # Quoted string literal; Python prefixes are included but not in the result.
        quote_at = i
        if ext == ".py":
            pref = re.match(r"(?i:[rubf]{1,3})(?:\"\"\"|'''|\"|')", text[i:])
            if pref:
                quote = pref.group(0)[-3:] if pref.group(0).endswith(('"""', "'''")) else pref.group(0)[-1]
                quote_at = i + len(pref.group(0)) - len(quote)
        if quote_at < n and text[quote_at] in {'"', "'"}:
            q = text[quote_at]
            if q == "'" and ext == ".rs":  # Rust char/lifetime; only collect it if it has a closing quote nearby.
                close_char = text.find("'", quote_at + 1, min(n, quote_at + 14))
                if close_char >= 0 and "\n" not in text[quote_at + 1 : close_char]:
                    i = close_char + 1
                    continue
                i += 1
                continue
            triple = text.startswith(q * 3, quote_at)
            qstr = q * (3 if triple else 1)
            start_content = quote_at + len(qstr)
            j = start_content
            while j < n:
                if text.startswith(qstr, j):
                    break
                if text[j] == "\\":
                    j += 2
                else:
                    j += 1
            end = min(n, j)
            raw = text[start_content:end]
            value = _rust_unescape(raw) if ext == ".rs" else raw
            if ext == ".py":
                try:
                    prefix = text[i:quote_at].lower()
                    if "r" not in prefix:
                        value = ast.literal_eval(qstr + raw + qstr)
                    if isinstance(value, bytes):
                        value = value.decode("latin1")
                except Exception:
                    pass
            items.append((line, "string", value))
            finish = min(n, j + len(qstr))
            for k in range(i, finish):
                if code[k] != "\n":
                    code[k] = " "
            line += text[i:finish].count("\n")
            i = finish
            continue
        i += 1
    cleaned = "".join(code).splitlines()
    return items, cleaned


def keepout_patterns(repo: Path) -> list[str]:
    result = subprocess.run([sys.executable, str(repo / "tools" / "public_guard.py"), "--list"], cwd=repo, capture_output=True, text=True, check=True)
    return [line.strip().replace("\\", "/") for line in result.stdout.splitlines() if line.strip()]


def is_keepout(rel: str, patterns: list[str]) -> bool:
    rel = rel.replace("\\", "/")
    for pattern in patterns:
        p = pattern.rstrip("/")
        if fnmatch.fnmatch(rel, p) or rel == p or rel.startswith(p + "/"):
            return True
        if p.startswith("*/") and fnmatch.fnmatch(rel, p):
            return True
    return False


def literal_hash(value: str) -> str:
    """The key of a reviewed entry: the first 12 hex digits of the sha1 of the literal (an integer run: its values
    joined by commas). The reviewed file holds no matched text."""
    return hashlib.sha1(value.encode("utf-8")).hexdigest()[:12]


def run_hash(run: tuple[int, ...]) -> str:
    return literal_hash(",".join(str(v) for v in run))


def load_reviewed(repo: Path) -> dict[tuple[str, str], str]:
    """`tools/source_scan_reviewed.tsv`: `path<TAB>hash<TAB>reason` per line, `#` comments. A match whose file and
    literal hash are listed was read by a person and is not content (a file-format token, a log marker the tool
    must recognise, a word of our own that merely equals a corpus text). One line per literal, with its reason; there
    is no whole-file or rule-based entry (a `*` hash is rejected)."""
    out: dict[tuple[str, str], str] = {}
    path = repo / REVIEWED_FILE
    if path.is_file():
        for line in path.read_text(encoding="utf-8").splitlines():
            if line.strip() and not line.startswith("#"):
                parts = line.split("\t")
                if len(parts) >= 3 and parts[1] != "*" and parts[2].strip():
                    out[(parts[0], parts[1])] = parts[2]
                else:
                    raise SystemExit(f"{REVIEWED_FILE}: every entry needs a path, a literal hash and a reason: {line[:60]!r}")
    return out


def install_names(game: Path) -> set[str]:
    """Lower-cased names of the files and folders of the install (names only, no content)."""
    names: set[str] = set()
    for p in game.rglob("*"):
        names.add(p.name.casefold())
        names.add(p.stem.casefold())
    return names


def classify(value: str) -> str:
    s = value.strip()
    if not s:
        return "content candidate"
    if FILEISH_RE.fullmatch(s) or REGISTRY_RE.search(s) or SECTION_RE.fullmatch(s):
        return "engine string"
    if FORMAT_RE.search(s):
        return "engine string"
    if WINDOWS_API_RE.fullmatch(s):
        return "engine string"
    return "content candidate"


def tier2_text(value: str, names: set[str]) -> bool:
    """Tier 2: what a weaker mode would hide from the count. Never used to classify: a strict candidate stays a
    candidate (and counts at the gate) until a person reviews it into `tools/source_scan_reviewed.tsv`; this only tells
    the report how many of the candidates are one word, a pattern, an install file / folder name or a Windows
    multimedia API name."""
    s = value.strip()
    if s.casefold() in names or WEAK_API_RE.fullmatch(s):
        return True
    if re.search(r"[\\/]", s) and all(part.casefold() in names for part in re.split(r"[\\/]", s) if part):
        return True
    return bool(TOKEN_RE.fullmatch(s) and len(s) < MAX_TOKEN) or is_pattern(s)


def is_pattern(s: str) -> bool:
    if len(set(s.casefold())) <= 3:
        return True
    if re.fullmatch(r"[0-9A-Fa-f]+", s) or re.fullmatch(r"\d+x\d+", s):
        return True
    return len(s) >= 8 and all(ord(b) - ord(a) == 1 for a, b in zip(s, s[1:]))


def tier2_run(run: tuple[int, ...]) -> bool:
    """Tier 2 for an integer run (see [`tier2_text`]): at most two distinct values, one value in at least 70 % of it
    (a sparse vector), or a constant step (0, 1, 2, 3 ...)."""
    if len(set(run)) <= 2 or max(run.count(v) for v in set(run)) * 10 >= len(run) * 7:
        return True
    steps = {b - a for a, b in zip(run, run[1:])}
    return len(steps) == 1


def integer_source_runs(lines: list[str]) -> list[tuple[int, tuple[int, ...]]]:
    out: list[tuple[int, tuple[int, ...]]] = []
    text = "\n".join(lines)
    stack: list[int] = []
    for i, char in enumerate(text):
        if char == "[":
            stack.append(i)
        elif char == "]" and stack:
            start = stack.pop()
            if "[" not in text[start + 1 : i] and "]" not in text[start + 1 : i]:
                line_no = text.count("\n", 0, start) + 1
                out.extend((line_no, run) for run in integer_runs(text[start + 1 : i]))
    return out


def quoted_spans(path: Path, rel: str) -> list[tuple[int, str]]:
    """The quoted spans of a file's comment text (see [`quoted_spans_text`])."""
    return quoted_spans_text(path.read_text(encoding="utf-8", errors="replace"), rel)


def quoted_spans_text(text: str, rel: str) -> list[tuple[int, str]]:
    """The quoted spans of a source text's comment part: every line of a `.md` / `.txt` file, every whole-line comment
    of a `.rs` / `.py` file (`//`, `//!`, `///`, `#`). A span shorter than [`MIN_SUBSTRING`] is skipped."""
    out: list[tuple[int, str]] = []
    ext = Path(rel).suffix.lower()
    for n, line in enumerate(text.splitlines(), 1):
        s = line.strip()
        if ext not in {".md", ".txt"} and not (ext == ".rs" and s.startswith("//")) and not (ext == ".py" and s.startswith("#")):
            continue
        for q in QUOTED_RE.finditer(s):
            out.append((n, q.group(1)))
    return out


def quoted_matches_text(rel: str, text: str, indexes: Indexes, reviewed: dict[tuple[str, str], str]) -> list[Match]:
    """The quoted spans of one source text that equal install text, each with its corpus sources (a span reviewed in
    the reviewed file is classed `reviewed`). The whole-item scan cannot see these."""
    out: list[Match] = []
    for line, value in quoted_spans_text(text, rel):
        sources = indexes.sources(value)
        if not sources:
            continue
        kind = "quoted exact" if value.casefold() in indexes.folded else "quoted inside"
        cls = quoted_class(rel, value, reviewed)
        for source in sources:
            out.append(Match(rel, line, kind, len(value), source, cls, False))
    return out


def quoted_class(rel: str, value: str, reviewed: dict[tuple[str, str], str]) -> str:
    """`reviewed` when the span's `(path, literal hash)` has a line in `tools/source_scan_reviewed.tsv`, else
    `content candidate` (the class the release gate counts)."""
    return "reviewed" if (rel, literal_hash(value)) in reviewed else "content candidate"


def quoted_report(repo: Path, game: Path, executable: Path | None = None) -> tuple[list[Match], int, int]:
    """Quoted spans inside a comment or doc line that equal text of the install. The scan compares whole items (a whole
    line, comment or literal), so a quoted span inside a longer line is invisible to it; this report lists those spans
    (location, kind, length, corpus source only, never the text). A span whose `(path, hash)` is in
    `tools/source_scan_reviewed.tsv` is classed `reviewed` (a person read it: an install path, our own wording); every
    other one is a `content candidate`, and the release gate counts those."""
    corpus, corpus_nums = corpus_from_install(game, executable)
    indexes = Indexes(corpus, corpus_nums)
    patterns = keepout_patterns(repo)
    reviewed = load_reviewed(repo)
    matches: list[Match] = []
    files_seen = 0
    for root in (repo / "crates", repo / "tools", repo / "docs"):
        if not root.is_dir():
            continue
        for path in sorted(p for p in root.rglob("*") if p.is_file() and p.suffix.lower() in TEXT_EXTS):
            rel = path.relative_to(repo).as_posix()
            if is_keepout(rel, patterns):
                continue
            files_seen += 1
            matches.extend(quoted_matches_text(rel, path.read_text(encoding="utf-8", errors="replace"), indexes, reviewed))
    return matches, files_seen, len(corpus)


class Indexes:
    """The corpus lookup tables of one scan: exact and case-folded texts, a 12-character substring index and the
    integer-run index. Built once and shared by every file of a run."""

    def __init__(self, corpus: list[CorpusText], corpus_nums: list[tuple[str, tuple[int, ...]]]) -> None:
        self.exact: dict[str, list[str]] = {}
        self.folded: dict[str, list[str]] = {}
        self.substr: dict[str, list[tuple[str, str]]] = {}
        for c in corpus:
            if len(c.text) >= MIN_SUBSTRING:
                folded_text = c.text.casefold()
                for i in range(len(folded_text) - MIN_SUBSTRING + 1):
                    self.substr.setdefault(folded_text[i : i + MIN_SUBSTRING], []).append((c.source, folded_text))
            if len(c.text) < MIN_TEXT:
                continue
            self.exact.setdefault(c.text, []).append(c.source)
            self.folded.setdefault(c.text.casefold(), []).append(c.source)
        self.numbers: dict[tuple[int, ...], list[str]] = {}
        for source, run in corpus_nums:
            for i in range(len(run) - MIN_NUMBERS + 1):
                self.numbers.setdefault(run[i : i + MIN_NUMBERS], []).append(source)

    def sources(self, value: str) -> list[str]:
        """The corpus sources whose text equals `value` (any case) or, for a value of at least [`MIN_SUBSTRING`]
        characters, contains it: the scan's text-matching rule."""
        found = self.exact.get(value)
        if found is None:
            found = self.folded.get(value.casefold())
        if found is None and len(value) >= MIN_SUBSTRING:
            needle = value.casefold()
            found = [source for source, text in self.substr.get(needle[:MIN_SUBSTRING], []) if needle in text]
        return sorted(set(found or []))


def match_text(rel: str, text: str, indexes: Indexes, reviewed: dict[tuple[str, str], str],
               names: set[str]) -> list[Match]:
    """Every match record of one source text (a whole item: string, comment line or integer array)."""
    out: list[Match] = []
    items, cleaned = source_items_text(text, rel)
    for line, kind, value in items:
        if len(value) < MIN_TEXT:
            continue
        sources = indexes.sources(value)
        cls = "reviewed" if (rel, literal_hash(value)) in reviewed else classify(value)
        weak = cls == "content candidate" and tier2_text(value, names)
        for source in sources:
            out.append(Match(rel, line, kind, len(value), source, cls, weak))
    for line, run in integer_source_runs(cleaned):
        if len(run) < MIN_NUMBERS:
            continue
        source_hits: set[str] = set()
        for i in range(len(run) - MIN_NUMBERS + 1):
            source_hits.update(indexes.numbers.get(run[i : i + MIN_NUMBERS], []))
        cls = "reviewed" if (rel, run_hash(run)) in reviewed else "content candidate"
        weak = cls == "content candidate" and tier2_run(run)
        for source in sorted(source_hits):
            out.append(Match(rel, line, "integer array", len(run), source, cls, weak))
    return out


def match_file(rel: str, path: Path, indexes: Indexes, reviewed: dict[tuple[str, str], str],
               names: set[str]) -> list[Match]:
    """Every match record of one source file of the working tree."""
    return match_text(rel, path.read_text(encoding="utf-8", errors="replace"), indexes, reviewed, names)


def scan_texts(repo: Path, game: Path, files: list[tuple[str, str]],
               indexes: Indexes | None = None) -> tuple[list[Match], int]:
    """The match records of just `files` (repo-relative path, its source text): (matches, files seen). The same
    matching rules as [`scan`], with the keep-out filter and the text extensions; `indexes` lets a caller reuse a
    corpus it already built (the fast gate in `tools/scan_gate.py` caches one)."""
    if indexes is None:
        corpus, corpus_nums = corpus_from_install(game)
        indexes = Indexes(corpus, corpus_nums)
    patterns = keepout_patterns(repo)
    reviewed = load_reviewed(repo)
    names = install_names(game)
    matches: list[Match] = []
    files_seen = 0
    for rel, text in files:
        if Path(rel).suffix.lower() not in TEXT_EXTS or is_keepout(rel, patterns):
            continue
        files_seen += 1
        matches.extend(match_text(rel, text, indexes, reviewed, names))
    return matches, files_seen


def scan(repo: Path, game: Path, executable: Path | None = None) -> tuple[list[Match], Counter, Counter, int, int]:
    corpus, corpus_nums = corpus_from_install(game, executable)
    indexes = Indexes(corpus, corpus_nums)
    patterns = keepout_patterns(repo)
    reviewed = load_reviewed(repo)
    names = install_names(game)
    matches: list[Match] = []
    files_seen = 0
    for root in (repo / "crates", repo / "tools", repo / "docs"):
        if not root.is_dir():
            continue
        for path in sorted(p for p in root.rglob("*") if p.is_file() and p.suffix.lower() in TEXT_EXTS):
            rel = path.relative_to(repo).as_posix()
            if is_keepout(rel, patterns):
                continue
            files_seen += 1
            matches.extend(match_file(rel, path, indexes, reviewed, names))
    return matches, Counter(m.classification for m in matches), Counter(m.path.split("/", 1)[0] for m in matches), files_seen, len(corpus)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--game-dir", type=Path, help="explicitly selected install folder (or OPENGOC_GAME_DIR)")
    parser.add_argument("--game-exe", type=Path, help="selected executable file (or OPENGOC_GAME_EXE)")
    parser.add_argument("--private-out", type=Path, help="private match-list output; never put this in the repository")
    parser.add_argument("--hash", metavar="TEXT", help="print the reviewed-file key of a literal and exit")
    parser.add_argument("--quoted-report", action="store_true", help="report quoted spans inside comment and doc lines that equal install text (not a gate; the default scan is unchanged)")
    args = parser.parse_args()
    if args.hash is not None:
        print(literal_hash(args.hash))
        return 0
    game_exe = args.game_exe or (Path(os.environ["OPENGOC_GAME_EXE"]) if os.environ.get("OPENGOC_GAME_EXE") else None)
    game_dir = args.game_dir or (Path(os.environ["OPENGOC_GAME_DIR"]) if os.environ.get("OPENGOC_GAME_DIR") else None)
    if game_dir is None and game_exe is not None:
        game_dir = game_exe.parent
    if game_dir is None or (args.private_out is None and not args.quoted_report):
        parser.error("--game-dir (or --game-exe) and --private-out are required")
    game_dir = game_dir.resolve()
    game_exe = game_exe.resolve() if game_exe is not None else selected_executable(game_dir)
    if game_exe is None or not game_exe.is_file():
        parser.error("select the executable with --game-exe / OPENGOC_GAME_EXE or provide a folder containing exactly one matching executable")
    repo = Path(__file__).resolve().parents[1]
    if args.quoted_report:
        matches, quoted_files, quoted_corpus = quoted_report(repo, game_dir, game_exe)
        rows = sorted(matches, key=lambda m: (m.path, m.line, m.kind, m.corpus, -m.length))
        if args.private_out is not None:
            args.private_out.parent.mkdir(parents=True, exist_ok=True)
            with args.private_out.open("w", encoding="utf-8", newline="\n") as f:
                for m in rows:
                    f.write(f"{m.path}:{m.line}\t{m.kind}\t{m.length}\t{m.corpus}\t{m.classification}\n")
        for m in rows:
            print(f"{m.path}:{m.line}\t{m.kind}\t{m.length}\t{m.corpus}\t{m.classification}")
        exact = sum(1 for m in rows if m.kind == "quoted exact")
        open_rows = [m for m in rows if m.classification == "content candidate"]
        print(f"quoted spans: {len(rows)} record(s) at {len({(m.path, m.line) for m in rows})} location(s) "
              f"({exact} exact, {len(rows) - exact} inside), {len(open_rows)} unreviewed at "
              f"{len({(m.path, m.line) for m in open_rows})} location(s) in {quoted_files} file(s), corpus {quoted_corpus} text(s)")
        return 0 if not open_rows else 4
    matches, classes, dirs, files_seen, corpus_count = scan(repo, game_dir, game_exe)
    args.private_out.parent.mkdir(parents=True, exist_ok=True)
    rows = sorted(matches, key=lambda m: (m.path, m.line, m.kind, m.corpus, -m.length))
    with args.private_out.open("w", encoding="utf-8", newline="\n") as f:
        for m in rows:
            f.write(f"{m.path}:{m.line}\t{m.kind}\t{m.length}\t{m.corpus}\t{m.classification}\t{'tier2' if m.tier2 else ''}\n")
    # stdout contains only permitted location/match metadata.
    for m in rows:
        print(f"{m.path}:{m.line}\t{m.kind}\t{m.length}\t{m.corpus}\t{m.classification}\t{'tier2' if m.tier2 else ''}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
