# SPDX-License-Identifier: GPL-3.0-or-later
"""Build a candidate public tree from this repository, then check it.

usage: python tools/make_public_tree.py OUT [--tree DIR [--tracked-or-untracked]] [--ref REF]
                                            [--game-dir DIR] [--game-exe FILE] [--skip-scan] [--report FILE]

What it does
  1. Collects the files that would be published: by default `git archive <ref>` (HEAD) of this repository;
     with `--tree DIR` the files of that working tree (its HEAD, plus, with `--tracked-or-untracked`, the
     files `git ls-files` and `git ls-files --others --exclude-standard` report - the mode to use before the
     baseline commit, when most sources are still untracked).
  2. Drops every path the keep-out list in tools/public_guard.py names, every path that looks generated from
     the game, every path whose name looks like game data or a numbered save, the release working folder
     docs/release/ (its final documents are created at the repository root at release time), and every
     docs/**.md file that is not on the public docs allowlist (DOCS_ALLOWLIST). Those files are never written to
     OUT, so nothing derived from the original, no private note and no unvetted document is copied out of the
     repository. A tree with docs but no allowlist is refused rather than published without its documentation list.
  3. Writes the rest into OUT, an empty or absent folder. It never writes into the source tree and refuses
     an OUT folder that is inside a git work tree (files written there could be committed by accident) or
     that is not empty.
  4. Adds SPDX headers in OUT only with tools/add_spdx_headers.py, then runs its --check gate. LICENSES/ notices
     remain part of the export; the headers do not replace MIT notices for original-source portions.
  5. Runs the tools/public_guard.py rules over every written file (secrets, local-machine paths,
     disassembly-like and table-dump-like text, the 1 MB limit) and prints the counts.
  6. Runs tools/docs_privacy_scan.py, taken from OUT itself, over the OUT tree's docs and root texts: machine
     paths, keep-out references, work-log notes, save-name shapes and, with --private-names, the terms in that
     (private) list. This is the mechanical part of the docs gate (G6).
  7. Runs tools/source_text_scan.py, taken from OUT itself, against the OUT tree and the explicitly selected
     executable named by --game-exe or OPENGOC_GAME_EXE (or a folder with exactly one matching PE): the strict scan (bit
     32: a sentence of the original quoted inside a longer comment or doc line, which the scan cannot see; a
     span reviewed in tools/source_scan_reviewed.tsv, e.g. an install path, is not counted). Both need the
     player's own install; without one they cannot run and this script says so and exits non-zero.
  Prints counts only (paths, class counts); it never prints a matched literal from the game or a matched line
  of a document.

Exit codes (bit sum)
  0  the tree was built, the guard and the docs check were clean, and the source text scan ran and found no
     content candidate
  1  the guard found a problem in the output tree
  2  refused: OUT is not empty, is inside a git repository, or another usage error
  4  the source text scan found content-candidate records (the pre-publish gate wants none)
  8  the source text scan could not run (no install, --skip-scan, or the scan failed)
 16  the docs check found text that must not go public (docs/release-checklist.md gate G6)
 32  the quoted-text report found interface text quoted inside a comment or doc line (unreviewed spans)
 64  SPDX headers could not be added or the --check gate failed
  A non-zero exit does not mean the other checks failed; read the printed lines. Zero is the only
  "ready" outcome, and even that is not a licence or a legal review: see docs/release-checklist.md.

The scan's "content candidate" class is not the class C / D triage used in docs/source-scan.md; that
triage is a manual read of the matches. This script reports what the scanner reports.
"""
from __future__ import annotations

import argparse
import contextlib
import hashlib
import importlib.util
import io
import os
import pathlib
import subprocess
import sys
import tarfile
import tempfile

sys.dont_write_bytecode = True  # importing the candidate tree's own tools must not leave .pyc files in it
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import public_guard  # noqa: E402  (same folder)

