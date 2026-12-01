# SPDX-License-Identifier: GPL-3.0-or-later
"""Unit tests for tools/scan_gate.py on throwaway git repositories.

Run: python tools/test_scan_gate.py
No game install is used: the install corpus is replaced by a fabricated one (three texts), and every repository is
created under the system temp folder. The gate's git listing, file selection, reviewed lookup and exit codes are the
subject; the matching itself is `tools/source_text_scan.py`'s and has its own tests.
"""
from __future__ import annotations

import contextlib
import io
import os
import pathlib
import subprocess
import sys
import tempfile
import unittest

TOOLS = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(TOOLS))
import scan_gate as gate  # noqa: E402
import source_text_scan as scan  # noqa: E402

PUBLIC_GUARD = (TOOLS / 'public_guard.py').read_text(encoding='utf-8')
PLANTED = 'a planted sentence of the original'
PLANTED_LINE = 'a document line that quotes "' + PLANTED + '" on purpose'
PLANTED_FILE = PLANTED_LINE + chr(10)
CORPUS_TEXT = 'the install text before ' + PLANTED_LINE + ' and after'



def git(repo, *args):
    subprocess.run(['git', '-C', str(repo)] + list(args), check=True, capture_output=True)


def init_repo(root, files):
    root.mkdir(parents=True, exist_ok=True)
    for rel, body in files.items():
        path = root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(body, encoding='utf-8', newline='\n')
    git(root, 'init', '-q', '-b', 'main')
    git(root, 'add', '-A')
    git(root, '-c', 'user.name=test', '-c', 'user.email=test@example.invalid', '-c', 'commit.gpgsign=false',
        'commit', '-q', '-m', 'base')


def commit_all(repo, message='change'):
    git(repo, 'add', '-A')
    git(repo, '-c', 'user.name=test', '-c', 'user.email=test@example.invalid', '-c', 'commit.gpgsign=false',
        'commit', '-q', '-m', message)


