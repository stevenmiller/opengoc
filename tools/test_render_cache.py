# SPDX-License-Identifier: GPL-3.0-or-later
"""The review's render cache, with a fake Blender and throwaway sources."""
import ast
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

import render_cache

sys.path.append(str(Path(__file__).resolve().parent/'ui_art'))
import scene_plan


class CacheTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.tools = self.root/'tools'
        for name, text in {
            'ui_art/scene.py': ("import bpy, sys\nfrom pathlib import Path\n"
                                "sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'blender'))\n"
                                "import helper\n"),
            'ui_art/helper.py': 'def late():\n    from vehicles import render\n',
            'ui_art/printer.py': 'from PIL import Image\n',
            'blender/vehicles/__init__.py': '',
            'blender/vehicles/render.py': 'import printer\n',
            'blender/third_party/model.obj': 'v 0 0 0\n',
        }.items():
            self.write(name, text)
        self.script = self.tools/'ui_art/scene.py'
        self.renders = 0

    def write(self, name, text):
        path = self.tools/name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding='utf8')

    def fake(self, folder):
        self.renders += 1
        (folder/'800').mkdir()
        (folder/'800/key.png').write_text(f'render {self.renders}')

    def run_step(self, args=('-t', '2'), blobs=(), version='Blender 5.2.0', render=None):
        with patch.object(render_cache, 'blender_version', return_value=version):
            cache = render_cache.Cache(self.root/'cache', 'blender', self.tools)
        out = Path(tempfile.mkdtemp(dir=self.root))
        hit = cache.render('step', out, render or self.fake, [self.script], args, blobs)
        return hit, (out/'800/key.png').read_text()

    def test_same_inputs_hit(self):
        self.assertEqual(self.run_step(), (False, 'render 1'))
        self.assertEqual(self.run_step(), (True, 'render 1'))
        self.assertEqual(self.renders, 1)

    def test_unrelated_module_names_do_not_change_the_key(self):
        self.run_step()
        self.write('blender/other/helper.py', 'import unrelated')
        self.write('blender/other/vehicles/render.py', 'import unrelated')
        self.assertTrue(self.run_step()[0])

    def test_inserted_path_precedes_the_callers_folder(self):
        self.write('ui_art/scene.py', 'import helper\nimport kit')
        self.write('ui_art/helper.py', "import sys\nfrom pathlib import Path\n"
                                       "sys.path[:0] = [str(Path(__file__).resolve().parents[1]/'blender')]")
        self.write('blender/kit.py', '')
        self.run_step()
        self.write('ui_art/kit.py', '')
        self.assertTrue(self.run_step()[0])
        self.write('blender/kit.py', '# changed')
        self.assertFalse(self.run_step()[0])

    def test_relative_import_stays_in_its_package(self):
        self.write('blender/vehicles/render.py', 'from . import kit')
        self.write('blender/vehicles/kit.py', '')
        self.run_step()
        self.write('blender/kit.py', '')
        self.write('ui_art/kit.py', '')
        self.assertTrue(self.run_step()[0])
        self.write('blender/vehicles/kit.py', '# changed')
        self.assertFalse(self.run_step()[0])

    def test_unknown_path_is_broad_only_for_its_script(self):
        self.write('ui_art/helper.py', 'import sys\nsys.path.append(where())\nimport part')
        self.write('blender/other/part.py', 'import trim')
        self.run_step()
        self.write('blender/unrelated/trim.py', '')
        self.assertTrue(self.run_step()[0])
        self.write('blender/other/part.py', '# changed')
        self.assertFalse(self.run_step()[0])

    def test_any_changed_input_misses(self):
        self.run_step()
        # Imported directly, from inside a function, and a model opened by path.
        for count, name in enumerate(('ui_art/scene.py', 'ui_art/helper.py', 'blender/vehicles/render.py',
                                      'blender/third_party/model.obj'), 2):
            with (self.tools/name).open('a') as stream:
                stream.write('# changed\n')
            self.assertEqual(self.run_step(), (False, f'render {count}'), name)
        for change in (dict(args=('-t', '4')), dict(blobs=[b'stamps']), dict(version='Blender 5.2.1')):
            self.assertFalse(self.run_step(**change)[0], change)

    def test_a_private_model_counts_only_where_it_is_read(self):
        model = self.root/'private/gun.fbx'
        (model.parent/'textures').mkdir(parents=True)
        model.write_text('one')
        (model.parent/'textures/skin.png').write_text('blue')
        with patch.dict('os.environ', OPENGOC_M1911_FBX=str(model)):
            self.run_step()
            self.assertTrue(self.run_step()[0])
            self.write('ui_art/helper.py', 'import pistol\n')
            self.write('blender/pistol.py', 'LENGTH = 216\n')
            self.assertFalse(self.run_step()[0])
            for path in (model, model.parent/'textures/skin.png'):
                path.write_text('changed')
                self.assertFalse(self.run_step()[0])
            self.assertTrue(self.run_step()[0])
        self.assertFalse(self.run_step()[0])    # our own pistol, without the model

    def test_pillow_code_is_not_a_blender_input(self):
        self.run_step()
        self.write('ui_art/printer.py', 'from PIL import Image\n# changed\n')
        self.assertTrue(self.run_step()[0])

    def test_a_failed_render_is_not_kept(self):
        def broken(folder):
            (folder/'half.png').write_text('half')
            raise RuntimeError('Blender failed')

        with self.assertRaises(RuntimeError):
            self.run_step(render=broken)
        self.assertEqual(list((self.root/'cache/step').iterdir()), [])
        self.assertFalse(self.run_step()[0])

    def test_sources_edited_during_a_render_are_not_stored(self):
        def edited(folder):
            self.fake(folder)
            self.write('ui_art/helper.py', '# saved while Blender was running\n')

        self.run_step(render=edited)
        self.assertEqual(list((self.root/'cache/step').iterdir()), [])


