# SPDX-License-Identifier: GPL-3.0-or-later
"""Unit tests for tools/docs_privacy_scan.py on throwaway folders.

Run: python tools/test_docs_privacy_scan.py
No game data and no install are used: every fixture is a fake document written into the system temp folder.
"""
from __future__ import annotations

import contextlib
import io
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import docs_privacy_scan as dps  # noqa: E402

USERS_PATH = 'C:' + '\\' + 'Users' + '\\' + 'nobody' + '\\' + 'x.txt'
UNC_PATH = '\\' * 2 + 'server' + '\\' + 'share' + '\\' + 'file'
SAVE_SHAPE = 'Week 12.345'
PRIVATE_TERM = 'a-private-name'


def run_main(argv):
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf):
        code = dps.main(argv)
    return code, buf.getvalue()


class DocsPrivacyScanTests(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory(prefix='opengoc-docs-scan-test-')
        self.tmp = pathlib.Path(self._tmp.name)

    def tearDown(self):
        self._tmp.cleanup()

    def write(self, rel, text):
        path = self.tmp / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding='utf-8', newline='\n')
        return path

    def test_clean_tree_exits_zero(self):
        self.write('docs/a.md', '# A\n\naddresses and ids only: 0x401000\n')
        self.write('README.md', 'a clean README\n')
        code, text = run_main([str(self.tmp)])
        self.assertEqual(code, 0, text)
        self.assertIn('0 file(s) with findings', text)

    def test_every_category_is_found(self):
        self.write('docs/bad.md', '\n'.join([
            'see ' + USERS_PATH,
            'or ' + UNC_PATH,
            'the notes in re/notes/x.md',
            'a gold table x_gold.rs',
            'run 73 did this',
            'the hand-off note',
            'helper agent wrote it',
            'compare ' + SAVE_SHAPE,
        ]) + '\n')
        code, text = run_main([str(self.tmp)])
        self.assertEqual(code, 1)
        self.assertIn('docs/bad.md', text)
        self.assertIn('path', text)
        self.assertIn('keepout', text)
        self.assertIn('worklog', text)
        self.assertIn('save-shape', text)

    def test_output_never_repeats_the_matched_text(self):
        self.write('docs/bad.md', 'see ' + USERS_PATH + '\n')
        code, text = run_main([str(self.tmp)])
        self.assertEqual(code, 1)
        self.assertNotIn('nobody', text)
        self.assertNotIn('x.txt', text)

    def test_private_names_file(self):
        names = self.tmp / 'names.txt'
        names.write_text('# private terms\n' + PRIVATE_TERM + '\n', encoding='utf-8')
        self.write('docs/bad.md', 'this mentions ' + PRIVATE_TERM + ' once\n')
        code, text = run_main([str(self.tmp), '--private-names', str(names)])
        self.assertEqual(code, 1)
        self.assertIn('private 1', text)
        self.assertNotIn(PRIVATE_TERM, text)

    def test_missing_private_names_file_is_a_usage_error(self):
        self.write('docs/a.md', 'clean\n')
        code, text = run_main([str(self.tmp), '--private-names', str(self.tmp / 'nope.txt')])
        self.assertEqual(code, 2)
        self.assertIn('cannot read', text)

    def test_keepout_paths_are_not_scanned(self):
        self.write('crates/sim/tests/x.md', 'run 99 re/notes\n')
        self.write('docs/release/NOTICE.draft', 'run 99\n')
        self.write('docs/a.md', 'clean\n')
        code, text = run_main([str(self.tmp)])
        self.assertEqual(code, 0, text)

    def test_policy_files_are_allowed(self):
        self.write('docs/keep-out.md', 'kept out: re/notes, *_gold\n')
        code, text = run_main([str(self.tmp)])
        self.assertEqual(code, 0, text)

    def test_root_texts_are_scanned(self):
        self.write('README-SOURCE.txt', 'saved games from ' + SAVE_SHAPE + '\n')
        code, text = run_main([str(self.tmp)])
        self.assertEqual(code, 1)
        self.assertIn('README-SOURCE.txt', text)

    def test_single_file_mode(self):
        path = self.write('docs/one.md', 'a hand-off note and nothing else' + chr(10))
        code, text = run_main(['--text', str(path)])
        self.assertEqual(code, 1)
        self.assertIn('docs/one.md', text)
        self.assertNotIn('hand-off', text)

    def test_iteration_ids_are_allowed(self):
        # The project rule is counts, ids and addresses only: "run 73" is an iteration id, not private data.
        path = self.write('docs/one.md', 'measured in run 73 on a fabricated world' + chr(10))
        code, text = run_main(['--text', str(path)])
        self.assertEqual(code, 0, text)

    def test_analysis_paths_are_flagged_but_tool_names_are_not(self):
        kept = self.write('docs/a.md', 'checked in the Ghidra emulator with EmuWeek' + chr(10))
        self.assertEqual(run_main(['--text', str(kept)])[0], 0)
        path = self.write('docs/b.md', 'see tools/ghidra_scripts/EmuWeek.java' + chr(10))
        self.assertEqual(run_main(['--text', str(path)])[0], 1)

    def test_list_prints_the_patterns(self):
        code, text = run_main(['--list'])
        self.assertEqual(code, 0)
        for category in dps.CATEGORIES:
            self.assertIn(category, text)

    def test_not_a_folder_is_a_usage_error(self):
        code, text = run_main([str(self.tmp / 'missing')])
        self.assertEqual(code, 2)
        self.assertIn('not a folder', text)

    def test_skip_explains_keep_out_and_allow(self):
        self.assertEqual(dps.skip('re/notes/a.md'), 'keep-out')
        self.assertEqual(dps.skip('crates/sim/tests/a.md'), 'keep-out')
        self.assertIn('policy', dps.skip('docs/keep-out.md'))
        self.assertIsNone(dps.skip('docs/systems/tick.md'))


if __name__ == '__main__':
    unittest.main(verbosity=2)