ROOT = pathlib.Path(__file__).resolve().parents[1]
EXIT_OK, EXIT_GUARD, EXIT_REFUSED, EXIT_SCAN_HITS, EXIT_SCAN_SKIPPED, EXIT_DOCS, EXIT_QUOTED, EXIT_SPDX = 0, 1, 2, 4, 8, 16, 32, 64

# The docs under docs/ that may be published (one path per line, `#` comments). Everything else under docs/ stays
# private; the list is the release lane's decision and docs/release/docs-review.md records the exclusions.
DOCS_ALLOWLIST = 'docs/release/public-docs.txt'

# Release-lane working material: drafts, the owner's task list and the docs review are process notes, not part of
# the game or of its public documentation. The published documents are created at the repository root at release
# time (NOTICE, THIRD_PARTY.md, README.md, LICENSE); docs/release-checklist.md stays and describes the process.
EXTRA_DROP = [('docs/release/', 'release-lane working material: drafts and process notes, replaced by the final files at the repository root'),
              ('AGENTS.md', 'private contributor and AI-tool guide: it describes the private repository and tooling'),
              ('docs/design/asset-replacement.md', 'private asset replacement planning note'),
              ('tools/fleet/', 'contributor parity-testing harness (#62): development only, not part of the player release'),
              ('README-SOURCE.txt', 'the previous author\'s source-package note: the public README replaces it and it names private folders')]


class Refused(Exception):
    """The request would write somewhere it must not."""


def git(cwd, *args, binary=False):
    r = subprocess.run(['git', *args], cwd=str(cwd), capture_output=True)
    if r.returncode != 0:
        raise Refused('git %s failed in %s: %s' % (' '.join(args), cwd, r.stderr.decode('utf-8', 'replace').strip()))
    return r.stdout if binary else r.stdout.decode('utf-8', 'replace')


def git_toplevel(path):
    """The work tree that `path` is in, or None."""
    r = subprocess.run(['git', '-C', str(path), 'rev-parse', '--show-toplevel'], capture_output=True)
    if r.returncode != 0:
        return None
    return pathlib.Path(r.stdout.decode('utf-8', 'replace').strip())


def inside_a_git_repo(out):
    """True when `out` (or one of its parents) belongs to a git work tree."""
    for parent in [out, *out.parents]:
        if (parent / '.git').exists():
            return True
    if out.exists():
        return git_toplevel(out) is not None
    existing = out
    while not existing.exists() and existing.parent != existing:
        existing = existing.parent
    return git_toplevel(existing) is not None


def refuse_reason(out, source):
    if inside_a_git_repo(out):
        return 'the output folder is inside a git repository'
    if out == source or source in out.parents:
        return 'the output folder is inside the source tree'
    if out.exists() and not out.is_dir():
        return 'the output path exists and is not a folder'
    if out.is_dir() and any(out.iterdir()):
        return 'the output folder is not empty'
    return None


def is_published(rel):
    """The reason `rel` must not be written to the public tree, or None."""
    why = public_guard.keep_out(rel)
    if why:
        return why
    low = rel.lower()
    for prefix, reason in EXTRA_DROP:
        if low.startswith(prefix.lower()):
            return reason
    return None


def drop_reason(rel):
    """Path-level reasons to drop a file (keep-out, generated, game-data type, save name)."""
    why = is_published(rel)
    if why:
        return why
    low = rel.lower()
    if pathlib.PurePosixPath(low).suffix in public_guard.BAD_EXT and rel not in public_guard.ARTWORK:
        return 'game-data or binary file type'
    if public_guard.SAVE_NUMBER.search(low):
        return 'looks like a numbered game save'
    return None


def load_docs_allowlist(files):
    """The public docs allowlist from the file list, or None when the tree does not carry one."""
    for rel, data in files:
        if rel == DOCS_ALLOWLIST and data is not None:
            return {line.strip().replace(chr(92), '/') for line in data.decode('utf-8', 'replace').splitlines()
                    if line.strip() and not line.strip().startswith('#')}
    return None


