# SPDX-License-Identifier: GPL-3.0-or-later
"""Unit tests for tools/make_public_tree.py on throwaway git repositories.

Run: python tools/test_make_public_tree.py
No game data, no install and no network are used: every fixture is written into a temporary folder by
this file, and every repository here is created by it under the system temp folder.
"""
from __future__ import annotations

import contextlib
import io
import pathlib
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import make_public_tree as mpt  # noqa: E402

TOOLS = pathlib.Path(__file__).resolve().parent
# Every candidate tree carries the docs check, because the check is one of the tree's own tools.
DOCS_CHECK = (TOOLS / 'docs_privacy_scan.py').read_text(encoding='utf-8')
SPDX_TOOL = (TOOLS / 'add_spdx_headers.py').read_text(encoding='utf-8')

PRIVATE_PATH_SAMPLE = 'C:' + '\\' + 'Users' + '\\' + 'someone' + '\\' + 'notes.txt'
SECRET_SAMPLE = 'api' + '_key = ' + 'a' * 24


def fake_pe32():
    data = bytearray(1_000_000)
    data[:2] = b'MZ'
    data[0x3C:0x40] = (0x80).to_bytes(4, 'little')
    data[0x80:0x84] = b'PE\0\0'
    data[0x84:0x86] = (0x14C).to_bytes(2, 'little')
    data[0x98:0x9A] = (0x10B).to_bytes(2, 'little')
    return bytes(data)


def run_main(argv):
    """(exit code, stdout) of make_public_tree.main, with stdout captured."""
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf):
        try:
            code = mpt.main(argv)
        except SystemExit as exc:  # Refused raised inside main reaches the __main__ handler only
            code = exc.code
    return code, buf.getvalue()


def init_repo(root, files):
    """Make `root` a git repository holding `files` (rel path -> text or bytes) in one commit."""
    root.mkdir(parents=True, exist_ok=True)
    for rel, body in files.items():
        path = root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        if isinstance(body, bytes):
            path.write_bytes(body)
        else:
            path.write_text(body, encoding='utf-8', newline='\n')
    git = ['git', '-c', 'user.name=test', '-c', 'user.email=test@example.invalid', '-c', 'commit.gpgsign=false']
    subprocess.run(git + ['init', '-q'], cwd=root, check=True, capture_output=True)
    subprocess.run(git + ['add', '-A'], cwd=root, check=True, capture_output=True)
    subprocess.run(git + ['commit', '-q', '-m', 'fixture'], cwd=root, check=True, capture_output=True)


CLEAN = {
    'README.md': '# fixture\n',
    'docs/guide.md': 'a guide: addresses and ids only, 0x401000\n',
    'docs/release/public-docs.txt': '# fixture allowlist\ndocs/guide.md\n',
    'crates/formats/Cargo.toml': '[package]\nname = "formats"\n',
    'tools/public_guard.py': '# placeholder: the test uses --skip-scan, so no game scan runs\n',
    'tools/source_text_scan.py': (TOOLS / 'source_text_scan.py').read_text(encoding='utf-8'),
    'tools/add_spdx_headers.py': SPDX_TOOL,
    'LICENSES/MIT-original-source.txt': 'MIT notice for original-source parts\n',
    'tools/docs_privacy_scan.py': DOCS_CHECK,
}

DIRTY = {
    'README.md': '# fixture\n',
    're/notes/private.md': 'private note\n',                      # keep-out folder
    'crates/sim/tests/gold.rs': 'fn t() {}\n',                    # keep-out folder
    'crates/sim/src/tick/street_gold.rs': 'pub const A: u8 = 1;\n',  # keep-out pattern
    'art/tile.bmp': b'BM' + b'\0' * 8,                            # game-data file type
    'saves/city.011': b'\0' * 8,                                  # numbered-save name
    'huge.txt': 'a' * 1_000_001,                                  # over the 1 MB limit
    'leak.md': 'see ' + PRIVATE_PATH_SAMPLE + '\n',               # local-machine path
    'config.txt': SECRET_SAMPLE + '\n',                           # secret-looking value
    'tools/docs_privacy_scan.py': DOCS_CHECK,
    'tools/add_spdx_headers.py': SPDX_TOOL,
    'docs/release/public-docs.txt': '# fixture allowlist (no docs in this fixture)\n',
}


