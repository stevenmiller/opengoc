# SPDX-License-Identifier: GPL-3.0-or-later
"""Unit tests for the quoted-span part of tools/source_text_scan.py.

Run: python tools/test_source_text_scan.py
No game install is used: the functions under test are the comment/doc scan, the reviewed key and the class of a span.
"""
from __future__ import annotations

import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import source_text_scan as scan  # noqa: E402


class QuotedSpanTests(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory(prefix='opengoc-quoted-test-')
        self.tmp = pathlib.Path(self._tmp.name)

    def tearDown(self):
        self._tmp.cleanup()

    def write(self, rel, text):
        path = self.tmp / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding='utf-8', newline='\n')
        return path

    def test_markdown_line_is_read_whole(self):
        path = self.write('docs/a.md', 'a line: the box says "a quoted sentence here" and more\n')
        self.assertEqual(scan.quoted_spans(path, 'docs/a.md'), [(1, 'a quoted sentence here')])

    def test_rust_whole_line_comments_only(self):
        text = '//! "a doc comment span" here\n/// "another doc span"\nfn x() { let s = "quoted but code"; }\n// "a third comment span"\n'
        path = self.write('crates/x/src/a.rs', text)
        spans = scan.quoted_spans(path, 'crates/x/src/a.rs')
        self.assertEqual([line for line, _ in spans], [1, 2, 4])
        self.assertNotIn('quoted but code', [v for _, v in spans])

    def test_python_comments_only(self):
        text = '# "a python comment span"\nx = "a string literal not a comment"\n'
        path = self.write('tools/a.py', text)
        self.assertEqual(scan.quoted_spans(path, 'tools/a.py'), [(1, 'a python comment span')])

    def test_short_spans_are_skipped(self):
        path = self.write('docs/a.md', 'the box says "short" and "a long enough span"\n')
        self.assertEqual([v for _, v in scan.quoted_spans(path, 'docs/a.md')], ['a long enough span'])

    def test_empty_span_is_skipped(self):
        path = self.write('docs/a.md', 'a pair "" and "a long enough span"\n')
        self.assertEqual([v for _, v in scan.quoted_spans(path, 'docs/a.md')], ['a long enough span'])


class ReviewedKeyTests(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory(prefix='opengoc-reviewed-test-')
        self.repo = pathlib.Path(self._tmp.name)
        (self.repo / 'tools').mkdir()

    def tearDown(self):
        self._tmp.cleanup()

    def write_reviewed(self, body):
        (self.repo / scan.REVIEWED_FILE).write_text(body, encoding='utf-8', newline='\n')

    def test_entry_is_read_by_path_and_literal_hash(self):
        self.write_reviewed('docs/a.md\t' + scan.literal_hash('a quoted sentence here') + '\tan install path, not text\n')
        reviewed = scan.load_reviewed(self.repo)
        self.assertIn(('docs/a.md', scan.literal_hash('a quoted sentence here')), reviewed)
        self.assertEqual(scan.quoted_class('docs/a.md', 'a quoted sentence here', reviewed), 'reviewed')
        self.assertEqual(scan.quoted_class('docs/b.md', 'a quoted sentence here', reviewed), 'content candidate')
        self.assertEqual(scan.quoted_class('docs/a.md', 'another sentence entirely', reviewed), 'content candidate')

    def test_hash_is_the_first_12_hex_of_the_sha1(self):
        import hashlib
        self.assertEqual(scan.literal_hash('abc'), hashlib.sha1(b'abc').hexdigest()[:12])

    def test_wildcard_hash_is_rejected(self):
        self.write_reviewed('docs/a.md\t*\ta whole file, no\n')
        with self.assertRaises(SystemExit):
            scan.load_reviewed(self.repo)

    def test_entry_without_a_reason_is_rejected(self):
        self.write_reviewed('docs/a.md\t' + scan.literal_hash('x') + '\t \n')
        with self.assertRaises(SystemExit):
            scan.load_reviewed(self.repo)


if __name__ == '__main__':
    unittest.main()