def head_files(source, ref):
    """[(rel, bytes)] from `git archive <ref>` of `source`."""
    data = git(source, 'archive', '--format=tar', ref, binary=True)
    out = []
    with tarfile.open(fileobj=io.BytesIO(data)) as tar:
        for member in tar.getmembers():
            if not member.isfile():
                continue
            f = tar.extractfile(member)
            out.append((member.name.replace('\\', '/'), f.read() if f else b''))
    return out


def worktree_files(source, tracked_or_untracked):
    """[(rel, bytes) or (rel, None)] from a working tree; None means the file is tracked but gone."""
    names = [n for n in git(source, 'ls-files').splitlines() if n]
    if tracked_or_untracked:
        names += [n for n in git(source, 'ls-files', '--others', '--exclude-standard').splitlines() if n]
    seen, out = set(), []
    for name in names:
        rel = name.replace('\\', '/')
        if rel in seen:
            continue
        seen.add(rel)
        path = source / rel
        if not path.is_file():
            out.append((rel, None))
            continue
        out.append((rel, path.read_bytes()))
    return out


def build(out, files, log, allowlist):
    """Write the kept files into `out`; return counts."""
    written = dropped = missing = 0
    dropped_by = {}
    size = 0
    excluded_docs = 0
    published_docs = 0
    seen = set()
    for rel, data in files:
        seen.add(rel)
        if data is None:
            missing += 1
            continue
        why = drop_reason(rel)
        if why is None and rel.endswith('.md') and rel.startswith('docs/') and allowlist is not None:
            if rel not in allowlist:
                why = 'not on the public docs allowlist'
        if why:
            dropped += 1
            if why == 'not on the public docs allowlist':
                excluded_docs += 1
            key = why.split(' (')[0]
            dropped_by[key] = dropped_by.get(key, 0) + 1
            continue
        if rel.startswith('docs/') and rel.endswith('.md'):
            published_docs += 1
        target = out / pathlib.PurePosixPath(rel)
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
        written += 1
        size += len(data)
    if allowlist is not None:
        log('docs allowlist: %d listed, %d published, %d docs excluded (not on the list)' % (len(allowlist), published_docs, excluded_docs))
        absent = sorted(allowlist - seen)
        if absent:
            log('docs allowlist: %d listed path(s) are not in the source tree: %s' % (len(absent), ', '.join(absent[:10])))
    log('public tree: %d file(s) written, %.1f MB; %d dropped (%s); %d tracked but absent from the source'
        % (written, size / 1e6, dropped, ', '.join('%s: %d' % kv for kv in sorted(dropped_by.items())) or 'none', missing))
    return written, dropped, missing


def run_spdx(out, log):
    """Add SPDX headers only in the export, then verify the export with the header gate."""
    script = out / 'tools' / 'add_spdx_headers.py'
    if not script.is_file():
        log('SPDX headers: tools/add_spdx_headers.py is missing from the export tree')
        return False
    for label, extra in (('add', []), ('check', ['--check'])):
        result = subprocess.run([sys.executable, str(script), str(out), *extra], capture_output=True, text=True)
        for line in result.stdout.splitlines():
            log('SPDX headers (%s): %s' % (label, line))
        if result.returncode != 0:
            for line in result.stderr.splitlines():
                log('SPDX headers (%s): %s' % (label, line))
            return False
    return True


def guard_output(out):
    """Problems the public_guard rules find in the written tree: [(rel, problem)]."""
    problems = []
    for path in sorted(p for p in out.rglob('*') if p.is_file()):
        rel = path.relative_to(out).as_posix()
        for problem in public_guard.check_file(rel, path.read_bytes()):
            problems.append((rel, problem))
    return problems


