# SPDX-License-Identifier: GPL-3.0-or-later
"""Check the standalone build recipe without requiring a 3D renderer."""
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import independent


class IndependentTests(unittest.TestCase):
    def test_full_build_hands_each_kit_to_art_then_writes_data(self):
        with tempfile.TemporaryDirectory() as root, patch('independent.subprocess.run') as run:
            out = Path(root) / 'new city'
            independent.build(out, 'blender')
            commands = [call.args[0] for call in run.call_args_list]
            renders = [cmd for cmd in commands if cmd[0] == 'blender']
            self.assertEqual(len(renders), 7)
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
                independent.build(out, None)

    def test_play_drops_install_settings_and_does_not_rebuild(self):
        keys = ('OPENGOC_GAME_EXE', 'OPENGOC_GAME_DIR', 'GANGSTERS_DIR', 'OPENGOC_ASSET_INSTALL_ALLOW')
        with tempfile.TemporaryDirectory() as root, patch.dict(os.environ, dict.fromkeys(keys, '*')):
            with patch('sys.argv', ['independent.py', root, '--game', 'game', '--play', '--new']), \
                    patch('independent.subprocess.call', return_value=0) as launch:
                self.assertEqual(independent.main(), 0)
                env = launch.call_args.kwargs['env']
                self.assertFalse(set(keys).intersection(env))
                self.assertEqual(env['OPENGOC_ASSET_MODE'], 'independent')
                self.assertEqual(Path(env['OPENGOC_ASSET_PACK']), Path(root).resolve() / 'pack')
                self.assertIn('--new', launch.call_args.args[0])
                self.assertEqual(os.environ[keys[0]], '*')


if __name__ == '__main__':
    unittest.main()
