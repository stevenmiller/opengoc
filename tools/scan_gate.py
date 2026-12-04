#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Fast content gate: scan only the files a branch changes against a base ref (default `main`).

The full scan (`tools/source_text_scan.py`) reads every source file and rebuilds the install corpus; on this machine
that is about a minute. This gate keeps the same matching rules and corpus but only parses the files the branch
would add or change, so a lane can run it before every report:

    python tools/scan_gate.py                      # working tree + index vs main, plus untracked files
    python tools/scan_gate.py --branch HEAD        # the commits of the current branch vs main
    python tools/scan_gate.py --branch stevenmiller/lane-render   # what another branch would add if merged

Run it at the root of the worktree to check (or from any sub folder: the git top level is used).

It prints the **unreviewed** records (`path:line`, kind, length, corpus source) and a summary, never the matched
text; exit 0 when there are none, 1 when there are, 2 when it cannot run (no install, not a git repository, git
failed). A record whose `(path, literal hash)` has a line in `tools/source_scan_reviewed.tsv` is reviewed and not
counted; `python tools/source_text_scan.py --hash TEXT` prints such a key.

With `--hunks` it scans only the lines the branch adds or changes (its own edits), not every line of a file it
touched: the answer to "what would this branch add". Without it a touched file is scanned whole, which is the stricter
reading of the pre-report rule.