def load_scanner(out):
    """Import tools/source_text_scan.py from the candidate tree itself."""
    script = out / 'tools' / 'source_text_scan.py'
    if not script.is_file():
        raise Refused('the candidate tree has no tools/source_text_scan.py')
    spec = importlib.util.spec_from_file_location('public_tree_source_scan', script)
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def run_docs_check(out, private_names, log):
    """The mechanical docs gate: returns the scanner's exit code (0 clean, 1 findings)."""
    script = out / 'tools' / 'docs_privacy_scan.py'
    if not script.is_file():
        log('docs check: not in the candidate tree (tools/docs_privacy_scan.py is missing)')
        return 1
    spec = importlib.util.spec_from_file_location('public_tree_docs_scan', script)
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    texts = module.candidate_texts(out)
    findings = module.scan_texts(texts, private_names)
    label = 'docs check: %d file(s) scanned, %d private term(s)' % (len(texts), len(private_names))
    buffer = io.StringIO()
    with contextlib.redirect_stdout(buffer):
        code = module.report(findings, label)
    for line in buffer.getvalue().splitlines():
        log(line if line.startswith(label) else 'docs check: ' + line)
    return code


def run_scan(out, game_dir, game_exe, private_dir):
    """(records, candidates, engine, locations, files_seen) or raises."""
    scanner = load_scanner(out)
    matches, classes, _dirs, files_seen, corpus = scanner.scan(out, game_dir, game_exe)
    locations = len({(m.path, m.line) for m in matches})
    body = '\n'.join('%s:%d\t%s\t%s' % (m.path, m.line, m.kind, m.classification)
                     for m in sorted(matches, key=lambda m: (m.path, m.line)))
    (private_dir / 'scan.tsv').write_text(body, encoding='utf-8', newline='\n')
    candidates = int(classes.get('content candidate', 0))
    engine = int(classes.get('engine string', 0))
    tier2 = sum(1 for m in matches if m.tier2)
    reviewed = int(classes.get('reviewed', 0))
    cand_locations = len({(m.path, m.line) for m in matches if m.classification == 'content candidate'})
    return int(sum(classes.values())), candidates, engine, locations, files_seen, corpus, tier2, reviewed, cand_locations


def run_quoted(out, game_dir, game_exe, private_dir):
    """(records, locations, unreviewed, unreviewed_locations) of the quoted-text report on the candidate tree."""
    scanner = load_scanner(out)
    matches, _files_seen, _corpus = scanner.quoted_report(out, game_dir, game_exe)
    body = '\n'.join('%s:%d\t%s\t%s\t%s' % (m.path, m.line, m.kind, m.length, m.classification)
                     for m in sorted(matches, key=lambda m: (m.path, m.line)))
    (private_dir / 'quoted.tsv').write_text(body, encoding='utf-8', newline='\n')
    open_rows = [m for m in matches if m.classification == 'content candidate']
    return (len(matches), len({(m.path, m.line) for m in matches}), len(open_rows),
            len({(m.path, m.line) for m in open_rows}))


def source_hashes(source, files):
    """sha256 of every source file that was read, to show the source was not touched."""
    return {rel: hashlib.sha256(data).hexdigest() for rel, data in files if data is not None}


def reread_hashes(source, rels):
    """sha256 of the same files after the copy; a file that vanished is reported as 'gone'."""
    out = {}
    for rel in rels:
        path = source / pathlib.PurePosixPath(rel)
        out[rel] = hashlib.sha256(path.read_bytes()).hexdigest() if path.is_file() else 'gone'
    return out


