# SPDX-License-Identifier: GPL-3.0-or-later
"""Review layout contract, using only temporary synthetic frames."""
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import art_review as review
from PIL import Image


class ReviewTests(unittest.TestCase):
    def test_desk_props_render_into_the_finished_ui_kit(self):
        work = Path('work')
        with patch.object(review, 'run') as run:
            review.render(work, 'blender', 1)
        calls = [call.args for call in run.call_args_list]
        props, = [args for log, args in calls if log == work/'desk-props.log']
        self.assertEqual(props[0], 'blender')
        self.assertEqual(props[-4:], ['-P', review.ROOT/'tools/blender/office/desk_props.py', '--', work/'ui'])
        logs = [log for log, args in calls]
        self.assertLess(logs.index(work/'ui.log'), logs.index(work/'desk-props.log'))

    def test_all_kits_share_one_pack(self):
        with patch.object(review, 'run') as run, patch.object(review.shutil, 'which', return_value='encoder'):
            self.assertTrue(review.pack(Path('work'), Path('reference')))
        run.assert_called_once()
        args = run.call_args.args[1]
        self.assertEqual(args[-3:], ['--sound', '--ffmpeg', str(Path('encoder').resolve())])
        args = args[:-3]
        self.assertEqual(args[-len(review.TABS):], review.TABS)
        args = args[:-len(review.TABS)]
        self.assertEqual(args[-4:], ['--font-metrics', Path('reference'), '--traffic-layout',
                                    Path('reference/Graphics/MEDMAP_VEHICLES.spr')])
        self.assertEqual(dict(zip(args[3:-4:2], args[4:-4:2])),
                         {f'--{kit}-pngs': Path('work')/kit for kit in
                          ('vehicle', 'people', 'building', 'damage', 'overhead', 'portrait', 'cursor', 'ui')})

    def test_encoder_discovery_and_effects_only(self):
        with patch.dict(os.environ, ProgramFiles='programs'), patch.object(review.shutil, 'which') as which:
            which.side_effect = [None, 'bundled', 'custom']
            self.assertEqual(review.find_ffmpeg(), 'bundled')
            which.assert_called_with(str(Path('programs/Krita (x64)/bin/ffmpeg.exe')))
            self.assertEqual(review.find_ffmpeg('override'), 'custom')
            which.assert_called_with('override')
        with patch.object(review, 'run') as run, patch.object(review.shutil, 'which', return_value=None):
            self.assertFalse(review.pack(Path('work'), Path('reference')))
            self.assertEqual(run.call_args.args[1][-2:], ['--sound', '--no-music'])

    def test_pairs_and_modes(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            install = root/'source'
            for folder in (install, root/'pack'):
                (folder/'Graphics').mkdir(parents=True)
                for title in ('Loading', 'Prison'):
                    for size in (640, 800):
                        Image.new('RGB', (4, 4)).save(folder/'Graphics'/f'{title}{size}.bmp')

            calls = []

            def run(log, args, cwd, env):
                if args[-2] not in ('--png', '--menu-png'):
                    return
                new = cwd.name == 'new'
                if new:
                    self.assertEqual(env['OPENGOC_ASSET_MODE'], 'packonly')
                    self.assertEqual(Path(env['OPENGOC_ASSET_PACK']), root/'pack')
                else:
                    self.assertNotIn('OPENGOC_ASSET_PACK', env)
                calls.append((cwd.name, log.stem))
                Image.new('RGB', (16, 16), 'red' if new else 'blue').save(args[-1])

            with patch.dict(os.environ, OPENGOC_ASSET_PACK='wrong'), patch.object(review, 'run', run):
                review.capture(root, 'game', 'fixture', install, 'exe')
            self.assertEqual(len(set(calls)), 136)
            for mode in ('new', 'install'):
                for size in (640, 800):
                    for key in ('main', 'book-info', 'book-fleet', 'week-box'):
                        self.assertIn((mode, f'{key}-{size}'), calls)
            self.assertEqual(len(calls), len(set(calls)))
            out = root/'proofs'
            with patch.object(review, 'git', return_value='abc12345'):
                review.publish(root, out, 'abc12345', music=False)
            notes = (out/'README.txt').read_text(encoding='utf8')
            self.assertIn('--traffic-layout --sound', notes)
            self.assertIn('FFmpeg not found', notes)
            self.assertEqual(len(list(out.glob('*.png'))), 74)
            self.assertEqual((out/'index.html').read_text().count('<img '), 74)
            with Image.open(out/'skills-3x-800.png') as pair:
                self.assertEqual(pair.size, (2*56*3+4, 488*3+24))
            with Image.open(out/'main.png') as pair:
                self.assertEqual(pair.getpixel((0, 24)), (255, 0, 0))
                self.assertEqual(pair.getpixel((pair.width-1, 24)), (0, 0, 255))


if __name__ == '__main__':
    unittest.main()
