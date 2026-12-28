# SPDX-License-Identifier: GPL-3.0-or-later
"""Count the lines of published text that must not go public: paths, keep-out references, work-log chatter.

usage: python tools/docs_privacy_scan.py [TREE] [--private-names FILE] [--text FILE] [--list]

Why: the release checklist requires that no published document carries a machine path, a reference to material
on the keep-out list, a work-log note or a named saved game. The same conditions can be checked by eye once and
then rot; this tool counts them so a rewrite can be measured. It prints file names and counts only - never the
matched text, a saved-game name or a private term.

What it finds (per line, counted once per category)
  identifier  restricted title, publisher/developer, store, executable and install-folder names; no exceptions
  path        a drive-letter path (X:\\...), a UNC path, or a /c/Users/ path                        always a finding
  keepout     a reference to material on the keep-out list: re/notes, re/original, re/extract,     always
              re/dumps, ghidra_projN, ghidra_scripts, ghidra.ps1, names.csv, *_gold, golden.txt,
              *.gold. A tool name alone (the decompiler's name, an emulator script's name) is not
              kept-out material and is allowed; the paths to the analysis project and its scripts
              are not.
  worklog     a hand-over or agent note: "hand-off", "handover", "next run", "helper agent",        always
              "subagent", "coordinator". Iteration ids ("run 73") are provenance, not private data,
              and are allowed: the project rule is counts, ids and addresses only.
  save-shape  text shaped like a saved-game slot name: "Week 25.011" (two or three digits after       always
              the dot). It cannot name the developer's saves, so it is a shape rule, not a list.
  private     a term from --private-names (one per line, kept OUTSIDE the repository: the developer's
              saves, the previous author's name, any name that must not be published). Without that      n/a
              file this category reports nothing - public-safety of names is only as good as the list.

What it cannot find: a private name that is not on your list, game data (tables, strings, art) inside a doc,
wrong facts, or a screenshot. It is the mechanical part of gate G6 (docs review), not the whole review.

Exit codes: 0 nothing found; 1 findings; 2 usage error (missing TREE, unreadable private list).

The tree is scanned as `docs/**/*.md` plus the root files README.md, README-SOURCE.txt and RELEASE_NOTES.md.
Paths that the keep-out list forbids publishing are skipped (they are not part of a public tree anyway), and
two files are allowed on purpose: `docs/keep-out.md` (it defines the policy and must name the paths) and
`tools/public_guard.py` (the guard's own source).
"""
from __future__ import annotations

import argparse
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
ROOT_TEXTS = ('README.md', 'README-SOURCE.txt', 'RELEASE_NOTES.md')
ALLOW = {
    'docs/keep-out.md': 'defines the keep-out policy, so it must name the kept-out paths',
    'tools/public_guard.py': 'the guard itself, which lists the patterns',
}
BS = re.escape('\\')
IDENTIFIER_ALLOW = {}  # Public title/publisher/store/path exceptions; this must stay empty.
# Owner, 2026-12-24: only the README may name the game (title only); see tools/public_guard.py TITLE_ALLOW.
TITLE_ALLOW = {'README.md'}
CATEGORIES = {
    'title': re.compile(r'\bGang' + 'sters' + r'\s*[:–—-]\s*Organized' + r' Crime\b', re.I),
    'identifier': re.compile(r'\bGang' + r'sters Map Editor\b|'
                             r'\b(?:window(?: title)?|caption|application title)\s*(?:is|[:=])?\s*[\"“]?Gang' + r'sters\b|'
                             r'\bHot' + r'house(?: Creations)?\b|\bEi' + r'dos\b|'
                             r'\bG' + 'O' + r'G(?: Galaxy)?\b|\bSte' + r'am\b|\bgang' + r'sters\.exe\b|'
                             r'\bGames[\\/]+Gang' + r'sters\b', re.I),
    'path': re.compile(r'(?<![A-Za-z])[A-Za-z]:[' + BS + r'/]|' + BS + BS + r'[A-Za-z0-9._-]+' + BS + r'|/c/Users/', re.I),
    'keepout': re.compile(r'\bre/(?:notes|original|extract|dumps)\b|\bghidra_(?:proj\d*|scripts)\b|\bghidra\.ps1\b|'
                          r'\bnames\.csv\b|_gold\b|\bgolden\.txt\b|\.gold\b', re.I),
    'worklog': re.compile(r'\bhand-?off\b|\bhandover\b|\bnext run\b|\bhelper agent\b|\bsubagent\b|\bcoordinator\b', re.I),
    'save-shape': re.compile(r'\bWeek \d{1,3}\.\d{2,3}\b'),
}


