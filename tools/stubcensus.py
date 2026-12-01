# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 35 M: stub census of the Rust sim (docs/systems/stubs_run35.md).

    python -I tools/stubcensus.py count <crate src dir>            markers per module (TODO(verify), TODO, stub, ...)
    python -I tools/stubcensus.py instrument <crate src dir>       ONLY IN A THROW-AWAY COPY: rewrites the sources

`instrument` puts a counter call `crate::census_probe::hit(<id>);` at every marker it can place as a statement (a
comment line or a statement line with a marker, in a block of a function body) and at the start of every function
whose body or doc comment holds a marker it could not place; it writes `census_probe.rs` (thread-local counters,
`SITES`, `take()`) and adds `pub mod census_probe;` to lib.rs. A census test then reads `census_probe::take()` per
thread (per file run). Markers: "stub" (`stubs.hit(`, `Status::Stub`, comments with stub / not modelled / not
ported / not implemented / TODO(port)), "verify" (TODO(verify)), "todo" (any other TODO).
"""
import os
import re
import sys

STUB_RE = re.compile(r"\bstub|not modell?ed|not ported|not implemented|TODO\(port\)", re.I)
VERIFY_RE = re.compile(r"TODO\(verify\)")
TODO_RE = re.compile(r"\bTODO\b")
CODE_STUB_RE = re.compile(r"\bstubs\.hit\(|Status::Stub\b")
IDENT = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")


def lex(src):
    """Tokens (kind, text, line, offset) and comments {line: text}; doc comments are kept apart."""
    toks, comments, docs = [], {}, set()
    i, n, line = 0, len(src), 1
    while i < n:
        c = src[i]
        if c == "\n":
            line += 1
            i += 1
        elif c in " \t\r":
            i += 1
        elif src.startswith("//", i):
            j = src.find("\n", i)
            j = n if j < 0 else j
            txt = src[i:j]
            comments[line] = comments.get(line, "") + txt
            if txt.startswith("///") or txt.startswith("//!"):
                docs.add(line)
            i = j
        elif src.startswith("/*", i):
            depth, j = 1, i + 2
            while j < n and depth:
                if src.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif src.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                else:
                    j += 1
            for k, l in enumerate(src[i:j].split("\n")):
                comments[line + k] = comments.get(line + k, "") + l
            line += src.count("\n", i, j)
            i = j
        elif c == '"' or (c in "br" and re.match(r'(b?r#*"|b")', src[i:i + 8])):
            m = re.match(r'(b?)(r)(#*)"', src[i:i + 12])
            if m:
                close = '"' + m.group(3)
                j = src.find(close, i + len(m.group(0)))
                j = j + len(close)
            else:
                j = i + (2 if c == "b" else 1)
                while src[j] != '"':
                    j += 2 if src[j] == "\\" else 1
                j += 1
            toks.append(("lit", src[i:j], line, i))
            line += src.count("\n", i, j)
            i = j
        elif c == "'":
            m = re.match(r"'(\\u\{[0-9a-fA-F]+\}|\\x[0-9a-fA-F]{2}|\\.|[^\\'])'", src[i:i + 12])
            if m:
                toks.append(("lit", m.group(0), line, i))
                i += len(m.group(0))
            else:
                m = re.match(r"'[A-Za-z_][A-Za-z0-9_]*", src[i:])
                toks.append(("life", m.group(0), line, i))
                i += len(m.group(0))
        elif c == "b" and src.startswith("b'", i):
            m = re.match(r"b'(\\x[0-9a-fA-F]{2}|\\.|[^\\'])'", src[i:i + 8])
            toks.append(("lit", m.group(0), line, i))
            i += len(m.group(0))
        elif c.isalpha() or c == "_":
            m = IDENT.match(src, i)
            toks.append(("id", m.group(0), line, i))
            i = m.end()
        elif c.isdigit():
            m = re.match(r"[0-9][0-9A-Za-z_]*(\.[0-9][0-9A-Za-z_]*)?", src[i:])
            t = m.group(0)
            if src.startswith("..", i + len(t.split(".")[0])) and "." in t:
                t = t.split(".")[0]
            toks.append(("lit", t, line, i))
            i += len(t)
        else:
            for p in ("=>", "->", "::", "..=", "...", ".."):
                if src.startswith(p, i):
                    toks.append(("p", p, line, i))
                    i += len(p)
                    break
            else:
                toks.append(("p", c, line, i))
                i += 1
    return toks, comments, docs


def classify(text):
    if VERIFY_RE.search(text):
        return "verify"
    if STUB_RE.search(text):
        return "stub"
    if TODO_RE.search(text):
        return "todo"
    return None


def markers(src, toks, comments, docs):
    """{line: kind}: comment markers and code markers."""
    out = {}
    for l, t in comments.items():
        k = classify(t)
        if k:
            out[l] = k
    for k, l in enumerate(src.split("\n"), 1):
        code = l.split("//")[0]
        if CODE_STUB_RE.search(code):
            out[k] = "stub"
    return out


BLOCK_KW = {"if", "else", "while", "for", "loop", "unsafe"}
NOBLOCK_KW = {"impl", "trait", "mod", "struct", "enum", "union", "match", "macro_rules"}


def analyse(toks):
    """Per '{' token index: 'fn' / 'block' / 'other'; fn bodies [(name, open idx, close idx, fn line, const)]."""
    kind, pair, stack, fns = {}, {}, [], []
    # matching braces
    for i, t in enumerate(toks):
        if t[0] == "p" and t[1] in "{([":
            stack.append(i)
        elif t[0] == "p" and t[1] in "})]":
            if stack:
                pair[stack.pop()] = i
    # fn bodies
    for i, t in enumerate(toks):
        if t[0] == "id" and t[1] == "fn" and i + 1 < len(toks) and toks[i + 1][0] == "id":
            const = any(toks[k][1] == "const" for k in range(max(0, i - 3), i))
            depth, j = 0, i + 2
            while j < len(toks):
                tt = toks[j]
                if tt[0] == "p" and tt[1] in "([":
                    j = pair.get(j, j) + 1
                    continue
                if tt[0] == "p" and tt[1] == "<":
                    depth += 1
                elif tt[0] == "p" and tt[1] == ">" and toks[j - 1][1] != "-":
                    depth -= 1
                elif tt[0] == "p" and tt[1] == ";" and depth <= 0:
                    j = -1
                    break
                elif tt[0] == "p" and tt[1] == "{" and depth <= 0:
                    break
                j += 1
            if j > 0 and j < len(toks) and j in pair:
                kind[j] = "fn"
                fns.append((toks[i + 1][1], j, pair[j], t[2], const))
    # other braces
    for i, t in enumerate(toks):
        if not (t[0] == "p" and t[1] == "{") or i in kind:
            continue
        prev = toks[i - 1] if i else ("p", ";", 0, 0)
        if prev[1] in ("=>", "=", "|") or (prev[0] == "p" and prev[1] in ";{}") or (prev[0] == "id" and prev[1] in ("else", "loop", "unsafe", "move")):
            kind[i] = "block"
            continue
        if prev[0] == "life" or (prev[0] == "p" and prev[1] == ":" and i >= 2 and toks[i - 2][0] == "life"):
            kind[i] = "block"
            continue
        ids, j = set(), i - 1
        while j >= 0:
            tt = toks[j]
            if tt[0] == "p" and tt[1] in ")]}":
                # skip a balanced group backwards
                d, k = 0, j
                while k >= 0:
                    if toks[k][0] == "p" and toks[k][1] in ")]}":
                        d += 1
                    elif toks[k][0] == "p" and toks[k][1] in "([{":
                        d -= 1
                        if d == 0:
                            break
                    k -= 1
                if tt[1] == "}":
                    # a closed block: stop unless it is a group inside the condition (rare): stop
                    break
                j = k - 1
                continue
            if tt[0] == "p" and tt[1] in (";", "{", "=>", ","):
                break
            if tt[0] == "id":
                ids.add(tt[1])
            j -= 1
        if ids & NOBLOCK_KW:
            kind[i] = "other"
        elif ids & BLOCK_KW:
            kind[i] = "block"
        else:
            kind[i] = "other"
    return kind, pair, fns


def instrument_file(path, src, sites, rel):
    toks, comments, docs = lex(src)
    mk = markers(src, toks, comments, docs)
    if not mk:
        return src, 0
    kind, pair, fns = analyse(toks)
    # macro_rules ranges (skip)
    skip = []
    for i, t in enumerate(toks):
        if t[1] == "macro_rules" and i + 3 < len(toks):
            for j in range(i, min(i + 5, len(toks))):
                if toks[j][1] in "{([" and j in pair:
                    skip.append((toks[j][2], toks[pair[j]][2]))
                    break
    # line -> first token index on/after that line
    first_on = {}
    for i, t in enumerate(toks):
        first_on.setdefault(t[2], i)
    lines_with_tok = sorted(first_on)
    import bisect

    def next_tok(line):
        k = bisect.bisect_left(lines_with_tok, line)
        return first_on[lines_with_tok[k]] if k < len(lines_with_tok) else None

    def enclosing(ti):
        """Innermost '{' token index open at token ti, and whether a fn body encloses it."""
        best, in_fn = None, None
        for o, c in pair.items():
            if toks[o][1] == "{" and o < ti <= c:
                if best is None or o > best:
                    best = o
                if kind.get(o) == "fn" and (in_fn is None or o > in_fn[0]):
                    in_fn = (o, c)
        return best, in_fn

    lines = src.split("\n")
    line_probe = {}  # line -> site ids (inserted before the line)
    fn_probe = {}  # fn open token -> site ids
    fn_sorted = sorted(fns, key=lambda f: f[1])
    for l in sorted(mk):
        if any(a <= l <= b for a, b in skip):
            continue
        k = mk[l]
        site = "%s:%d %s" % (rel, l, k)
        code = lines[l - 1].split("//")[0].strip()
        ti = next_tok(l) if not code else first_on.get(l)
        placed = False
        if ti is not None and l not in docs:
            prev = toks[ti - 1] if ti else None
            tok = toks[ti]
            o, in_fn = enclosing(ti)
            nxt_bad = tok[0] == "p" and tok[1] not in ("{", "(", "*", "#", "}") or (tok[0] == "id" and tok[1] in ("else", "as"))
            if tok[1] == "}" and prev is not None and prev[1] == "}":
                nxt_bad = True
            if code and toks[ti][2] != l:
                nxt_bad = True
            if (in_fn and o is not None and kind.get(o) in ("fn", "block") and prev is not None and prev[0] == "p"
                    and prev[1] in (";", "{", "}") and not nxt_bad and not toks[ti][1] == "fn"):
                # the insertion line: the comment line itself when the code line is pure comment, else the code line
                at = l if not code else l
                # a comment followed by more comment lines: insert before the first token's line is not needed
                line_probe.setdefault(at, []).append(len(sites))
                sites.append(site)
                placed = True
        if not placed:
            # the function holding the line, or the one the doc comment / comment block precedes
            holder = None
            for f in fn_sorted:
                if toks[f[1]][2] <= l <= toks[f[2]][2]:
                    holder = f  # innermost = last that contains (sorted by open)
            if holder is None:
                # comment lines directly before a fn
                for f in fn_sorted:
                    if f[3] > l:
                        between = lines[l:f[3] - 1]
                        if all((not s.strip()) or s.strip().startswith(("//", "#[", "pub", "#!")) for s in between):
                            holder = f
                        break
            if holder is None or holder[4]:
                continue
            fn_probe.setdefault(holder[1], []).append(len(sites))
            sites.append(site + " (fn %s)" % holder[0])
    # apply: fn probes after the '{' of the body, line probes before the line
    out = list(lines)
    ins_after = {}
    for o, ids in fn_probe.items():
        t = toks[o]
        ins_after.setdefault((t[2], t[3]), []).extend(ids)
    # character-offset insertion for fn probes
    for (ln, off), ids in sorted(ins_after.items(), key=lambda x: -x[0][1]):
        line_start = src.rfind("\n", 0, off) + 1
        col = off - line_start
        s = out[ln - 1]
        out[ln - 1] = s[:col + 1] + " " + " ".join("crate::census_probe::hit(%d);" % i for i in ids) + s[col + 1:]
    for ln in sorted(line_probe, reverse=True):
        s = out[ln - 1]
        ind = s[:len(s) - len(s.lstrip())]
        out.insert(ln - 1, ind + " ".join("crate::census_probe::hit(%d);" % i for i in line_probe[ln]))
    return "\n".join(out), len(line_probe) + len(fn_probe)


def rs_files(root):
    for d, _, fs in os.walk(root):
        for f in sorted(fs):
            if f.endswith(".rs"):
                yield os.path.join(d, f)


def instrument(root):
    sites = []
    nfile = 0
    for p in sorted(rs_files(root)):
        rel = os.path.relpath(p, root).replace("\\", "/")
        if rel == "census_probe.rs":
            continue
        src = open(p, encoding="utf-8", newline="").read()
        crlf = "\r\n" in src
        s = src.replace("\r\n", "\n")
        new, k = instrument_file(p, s, sites, rel)
        if k:
            nfile += 1
            if crlf:
                new = new.replace("\n", "\r\n")
            open(p, "w", encoding="utf-8", newline="").write(new)
    with open(os.path.join(root, "census_probe.rs"), "w", encoding="utf-8") as f:
        f.write("//! Generated by tools/stubcensus.py instrument (run 35 M); not for git.\n")
        f.write("use std::cell::RefCell;\n")
        f.write("pub static SITES: [&str; %d] = [\n" % len(sites))
        for s in sites:
            f.write("    %s,\n" % ('"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'))
        f.write("];\n")
        f.write("thread_local! { static C: RefCell<Vec<u64>> = RefCell::new(vec![0; %d]); }\n" % len(sites))
        f.write("#[inline(always)]\npub fn hit(i: usize) { C.with(|c| c.borrow_mut()[i] += 1) }\n")
        f.write("pub fn take() -> Vec<u64> { C.with(|c| std::mem::replace(&mut *c.borrow_mut(), vec![0; %d])) }\n" % len(sites))
    lib = os.path.join(root, "lib.rs")
    s = open(lib, encoding="utf-8", newline="").read()
    if "pub mod census_probe;" not in s:
        nl = "\r\n" if "\r\n" in s else "\n"
        i = s.find("pub mod ")
        s = s[:i] + "pub mod census_probe;" + nl + s[i:]
        open(lib, "w", encoding="utf-8", newline="").write(s)
    print("instrumented %d sites in %d files" % (len(sites), nfile))


def count(root):
    rows = {}
    for p in sorted(rs_files(root)):
        rel = os.path.relpath(p, root).replace("\\", "/")
        mod = rel[:-3] if "/" not in rel else rel.split("/")[0] + "/"
        src = open(p, encoding="utf-8").read()
        r = rows.setdefault(mod, [0, 0, 0, 0, 0])
        r[0] += len(VERIFY_RE.findall(src))
        r[1] += len(TODO_RE.findall(src)) - len(VERIFY_RE.findall(src))
        r[2] += len(re.findall(r"\bstubs\.hit\(", src))
        r[3] += len(re.findall(r"not modell?ed|not ported", src, re.I))
        r[4] += len(re.findall(r"Status::(Stub|Partial)\b", src))
    tot = [sum(r[k] for r in rows.values()) for k in range(5)]
    print("| module | TODO(verify) | other TODO | stubs.hit( | not modelled / not ported | Status::Stub / Partial |")
    print("|---|--:|--:|--:|--:|--:|")
    for m, r in sorted(rows.items(), key=lambda x: (-sum(x[1]), x[0])):
        if sum(r):
            print("| %s | %s |" % (m, " | ".join(str(v) for v in r)))
    print("| **total** | %s |" % " | ".join("**%d**" % v for v in tot))


def report(files):
    """Sums the census tsv files (crates/sim/tests/run35_census.rs in the instrumented copy) over the worlds."""
    tot = {}
    for p in files:
        for line in open(p, encoding="utf-8"):
            t = line.rstrip(chr(10)).split(chr(9))
            if t[0] == "ticks":
                continue
            key, n = (t[0], chr(9).join(t[1:-1])), int(t[-1])
            r = tot.setdefault(key, [0, 0])
            r[0] += n
            r[1] += 1
    for kind, title in (("stub", "TickState stub counters"), ("step", "week step records (Partial / Stub)"), ("probe", "probes")):
        rows = sorted(((k[1], v) for k, v in tot.items() if k[0] == kind), key=lambda x: -x[1][0])
        print("## %s (%d)" % (title, len(rows)))
        for name, (n, w) in rows:
            if kind == "probe" and " verify" in name and n < 1:
                continue
            print("%12d %2d  %s" % (n, w, name))


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "report":
        report(sys.argv[2:])
    else:
        {"instrument": instrument, "count": count}[cmd](sys.argv[2])
