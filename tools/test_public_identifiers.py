# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests for the public identifier privacy gate."""
from __future__ import annotations

import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import docs_privacy_scan
import public_guard


class PublicIdentifierTests(unittest.TestCase):
    def test_restricted_name_is_found_in_public_scope(self):
        title = 'Gang' + 'sters: ' + 'Organ' + 'ized ' + 'Cr' + 'ime'
        text = title.encode('utf-8')
        problems = public_guard.check_file('crates/game/src/video.rs', text)
        self.assertTrue(any('restricted title' in problem for problem in problems))

    def test_readme_may_name_the_game_but_nothing_else(self):
        # owner, 2026-12-24: the README names the game, as OpenRCT2 does; publisher, store and exe stay out
        title = 'Gang' + 'sters: ' + 'Organ' + 'ized ' + 'Cr' + 'ime'
        self.assertEqual(public_guard.check_file('README.md', title.encode('utf-8')), [])
        self.assertEqual(docs_privacy_scan.scan_texts({'README.md': title}, []), {})
        self.assertIn('RELEASE_NOTES.md', docs_privacy_scan.scan_texts({'RELEASE_NOTES.md': title}, []))
        for other in ('Ste' + 'am', 'gang' + 'sters.exe', 'Ei' + 'dos'):
            self.assertTrue(public_guard.check_file('README.md', other.encode('utf-8')))
            self.assertIn('README.md', docs_privacy_scan.scan_texts({'README.md': other}, []))
        self.assertEqual(set(public_guard.TITLE_ALLOW), docs_privacy_scan.TITLE_ALLOW)

    def test_store_name_is_found(self):
        text = ('Ste' + 'am').encode('utf-8')
        self.assertTrue(any('restricted' in problem for problem in public_guard.check_file('README.md', text)))

    def test_window_title_is_found(self):
        text = ('window title: "' + 'Gang' + 'sters"').encode('utf-8')
        self.assertTrue(any('restricted' in problem for problem in public_guard.check_file('README.md', text)))

    def test_publisher_name_is_found_even_as_a_file_name(self):
        text = ('Video/Cut/' + 'Ei' + 'dos.smk').encode('utf-8')
        self.assertTrue(any('restricted' in problem for problem in public_guard.check_file('crates/game/src/video.rs', text)))

    def test_non_exported_docs_are_out_of_identifier_scope(self):
        title = 'Gang' + 'sters: ' + 'Organ' + 'ized ' + 'Cr' + 'ime'
        text = title.encode('utf-8')
        self.assertEqual(public_guard.check_file('docs/private-not-exported.md', text), [])

    def test_identifier_allowlists_stay_empty(self):
        self.assertEqual(public_guard.IDENTIFIER_ALLOW, {})
        self.assertEqual(docs_privacy_scan.IDENTIFIER_ALLOW, {})


if __name__ == '__main__':
    unittest.main()
