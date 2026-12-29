# SPDX-License-Identifier: GPL-3.0-or-later
"""Review layout contract, using only temporary synthetic frames."""
import json
import os
from pathlib import Path
import shutil
import tempfile
import unittest
from unittest.mock import patch

import art_review as review
from PIL import Image


class ReviewTests(unittest.TestCase):
    def test_fixture_uses_cargo_dependency_directories(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(review, 'run') as run:
            work = Path(folder)
            artifacts = [('game', 'release/game.exe'), ('formats', 'release/libformats.rlib'),
                         ('one', 'release/deps/libone.rlib'), ('two', 'release/build/two/hash/out/libtwo.rlib'),
                         ('derive', 'release/build/derive/hash/out/derive.dll')]
            (work/'build.log').write_text('\n'.join(json.dumps({
                'reason': 'compiler-artifact', 'target': {'name': name},
                'executable': path if name == 'game' else None, 'filenames': [path],
            }) for name, path in artifacts), encoding='utf8')
            review.build(work)
            command = run.call_args.args[1]
            for directory in ('release/deps', 'release/build/two/hash/out', 'release/build/derive/hash/out'):
                self.assertIn(f'dependency={Path(directory)}', command)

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

    def test_alternative_tabs_are_opt_in(self):
        work = Path('work')
        for wanted in (False, True):
            with patch.object(review, 'run') as run, patch.object(review.shutil, 'which', return_value='encoder'):
                review.render(work, 'blender', 1, wanted)
                review.pack(work, Path('reference'), opus_tabs=wanted)
            calls = [call.args for call in run.call_args_list]
            self.assertEqual(work/'opus-tabs.log' in [log for log, _ in calls], wanted)
            self.assertEqual('--opus-tabs' in calls[-1][1], wanted)

    def test_opus_buildings_render_and_pack_when_chosen(self):
        work = Path('work')
        for wanted in (False, True):
            with patch.object(review, 'run') as run, patch.object(review.shutil, 'which', return_value='encoder'):
                review.render(work, 'blender', 1, opus_buildings=wanted)
                review.pack(work, Path('reference'), opus_buildings=wanted)
            calls = [call.args for call in run.call_args_list]
            self.assertEqual(work/'opus-buildings.log' in [log for log, _ in calls], wanted)
            self.assertEqual('--opus-buildings' in calls[-1][1], wanted)

    def test_command_line_defaults_to_the_chosen_sets(self):
        # The owner's choices (2026-12-21): the Opus tabs and buildings unless the classic sets are asked for.
        import argparse
        seen = {}
        def capture(self, args=None, namespace=None):
            ns = argparse.ArgumentParser.parse_known_args(self, args, namespace)[0]
            seen['ns'] = ns
            raise SystemExit(0)
        for argv, tabs, buildings in ((['out'], True, True), (['out', '--tailored-tabs', '--classic-buildings'], False, False)):
            with patch.object(review.sys, 'argv', ['art_review.py', *argv]), \
                    patch.object(argparse.ArgumentParser, 'parse_args', capture):
                with self.assertRaises(SystemExit):
                    review.main()
            self.assertEqual((seen['ns'].opus_tabs, seen['ns'].opus_buildings), (tabs, buildings))

    def test_cached_renders_and_no_cache(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            runs = []

            def run(log, args, cwd=None, env=None):
                runs.append(log.stem)
                if '--' in args:  # the fake Blender writes one picture into its output folder
                    target = args[args.index('--')+1]
                    target.mkdir(parents=True, exist_ok=True)
                    (target/f'{log.stem}.png').write_text('picture')

            with patch.object(review.render_cache, 'blender_version', return_value='Blender 5.2.0'):
                cache = review.render_cache.Cache(root/'.render-cache', 'blender')

            def build(name, used):
                runs.clear()
                (root/name).mkdir()
                with patch.object(review, 'run', run):
                    review.render(root/name, 'blender', 1, True, True, used)
                return set(runs)

            blender = {'portrait', 'people', 'people-chalk', 'people-blood', 'vehicle', 'street-sundries', 'building', 'overhead', 'damage', 'cursor', 'desk-props',
                       'opus-tabs', 'opus-buildings'}
            plain = {'enamel', 'ui', 'pointers'}
            self.assertEqual(build('first', cache), blender | plain)
            self.assertEqual(build('second', cache), plain)
            self.assertEqual((root/'second/people/people.png').read_text(), 'picture')
            self.assertEqual((root/'second/people/people-chalk.png').read_text(), 'picture')
            self.assertEqual((root/'second/ui/desk-props.png').read_text(), 'picture')
            shutil.rmtree(cache.folder)
            self.assertEqual(build('uncached', None), blender | plain)
            self.assertFalse(cache.folder.exists())

    def test_no_cache_switch(self):
        import argparse
        for argv, wanted in ((['out'], True), (['out', '--no-cache'], False)):
            seen = []
            def capture(self, args=None, namespace=None):
                seen.append(argparse.ArgumentParser.parse_known_args(self, args, namespace)[0])
                raise SystemExit(0)
            with patch.object(review.sys, 'argv', ['art_review.py', *argv]), \
                    patch.object(argparse.ArgumentParser, 'parse_args', capture):
                with self.assertRaises(SystemExit):
                    review.main()
            self.assertEqual(seen[0].cache, wanted)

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