With `--quoted` it also checks the quoted spans of comment and doc lines (the full gate's bit 32): a sentence of the
original quoted inside a longer line, which the whole-item scan cannot see.

The install comes from `--game-dir` or `OPENGOC_GAME_DIR`. Its decoded corpus is cached outside the repository (in the
system temp folder by default) and keyed by the install's file list, sizes and modification times, so a repeat run
takes seconds; `--no-cache` rebuilds it, `--cache-dir` moves the cache. `--all` prints every record (reviewed and
engine strings too) for debugging.
"""
from __future__ import annotations

import argparse
import hashlib
import os
import pickle
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import source_text_scan as scan  # noqa: E402

EXIT_OK, EXIT_HITS, EXIT_ERROR = 0, 1, 2
NO_WINDOW = subprocess.CREATE_NO_WINDOW if os.name == 'nt' else 0
CORPUS_SUFFIXES = {'.xtx', '.dat', '.idx', '.exe', '.hor', '.ver', '.txt'}
CACHE_NAME = 'opengoc-scan-gate'


def git(repo: Path, *args: str) -> str:
    """stdout of a git command, stripped; raises RuntimeError with its stderr when it fails."""
    proc = subprocess.run(['git', '-C', str(repo)] + list(args), capture_output=True, text=True, creationflags=NO_WINDOW)
    if proc.returncode != 0:
        raise RuntimeError('git %s: %s' % (' '.join(args), (proc.stderr or proc.stdout).strip()))
    return proc.stdout.strip()


def repo_root(start: Path) -> Path:
    proc = subprocess.run(['git', '-C', str(start), 'rev-parse', '--show-toplevel'], capture_output=True, text=True, creationflags=NO_WINDOW)
    if proc.returncode != 0:
        raise RuntimeError('not a git work tree: %s' % start)
    return Path(proc.stdout.strip())


def changed_files(repo: Path, ref: str, branch: str | None) -> list[str]:
    """Repo-relative paths the branch changes: the committed range `ref...branch` or, without `--branch`, the working
    tree and index against `ref` plus the untracked (non-ignored) files."""
    if branch:
        listing = git(repo, 'diff', '--name-only', '%s...%s' % (ref, branch))
        rels = [line.strip() for line in listing.splitlines() if line.strip()]
    else:
        listing = git(repo, 'diff', '--name-only', ref)
        rels = [line.strip() for line in listing.splitlines() if line.strip()]
        listing = git(repo, 'ls-files', '--others', '--exclude-standard')
        rels += [line.strip() for line in listing.splitlines() if line.strip()]
    seen: set[str] = set()
    out: list[str] = []
    for rel in rels:
        rel = rel.replace('\\', '/')
        if rel not in seen:
            seen.add(rel)
            out.append(rel)
    return sorted(out)


def changed_hunks(repo: Path, ref: str, branch: str | None) -> dict[str, set[int]]:
    """New-side line numbers of the added/changed lines per file: the branch's own edits, not the whole file. With no
    `--branch`, the working tree and index against `ref` (untracked files are taken whole by the caller)."""
    base = '%s...%s' % (ref, branch) if branch else ref
    diff = git(repo, 'diff', '-U0', '--no-color', '--no-ext-diff', '--relative', base)
    hunks: dict[str, set[int]] = {}
    rel = None
    for line in diff.splitlines():
        if line.startswith('+++ '):
            target = line[4:].strip()
            rel = target[2:] if target.startswith('b/') else target
            if rel == '/dev/null':
                rel = None
        elif rel and line.startswith('@@'):
            # @@ -a,b +c,d @@
            try:
                plus = line.split('+', 1)[1].split(' ', 1)[0]
                start, _, count = plus.partition(',')
                first = int(start)
                n = int(count) if count else 1
            except (IndexError, ValueError):
                continue
            if n:
                hunks.setdefault(rel, set()).update(range(first, first + n))
    return hunks


def restrict_to_hunks(text: str, keep: set[int]) -> str:
    """The same text with every line whose number is not in `keep` blanked out (line numbers stay correct)."""
    lines = text.split(chr(10))
    return chr(10).join(line if (i + 1) in keep else '' for i, line in enumerate(lines))


def install_fingerprint(game: Path) -> str:
    """sha1 over the install files the corpus reads (path, size, modification time), so a changed install invalidates
    the cache."""
    h = hashlib.sha1()
    h.update(str(game).encode('utf-8', 'replace'))
    n = 0
    if game.is_dir():
        for path in sorted(p for p in game.rglob('*') if p.is_file() and p.suffix.lower() in CORPUS_SUFFIXES):
            st = path.stat()
            h.update(('%s|%d|%d' % (path.relative_to(game).as_posix(), st.st_size, st.st_mtime_ns)).encode('utf-8', 'replace'))
            n += 1
    h.update(b'|%d' % n)
    return h.hexdigest()


def load_corpus(game: Path, cache_dir: Path | None):
    """(texts, numbers) of the install corpus, from the cache when its fingerprint matches."""
    texts: list[scan.CorpusText] = []
    numbers: list[tuple[str, tuple[int, ...]]] = []
    if cache_dir is None:
        built, nums = scan.corpus_from_install(game)
        return built, nums
    cache_dir.mkdir(parents=True, exist_ok=True)
    key = hashlib.sha1(str(game).encode('utf-8', 'replace')).hexdigest()[:16]
    cache_file = cache_dir / ('corpus-%s.pkl' % key)
    fingerprint = install_fingerprint(game)
    if cache_file.is_file():
        try:
            with cache_file.open('rb') as f:
                blob = pickle.load(f)
            if blob.get('fingerprint') == fingerprint:
                texts = [scan.CorpusText(source, text) for source, text in blob['texts']]
                numbers = [(source, tuple(run)) for source, run in blob['numbers']]
                return texts, numbers
        except (OSError, pickle.PickleError, KeyError, ValueError, EOFError):
            pass  # a broken or stale cache is rebuilt below
    texts, numbers = scan.corpus_from_install(game)
    with cache_file.open('wb') as f:
        pickle.dump({'fingerprint': fingerprint,
                     'texts': [(c.source, c.text) for c in texts],
                     'numbers': [(source, list(run)) for source, run in numbers]}, f, protocol=4)
    return texts, numbers


def read_sources(repo: Path, rels: list[str], branch: str | None, log,
                 hunks: dict[str, set[int]] | None = None) -> list[tuple[str, str]]:
    """(rel, text) of the changed files: the branch's own version with `--branch`, else the working tree's. With
    `hunks`, only the lines the change adds are kept (the rest blanked; untracked files are whole)."""
    out: list[tuple[str, str]] = []
    for rel in rels:
        if Path(rel).suffix.lower() not in scan.TEXT_EXTS:
            continue
        if branch:
            proc = subprocess.run(['git', '-C', str(repo), 'show', '%s:%s' % (branch, rel)], capture_output=True, creationflags=NO_WINDOW)
            if proc.returncode != 0:
                log('scan gate: %s: not in %s (deleted or renamed)' % (rel, branch))
                continue
            text = proc.stdout.decode('utf-8', 'replace')
        else:
            path = repo / rel
            if not path.is_file():
                continue
            text = path.read_text(encoding='utf-8', errors='replace')
        if hunks is not None and rel in hunks:
            text = restrict_to_hunks(text, hunks[rel])
        out.append((rel, text))
    return out


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description='Scan only the files a branch changes, for unreviewed install text.')
    ap.add_argument('--game-dir', help='read-only install (default: OPENGOC_GAME_DIR)')
    ap.add_argument('--ref', default='main', help='base ref to compare against (default main)')
    ap.add_argument('--branch', help='use this ref\'s committed range `--ref...--branch` (its own file contents)')
    ap.add_argument('--cache-dir', help='where the decoded corpus cache lives (default: a folder in the temp dir)')
    ap.add_argument('--no-cache', action='store_true', help='build the corpus from the install every run')
    ap.add_argument('--all', action='store_true', help='print every record, not only the unreviewed ones')
    ap.add_argument('--hunks', action='store_true',
                    help='scan only the lines the change adds (its own edits), not the whole changed file')
    ap.add_argument('--quoted', action='store_true',
                    help="also check the quoted spans of comment and doc lines (the full gate's bit 32)")
    args = ap.parse_args(argv)

    def log(msg: str) -> None:
        print(msg)

    try:
        repo = repo_root(Path.cwd())
        rels = changed_files(repo, args.ref, args.branch)
    except (RuntimeError, OSError) as exc:
        print('scan gate: cannot list the changes: %s' % exc)
        return EXIT_ERROR

    what = '%s...%s' % (args.ref, args.branch) if args.branch else '%s, working tree and untracked' % args.ref
    log('scan gate: %s: %d changed file(s)%s' % (what, len(rels), ', added lines only' if args.hunks else ''))
    if not rels:
        log('scan gate: nothing to scan (0 changed file(s))')
        return EXIT_OK
    hunks = None
    if args.hunks:
        try:
            hunks = changed_hunks(repo, args.ref, args.branch)
        except RuntimeError as exc:
            print('scan gate: cannot list the changed lines: %s' % exc)
            return EXIT_ERROR
    files = read_sources(repo, rels, args.branch, log, hunks)
    if not files:
        log('scan gate: no changed .rs/.py/.txt/.md file to scan')
        return EXIT_OK

    game = args.game_dir or os.environ.get('OPENGOC_GAME_DIR')
    if not game:
        print('scan gate: no install: pass --game-dir or set OPENGOC_GAME_DIR')
        return EXIT_ERROR
    game_path = Path(game)
    cache_dir: Path | None = None
    if not args.no_cache:
        cache_dir = Path(args.cache_dir) if args.cache_dir else Path(tempfile.gettempdir()) / CACHE_NAME
        inside = cache_dir.resolve() == repo.resolve() or repo.resolve() in cache_dir.resolve().parents
        if inside:
            print('scan gate: the cache folder must stay outside the repository; using no cache')
            cache_dir = None
    try:
        texts, numbers = load_corpus(game_path, cache_dir)
        indexes = scan.Indexes(texts, numbers)
    except Exception as exc:  # noqa: BLE001 - report, never pretend the scan passed
        print('scan gate: cannot read the install (%s: %s)' % (type(exc).__name__, exc))
        return EXIT_ERROR

    matches, files_seen = scan.scan_texts(repo, game_path, files, indexes=indexes)
    if args.quoted:
        patterns = scan.keepout_patterns(repo)
        reviewed = scan.load_reviewed(repo)
        for rel, text in files:
            if Path(rel).suffix.lower() in scan.TEXT_EXTS and not scan.is_keepout(rel, patterns):
                matches.extend(scan.quoted_matches_text(rel, text, indexes, reviewed))
    rows = sorted(matches, key=lambda m: (m.path, m.line, m.kind, m.corpus, -m.length))
    open_rows = [m for m in rows if m.classification == 'content candidate']
    shown = rows if args.all else open_rows
    for m in shown:
        print('%s:%d\t%s\t%d\t%s\t%s' % (m.path, m.line, m.kind, m.length, m.corpus, m.classification))
    locations = len({(m.path, m.line) for m in open_rows})
    quoted_open = sum(1 for m in open_rows if m.kind.startswith('quoted'))
    extra = (', %d of them quoted spans' % quoted_open) if args.quoted else ''
    log('scan gate: %d file(s) checked against %d corpus text(s); %d match record(s), %d unreviewed at %d location(s)%s'
        % (files_seen, len(texts), len(rows), len(open_rows), locations, extra))
    if open_rows:
        print('scan gate: FAILED - convert the text to a run-time read, or add one line per literal to '
              'tools/source_scan_reviewed.tsv with a specific reason '
              "(`python tools/source_text_scan.py --hash TEXT` prints the key)")
        return EXIT_HITS
    log('scan gate: OK - no unreviewed record in the changed files')
    return EXIT_OK


if __name__ == '__main__':
    raise SystemExit(main(sys.argv[1:]))
