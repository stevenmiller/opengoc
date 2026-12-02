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
        problems = public_guard.check_file('README.md', text)
        self.assertTrue(any('restricted title' in problem for problem in problems))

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
