# SPDX-License-Identifier: GPL-3.0-or-later
"""Check the standalone build recipe without requiring a 3D renderer."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import independent


def _ran(returncode, stdout='', stderr=''):
    return subprocess.CompletedProcess([], returncode, stdout, stderr)


class IndependentTests(unittest.TestCase):
    def test_full_build_hands_each_kit_to_art_then_writes_data(self):
        with tempfile.TemporaryDirectory() as root, patch('independent.subprocess.run') as run:
            out = Path(root) / 'new city'
            independent.build(out, 'blender', full=True)
            commands = [call.args[0] for call in run.call_args_list]
            renders = [cmd for cmd in commands if cmd[0] == 'blender']
            self.assertEqual(len(renders), 9)  # seven kits, the people and the vehicles in two steps
            for cmd in renders:
                self.assertTrue(cmd[cmd.index('-P') + 1].is_file())
            art, data = commands[-2:]
            self.assertEqual(art[1].name, 'make_art_pack.py')
            self.assertEqual(data[1].name, 'make_data_pack.py')
            self.assertEqual(art[2], data[2])
            for name in ('vehicle', 'people', 'building', 'damage', 'overhead', 'portrait', 'cursor'):
                folder = art[art.index('--' + name + '-pngs') + 1]
                self.assertTrue(any(folder in cmd for cmd in renders))
            self.assertIn('--damage', next(cmd for cmd in renders if out / 'damage' in cmd))
            with self.assertRaises(FileExistsError):
                independent.build(out, 'blender')

    def test_quick_build_gives_the_interface_renderer_the_checked_blender(self):
        with tempfile.TemporaryDirectory() as root, patch('independent.subprocess.run') as run:
            independent.build(Path(root) / 'city', '/opt/blender-5.2/blender')
            commands = [call.args[0] for call in run.call_args_list]
            self.assertFalse([cmd for cmd in commands if 'blender' in str(cmd[0])])
            ui = next(cmd for cmd in commands if cmd[1].name == 'render.py')
            self.assertEqual(ui[ui.index('--blender') + 1], '/opt/blender-5.2/blender')
            art = next(cmd for cmd in commands if cmd[1].name == 'make_art_pack.py')
            self.assertFalse([a for a in art if str(a).endswith('-pngs') and a != '--ui-pngs'])

    def test_sound_build_asks_for_the_sound_bank_and_play_then_unmutes(self):
        from sound_samples import build as audio
        self.assertEqual(independent.SOUND_MARKER, audio.MARKER)
        with tempfile.TemporaryDirectory() as root, patch('independent.subprocess.run') as run:
            independent.build(Path(root) / 'city', 'blender', ffmpeg='/usr/bin/ffmpeg')
            art = next(call.args[0] for call in run.call_args_list if call.args[0][1].name == 'make_art_pack.py')
            self.assertEqual(art[art.index('--ffmpeg') - 1:art.index('--ffmpeg') + 2],
                             ['--sound', '--ffmpeg', '/usr/bin/ffmpeg'])
        with tempfile.TemporaryDirectory() as root:
            pack = Path(root) / 'pack'
            pack.mkdir()
            (pack / 'manifest.toml').write_text('')
            game = Path(root) / 'game'
            game.write_bytes(b'')
            argv = ['independent.py', root, '--game', str(game), '--play']
            with patch('sys.argv', argv), patch('independent.subprocess.call', return_value=0) as launch:
                independent.main()
                self.assertIn('--mute', launch.call_args.args[0])
                (pack / independent.SOUND_MARKER).write_text('')
                independent.main()
                self.assertNotIn('--mute', launch.call_args.args[0])

    def test_blender_check_reads_the_version_and_explains_failures(self):
        self.assertEqual(independent.blender_version('Blender 5.2.3 LTS\n\tbuild date: x'), (5, 2))
        self.assertIsNone(independent.blender_version('bash: blender: command not found'))
        with patch('independent.shutil.which', return_value=None), self.assertRaises(SystemExit) as gone:
            independent.check_blender('blender-that-is-not-there')
        self.assertIn('quick build too', str(gone.exception))
        with patch('independent.shutil.which', return_value='/x/blender'):
            with patch('independent.subprocess.run', return_value=_ran(0, 'Blender 5.2.3 LTS\n')):
                self.assertEqual(independent.check_blender('blender'), '/x/blender')
            with patch('independent.subprocess.run', return_value=_ran(0, 'Blender 4.2.1 LTS\n')), \
                    self.assertRaises(SystemExit) as old:
                independent.check_blender('blender')
            self.assertIn('too old', str(old.exception))
            lib = 'blender: error while loading shared libraries: libSM.so.6: cannot open shared object file'
            with patch('independent.subprocess.run', return_value=_ran(127, '', lib)), \
                    patch('independent.sys.platform', 'linux'), self.assertRaises(SystemExit) as broken:
                independent.check_blender('blender')
            self.assertIn('libSM.so.6', str(broken.exception))
            self.assertIn('apt install', str(broken.exception))

    def test_build_checks_blender_before_making_the_folder(self):
        with tempfile.TemporaryDirectory() as root:
            out = Path(root) / 'city'
            with patch('sys.argv', ['independent.py', str(out), '--blender', 'blender-that-is-not-there']), \
                    patch('independent.shutil.which', return_value=None), self.assertRaises(SystemExit):
                independent.main()
            self.assertFalse(out.exists())

    def test_play_drops_install_settings_and_does_not_rebuild(self):
        keys = ('OPENGOC_GAME_EXE', 'OPENGOC_GAME_DIR', 'GANGSTERS_DIR', 'OPENGOC_ASSET_INSTALL_ALLOW')
        with tempfile.TemporaryDirectory() as root, patch.dict(os.environ, dict.fromkeys(keys, '*')):
            (Path(root) / 'pack').mkdir()
            (Path(root) / 'pack' / 'manifest.toml').write_text('')
            game = Path(root) / 'game'
            game.write_bytes(b'')
            with patch('sys.argv', ['independent.py', root, '--game', str(game), '--play', '--new']), \
                    patch('independent.subprocess.run') as run, \
                    patch('independent.subprocess.call', return_value=0) as launch:
                self.assertEqual(independent.main(), 0)
                run.assert_not_called()
                env = launch.call_args.kwargs['env']
                self.assertFalse(set(keys).intersection(env))
                self.assertEqual(env['OPENGOC_ASSET_MODE'], 'independent')
                self.assertEqual(Path(env['OPENGOC_ASSET_PACK']), Path(root).resolve() / 'pack')
                self.assertIn('--new', launch.call_args.args[0])
                self.assertEqual(os.environ[keys[0]], '*')

    def test_play_on_a_folder_without_a_build_names_the_finished_ones(self):
        with tempfile.TemporaryDirectory() as root:
            for name in ('my-city', 'other city'):
                (Path(root) / name / 'pack').mkdir(parents=True)
                (Path(root) / name / 'pack' / 'manifest.toml').write_text('')
            (Path(root) / 'half-built' / 'pack').mkdir(parents=True)
            game = Path(root) / 'game'
            game.write_bytes(b'')
            with patch('sys.argv', ['independent.py', str(Path(root) / 'my-city3'), '--game', str(game), '--play']), \
                    patch('independent.subprocess.call') as launch, \
                    patch('argparse.ArgumentParser.exit', side_effect=SystemExit) as stop, \
                    patch('sys.stderr'), self.assertRaises(SystemExit):
                independent.main()
            launch.assert_not_called()
            message = stop.call_args.args[1]
            self.assertIn('my-city3', message)
            self.assertIn('my-city, other city', message)
            self.assertNotIn('half-built', message)

    def test_a_missing_game_program_is_reported_with_the_build_command(self):
        with tempfile.TemporaryDirectory() as root:
            (Path(root) / 'pack').mkdir()
            (Path(root) / 'pack' / 'manifest.toml').write_text('')
            with patch('sys.argv', ['independent.py', root, '--game', str(Path(root) / 'game.exe'), '--play']), \
                    patch('independent.subprocess.call') as launch, \
                    patch('argparse.ArgumentParser.exit', side_effect=SystemExit) as stop, \
                    patch('sys.stderr'), self.assertRaises(SystemExit):
                independent.main()
            launch.assert_not_called()
            self.assertIn('cargo build --release -p game', stop.call_args.args[1])


if __name__ == '__main__':
    unittest.main()