class MakePublicTreeTests(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory(prefix='opengoc-public-tree-test-')
        self.tmp = pathlib.Path(self._tmp.name)

    def tearDown(self):
        self._tmp.cleanup()

    def test_refuses_non_empty_output(self):
        repo = self.tmp / 'repo'
        init_repo(repo, CLEAN)
        out = self.tmp / 'out'
        out.mkdir()
        (out / 'already.txt').write_text('x', encoding='utf-8')
        code, text = run_main(['--tree', str(repo), str(out), '--skip-scan', '--tracked-or-untracked'])
        self.assertEqual(code, mpt.EXIT_REFUSED)
        self.assertIn('not empty', text)
        self.assertEqual(sorted(p.name for p in out.iterdir()), ['already.txt'])

    def test_refuses_output_inside_a_git_repo(self):
        repo = self.tmp / 'repo'
        init_repo(repo, CLEAN)
        code, text = run_main(['--tree', str(repo), str(repo / 'candidate'), '--skip-scan',
                               '--tracked-or-untracked'])
        self.assertEqual(code, mpt.EXIT_REFUSED)
        self.assertIn('inside a git repository', text)
        self.assertFalse((repo / 'candidate').exists())

    def test_refuses_output_inside_the_source_tree(self):
        repo = self.tmp / 'repo'
        init_repo(repo, CLEAN)
        # A sub folder of the source is also inside the repo; both reasons are acceptable, the point is refusal.
        code, text = run_main(['--tree', str(repo), str(repo / 'candidate'), '--skip-scan'])
        self.assertEqual(code, mpt.EXIT_REFUSED)
        self.assertIn('refused', text)

    def test_head_mode_publishes_only_the_commit(self):
        repo = self.tmp / 'repo'
        init_repo(repo, CLEAN)
        (repo / 'later.md').write_text('untracked\n', encoding='utf-8')
        out = self.tmp / 'out'
        code, text = run_main(['--tree', str(repo), str(out), '--skip-scan'])
        self.assertEqual(code, mpt.EXIT_SCAN_SKIPPED, text)
        expected = sorted(rel for rel in CLEAN if not rel.startswith('docs/release/'))
        self.assertEqual(sorted(p.relative_to(out).as_posix() for p in out.rglob('*') if p.is_file()), expected)
        self.assertIn('SPDX-License-Identifier: GPL-3.0-or-later', (out / 'tools/add_spdx_headers.py').read_text())
        self.assertEqual((out / 'LICENSES/MIT-original-source.txt').read_text(), 'MIT notice for original-source parts\n')
        self.assertNotIn('later.md', ' '.join(p.name for p in out.rglob('*')))

    def test_tracked_or_untracked_adds_the_working_tree_files(self):
        repo = self.tmp / 'repo'
        init_repo(repo, CLEAN)
        (repo / 'later.md').write_text('untracked\n', encoding='utf-8')
        (repo / 'ignored.md').write_text('ignored\n', encoding='utf-8')
        (repo / '.gitignore').write_text('ignored.md\n', encoding='utf-8')
        out = self.tmp / 'out'
        code, text = run_main(['--tree', str(repo), str(out), '--skip-scan', '--tracked-or-untracked'])
        self.assertEqual(code, mpt.EXIT_SCAN_SKIPPED, text)
        names = sorted(p.relative_to(out).as_posix() for p in out.rglob('*') if p.is_file())
        self.assertIn('later.md', names)
        self.assertNotIn('ignored.md', names)

    def test_drops_keep_out_and_game_data_files(self):
        repo = self.tmp / 'repo'
        init_repo(repo, DIRTY)
        out = self.tmp / 'out'
        code, text = run_main(['--tree', str(repo), str(out), '--skip-scan', '--tracked-or-untracked'])
        self.assertEqual(code, mpt.EXIT_GUARD | mpt.EXIT_SCAN_SKIPPED, text)
        names = sorted(p.relative_to(out).as_posix() for p in out.rglob('*') if p.is_file())
        self.assertEqual(names, ['README.md', 'config.txt', 'huge.txt', 'leak.md', 'tools/add_spdx_headers.py',
                                 'tools/docs_privacy_scan.py'])
        self.assertIn('6 file(s) written', text)
        self.assertIn('6 dropped', text)

    def test_guard_reports_content_problems_in_the_output(self):
        repo = self.tmp / 'repo'
        init_repo(repo, DIRTY)
        out = self.tmp / 'out'
        code, text = run_main(['--tree', str(repo), str(out), '--skip-scan', '--tracked-or-untracked'])
        self.assertEqual(code & mpt.EXIT_GUARD, mpt.EXIT_GUARD)
        self.assertIn('huge.txt', text)
        self.assertIn('leak.md', text)
        self.assertIn('config.txt', text)
        self.assertIn('3 problem(s)', text)

    def test_empty_existing_output_is_accepted(self):
        repo = self.tmp / 'repo'
        init_repo(repo, CLEAN)
        out = self.tmp / 'out'
        out.mkdir()
        code, text = run_main(['--tree', str(repo), str(out), '--skip-scan'])
        self.assertEqual(code, mpt.EXIT_SCAN_SKIPPED, text)
        self.assertTrue((out / 'README.md').is_file())

    def test_spdx_headers_are_added_to_export_and_source_is_unchanged(self):
        repo = self.tmp / 'repo'
        init_repo(repo, CLEAN)
        original = (repo / 'tools/add_spdx_headers.py').read_bytes()
        out = self.tmp / 'out'
        code, text = run_main(['--tree', str(repo), str(out), '--skip-scan'])
        self.assertEqual(code, mpt.EXIT_SCAN_SKIPPED, text)
        self.assertIn('SPDX headers (check): missing the header: 0', text)
        self.assertEqual((repo / 'tools/add_spdx_headers.py').read_bytes(), original)
        self.assertIn('SPDX-License-Identifier: GPL-3.0-or-later', (out / 'tools/add_spdx_headers.py').read_text())
        self.assertEqual((out / 'LICENSES/MIT-original-source.txt').read_text(), 'MIT notice for original-source parts\n')

    def test_skipped_scan_never_reports_ready(self):
        repo = self.tmp / 'repo'
        init_repo(repo, CLEAN)
        code, text = run_main(['--tree', str(repo), str(self.tmp / 'out'), '--skip-scan'])
        self.assertEqual(code, mpt.EXIT_SCAN_SKIPPED)
        self.assertIn('skipped', text)
        self.assertNotEqual(code, mpt.EXIT_OK)

    def test_missing_install_never_reports_ready(self):
        repo = self.tmp / 'repo'
        init_repo(repo, CLEAN)
        code, text = run_main(['--tree', str(repo), str(self.tmp / 'out'), '--game-dir', str(self.tmp / 'nope')])
        self.assertEqual(code, mpt.EXIT_SCAN_SKIPPED)
        self.assertIn('no install', text)

    def test_source_files_are_not_rewritten(self):
        repo = self.tmp / 'repo'
        init_repo(repo, CLEAN)
        before = {p.relative_to(repo).as_posix(): p.read_bytes() for p in repo.rglob('*')
                  if p.is_file() and '.git' not in p.parts}
        out = self.tmp / 'out'
        run_main(['--tree', str(repo), str(out), '--skip-scan'])
        after = {p.relative_to(repo).as_posix(): p.read_bytes() for p in repo.rglob('*')
                 if p.is_file() and '.git' not in p.parts}
        self.assertEqual(before, after)
        self.assertIn('not modified', run_main(['--tree', str(repo), str(self.tmp / 'out2'), '--skip-scan'])[1])

    def test_report_goes_to_a_file_outside_the_tree(self):
        repo = self.tmp / 'repo'
        init_repo(repo, CLEAN)
        out = self.tmp / 'out'
        report = self.tmp / 'report.txt'
        code, _ = run_main(['--tree', str(repo), str(out), '--skip-scan', '--report', str(report)])
        self.assertEqual(code, mpt.EXIT_SCAN_SKIPPED)
        self.assertIn('public tree:', report.read_text(encoding='utf-8'))

    def test_refuses_report_inside_the_output(self):
        repo = self.tmp / 'repo'
        init_repo(repo, CLEAN)
        out = self.tmp / 'out'
        code, text = run_main(['--tree', str(repo), str(out), '--skip-scan', '--report', str(out / 'r.txt')])
        self.assertEqual(code, mpt.EXIT_REFUSED)
        self.assertIn('--report', text)

    def test_docs_check_sets_the_docs_bit(self):
        files = dict(CLEAN)
        files['docs/bad.md'] = 'see ' + PRIVATE_PATH_SAMPLE + ' and run 73\n'
        files['docs/release/public-docs.txt'] = '# fixture allowlist' + chr(10) + 'docs/guide.md' + chr(10) + 'docs/bad.md' + chr(10)
        repo = self.tmp / 'repo'
        init_repo(repo, files)
        out = self.tmp / 'out'
        code, text = run_main(['--tree', str(repo), str(out), '--skip-scan'])
        # The guard flags the local path in the same file, so both bits are set.
        self.assertEqual(code, mpt.EXIT_GUARD | mpt.EXIT_DOCS | mpt.EXIT_SCAN_SKIPPED, text)
        self.assertIn('docs check', text)
        self.assertIn('docs/bad.md', text)

    def test_quoted_text_report_sets_its_bit_when_a_span_is_unreviewed(self):
        repo = self.tmp / 'repo'
        init_repo(repo, CLEAN)
        install = self.tmp / 'install'
        install.mkdir()
        (install / 'selected.exe').write_bytes(fake_pe32())
        out = self.tmp / 'out'
        with mock.patch.object(mpt, 'run_scan', return_value=(0, 0, 0, 0, 0, 0, 0, 0, 0)),                 mock.patch.object(mpt, 'run_quoted', return_value=(3, 2, 1, 1)):
            code, text = run_main(['--tree', str(repo), str(out), '--tracked-or-untracked',
                                   '--game-dir', str(install)])
        self.assertEqual(code, mpt.EXIT_QUOTED, text)
        self.assertIn('quoted text report', text)
        self.assertIn('1 unreviewed', text)

    def test_quoted_text_report_keeps_a_clean_tree_ready(self):
        repo = self.tmp / 'repo'
        init_repo(repo, CLEAN)
        install = self.tmp / 'install'
        install.mkdir()
        (install / 'selected.exe').write_bytes(fake_pe32())
        out = self.tmp / 'out'
        with mock.patch.object(mpt, 'run_scan', return_value=(0, 0, 0, 0, 0, 0, 0, 0, 0)),                 mock.patch.object(mpt, 'run_quoted', return_value=(2, 1, 0, 0)):
            code, text = run_main(['--tree', str(repo), str(out), '--tracked-or-untracked',
                                   '--game-dir', str(install)])
        self.assertEqual(code, mpt.EXIT_OK, text)
        self.assertIn('0 unreviewed', text)

    def test_docs_check_refuses_a_private_names_file_inside_the_repo(self):
        repo = self.tmp / 'repo'
        init_repo(repo, CLEAN)
        (repo / 'names.txt').write_text('a-private-term\n', encoding='utf-8')
        code, text = run_main(['--tree', str(repo), str(self.tmp / 'out'), '--skip-scan',
                               '--private-names', str(repo / 'names.txt')])
        self.assertEqual(code, mpt.EXIT_REFUSED, text)
        self.assertIn('--private-names', text)

    def test_drop_reason_covers_every_path_rule(self):
        self.assertTrue(mpt.drop_reason('re/notes/x.md'))
        self.assertTrue(mpt.drop_reason('crates/sim/tests/a.rs'))
        self.assertTrue(mpt.drop_reason('crates/sim/src/tick/a_gold.rs'))
        self.assertTrue(mpt.drop_reason('x/golden.txt'))
        self.assertTrue(mpt.drop_reason('art/a.png'))
        self.assertTrue(mpt.drop_reason('saves/one.123'))
        self.assertTrue(mpt.drop_reason('docs/release/NOTICE.draft'))
        self.assertTrue(mpt.drop_reason('docs/release/docs-review.md'))
        self.assertIsNone(mpt.drop_reason('docs/release-checklist.md'))
        self.assertIsNone(mpt.drop_reason('docs/release-checklist.md'))
        self.assertIsNone(mpt.drop_reason('crates/formats/src/save/header.rs'))

    def test_drops_the_release_working_folder(self):
        repo = self.tmp / 'repo'
        files = dict(CLEAN)
        files['docs/release-checklist.md'] = 'the process\n'
        files['docs/release/NOTICE.draft'] = 'draft notice\n'
        files['docs/release/THIRD_PARTY.draft.md'] = 'draft\n'
        files['docs/release/docs-review.md'] = 'review\n'
        files['docs/release/public-docs.txt'] = '# fixture allowlist' + chr(10) + 'docs/guide.md' + chr(10) + 'docs/release-checklist.md' + chr(10)
        init_repo(repo, files)
        out = self.tmp / 'out'
        code, text = run_main(['--tree', str(repo), str(out), '--skip-scan'])
        self.assertEqual(code, mpt.EXIT_SCAN_SKIPPED, text)
        names = sorted(p.relative_to(out).as_posix() for p in out.rglob('*') if p.is_file())
        self.assertIn('docs/release-checklist.md', names)
        self.assertFalse([n for n in names if n.startswith('docs/release/')])
        self.assertIn('4 dropped', text)

    def test_docs_allowlist_excludes_unlisted_docs(self):
        files = dict(CLEAN)
        files['docs/other.md'] = 'a second guide\n'
        repo = self.tmp / 'repo'
        init_repo(repo, files)
        out = self.tmp / 'out'
        code, text = run_main(['--tree', str(repo), str(out), '--skip-scan'])
        self.assertEqual(code, mpt.EXIT_SCAN_SKIPPED, text)
        names = sorted(p.relative_to(out).as_posix() for p in out.rglob('*') if p.is_file())
        self.assertIn('docs/guide.md', names)
        self.assertNotIn('docs/other.md', names)
        self.assertIn('docs allowlist: 1 listed, 1 published, 1 docs excluded', text)

    def test_missing_docs_allowlist_is_refused(self):
        files = dict(CLEAN)
        del files['docs/release/public-docs.txt']
        repo = self.tmp / 'repo'
        init_repo(repo, files)
        code, text = run_main(['--tree', str(repo), str(self.tmp / 'out'), '--skip-scan'])
        self.assertEqual(code, mpt.EXIT_REFUSED, text)
        self.assertIn('no docs/release/public-docs.txt', text)
        self.assertFalse((self.tmp / 'out').exists())


if __name__ == '__main__':
    unittest.main(verbosity=2)