def main(argv):
    ap = argparse.ArgumentParser(description='Build a candidate public tree from this repository and check it.')
    ap.add_argument('out', help='output folder; must be empty or absent, outside any git work tree')
    ap.add_argument('--tree', help='use this working tree as the source instead of `git archive HEAD` of this repo')
    ap.add_argument('--tracked-or-untracked', action='store_true',
                    help='with --tree: publish tracked files plus untracked non-ignored files (before the baseline commit)')
    ap.add_argument('--ref', default='HEAD', help='git revision to archive in HEAD mode (default HEAD); ignored with --tree')
    ap.add_argument('--game-dir', help='explicitly selected install folder (or OPENGOC_GAME_DIR)')
    ap.add_argument('--game-exe', help='selected executable file (or OPENGOC_GAME_EXE)')
    ap.add_argument('--skip-scan', action='store_true', help='do not run the source text scan (exits 8: never "ready")')
    ap.add_argument('--private-names',
                    help='file of terms that must not be published, one per line; keep it outside the source and the output tree')
    ap.add_argument('--report', help='write the summary lines to this file as well (outside the source and the output tree)')
    args = ap.parse_args(argv)

    lines = []

    def log(msg):
        print(msg)
        lines.append(msg)

    source = pathlib.Path(args.tree).resolve() if args.tree else ROOT
    if not source.is_dir():
        log('refused: --tree %s is not a folder' % source)
        return EXIT_REFUSED
    if git_toplevel(source) is None:
        log('refused: --tree %s is not a git work tree' % source)
        return EXIT_REFUSED
    out = pathlib.Path(args.out).resolve()
    reason = refuse_reason(out, source)
    if reason:
        log('refused: %s (%s)' % (out, reason))
        return EXIT_REFUSED
    report = pathlib.Path(args.report).resolve() if args.report else None
    if report is not None:
        for guarded in (source, out):
            if report == guarded or guarded in report.parents:
                log('refused: --report must be outside %s' % guarded)
                return EXIT_REFUSED
    private_names = []
    if args.private_names:
        names_path = pathlib.Path(args.private_names).resolve()
        for guarded in (source, out):
            if names_path == guarded or guarded in names_path.parents:
                log('refused: --private-names must stay outside the repository and the output tree')
                return EXIT_REFUSED
        try:
            private_names = [line.strip() for line in names_path.read_text(encoding='utf-8', errors='replace').splitlines()
                             if line.strip() and not line.strip().startswith('#')]
        except OSError as exc:
            log('refused: cannot read --private-names: %s' % exc)
            return EXIT_REFUSED

    try:
        if args.tree:
            files = worktree_files(source, args.tracked_or_untracked)
        else:
            files = head_files(source, args.ref)
    except Refused as exc:
        log('refused: %s' % exc)
        return EXIT_REFUSED
    before = source_hashes(source, files) if args.tree else {}

    if args.tree and not args.tracked_or_untracked:
        log('note: --tree without --tracked-or-untracked publishes that tree\'s tracked (index) files only')
    elif not args.tree:
        log('note: %s of %s only; untracked files are not in it' % (args.ref, source))
    allowlist = load_docs_allowlist(files)
    has_docs = any(rel.startswith('docs/') and rel.endswith('.md') and data is not None for rel, data in files)
    if allowlist is None and has_docs:
        log('refused: the source tree has docs/**.md but no %s; refusing to publish without the docs list' % DOCS_ALLOWLIST)
        return EXIT_REFUSED
    out.mkdir(parents=True, exist_ok=True)
    written, dropped, _missing = build(out, files, log, allowlist)
    if written == 0:
        log('refused: nothing left to publish; %s not a useful tree' % out)
        return EXIT_REFUSED
    if before:
        after = reread_hashes(source, before)
        changed = [rel for rel, digest in before.items() if after.get(rel) != digest]
        if changed:
            log('note: %d source file(s) changed while the tree was being built (the copy is a snapshot): %s'
                % (len(changed), ', '.join(changed[:10])))
        else:
            log('source tree: not modified (%d file(s) read, same bytes after the copy)' % len(before))

    code = EXIT_OK
    if not run_spdx(out, log):
        code |= EXIT_SPDX
    problems = guard_output(out)
    for rel, problem in problems[:50]:
        log('public guard: %s: %s' % (rel, problem))
    if len(problems) > 50:
        log('public guard: ... %d more' % (len(problems) - 50))
    if problems:
        code |= EXIT_GUARD
        log('public guard: %d problem(s) in %d file(s) of the candidate tree' % (len(problems), written))
    else:
        log('public guard: OK (%d file(s) checked)' % written)

    if run_docs_check(out, private_names, log) != 0:
        code |= EXIT_DOCS
        log('docs check: findings above; the docs gate (G6) is not met')

    exe_value = args.game_exe or os.environ.get('OPENGOC_GAME_EXE')
    dir_value = args.game_dir or os.environ.get('OPENGOC_GAME_DIR')
    game_exe = pathlib.Path(exe_value) if exe_value else None
    game_dir = pathlib.Path(dir_value) if dir_value else (game_exe.parent if game_exe else None)
    if args.skip_scan:
        log('source text scan: skipped (--skip-scan); the tree is not checked against the selected executable')
        code |= EXIT_SCAN_SKIPPED
    elif game_dir is None:
        log('source text scan: cannot run (no install selected: pass --game-dir / --game-exe or set OPENGOC_GAME_DIR / OPENGOC_GAME_EXE)')
        code |= EXIT_SCAN_SKIPPED
    else:
        try:
            scanner = load_scanner(out)
            if game_exe is None and game_dir is not None:
                game_exe = scanner.selected_executable(game_dir)
            if game_dir is None or game_exe is None or not game_exe.is_file():
                raise Refused('no install executable selected: use --game-exe / OPENGOC_GAME_EXE or a folder with exactly one matching executable')
            game_dir = game_dir.resolve()
            game_exe = game_exe.resolve()
            with tempfile.TemporaryDirectory(prefix='opengoc-public-scan-') as private:
                records, candidates, engine, locations, files_seen, corpus, tier2, reviewed, cand_locations = run_scan(
                    out, game_dir, game_exe, pathlib.Path(private))
            log('source text scan (strict): %d file(s) scanned against %d corpus text(s); %d record(s): %d unreviewed content '
                'candidate(s) at %d location(s) (%d of them tier 2: one word, a pattern, an install name, a sparse run), '
                '%d engine string(s), %d reviewed in tools/source_scan_reviewed.tsv'
                % (files_seen, corpus, records, candidates, cand_locations, tier2, engine, reviewed))
            if candidates:
                code |= EXIT_SCAN_HITS
            try:
                with tempfile.TemporaryDirectory(prefix='opengoc-public-quoted-') as private:
                    q_records, q_locations, q_open, q_open_locations = run_quoted(
                        out, game_dir, game_exe, pathlib.Path(private))
                log('quoted text report: %d quoted span(s) at %d location(s), %d unreviewed at %d location(s) '
                    '(a span reviewed in tools/source_scan_reviewed.tsv is not counted)'
                    % (q_records, q_locations, q_open, q_open_locations))
                if q_open:
                    code |= EXIT_QUOTED
            except Exception as exc:  # noqa: BLE001 - a report that cannot run is not a clean report
                log('quoted text report: failed (%s: %s)' % (type(exc).__name__, exc))
                code |= EXIT_SCAN_SKIPPED
        except Exception as exc:  # noqa: BLE001 - report, never pretend the scan passed
            log('source text scan: failed (%s: %s)' % (type(exc).__name__, exc))
            code |= EXIT_SCAN_SKIPPED

    verdict = {0: 'ready for the licence and legal steps (see docs/release-checklist.md)',
               1: 'the guard found problems; fix the source file that causes them',
               2: 'refused',
               3: 'refused and the guard found problems (fix both)',
               16: 'the docs check found text that must not go public (gate G6)',
               32: 'quoted interface text in comments or docs; reword it or review the span (gate bit 32)',
               36: 'the strict scan and the quoted-text report each found text; see both counts',
               40: 'quoted interface text found and the strict scan could not run'}
    print('verdict: exit %d - %s' % (code, verdict.get(code, 'not releasable yet; see the counts above')))
    lines.append('verdict: exit %d' % code)
    if report is not None:
        report.parent.mkdir(parents=True, exist_ok=True)
        report.write_text('\n'.join(lines) + '\n', encoding='utf-8', newline='\n')
    return code


if __name__ == '__main__':
    try:
        sys.exit(main(sys.argv[1:]))
    except Refused as exc:
        print('refused: %s' % exc)
        sys.exit(EXIT_REFUSED)