class SourceTests(unittest.TestCase):
    """The real tree: what the import scan must see for a hit to be safe."""

    def test_studios_use_their_own_modules(self):
        here = render_cache.TOOLS/'blender'
        opus = render_cache.sources([here/'buildings_opus/render.py'])
        self.assertEqual({p for p in opus if p.name == 'kit.py'}, {here/'buildings_opus/kit.py'})
        cursor = render_cache.sources([here/'loading/render.py'])
        self.assertIn(here/'vehicles/render.py', cursor)
        self.assertNotIn(here/'buildings_opus/render.py', cursor)
        # accountant adds the parent path used by a later import in miniatures.
        self.assertIn(here/'buildings/overhead.py', render_cache.sources([here/'portraits/miniatures.py']))

    def test_each_sitting_reads_its_own_module(self):
        here = render_cache.TOOLS/'ui_art'
        for sitting in scene_plan.SITTINGS:
            module = here/(scene_plan.MODULES[sitting.tag] + '.py')
            found = render_cache.sources([here/'scene_models.py', module])
            for name in (module.name, 'scene_plan.py', 'order_models.py', 'key_models.py'):
                self.assertIn(here/name, found, sitting.tag)
            self.assertNotIn(here/'scene_print.py', found, sitting.tag)

    def test_only_the_sitting_table_imports_by_name(self):
        # A module imported by a computed name is invisible to the scan.
        dynamic = set()
        for tree in render_cache.TREES:
            for path in (render_cache.TOOLS/tree).rglob('*.py'):
                for node in ast.walk(ast.parse(path.read_bytes())):
                    if isinstance(node, ast.Call):
                        name = getattr(node.func, 'id', getattr(node.func, 'attr', None))
                        if name in ('import_module', '__import__', 'run_path', 'run_module', 'exec_module'):
                            dynamic.add(path.name)
        self.assertEqual(dynamic, {'scene_models.py'})


if __name__ == '__main__':
    unittest.main()