class ScanGateTests(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory(prefix='opengoc-scan-gate-test-')
        self.tmp = pathlib.Path(self._tmp.name)
        self.repo = self.tmp / 'repo'
        init_repo(self.repo, {
            'tools/public_guard.py': PUBLIC_GUARD,
            'docs/base.md': PLANTED_FILE,  # unchanged vs main: must not be scanned
            'crates/x/src/lib.rs': 'pub fn f() {}\n',
        })
        self._old_cwd = os.getcwd()
        os.chdir(self.repo)
        # The gate reads OPENGOC_GAME_DIR when no --game-dir is given: a developer's environment must not change a test.
        self._old_game = os.environ.pop('OPENGOC_GAME_DIR', None)
        self._old_corpus = scan.corpus_from_install
        scan.corpus_from_install = lambda game: ([scan.CorpusText('exe string', CORPUS_TEXT)], [])

    def tearDown(self):
        scan.corpus_from_install = self._old_corpus
        if self._old_game is not None:
            os.environ['OPENGOC_GAME_DIR'] = self._old_game
        os.chdir(self._old_cwd)
        self._tmp.cleanup()

    def run_gate(self, *extra):
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            code = gate.main(['--game-dir', str(self.tmp / 'install'), '--no-cache'] + list(extra))
        return code, buf.getvalue()

    def test_changed_file_with_unreviewed_text_fails(self):
        (self.repo / 'docs/changed.md').write_text(PLANTED_FILE, encoding='utf-8')
        code, text = self.run_gate()
        self.assertEqual(code, gate.EXIT_HITS, text)
        self.assertIn('docs/changed.md:1', text)
        self.assertIn('1 unreviewed at 1 location', text)

    def test_reviewed_literal_passes(self):
        (self.repo / 'docs/changed.md').write_text(PLANTED_FILE, encoding='utf-8')
        (self.repo / 'tools/source_scan_reviewed.tsv').write_text(
            'docs/changed.md\t' + scan.literal_hash(PLANTED_LINE) + '\ta fabricated test sentence, not game text\n',
            encoding='utf-8', newline='\n')
        code, text = self.run_gate()
        self.assertEqual(code, gate.EXIT_OK, text)
        self.assertIn('0 unreviewed', text)

    def test_unchanged_file_is_not_scanned(self):
        # docs/base.md holds the same planted line but is identical to main.
        code, text = self.run_gate()
        self.assertEqual(code, gate.EXIT_OK, text)
        self.assertIn('0 changed file(s)', text)

    def test_untracked_file_is_scanned(self):
        (self.repo / 'docs/new.md').write_text(PLANTED_FILE, encoding='utf-8')
        code, text = self.run_gate()
        self.assertEqual(code, gate.EXIT_HITS, text)
        self.assertIn('docs/new.md:1', text)

    def test_uncommitted_change_is_scanned(self):
        (self.repo / 'docs/changed.md').write_text(PLANTED_FILE, encoding='utf-8')
        commit_all(self.repo)
        (self.repo / 'docs/changed2.md').write_text(PLANTED_FILE, encoding='utf-8')
        code, text = self.run_gate()
        self.assertEqual(code, gate.EXIT_HITS, text)
        self.assertIn('docs/changed2.md:1', text)

    def test_keep_out_path_is_skipped(self):
        (self.repo / 're/notes/handover.md').parent.mkdir(parents=True, exist_ok=True)
        (self.repo / 're/notes/handover.md').write_text(PLANTED_FILE, encoding='utf-8')
        code, text = self.run_gate()
        self.assertEqual(code, gate.EXIT_OK, text)
        self.assertIn('0 file(s) checked', text)  # the keep-out path is never read

    def test_branch_mode_reads_the_branch_version(self):
        git(self.repo, 'checkout', '-q', '-b', 'lane-test')
        (self.repo / 'docs/only_on_branch.md').write_text(PLANTED_FILE, encoding='utf-8')
        commit_all(self.repo, 'branch work')
        git(self.repo, 'checkout', '-q', 'main')
        self.assertFalse((self.repo / 'docs/only_on_branch.md').exists())
        code, text = self.run_gate('--branch', 'lane-test')
        self.assertEqual(code, gate.EXIT_HITS, text)
        self.assertIn('docs/only_on_branch.md:1', text)

    def test_branch_without_changes_passes(self):
        git(self.repo, 'branch', 'empty-branch')
        code, text = self.run_gate('--branch', 'empty-branch')
        self.assertEqual(code, gate.EXIT_OK, text)
        self.assertIn('0 changed file(s)', text)

    def test_missing_install_is_an_error(self):
        (self.repo / 'docs/changed.md').write_text(PLANTED_FILE, encoding='utf-8')
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            code = gate.main(['--no-cache'])
        self.assertEqual(code, gate.EXIT_ERROR, buf.getvalue())
        self.assertIn('no install', buf.getvalue())

    def test_hunks_ignore_untouched_lines_of_a_changed_file(self):
        (self.repo / 'docs/big.md').write_text(PLANTED_FILE + 'plain line two' + chr(10), encoding='utf-8')
        commit_all(self.repo, 'big file')
        (self.repo / 'docs/big.md').write_text(PLANTED_FILE + 'plain line two' + chr(10) + 'a new plain line' + chr(10),
                                               encoding='utf-8')
        code, text = self.run_gate()          # whole file: the untouched line one is reported
        self.assertEqual(code, gate.EXIT_HITS, text)
        self.assertIn('docs/big.md:1', text)
        code, text = self.run_gate('--hunks')  # only the added line is scanned
        self.assertEqual(code, gate.EXIT_OK, text)
        self.assertIn('0 unreviewed', text)

    def test_hunks_report_an_added_line_with_its_real_number(self):
        (self.repo / 'docs/big.md').write_text('plain line one' + chr(10) + 'plain line two' + chr(10), encoding='utf-8')
        commit_all(self.repo, 'big file')
        (self.repo / 'docs/big.md').write_text('plain line one' + chr(10) + 'plain line two' + chr(10) + PLANTED_FILE,
                                               encoding='utf-8')
        code, text = self.run_gate('--hunks')
        self.assertEqual(code, gate.EXIT_HITS, text)
        self.assertIn('docs/big.md:3', text)

    def test_unknown_ref_is_an_error(self):
        code, text = self.run_gate('--ref', 'no-such-branch')
        self.assertEqual(code, gate.EXIT_ERROR, text)
        self.assertIn('cannot list the changes', text)


if __name__ == '__main__':
    unittest.main()