def skip(rel):
    """The reason a path is not scanned (keep-out or deliberate allow), or None."""
    low = rel.lower()
    for prefix in ('re/', 'crates/sim/tests/', 'tools/ghidra_scripts/', 'tools/smk_oracle/', 'tools/audio_cases/',
                   'docs/release/'):
        if low.startswith(prefix):
            return 'keep-out'
    if rel in ALLOW:
        return ALLOW[rel]
    name = low.rsplit('/', 1)[-1]
    for pattern in ('*_gold*', '*.gold', 'golden.txt'):
        if pathlib.PurePosixPath(name).match(pattern) or pathlib.PurePosixPath(low).match(pattern):
            return 'keep-out'
    return None


def read_private_names(path):
    names = []
    for line in path.read_text(encoding='utf-8', errors='replace').splitlines():
        term = line.strip()
        if term and not term.startswith('#'):
            names.append(term)
    return names


def scan_texts(texts, names):
    """{rel: {category: lines}} for the given {rel: text} and private names."""
    findings = {}
    for rel, text in texts.items():
        if rel in IDENTIFIER_ALLOW:
            continue
        counts = {}
        for number, line in enumerate(text.splitlines(), 1):
            hit = [category for category, rx in CATEGORIES.items()
                   if rx.search(line) and not (category == 'title' and rel in TITLE_ALLOW)]
            if any(term.casefold() in line.casefold() for term in names):
                hit.append('private')
            if hit:
                counts.setdefault(tuple(hit), []).append(number)
        if counts:
            findings[rel] = counts
    return findings


def candidate_texts(tree):
    tree = pathlib.Path(tree)
    texts = {}
    for path in sorted((tree / 'docs').rglob('*.md')):
        rel = path.relative_to(tree).as_posix()
        if skip(rel) is None:
            texts[rel] = path.read_text(encoding='utf-8', errors='replace')
    for name in ROOT_TEXTS:
        path = tree / name
        rel = path.relative_to(tree).as_posix()
        if path.is_file() and skip(rel) is None:
            texts[rel] = path.read_text(encoding='utf-8', errors='replace')
    return texts


def report(findings, label):
    per_category = {}
    for rel in sorted(findings):
        total = 0
        detail = []
        for categories, lines in sorted(findings[rel].items()):
            total += len(lines)
            detail.append('%s %d' % ('+'.join(categories), len(lines)))
            for category in categories:
                per_category[category] = per_category.get(category, 0) + len(lines)
        print('%s: %d line(s): %s' % (rel, total, ', '.join(detail)))
    print('%s: %d file(s) with findings; lines by category: %s'
          % (label, len(findings), ', '.join('%s %d' % (k, per_category[k]) for k in sorted(per_category)) or 'none'))
    return 1 if findings else 0


def main(argv):
    ap = argparse.ArgumentParser(description='Count published text that must not go public (counts only).')
    ap.add_argument('tree', nargs='?', default=str(ROOT), help='tree to scan (default: this repository)')
    ap.add_argument('--private-names', help='file of terms that must not be published, one per line (keep it outside the repo)')
    ap.add_argument('--text', help='scan one file instead of a tree')
    ap.add_argument('--list', action='store_true', help='print the categories and the allowed files, then exit')
    args = ap.parse_args(argv)
    if args.list:
        for name, rx in CATEGORIES.items():
            detail = 'restricted names (spellings suppressed)' if name == 'identifier' else rx.pattern
            print('%-10s %s' % (name, detail))
        for rel, why in ALLOW.items():
            print('allow      %s (%s)' % (rel, why))
        return 0
    if not pathlib.Path(args.tree).is_dir() and not args.text:
        print('docs_privacy_scan: not a folder: %s' % args.tree)
        return 2
    names = []
    if args.private_names:
        try:
            names = read_private_names(pathlib.Path(args.private_names))
        except OSError as exc:
            print('docs_privacy_scan: cannot read the private name list: %s' % exc)
            return 2
    if args.text:
        path = pathlib.Path(args.text)
        if not path.is_file():
            print('docs_privacy_scan: not a file: %s' % path)
            return 2
        texts = {path.as_posix(): path.read_text(encoding='utf-8', errors='replace')}
        label = 'docs_privacy_scan (one file)'
    else:
        texts = candidate_texts(args.tree)
        label = 'docs_privacy_scan (%d file(s), %d private term(s))' % (len(texts), len(names))
    return report(scan_texts(texts, names), label)


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
