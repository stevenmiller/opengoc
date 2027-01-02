# SPDX-License-Identifier: GPL-3.0-or-later
import json
import pathlib
import struct
import tempfile
import unittest

import make_art_pack as art


def read_bank(data):
    count, = struct.unpack_from('<I', data)
    images = []
    for i in range(count):
        w, h, x, y, fw, fh, offset = struct.unpack_from('<hhhhhhI', data, 4 + i * 16)
        images.append((w, h, x, y, fw, fh, data[offset:offset + w * h]))
    return images


class ArtPackTests(unittest.TestCase):
    def test_plan_and_rooftop_civic_pictures_agree(self):
        from blender.buildings import overhead_layout, roles
        from blender.vehicles import map_symbols

        # City Plan block for each civic pin in the rooftop bank.
        blocks = (42, 43, 44, 45, 46, 47, 48, 51, 52, 53, 54, 57, 6)
        self.assertEqual([overhead_layout.PICTURES[n] for n in blocks],
                         [map_symbols.CIVIC[i] for i in range(21, 34)])
        self.assertEqual(overhead_layout.PICTURES[6], roles.CIVIC[8].sign)

    def test_paving_joint_grid(self):
        from blender.buildings import overhead_layout as layout

        for n, mask in layout.QUADS.items():
            flags = {(10 * (q[1] == 'r'), 10 * (q[0] == 'b')) for q in mask.split()}
            actual = {(x, y) for a, b, c, d in layout.paving_joints(n)
                      for x in range(a, c) for y in range(b, d)}
            expected = set()
            for x, y in flags:
                if x == 0 or (x-10, y) in flags:
                    expected.update((x, y+i) for i in range(10))
                if y == 0 or (x, y-10) in flags:
                    expected.update((x+i, y) for i in range(10))
            self.assertEqual(actual, expected, n)

    def test_landing_stone_and_posts_fit_both_views(self):
        from unittest.mock import Mock
        from PIL import Image
        from blender.buildings import convert, layout, surfaces
        from make_data_pack import rendered_locations, waterfront

        locations = rendered_locations()['locations']
        for i in (*range(0x44, 0x54), *range(0x57, 0x5b)):
            for turn in (0, 1):
                name = waterfront(i, turn)
                grid = locations[i]['grids'][turn]
                for piece, x, y in layout.MODULES[name]:
                    self.assertEqual(grid['cells'][x][y], piece, (name, turn))
                if not name.startswith('pier_'):
                    continue
                model = Mock(cells=(), variant=0)
                surfaces.BUILDERS[name](model)
                boxes = [call.args for call in model.box.call_args_list]
                cx, cy = surfaces.corner(name[-1], 12, 12)
                stone = [b for b in boxes if b[3] >= 0 and b[4] == b[5] and b[4] > 4]
                self.assertTrue(stone)
                for ink, x, y, z, w, d, h in stone:
                    self.assertNotEqual(ink, 'iron')
                    self.assertTrue(0 <= x+y and x+y+w+d <= layout.WIDTH, name)
                for ink, x, y, z, w, d, h in boxes:
                    if ink == 'lead':
                        along = (x+w/2-cx) * (1 if name[-1] in 'nw' else -1)
                        self.assertGreater(along, 14, name)
                # The dark core meets the 23-unit foot, but cannot
                # extend through the middle of its exposed face.
                core, = [b for b in boxes if b[0] == 'joint' and b[3] == -56 and b[6] == 50]
                start, end = core[2], core[2]+core[5]
                overlap = min(end, cy+11.5)-max(start, cy-11.5)
                self.assertTrue(0 < overlap <= 1, (name, overlap))
                # A fully painted backdrop must disappear above the cap,
                # while its centre survives every staggered cell boundary.
                image = Image.new('RGBA', (192, layout.height(name)), 'white')
                shapes = dict.fromkeys((p for p, _, _ in layout.cells(name)), 'full')
                mask = Image.new('L', image.size)
                for _, box, clip in convert.clipped_cells(image, name, shapes):
                    mask.paste(Image.frombytes('L', (32, 32), clip), box)
                top = image.height-80+(cx-cy)//2-52
                if name != 'pier_s':  # the near cap has river behind it
                    self.assertFalse(mask.getpixel((cx+cy, top-1)), name)
                self.assertTrue(all(mask.getpixel((cx+cy, top+j)) for j in range(52)), name)

    def test_raised_fences_stop_at_the_near_kerb(self):
        from blender.buildings import convert, layout, street_landmarks

        data = bytearray([1]) * (8192*1028)
        grass = bytearray([convert.INKS[-1]]) * len(data)
        street_landmarks.trim_fences(data)
        street_landmarks.trim_fences(grass)
        for name in layout.MODULES:
            if name.startswith('fence_'):
                for p, x, y in layout.cells(name):
                    for i in range(1024):
                        u, v = x+i%32, y+i//32
                        inside = 2*(v-96) < min(u, 191-u)
                        self.assertEqual(bool(data[p*1028+i]), inside, (name, u, v))
                        self.assertEqual(bool(grass[p*1028+i]), inside and 2*(95-v) < min(u, 191-u),
                                         (name, u, v))

    def test_civic_bays_and_roof_joins_on_both_faces(self):
        from PIL import Image
        from blender.buildings import street_landmarks as kit

        # Unroll both walls of every civic tile. The first floor and
        # outer ground-floor windows must match the adjoining wing.
        wing = Image.new('RGBA', (192, 352), '#ab9876')
        for role, (_, kind, _, _) in kit.CIVIC.items():
            for variant in (0, 1):
                front, side = (kit.civic(wing, role, entry, variant) for entry in (True, False))
                for face in (0, 1):
                    for u in range(96):
                        x = 191-u if face else u
                        foot = front.height-16-(95-u)//2
                        depth = 84 if 27 <= u < 69 or kind in ('watch', 'stacks') else 0
                        box = (x, foot-175, x+1, foot-depth)
                        self.assertEqual(front.crop(box).tobytes(), side.crop(box).tobytes(),
                                         (role, variant, face, u))
                        if u == 48:
                            self.assertNotEqual(front.getpixel((x, foot-30)), side.getpixel((x, foot-30)))
                        # The roof joint is darker than the projecting
                        # stone rim, even where the next wing changes style.
                        y = front.height-263+u//2
                        for tile in (front, side):
                            self.assertLess(sum(tile.getpixel((x, y))[:3]),
                                            sum(tile.getpixel((x, y+2))[:3]), (role, variant, face, u))

    def test_independent_landmark_roofs_and_frontage(self):
        from itertools import combinations
        from PIL import Image, ImageChops
        from blender.buildings import street_landmarks as art

        wing = Image.new('RGBA', (192, 352))
        self.assertEqual(set(art.CIVIC), set(range(14)) - {10})
        crowns = {n: art.civic(wing, n, True, 0).crop((0, 0, 192, 210)) for n in art.CIVIC}
        # Neither the central lantern nor its smaller repeats should
        # reach the adjoining roof. Check both sides above the roofline.
        for variant in (0, 1):
            lantern = art.civic(wing, 6, True, variant)
            plain = art.civic(wing, 6, False, variant)
            for x in (16, 175):
                self.assertEqual(lantern.getpixel((x, 146)), plain.getpixel((x, 146)))
            self.assertTrue(lantern.getpixel((96, 146))[3])
        for role in art.CIVIC:
            for variant in (0, 1):
                alpha = art.civic(wing, role, True, variant).getchannel('A')
                # Even columns lose half a row above the first cell.
                self.assertIsNone(alpha.crop((0, 0, 192, 16)).getbbox(), (role, variant))
        for model in ('vault', 'crane'):
            crowns[model] = art.stack(model, 'roof', 0)
            for section in ('roof', 'base', 'upper'):
                a, b = [art.stack(model, section, i) for i in range(2)]
                delta = ImageChops.difference(a.convert('RGB'), b.convert('RGB')).convert('L')
                self.assertGreater(sum(v > 12 for v in delta.tobytes()), 800, (model, section))
        # Align roof planes before comparing the silhouette and the
        # actual roof detail. Ignore the shared lower walls.
        def aligned(key):
            offset = 153 if isinstance(key, int) else 137
            return crowns[key].crop((0, offset-130, 192, offset+48))

        for a, b in combinations(crowns, 2):
            delta = ImageChops.difference(aligned(a), aligned(b))
            self.assertGreater(sum(v > 24 for v in delta.convert('RGB').convert('L').tobytes()), 250, (a, b))

    def test_independent_packed_landmarks(self):
        """Use the same optional finished pack as the seven-start street audit."""
        import os
        from itertools import combinations
        from blender.buildings import street_landmarks as kit
        pack = os.environ.get('OPENGOC_TEST_GROUND_PACK')
        if not pack:
            self.skipTest('set OPENGOC_TEST_GROUND_PACK to check the finished street kit')
        root = pathlib.Path(pack)
        tiles = root / 'Graphics/Map Graphics'
        data = (tiles / 'locations.tyl').read_bytes()
        d = json.loads((root / 'world/locations.json').read_text())
        colours = [tuple(map(int, row.split())) for row in (tiles / 'street.pal').read_text().splitlines()[3:]]
        rows = {}
        for row in (tiles / 'street-variants.tsv').read_text().splitlines():
            fields = row.removeprefix('cut\t').split()
            if fields[0] == 'tile':
                ids = list(map(int, fields[1:]))
                rows[ids[0]] = ids

        def profile(i):
            grid = d['locations'][i]['grids'][0]
            for p in (p for col in grid['cells'] for p in col if p):
                self.assertIn(data[p*1028+1025] >> 5, (1, 4), (i, p))
            alpha = kit.read_grid(grid, data, colours).getchannel('A')
            return [alpha.height-(alpha.crop((x, 0, x+1, alpha.height)).getbbox() or (0, alpha.height))[1]
                    for x in range(192)]

        business, warehouse, church, civic = (d['table'][k] for k in (3, 6, 7, 8))
        models = [warehouse, church+1, *range(civic, civic+14)]
        frontages = [warehouse, *(d['table'][11]+part for part in (0, 23, 24, 25)),
                     *range(0x44, 0x48)]
        for role in (67, 102, 124):
            i = business+role
            mid, _, top = d['sequences'][d['records'][i]['bytes'][0]]
            frontages.extend([i, *mid, *top])
            if role != 102:
                models.append(top[0])
        profiles = {i: profile(i) for i in models}
        for a, b in combinations(models, 2):
            self.assertGreater(sum(abs(x-y) for x, y in zip(profiles[a], profiles[b])), 192, (a, b))

        # pack_choice alternates even and odd indices between neighbours.
        # Disjoint sets cap repeats at two out of three on any straight side.
        for _, _, tops in d['sequences']:
            frontages.extend(tops)
        for i in set(frontages):
            pieces = [p for col in d['locations'][i]['grids'][0]['cells'] for p in col if p]
            groups = [rows[p] for p in pieces if p in rows]
            self.assertTrue(groups, i)
            count = len(groups[0])
            self.assertTrue(count % 2 == 0 and all(len(g) == count for g in groups), i)
            images = [b''.join(data[p*1028:p*1028+1024] for p in choice) for choice in zip(*groups)]
            self.assertTrue(set(images[::2]).isdisjoint(images[1::2]), i)

    def test_independent_streetcar_gate_and_shadow(self):
        from blender.vehicles.independent import scale_tram
        with tempfile.TemporaryDirectory() as folder:
            root = pathlib.Path(folder)
            path = root / 'PlaceholderVehicles.spr'
            (root / 'vehicle-shadows.tsv').write_text('7\t160\n')
            car = (88, 52, 20, 28, 128, 96)
            tram = (110, 84, 9, 0, 128, 96)
            shadow = (102, 50, 17, 37, 128, 96)
            frames = [car]*112 + [tram]*16 + [car]*32 + [shadow]*16
            path.write_bytes(art.framed_bank([(f, bytes([24])*(f[0]*f[1])) for f in frames]))
            scale_tram(root)
            bank = path.read_bytes()
            for i, (w, h, x, y, fw, fh, pixels) in enumerate(read_bank(bank)):
                if 112 <= i < 128 or i >= 160:
                    self.assertLessEqual(abs(2*x+w-fw-(10 if i >= 160 else 0)), 1)
                    self.assertTrue(0 <= y <= fh-h)
                    if i < 128:
                        self.assertTrue(1.5 < w/car[0] < 1.8 and h >= 96)
                    else:
                        self.assertAlmostEqual(pixels.count(0)/len(pixels), .5, places=3)
                else:
                    self.assertEqual((w, h, x, y, fw, fh), car)
            scale_tram(root)
            self.assertEqual(path.read_bytes(), bank)

    def test_plan_and_street_coverage(self):
        self.assertEqual(set(art.PLAN_CLASSES), set(range(80)))
        self.assertEqual(len(art.roof_tile(0)), 400)
        self.assertNotEqual(art.roof_tile(0), art.roof_tile(1))
        icons = [i for i, kind in art.PLAN_CLASSES.items() if kind == 'landmark_icon']
        self.assertEqual(len({art.plan_tile(i) for i in icons}), len(icons))
        self.assertEqual(set(art.street_classes()), set(range(3103)))
        self.assertEqual(set(art.street_shapes()), set(range(3103)))
        records = [line.split('\t') for line in art.street_mask_file(8192).splitlines()]
        self.assertEqual([int(row[0]) for row in records], list(range(8192)))
        self.assertEqual(records[-1][1], 'empty')
        self.assertTrue(all(len(art.street_tile(k)) == 1024 for k in set(art.street_classes().values())))

    def test_bank_roundtrip(self):
        source = [art.person(2, 3), art.person(1, 0)]
        images = read_bank(art.bank(source))
        self.assertEqual([image[-1] for image in images], source)
        self.assertTrue(all(image[:6] == (32, 32, 0, 0, 32, 32) for image in images))

    def test_window_rails_join_without_end_caps(self):
        from PIL import Image
        from ui_art import convert
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            ramp = ''.join(f'{i} {i} {i}\n' for i in range(256))
            (root/'game.pal').write_text('JASC-PAL\n0100\n256\n' + ramp, encoding='ascii')
            for name in ('Sprites.spr', 'Buttons.spr'):
                (root/name).write_bytes(art.bank([bytes(1024)]*19))
            convert.dialog_pieces(root, art.framed_bank)
            frames = [Image.frombytes('L', info[:2], data)
                      for info, data in convert.read_bank((root/'Sprites.spr').read_bytes())]
            for i in (3, 4, 7):
                rail = frames[i] if i == 7 else frames[i].transpose(Image.Transpose.TRANSPOSE)
                self.assertEqual(rail.size, (32, 4))
                for y in range(4):
                    self.assertEqual(len(set(rail.crop((0,y,32,y+1)).tobytes())), 1)
                self.assertEqual(len(set(rail.tobytes())), 2)
            for i, x, start in ((5, 0, 4), (6, 32, 0)):
                self.assertEqual(frames[i].crop((x,0,x+4,32)).tobytes(), frames[3].tobytes())
                self.assertEqual(frames[i].crop((start,32,start+32,36)).tobytes(), frames[7].tobytes())

    def test_cursor_kit_and_default_reset(self):
        try:
            from PIL import Image
        except ImportError:
            self.skipTest('Pillow is required to draw the cursor kit')
        from io import BytesIO
        import subprocess
        import sys
        tools = pathlib.Path(__file__).resolve().parent
        with tempfile.TemporaryDirectory() as tmp:
            kit = pathlib.Path(tmp) / 'kit'
            graphics = pathlib.Path(tmp) / 'pack' / 'Graphics'
            pack = [sys.executable, tools / 'make_art_pack.py', graphics.parent]
            # Exercise the whole conversion without needing Blender or its rendered art.
            kit.mkdir()
            for name, ramp in [('Loading', Image.linear_gradient), ('Prison', Image.radial_gradient)]:
                ramp('L').resize((1280, 960)).save(kit / f'{name}.png')
            for i in range(21, 25):  # a plain rod in place of each lit object
                rod = Image.new('RGBA', (416, 416))
                rod.paste((60*(i-20), 90, 40, 255), (96, 208, 368, 256))
                rod.save(kit / f'order-{i}.png')
            subprocess.run([sys.executable, tools / 'ui_art' / 'cursors.py', kit], check=True)
            subprocess.run(pack, check=True, capture_output=True)
            images = [graphics / f'{name}{w}.bmp' for name in ('Loading', 'Prison') for w in (640, 800, 1024)]
            files = [graphics / name for name in ('Sprites.spr', 'Dots.spr', 'game.pal')] + images
            before = [path.read_bytes() for path in files]
            subprocess.run([*pack, '--cursor-pngs', kit], check=True, capture_output=True)
            frames = read_bank(files[0].read_bytes())
            self.assertEqual({i for i, old in enumerate(read_bank(before[0])) if frames[i] != old},
                             {*range(8, 16), *range(19, 37)})
            self.assertEqual(len({frame[-1] for frame in frames[25:37]}), 12)
            for i in (8, 20, 21, 22, 24):  # mouse tip
                self.assertEqual(frames[i][2:4], (0, 0))
                self.assertNotEqual(frames[i][-1][0], 0)
            for w, h, x, y, _, _, _ in frames[10:16]:
                self.assertEqual((-x, -y), (w//2, h//2))
            self.assertEqual(frames[9][2:4], (-3, 0))
            # The trail is wider than its ring. Its tip sits four pixels in.
            self.assertEqual(frames[23][:4], (34, 24, -4, 0))
            self.assertNotEqual(frames[23][-1][4], 0)
            for i, extent in [(8, (11, 19)), (14, (13, 13)), (15, (13, 13)), (20, (12, 12))]:
                mark = Image.frombytes('L', frames[i][:2], frames[i][-1])
                self.assertEqual(mark.crop(mark.getbbox()).size, extent)
            # The order pointers are open rings: the street shows above and below the object.
            for i in (21, 22, 24):
                w, h, x, y, _, _, pixels = frames[i]
                self.assertEqual((w, h, x, y), (26, 26, 0, 0))
                for clear in ((14, 9), (14, 18), (18, 18), (24, 14), (14, 24), (25, 0), (0, 25)):
                    self.assertEqual(pixels[clear[1]*w + clear[0]], 0, (i, clear))
                for drawn in ((14, 5), (5, 11), (22, 11), (14, 22), (14, 13), (1, 5), (5, 1)):
                    self.assertNotEqual(pixels[drawn[1]*w + drawn[0]], 0, (i, drawn))
            self.assertEqual(len({frames[i][-1] for i in range(21, 25)}), 4)
            self.assertEqual(frames[9][-1][11*21 + 15], 0)  # beside the barred arrow
            dots = read_bank(files[1].read_bytes())
            self.assertEqual([d[:2] for d in dots], [(6, 6)]*7 + [(4, 4)]*16)
            self.assertTrue(all(0 in d[-1] and any(d[-1]) for d in dots))
            self.assertNotEqual(dots[6][-1][14], dots[6][-1][2])  # white ring round a dark centre
            pal = graphics / 'cursor.pal'
            colours = pal.read_text(encoding='ascii').splitlines()[3:]
            self.assertEqual(len({colours[d[-1][15]] for d in dots[:6]}), 6)
            r, g, b = map(int, colours[dots[0][-1][15]].split())
            self.assertGreater(r, 3 * max(g, b))  # red can be remapped for more than four gangs
            for path, w in zip(images, (640, 800, 1024)*2):
                with Image.open(BytesIO(path.read_bytes())) as im:
                    self.assertEqual((im.size, im.mode), ((w, w*3//4), 'P'))
                    self.assertGreater(len(im.getcolors()), 32)
            self.assertEqual(files[2].read_bytes(), before[2])  # game.pal untouched
            subprocess.run(pack, check=True, capture_output=True)
            self.assertFalse(pal.exists())
            self.assertEqual([path.read_bytes() for path in files], before)

    def test_portrait_parts_and_default_reset(self):
        try:
            from PIL import Image
        except ImportError:
            self.skipTest('Pillow is required for the optional Blender converter')
        from blender.portraits import convert, layout
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            src = root / 'strips'
            src.mkdir()
            for name, count in convert.STRIPS.items():
                strip = Image.new('RGBA', (count * 80, 80))
                for i in range(count):
                    strip.paste((25*i, 10, 150, 255), (80*i + 8, 5, 80*i + 72, 74))
                strip.save(src / f'{name}.png')
            art.make(root, portrait_pngs=src)
            portraits = root / 'Graphics/Portraits'
            self.assertEqual(len((portraits / 'portraits.pal').read_text().splitlines()), 259)
            for size in convert.SIZES:
                dest = portraits / str(size)
                self.assertEqual(len(list(dest.glob('*.spr'))), layout.FACES + len(layout.COSTUMES))
                layers = read_bank((dest / 'face-0.spr').read_bytes())
                self.assertEqual(len(layers), 18)
                self.assertTrue(all(r[4:6] == (size, size) for r in layers))
                self.assertEqual(len(layers[-1][-1]), size**2)
                self.assertNotIn(0, layers[-1][-1])
                other = read_bank((dest / 'face-1.spr').read_bytes())
                self.assertEqual(other[-1], layers[-1])
                for start, count in ((1, 4), (5, 6), (11, 2), (13, 4)):
                    choices = [r[-1] for r in layers[start:start+count]]
                    self.assertEqual(len(set(choices)), count)
                    self.assertTrue(all(any(pixels) for pixels in choices))
                for i, runs in layout.COSTUMES.items():
                    layers = read_bank((dest / f'outfit-{i}.spr').read_bytes())
                    self.assertEqual(len(layers), 2 * sum(run[1] for run in runs if run))
                    # Clothes are worn over the head; a blank choice is a bare head or no coat.
                    cells, half = layout.costume(i, size), len(layers)//2
                    self.assertEqual([any(r[-1]) for r in layers[:half]], [bool(cell) for cell in cells[:half]])
                    # The game draws the second half behind the head. Only the back of a hat goes there.
                    for behind, cell, front in zip(layers[half:], cells[half:], cells):
                        self.assertEqual(cell, layout.REAR.get(front))
                        self.assertTrue(cell or not any(behind[-1]))
                        if front in [layout.CELLS[hat] for hat in layout.FEDORAS]:
                            self.assertTrue(any(behind[-1]))
            art.make(root)
            self.assertFalse(any(p.is_file() for p in portraits.rglob('*')))

    def test_studio_ground_shades_only_the_cloth(self):
        from unittest.mock import patch
        from PIL import Image, ImageChops
        from blender.portraits import convert
        from ui_art import render
        for n in convert.SIZES:
            plate = convert.photo_ground(n)
            self.assertEqual(plate.tobytes(), convert.photo_ground(n).tobytes())
            # Only the paper's own inks, never the key: white round the head, a stipple in the lower corners.
            low, high = plate.getextrema()
            self.assertGreater(low, convert.INKS)
            self.assertLessEqual(high, convert.INKS+len(convert.PAPER))
            tones = [convert.PAPER[v-1-convert.INKS][0] for v in plate.tobytes()]
            corner = [tones[y*n+x] for y in range(n-8, n) for x in range(8)]
            middle = [tones[y*n+x] for y in range(n//2-4, n//2+4) for x in range(n//2-4, n//2+4)]
            self.assertGreater(sum(middle)/64, 238)
            self.assertGreater(sum(middle)/64, sum(corner)/64+8)
        sitter = Image.new('RGBA', (240, 240))
        sitter.paste((25, 10, 40, 255), (90, 0, 150, 240))
        with patch.dict(render.enamel.ART, hat=sitter), patch.dict(render.mixed.references):
            for size in ((44, 63), (33, 52)):
                tile = Image.new('RGBA', size, 'white')
                render.side_portrait('test', tile)
                old = render.mixed.references['test']
                diff = ImageChops.difference(tile.convert('RGB'), old.convert('RGB'))
                rim, left, n = render.pieces.side_socket(*size)
                self.assertEqual(diff.getbbox(), (left+2, int(rim)+2, left+n-2, int(rim)+n-2))
                self.assertIsNone(diff.crop((left+n//2-1, 0, left+n//2+2, size[1])).getbbox())
            for size in ((46, 533), (34, 416)):
                rail = Image.new('RGBA', size, 'white')
                render.side_portrait('idle', rail, rail=True)
                old = render.mixed.references['idle']
                diff = ImageChops.difference(rail.convert('RGB'), old.convert('RGB'))
                for i in range(8):
                    step = round(size[1]/8.2)
                    self.assertIsNotNone(diff.crop((0, 3+i*step, size[0], 3+(i+1)*step)).getbbox())

    def test_portrait_cuts_follow_both_sittings(self):
        try:
            from PIL import Image
        except ImportError:
            self.skipTest('Pillow is required for the optional Blender converter')
        from blender.portraits import convert, layout
        for n in convert.SIZES:
            for woman in (False, True):
                takes = [Image.new('L', (n, n), i + 1) for i in range(6)]
                parts = list(convert.parts(takes, woman, Image.new('L', (n, n), 255)))
                # The brow and glasses must move together, not with the nose
                # or hair, even when the smaller sitting is raised in frame.
                # The forehead and both temples must come from the chosen
                # hair take, regardless of the expression underneath.
                landmarks = [(0, 65, 1), (-10, 57, 1), (10, 57, 1), (-15, 53, 1),
                             (7, 52, 5), (12, 48, 5), (5, 43.5, 5),
                             (0, 39, 11), (5, 32, 13)]
                if woman:
                    landmarks.append((13, 24, 1))  # Long curl below the jaw.
                for x, z, part in landmarks:
                    u, v = layout.fit(woman, x, z)
                    point = (round((40+u)*n/80), round((80-v)*n/80))
                    hits = [i for i in (1, 5, 11, 13) if parts[i].getpixel(point)]
                    self.assertEqual(hits, [part], (n, woman, point))

    def test_the_cast_covers_every_face(self):
        from blender.portraits import bust, cast, layout
        self.assertEqual(sorted(cast.SITTERS), list(range(layout.FACES)))
        self.assertEqual(len(cast.SITTERS), sum(len(look.faces) for look in (*cast.MEN, *cast.WOMEN, *cast.OLDER)))
        self.assertTrue(set(cast.SMALL) <= set(cast.SITTERS))
        for number, look in [*cast.SITTERS.items(), *cast.SMALL.items()]:
            woman = layout.female(number)
            self.assertEqual(layout.female(cast.lead(number)), woman)
            self.assertEqual([len(look.hair), len(look.eyes), len(look.mouths)], [4, 6, 4])
            for hair in look.hair:
                self.assertTrue(set(hair.split()[1:]) <= set(bust.DYES), hair)
            for eyes in look.eyes:
                self.assertIn(eyes.split()[0], bust.BROWS)
            if woman:
                self.assertEqual(cast.whiskers(number) + cast.whiskers(number, 64), ())
        # Real variety, not one head in different colours.
        self.assertGreater(len({look.skin for look in cast.SITTERS.values()}), 30)
        self.assertGreater(len({(k.temple, k.cheek, k.jaw, k.chin, k.nose) for k in cast.SITTERS.values()}), 35)
        # A moustache or beard only on the lower faces that have one in the game.
        self.assertEqual([sum(len(cast.whiskers(n, size)) for n in range(33)) for size in (80, 64)], [39, 43])

    def test_the_small_set_has_its_own_cast(self):
        from blender.portraits import cast, convert, layout
        rendered = {f'face-{n}' for n in range(layout.FACES)} | set(cast.EXTRAS)
        self.assertTrue(rendered <= set(convert.STRIPS))
        for number in range(layout.FACES):
            self.assertEqual(cast.strip(number), f'face-{cast.lead(number)}')
            self.assertIn(cast.strip(number, 64), rendered)
            self.assertEqual(cast.sitter(number, 64) is cast.sitter(number), number not in cast.SMALL)
        # Two women change places; IDs that share a person share the strip.
        self.assertEqual([cast.strip(n, 64) for n in (49, 58)], ['face-58', 'face-49'])
        self.assertEqual(cast.strip(28, 64), cast.strip(10, 64))

    def test_every_garment_can_be_sewn(self):
        from blender.portraits import cast, convert, layout, tailor
        for name in [*layout.CELLS, *(w for names in cast.DRESSED.values() for w in names)]:
            for part in name.split(' + '):
                kind, *words = part.split()
                if kind == 'lady':
                    self.assertIn(words[0], tailor.WOMEN, name)
                else:
                    self.assertTrue(kind in tailor.HATS or kind in tailor.MEN, name)
        self.assertTrue(layout.costume(6, 64)[8] and not layout.costume(6)[8])  # the shopkeeper's straw hat
        # The small set's own colours: every name replaces a sprite of that costume, and really differs from the large card.
        for number, runs in layout.SMALL.items():
            large, small = layout.costume(number), layout.costume(number, 64)
            self.assertEqual(len(large), len(small))
            for first, names in runs.items():
                self.assertLessEqual(first+len(names), len(large)//2)
                for k, name in enumerate(names, first):
                    self.assertEqual(small[k], layout.CELLS[name] if name else None)
                    if name != 'lady coat cream':
                        self.assertNotEqual(small[k], large[k], (number, k))
        for number in layout.COSTUMES:
            cells = layout.costume(number)
            self.assertEqual(len(cells), 2*sum(run[1] for run in layout.COSTUMES[number] if run))
        # Both leaders of the start menu and the front-page faces go through the same choices: some with a hat, some bare.
        for number in (0, 1, 12, 13, 14, 15, 17, 18):
            hats = [bool(layout.costume(number)[k]) for k in layout.hat_run(number)]
            self.assertTrue(any(hats) and not all(hats), number)
        for face in range(layout.FACES):
            for seat in range(8):
                for garment in convert.attire(face, seat, hat=True):
                    self.assertIn(garment, layout.CELLS)
                    self.assertEqual(garment.startswith(('lady', 'picture', 'cloche')), layout.female(face), garment)

    def test_no_hair_above_a_hat(self):
        from PIL import Image
        from blender.portraits import convert, layout
        for n in convert.SIZES:
            crown, brim, shoulder = round(n*.1), round(n*.3), round(n*.6)
            hat = Image.new('L', (n, n))
            hat.paste(255, (n//4, crown, n//2, brim))       # a crown left of the middle
            hat.paste(255, (n//8, brim, n-n//8, brim+3))    # a wide brim
            hat.paste(255, (0, shoulder, n, n))             # the coat it comes with
            field = convert.over(hat)
            self.assertEqual(field.getpixel((n//3, crown-1)), 255)
            self.assertEqual(field.getpixel((n*3//4, brim-1)), 255)       # beside the crown, over the brim
            self.assertEqual(field.getpixel((n*3//4, brim+4)), 0)         # the face stays
            self.assertEqual(field.getpixel((1, shoulder-1)), 0)          # so does the paper over a shoulder
        hats = [c for c in layout.CELLS if layout.hatted(c)]
        self.assertEqual(len(hats), 29)
        for number in layout.COSTUMES:
            for k in layout.hat_run(number):
                cell = layout.costume(number)[k]
                self.assertTrue(cell is None or any(layout.CELLS[h] == cell for h in [*hats, 'kippa']), (number, k))

    def test_the_back_of_a_brim_goes_behind_the_head(self):
        try:
            import numpy as np
            from PIL import Image
        except ImportError:
            self.skipTest('Pillow and numpy are required for the optional Blender converter')
        from unittest.mock import patch
        from blender.portraits import brims, convert, layout
        hats = [garment for garment in layout.CELLS if layout.hatted(garment)]
        # Photographs of the real meshes: the front half of each hat in green, the inside of the back in red.
        strips = {sheet: 8 for sheet in {layout.CELLS[hat][0] for hat in hats}}
        photos = {sheet: np.zeros((brims.FINE, 8*brims.FINE, 4), 'uint8') for sheet in strips}
        for hat in hats:
            sheet, column = layout.CELLS[hat]
            cell = photos[sheet][:, column*brims.FINE:(column+1)*brims.FINE]
            front, back = brims.halves(hat)
            self.assertGreater(front.sum(), 2000, hat)
            cell[front], cell[back] = (0, 200, 0, 255), (220, 0, 0, 255)
        with tempfile.TemporaryDirectory() as tmp, patch.object(convert, 'STRIPS', strips):
            for sheet, photo in photos.items():
                Image.fromarray(photo).save(pathlib.Path(tmp) / f'{sheet}.png')
            cells, palette = convert.atlas(tmp)
        palette = np.array(palette + [(0, 0, 0)]*(256-len(palette)))
        for n in convert.SIZES:
            z, x = 80 - (np.arange(n)[:, None]+.5)*80/n, abs((np.arange(n)+.5)*80/n - 40)
            for hat in hats:
                key = layout.CELLS[hat]
                inks = [np.asarray(cells[(n,) + cell]) for cell in (key, layout.REAR[key])]
                front, behind = [(palette[ink][..., 0] > 150) & (palette[ink][..., 1] < 60) & (ink > 0) for ink in inks]
                self.assertFalse(((inks[0] > 0) & (inks[1] > 0)).any(), (n, hat))
                # From the chin to the crown, as wide as the temples. It may show above the brim, never under it.
                woman = hat.startswith(('picture', 'cloche', 'beret'))
                wide, top = layout.fit(woman, 17, 58)
                head = (x < wide) & (z < top)
                self.assertEqual((front & head).sum(), 0, (n, hat))
                if hat.startswith('fedora'):
                    self.assertGreater((behind & head).sum(), n//8, (n, hat))     # it is there, behind the temples
                    self.assertGreater((behind & ~head).sum(), n//2, (n, hat))    # and beside them, as before
        # The press photographs and staff keys put a sitter together from the same two parts.
        with tempfile.TemporaryDirectory() as tmp:
            sheet, column = layout.CELLS['fedora black']
            Image.fromarray(photos[sheet]).save(pathlib.Path(tmp) / f'{sheet}.png')
            face = Image.new('RGBA', (6*brims.FINE, brims.FINE))
            for i in range(6):
                face.paste((0, 0, 200, 255), (i*brims.FINE + 72, 40, i*brims.FINE + 168, 180))
            face.save(pathlib.Path(tmp) / 'face-0.png')
            dressed = np.asarray(convert.sitter(tmp, 0, 0, ('fedora black',)))
        red = (dressed[..., 0] > 150) & (dressed[..., 3] > 0)
        self.assertFalse(red[:, 73:167].any())
        self.assertTrue(red[:, :72].any() and red[:, 168:].any())

    def test_street_fire_blast(self):
        # The rolling fireball of the blast bank (damage_convert.py); street_effects took over the marks.
        from blender.vehicles import fire
        blast = list(fire.blast())
        self.assertEqual(len(blast), 16)

        def heat(image):
            # The flash is hotter than the ramp, though its white sits below it in the palette.
            lit = [256 if v == fire.FLASH else v for v in image.tobytes() if v]
            return sum(lit)/len(lit)
        self.assertEqual([heat(b) for b in blast[::3]], sorted((heat(b) for b in blast[::3]), reverse=True))
        area = [sum(map(bool, b.tobytes())) for b in blast]
        self.assertGreater(max(area[4:12]), 2.5*area[0])
        # The smoke breaks up into clots, not into a screen of single dots.
        self.assertLess(area[-1], .6*max(area))
        last = blast[-1]
        lone = sum(1 for y in range(1, last.height-1) for x in range(1, last.width-1) if last.getpixel((x, y))
                   and not any(last.getpixel((x+a, y+b)) for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1))))
        self.assertLess(lone, .02*area[-1])
        self.assertTrue(all(b.getbbox()[0] > 0 and b.getbbox()[2] < b.width for b in blast))

    def test_independent_blast_uses_intermediate_inks_at_native_size(self):
        from blender.vehicles import fire, independent
        colours = [(0, 0, 0)] * 256
        colours[32:36] = [(50, 26, 18), (190, 45, 25), (238, 130, 28), (252, 190, 73)]
        colours[250:] = [(250, 250, 250), *fire.HEAT]
        ramp = independent.blast_ramp(colours)
        self.assertGreater(len(ramp), 7)
        used = set()
        for old, new in zip(fire.blast(), fire.blast(ramp), strict=True):
            self.assertEqual(old.point(bool).tobytes(), new.point(bool).tobytes())
            used.update(new.tobytes())
        self.assertEqual(used, {0, *ramp})

    def test_classic_head_and_hat_fit(self):
        from blender.portraits import classic, layout, render, wardrobe

        class Outline(render.Model):
            def cord(self, colour, points, radius):
                # Ignore fine piping so we can measure the real lofts without Blender.
                pass

        for woman in (False, True):
            top = 0
            for k in range(4):
                hair = Outline()
                classic.hairdo(hair, classic.Features(), k, 'brown', woman, False)
                # The fixed lower face mask must not retain locks from take zero
                # when the compositor changes to the bob.
                if woman:
                    self.assertTrue(all(abs(x) > 10 for x, y, z in hair.vertices if z < 30))
                hair.fit(woman)
                top = max(top, max(z for x, y, z in hair.vertices))
            for k in range(8 if woman else 9):
                model = Outline()
                marker = (1, 2, 3)
                if not woman:
                    model.vertices.append(marker)  # The mixed miniature is already in the mesh.
                wardrobe.hat(model, k % 8, woman, uniform=k == 8)
                if not woman:
                    self.assertEqual(model.vertices.pop(0), marker)
                width = max(abs(x) for x, y, z in model.vertices)
                heights = [z for x, y, z in model.vertices]
                self.assertLess(width, 28 if not woman and k == 8 else 23)      # the patrolman's cap flares
                self.assertGreater(width, layout.fit(woman, 17, 0)[0])
                self.assertGreater(max(heights), top)
                self.assertLess(max(heights), 79)
                self.assertLess(max(heights)-min(heights), 21)
                self.assertGreater(min(heights), layout.fit(woman, 0, 52)[1])

    def test_street_glass_is_warm_below_the_reflection(self):
        from unittest.mock import Mock
        from blender.buildings import facades, styles
        for name in ('glass', 'smoke', 'iron', 'slate', 'lead', 'zinc'):
            r, g, b = styles.STREET[name]
            self.assertGreaterEqual(r, g)
            self.assertGreaterEqual(g, b)
        for scheme in (styles.NATURAL, *facades.SCHEMES[1:]):
            self.assertFalse({'sky', 'smoke', 'glass'} & {scheme.frame, scheme.door})
        r, g, b = styles.STREET['sky']
        self.assertLess(max(styles.STREET['glass']), r)
        self.assertLess(r, b)
        self.assertLess(b, 1.5*r)
        for style in styles.STYLES[1:]:
            wall = Mock(style=style, facade=1)
            styles.window(wall, wall.front, 8, 0, 18, 40)
            panes = {call.args[0]: call.args[2] for call in wall.front.call_args_list}
            self.assertEqual(panes['glass'], 0)
            self.assertGreaterEqual(panes['sky'], 20)

    def test_street_brick_is_red_and_keeps_its_colour(self):
        import ast
        from blender import extras
        from blender.buildings import convert

        def table(path, name):
            # The Blender modules import bpy; read the plain table without them.
            source = (pathlib.Path(__file__).parent / path).read_text(encoding='utf-8')
            node = next(n for n in ast.parse(source).body
                        if isinstance(n, ast.Assign) and getattr(n.targets[0], 'id', '') == name)
            return ast.literal_eval(node.value)
        colours = table('blender/buildings/render.py', 'COLOURS')
        masonry = table('blender/buildings_opus/kit.py', 'MASONRY')
        for name in ('clay', 'rust', 'buff'):
            r, g, b = colours[name]
            self.assertGreater(r, 4*max(g, b))
        for name in ('brick_red', 'brick_cherry', 'brick_brown'):
            r, g, b = masonry[name][0]
            self.assertGreater(r, 4*max(g, b))
        # Fired roof tile should stay earthier than the saturated fronts,
        # including the second tile shade and the recessed joints.
        for r, g, b in table('blender/buildings_opus/kit.py', 'SLATES')['tile']:
            self.assertTrue(b < g < r < 2*g)
        self.assertTrue(all(extras.brick_red(rgb) for rgb in convert.BRICK))
        self.assertFalse(any(extras.brick_red(rgb) for rgb in (*convert.JOINERY, (100, 40, 30), (140, 70, 40))))
        self.assertEqual(convert.FIXED[-len(convert.JOINERY):], convert.JOINERY)
        self.assertEqual(art.BRICK_SATURATION, 1)

    def test_brick_schemes_leave_clapboard_in_wood(self):
        from unittest.mock import Mock
        from blender.buildings import facades, styles
        fired = 0
        for v in range(len(facades.SCHEMES)):
            wood = Mock(style='clapboard', facade=v)
            styles.shell(wood, 32)
            self.assertEqual(wood.prism.call_count, 16)
            for board in wood.prism.call_args_list:
                self.assertEqual(board.args[0], styles.SIDING[v])
                self.assertNotEqual(board.kwargs['lean'], (0, 0))
            self.assertEqual(set(styles.paint(wood).bricks), {styles.SIDING[v]})
            if styles.paint(Mock(style='walkup', facade=v)).bricks[0] in facades.FIRED:
                fired += 1
        self.assertGreater(fired, len(facades.SCHEMES)//2)
        self.assertLess(fired, len(facades.SCHEMES)-1)

    def test_wall_styles_cross_every_scheme_and_keep_the_same_cells(self):
        from unittest.mock import patch
        from blender.buildings import facades, layout, styles
        renders = list(layout.style_renders())
        self.assertEqual(len(styles.STYLES), 6)
        self.assertEqual(len({name for name, _, _ in renders}), 40 * len(layout.FACADES))
        for module in layout.FACADES:
            variants = [v for _, m, v in renders if m == module]
            self.assertEqual(variants, list(range(len(facades.SCHEMES), 48)))
        try:
            from PIL import Image
        except ImportError:
            self.skipTest('Pillow is required for the optional Blender converter')
        from blender.buildings import convert
        # Exercise the real append order on two interlocking floors without
        # making hundreds of PNGs. One colour per (style, scheme).
        with tempfile.TemporaryDirectory() as tmp, patch.object(layout, 'FACADES', ('flats', 'balcony')):
            root = pathlib.Path(tmp)
            tiles = root / 'Graphics' / ('Map' + ' Graphics')
            art.make(root)
            palette = [(i*4, 40, 30) for i in range(64)]
            colours = [(0, 0, 0)] * 256
            for slot, rgb in zip(convert.INKS, palette):
                colours[slot] = rgb
            for name, module, v in (*layout.facade_renders(), *layout.style_renders()):
                size = layout.WIDTH * layout.SAMPLES, layout.height(module) * layout.SAMPLES
                Image.new('RGBA', size, (*palette[v], 255)).save(root / f'{name}.png')
            # Enable the address-linked roof kit. The base atlas below
            # is synthetic, so it needs only the presence of the marker.
            (root / 'swatch-mansard.png').touch()
            # The base atlas also supplies the linked cap rows. Give each
            # deck a different ink from its raised copy and run the real join.
            caps = ((p, v, bytes([10+v if m == 'tar' else 20+v])*1024)
                    for m in ('tar', 'annex', 'mezzanine') for v in range(layout.VARIED[m])
                    for p, _, _ in layout.cells(m))
            with patch.object(convert, 'pieces', return_value=caps):
                convert.replace(tiles, colours, root, art.street_shapes())
            bank = (tiles / 'locations.tyl').read_bytes()
            ids = {p for m in layout.FACADES for p, _, _ in layout.cells(m)}
            raised = {p for m in ('annex', 'mezzanine') for p, x, y in layout.cells(m) if (x, y) == (32, 96)}
            for line in (tiles / 'street-variants.tsv').read_text().splitlines():
                if line.startswith('cap\t'):
                    _, base, *extra = line.split()
                    if int(base) in raised:
                        raised.remove(int(base))
                        self.assertEqual(len(extra), 47)
                        for v, record in enumerate([base, *extra]):
                            self.assertEqual(bank[int(record)*1028+25], 10+v%8)
                if not line.startswith('wall\t'):
                    continue
                _, base, *extra = line.split()
                ids.remove(int(base))
                self.assertEqual(len(extra), 47)
                for v, record in enumerate(extra, 1):
                    pos = int(record)*1028
                    self.assertEqual(set(bank[pos:pos+1024]) - {0}, {convert.INKS[v]})
            self.assertFalse(ids)
            self.assertFalse(raised)
            (root / 'style-brownstone-flats-2.png').unlink()
            with self.assertRaisesRegex(ValueError, 'incomplete facade kit'):
                list(convert.facade_pieces(root, colours, art.street_shapes()))

    def test_blind_shop_and_depot_sides_keep_only_the_wall_finish(self):
        from unittest.mock import Mock, patch
        from blender.buildings import styles
        with patch.object(styles, 'shell') as shell:
            for style in ('walkup', 'brownstone', 'foundry', 'deco'):
                for scheme in (0, 1, 4, 7):
                    for role, trade in (('shop', None), ('shop', 'bakery'), ('depot', None)):
                        m = Mock(style=style, facade=scheme, trade=trade)
                        styles.wall(m, role, 64)
                        shell.assert_called_with(m, 64)
                        m.side.assert_not_called()
                        if trade:
                            self.assertTrue(any(c.args[0].startswith('sign_') for c in m.front.call_args_list))

    def test_shopfront_lettering_fits_the_end_ornaments(self):
        from blender.buildings import shopfronts
        # A short inscription, then a very wide one with an overhanging
        # left edge. Keep every point; condense horizontally, never crop.
        for width, span in ((20, 24), (100, 62)):
            outline = [(-2, -1), (width-2, 9), (width/2-2, 4)]
            self.assertEqual(list(shopfronts.lettering(outline)),
                             [(48-span/2, 42), (48+span/2, 54), (48, 48)])

    def test_shopfronts_share_packed_cells_in_wall_order(self):
        from unittest.mock import patch
        from blender.buildings import layout, shopfronts
        self.assertEqual(len(layout.TRADES), 17)
        self.assertEqual(set(layout.TRADES), set(shopfronts.BOARDS))
        renders = [r for t in layout.TRADES for r in layout.shop_renders(t)]
        self.assertEqual(len({r[0] for r in renders}), 17*48)
        try:
            from PIL import Image
        except ImportError:
            self.skipTest('Pillow is required for the optional Blender converter')
        from blender.buildings import convert
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            with self.assertRaisesRegex(ValueError, 'requires --building-pngs'):
                art.make(root, shopfront_pngs=root)
            art.make(root)
            tiles = root / 'Graphics' / ('Map' + ' Graphics')
            table = tiles / 'shopfront-variants.tsv'
            self.assertFalse(table.exists())
            bank_path = tiles / 'locations.tyl'
            initial = bytearray(bank_path.read_bytes())
            # An otherwise identical record with different metadata may not share an ID.
            initial[1585*1028+1026] = 1
            bank_path.write_bytes(initial)
            shapes = art.street_shapes()
            bases = {p for module in ('shop', 'cafe', 'bank') for p, _, _ in layout.cells(module)}
            self.assertEqual(len(bases), 371)
            colours = [(0, 0, 0)]*256
            for i, slot in enumerate(convert.INKS):
                colours[slot] = (4*i, 24, 20)
            # The actual mapper and all cuts, but only two tenants. Use
            # synthetic plain walls and omit unrelated floors and roofs.
            def walls(*args):
                for v in range(48):
                    for p in bases:
                        clip = convert.mask(shapes[p])
                        # Bakery: a whole matching row, plus two matching wall columns.
                        if p == 1583 or (p == 1584 and v < 2):
                            clip = clip.replace(b'\xff', bytes([convert.INKS[v]]))
                        yield p, v, clip

            (root / 'style-marker.png').touch()
            trades = ('bakery', 'bank')
            for j, trade in enumerate(trades):
                for name, module, v in layout.shop_renders(trade):
                    size = layout.WIDTH * layout.SAMPLES, layout.height(module) * layout.SAMPLES
                    rgb = colours[convert.INKS[v+j]]
                    Image.new('RGBA', size, (*rgb, 255)).save(root / f'{name}.png')
            with patch.object(layout, 'TRADES', trades), patch.object(convert, 'pieces', walls), \
                    patch.object(convert, 'facade_pieces', return_value=()), patch.object(convert, 'join_caps'):
                convert.replace(tiles, colours, root, shapes)
                plain = (tiles / 'locations.tyl').read_bytes()
                groups = (tiles / 'street-variants.tsv').read_bytes()
                # make() starts each pack from the default bank.
                bank_path.write_bytes(initial)
                convert.replace(tiles, colours, root, shapes, shopfront_pngs=root)
                bank = (tiles / 'locations.tyl').read_bytes()
                self.assertTrue(bank.startswith(plain))
                self.assertEqual((tiles / 'street-variants.tsv').read_bytes(), groups)
                masks = (tiles / 'street-masks.tsv').read_text().splitlines()
                rows = {(r, p) for r in (1, 2) for p in bases} - {(1, 1583)}
                ordinary = {int(line.split()[1]): line.split()[1:] for line in groups.decode().splitlines()
                            if line.startswith('wall\t')}
                shared = {}
                categories = {}
                for line in table.read_text(encoding='ascii').splitlines():
                    kind, value, ident, *extra = line.split('\t')
                    if kind == 'category':
                        categories[value] = int(ident)
                        continue
                    self.assertEqual(kind, 'shop')
                    r, p = int(value), int(ident)
                    rows.remove((r, p))
                    self.assertEqual(len(extra), 48)
                    clip = convert.mask(shapes[p])
                    for i, record in enumerate(extra):
                        pos = 1028*int(record)
                        self.assertEqual(masks[int(record)], record+'\t'+shapes[p])
                        ink = convert.INKS[i+r-1]
                        pixels = clip.replace(b'\xff', bytes([ink]))
                        metadata = plain[p*1028+1024:p*1028+1028]
                        self.assertEqual(bank[pos:pos+1028], pixels + metadata)
                        if r == 1 and p == 1584 and i < 2:
                            self.assertEqual(record, ordinary[p][i])
                        else:
                            self.assertGreaterEqual(pos, len(plain))
                            key = shapes[p], pixels, metadata
                            self.assertEqual(record, shared.setdefault(key, record))
                self.assertEqual(len(bank)-len(plain), len(shared)*1028)
                self.assertEqual(categories, {'bakery': 1, 'bank': 2})
                self.assertFalse(rows)
                (root / 'shopfront-bakery-classic-0.png').unlink()
                bank_path.write_bytes(initial)
                with self.assertRaisesRegex(ValueError, 'incomplete shopfront kit'):
                    convert.replace(tiles, colours, root, shapes, shopfront_pngs=root)
                convert.replace(tiles, colours, root, shapes)
                self.assertFalse(table.exists())

    def test_blender_conversion_preserves_shapes_and_metadata(self):
        try:
            from PIL import Image
        except ImportError:
            self.skipTest('Pillow is required for the optional Blender converter')
        from blender.convert import apply
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            art.make(root)
            pngs = root / 'pngs'
            pngs.mkdir()
            for name in ('roof0', 'roof1', 'roof2', 'wall', 'door', 'kerb', 'car'):
                size = 20 if name.startswith('roof') else 32
                Image.new('RGBA', (size, size), (130, 40, 20, 255)).save(pngs / f'{name}.png')
            tiles = root / 'Graphics' / ('Map' + ' Graphics')
            masks = (tiles / 'street-masks.tsv').read_bytes()
            street = (tiles / 'locations.tyl').read_bytes()
            car_path = root / 'Graphics' / 'PlaceholderVehicles.spr'
            car = read_bank(car_path.read_bytes())[0][-1]
            apply(root, pngs)
            changed = (tiles / 'locations.tyl').read_bytes()
            self.assertEqual((tiles / 'street-masks.tsv').read_bytes(), masks)
            self.assertTrue(all(street[i + 1024:i + 1028] == changed[i + 1024:i + 1028] for i in range(0, len(street), 1028)))
            new_car = read_bank(car_path.read_bytes())[0][-1]
            self.assertEqual([x == 0 for x in car], [x == 0 for x in new_car])
            self.assertNotEqual(street, changed)

    def test_cutaway_furnishings_vary_inside_the_same_walls(self):
        from blender.buildings import cutaways, layout
        from unittest.mock import Mock

        for name, build in cutaways.BUILDERS.items():
            self.assertEqual(layout.VARIED[name], 4)
            rooms = []
            for variant in range(4):
                model = Mock(variant=variant)
                build(model)
                # The first courses of the perimeter must stay in place.
                boxes = model.box.call_args_list
                if rooms:
                    self.assertEqual(boxes[:4], rooms[0][:4], name)
                self.assertNotIn(boxes, rooms, name)
                rooms.append(boxes)

    def test_street_modules_share_one_source_per_piece(self):
        from blender.buildings import layout, surfaces
        owners = {}
        for name in layout.MODULES:
            for piece, x, y in layout.cells(name):
                self.assertNotIn(piece, owners)
                owners[piece] = name
                self.assertEqual(x % 32, 0)
                self.assertEqual(y % 32, 16 if x % 64 == 0 else 0)
                self.assertTrue(0 <= x <= layout.WIDTH-32 and 0 <= y <= layout.height(name)-32)
        ground = {p for p, n in owners.items() if surfaces.is_ground(n)}
        # IDs that share a render share its pixels: each set of ground IDs has a render of its own.
        for name in layout.MODULES:
            if surfaces.is_ground(name):
                spots = [(x, y) for _, x, y in layout.cells(name)]
                self.assertEqual(len(spots), len(set(spots)), name)
        self.assertEqual(ground, set(range(1, 315)) | set(range(322, 434)) | set(range(444, 682)))
        self.assertTrue(all(owners[p].startswith('fence_') for p in range(322, 434)))
        self.assertEqual({p for p in ground if owners[p] == 'water'},
                         {445, 446, 447, 451, 452, 453, 457, 458, 491, 492, 493, 494, 497, 517, 518})
        self.assertEqual({owners[p] for p in range(579, 591)}, {'end_nw', 'end_ne'})
        self.assertEqual({owners[p] for p in range(591, 606)}, {'span_ne'})
        self.assertEqual({owners[p] for p in range(606, 615)}, {'span_sw'})
        self.assertTrue(all(owners[p].startswith('pier_') for p in range(615, 682)))
        for piece, module, x, y in [(322, 'fence_nw', 0, 16), (450, 'quay_sw', 64, 80),
                                    (460, 'quay_ne', 64, 16), (476, 'quay_nw', 64, 16),
                                    (502, 'quay_se', 96, 128), (615, 'pier_n', 64, 16)]:
            self.assertIn((piece, x, y), layout.cells(module))
        # Station ends exchange grids on a flip. Check the shared platform
        # and through-span pieces stay with their original owners.
        station = {p for p, n in owners.items() if n.startswith('station')}
        self.assertEqual(station, set(range(1433, 1466)) | set(range(1967, 2036)))
        for piece, module, x, y in [(1439, 'station', 32, 96), (1444, 'station', 32, 128),
                                    (1967, 'station_hall', 64, 80), (2005, 'station_steps', 64, 48),
                                    (3059, 'viaduct', 32, 96), (3060, 'viaduct', 64, 112),
                                    (3067, 'viaduct', 96, 128)]:
            self.assertIn((piece, x, y), layout.cells(module))
        self.assertGreaterEqual(len(owners.keys() - ground), 1343)
        for name, shared in [('balcony', (1675, 1682, 1683)), ('mill', (1635, 1642, 1643)),
                             ('tar', (1386, 1390, 1392, 1394)), ('asphalt', (307, 308, 309, 311, 312))]:
            self.assertEqual({surfaces.base(owners[p]) for p in shared}, {name})

    def test_lawn_joins_and_local_shade(self):
        from blender.buildings import layout, turf
        for distant in (False, True):
            def patch(seed, edges='', trees=()):
                return turf.cover(seed, edges, trees, distant)

            plain = patch(0)
            centres = set()
            for seed in range(layout.VARIED['lawn']):
                other = patch(seed)
                centres.add(other(48, 48))
                for step in range(0, 97, 3):
                    self.assertEqual(plain(step, 0), other(step, 96))
                    self.assertEqual(plain(0, step), other(96, step))
            self.assertEqual(len(centres), layout.VARIED['lawn'])
            self.assertEqual(plain(48, 48), patch(0)(48, 48))
            verge = patch(0, 'l', [(64, 45, 8)])
            for point in ((10, 48), (64, 45)):
                self.assertLess(sum(verge(*point)), sum(plain(*point)))
            self.assertEqual(verge(82, 90), plain(82, 90))

    def test_street_skyline_and_fence_openings(self):
        try:
            from PIL import Image
        except ImportError:
            self.skipTest('Pillow is required for the optional Blender converter')
        from blender.buildings import convert, layout
        shapes = art.street_shapes() | convert.RIDGE | convert.FENCE
        # A gap in the ironwork or beside a chimney must show the picture
        # behind it. Exercise the whole clipping path, not just the ID list.
        for module, piece in (('rowhouse', 1620), ('works', 1627), ('fence_n', 402),
                              ('pitched', 2199), ('pitched', 2235)):
            with self.subTest(module=module, piece=piece):
                image = Image.new('RGBA', (layout.WIDTH, layout.height(module)), 'white')
                x, y = next((x, y) for p, x, y in layout.cells(module) if p == piece)
                image.paste((0, 0, 0, 0), (x+4, y+20, x+12, y+28))
                clip = next(m for p, _, m in convert.clipped_cells(image, module, shapes) if p == piece)
                self.assertEqual(clip[24*32+3:24*32+13], bytes([255]) + bytes(8) + bytes([255]))
        # Adjacent roof types used to slice the same ridge differently.
        for p in range(2199, 2217):
            self.assertEqual(shapes[p], shapes[p+36])

    def test_stack_cuts_only_remove_pixels_from_the_base_outline(self):
        from blender.buildings import convert, layout
        piece = next(p for p, _, y in layout.cells('rowhouse') if y < 112)
        start = 1028*piece
        data = bytearray(start+2056)
        data[start:start+3] = b'\x00\x01\x02'
        offset = start+1028
        data[offset:offset+3] = b'\x03\x04\x05'
        groups = {piece: [piece, piece+1]}
        self.assertEqual(convert.clip_stacks(data, groups), set())
        self.assertEqual(data[offset:offset+3], b'\x00\x04\x05')
        data[offset+1] = 0
        self.assertEqual(convert.clip_stacks(data, groups), {piece})

    def test_party_stacks_fit_the_same_roof_cut(self):
        from unittest.mock import Mock
        from blender.buildings import roofs
        silhouettes = set()
        for choice in range(8):
            m = Mock()
            roofs.party_stack(m, choice)
            again = Mock()
            roofs.party_stack(again, choice)
            self.assertEqual(m.mock_calls, again.mock_calls)
            bounds = []
            for call in m.box.call_args_list:
                _, x, y, z, w, d, h = call.args
                bounds.extend([(x, y, z), (x+w, y+d, z+h)])
            for call in m.prism.call_args_list:
                _, points, z, h = call.args
                bounds.extend((x, y, z+h) for x, y in points)
            for x, y, z in bounds:
                self.assertTrue(1 <= x <= 25 and 32 <= y <= 57 and 131 <= z <= 188)
            silhouettes.add(tuple(max(axis) for axis in zip(*bounds)))
        self.assertEqual(len(silhouettes), 8)

    def test_street_skylights_leave_most_decks_clear(self):
        from unittest.mock import Mock, patch
        from blender.buildings import roofs
        # Count roof windows, not dormers, door transoms or the factory's
        # fixed sawtooth lantern. The plain tar cap repeats on larger sites.
        for build, variants, expected in ((roofs.tar, range(8), 2), (roofs.mansard, range(8), 2),
                                          (roofs.factory_fittings, range(1, 8), 4),
                                          (roofs.pitched, range(8), 4)):
            counts = []
            for v in variants:
                m = Mock(variant=v, swatch=False)
                with patch.object(roofs, 'skylight') as lights:
                    build(m)
                    # The pitched lights follow the slope rather than using the flat fitting.
                    counts.append(sum(c.args[0] == 'sky' for c in m.box.call_args_list)
                                  if build is roofs.pitched else lights.call_count)
            self.assertEqual(sum(counts), expected)
            self.assertLessEqual(max(counts), 2)
            if build is roofs.tar:
                self.assertEqual(counts[0], 0)

    def test_dormers_follow_the_wall_even_when_the_grid_flips(self):
        from unittest.mock import Mock
        try:
            from blender.buildings import convert, layout, roofs, styles
        except ImportError:
            self.skipTest('Pillow is required for the optional Blender converter')
        columns = dict(convert.roof_columns())
        self.assertEqual(len(columns), 244)
        dormered = set()
        for v in range(8):
            m = Mock(variant=v)
            roofs.mansard(m)
            # Only a dormer has a vertical, glazed opening on each slope.
            if any(call.args[0] == 'sky' and call.args[5] == 1 and call.args[6] == 9
                   for call in m.box.call_args_list):
                dormered.add(v)
        self.assertEqual(dormered, {1, 3})
        for p in (*range(2181, 2199), *range(2217, 2235)):
            self.assertEqual(columns[p], columns[p+18])
            self.assertFalse(set(columns[p]) & dormered)
        for p, _, _ in layout.cells('mansard'):
            row = columns[p]
            self.assertEqual(len(row), 48)
            for i, style in enumerate(styles.STYLES):
                choices = row[8*i:8*i+8]
                if p >= 2300:
                    self.assertEqual(choices, [styles.roof_choice(style, k) for k in range(8)])
                if style in ('walkup', 'foundry', 'deco'):
                    self.assertEqual(set(choices), {4, 5, 6, 7})
                elif style == 'clapboard':
                    self.assertEqual(set(choices), {0, 2})
                elif p >= 2300:
                    self.assertEqual(set(choices), set(range(8)))

    def test_raised_roofs_share_deck_ink_not_wall_ink(self):
        try:
            from blender.buildings import convert, layout
        except ImportError:
            self.skipTest('Pillow is required for the optional Blender converter')
        whole = {}
        data = bytearray()
        for m in ('tar', 'annex', 'mezzanine'):
            for p, _, _ in layout.cells(m):
                whole[p] = []
                for k in range(layout.VARIED[m]):
                    whole[p].append(len(data)//1028)
                    data.extend(bytes([10+k if m == 'tar' else 20+k])*1028)
                    data[-1028] = 0
        convert.join_caps(data, whole)
        for m in ('annex', 'mezzanine'):
            # This front cell crosses the deck edge. Its missing corner,
            # wall and metadata must survive; the deck follows the tar choice.
            p = next(p for p, x, y in layout.cells(m) if (x, y) == (32, 96))
            for k, i in enumerate(whole[p]):
                cell = data[i*1028:(i+1)*1028]
                self.assertEqual((cell[0], cell[25], cell[31*32], cell[-1]), (0, 10+k, 20+k, 20+k))

    def test_building_cells_masks_and_default_reset(self):
        try:
            from PIL import Image, ImageDraw, ImageEnhance
        except ImportError:
            self.skipTest('Pillow is required for the optional Blender converter')
        from blender.buildings import convert, layout
        from blender.people import convert as people
        from blender.vehicles import convert as vehicles
        self.assertFalse(set(convert.INKS) & (set(people.INKS) | set(convert.VEHICLE_INKS)))
        self.assertEqual(convert.VEHICLE_INKS + convert.INKS, vehicles.INKS)
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            tiles = root / 'Graphics' / ('Map' + ' Graphics')
            street = tiles / 'locations.tyl'
            palette = root / 'Graphics' / 'game.pal'
            art.make(root)
            original = street.read_bytes(), palette.read_bytes()
            scale = layout.SAMPLES
            ids = set()
            for name, module, variant in layout.renders():
                size = (layout.WIDTH * scale, layout.height(module) * scale)
                image = Image.new('RGBA', size, (100, 40, 30+30*variant, 255))
                if module == 'tower':
                    # Sky between the flues, inside the outer limit of 2614.
                    image.paste((0, 0, 0, 0), tuple(n * scale for n in (104, 72, 120, 88)))
                if module == 'gate':
                    # A window behind the gate, straddling cells 2073/2074.
                    image.paste((0, 0, 0, 0), tuple(n * scale for n in (56, 50, 72, 62)))
                if module == 'station_hall':
                    # A clear strip on either side of the back column, and
                    # the kerb under the brace in the next staggered cell.
                    for box in ((0, 176, 4, 208), (28, 176, 32, 208), (32, 192, 64, 208)):
                        image.paste((0, 0, 0, 0), tuple(n * scale for n in box))
                if module == 'viaduct':
                    # Open space to the right of the support, in cell 3083.
                    image.paste((0, 0, 0, 0), tuple(n * scale for n in (96, 256, 112, 288)))
                if module == 'shop':
                    # Interior of column 1, top full cell, half a row higher than column 0.
                    ImageDraw.Draw(image).rectangle(tuple(n * scale for n in (40, 72, 55, 87)), (0, 240, 0, 255))
                image.save(root / f'{name}.png')
                ids.update(piece for piece, _, _ in layout.cells(module))
            self.assertTrue(set(range(1583, 1605)) <= ids)
            art.make(root, building_pngs=root)
            street_palette = tiles / 'street.pal'
            self.assertEqual(palette.read_bytes(), original[1])
            rendered = street.read_bytes(), street_palette.read_bytes()
            # Even an atlas without green joinery reserves the two facade
            # swatches, inside the masonry allocation and graded only once.
            masonry = convert.INKS[:-8]
            for slot, rgb in zip(masonry[-len(convert.JOINERY):], convert.JOINERY):
                sample = Image.new('RGB', (1, 1), rgb)
                expected = ImageEnhance.Color(sample).enhance(art.CITY_SATURATION).getpixel((0, 0))
                self.assertEqual(tuple(map(int, rendered[1].splitlines()[3+slot].split())), expected)
            shapes = art.street_shapes()
            for piece, shape in (convert.NAVE | convert.STATION | convert.TOWER).items():
                self.assertGreater(convert.mask(shape).count(255), convert.mask(shapes[piece]).count(255))
                shapes[piece] = shape
            shapes.update(convert.FENCE | convert.PLINTH | convert.RIDGE)
            # The three cells at the foot of the gable meet on one
            # diagonal, with no separate triangle protruding below it.
            for piece, x, y in layout.cells('nave'):
                if piece in convert.PLINTH:
                    clip = convert.mask(shapes[piece])
                    for i, m in enumerate(clip):
                        self.assertEqual(bool(m), 2*(y + i//32) < 512 + x + i%32)
            # The fence return must not overpaint a prop on the kerb.
            fence = convert.mask(shapes[389])
            self.assertFalse(fence[26*32+19])
            self.assertTrue(fence[31*32+19])
            # At each staggered cell boundary, the ridge meets without a step.
            for piece in (1269, 1755, 1752, 1753):
                mask = convert.mask(shapes[piece])
                self.assertEqual([mask[x::32].index(255) for x in range(32)],
                                 [16 - (x+1)//2 for x in range(32)])
            variants = tiles / 'street-variants.tsv'
            rows = [line.split() for line in variants.read_text().splitlines()]
            groups = [list(map(int, row)) for row in rows if row[0] != 'tile']
            whole = [list(map(int, row[1:])) for row in rows if row[0] == 'tile']
            for module in ('roof', 'pitched', 'mansard', 'tar', 'annex', 'mezzanine'):
                self.assertEqual(layout.VARIED[module], 8)
            counts = {p: n for m, n in layout.VARIED.items() for p, _, _ in layout.cells(m)}
            self.assertCountEqual([row[0] for row in whole], counts.keys())
            appended = [p for row in whole for p in row[1:]]
            self.assertCountEqual(appended, range(len(original[0])//1028, len(rendered[0])//1028))
            masks = (tiles / 'street-masks.tsv').read_text().splitlines()
            self.assertEqual(len(masks), len(rendered[0])//1028)
            turf = {piece for piece, _, _ in layout.cells('lawn')}

            def check_ink(ink, variant, lawn=False):
                colour = (100, 40, 30+30*variant)
                if not lawn:
                    sample = Image.new('RGB', (1, 1), colour)
                    colour = ImageEnhance.Color(sample).enhance(art.CITY_SATURATION).getpixel((0, 0))
                self.assertEqual(tuple(map(int, rendered[1].splitlines()[3+ink].split())), colour)

            for row in whole:
                self.assertEqual(len(row), counts[row[0]])
                for k, p in enumerate(row):
                    self.assertEqual(masks[p], f'{p}\t{shapes[row[0]]}')
                    start = 1028*p
                    ink = next(i for i in rendered[0][start:start+1024] if i)
                    check_ink(ink, k, row[0] in turf)
                    shapes[p] = shapes[row[0]]
            self.assertCountEqual([p for group in groups for p in group], [p for p, _, _ in layout.cells('water')])
            for group in groups:
                self.assertGreater(len(group), 1)
                self.assertEqual(len({shapes[p] for p in group}), 1)
            expected = bytearray(original[0])
            expected.extend(bytes(len(appended)*1028))
            # The diagonal mask is only the outer bound of a landing.
            # Project each solid course onto the fixture at pixel centres
            # in quarter pixels, including the extra rows on the far bank.
            piers = {}
            for direction in 'nwes':
                name = 'pier_' + direction
                u, v = layout.surfaces.corner(direction, 12, 12)
                origin = 4*(layout.height(name)-80)
                skyline = []
                for x in range(192):
                    dx = abs(2*x+1-2*(u+v))
                    top = origin-min(2*x+1, 383-2*x)
                    for _, size, z, height in layout.surfaces.PIER_COURSES:
                        if dx < 2*size:
                            top = min(top, origin+2*(u-v)-4*(z+height)-2*size+dx)
                    skyline.append(top)
                for p, x, y in layout.cells(name):
                    piers[p] = bytes(255 if 4*(y+j)+2 >= skyline[x+i] else 0
                                     for j in range(32) for i in range(32))
            for row in whole:
                for p in row[1:]:
                    start = 1028*row[0]
                    expected[p*1028+1024:p*1028+1028] = original[0][start+1024:start+1028]
            for piece in ids.union(appended):
                start = piece * 1028
                pixels = rendered[0][start:start+1024]
                mask = convert.mask(shapes[piece])
                if piece in piers:
                    mask = bytes(a & b for a, b in zip(mask, piers[piece]))
                if piece in (2073, 2074):
                    x, y = (32, 32) if piece == 2073 else (64, 48)
                    mask = bytes(0 if 56 <= x+i%32 < 72 and 50 <= y+i//32 < 62 else m
                                 for i, m in enumerate(mask))
                if piece == 1983:
                    mask = (bytes(4) + bytes([255])*24 + bytes(4))*32
                if piece in (1990, 3083):
                    mask = bytes(1024)
                if piece == 2614:
                    mask = bytes(0 if 8 <= i % 32 < 24 and 8 <= i // 32 < 24 else m
                                 for i, m in enumerate(mask))
                self.assertEqual(bytes(255 if p else 0 for p in pixels), mask)
                self.assertTrue(set(pixels) <= {0, *convert.INKS})
                expected[start:start+1024] = pixels
            reserved = set()
            for strip in layout.SILHOUETTES.values():
                for p, _, _ in strip:
                    self.assertNotIn(p, ids | reserved)
                    reserved.add(p)
                    self.assertEqual(masks[p], f'{p}\tfull')
                    start = 1028*p
                    pixels = rendered[0][start:start+1024]
                    self.assertTrue(set(pixels) <= {0, *convert.INKS})
                    expected[start:start+1024] = pixels
            self.assertEqual(rendered[0], expected)  # includes metadata and every other ID
            self.assertEqual(convert.mask('cut_1_0_b').count(255), 768)
            self.assertEqual(convert.mask('cut_-1_64_a').count(255), 784)
            mark = rendered[0][1593 * 1028 + 16*32 + 16]
            marked = tuple(map(int, rendered[1].splitlines()[3+mark].split()))
            self.assertEqual(marked[0], marked[2])
            self.assertAlmostEqual(marked[1]-marked[0], 240*art.CITY_SATURATION, delta=1)
            self.assertAlmostEqual(Image.new('RGB', (1, 1), marked).convert('L').getpixel((0, 0)),
                                   240*.587, delta=1)
            art.make(root, building_pngs=root)
            self.assertEqual(rendered, (street.read_bytes(), street_palette.read_bytes()))
            from blender.buildings import damage_layout as damage
            # Replacing a training picture must not re-colour cutaways
            # or move any other variant. Swatches never become records.
            for name, _, _ in layout.palette_renders():
                (root / f'{name}.png').write_bytes((root / f'{name[7:]}.png').read_bytes())
            with Image.open(root / 'mansard-v2.png') as sample:
                Image.new('RGBA', sample.size, (100, 40, 30, 255)).save(root / 'mansard-v2.png')
            colours = [(0, 0, 0)]*256
            pieces = {(p, v): pixels for p, v, pixels in convert.pieces(root, colours, shapes)}
            for p, _, _ in layout.cells('mansard'):
                # Both replacements use the same new paint, unlike their swatches.
                self.assertEqual(pieces[p, 2], pieces[p, 0])
            for p, _, _ in layout.cells('cutaway'):
                self.assertEqual(pieces[p, 0], rendered[0][p*1028:p*1028+1024])
            (root / 'mansard-v2.png').write_bytes((root / 'swatch-mansard-v2.png').read_bytes())
            (root / 'swatch-mansard-v2.png').unlink()
            with self.assertRaisesRegex(ValueError, 'incomplete roof swatches'):
                list(convert.pieces(root, [(0, 0, 0)]*256, shapes))
            for path in root.glob('swatch-*.png'):
                path.unlink()
            kit = root / 'damage'
            kit.mkdir()
            extra = set()
            for name, module, variant in damage.renders():
                size = (layout.WIDTH * scale, damage.height(module) * scale)
                Image.new('RGBA', size, (85, 50, 35, 255)).save(kit / f'{name}.png')
                if not variant and name != 'pile':
                    for piece, x, y in damage.cells(name):
                        self.assertNotIn(piece, ids | extra)
                        self.assertTrue(0 <= x <= layout.WIDTH-32 and 0 <= y <= damage.height(name)-32)
                        extra.add(piece)
            self.assertEqual(ids | extra, set(range(1, 3103)))
            with self.assertRaisesRegex(ValueError, 'building-pngs'):
                art.make(root, damage_pngs=kit)
            art.make(root, building_pngs=root, damage_pngs=kit)
            effects = root / 'Graphics' / 'Damage.dat'
            bank = effects.read_bytes()
            self.assertEqual(struct.unpack_from('<IBB', bank), (0, 1, 16))
            offset = 6
            frames = set()
            for _ in range(16):
                w, h = struct.unpack_from('<hh', bank, offset)
                frames.add(bank[offset+16:offset+16+w*h])
                offset += 16+w*h
            self.assertEqual((len(frames), offset), (16, len(bank)))
            damaged = street.read_bytes()
            for p in extra:
                start = p * 1028
                pixels = damaged[start:start+1024]
                self.assertTrue(any(pixels), p)
                expected[start:start+1024] = pixels
            self.assertEqual(damaged[:len(expected)], expected)  # no original cells or metadata changed
            for row in variants.read_text().splitlines():
                fields = row.split()
                if fields[0] == 'tile' and int(fields[1]) in extra:
                    a, b = (int(n)*1028 for n in fields[1:])
                    self.assertEqual(damaged[a:a+1028], damaged[b:b+1028])

            # A complete set of facade schemes is append-only, including when
            # the damage kit already owns records. Each colour labels one site.
            from blender.buildings import facades
            self.assertEqual(len(facades.SCHEMES), 8)
            self.assertTrue(set(layout.FACADES).isdisjoint((*layout.VARIED, 'cutaway', 'cutbase')))
            self.assertTrue({'flats', 'cafe', 'balcony', 'rowhouse', 'terrace', 'depot', 'mill', 'works'}
                            <= set(layout.FACADES))
            before = variants.read_text().splitlines()
            damage_palette = street_palette.read_bytes()
            for name, module, variant in layout.facade_renders():
                size = layout.WIDTH * scale, layout.height(module) * scale
                Image.new('RGBA', size, (100, 40, 30+30*variant, 255)).save(root / f'{name}.png')
            art.make(root, building_pngs=root, damage_pngs=kit)
            dressed = street.read_bytes()
            self.assertEqual(dressed[:len(damaged)], damaged)
            self.assertEqual(street_palette.read_bytes(), damage_palette)
            lines = variants.read_text().splitlines()
            self.assertEqual(lines[:len(before)], before)
            owned = {p for m in layout.FACADES for p, _, _ in layout.cells(m)}
            self.assertEqual(len(dressed)-len(damaged), len(owned)*7*1028)
            for line in lines[len(before):]:
                kind, base, *choices = line.split()
                self.assertEqual((kind, len(choices)), ('tile', 7))
                owned.remove(int(base))
                original_piece = int(base)*1028
                clip = convert.mask(shapes[int(base)])
                for index, value in enumerate(choices, 1):
                    pos = int(value)*1028
                    pixels = dressed[pos:pos+1024]
                    self.assertEqual(bytes(255 if i else 0 for i in pixels), clip)
                    self.assertEqual(dressed[pos+1024:pos+1028], damaged[original_piece+1024:original_piece+1028])
                    ink = pixels[clip.index(255)]
                    check_ink(ink, index)
            self.assertFalse(owned)
            (root / 'facade-flats-2.png').unlink()
            with self.assertRaisesRegex(ValueError, 'incomplete facade kit'):
                list(convert.facade_pieces(root, [(0, 0, 0)]*256, shapes))
            # Mixing an old annex with an eight-way tar roof would split
            # its skylights. A complete four-way kit must still work.
            (root / 'annex-v7.png').unlink()
            with self.assertRaisesRegex(ValueError, 'incomplete roof kit'):
                list(convert.pieces(root, [(0, 0, 0)]*256, shapes))
            for name, module, variant in layout.renders():
                if module in layout.ROOFS and variant >= 4:
                    (root / f'{name}.png').unlink(missing_ok=True)
            legacy = {(p, k): data for p, k, data in convert.pieces(root, [(0, 0, 0)]*256, shapes)}
            roof_ids = {p for module in layout.ROOFS for p, _, _ in layout.cells(module)}
            for row in whole:
                last = 4 if row[0] in roof_ids else len(row)
                for k, piece in enumerate(row[:last]):
                    self.assertEqual(legacy[row[0], k], rendered[0][piece*1028:piece*1028+1024])
                self.assertNotIn((row[0], last), legacy)
            art.make(root)
            self.assertFalse(effects.exists())
            self.assertFalse(street_palette.exists())
            self.assertFalse(variants.exists())
            self.assertEqual(original, (street.read_bytes(), palette.read_bytes()))
            Image.new('RGBA', (layout.WIDTH * scale, layout.HEIGHT * scale)).save(root / 'shop.png')
            with self.assertRaisesRegex(ValueError, 'does not cover'):
                art.make(root, building_pngs=root)

    def test_second_buildings_cover_whole_sets_of_cells(self):
        from blender.buildings import layout
        from blender.buildings_opus import looks
        jobs = list(looks.renders())
        self.assertEqual(len({name for name, _, _ in jobs}), len(jobs))
        self.assertEqual(len(jobs), looks.COLUMNS*(len(looks.WALLS)+len(looks.CAPS)) + len(looks.SINGLE))
        owners = {}
        for part in (*looks.WALLS, *looks.CAPS, *looks.SINGLE):
            modules = looks.modules(part)
            # One picture is cut up for every module of a part, so the frames must agree.
            self.assertEqual(len({layout.height(m) for m in modules}), 1)
            for module in modules:
                for piece, _, _ in layout.cells(module):
                    if looks.owner(module, piece) == part:
                        self.assertNotIn(piece, owners)
                        owners[piece] = part
        for module in ('shop', 'bank', 'roof', 'tar', 'mansard', 'pitched'):
            self.assertTrue(all(p in owners for p, _, _ in layout.cells(module)))
        choices = [looks.look(column) for column in range(looks.COLUMNS)]
        self.assertGreater(len(set(choices)), 40)
        self.assertEqual({look.bays for look in choices}, {0, 1, 2, 3})

    def test_second_buildings_replace_pictures_in_place(self):
        from unittest.mock import patch
        from PIL import Image
        from blender.buildings import convert as street, layout
        from blender.buildings_opus import convert, looks
        with self.assertRaisesRegex(ValueError, 'requires --building-pngs'):
            art.make('unused', opus_buildings=pathlib.Path('unused'))
        with self.assertRaisesRegex(ValueError, 'own shopfronts'):
            art.make('unused', building_pngs=pathlib.Path('unused'), opus_buildings=pathlib.Path('unused'),
                     shopfront_pngs=pathlib.Path('unused'))
        jobs = [job for job in looks.renders() if job[1] in ('attic', 'steep', 'penthouse')]
        walls = [p for p, _, _ in layout.cells('attic')]
        caps = [p for p, _, _ in layout.cells('roof')]
        single = {p for p, _, _ in layout.cells('penthouse')}
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            count = 3200 + 47*len(walls) + 7*len(caps)
            plain = b''.join(bytes([32])*1024 + struct.pack('<HH', 4 << 13, i) for i in range(count))
            shapes = art.street_shapes()
            rows, following = {}, 3200
            for kind, pieces, n in (('wall', walls, 48), ('cap', caps, 8)):
                for piece in pieces:
                    ids = [piece, *range(following, following+n-1)]
                    following += n-1
                    shapes.update(dict.fromkeys(ids, shapes[piece]))
                    rows[piece] = [kind, *(ids[i % n] for i in range(48))]
            others = 'tile\t1\t2\n'
            (root/'locations.tyl').write_bytes(plain)
            (root/'street-variants.tsv').write_text(
                others + ''.join('\t'.join(map(str, row)) + '\n' for row in rows.values()), encoding='ascii')
            (root/'street-masks.tsv').write_text(
                ''.join(f'{i}\t{shapes.get(i, "empty")}\n' for i in range(count)), encoding='ascii')
            for name, part, column in jobs:
                module = looks.modules(part)[0]
                size = layout.WIDTH*layout.SAMPLES, layout.height(module)*layout.SAMPLES
                image = Image.new('RGBA', size, (40 + 4*column, 40 + 4*column, 40 + 4*column, 255))
                if column == 0:
                    # Open sky in the first picture stays open in all the others.
                    image.paste((0, 0, 0, 0), (0, 0, size[0]//2, size[1]))
                image.save(root/f'{name}.png')
            colours = [(i, i, i) for i in range(256)]
            with patch.object(looks, 'renders', return_value=jobs):
                convert.replace(root, colours, root)
            data = (root/'locations.tyl').read_bytes()
            table = convert.read_rows(root/'street-variants.tsv')
            self.assertEqual(table.pop(1), (['tile'], [1, 2]))
            self.assertEqual(set(table), {*walls, *caps})
            self.assertEqual(len(data)//1028, count + 40*len(caps))
            masks = (root/'street-masks.tsv').read_text().splitlines()
            self.assertEqual(len(masks), len(data)//1028)
            opened = 0
            for piece, (flags, ids) in table.items():
                self.assertEqual((flags, ids[0], len(set(ids))), (['cut', 'wall'], piece, 48))
                clip = street.mask(shapes[piece])
                base = data[1028*piece:1028*piece+1024]
                opened += sum(bool(m) and not b for m, b in zip(clip, base))
                for column, i in enumerate(ids):
                    pixels = data[1028*i:1028*i+1024]
                    self.assertFalse(any(p and not (m and b) for p, m, b in zip(pixels, clip, base)))
                    self.assertEqual(masks[i].split('\t')[1], shapes[piece])
                    self.assertEqual(data[1028*i+1024:1028*i+1026], plain[1028*piece+1024:1028*piece+1026])
            self.assertGreater(opened, 0)
            touched = {*single, *(i for _, ids in table.values() for i in ids)}
            for i in range(count):
                if i not in touched:
                    self.assertEqual(data[1028*i:1028*i+1028], plain[1028*i:1028*i+1028])
            (root/'opus-attic-7.png').unlink()
            with patch.object(looks, 'renders', return_value=jobs), self.assertRaisesRegex(ValueError, 'incomplete kit'):
                convert.replace(root, colours, root)

    def test_plan_court_fits_three_street_fronts_per_side(self):
        from blender.buildings import overhead_layout as layout
        plots = list(layout.court_plots())
        self.assertEqual(len(plots), 8)
        # A three-cell row or column should replace exactly three roofs,
        # leaving the paved centre and the four-pixel street ring clear.
        for axis in (plots, [(y, x) for x, y in plots]):
            for edge in (4, 20):
                self.assertEqual(sorted(x for x, y in axis if y == edge), [4, 12, 20])

    def test_plan_canals_have_closed_corners_and_matching_mouths(self):
        from blender.buildings import overhead_layout as layout

        size = layout.PLAN_SIZE
        sides = {'l': [(0, i) for i in range(size)], 'r': [(size-1, i) for i in range(size)],
                 'b': [(i, 0) for i in range(size)], 't': [(i, size-1) for i in range(size)]}
        mouth = set(range(layout.CANAL, size-layout.CANAL))
        for n, openings in ((19, 'bt'), (20, 'lr'), (21, 'lb'), (22, 'lt'),
                            (23, 'rt'), (24, 'rb'), (37, 'lr'), (40, 'lr')):
            with self.subTest(tile=n):
                bed, water = ({(x, y) for y, a, b in layout.canal_rows(n, wet) for x in range(a, b)}
                              for wet in (False, True))
                for side, points in sides.items():
                    wet = {i for i, p in enumerate(points) if p in water}
                    self.assertEqual(wet, mouth if side in openings else set())
                # Even a diagonal neighbour must be on the stone bed, or
                # against the railing where the channel passes under a deck.
                if n in layout.BRIDGES:
                    edge = layout.BRIDGES[n]
                    bed.update((x, y) for x in (edge, size-1-edge) for y in range(size))
                for x, y in water:
                    for u in range(max(0, x-1), min(size, x+2)):
                        for v in range(max(0, y-1), min(size, y+2)):
                            self.assertIn((u, v), bed)

    def test_overhead_tiles_palette_overlays_and_default_reset(self):
        try:
            from PIL import Image
        except ImportError:
            self.skipTest('Pillow is required for the optional overhead converter')
        from blender.buildings import overhead_convert as convert, overhead_layout as layout
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            tiles = root / 'Graphics' / ('Map' + ' Graphics')
            files = ('mediumroofs.tyl', 'medborders.tyl', 'maptiles.tyl', 'EcoOverlay.tyl', 'lowborders.tyl')
            art.make(root)
            before = {name: (tiles / name).read_bytes() for name in files}
            game_palette = (root / 'Graphics' / 'game.pal').read_bytes()
            self.assertFalse((tiles / 'map.pal').exists())
            scale = layout.SAMPLES
            pngs = root / 'pngs'
            pngs.mkdir()
            names = ([(layout.roof_name(n), layout.ROOF_SIZE) for n in range(layout.ROOFS)]
                     + [(layout.border_name(n), layout.ROOF_SIZE) for n in range(layout.BORDERS)]
                     + [(layout.plan_name(n), layout.PLAN_SIZE) for n in range(layout.PLAN)]
                     + [(layout.lowborder_name(n), layout.PLAN_SIZE) for n in range(layout.LOWBORDERS)])
            for k, (name, size) in enumerate(names):
                image = Image.new('RGBA', (size * scale, size * scale), (k * 7 % 256, k * 13 % 256, k * 29 % 256, 255))
                if name == layout.roof_name(61):
                    # The raised railway keeps clear sides that the street shows through.
                    image.paste((0, 0, 0, 0), (0, 0, size * scale // 4, size * scale))
                image.save(pngs / name)
            # The models stand on the printed grid: one cell never bleeds into the next.
            for size in (layout.ROOF_SIZE, layout.PLAN_SIZE):
                tint = (70, 85, 145, 255)
                grid = Image.new('RGBA', (size * scale,) * 2, tint)
                grid.paste('red', (3 * scale, 5 * scale, 4 * scale, 6 * scale))
                grid.save(pngs / 'test.png')
                got = convert.read(pngs, 'test.png', size)
                self.assertEqual(sorted(got.getcolors()), [(1, (255, 0, 0, 255)), (size * size - 1, tint)])
                self.assertEqual(got.getpixel((3, 5)), (255, 0, 0, 255))
            art.make(root, overhead_pngs=pngs)
            palette = (tiles / 'map.pal').read_text(encoding='ascii').splitlines()
            self.assertEqual((root / 'Graphics' / 'game.pal').read_bytes(), game_palette)
            self.assertEqual(len(palette), 259)
            # Only the map tiles read this palette, so they own all but the key.
            self.assertEqual(palette[3], '0 0 0')
            after = {name: (tiles / name).read_bytes() for name in files}
            self.assertEqual({k: len(v) for k, v in after.items()}, {k: len(v) for k, v in before.items()})
            # roofs: plain then overlay, 400 bytes each; only own slots and the key colour appear
            roofs = after['mediumroofs.tyl']
            own = {0, *convert.INKS}
            for n in range(layout.ROOFS):
                plain, over = (roofs[(2 * n + k) * 400:(2 * n + k + 1) * 400] for k in (0, 1))
                self.assertTrue(set(plain) <= own and set(over) <= own, n)
                if n not in layout.RAIL_ROOFS:
                    self.assertNotIn(0, plain, n)
                self.assertTrue(all(o in (0, p) for o, p in zip(over, plain)), n)
            # A tint fills roads and paving up to the outer line of the tile. On a mixed tile it
            # takes the flags, never the road beside them.
            def cut(n):
                over = roofs[(2 * n + 1) * 400:(2 * n + 2) * 400]
                return {(i % 20, i // 20) for i, v in enumerate(over) if not v}
            whole = {(x, y) for x in range(1, 19) for y in range(1, 19)}
            self.assertEqual((cut(18), cut(19)), (whole, whole))
            self.assertEqual(cut(8), {(x, y) for x, y in whole if x < 7})
            self.assertEqual(cut(5), {(x, y) for x, y in whole if x > 12 and y > 12})
            self.assertFalse(cut(20))
            rail = roofs[2 * 61 * 400:2 * 61 * 400 + 400]
            self.assertEqual(rail[0], 0)
            self.assertEqual(set(rail[:5]), {0})
            self.assertNotEqual(rail[10], 0)
            # the rest of the generated banks is left as it was
            self.assertEqual(roofs[2 * layout.ROOFS * 400:], before['mediumroofs.tyl'][2 * layout.ROOFS * 400:])
            borders = after['medborders.tyl']
            self.assertEqual(borders[:4], before['medborders.tyl'][:4])
            # The five pieces the game never asks for: paving, and four with two kerbs and a joint.
            cuts = [borders[4 + n * 400:404 + n * 400] for n in range(layout.BORDERS, 13)]
            self.assertEqual(len(borders), 4 + 13 * 400)
            self.assertEqual(len(set(cuts)), 5)
            self.assertTrue(set(b''.join(cuts)) <= set(convert.INKS))
            self.assertEqual([len({c[5], c[19]}) for c in cuts[:2]], [1, 2])
            self.assertEqual(after['lowborders.tyl'][4 + layout.LOWBORDERS * 1024:], before['lowborders.tyl'][4 + layout.LOWBORDERS * 1024:])
            self.assertTrue(set(after['maptiles.tyl']) <= own and 0 not in after['maptiles.tyl'])
            # lots keep their rim opaque over a tint, water and landmarks are never tinted
            eco = after['EcoOverlay.tyl']
            self.assertEqual(eco[5 * 1024:6 * 1024].count(0) > 0, True)
            # an ordinary block: its eight plots take the colour, with the centre court, the rim and a line of
            # ground between neighbouring plots kept (the original's 3 x 3 pattern of lots, not one flat square)
            for n in layout.COURTS:
                block = eco[n * 1024:(n + 1) * 1024]
                px = lambda x, y: block[y * 32 + x]
                for x, y in layout.court_plots():
                    self.assertEqual(px(x + 4, y + 4), 0, (n, x, y))
                self.assertNotIn(0, [px(x, y) for y in range(13, 20) for x in range(13, 20)], n)  # the centre court
                self.assertNotIn(0, [px(x, 6) for x in (12, 20)] + [px(6, y) for y in (12, 20)], n)  # ground lines
                self.assertNotIn(0, [px(x, 1) for x in range(32)] + [px(30, y) for y in range(32)], n)  # the rim
                self.assertEqual(block.count(0), (8 + 7 + 7) ** 2 - 7 * 7, n)  # plots 8, 7 and 7 pixels wide
            self.assertEqual(eco[19 * 1024:20 * 1024], after['maptiles.tyl'][19 * 1024:20 * 1024])
            # The three-by-three houses take the tint, the court between them does not.
            block = eco[15 * 1024:16 * 1024]
            self.assertEqual([block[y * 32 + x] == 0 for x, y in ((6, 6), (16, 6), (16, 16), (24, 24), (1, 16))],
                             [True, True, False, True, False])
            # The optional inner courts must not influence the palette or the road ring.
            courts = tiles / 'plan-courts.tyl'
            self.assertFalse(courts.exists())
            base_palette = (tiles / 'map.pal').read_bytes()
            for n in layout.COURTS:
                for v in range(1, 4):
                    (pngs / f'court-{n:02d}-{v}.png').write_bytes((pngs / layout.plan_name(n)).read_bytes())
            art.make(root, overhead_pngs=pngs)
            self.assertEqual(len(courts.read_bytes()), 21*24*24)
            self.assertNotIn(0, courts.read_bytes())
            self.assertEqual((tiles / 'map.pal').read_bytes(), base_palette)
            self.assertEqual(after, {name: (tiles / name).read_bytes() for name in files})
            # Old kits leave the spare roof pairs alone. A complete variant
            # row uses three of those pairs and repeats the base overlay cut.
            table = tiles / 'roof-variants.tsv'
            self.assertFalse(table.exists())
            bases = (layout.REPEATS[0], layout.LAWNS[0])
            self.assertLess(max(max(row) for row in layout.VARIANTS.values()), len(roofs)//800)
            for base in bases:
                for n in layout.VARIANTS[base]:
                    (pngs / layout.roof_name(n)).write_bytes((pngs / layout.roof_name(base)).read_bytes())
            art.make(root, overhead_pngs=pngs)
            rows = [list(map(int, line.split())) for line in table.read_text().splitlines()]
            self.assertEqual(rows, [[base, *layout.VARIANTS[base]] for base in bases])
            varied = (tiles / 'mediumroofs.tyl').read_bytes()
            for base, *ids in rows:
                for n in ids:
                    self.assertEqual(varied[n*800:n*800+800], varied[base*800:base*800+800])
            from blender.buildings import landmark_convert
            from blender.vehicles import map_symbols
            graphics = tiles.parent
            extras = [tiles / 'landmarks.spr', tiles / 'landmarks.tsv', graphics / 'map-symbols.pal']
            self.assertFalse(any(p.exists() for p in extras))
            original = {name: (graphics / name).read_bytes() for name in ('Headquarters.spr', 'MEDMAP_VEHICLES.spr')}
            def marks():
                # A synthetic square for each marker, and a framed picture for one plan block.
                for name in map_symbols.NAMES:
                    im = Image.new('RGBA', (160, 160))
                    im.paste((len(name) * 9, 120, 90, 255), (40, 40, 120, 120))
                    im.save(pngs / f'mark-{name}.png')
                Image.new('RGBA', (848, 848), 'sienna').save(pngs / 'mark-key.png')
                im = Image.new('RGBA', (256, 256))
                im.paste('gold', (128, 128, 144, 144))
                im.save(pngs / 'mark-plan-flag.png')
            model = Image.new('RGBA', (60*scale,)*2, 'navy')
            model.paste('gold', (0, 0, 60*scale, 20*scale))
            for family, key in layout.LANDMARKS:
                model.save(pngs / (layout.landmark_name(family, key) + '.png'))
            motor = Image.new('RGBA', (240, 240))
            motor.paste('teal', (96, 64, 144, 176))
            for i in range(152):
                motor.save(pngs / f'traffic-{i:03}.png')
            with self.assertRaisesRegex(ValueError, 'incomplete marker kit'):
                art.make(root, overhead_pngs=pngs)
            marks()
            art.make(root, overhead_pngs=pngs)
            self.assertEqual((graphics / 'game.pal').read_bytes(), game_palette)
            # The optional joined roofs share map.pal: the tiles then keep to their own half.
            self.assertFalse(set(convert.SHARED).intersection(landmark_convert.INKS))
            self.assertTrue(set((tiles / 'mediumroofs.tyl').read_bytes()[:layout.ROOFS * 800]) <= {0, *convert.SHARED})
            # The picture lies on its block with a black contour, and an overlay fills the card round it.
            colours = (tiles / 'map.pal').read_text(encoding='ascii').splitlines()[3:]
            plan, eco = ((tiles / f).read_bytes()[42 * 1024:43 * 1024] for f in ('maptiles.tyl', 'EcoOverlay.tyl'))
            self.assertEqual(plan[17 * 32 + 17], plan[16 * 32 + 16])
            self.assertLess(sum(map(int, colours[plan[15 * 32 + 16]].split())), 60)
            self.assertEqual([eco[y * 32 + x] == 0 for x, y in ((16, 16), (15, 16), (10, 10), (2, 2))], [False, False, True, False])
            stamps = read_bank(extras[0].read_bytes())
            header, *lines = extras[1].read_text().splitlines()
            self.assertEqual(header, '# emblems-v1')
            first = {tuple(row[:3]): row[3] for row in (list(map(int, s.split())) for s in lines)}
            from blender.buildings import emblems
            self.assertEqual(set(emblems.SIGNS), set(layout.LANDMARKS))
            self.assertEqual(len({stamps[first[f, k, 0]+9][-1] for f, k in layout.LANDMARKS}), len(layout.LANDMARKS))
            # Identical synthetic charity and hotel roofs stay alike on the
            # plan (before cropping), but have different signs at close zoom.
            small = {key: (roof, plan) for (family, key, turn), roof, plan in landmark_convert.pictures(pngs)
                     if (family, key, turn) in ((7, 0, 0), (3, 103, 0))}
            self.assertEqual(small[0][1], small[103][1])
            self.assertNotEqual(small[0][0], small[103][0])
            # Waterfront roofs turn, but their anchors must stay upright.
            centre = stamps[first[3, 124, 0]+4]
            for turn in range(1, 4):
                self.assertEqual(stamps[first[3, 124, turn]+4], centre)
            self.assertEqual(len(first), len(layout.LANDMARKS) + 4)
            self.assertEqual(len(stamps), 10 * len(first))
            for k in first.values():
                for stamp in stamps[k:k+9]:
                    self.assertEqual(stamp[:4], (20, 20, 0, 0))
                    self.assertTrue(set(stamp[-1]) <= set(landmark_convert.INKS))
            # The same strip of colour travels clockwise around the shore.
            for turn, slot in enumerate((1, 5, 7, 3)):
                i = first[3, 124, turn]
                self.assertNotEqual(stamps[i+slot][-1], stamps[i+4][-1])
            for key, size in [((7, 0, 0), (8, 8)), ((3, 103, 0), (24, 8)), ((3, 103, 1), (8, 24)), ((8, 10, 0), (8, 24))]:
                self.assertEqual(stamps[first[key]+9][:2], size)
            # Low readings are dark and high ones light, as the overlay table runs (0x4EE5B0).
            inks = (graphics / 'map-symbols.pal').read_text(encoding='ascii').splitlines()[3:]
            light = [sum(map(int, inks[slot].split())) for slot in (124, 8, 7, 247, 3)]
            self.assertLess(max(light[:2]), light[2])
            self.assertEqual(light[2:], sorted(light[2:]))
            pins = read_bank((graphics / 'Headquarters.spr').read_bytes())
            self.assertEqual(len(pins), 39)
            self.assertEqual(len({p[-1] for p in pins[:4]}), 4)
            self.assertTrue(all(p[:2] == (1, 1) and p[-1][0] for p in pins[:4]))
            self.assertTrue(all(p[:2] == (20, 20) for p in pins[4:8]))
            self.assertEqual(pins[8][:2], (28, 106))
            self.assertTrue(all(p[2:4] == (6, 6) for p in pins[13:21]))
            # The civic pictures are opaque tiles on the roofs; the gang marks are cut out.
            self.assertTrue(all(0 not in p[-1] and p[2:4] == (0, 0) for p in pins[21:34]))
            self.assertTrue(all(0 in p[-1] for p in (*pins[9:21], *pins[34:39])))
            self.assertEqual(len(read_bank((graphics / 'MEDMAP_VEHICLES.spr').read_bytes())), 120)
            extra = graphics / 'map-traffic.spr'
            self.assertFalse(extra.exists())
            (graphics / 'vehicle-variants.tsv').write_text('9 6 0\n18 4 0\n')
            map_symbols.replace(graphics, pngs, art.framed_bank)
            self.assertEqual(len(read_bank(extra.read_bytes())), 32)
            # The local layout option consumes just the six metrics per frame,
            # not the pixel offsets or any pixels. This synthetic bank has none.
            reference = root / 'metrics.spr'
            metrics = [(5+i%4, 8+i%3, 3-i%7, i%6, 20, 23) for i in range(120)]
            reference.write_bytes(struct.pack('<I', 120) + b''.join(struct.pack('<hhhhhhI', *m, 0) for m in metrics))
            map_symbols.replace(graphics, pngs, art.framed_bank, reference)
            vehicles = read_bank((graphics / 'MEDMAP_VEHICLES.spr').read_bytes())
            self.assertEqual([row[:6] for row in vehicles], metrics)
            self.assertTrue(all(any(row[-1]) for row in vehicles))
            self.assertEqual([row[:6] for row in read_bank(extra.read_bytes())], metrics[:16] + metrics[32:48])
            reference.write_bytes(reference.read_bytes()[:-1])
            with self.assertRaisesRegex(ValueError, 'incomplete'):
                map_symbols.traffic_metrics(reference)
            art.make(root)
            self.assertFalse(any(p.exists() for p in [table, extra, courts, *extras]))
            self.assertEqual(original, {name: (graphics / name).read_bytes() for name in original})
            self.assertEqual(before, {name: (tiles / name).read_bytes() for name in files})
            self.assertFalse((tiles / 'map.pal').exists())
            Image.new('RGBA', (layout.ROOF_SIZE * scale, layout.ROOF_SIZE * scale)).save(pngs / layout.roof_name(3))
            with self.assertRaisesRegex(ValueError, 'holes'):
                art.make(root, overhead_pngs=pngs)
            (pngs / layout.roof_name(3)).write_bytes(b'')
            with self.assertRaises(Exception):
                art.make(root, overhead_pngs=pngs)

    def test_bullet_hits_are_scattered_pixels_that_spread(self):
        from blender.vehicles import impacts
        grey = [(i, i, i) for i in range(256)]
        for own in (False, True):
            colours = list(grey)
            anims = impacts.animations(colours, own)
            self.assertEqual([[len(d) for d in a] for a in anims], [[3]] * 3)
            # A palette shared with the panel is left as it was.
            self.assertEqual({i for i in range(256) if colours[i] != grey[i]}, set(impacts.SLOTS.values()) if own else set())
            views = [picture for a in anims for picture in a[0]]
            for kind in range(3):
                widths = []
                for (w, h, x, y, fw, fh), pixels in views[3 * kind:3 * kind + 3]:
                    self.assertEqual((fw, fh, len(pixels)), (128, 96, w * h))
                    self.assertFalse(set(pixels) & (impacts.KEPT - {0}))
                    self.assertTrue(x <= 64 <= x + w and y <= 52 and y + h >= 48)
                    self.assertTrue(2 <= sum(v > 0 for v in pixels) <= 25)
                    widths.append(w)
                self.assertEqual(widths, sorted(set(widths)))
        for a, b in ((0, 1), (1, 2)):
            self.assertNotEqual(impacts.BURSTS[a], impacts.BURSTS[b])

    def test_street_effects_cover_the_original_animations(self):
        try:
            from PIL import Image
        except ImportError:
            self.skipTest('Pillow is required for the optional Blender converter')
        from blender.vehicles import effects, furniture, sundry_layout as names
        with tempfile.TemporaryDirectory() as tmp:
            source = pathlib.Path(tmp)

            def save(name, size, box):
                image = Image.new('RGBA', tuple(3 * n for n in size))
                image.paste((150, 40, 20, 255), tuple(3 * n for n in box))
                image.save(source / name)
            for kind in ('fire', 'bomb'):
                for d in range(names.FACINGS):
                    for f in range(names.TUMBLE):
                        save(names.thrown(kind, d, f), names.THROWN, (28 + d % 3, 20, 34, 28))
            for name in names.REFUSE.values():
                for d in range(4):
                    save(names.refuse(name, d), furniture.RENDER, (80 + d, 110, 112, 150))
            save(names.CORNER_FILE, names.CORNER, (2, 2, 190, 118))
            grey = [(i, i, i) for i in range(256)]
            records, colours = [None] * 1024, list(grey)
            text = effects.replace(records, source, colours, [8, 9, 10], 16, True, True)
            rows = [tuple(map(int, line.split())) for line in text.splitlines()]
            shape = {}
            for kind, anim, dirs, frames, first in rows:
                shape.setdefault(kind, []).append((dirs, frames))
                for (w, h, x, y, fw, fh), pixels in records[first:first + dirs * frames]:
                    self.assertEqual(len(pixels), w * h)
                    self.assertFalse(set(pixels) & {7, 62, 92, 94})
            # As the installed bank: directions and frames of every animation.
            self.assertEqual(shape, {1: [(4, 1)], 2: [(4, 1)], 10: [(8, 12), (1, 8)], 11: [(8, 12)], 12: [(1, 8)] * 2,
                                     19: [(4, 1)], 25: [(1, 1)], 32: [(1, 3)] * 3,
                                     33: [(1, 1)] * 6 + [(1, 6)] * 5 + [(1, 1)] * 5 + [(1, 6)] * 4,
                                     34: [(16, 3)] * 2, 35: [(16, 3)] * 4, 36: [(16, 3)] * 4})
            self.assertEqual(colours[effects.RED], effects.MARKS['red'])
            first = {(r[0], r[1]): r[4] for r in rows}
            blast = [sum(map(bool, records[first[10, 1] + f][1])) for f in range(8)]
            self.assertEqual(blast[:5], sorted(blast[:5]))
            self.assertTrue(blast[7] < blast[6] < blast[5])
            self.assertEqual(records[first[12, 1] + 7], effects.EMPTY)  # gone out
            for d in range(16):  # one flash between two dark frames
                self.assertEqual([records[first[36, 0] + 3 * d + f] == effects.EMPTY for f in range(3)], [True, False, True])
            again = [None] * 1024
            self.assertEqual(effects.replace(again, source, list(grey), [8, 9, 10], 16, True, True), text)
            self.assertEqual(again, records)
            # Without the city renders the flat tiles and the panel still need their colours.
            colours = list(grey)
            effects.replace([None] * 1024, source, colours, [8, 9, 10], 16, False, False)
            self.assertEqual(colours, grey)

    def test_bird_pose_blocks_and_ground_shadow(self):
        from PIL import Image
        from blender.vehicles import flock

        with tempfile.TemporaryDirectory() as tmp:
            source = pathlib.Path(tmp)
            records = [None]*1024
            args = records, source, [(20, 30, 40)]*256, [8], 16
            self.assertEqual(flock.replace(*args), ('', ''))
            for i, name in enumerate(flock.POSES):
                sample = Image.new('RGBA', (96, 96))
                sample.paste('white', (30, 20+6*i, 66, 55))
                sample.save(source / f'bird-{name}.png')
            shadows, variants = flock.replace(*args)
            self.assertEqual(shadows, '20\t1024\n')
            self.assertEqual(variants, '20\t3\t1040\n')
            self.assertEqual(len(records), 1088)
            self.assertEqual(len({records[i] for i in (320, 1040, 1056, 1072)}), 4)
            self.assertEqual(set(records[1024][1]), {0, 24})
            self.assertEqual(records[320], records[335])

            for f in range(8):
                for d in range(8):
                    sample = Image.new('RGBA', (96, 96))
                    sample.paste('white', (12+3*d, 12+3*f, 72, 72))
                    sample.save(source / flock.filename(f, d))
            records[:] = [None]*1024
            self.assertEqual(flock.replace(*args)[1], '20\t7\t1040\n')
            for f, base in enumerate([320, *range(1040, 1152, 16)]):
                for d in range(16):
                    self.assertEqual(records[base+d][0][2:], (4+d%8, 4+f, 32, 53))

    def test_crowns_keep_the_tree_anchor_and_use_existing_inks(self):
        from PIL import Image
        from blender.vehicles import convert, layout

        with tempfile.TemporaryDirectory() as tmp:
            source = pathlib.Path(tmp)
            colours = [(50, 80, 20)]*256
            records = []
            for name in layout.CROWNS:
                for d in range(4):
                    tree = Image.new('RGBA', (3*layout.WIDTH, 3*layout.HEIGHT))
                    tree.paste('green', (66, 51+3*d, 186, 258))
                    tree.save(source / layout.filename(name, d))
            self.assertEqual(convert.crowns(records, source, colours, [18]), '30\t4\t0\n')
            self.assertEqual(len(records), 64)
            for d, (header, pixels) in enumerate(records):
                self.assertEqual(header[1]+header[3], 86)
                self.assertEqual(header[3], 17+d%4)
                self.assertEqual(set(pixels), {18})
            shadow = convert.prop_shadow('tree-round', True)
            self.assertLess(shadow[1].count(24), convert.prop_shadow('tree-round')[1].count(24))

    def test_city_grade_matches_tree_tints_without_repainting_the_cars(self):
        from PIL import Image
        from blender import extras
        # Synthetic paint pairs: provide both the car paint and the same
        # hue in a muted building slot. Only the tree should choose the latter.
        paints = [(161, 51, 31), (35, 99, 89), (53, 130, 34)]
        colours = [(0, 0, 0)] + paints*2
        extras.grade(colours, [4, 5, 6], art.CITY_SATURATION)
        self.assertEqual(colours[1:4], paints)
        with tempfile.TemporaryDirectory() as tmp:
            path = pathlib.Path(tmp) / 'paint.png'
            for i, paint in enumerate(paints, 1):
                Image.new('RGBA', (6, 6), paint).save(path)
                args = path, colours, list(range(1, 7)), (2, 2), (2, 2)
                self.assertEqual(set(extras.sprite(*args)[1]), {i})
                self.assertEqual(set(extras.sprite(*args, saturation=art.CITY_SATURATION)[1]), {i+3})
                muted = colours[i+3]
                self.assertAlmostEqual(max(muted)-min(muted), (max(paint)-min(paint))*art.CITY_SATURATION,
                                       delta=1)

    def test_summer_trees_have_four_forms_and_feathered_shadows(self):
        from PIL import Image
        from blender.vehicles import furniture as kit, layout
        from blender.vehicles.convert import INKS
        from blender.buildings.convert import VEHICLE_INKS

        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            with self.assertRaisesRegex(ValueError, 'requires --vehicle-pngs'):
                art.make(root, tree_pngs=root)
            self.assertFalse(kit.has_tree_renders(root))
            # One season per type, like the original's single picture of each.
            self.assertEqual(set(kit.PARK_TINTS), {38, 39, 40})
            self.assertLessEqual(set(kit.PARK_TINTS[38]), {'copper', 'rust'})
            for kind in (39, 40):
                self.assertEqual(set(kit.PARK_TINTS[kind]), {'green'})
            for kind, (views, *_) in kit.TREES.items():
                x, y = kit.tree_foot(kind)
                for i, form in enumerate(kit.FORMS):
                    for d in range(views):
                        im = Image.new('RGBA', tuple(3*n for n in kit.RENDER))
                        im.paste(kit.GREENS[i], (3*(x+d), 3*(y-10-i), 3*(x+d+3), 3*y))
                        im.save(root / layout.filename(f'{kind}-{form}', d))
            self.assertTrue(kit.has_tree_renders(root))
            records = [None]*1024
            colours = [(i, i, i) for i in range(256)]
            shadows, variants = kit.summer_trees(records, root, colours, VEHICLE_INKS, 16)
            by_type = dict(map(int, row.split()) for row in shadows.splitlines())
            self.assertEqual(set(by_type), {4, 30, 38, 39, 40})
            self.assertEqual(len(variants.splitlines()), len(by_type))
            for row in variants.splitlines():
                kind, count, first = map(int, row.split())
                self.assertEqual(count, 3)
                for i, start in enumerate((kind*16, first, first+16, first+32)):
                    for d in range(16):
                        (w, h, x, y, fw, fh), pixels = records[start+d]
                        self.assertEqual((fw, fh), kit.FRAME)
                        self.assertEqual((x-d%kit.TREES[kind][0], y+h), kit.tree_foot(kind))
                        self.assertEqual(h, 10+i)
                        self.assertEqual({colours[k] for k in pixels}, {kit.GREENS[i]})
                        self.assertEqual(records[by_type[kind]+d], records[by_type[kind]])
                (w, h, *_), pixels = records[by_type[kind]]
                # The middle third is denser than either rim, with no fixed checker parity.
                bands = [sum(bool(p) for p in pixels[j*w//3:(j+1)*w//3]) for j in range(3*h)]
                self.assertGreater(sum(bands[1::3]), max(sum(bands[::3]), sum(bands[2::3])))
                self.assertEqual({(i%w+i//w)%2 for i, p in enumerate(pixels) if p}, {0, 1})

            # A fresh full vehicle kit has no legacy tree models. It must
            # include this bank without an extra command-line switch.
            for name in layout.CURRENT_MODELS:
                body = Image.new('RGBA', (3*layout.WIDTH, 3*layout.HEIGHT))
                body.paste('navy', (6, 6, 60, 60))
                for d in range(layout.DIRECTIONS):
                    body.save(root / layout.filename(name, d))
            art.make(root, vehicle_pngs=root)
            graphics = root / 'Graphics'
            rows = (graphics / 'vehicle-variants.tsv').read_text().splitlines()
            table = [(int(k), int(n)) for k, n, _ in (r.split() for r in rows) if int(k) in kit.TREES]
            self.assertCountEqual(table, [(k, 3) for k in kit.TREES])
            bank = read_bank((graphics / 'PlaceholderVehicles.spr').read_bytes())
            palette = (graphics / 'game.pal').read_text().splitlines()[3:]
            for i, rgb in enumerate(kit.GREENS):
                toned = tuple(map(int, palette[INKS[i-len(kit.GREENS)]].split()))
                self.assertAlmostEqual(max(toned)-min(toned), (max(rgb)-min(rgb))*art.CITY_SATURATION, delta=1)
            for k in kit.TREES:
                self.assertEqual(bank[16*k][4:6], kit.FRAME)
            (root / layout.filename('4-linden', 0)).unlink()
            with self.assertRaises(FileNotFoundError):
                art.make(root, vehicle_pngs=root)

    def test_vehicle_turntables_and_shadow_indices(self):
        try:
            from PIL import Image, ImageDraw
        except ImportError:
            self.skipTest('Pillow is required for the optional Blender converter')
        from blender.vehicles import convert, effects, layout
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            graphics = root / 'Graphics'
            bank = graphics / 'PlaceholderVehicles.spr'
            palette = graphics / 'game.pal'
            shadows = graphics / 'vehicle-shadows.tsv'
            variants = graphics / 'vehicle-variants.tsv'
            art.make(root)
            self.assertFalse(variants.exists())
            original = bank.read_bytes(), palette.read_bytes()
            flat = read_bank(original[0])
            for row, model in enumerate(layout.MODELS):
                for d in range(layout.DIRECTIONS):
                    image = Image.new('RGBA', (3 * layout.WIDTH, 3 * layout.HEIGHT))
                    draw = ImageDraw.Draw(image)
                    draw.rectangle((30 + 3 * d, 60 + 3 * row, 245, 176), (20, 80 + 15 * row, 90, 255))
                    draw.rectangle((120, 63 + 3 * row, 150, 75 + 3 * row), (0, 0, 0, 0))
                    image.save(root / layout.filename(model, d))
            art.make(root, root)
            rendered = bank.read_bytes(), palette.read_bytes(), shadows.read_bytes()
            cars = read_bank(rendered[0])
            extra = sum(len(models) for models in convert.VARIANTS.values())
            shadows_count = (2 + len(layout.PROPS)) * layout.DIRECTIONS
            # Flashes, flames, sparks and marks follow everything else, one table row per animation.
            effect_rows = [tuple(map(int, line.split())) for line in (graphics / 'street-effects.tsv').read_text().splitlines()]
            drawn = {t[0] for t in effect_rows}
            self.assertEqual(drawn, {12, 32, 33, 34, 35, 36})
            sparks = sum(dirs * frames for _, _, dirs, frames, _ in effect_rows)
            self.assertEqual(len(cars), len(flat) + shadows_count + extra * layout.DIRECTIONS + sparks)
            at = len(cars) - sparks
            for kind, anim, dirs, frames, first in effect_rows:
                self.assertEqual(first, at)
                at += dirs * frames
                if kind == 33 and anim in (0, 6, 12, 16):  # the game repaints exactly these for further gangs
                    self.assertTrue(all(set(cars[i][-1]) <= {0, effects.RED} for i in range(first, first + frames)))
            self.assertEqual([t[1] for t in effect_rows if t[0] == 33], list(range(20)))
            self.assertEqual(json.loads((root / 'actors.json').read_text()), art.description())
            mappings = dict(map(int, line.split()) for line in shadows.read_text().splitlines())
            self.assertEqual(set(mappings), set(convert.TYPES))
            props = {0: 'lamp-twin', 3: 'hydrant', 4: 'tree-columnar',
                     26: 'bin', 29: 'lamp', 30: 'tree-round'}
            self.assertEqual(len({mappings[k] for k in props} | {mappings[7], mappings[8]}), len(props) + 2)
            self.assertEqual(convert.TYPES[7], 'tram')
            for d in range(4):
                self.assertEqual(layout.tram_yaw(d), layout.yaw((d-1) % 4 * 4))
                self.assertEqual(cars[mappings[7] + d], cars[mappings[7] + d + 4])
            for kind in range(art.VEHICLE_TYPES):
                for d in range(layout.DIRECTIONS):
                    i = kind * layout.DIRECTIONS + d
                    if kind in drawn:
                        self.assertEqual(cars[i], cars[kind * layout.DIRECTIONS])
                        continue
                    if kind not in mappings:
                        self.assertEqual(cars[i], flat[i])
                        continue
                    w, h, x, y, fw, fh, pixels = cars[i]
                    model = props.get(kind, convert.TYPES[kind])
                    self.assertEqual((x, y, fw, fh), (10 + d, 20 + layout.MODELS.index(model), *convert.FRAME))
                    self.assertEqual(len(pixels), w * h)
                    self.assertIn(0, pixels)
                    self.assertIn(pixels[0], convert.INKS)
                    shadow = cars[mappings[kind] + d]
                    self.assertEqual(set(shadow[-1]), {0, 24})
                    if kind in props:
                        (cx, cy), (rx, ry) = layout.PROPS[model]
                        sw, sh, sx, sy = shadow[:4]
                        self.assertTrue(rx <= sw <= 2 * rx + 1 and ry <= sh <= 2 * ry + 1)
                        self.assertAlmostEqual(sx + sw // 2, cx + 2, delta=1)
                        self.assertAlmostEqual(sy + sh // 2, cy, delta=1)
            self.assertNotEqual(cars[8 * layout.DIRECTIONS], cars[9 * layout.DIRECTIONS])
            # Further turntables follow the shadows: type, how many, first sprite.
            table = [tuple(map(int, line.split())) for line in variants.read_text().splitlines()]
            self.assertEqual([t[0] for t in table], list(convert.VARIANTS))
            used = len(flat) + shadows_count
            for kind, count, first in table:
                self.assertEqual(count, len(convert.VARIANTS[kind]))
                self.assertEqual(first, used)
                used += count * layout.DIRECTIONS
                self.assertGreaterEqual(first, (kind + 1) * layout.DIRECTIONS)
                for n, model in enumerate(convert.VARIANTS[kind]):
                    self.assertNotEqual(model, convert.TYPES[kind])
                    for d in range(layout.DIRECTIONS):
                        w, h, x, y, fw, fh, pixels = cars[first + n * layout.DIRECTIONS + d]
                        self.assertEqual((x, y), (10 + d, 20 + layout.MODELS.index(model)))
                        self.assertIn(0, pixels)
                        self.assertIn(pixels[0], convert.INKS)
            self.assertEqual(used + sparks, len(cars))
            # The police car keeps its one look, and every type that has turntables also keeps its plain one.
            self.assertNotIn(13, convert.VARIANTS)
            self.assertTrue(set(convert.VARIANTS) <= set(convert.TYPES))
            art.make(root, root)
            self.assertEqual(rendered, (bank.read_bytes(), palette.read_bytes(), shadows.read_bytes()))
            art.make(root)
            self.assertFalse(shadows.exists())
            self.assertFalse(variants.exists())
            self.assertFalse((graphics / 'street-effects.tsv').exists())
            self.assertEqual(original, (bank.read_bytes(), palette.read_bytes()))

    def test_furniture_anchors_shadows_and_facings(self):
        try:
            from PIL import Image
        except ImportError:
            self.skipTest('Pillow required for street furniture')
        from blender.vehicles import furniture, layout, convert
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            slots = [None] * (art.VEHICLE_TYPES * layout.DIRECTIONS)
            colours = [(i, i, i) for i in range(256)]
            def replace():
                return furniture.replace(slots, root, colours, convert.INKS, layout.DIRECTIONS)
            self.assertEqual(replace(), '')
            for kind, (name, views, _, _) in furniture.PROPS.items():
                for d in range(views):
                    im = Image.new('RGBA', tuple(3*n for n in furniture.RENDER))
                    x, y = furniture.foot(kind)
                    im.paste('white', (3*(x+d), 3*(y-8), 3*(x+d+7), 3*y))
                    im.save(root / layout.filename(name, d))
            shadows = dict(map(int, line.split()) for line in replace().splitlines())
            self.assertEqual(set(shadows), set(furniture.PROPS))
            self.assertFalse(set(shadows) & set(convert.TYPES))
            for kind, index in shadows.items():
                for d in range(16):
                    (w, h, x, y, fw, fh), pixels = slots[16*kind+d]
                    view = int(d == 5) if kind == 15 else d % furniture.PROPS[kind][1]
                    self.assertEqual((x-view, y+h), furniture.foot(kind))
                    self.assertEqual((fw, fh), furniture.FRAME)
                    self.assertTrue(set(pixels) <= set(convert.INKS))
                    self.assertEqual(set(slots[index+d][1]), {0} if kind in (6, 15) else {0, 24})
                if kind in (5, 37, 38, 39, 40):
                    w, h, x, y, _, _ = slots[index][0]
                    rx, ry = furniture.PROPS[kind][2:]
                    self.assertGreater(w, 1.8*rx)
                    self.assertGreater(h, 1.8*ry)
                    self.assertLess(y+h, furniture.RENDER[1])

            # In a full kit, keep stone bodies out of the tree ramp but
            # fade their cast shadows through it, beyond the right foot.
            slots = [None] * (art.VEHICLE_TYPES * layout.DIRECTIONS)
            table = furniture.replace(slots, root, colours, convert.INKS, layout.DIRECTIONS, summer=True)
            shadows = dict(map(int, line.split()) for line in table.splitlines())
            greens = convert.INKS[-len(furniture.GREENS):]
            for kind in (21, 22, 23):
                shade = slots[shadows[kind]]
                (w, h, x, y, fw, fh), pixels = shade
                self.assertEqual((fw, fh), furniture.FRAME)
                self.assertGreater(x+w, furniture.foot(kind)[0]+14)
                self.assertEqual(set(pixels), {0, *greens[:3]})
                self.assertEqual(shade, furniture.grave_shadow(kind, greens))
                self.assertFalse(set(slots[16*kind][1]) & set(greens))

    def test_walk_plant_matches_street_step(self):
        import math
        from blender.people import layout
        from blender.vehicles.layout import SCALE
        for d in range(layout.DIRECTIONS):
            travel = 2 * layout.LEG * SCALE * math.sin(layout.walk_swing(d, SCALE))
            phases = [layout.walk_phase(p, f, d, SCALE)
                      for f in range(layout.FRAMES) for p in layout.WALK]
            self.assertEqual(len(phases), 12)
            planted = [2 * layout.LEG * SCALE * math.sin(a) for _, _, a in phases[:7]]
            for a, b in zip(planted, planted[1:]):
                self.assertAlmostEqual(a-b, travel/2)
            yaw = layout.yaw(d)
            # A planted ankle cancels the anchor's movement in each view axis.
            dx, dy = travel * math.cos(yaw), travel * math.sin(yaw) / 2
            self.assertAlmostEqual(abs(dx), 2 if d % 2 else 4 if d % 4 else 0)
            self.assertAlmostEqual(abs(dy), 1 if d % 2 else 0 if d % 4 else 2)

    def test_run_is_one_planted_stride_over_twelve_frames(self):
        import math
        from blender.people import layout
        poses = [layout.run_phase(p, f) for f in range(layout.FRAMES) for p in layout.RUN]
        self.assertEqual(len(poses), 12)
        # Each leg lands once per twelve frames, half a stride after the other.
        for side, landing in ((1, 0), (-1, 6)):
            heights = [hip - layout.ankle(*legs[side][:2])[1] for hip, legs in poses]
            planted = [i for i, h in enumerate(heights) if h < .1]
            self.assertEqual(planted, [(landing + k) % 12 for k in range(3)])
            self.assertTrue(all(h > .14 for i, h in enumerate(heights) if i not in planted))
            # The planted ankle sweeps back at an even pace, as the body moves on.
            xs = [layout.ankle(*poses[i][1][side][:2])[0] for i in planted]
            steps = [a - b for a, b in zip(xs, xs[1:])]
            self.assertTrue(all(math.isclose(s, steps[0]) and s > .2 for s in steps))
        # Never both feet down; flight between the steps.
        both = [i for i, (hip, legs) in enumerate(poses)
                if all(hip - layout.ankle(*legs[s][:2])[1] < .1 for s in (1, -1))]
        self.assertEqual(both, [])
        # No two pictures alike, so the legs move every frame instead of every third.
        self.assertEqual(len({tuple(round(v, 3) for s in (1, -1) for v in legs[s]) for _, legs in poses}), 12)

    def test_complete_people_bank_rejects_substitutes_and_gaps(self):
        from blender.people import convert, layout
        order = (*layout.POSES, 'run', *layout.WALK[1:], *layout.RUN[1:],
                 'outline', *layout.ACTS, *layout.EXTRA)
        count = len(layout.OUTFITS)*layout.DIRECTIONS*layout.FRAMES
        pictures = [((), bytes([block+1])) for block in range(len(order)) for _ in range(count)]
        convert.check_actions(pictures, order)
        import check_people_bank
        with tempfile.TemporaryDirectory() as tmp:
            pack = pathlib.Path(tmp)
            graphics = pack / 'Graphics'
            graphics.mkdir()
            (graphics / 'people-poses.txt').write_text(' '.join((*order, *layout.BLOOD)))
            overlays = [((), bytes(1))] * (len(layout.BLOOD)*count)
            records = [((1, 1, 0, 0, 1, 1), pixels) for _, pixels in pictures + overlays]
            (graphics / 'PlaceholderPeople.spr').write_bytes(art.framed_bank(records))
            self.assertEqual(check_people_bank.check(pack), len(pictures))
        with self.assertRaisesRegex(ValueError, 'incomplete'):
            convert.check_actions(pictures[:10*count], order[:10])
        for pose, replacement in [('smoke0', 'stand'), ('burn', 'run'), ('lie', 'fall'),
                                  ('draw1', 'walk'), ('squat2', None), ('run', 'stand')]:
            # Corrupt only the last outfit, heading and frame of a block.
            i = (order.index(pose)+1)*count-1
            saved = pictures[i]
            pictures[i] = pictures[order.index(replacement)*count] if replacement else ((), bytes(1))
            with self.assertRaisesRegex(ValueError, layout.filename(layout.OUTFITS[-1], pose, 7, 3)):
                convert.check_actions(pictures, order)
            pictures[i] = saved

    def test_people_pose_blocks_anchor_and_default_reset(self):
        try:
            from PIL import Image, ImageDraw
        except ImportError:
            self.skipTest('Pillow is required for the optional Blender converter')
        from blender.people import chalk, convert, layout
        from blender.vehicles import convert as vehicles
        self.assertFalse(set(convert.INKS) & set(vehicles.INKS))
        self.assertFalse({chalk.CHALK, chalk.WORN} & {*convert.INKS, *vehicles.INKS})
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            graphics = root / 'Graphics'
            poses = graphics / 'people-poses.txt'
            paths = [graphics / name for name in ('PlaceholderPeople.spr', 'shadow.spr', 'game.pal')]
            art.make(root)
            original = [p.read_bytes() for p in paths]
            for block, pose in enumerate(layout.POSES):
                for variant, model in enumerate(layout.OUTFITS):
                    for d in range(art.DIRECTIONS):
                        for f in range(art.FRAMES):
                            image = Image.new('RGBA', (384, 288))
                            n = 32 * variant + 4 * d + f
                            x, y = 3 * (n % 100), 3 * (block + n // 100)
                            ImageDraw.Draw(image).rectangle((x, y, x + 2, y + 23), (40, 90, 144, 255))
                            image.save(root / layout.filename(model, pose, d, f))
            art.make(root, people_pngs=root)
            rendered = [p.read_bytes() for p in paths]
            self.assertEqual(poses.read_text().strip(), 'walk stand shoot fall')
            self.assertEqual(json.loads((root / 'actors.json').read_text()), art.description())
            people = read_bank(rendered[0])
            self.assertEqual(len(layout.OUTFITS), len(layout.MODELS) * layout.VARIANTS)
            self.assertEqual(len(people), 4 * len(layout.OUTFITS) * 32)
            for i, (w, h, x, y, fw, fh, pixels) in enumerate(people):
                n, block = i % (len(layout.OUTFITS) * 32), i // (len(layout.OUTFITS) * 32)
                self.assertEqual((x, y, fw, fh), (n % 100, block + n // 100, 128, 96))
                self.assertEqual(len(pixels), w * h)
                self.assertIn(pixels[0], convert.INKS)
            shadow, = read_bank(rendered[1])
            self.assertEqual(set(shadow[-1]), {0, 24})
            art.make(root, people_pngs=root)
            self.assertEqual(rendered, [p.read_bytes() for p in paths])
            for model in layout.OUTFITS:
                for d in range(art.DIRECTIONS):
                    for f in range(art.FRAMES):
                        walk = root / layout.filename(model, 'walk', d, f)
                        (root / layout.filename(model, 'run', d, f)).write_bytes(walk.read_bytes())
            art.make(root, people_pngs=root)
            extended = read_bank(paths[0].read_bytes())
            self.assertEqual(poses.read_text().strip(), 'walk stand shoot fall run')
            self.assertEqual(len(extended), 5 * len(layout.OUTFITS) * 32)
            self.assertEqual(extended[:len(people)], people)
            for old, new in zip(people, extended[len(people):]):
                self.assertEqual(old[:6], new[:6])
                self.assertTrue(set(new[-1]) <= {0, *convert.INKS})
            for walk in root.glob('*-walk-*.png'):
                for pose in layout.WALK[1:]:
                    walk.with_name(walk.name.replace('-walk-', f'-{pose}-')).write_bytes(walk.read_bytes())
            art.make(root, people_pngs=root)
            smooth = read_bank(paths[0].read_bytes())
            self.assertEqual(poses.read_text().strip(), 'walk stand shoot fall run walk1 walk2')
            self.assertEqual(len(smooth), 7 * len(layout.OUTFITS) * 32)
            self.assertEqual(smooth[:len(extended)], extended)
            for run in root.glob('*-run-*.png'):
                for pose in layout.RUN[1:]:
                    run.with_name(run.name.replace('-run-', f'-{pose}-')).write_bytes(run.read_bytes())
            for d in range(art.DIRECTIONS):
                image = Image.new('RGBA', (384, 288))
                ImageDraw.Draw(image).rectangle((150 + 3 * d, 150, 209 + 3 * d, 191), fill=(40, 90, 144, 255))
                image.save(root / f'chalk-{d}.png')
            art.make(root, people_pngs=root)
            striding = read_bank(paths[0].read_bytes())
            self.assertEqual(poses.read_text().strip(), 'walk stand shoot fall run walk1 walk2 run1 run2 outline')
            self.assertEqual(len(striding), 10 * len(layout.OUTFITS) * 32)
            self.assertEqual(striding[:len(smooth)], smooth)
            # The chalk line: one drawing per direction, the same for every outfit and picture number.
            count = len(layout.OUTFITS) * 32
            for i, (w, h, x, y, fw, fh, pixels) in enumerate(striding[9 * count:]):
                d = i % 32 // 4
                self.assertTrue(abs(x - 50 - d) <= 1 and abs(y - 50) <= 1 and abs(w - 20) <= 2 and abs(h - 14) <= 2)
                self.assertEqual((fw, fh), (128, 96))
                self.assertEqual(pixels, striding[9 * count + d * 4][-1])
                self.assertTrue(set(pixels) <= {0, chalk.CHALK, chalk.WORN})
            # Five more blocks after the outline; the burning two also carry the fire inks.
            from blender.vehicles import fire
            for walk in root.glob('*-walk-*.png'):
                for pose in layout.ACTS:
                    walk.with_name(walk.name.replace('-walk-', f'-{pose}-')).write_bytes(walk.read_bytes())
            art.make(root, people_pngs=root)
            acted = read_bank(paths[0].read_bytes())
            self.assertEqual(poses.read_text().strip(),
                             'walk stand shoot fall run walk1 walk2 run1 run2 outline burn burnfall kneel lie sit')
            self.assertEqual(len(acted), 15 * count)
            self.assertEqual(acted[:10 * count], striding)
            heat = set(range(fire.SOOT, fire.SOOT + 5))
            for block, pose in enumerate(layout.ACTS):
                inks = {v for picture in acted[(10 + block) * count:(11 + block) * count] for v in picture[-1]}
                self.assertTrue(inks <= {0, *convert.INKS, *heat}, pose)
                self.assertEqual(bool(inks & heat), pose in convert.BLAZE, pose)
            for pose in layout.ACTS:
                for picture in root.glob(f'*-{pose}-*.png'):
                    picture.unlink()
            art.make(root, people_pngs=root)
            self.assertEqual(read_bank(paths[0].read_bytes()), striding)
            for chalked in root.glob('chalk-*.png'):
                chalked.unlink()
            art.make(root, people_pngs=root)
            self.assertEqual(poses.read_text().strip(), 'walk stand shoot fall run walk1 walk2 run1 run2')
            self.assertEqual(read_bank(paths[0].read_bytes()), striding[:9 * count])
            for pose in layout.RUN[1:]:
                for run in root.glob(f'*-{pose}-*.png'):
                    run.unlink()
            art.make(root)
            self.assertFalse(poses.exists())
            self.assertEqual(original, [p.read_bytes() for p in paths])

    def test_chalk_outline_is_a_thin_hollow_line_round_the_body(self):
        try:
            from PIL import Image, ImageDraw
        except ImportError:
            self.skipTest('Pillow is required for the optional Blender converter')
        from blender.people import chalk
        with tempfile.TemporaryDirectory() as tmp:
            path = pathlib.Path(tmp) / 'chalk-2.png'
            image = Image.new('RGBA', (384, 288))
            draw = ImageDraw.Draw(image)
            draw.ellipse((150, 150, 240, 210), fill=(40, 90, 144, 255))
            draw.rectangle((180, 120, 192, 160), fill=(40, 90, 144, 255))
            image.save(path)
            result = chalk.outline(path)
            self.assertEqual(result, chalk.outline(path))
            other = path.with_name('chalk-3.png')
            other.write_bytes(path.read_bytes())
            self.assertNotEqual(result, chalk.outline(other))  # another hand-drawn wobble
            (w, h, x, y, fw, fh), pixels = result
            self.assertEqual((fw, fh), (128, 96))
            self.assertTrue(abs(x - 50) <= 1 and abs(y - 40) <= 1 and abs(w - 31) <= 2 and abs(h - 31) <= 2)
            line = Image.frombytes('L', (w, h), pixels).point(lambda v: 255 if v else 0)
            full = Image.new('L', (w + 2, h + 2))
            full.paste(line, (1, 1))
            # Closed: a flood from outside does not reach the middle. Hollow and thin: far less line than body.
            ImageDraw.floodfill(full, (0, 0), 128)
            self.assertEqual(full.getpixel((w // 2, h * 2 // 3)), 0)
            self.assertLess(line.histogram()[255], w * h // 4)
            # No solid 2x2 block anywhere in the line, save a corner or two of the drawn wobble.
            block = sum(all(line.getpixel((i + a, j + b)) for a in (0, 1) for b in (0, 1))
                        for i in range(w - 1) for j in range(h - 1))
            self.assertLessEqual(block, 2)

    def test_road_wear_stays_inside_one_piece_and_differs_between_pieces(self):
        from blender.buildings import layout, surfaces

        class Recorder:
            def __init__(self, cells, variant=0):
                self.cells, self.boxes = tuple(cells), []
                self.variant = variant

            def box(self, ink, u, v, z, w, d, h, slope=0):
                self.boxes.append((ink, u, v, z, w, d, h))

            def prism(self, ink, footprint, z, h, slope=0):
                # These are never road marks. Check Module.prism's required
                # winding as we visit the mirrored returns and bridge braces.
                if len(footprint) != 4:
                    raise AssertionError((ink, footprint))
                for i, (x, y) in enumerate(footprint):
                    a, b = footprint[i-1]
                    c, d = footprint[(i+1) % 4]
                    if (x-a)*(d-y) <= (y-b)*(c-x):
                        raise AssertionError((ink, footprint))

        marks = {}
        real = surfaces.stain

        def watch(m, rng, cell, kind, free, lift, taken):
            before = len(m.boxes)
            real(m, rng, cell, kind, free, lift, taken)
            if len(m.boxes) > before:
                marks.setdefault(cell, []).append((kind, m.boxes[before:]))

        surfaces.stain = watch
        try:
            signatures, ground_marks, kinds = set(), 0, set()
            covers = []
            for _, name, variant in layout.renders():
                if not surfaces.is_ground(name) or (variant and name not in layout.ROAD_VARIANTS):
                    continue
                m = Recorder(layout.cells(name), variant)
                marks.clear()
                surfaces.BUILDERS[surfaces.base(name)](m)
                for (cx, cy), found in marks.items():
                    for kind, boxes in found:
                        kinds.add(kind)
                        ground_marks += 1
                        if kind == 'manhole':
                            self.assertEqual((variant, cx), (1, 96))
                            self.assertIn(cy, (64, 96))
                            self.assertEqual(layout.VARIED[name], 4)
                            covers.append(name)
                        for _, u, v, z, w, d, h in boxes:
                            for x, y in ((u, v), (u + w, v), (u, v + d), (u + w, v + d)):
                                sx, sy = surfaces.screen(x, y)
                                sy -= z + 19 + h
                                self.assertTrue(cx <= sx <= cx + 32 and cy <= sy <= cy + 32, (name, kind, sx, sy, cx, cy))
                                # clear of the footprint's own edges, so no join can cut it
                                self.assertTrue(0 < x < 96 and 0 < y < 96, (name, kind))
                    signatures.add(tuple(tuple(b) for _, boxes in found for b in boxes))
        finally:
            surfaces.stain = real
        self.assertCountEqual(covers, layout.ROAD_VARIANTS)  # exactly one per four versions
        self.assertGreater(ground_marks, 100)
        self.assertGreater(len(signatures), 100)
        self.assertEqual(kinds, {'oil', 'patch', 'crack', 'scuff', 'manhole', 'hairline'})
        # seeded: the same pieces give the same wear
        a, b = Recorder(layout.cells('kerb_s')), Recorder(layout.cells('kerb_s'))
        surfaces.BUILDERS['kerb_s'](a)
        surfaces.BUILDERS['kerb_s'](b)
        self.assertEqual(a.boxes, b.boxes)
        # Complete quay renders differ even when the location IDs repeat.
        for name, count in layout.VARIED.items():
            if not name.startswith('quay_'):
                continue
            walls = set()
            for variant in range(count):
                m = Recorder(layout.cells(name), variant)
                surfaces.BUILDERS[name](m)
                walls.add(tuple(m.boxes))
            self.assertEqual(len(walls), count)
        # building ground floors keep their old pavement
        plain, floor = Recorder(()), Recorder(())
        surfaces.paving(plain)
        surfaces.paving(floor)
        self.assertEqual(plain.boxes, floor.boxes)

    def test_every_vehicle_model_has_a_paint_and_a_distinct_look(self):
        try:
            import bpy  # noqa: F401
            self.skipTest('needs plain Python, not Blender')
        except ImportError:
            pass
        import ast
        source = (pathlib.Path(__file__).parent / 'blender/vehicles/render.py').read_text(encoding='utf-8')
        wanted = {'PAINTS', 'TRUCKS', 'COACHWORK'}
        body = [n for n in ast.parse(source).body if isinstance(n, ast.Assign) and n.targets[0].id in wanted]
        scope = {}
        exec(compile(ast.Module(body, []), 'render.py', 'exec'), scope)
        from blender.vehicles import convert, layout
        cars = [m for m in layout.MODELS if m not in layout.PROPS]
        self.assertEqual(set(scope['PAINTS']), set(cars))
        # The road-only refresh must include the three load beds and every repaint.
        from string import digits
        road = {name.rstrip(digits) for name in cars if name != 'tram'}
        self.assertEqual(set(scope['COACHWORK']), road)
        self.assertEqual(set(scope['TRUCKS']), {convert.TYPES[k] for k in (8, 16, 17, 18)})
        for repainted, count in layout.REPAINTS.items():
            colours = [scope['PAINTS'][repainted if k == 0 else f'{repainted}{k}'] for k in range(count + 1)]
            self.assertEqual(len(set(colours)), len(colours), repainted)
        self.assertEqual((convert.TYPES[16], convert.TYPES[18]), ('crates', 'van'))
        # The rooftop selector also expects the taxi in the last saloon slot.
        self.assertEqual((convert.TYPES[9], convert.TYPES[13]), ('sedan', 'police'))
        self.assertEqual((len(convert.VARIANTS[9]), convert.VARIANTS[9][-1]), (6, 'taxi'))
        self.assertNotIn(13, convert.VARIANTS)
        self.assertTrue({'police', 'taxi'}.isdisjoint(layout.REPAINTS))
        choices = [model for variants in convert.VARIANTS.values() for model in variants]
        self.assertEqual([m for m in choices if m.startswith(('taxi', 'police'))], ['taxi'])
        for models in convert.VARIANTS.values():
            self.assertTrue(set(models) <= set(cars))

    def test_people_outfits_follow_the_originals_wardrobe(self):
        from blender.people import clothes, layout
        paints = set(clothes.COLOURS) | set(clothes.METAL)
        everyone = {}
        for model in layout.MODELS:
            looks = [clothes.outfit(model, k) for k in range(layout.VARIANTS)]
            everyone[model] = looks
            # The police share one uniform on three men. Nobody else in a slot is dressed the same.
            self.assertEqual(len({tuple(sorted(l.items(), key=str)) for l in looks}),
                             3 if model == 'officer' else layout.VARIANTS)
            self.assertEqual(len({clothes.original(model, k) for k in range(layout.VARIANTS)}),
                             3 if model == 'officer' else layout.VARIANTS)
            for l in looks:
                for key in ('cloth', 'trim', 'pants', 'hat', 'band', 'skin', 'hair'):
                    self.assertIn(l[key], paints)
                self.assertTrue(l['front'] is None or l['front'] in paints)
        # The plain round of each slot: bareheaded, the men in one dark suit over a white shirt.
        for model in ('suit', 'coat', 'dress'):
            self.assertEqual(everyone[model][0]['style'], 'bare')
        for model in ('suit', 'coat'):
            self.assertEqual((everyone[model][0]['cloth'], everyone[model][0]['front']), ('soot', 'shirt'))
            # Both slots have every cut and every kind of head on the street.
            self.assertEqual({l['cut'] for l in everyone[model]}, set(clothes.CUTS))
            self.assertEqual({l['style'] for l in everyone[model]}, {'bare', 'fedora', 'banded'})
        self.assertEqual({l['cloth'] for l in everyone['officer']}, {'patrol'})
        self.assertEqual({(l['skirt'], l['style']) for l in everyone['dress']},
                         {(s, h) for s in ('bronze', 'violet', 'brick') for h in ('bare', 'cap', 'brimmed')})

    def test_blood_is_one_set_per_figure_in_its_own_inks(self):
        try:
            from PIL import Image
        except ImportError:
            self.skipTest('needs Pillow')
        from blender.people import convert, layout
        from blender.vehicles.convert import FRAME
        self.assertTrue(set(convert.RED) < set(convert.INKS))
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            names = {f'pool-{d}-{f}.png' for d in range(8) for f in range(4)}
            names |= {layout.filename(m, k, d, f) for m in ('suit', 'dress') for k in layout.BLOOD[:3]
                      for d in range(8) for f in range(4)}
            hidden = layout.filename('suit', 'head', 5, 1)
            for n, name in enumerate(sorted(names)):
                image = Image.new('RGBA', tuple(3*v for v in FRAME))
                if name != hidden:  # the body can cover a wound completely
                    image.paste((190, 20, 20, 255), (3*(n % 90), 60, 3*(n % 90) + 9, 72))
                image.save(root / name)
            colours = [(i, i, i) for i in range(256)]
            for slot, ink in convert.RED.items():
                colours[slot] = ink
            for kind in layout.BLOOD:
                block = list(convert.blood(root, colours, kind))
                self.assertEqual(len(block), len(layout.OUTFITS) * 32)
                for i, ((w, h, x, y, fw, fh), pixels) in enumerate(block):
                    self.assertEqual((fw, fh, len(pixels)), (*FRAME, w*h))
                    slot, d, f = i // 32, i % 32 // 4, i % 4
                    if kind == 'head' and (d, f) == (5, 1) and slot % 4 != 3:
                        self.assertEqual(pixels, bytes(1))
                    else:
                        self.assertTrue(set(pixels) <= set(convert.RED))
                    # Every man shares the first man's pictures, every woman the first woman's.
                    self.assertEqual((w, h, x, y, pixels), (*block[i % 32 + (96 if slot % 4 == 3 else 0)][0][:4],
                                                             block[i % 32 + (96 if slot % 4 == 3 else 0)][1]))

    def test_people_inks_keep_the_rare_bright_shades(self):
        try:
            from PIL import Image
        except ImportError:
            self.skipTest('needs Pillow')
        from blender.people import convert
        from blender.vehicles.convert import FRAME
        with tempfile.TemporaryDirectory() as tmp:
            path = pathlib.Path(tmp) / 'crowd.png'
            crowd = Image.new('RGBA', tuple(3*n for n in FRAME))
            # A mass of dark wool in many shades, a little blond hair and a white shirt.
            for x in range(FRAME[0]):
                crowd.paste((x % 60, x % 52, x % 44, 255), (3*x, 30, 3*x + 3, 3*FRAME[1]))
            crowd.paste((236, 180, 40, 255), (0, 30, 9, 39))
            crowd.paste((250, 246, 236, 255), (30, 30, 39, 39))
            crowd.save(path)
            colours = [(i, i, i) for i in range(256)]
            convert.learn([path], colours)
            again = [(i, i, i) for i in range(256)]
            convert.learn([path], again)
            self.assertEqual(colours, again)
            self.assertEqual([c for i, c in enumerate(colours) if i not in convert.INKS],
                             [(i, i, i) for i in range(256) if i not in convert.INKS])
            for shade in ((236, 180, 40), (250, 246, 236)):
                self.assertLess(min(max(abs(a-b) for a, b in zip(shade, colours[i])) for i in convert.INKS), 12)

    def test_metadata_references_and_counts(self):
        with tempfile.TemporaryDirectory() as tmp:
            art.make(tmp)
            root = pathlib.Path(tmp)
            map_dir = root / 'Graphics' / ('Map' + ' Graphics')
            self.assertEqual((map_dir / 'street-masks.tsv').read_text(encoding='ascii'), art.street_mask_file(8192))
            tiles = (map_dir / 'locations.tyl').read_bytes()
            self.assertEqual(len(tiles), 8192 * 1028)
            self.assertTrue(all(struct.unpack_from('<H', tiles, i + 1024)[0] >> 13 == 4 for i in range(0, len(tiles), 1028)))
            actor_file = root / 'actors.json'
            metadata = json.loads(actor_file.read_text(encoding='utf-8'))
            self.assertEqual(metadata, {'generated': 'procedural-v2'})
            self.assertLess(actor_file.stat().st_size, 64)
            people = read_bank((root / 'Graphics/PlaceholderPeople.spr').read_bytes())
            cars = read_bank((root / 'Graphics/PlaceholderVehicles.spr').read_bytes())
            roof_cars = read_bank((root / 'Graphics/MEDMAP_VEHICLES.spr').read_bytes())
            roof_tiles = (root / 'Graphics' / ('Map' + ' Graphics') / 'mediumroofs.tyl').read_bytes()
            self.assertEqual(len(roof_tiles) // (20 * 20 * 2), 256)
            self.assertEqual(len(roof_cars), 256)
            self.assertEqual(len({art.patterned_tile(i) for i in range(6)}), 6)
            self.assertTrue(all(len(p[-1]) == 1024 and p[:2] == (32, 32) for p in people + cars))
            self.assertEqual(len(people), art.LOOK_VARIANTS * art.DIRECTIONS * art.FRAMES)
            self.assertEqual(len(cars), art.VEHICLE_TYPES * art.VEHICLE_DIRECTIONS)
            self.assertEqual(len({art.person(0, 0, i) for i in range(art.LOOK_VARIANTS)}), art.LOOK_VARIANTS)
            self.assertEqual(len({art.person(0, i, 0) for i in range(art.FRAMES)}), art.FRAMES)

    def test_desk_studio_centimetres_follow_the_book_not_the_cell(self):
        from PIL import Image
        from ui_art import convert, layout
        for frames, length in [(layout.DESK_PROPS, 2_001_152), (layout.DESK_CLUTTER, 5_288_256),
                               (layout.DESK_EXTRAS, 3_608_608)]:
            strip = Image.new('RGBA', (416*len(frames), 416))
            # A square half a model span wide in each studio cell.
            for i, (_, _, units, _) in enumerate(frames):
                x, radius = i*416+208, round(units/2)
                strip.paste((64, 64, 64, 255), (x-radius, 208-radius, x+radius, 208+radius))
            tiles = list(convert.desk_cutouts(strip, frames))
            self.assertEqual(sum(map(len, tiles)), length)
            for data, (w, h, _, cm) in zip(tiles, frames):
                a = Image.frombytes('RGBA', (w,h), data).getchannel('A')
                left, top, right, bottom = a.point(lambda v: 255 if v > 127 else 0).getbbox()
                self.assertAlmostEqual(max(right-left, bottom-top), cm*10, delta=3)

    def test_desk_objects_share_the_open_book_ruler(self):
        from ui_art import layout
        # Dimensions before rotation, not the transparent cutout bounds.
        for scale, px_per_cm in ((1, 20), (1.5, 30), (2, 40)):
            px = layout.BOOK['800'][0] * scale / layout.DESK_BOOK_CM
            self.assertEqual(px, px_per_cm)
            for frames, cm in [(layout.DESK_PROPS, (15, 14, 5, 15.6, 14.5)),
                               (layout.DESK_CLUTTER, (21, 30, 4, 2.4, 8, 20, 15)),
                               (layout.DESK_EXTRAS, (14, 20, 15, 8, 6.6))]:
                self.assertEqual(len(frames), len(cm))
                for (w, h, _, span), expected in zip(frames, cm):
                    self.assertAlmostEqual(px * span, px_per_cm * expected)
                    self.assertGreater(max(w, h) * scale, px * span)

    def test_interface_kit_banks_palettes_and_default_reset(self):
        try:
            from PIL import Image
        except ImportError:
            self.skipTest('Pillow is required for the optional interface converter')
        import contextlib
        import io
        import sys
        import make_placeholder_pack
        from ui_art import convert, layout
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp) / 'pack'

            def generate(ui_pngs=None):
                argv = sys.argv
                sys.argv = [argv[0], str(root)]
                try:
                    with contextlib.redirect_stdout(io.StringIO()):
                        make_placeholder_pack.main()
                finally:
                    sys.argv = argv
                art.make(root, ui_pngs=ui_pngs)

            def files():
                graphics = root / 'Graphics'
                return {p.relative_to(root): p.read_bytes() for p in sorted((graphics / 'Interface').rglob('*')) + sorted((graphics / 'Menu').glob('*'))
                        if p.is_file()}

            generate()
            before = files()
            dialog = [root / 'Graphics' / f'{name}.spr' for name in ('Sprites','Buttons')]
            original_dialog = [path.read_bytes() for path in dialog]
            from ui_art import window_type
            city_fonts = [root / path for path in (window_type.WINDOW, window_type.TIP)]
            original_fonts = [path.read_bytes() for path in city_fonts]
            pngs = pathlib.Path(tmp) / 'pngs'
            see_through = layout.sprite_name('640', 1, 0)
            for k, name in enumerate(layout.all_names()):
                w, h = layout.size_of(name)
                image = Image.new('RGBA', (w, h), (40 + k * 7 % 200, 60 + k * 13 % 180, 80 + k * 29 % 160, 255))
                if name == see_through:
                    image.paste((0, 0, 0, 0), (w // 2, 0, w, h))
                if name in {layout.flag_name(i) for i in (4, 5, 12, 13)}:
                    for x in range(w):
                        image.paste((30, 40, 40 + 40*(x % 5), 255), (x, 0, x+1, h))
                (pngs / name).parent.mkdir(parents=True, exist_ok=True)
                image.save(pngs / name)
            generate(pngs)
            after = files()
            self.assertEqual([p.read_bytes() for p in city_fonts], [bank for _, bank in window_type.banks(art.framed_bank)])
            compact = pathlib.Path('Graphics/Interface/640/Font.spr')
            boards = {pathlib.Path('Graphics/Interface', r, 'MemberBoard.spr') for r in layout.SETS}
            bars = {pathlib.Path('Graphics/Interface', r, 'DealerBar.spr') for r in layout.SETS}
            colour_main = pathlib.Path('Graphics/Menu', layout.MAIN_MENU).with_suffix('.rgb')
            self.assertEqual(set(after), set(before) | {compact, colour_main} | boards | bars)
            for path in boards:
                res = path.parent.name
                board, = read_bank(after[path])
                # The board and all insets end before the left ends of the binding rings.
                start, ring = (45, 301) if res == '640' else (48, 382)
                self.assertLess(start + board[0], ring)
                self.assertEqual(board[1], layout.SIZES[res, 26, 244][1])
            changed = {p.as_posix() for p in after if after[p] != before.get(p)}
            banks = {r: sorted({f for f, _ in {**layout.SPRITES[r], **layout.page_sprites(r)}}) for r in layout.SETS}
            expected = {f'Graphics/Interface/{r}/{n}' for r in layout.SETS for n in [layout.FILE_NAMES[f] for f in banks[r]] + ['Newspaper.bmp']}
            if layout.flags_covered():
                expected.add('Graphics/Menu/' + layout.FLAGS_FILE)
                flags = read_bank(after[pathlib.Path('Graphics', 'Menu', layout.FLAGS_FILE)])
                self.assertEqual(len(set(flags[4][6])), 5)
            expected |= {'Graphics/Interface/800/Newspaper1024.bmp', 'Graphics/Menu/Menu Buttons.spr'}
            card_font = 'Graphics/Interface/800/Font.spr'
            expected.update(p.as_posix() for p in boards | bars)
            expected.update((card_font, compact.as_posix()))
            cards = read_bank(after[pathlib.Path(card_font)])
            small = read_bank(after[compact])
            self.assertEqual(len(small), 256)
            # The compact book keeps its own advances when city labels are fitted.
            self.assertEqual(after[compact], window_type.book_bank(art.framed_bank, '640'))
            city = read_bank((root / window_type.WINDOW).read_bytes())
            self.assertEqual([g[1:4] for g in small], [g[1:4] for g in city])
            self.assertLess(city[ord('I')][0], small[ord('I')][0])
            self.assertEqual(city[ord('o')], small[ord('o')])
            for face in (cards, small):
                self.assertFalse(any(face[32][6]))
                self.assertTrue(all(any(c[6]) for c in face[33:127]))
                self.assertTrue(any(face[0x8D][6]))
                self.assertNotEqual(face[ord('e')], face[ord('é')])
                self.assertNotEqual(face[ord('a')], face[ord('A')])
                self.assertEqual({v for glyph in face for v in glyph[6]}, {0, 255})
                # Double stems, but keep the counter of the lower-case o open.
                width, _, _, _, _, _, dots = face[ord('o')]
                self.assertIn(bytes((255, 255, 0)), dots[3*width:4*width])
            self.assertGreater(cards[ord('H')][6].count(255), small[ord('H')][6].count(255))
            self.assertEqual(len(cards), 256)
            self.assertNotEqual(cards[ord('a')], cards[ord('A')])
            self.assertLess(cards[ord('i')][0], cards[ord('m')][0])
            self.assertIn(255, cards[ord('g')][6][-5:])
            from ui_art import press_type
            for role, size in [('TITLE', (29,37)), ('HEADLINE', (21,42)), ('LEADER', (10,26))]:
                name = f'Graphics/Interface/800/SP_{role}_FONT.spr'
                expected.add(name)
                glyphs = read_bank(after[pathlib.Path(name)])
                self.assertEqual(len(glyphs), 256)
                self.assertEqual(glyphs[65][:2], size)
                self.assertEqual(set(glyphs[65][6]), {0, *press_type.EDGES, 255})
                # Cap ink, not just the nominal line step. At 640 the headline
                # shares the gap between the seal row and the deck 43 px below.
                box = Image.frombytes('L', size, glyphs[65][6]).getbbox()
                self.assertEqual(box[3] - box[1], press_type.FACES[role][2])
                self.assertLess(glyphs[ord('i')][0], glyphs[ord('m')][0])
                self.assertNotEqual(glyphs[ord('a')][6], glyphs[ord('A')][6])
                self.assertEqual(set(glyphs[32][6]), {0})
            expected |= {str(p).replace('\\', '/') for p in before if p.suffix == '.bmp' and 'Menu' in p.parts}
            expected.add(colour_main.as_posix())
            self.assertEqual(changed, expected)
            frames, buttons = [read_bank(path.read_bytes()) for path in dialog]
            self.assertEqual(frames[2][:2], (32,21))
            self.assertEqual(frames[3][:2], (4,32))
            for i in (0, 16, 17, 18):
                frame = Image.frombytes('L', frames[i][:2], frames[i][6])
                inside = frame.crop((4, 3, 19, 18))
                if i in (0, 18):  # plain brass: no close button, so no dark well
                    self.assertNotIn(frames[i][6][30], inside.tobytes())
                    continue
                self.assertEqual({frame.getpixel(at) for at in ((3, 2), (20, 19), (3, 19), (20, 2))}, {frames[i][6][30]})
                self.assertNotEqual(inside.getpixel((7, 7)), inside.getpixel((7, 1)))
                for flip in (Image.Transpose.FLIP_LEFT_RIGHT, Image.Transpose.FLIP_TOP_BOTTOM, Image.Transpose.TRANSPOSE):
                    self.assertEqual(inside.tobytes(), inside.transpose(flip).tobytes())
            # The symbols sit on wide plates. Pressing extends the rim without moving its centre.
            self.assertEqual(buttons[0][:2], (57, 32))
            for i in range(4, 16, 2):
                h = 31 if i == 14 else 30
                self.assertEqual(buttons[i][:4], (55, h, 0, 0))
                self.assertEqual(buttons[i+1][:4], (57, h, -1, 0))
                for button in buttons[i:i+2]:
                    w = button[0]
                    self.assertTrue(all(button[6][(h//2)*w+x] for x in (0, w-1)))
            # the book palette keeps the text inks, the placeholder greys and the key; the book never uses the key
            for res in layout.SETS:
                book = after[pathlib.Path('Graphics', 'Interface', res, 'Newspaper.bmp')]
                w, h = struct.unpack_from('<ii', book, 18)
                self.assertEqual((w, h), layout.BOOK[res])
                colours = [tuple(book[54 + 4 * i:54 + 4 * i + 3][::-1]) for i in range(256)]
                for slot, rgb in {**convert.BOOK_FIXED, 0: convert.BOOK_KEY}.items():
                    self.assertEqual(colours[slot], rgb, slot)
                self.assertNotIn(0, book[54 + 1024:])
                replaced = {**layout.SPRITES[res], **layout.page_sprites(res)}
                for file in banks[res]:
                    path = pathlib.Path('Graphics', 'Interface', res, layout.FILE_NAMES[file])
                    old, new = read_bank(before[path]), read_bank(after[path])
                    self.assertEqual(len(new), len(old))
                    for i, (record, rec_old) in enumerate(zip(new, old)):
                        spec = replaced.get((file, i))
                        if spec is None:
                            self.assertEqual(record, rec_old)
                            continue
                        sw, sh, sx, sy = spec
                        self.assertEqual(record[:6], (sw, sh, sx, sy, sw, sh))
                        if layout.sprite_name(res, file, i) == see_through:
                            self.assertTrue(all(v == 0 for row in range(sh) for v in record[6][row * sw + sw // 2:(row + 1) * sw]))
                            self.assertNotIn(0, record[6][:sw // 2])
                        elif (res, file, i) == ('640', 25, 1):
                            # three rows of the diplomacy picture let the rim of its card show
                            self.assertEqual({*record[6][:3*sw]}, {0})
                            self.assertNotIn(0, record[6][3*sw:])
                        else:
                            self.assertNotIn(0, record[6])
            buttons = read_bank(after[pathlib.Path('Graphics', 'Menu', 'Menu Buttons.spr')])
            self.assertEqual([b[:2] for b in buttons], [spec[:2] for spec in layout.MENU_BUTTONS])
            main = after[pathlib.Path('Graphics', 'Menu', layout.MAIN_MENU)]
            pages = [v for p, v in after.items() if p.suffix == '.bmp' and 'Menu' in p.parts and p.name != layout.MAIN_MENU]
            self.assertTrue(pages and all(v == pages[0] != main for v in pages))
            self.assertEqual(main[54:54 + 1024][:4], bytes((0, 255, 0, 0)))
            # repeatable, and the default comes back without the flag
            generate(pngs)
            self.assertEqual(files(), after)
            # A per-page frame overrides just that backdrop and still uses the shared menu palette.
            for key in ('details', *layout.NOTICES.values()):
                Image.new('RGB', layout.MENU_SIZE, (78,23,42)).save(pngs / layout.menu_page_name(key))
            pay = pathlib.Path('Graphics/Interface/boxed-pay')
            self.assertNotIn(pay, after)
            (pngs / 'boxed-pay').touch()
            surface = Image.new('RGB', layout.DESK_WIDE, (46, 70, 60))
            surface.putpixel((0, 0), (112, 72, 40))
            surface.save(pngs / layout.DESK_WIDE_NAME)
            strip = Image.new('RGBA', layout.size_of(layout.DESK_PROPS_NAME))
            strip.paste((0, 0, 0, 128), (0, 0, strip.width // 5, strip.height))
            strip.save(pngs / layout.DESK_PROPS_NAME)
            clutter = Image.new('RGBA', layout.size_of(layout.DESK_CLUTTER_NAME))
            clutter.paste((50, 80, 90, 255), (clutter.width*6//7, 0, clutter.width, clutter.height))
            clutter.save(pngs / layout.DESK_CLUTTER_NAME)
            additions = Image.new('RGBA', layout.size_of(layout.DESK_EXTRAS_NAME))
            additions.paste((90, 80, 50, 255), (416, 0, 832, 416))
            additions.save(pngs / layout.DESK_EXTRAS_NAME)
            for res in layout.SETS:
                Image.new('RGBA', layout.page_sprites(res)[1, 3][:2], 'white').save(pngs / res / 'star-outline.png')
                Image.new('L', layout.page_sprites(res)[0, 28][:2], 72).save(pngs / res / 'jail-shadow.png')
            generate(pngs)
            updated = files()
            self.assertIn(pay, updated)
            fitted = pathlib.Path('Graphics/Interface/800/Desk.bmp')
            self.assertNotIn(fitted, after)
            props = fitted.with_name('DeskProps.rgba')
            self.assertNotIn(props, after)
            self.assertEqual(len(updated[props]), 4*sum(w*h for w,h,_,_ in layout.DESK_PROPS))
            self.assertEqual(updated[props][3], 0)
            self.assertEqual(updated[props][4*(408*204+204)+3], 128)
            self.assertFalse(any(updated[props][408*408*4:]))
            extra = fitted.with_name('DeskClutter.rgba')
            self.assertNotIn(extra, after)
            self.assertEqual(len(updated[extra]), 4*sum(w*h for w,h,_,_ in layout.DESK_CLUTTER))
            pad = Image.frombytes('RGBA', (332, 388), updated[extra][-332*388*4:])
            self.assertFalse(any(updated[extra][:-332*388*4]))
            self.assertEqual(pad.getpixel((166, 194)), (50, 80, 90, 255))
            import art_catalog
            extras = fitted.with_name('DeskExtras.rgba')
            self.assertNotIn(extras, after)
            cutouts = art_catalog.read_cutouts(root / extras)
            self.assertEqual([im.size for im in cutouts], [frame[:2] for frame in layout.DESK_EXTRAS])
            self.assertEqual(cutouts[1].getpixel((334, 327)), (90, 80, 50, 255))
            self.assertIsNone(cutouts[2].getbbox())
            with Image.open(io.BytesIO(updated[fitted])) as desk:
                self.assertEqual(desk.size, layout.DESK_WIDE)
                self.assertEqual(desk.mode, 'P')
                self.assertEqual(desk.convert('RGB').tobytes(), surface.tobytes())
            for res in layout.SETS:
                outline, = read_bank(updated[pathlib.Path('Graphics/Interface', res, 'StarOutline.spr')])
                self.assertEqual(outline[:2], layout.page_sprites(res)[1, 3][:2])
                shadow, = read_bank(updated[pathlib.Path('Graphics/Interface', res, 'JailShadow.spr')])
                self.assertEqual(shadow[:2], layout.page_sprites(res)[0, 28][:2])
                self.assertEqual(set(shadow[-1]), {72})
            details = updated[pathlib.Path('Graphics/Menu/Change Details.bmp')]
            for name in ('Change Details.bmp', *layout.NOTICES):
                rgb = updated[pathlib.Path('Graphics/Menu', name).with_suffix('.rgb')]
                self.assertEqual(rgb, bytes((78, 23, 42)) * (640 * 480))
            fallback = updated[pathlib.Path('Graphics/Menu/Load Game.bmp')]
            self.assertEqual(details[54:1078], fallback[54:1078])
            self.assertNotEqual(details[1078:], fallback[1078:])
            for name in layout.NOTICES:
                self.assertEqual(updated[pathlib.Path('Graphics', 'Menu', name)], details)
            generate()
            self.assertEqual(files(), before)
            self.assertEqual([path.read_bytes() for path in dialog], original_dialog)
            self.assertEqual([path.read_bytes() for path in city_fonts], original_fonts)
            Image.new('RGBA', (5, 5)).save(pngs / layout.MENU_MAIN_NAME)
            with self.assertRaisesRegex(ValueError, 'expected'):
                generate(pngs)

    def test_city_controls(self):
        try:
            import numpy  # noqa: F401
            import PIL  # noqa: F401
        except ImportError:
            self.skipTest('numpy and Pillow are required for the interface renderer')
        from ui_art import convert, layout, render
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            art.make(root)
            (root / 'city').mkdir()
            pictures = render.city.render()
            for name, im in pictures.items():
                im.save(root / name)
            convert.city_pieces(root, root, art.framed_bank)
            palette = (root / 'Graphics/game.pal').read_text().splitlines()[3:]
            ink, stock = (tuple(map(int, palette[i].split())) for i in (0x4C, 0xF5))
            self.assertGreater(min(stock) - max(ink), 140)
            normal, fill, hover = (tuple(map(int, palette[i].split())) for i in (0x88, 0xA8, 0xFB))
            self.assertGreater(min(fill) - max(normal), 110)
            self.assertGreater(min(hover) - max(normal), 145)
            target = tuple(map(int, palette[0xE3].split()))
            self.assertLess(max(target), 165)
            self.assertGreater(target[1] - target[0], 35)
            for other in (0xAE, 0xBC):
                self.assertNotEqual(palette[0xE3], palette[other])
            # The map layers: the picked target red, layer 2 orange, layer 0x1000 yellow, the selectable lots blue.
            red, orange, yellow = (tuple(map(int, palette[i].split())) for i in (0xBC, 0xB7, 0xD6))
            self.assertTrue(red[0] > 150 and red[0] - max(red[1:]) > 100, red)
            self.assertTrue(orange[0] > 180 and orange[0] > orange[1] > orange[2] + 40, orange)
            self.assertTrue(min(yellow[:2]) > 170 and min(yellow[:2]) - yellow[2] > 80, yellow)
            self.assertGreater(target[2], max(target[:2]))

            def bank(name):
                return convert.read_bank((root / name).read_bytes())

            icons = bank(layout.TOOLBAR)
            self.assertEqual(len(icons), 88)
            self.assertEqual([s[:2] for s, _ in icons[:4]], [(288, 24), (480, 24), (480, 24), (128, 24)])
            self.assertEqual(icons[8][0][:2], (32, 24))
            self.assertNotIn(0, icons[8][1])
            for i in (44, 78):  # disabled overprint cannot cover up the subject
                self.assertIn(0, icons[i][1])
                self.assertTrue(any(icons[i][1]))
            self.assertEqual(len({pixels for _, pixels in icons[9:19]}), 10)
            self.assertEqual(len({pixels for _, pixels in icons[20:30]}), 10)

            face, keys = bank(layout.DIAL), bank(layout.SWITCHES)
            self.assertEqual((len(face), len(keys)), (50, 10))
            for start, end in [(1, 26), (26, 31), (31, 43), (43, 48), (48, 50)]:
                self.assertEqual(len({pixels for _, pixels in face[start:end]}), end - start)
            self.assertEqual([s[:4] for s, _ in keys[:6]], [(19, 16, 3, 4)]*3 + [(20, 16, 47, 3)]*3)
            self.assertEqual(list(map(bool, keys[9][1])), list(map(bool, face[48][1])))
            self.assertEqual(len(bank(layout.LOG)), 14)
            for name, count, size in [(layout.TAGS, 16, (56, 32)), (layout.ARROWS, 6, (13, 16))]:
                frames = bank(name)
                self.assertEqual(len(frames), count)
                for spec, pixels in frames:
                    self.assertEqual(spec[:2], size)
                    self.assertEqual(len(pixels), size[0] * size[1])
                self.assertNotEqual(frames[0], frames[1])
            shop = bank(layout.SHOP)
            self.assertEqual(len(shop), 15)
            self.assertEqual(len({pixels for _, pixels in shop[:9]}), 9)
            for spec, pixels in shop[:9]:
                self.assertEqual(spec[:4], (26, 25, 0, 0))
                self.assertNotIn(0, pixels)
            self.assertEqual(shop[9][0][:2], (64, 64))
            self.assertEqual(shop[11][1], b''.join(shop[10][1][i:i+8] for i in range(0, 16*14, 16)))

    def test_interface_kit_draws_the_same_pixels_at_the_expected_sizes(self):
        try:
            import numpy  # noqa: F401
            from PIL import Image  # noqa: F401
        except ImportError:
            self.skipTest('numpy and Pillow are required for the interface renderer')
        import sys
        sys.path.insert(0, str(pathlib.Path(__file__).with_name('ui_art')))
        import render
        from ui_art import layout
        for res in layout.SETS:
            for make, key in ((lambda: render.tab_pressed(res, 2, 3), (2, 3)), (lambda: render.streets_button(res, False), (2, 123)),
                              (lambda: render.help_button(res, True), (2, 122))):
                first, second = make(), make()
                self.assertEqual(first.tobytes(), second.tobytes())
                self.assertEqual(first.size, layout.SPRITES[res][key][:2])
                alpha = set(first.getchannel('A').tobytes())
                self.assertLessEqual(alpha, {0, 255})
        # The compact selector's cell crosses the binding. Its paint must not.
        w, h = layout.SIZES['640', 16, 0][:2]
        strip = render.page_sprite('640', 16, 0, w, h).getchannel('A')
        self.assertIsNone(strip.crop((42, 0, w, h)).getbbox())
        self.assertEqual(strip.getpixel((21, h//2)), 255)
        for res in layout.SETS:
            # The stock overlays retain their original boxes but no longer
            # draw a separate slip between the balance and the note.
            for bank, slot in ((12, 0), (27, 19)):
                size = layout.SIZES[res, bank, slot][:2]
                overlay = render.page_sprite(res, bank, slot, *size)
                self.assertEqual(overlay.size, size)
                self.assertIsNone(overlay.getbbox())
            for index in (7, 8, 9, 12, 13, 14, 15):
                w, h = layout.page_sprites(res)[19, index][:2]
                a, b = (render.page_sprite(res, 19, index, w, h) for _ in range(2))
                self.assertEqual(a.size, (w, h))
                self.assertEqual(a.tobytes(), b.tobytes())
                self.assertLessEqual(set(a.getchannel('A').tobytes()), {0, 255})
        # the streets button's tower rises above its plate, leaving the corners clear
        tower = render.streets_button('800', False)
        self.assertEqual(tower.getpixel((0, 0))[3], 0)
        self.assertEqual(tower.getpixel((tower.width // 2, tower.height - 3))[3], 255)
        button = render.menu_button(0)
        self.assertEqual(button.size, layout.MENU_BUTTONS[0][:2])
        # one sprite of every recipe the catalog uses, in both sets: the exact size, a clean key, the same pixels twice
        import catalog
        seen = set()
        for res in layout.SETS:
            for (file, index), (w, h, _, _) in sorted(layout.page_sprites(res).items()):
                kind = catalog.entry(file, layout.index_800(res, file, index), w, h, res)[0]
                if (res, kind) in seen:
                    continue
                seen.add((res, kind))
                first, second = (render.page_sprite(res, file, index, w, h) for _ in range(2))
                self.assertEqual(first.tobytes(), second.tobytes(), (res, file, index))
                self.assertEqual(first.size, (w, h), (res, file, index))
                self.assertLessEqual(set(first.getchannel('A').tobytes()), {0, 255})
        if layout.flags_covered():
            for index, (w, h, _, _) in layout.flags().items():
                flag = render.flag_sprite(index, w, h)
                self.assertEqual(flag.size, (w, h))
                left, _, right, _ = flag.getchannel('A').getbbox()
                self.assertGreaterEqual(left if index % 2 else w-right, 5)

    def test_order_signs_and_filter_insets(self):
        from ui_art import insets, layout, render
        import verbs
        from PIL import Image
        keys = [v for _, _, group in verbs.STACKS for v in group] + list(verbs.LEGAL) + [36]
        self.assertEqual(len(set(keys)), 28)
        for res, first_disabled in (('640', 19), ('800', 18)):
            for offset, key in enumerate(verbs.LEGAL):
                index = layout.index_800(res, 9, first_disabled + offset)
                self.assertEqual(layout.catalog.L[9][index], ('tile', key, 'b'))
        for side in (32, 40):
            marks = {render.pieces.tile(side, side, 1, key).tobytes() for key in keys}
            self.assertEqual(len(marks), len(keys))
        with tempfile.TemporaryDirectory() as tmp:
            # A modular-only render supplies a front even without the assembled previews.
            Image.new('RGBA', (64, 64), (1, 2, 3, 255)).save(pathlib.Path(tmp) / 'shop.png')
            pictures = {layout.sprite_name(r, f, i): Image.new('RGBA', size[:2], 'white')
                        for (r, f, i), size in layout.SIZES.items() if f in (5, 26, 29)}
            insets.decorate(pictures, None, tmp)
            for r in layout.SETS:
                for index in (85, 86):  # unpressed strip and first pressed state
                    self.assertEqual(pictures[layout.sprite_name(r, 26, index)].getpixel((12, 12))[:3], (1, 2, 3))
                self.assertEqual(pictures[layout.sprite_name(r, 26, 244)].getpixel((12, 12))[:3], (255, 255, 255))

    def test_counts_keep_their_cells_and_stand_at_one_height(self):
        from ui_art import layout, render
        for res in layout.SETS:
            for bank, start in ((17, 1), (17, 16), (1, 43), (10, 6)):
                row, heights = set(), set()
                for i in range(start, start+10):
                    size = layout.SIZES[res, bank, i][:2]
                    glyph = render.page_sprite(res, bank, i, *size)
                    self.assertEqual(glyph.size, size)
                    self.assertEqual(set(glyph.getchannel('A').tobytes()), {0, 255})
                    self.assertGreater(len(set(glyph.convert('L').tobytes())), 3)
                    row.add(glyph.tobytes())
                    # Whatever the width of its cell, a 9 is as tall as an 8 and stands on the same line.
                    left, top, right, foot = glyph.getchannel('A').getbbox()
                    heights.add((size[1], foot-top))
                self.assertEqual(len(row), 10)
                self.assertEqual(len({tall for _, tall in heights}), 1, (res, bank, heights))

    def test_stance_boxes_are_even_round_their_keys(self):
        # Owner 2026-12-28: the boxes on the diplomacy card stood off centre.
        from ui_art import layout, render
        for res in layout.SETS:
            w, h = layout.SIZES[res, 25, 0][:2]
            page = render.page_sprite(res, 25, 0, w, h).convert('RGB')
            kw, kh = layout.SIZES[res, 24, 17][:2]
            lefts, top = layout.STANCE_KEYS[res]
            olive = lambda x, y: page.getpixel((x, y))[0]-page.getpixel((x, y))[2] > 45
            for left in lefts:
                x, y = left+kw//2, top+kh//2
                gaps = [next(n for n in range(12) if olive(*at(n))) for at in (
                    lambda n: (left-1-n, y), lambda n: (left+kw+n, y), lambda n: (x, top-1-n), lambda n: (x, top+kh+n))]
                self.assertEqual(gaps, [1]*4, (res, left))

    def test_round_keys_melt_into_what_they_lie_on(self):
        # Owner 2026-12-28: the round keys on the job card had torn edges.
        from ui_art import edges, layout
        # the see-through index is a loud colour, as in the book: none of it may show
        greys = [(255, 0, 255)] + [(v, v, v) for v in range(1, 256)]
        for index in (1, 6, 11):
            w, h = layout.SIZES['800', 7, index][:2]
            hard = bytes(40 if ((x+.5-w/2)/(w/2))**2+((y+.5-h/2)/(h/2))**2 <= 1 else 0 for y in range(h) for x in range(w))
            soft = edges.finish('800', 7, index, (w, h), hard, greys)
            card, cover = sum(edges.CARD)/3, edges.disc((w, h)).tobytes()
            partial = [(c/255, v) for c, v in zip(cover, soft) if 0 < c < 255]
            self.assertGreater(len(partial), 40)
            for c, v in partial:
                # Barely touched: bare card. Otherwise no further from the card's tone than its share of the darkest ink.
                self.assertEqual(v == 0, c < edges.FLOOR-.01, (index, c, v)) if abs(c-edges.FLOOR) > .01 else None
                if v:
                    self.assertLessEqual(card-v, c*card+2, (index, c, v))
            # The picture inside the rim keeps its own dots.
            middle = h//2*w
            self.assertEqual(soft[middle+8:middle+w-8], bytes([40])*(w-16))
        # A sprite that is not in the list, or is no disc, comes back as it went in.
        square = bytes([9])*(32*32)
        self.assertEqual(edges.finish('800', 7, 1, (32, 32), square, greys), square)
        self.assertEqual(edges.finish('800', 1, 2, (32, 32), square, greys), square)

    def test_the_dial_fills_inside_its_ring_only(self):
        # Owner 2026-12-28: the red of the meter showed outside the dark ring.
        from ui_art import edges, layout, render
        from PIL import Image
        for res in layout.SETS:
            for first in (30, 67):
                for step in (1, 7, 12):
                    index = first+step - (res == '640' and first == 67)
                    w, h = layout.SIZES[res, 1, index][:2]
                    page = render.page_sprite(res, 1, index, w, h)
                    l, t, r, b = page.getchannel('A').getbbox()
                    red = [(x, y) for x in range(l, r) for y in range(t, b) if page.getpixel((x, y))[3]
                           and page.getpixel((x, y))[0] > 150 and page.getpixel((x, y))[1] < 60]
                    self.assertGreaterEqual(len(red), 3)
                    far = max(((x+.5-(l+r)/2)**2+(y+.5-(t+b)/2)**2)**.5 for x, y in red)
                    self.assertLess(far, (r-l)/2-2, (res, index))

    def test_soft_edges_are_mixed_with_a_known_ground_only(self):
        from ui_art import edges
        from PIL import Image
        half = Image.new('RGBA', (3, 1), (0, 0, 0, 255))
        half.putpixel((1, 0), (0, 0, 0, 77))
        half.putpixel((2, 0), (0, 0, 0, 20))
        bare, laid = edges.key(half), edges.key(half, (200, 100, 50))
        self.assertEqual([bare.getpixel((x, 0))[3] for x in range(3)], [255, 0, 0])
        self.assertEqual([laid.getpixel((x, 0))[3] for x in range(3)], [255, 255, 0])
        self.assertEqual(laid.getpixel((1, 0))[:3], (140, 70, 35))

    def test_one_paperclip_everywhere(self):
        from unittest.mock import patch
        from ui_art import layout, render
        for bank, index in ((8, 2), (3, 2), (3, 3), (1, 2), (1, 19), (1, 20), (1, 28), (0, 5)):
            w, h = layout.SIZES['800', bank, index][:2]
            with patch.object(render.pieces, 'paperclip', wraps=render.pieces.paperclip) as clip:
                if (bank, index) == (1, 2):
                    render.fittings.skill_paper('800', 2)
                else:
                    render.page_sprite('800', bank, index, w, h)
            self.assertEqual(clip.call_count, 1, (bank, index))

    def test_order_counts_sit_in_the_middle_of_their_badge(self):
        # Owner 2026-12-28, twice: first the 10 stood to the right, then the 1 to the left. The outline and the weight
        # of the ink must balance round the middle at every size a count prints: the frames of both books, and the
        # smaller ones that independent mode cuts for its buttons.
        import numpy as np
        from ui_art import edges, layout
        sizes = {layout.SIZES[res, 7, 103][:2] for res in layout.SETS} | {(32, 32), (25, 25)}
        for w, h in sizes:
            y, x = np.mgrid[:h, :w]+.5
            face = np.hypot((x-w/2)/(w/2), (y-h/2)/(h/2)) < .74
            for n in range(1, 11):
                ink = np.clip((edges.badge(n, (w, h), edges.CARD)[0].min(2)-70)/150, 0, 1)*face

                def middle(line):
                    on = np.where(line > .05)[0]
                    return (on[0]+1-line[on[0]]+on[-1]+line[on[-1]])/2
                across = (middle(ink.max(0))+(ink*x).sum()/ink.sum())/2
                self.assertAlmostEqual(across, w/2, delta=.25, msg=(w, h, n))
                self.assertAlmostEqual(middle(ink.max(1)), h/2, delta=.05, msg=(w, h, n))
        # The packed frame prints the same badge, even when it arrives already shrunk.
        greys = [(255, 0, 255)] + [(v, v, v) for v in range(1, 256)]
        shrunk = bytes(9 if (x+.5-16)**2+(y+.5-16)**2 <= 256 else 0 for y in range(32) for x in range(32))
        printed = np.frombuffer(edges.finish('800', 7, 103, (32, 32), shrunk, greys), np.uint8).reshape(32, 32)
        self.assertGreater(printed[10:22, 15:17].min(), 200)

    def test_resource_vehicle_states_keep_the_drag_mask(self):
        from unittest.mock import patch
        from PIL import Image
        from ui_art import layout, render
        cars = {'showroom-' + model: Image.new('RGBA', (64, 32), colour)
                for model, colour in zip(('sedan', 'delivery', 'coupe'), ('red', 'blue', 'green'))}
        # The saloon seen from the side is for the lists only.
        views = {**cars, 'showroom-saloon': Image.new('RGBA', (64, 24), 'red')}
        with patch.object(render.enamel, 'ART', views):
            self.assertNotEqual(render.enamel.vehicle('sedan', 'lit', 90, 40).getbbox(), render.enamel.vehicle('coupe', 'lit', 90, 40).getbbox())
            self.assertEqual(render.enamel.vehicle('sedan', 'lit', 90, 40, market=True).getbbox(), render.enamel.vehicle('coupe', 'lit', 90, 40, market=True).getbbox())
        with patch.object(render.enamel, 'ART', cars):
            for res in layout.SETS:
                def picture(i):
                    return render.page_sprite(res, 16, i, *layout.page_sprites(res)[16, i][:2])
                for model in range(3):
                    for i in (49 + 2*model, 70 + 2*model):
                        dim, lit = picture(i), picture(i+1)
                        self.assertEqual(dim.getchannel('A').tobytes(), lit.getchannel('A').tobytes())
                        self.assertNotEqual(dim.tobytes(), lit.tobytes())
                        self.assertEqual(set(lit.getchannel('A').tobytes()), {0, 255})
                        self.assertEqual(lit.getpixel((0, 0))[3], 0)
                        self.assertGreater(lit.getpixel((lit.width//2, lit.height//2))[(0, 2, 1)[model]], 0)
                    for i in range(58 + model*3, 61 + model*3):
                        card = picture(i)
                        self.assertIsNotNone(card.getbbox())
                        self.assertEqual(card.getpixel((0, 0))[3], 0)
                        # Cut out along the car: white at rest, red when pressed, bare when it cannot be had.
                        rim = {c[:3] for _, c in card.getcolors(card.width*card.height) if c[3]}
                        state = (i - 58) % 3
                        self.assertEqual((255, 253, 244) in rim, state == 0)
                        self.assertEqual((238, 18, 8) in rim, state == 1)

    def test_showroom_rims_use_their_own_backings(self):
        from unittest.mock import patch
        from PIL import Image
        from ui_art import render

        studio = render.enamel
        car = Image.new('RGBA', (12, 8), 'black')
        with patch.object(studio, 'ART', {'showroom-sedan': car, 'showroom-badge': car}):
            row = studio.vehicle('sedan', 'lit', 15, 11)
            self.assertGreater(row.getpixel((0, 5))[0], row.getpixel((13, 5))[0])
            # Unlike a list sprite the badge must still blend into the live button face.
            badge = studio.motor_badge(12)
            self.assertTrue(any(0 < a < 255 for a in badge.getchannel('A').tobytes()))

    def test_showroom_transfer_keys(self):
        from unittest.mock import patch
        from PIL import Image
        from ui_art import layout, render
        art = {'showroom-badge': Image.new('RGBA', (64, 32), 'red')}
        for res in layout.SETS:
            def key(i):
                return render.page_sprite(res, 16, i, *layout.SIZES[res, 16, i][:2])
            for i in (2, 55, 56, 57, 67, 68, 69):
                painted = key(i)
                with patch.object(render.enamel, 'ART', art):
                    model = key(i)
                self.assertEqual(model.size, painted.size)
                self.assertEqual(model.getchannel('A').tobytes(), painted.getchannel('A').tobytes())
                self.assertEqual(model.getpixel((model.width//2, model.height//2)), (255, 0, 0, 255))

    def test_jail_overlay_and_stance_pointers(self):
        from PIL import Image
        from ui_art import layout, render

        with tempfile.TemporaryDirectory() as tmp:
            studio = pathlib.Path(tmp)
            for res in layout.SETS:
                def sprite(bank, index, source=None):
                    size = layout.page_sprites(res)[bank, index][:2]
                    return render.page_sprite(res, bank, index, *size, portraits=source)
                fallback = sprite(0, 28)
                self.assertEqual(fallback.getchannel('A').getextrema(), (0, 255))
                shade = render.card_art.shadow(fallback)
                self.assertEqual(shade.getextrema()[0], 0)
                self.assertTrue(0 < shade.getextrema()[1] < 128)
                self.assertEqual(fallback.getpixel((fallback.width//2, fallback.height//2))[3], 0)
                Image.new('RGBA', (240, 240)).save(studio / 'jail.png')
                self.assertIsNone(sprite(0, 28, studio).getbbox())
                markers = [sprite(24, i) for i in range(11, 17)]
                self.assertEqual(len({m.tobytes() for m in markers}), 6)
                self.assertTrue(all(set(m.getchannel('A').tobytes()) == {0, 255} for m in markers))
                # Markers draw last. Leave an open rectangle for all five
                # buttons, including the first compact face's extra offset.
                for i in range(17, 22):
                    w, h, dx, _ = layout.page_sprites(res)[24, i]
                    x = (5 if res == '640' else 7) + dx
                    for j, marker in enumerate(markers):
                        y = ((10 if res == '640' else 13) if j == 5
                             else (-13 if res == '640' else -19))
                        self.assertIsNone(marker.getchannel('A').crop((x, y, x+w, y+h)).getbbox())

    def test_skill_pictures(self):
        from ui_art import layout, render
        for res in layout.SETS:
            sizes = layout.page_sprites(res)
            rail = render.page_sprite(res, 2, 66, *sizes[2, 66][:2])
            faces = set()
            for index in range(11):
                w, h, dx, dy = sizes[2, 67+index]
                pressed = render.page_sprite(res, 2, 67+index, w, h)
                self.assertEqual(pressed.size, (w, h))
                # The selected frame has a two-pixel red rim around the same illustration.
                face = pressed.crop((2, 2, w-2, h-2))
                x, y = (27, 9+43*index) if res == '800' else (20, 9+34*index)
                normal = render.skills.tile(index, w-4)
                self.assertEqual(normal.getpixel((0,0))[3], 0)
                # The clipped corners show the rail or the selected rim beneath.
                for surface in (rail.crop((x,y,x+w-4,y+h-4)), face):
                    expected = surface.copy()
                    expected.alpha_composite(normal)
                    self.assertEqual(surface.tobytes(), expected.tobytes())
                self.assertGreater(pressed.getpixel((w//2,1))[0], 180)
                faces.add(face.tobytes())
            self.assertEqual(len(faces), 11)

    def test_graph_mount_surrounds_both_title_and_plot(self):
        from ui_art import layout, render
        for res in layout.SETS:
            w, h = layout.SIZES[res, 21, 0][:2]
            page = render.page_sprite(res, 21, 0, w, h)
            for fraction, row in ((.105, .04), (.062, .5)):
                x, y = round(w*fraction), round(h*row)
                for col in (x, w-1-x):
                    self.assertNotEqual(page.getpixel((col, y)), page.getpixel((w//2, y)))
            # The plot lies on pale fibrous paper with a soft fold down the middle, inside a darker mat.
            def tone(box):
                part = page.crop(tuple(round(v) for v in box)).convert('L')
                return sum(part.getdata())/(part.width*part.height)
            field, fold, mat = tone((w*.2, h*.3, w*.4, h*.6)), tone((w*.49, h*.3, w*.51, h*.6)), tone((w*.02, h*.3, w*.055, h*.6))
            self.assertGreater(field, 225)
            self.assertTrue(2 < field-fold < 20, (field, fold))
            self.assertGreater(field-mat, 20)

    def test_graph_pictures(self):
        from ui_art import layout, render
        for res in layout.SETS:
            def draw(i):
                w,h = layout.SIZES[res,20,i][:2]
                return render.page_sprite(res,20,i,w,h)
            faces = set()
            for first in range(0, 21, 3):
                up, down, blank = (draw(first+i) for i in range(3))
                w,h = up.size
                self.assertEqual(down.size, (w+4,h+4))
                self.assertEqual(blank.size, up.size)
                self.assertEqual(up.crop((4,4,w-4,h-4)).tobytes(), down.crop((6,6,w-2,h-2)).tobytes())
                self.assertNotEqual(up.tobytes(),blank.tobytes())
                faces.add(up.tobytes())
            self.assertEqual(len(faces), 7)
            self.assertIsNotNone(draw(21).getbbox())
            # the disabled Line Graph face: a blank tile, opaque like the original's, not a gap
            line_up, line_off = draw(21), draw(23)
            self.assertEqual(line_off.size, line_up.size)
            opaque = lambda im: sum(1 for a in im.getchannel('A').getdata() if a)
            self.assertEqual(opaque(line_off), opaque(draw(20)))  # the same blank tile as a category's third face
            self.assertGreater(opaque(line_off), 0.9 * w * h)
            self.assertNotEqual(line_off.tobytes(), line_up.tobytes())
            # The painted poster lettering starts below its paper margin.
            poster = draw(18)
            self.assertGreater(max(sum(poster.getpixel((x,y))[0] < 80 for x in range(3,w-3))
                                   for y in range(4, w//3)), 10)

    def test_resource_inserts(self):
        from ui_art import layout, render
        from PIL import Image
        from unittest.mock import patch
        import math
        # A completely square studio image exercises the worst possible corners.
        art = {key: Image.new('RGBA',(64,64),'black') for key in ('hat','car','pistol')}
        with patch.dict(render.enamel.ART, art):
            for res in layout.SETS:
                side = layout.SIZES[res,16,1][0]
                for i,name in enumerate(('bust_hat','car','pistol'),1):
                    for state in ('n','p'):
                        button = render.pieces.resource_button(side,name,state)
                        blank = render.pieces.resource_button(side,None,state)
                        self.assertNotEqual(button.tobytes(),blank.tobytes())
                        for y in range(side):
                            for x in range(side):
                                if math.hypot(x+.5-side/2,y+.5-side/2) > side*.4:
                                    self.assertEqual(button.getpixel((x,y)), blank.getpixel((x,y)))
                    for idx in (i,i+3):
                        w,h = layout.SIZES[res,16,idx][:2]
                        face = render.page_sprite(res,16,idx,w,h)
                        self.assertEqual(face.size, (w,h))
                        self.assertEqual(set(face.getchannel('A').tobytes()),{0,255})

    def test_illustrated_keys(self):
        from ui_art import layout, render
        for res in layout.SETS:
            def page(bank, index):
                return render.page_sprite(res,bank,index,*layout.SIZES[res,bank,index][:2])
            # The two slider grips are the effects burst and the music note, cut out to fill their own frames.
            grips = [page(22, i) for i in (44, 45)]
            self.assertNotEqual(*(im.tobytes() for im in grips))
            for im in grips:
                self.assertEqual(set(im.getchannel('A').tobytes()), {0, 255})
                bw, bh = im.crop(im.getbbox()).size
                self.assertGreaterEqual(bw * bh, im.width * im.height * .4)
            actions = [page(24,i) for i in range(17,22)]
            self.assertEqual(len({im.tobytes() for im in actions}),5)
            for im in [*actions,render.tab_pressed(res,0,4),render.menu_button(0)]:
                self.assertEqual(im.getpixel((0,0))[3],0)
                self.assertEqual(im.getpixel((im.width//2,im.height//2))[3],255)
            # The ribbons distinguish the listeners even with no selected highlight.
            rail = page(24, 0)
            pitch = round(rail.height / 5)
            for i, colour in enumerate(((229,34,25), (20,174,78), (38,108,226), (247,156,16))):
                for tile in (rail.crop((4, 3+i*pitch, rail.width, 2+(i+1)*pitch)), page(24, i+1)):
                    band = tile.crop((6, tile.height//4, tile.width-3, tile.height*4//9))
                    pixels = band.convert('RGB').getcolors(band.width*band.height)
                    self.assertGreater(sum(n for n, rgb in pixels
                                           if max(abs(a-b) for a,b in zip(rgb, colour)) < 65), 6)
            # All three informer slots use the neutral booth, not the unattached listener.
            self.assertEqual(page(24, 39).tobytes(), page(24, 41).tobytes())
            booth = page(24, 39)
            for x in (1, booth.width-2):
                self.assertEqual(booth.getpixel((x, booth.height//2))[:3], (205, 51, 36))
            self.assertNotEqual(page(24, 39).tobytes(), page(24, 5).tobytes())
            up, down = (render.streets_button(res,state) for state in (False,True))
            self.assertEqual(up.getchannel('A').tobytes(),down.getchannel('A').tobytes())
            self.assertNotEqual(up.tobytes(),down.tobytes())
            # the compact streets frame is the foot of the page's cell
            cell = page(18,27)
            self.assertEqual(up.tobytes(),cell.crop((0,cell.height-up.height,*cell.size)).tobytes())

    def test_ui_requires_the_mixed_edition(self):
        from unittest.mock import patch
        from PIL import Image
        from ui_art import render
        studio = render.mixed
        clip = Image.new('RGBA', (648, 660))
        clip.putpixel((3, 4), (20, 30, 40, 255))
        # Stand in for Blender, including the separate clip photograph.
        def photograph(command, check):
            self.assertTrue(check)
            folder = pathlib.Path(command[command.index('--') + 1])
            if command[-1] == 'tender':
                clip.save(folder / 'extension-tender.png')
            else:
                self.assertEqual(command[command.index('-P')+1].name, 'miniatures.py')
                (folder / 'mixed').mkdir()
                for group, (count, size) in studio.GROUPS.items():
                    for i in range(count):
                        Image.new('RGBA', size, (80, i, 70, 255)).save(folder / 'mixed' / f'{group}-{i}.png')

        with patch.object(studio, 'clip', None), patch.object(studio, 'masters', {}), \
                patch.object(studio, 'references', {}), patch.object(studio.subprocess, 'run', photograph):
            with patch.object(studio.subprocess, 'run', side_effect=FileNotFoundError):
                with self.assertRaisesRegex(FileNotFoundError, 'Blender'):
                    studio.prepare('missing', None)
            studio.prepare('blender', None)
            self.assertEqual(studio.clip.tobytes(), clip.tobytes())
            with patch.object(studio.subprocess, 'run') as run:
                studio.prepare('unused', clip)
                run.assert_not_called()
            for res in ('640', '800'):
                for bank, slot, number in ((13, 14, 5), (13, 15, 5), (7, 2, 31), (7, 7, 31),
                                           (7, 93, 33), (7, 94, 33)):
                    size = render.layout.page_sprites(res)[bank, slot][:2]
                    image = render.page_sprite(res, bank, slot, *size)
                    self.assertEqual(image.getpixel((size[0]//2, size[1]//2)), (80, number, 70, 255))
            del studio.masters['reports-0']
            with self.assertRaisesRegex(ValueError, 'Incomplete mixed studio'):
                studio.prepare('unused', clip)

    def test_mixed_tab_stock_and_masks(self):
        from PIL import Image
        from ui_art import convert, layout, render
        studio = render.mixed
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            path = root / 'mixed'
            path.mkdir()
            count, size = studio.GROUPS['tabs']
            for i in range(count):
                Image.new('RGBA', size, (45, 60+i, 80, 255)).save(path / f'tabs-{i}.png')
            try:
                studio.load(root)
                pictures = {}
                for r in layout.SETS:
                    for f in (0, 2):
                        for i in range(5):
                            name = layout.sprite_name(r, f, i)
                            fn, args = (render.tab_pressed, (r, f, i)) if i else (render.strip, (r, f))
                            pictures[name] = studio.draw(name, fn, *args)
                studio.save(root)
                samples = convert.mixed_stock(root, pictures)
                self.assertEqual(samples.keys(), pictures.keys())
                for key, old in samples.items():
                    self.assertNotEqual(pictures[key].tobytes(), old.tobytes())
                    self.assertEqual(pictures[key].getchannel('A').tobytes(), old.getchannel('A').tobytes())
                (path / 'tabs-1.png').unlink()
                with self.assertRaisesRegex(ValueError, 'Incomplete mixed'):
                    studio.load(root)
            finally:
                studio.load(None)
            studio.save(root)
            self.assertFalse(convert.mixed_stock(root, pictures))
            self.assertEqual(render.strip('640', 0).tobytes(), samples[layout.sprite_name('640', 0, 0)].tobytes())

    def test_illustrated_trio_keeps_both_rims_and_the_other_tabs(self):
        from PIL import Image, ImageChops
        from ui_art import layout, trio
        with self.assertRaisesRegex(ValueError, 'requires --ui-pngs'):
            art.make(None, illustrated_trio=True)
        master = trio.illustration()
        self.assertEqual(master.tobytes(), trio.illustration().tobytes())
        colours = [(i, i, i) for i in range(256)]
        # Frame 0 includes all four resting tabs. Frame 1 is the selected overlay.
        for res, boxes in [('800', [(4, 6, 82, 46), (4, 6, 82, 46)]),
                           ('640', [(4, 8, 63, 36), (4, 6, 63, 34)])]:
            for frame, box in enumerate(boxes):
                size = layout.SPRITES[res][0, frame][:2]
                old = Image.new('L', size, 1)
                old.putpixel((15, 15), 0)  # A hole in a custom kit must stay transparent.
                raw = trio.stamp(master, res, frame, old.tobytes(), colours)
                new = Image.frombytes('L', size, raw)
                self.assertEqual(ImageChops.difference(old, new).getbbox(), box)
                self.assertEqual(new.getpixel((15, 15)), 0)
                self.assertEqual(raw.count(0), 1)
                self.assertGreater(len(set(raw)), 32)

    def test_help_mark_keeps_the_click_box_and_keys_out_the_plate(self):
        from ui_art import digitized, layout, render
        inks = [(v, v, v) for v in range(256)]
        for res, box in [('800', (52, 47, 0, 0)), ('640', (42, 45, -1, 0))]:
            w, h = box[:2]
            brightness = []
            for frame in (121, 122):
                self.assertEqual(layout.SPRITES[res][2, frame], box)
                mark = render.help_button(res, frame == 122)
                self.assertEqual(mark.size, (w, h))
                pixels = digitized.help_mark(mark, inks, 'medium')
                self.assertEqual(bytes(bool(v) for v in pixels), mark.getchannel('A').point(bool).tobytes())
                left, top, right, bottom = mark.getbbox()
                self.assertGreater(left, w//6)
                self.assertLess(right, w - w//6)
                self.assertGreater(top, 0)
                self.assertLessEqual(bottom, h - (7 if res == '640' else 1))
                # A clear row separates the round stop from the hook.
                self.assertTrue(any(not any(pixels[y*w:(y+1)*w]) for y in range(top, bottom)))
                brightness.append(sum(pixels) / (len(pixels) - pixels.count(0)))
            self.assertGreater(brightness[1], brightness[0] + 15)

    def test_digitized_print_suppresses_grain_before_screening(self):
        from PIL import Image, ImageChops, ImageStat
        from ui_art import digitized
        # Alternating light/dark flecks across a broad sweep of grey.
        image = Image.new('L', (78, 42))
        image.putdata([x*3 + 20*((x+y) % 2) for y in range(42) for x in range(78)])
        inks = [(v, v, v) for v in range(256)]
        for strength in art.DIGITIZED:
            photo = digitized.print_photo(image, image.size, inks, strength)
            self.assertEqual(photo.tobytes(), digitized.print_photo(image, image.size, inks, strength).tobytes())
            grain = ImageChops.difference(photo, ImageChops.offset(photo, 0, 1))
            self.assertLess(ImageStat.Stat(grain).mean[0], 12)
            low, high = photo.getextrema()
            self.assertGreater(high-low, 200)

    def test_digitized_tabs_reduce_the_paintings_inside_both_rims(self):
        from PIL import Image, ImageChops, ImageDraw
        from ui_art import digitized, layout, trio
        with self.assertRaisesRegex(ValueError, 'requires --ui-pngs'):
            art.make(None, digitized_tabs='medium')
        with self.assertRaisesRegex(ValueError, 'only one'):
            art.make(None, ui_pngs='unused', pixel_tabs=True, digitized_tabs='medium')
        self.assertEqual(tuple(digitized.PRESETS), art.DIGITIZED)
        inks = [(v, v, v) for v in range(256)]
        # The selected master is a smooth ramp; the kit underneath is solid.
        master = Image.linear_gradient('L').rotate(90).resize((512, 256)).convert('RGB')
        for res in layout.SETS:
            for file in (0, 2):
                tabs = {(file, tab): master for tab in range(1, 5)}
                for frame in [0, 1, 2, 3, 4] + ([121, 122] if file else []):
                    size = layout.SPRITES[res][file, frame][:2]
                    kit = Image.new('RGB', size, 'white')
                    old = Image.new('L', size, 1)
                    ImageDraw.Draw(old).line((0, 0, *size), 0)
                    for strength, cap in zip(art.DIGITIZED, (48, 40, 32)):
                        raw = digitized.stamp(kit, res, file, frame, old.tobytes(), inks, tabs, strength)
                        new = Image.frombytes('L', size, raw)
                        self.assertEqual(old.point(bool).tobytes(), new.point(bool).tobytes())
                        diff = ImageChops.difference(old, new)
                        for tab in ([frame] if frame else range(1, 5)):
                            if tab >= 121:
                                box = (5, 3, 46, 44) if res == '800' else (4, 3, 38, 37)
                            else:
                                box = trio.tab_box(res, frame, tab=tab, file=file)
                            used = set(new.crop(box).tobytes()) - {0}
                            self.assertLessEqual(len(used), cap)
                            if tab < 121:
                                self.assertGreater(len(used), 10)
                            else:
                                self.assertGreater(min(used), 245)
                            diff.paste(0, box)
                        self.assertIsNone(diff.getbbox())

    def test_pixel_tabs_keep_rims_keys_and_a_small_palette(self):
        from PIL import Image, ImageChops, ImageDraw
        from ui_art import layout, pixel_tabs, trio
        with self.assertRaisesRegex(ValueError, 'ui-pngs'):
            art.make(None, pixel_tabs=True)
        colours = [(0, 0, 0)] + [tuple(bytes.fromhex(ink)) for ink in pixel_tabs.INKS]
        for res in layout.SETS:
            for bank in (0, 2):
                for frame in [0, 1, 2, 3, 4] + ([121, 122] if bank else []):
                    size = layout.SPRITES[res][bank, frame][:2]
                    source = Image.new('L', size, 200)
                    ImageDraw.Draw(source).line((0, 0, *size), 0)
                    raw = pixel_tabs.stamp(res, bank, frame, source.tobytes(), colours)
                    final = Image.frombytes('L', size, raw)
                    self.assertEqual(source.point(bool).tobytes(), final.point(bool).tobytes())
                    diff = ImageChops.difference(source, final)
                    for tab in ([frame] if frame else range(1, 5)):
                        if tab >= 121:
                            box = (5,3,46,44) if res == '800' else (4,3,38,37)
                        else:
                            box = trio.tab_box(res, frame, tab=tab, file=bank)
                        inks = set(final.crop(box).tobytes()) - {0}
                        self.assertGreaterEqual(len(inks), 4)
                        self.assertTrue(inks <= set(range(1, 25)))
                        diff.paste(0, box)
                    self.assertIsNone(diff.getbbox())

    def test_opus_tabs_need_a_whole_sitting_and_keep_the_rims(self):
        from PIL import Image, ImageChops, ImageDraw
        from ui_art import layout, tab_sitting, trio
        from ui_art.tab_frames import MASTERS, UNIT
        with self.assertRaisesRegex(ValueError, 'requires --ui-pngs'):
            art.make(None, opus_tabs='unused')
        for other in ({'pixel_tabs': True}, {'digitized_tabs': 'medium'}):
            with self.assertRaisesRegex(ValueError, 'only one'):
                art.make(None, ui_pngs='unused', opus_tabs='unused', **other)
        with tempfile.TemporaryDirectory() as tmp:
            folder = pathlib.Path(tmp)
            for name, size in MASTERS.items():
                w, h = (v*UNIT for v in size)
                ramp = Image.linear_gradient('L').resize((w, h))
                image = Image.merge('RGBA', (ramp, ramp, ramp, Image.new('L', (w, h), 255)))
                if name.startswith('help-'):
                    image.putalpha(0)
                    ImageDraw.Draw(image).ellipse((w//4, h//4, w//2, h//2), '#fff0b8')
                image.save(folder/f'{name}.png')
            shots = tab_sitting.load(folder)
            colours = [(v, v, v) for v in range(256)]
            for res in layout.SETS:
                for bank in (0, 2):
                    for frame in range(5):
                        size = layout.SPRITES[res][bank, frame][:2]
                        old = Image.new('L', size, 200)
                        ImageDraw.Draw(old).line((0, 0, *size), 0)
                        new = Image.frombytes('L', size, tab_sitting.stamp(shots, res, bank, frame, old.tobytes(), colours))
                        self.assertEqual(old.point(bool).tobytes(), new.point(bool).tobytes())
                        diff = ImageChops.difference(old, new)
                        for tab in ([frame] if frame else range(1, 5)):
                            box = trio.tab_box(res, frame, tab=tab, file=bank)
                            self.assertGreater(len(set(new.crop(box).tobytes())), 10)
                            diff.paste(0, box)
                        self.assertIsNone(diff.getbbox())
                size = layout.SPRITES[res][2, 121][:2]
                raw = bytes([9])*(size[0]*size[1])
                for frame in (121, 122):
                    mark = tab_sitting.stamp(shots, res, 2, frame, raw, colours)
                    self.assertEqual(len(mark), len(raw))
                    self.assertGreater(mark.count(0), len(raw)//2)
                    self.assertLess(mark.count(0), len(raw))
                self.assertEqual(tab_sitting.stamp(shots, res, 2, 30, raw, colours), raw)
            (folder/'tab-city-small.png').unlink()
            with self.assertRaisesRegex(ValueError, 'missing tab render'):
                tab_sitting.load(folder)

    def test_news_page_is_typeset_the_same_every_time(self):
        import numpy as np
        from ui_art import news_page
        photo = np.tile(np.linspace(.1, .9, 64), (60, 1))
        for small in (False, True):
            page = news_page.front(36.5, 46, photo, small)
            self.assertEqual(page.shape, (46*news_page.SCALE, round(36.5*news_page.SCALE), 3))
            self.assertTrue(np.array_equal(page, news_page.front(36.5, 46, photo, small)))
            self.assertTrue(0 <= page.min() and page.max() <= 1)
            red, _, blue = page.reshape(-1, 3).mean(0)
            self.assertGreater(red, blue)                # aged stock, not white
        inside = news_page.inside(33, 44, 3, False)
        lines = inside[12*news_page.SCALE:40*news_page.SCALE].mean((1, 2))
        self.assertGreater(lines.max()-lines.min(), .15)  # separate lines of type, not a grey field

    def test_opus_print_keeps_signal_inks_out_of_flesh(self):
        from PIL import Image
        from ui_art import tab_sitting
        colours = [(255, 0, 255)] + [(0, 0, 0)]*255
        colours[7], colours[9], colours[10] = (247, 156, 16), (196, 146, 114), (217, 180, 131)
        flesh = tab_sitting.etch(Image.new('RGB', (8, 8), (228, 160, 96)), colours)
        self.assertTrue(set(flesh) <= {9, 10})
        self.assertEqual(set(tab_sitting.etch(Image.new('RGB', (4, 4), (240, 160, 30)), colours)), {7})

    def test_tailored_trio_crops_share_one_drawing(self):
        from ui_art import tailors
        with self.assertRaisesRegex(ValueError, 'requires --ui-pngs'):
            art.make(None, tailored_trio='B')
        with self.assertRaisesRegex(ValueError, 'choose only one trio'):
            art.make(None, tailored_trio='A', illustrated_trio=True)
        whole = tailors.illustration()
        self.assertEqual(whole.size, (1450, 1090))
        for crop in ('A', 'B', 'C'):
            x, y, w, h = tailors.CROPS[crop]
            image = tailors.illustration(crop)
            self.assertEqual(image.size, (w, h))
            self.assertAlmostEqual(w / h, 78 / 42, places=2)
            # C extends the brushed paper beyond both edges of the portrait.
            left, right = max(x, 0), min(x+w, whole.width)
            self.assertEqual(image.crop((left-x, 0, right-x, h)).tobytes(),
                             whole.crop((left, y, right, y+h)).tobytes())

    def test_tailored_accountant_is_independent_of_the_first_tab(self):
        from ui_art import accountant
        with self.assertRaisesRegex(ValueError, 'requires --ui-pngs'):
            art.make(None, tailored_accountant='B')
        self.check_tailored_tab(accountant, 2, {
            '800': [(90, 6, 167, 46), (4, 6, 81, 46)],
            '640': [(72, 8, 132, 36), (4, 6, 64, 34)],
        })

    def test_tailored_counsel_keeps_the_adjacent_tabs(self):
        from ui_art import counsel, scales
        with self.assertRaisesRegex(ValueError, 'requires --ui-pngs'):
            art.make(None, tailored_counsel='A')
        # In the compact strip this tab starts one pixel left of its slot.
        for artist in (counsel, scales):
            self.check_tailored_tab(artist, 3, {
                '800': [(175, 6, 251, 46), (4, 6, 80, 46)],
                '640': [(139, 8, 198, 36), (4, 6, 63, 34)],
            })

    def test_tailored_rivals_keeps_the_adjacent_tabs(self):
        from ui_art import rivals, truce
        with self.assertRaisesRegex(ValueError, 'requires --ui-pngs'):
            art.make(None, tailored_rivals='A')
        for artist in (rivals, truce):
            self.check_tailored_tab(artist, 4, {
                '800': [(259, 6, 336, 46), (4, 6, 81, 46)],
                '640': [(207, 8, 267, 36), (4, 6, 64, 34)],
            })

    def test_newspaper_uses_the_right_strip_only(self):
        from unittest.mock import patch
        from PIL import Image
        from ui_art import extra
        with self.assertRaisesRegex(ValueError, 'requires --ui-pngs'):
            art.make(None, tailored_newspaper='A')
        with patch.dict('os.environ', NEWS_FONT=''), patch.object(extra.Path, 'home', return_value=extra.Path('no-home')):
            with self.assertRaisesRegex(ValueError, 'NEWS_FONT'):
                extra.headline()
        # The organiser's numeral font must not silently replace the headline.
        with patch.dict('os.environ', NEWS_FONT='unused'), patch.object(extra.ImageFont, 'truetype') as load:
            load.return_value.getname.return_value = ('Courier Prime', 'Regular')
            with self.assertRaisesRegex(ValueError, 'Alfa Slab One'):
                extra.headline()
        # Check the real layout without requiring an external build font.
        with patch.object(extra, 'headline', return_value=Image.new('L', (926, 186), 255)):
            self.check_tailored_tab(extra, 1, {
                '800': [(4, 6, 80, 46), (4, 6, 80, 46)],
                '640': [(4, 8, 63, 36), (4, 6, 63, 34)],
            }, file=2)

    def test_statistics_keeps_the_newspaper_and_map(self):
        from ui_art import stats
        with self.assertRaisesRegex(ValueError, 'requires --ui-pngs'):
            art.make(None, tailored_stats='A')
        # Both selected sprites start a pixel to the left of the tab slot.
        self.check_tailored_tab(stats, 2, {
            '800': [(89, 6, 166, 46), (4, 6, 81, 46)],
            '640': [(71, 8, 130, 36), (4, 6, 63, 34)],
        }, file=2)

    def test_map_tab_recolours_only_the_existing_drawing(self):
        from PIL import Image, ImageChops
        from ui_art import convert, layout
        with self.assertRaisesRegex(ValueError, 'requires --ui-pngs'):
            art.make(None, tailored_map=True)
        # Key, charcoal, putty, grey-green, park, unchanged rim and neighbours.
        inks = [convert.BOOK_KEY, (45, 40, 35), (165, 155, 139), (130, 140, 134), (80, 108, 66)]
        inks += [(250, 240, 228)] * (256-len(inks))
        for res, boxes in [('800', [(174, 6, 251, 46), (4, 6, 81, 46)]),
                           ('640', [(140, 8, 199, 36), (4, 6, 63, 34)])]:
            for frame, box in zip((0, 3), boxes):
                size = layout.SPRITES[res][2, frame][:2]
                picture = Image.new('RGBA', size, (135, 143, 150, 255))
                old = Image.new('L', size, 5)
                x, y = box[0]+5, box[1]+5
                old.putpixel((x, y), 0)
                for dx, rgb in enumerate(((48, 46, 40), (92, 141, 166), (80, 108, 66)), 1):
                    picture.putpixel((x+dx, y), (*rgb, 255))
                raw = convert.map_tab(picture, res, frame, old.tobytes(), inks)
                new = Image.frombytes('L', size, raw)
                self.assertEqual(ImageChops.difference(old, new).getbbox(), box)
                self.assertEqual(new.crop((x, y, x+5, y+1)).tobytes(), bytes([0, 1, 3, 4, 2]))
                self.assertEqual(raw.count(0), 1)

    def test_options_keeps_the_other_right_tabs_and_help(self):
        from ui_art import strongbox
        with self.assertRaisesRegex(ValueError, 'requires --ui-pngs'):
            art.make(None, tailored_options='A')
        self.check_tailored_tab(strongbox, 4, {
            '800': [(259, 6, 336, 46), (4, 6, 81, 46)],
            '640': [(208, 8, 267, 37), (4, 6, 63, 35)],
        }, file=2)

    def check_tailored_tab(self, artist, tab, windows, *, file=0):
        from PIL import Image, ImageChops
        from ui_art import layout, trio
        whole = artist.illustration()
        self.assertEqual(whole.size, (1450, 1090))
        colours = [(i, i, i) for i in range(256)]
        for crop in artist.CROPS:
            drawing = artist.illustration(crop)
            x, y, w, h = artist.CROPS[crop]
            self.assertEqual(drawing.size, (w, h))
            x0, y0, x1, y1 = windows['800'][1]
            # The selected window is the resting one (77 x 40 at 800): both print
            # the crop a few per cent flatter than it was drawn.
            self.assertLess(abs(w/h / ((x1-x0)/(y1-y0)) - 1), .05)
            left, right = max(0, x), min(x+w, whole.width)
            self.assertEqual(drawing.crop((left-x, 0, right-x, h)), whole.crop((left, y, right, y+h)))
            for res, boxes in windows.items():
                for frame, box in zip((0, tab), boxes):
                    size = layout.SPRITES[res][file, frame][:2]
                    old = Image.new('L', size, 1)
                    hole = box[0]+10, box[1]+10
                    old.putpixel(hole, 0)
                    raw = trio.stamp(drawing, res, frame, old.tobytes(), colours, tab=tab, file=file)
                    new = Image.frombytes('L', size, raw)
                    self.assertEqual(ImageChops.difference(old, new).getbbox(), box)
                    self.assertEqual(new.getpixel(hole), 0)
                    self.assertEqual(raw.count(0), 1)

    def test_painted_trio_requires_its_own_transparent_plate(self):
        from unittest.mock import patch
        from PIL import Image
        from ui_art import oils
        with self.assertRaisesRegex(ValueError, 'requires --ui-pngs'):
            art.make(None, painted_trio='unused')
        with self.assertRaisesRegex(ValueError, 'choose only one trio'):
            art.make(None, illustrated_trio=True, painted_trio='unused')
        with tempfile.TemporaryDirectory() as tmp:
            path = pathlib.Path(tmp) / 'sitters.png'
            plate = Image.new('RGBA', (312, 168), 'white')
            plate.paste((0, 0, 0, 0), (0, 0, 156, 168))
            plate.save(path)
            with self.assertRaisesRegex(ValueError, 'expected transparent sitters'):
                oils.finish(path)
            # Exercise the full brush pass on a smaller synthetic sitting.
            with patch.object(oils, 'SIZE', plate.size):
                image = oils.finish(path)
                self.assertEqual(image.mode, 'RGB')
                self.assertEqual(image.tobytes(), oils.finish(path).tobytes())
                # Check the vignette after reduction: even the warmest patch
                # of wall should stay well below the lit shirt on the right.
                thumb = image.resize((78, 42), Image.Resampling.LANCZOS)
                red, green, blue = thumb.getpixel((30, 21))
                self.assertGreater(red, green)
                self.assertGreater(green, blue)
                light = thumb.convert('L')
                self.assertLess(light.getpixel((2, 2)), light.getpixel((30, 21)))
                self.assertLess(2 * light.getpixel((30, 21)), light.getpixel((60, 21)))
                Image.new('RGBA', plate.size, 'white').save(path)
                with self.assertRaisesRegex(ValueError, 'expected transparent sitters'):
                    oils.finish(path)

    def test_illustrated_keys_keep_one_outline_and_their_seats(self):
        from PIL import Image
        from ui_art import key_print as keys, layout
        colours = [(255, 0, 255)] + [(v, v, v) for v in range(255)]
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(keys.load(tmp), {})
            model = Image.new('RGBA', (keys.SIDE,)*2)
            model.paste('black', (110, 110, 320, 320))
            with self.assertRaises(ValueError):
                keys.save(tmp, {'key-boot-large': model})
            keys.save(tmp, {'key-'+name: model for name in keys.MASTERS})
            shots = keys.load(tmp)
            keys.save(tmp, {})
            self.assertEqual(keys.load(tmp), {})  # no stale plate on an old-studio rebuild
        for res in layout.SETS:
            touched = {}
            for (bank, frame), (w, h, _, _) in layout.page_sprites(res).items():
                seat = keys.seat(res, bank, frame)
                if not seat:
                    continue
                name, rect, state = seat
                touched[bank, frame] = name
                self.assertEqual(state, (frame-6) % 3 if bank == 0 else 0)
                base = Image.new('L', (w, h), 1)
                base.putpixel((0, 0), 0)
                result = keys.stamp(shots, res, bank, frame, (w, h), base.tobytes(), colours)
                printed = Image.frombytes('L', (w, h), result)
                if bank == 0:
                    # A staff key brings its own outline: cut corners, the whole seat, nothing beside it.
                    self.assertEqual(printed.getbbox(), rect)
                    self.assertEqual(printed.getpixel(rect[:2]), 0)
                    self.assertTrue(printed.getpixel(((rect[0]+rect[2])//2, rect[1])))
                    outline = printed.point(lambda v: 255 if v else 0).tobytes()
                    if state == 1:      # pressed: a new rim round the same picture
                        self.assertEqual(outline, rest[0])
                        inner = rect[0]+5, rect[1]+5, rect[2]-5, rect[3]-5  # past the cut corners
                        self.assertEqual(printed.crop(inner).tobytes(), rest[1].crop(inner).tobytes())
                        self.assertNotEqual(printed.tobytes(), rest[1].tobytes())
                    rest = outline, printed
                    continue
                self.assertGreater(printed.crop(rect).getextrema()[1], 1)
                self.assertGreater(printed.crop(rect).getextrema()[0], 0)
                printed.paste(1, rect)
                self.assertEqual(printed.tobytes(), base.tobytes())
            expected = {(4, 0): 'plus', (4, 2): 'plus'}
            for first, count, name in ((6, 3, 'boot'), (9, 3, 'fallen'), (12, 3, 'crew'),
                                       (15, 3, 'ladder'), (18, 3, 'pay')):
                expected.update({(0, first+i): name for i in range(count)})
            self.assertEqual(touched, expected)
            self.assertEqual(keys.seat(res, 4, 0)[1], (6, 48, 31, 73) if res == '800' else (4, 39, 26, 61))

    def test_order_miniatures_keep_every_socket_and_spare_the_skill_keys(self):
        from PIL import Image
        from ui_art import layout, order_plan as plan, order_print as orders
        painted = Image.new('RGBA', (plan.SIDE,)*2, '#2f62ae')
        painted.paste('#c8281a', (140, 140, 292, 292))
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(orders.load(tmp), {})
            with self.assertRaises(ValueError):
                orders.save(tmp, {'order-ship-large': painted})
            orders.save(tmp, {f'order-{name}-{cut}': painted for name, cut in plan.MASTERS})
            shots = orders.load(tmp)
            orders.save(tmp, {})
            self.assertEqual(orders.load(tmp), {})  # an older studio leaves no stale sheet
        self.assertEqual(set(shots), set(plan.MASTERS))
        # Creams one level apart make room for the missing blue and red; text inks stay.
        book = [(255, 0, 255)] + [(150+i//3, 150+(i+1)//3, 150+(i+2)//3) for i in range(255)]
        keep = {0, 8, 21, 255}
        spare = set(range(256)) - keep
        self.assertEqual(orders.inks({}, book, spare, keep), (book, book, bytes(range(256))))
        rich, _, moved = orders.inks(shots, book, spare, keep)
        self.assertEqual(moved[0], 0)
        for i in range(256):
            if i in keep:
                self.assertEqual((moved[i], rich[i]), (i, book[i]))
            self.assertEqual(rich[moved[i]], book[moved[i]])
            self.assertLessEqual(max(abs(a-b) for a, b in zip(book[i], rich[moved[i]])), 3)
        self.assertTrue(any(b > r+60 for r, g, b in rich[1:]))
        for res in layout.SETS:
            seats = orders.seats(res)
            self.assertFalse(any((2, i) in seats for i in range(66, 78)))  # the team's skill rail
            self.assertFalse(any((0, i) in seats for i in range(6, 21)))   # the approved keys
            self.assertEqual((7, 25) in seats, res == '640')
            prints = {}
            for (bank, frame), wells in seats.items():
                w, h = layout.SIZES[res, bank, frame][:2]
                if h > 100 and frame not in (28, 0):
                    continue
                base = bytearray(b'\x08'*(w*h))
                base[0] = 0
                result = orders.stamp(shots, res, bank, frame, bytes(base), rich)
                self.assertEqual([i for i, v in enumerate(result) if not v], [0])
                page = Image.frombytes('L', (w, h), result)
                for name, rect, state, circular in wells:
                    self.assertTrue(0 <= rect[0] < rect[2] <= w and 0 <= rect[1] < rect[3] <= h)
                    cut = page.crop(rect).tobytes()
                    # A round one is printed square here; edges.finish gives it its disc and rim.
                    self.assertGreater(len(set(cut) | {8}), 1 if circular else 2)
                    self.assertNotEqual(set(cut), {8})
                    if bank in (2, 11):
                        self.assertEqual(prints.setdefault(name, cut), cut)  # one print per order, wherever it hangs
                    page.paste(8, rect)
                self.assertEqual(page.tobytes(), bytes(base))

    def test_attribute_and_order_inks_never_share_a_slot(self):
        from PIL import Image
        from ui_art import convert, order_plan as plan, order_print as orders
        book = [convert.BOOK_KEY] + [(130+i//3, 130+(i+1)//3, 130+(i+2)//3) for i in range(255)]
        fixed = {0: book[0], **{i: book[i] for i in convert.BOOK_FIXED}}
        scene = Image.new('RGBA', (30, 30), (30, 190, 40))
        scene.paste((250, 220, 60), (0, 0, 30, 15))
        painted = Image.new('RGBA', (plan.SIDE,)*2, (47, 98, 174))
        painted.paste((200, 40, 26), (140, 140, 292, 292))
        shots = {key: painted for key in plan.MASTERS}
        middle, twins = convert.attribute_inks(book, [scene], fixed, count=2)
        final, own, moved = orders.inks(shots, middle, convert.SPARE - fixed.keys(), fixed, twins)
        attribute, order = ({i for i in range(256) if table[i] != i} for table in (twins, moved))
        self.assertEqual((len(attribute), len(order)), (2, 32))
        self.assertFalse(attribute & order)
        self.assertTrue(attribute | order <= convert.SPARE - fixed.keys())
        for i in range(256):
            if i not in attribute | order:
                self.assertEqual(final[i], book[i])  # text and fixed slots included
        # The attribute scene keeps its two inks through the second table.
        rail = convert.indexed(scene, middle, True).translate(moved)
        self.assertEqual(set(rail), attribute)
        self.assertEqual({final[i] for i in rail}, {(30, 190, 40), (250, 220, 60)})
        # An order prints with its own blue and red, and never with an attribute ink.
        w, h = 44, 44
        key = orders.stamp(shots, '800', 2, 98, bytes([8])*w*h, own)
        self.assertFalse(set(key) & attribute)
        self.assertTrue(set(key) & order)
        self.assertLess(min(sum(abs(a-b) for a, b in zip(final[i], (47, 98, 174))) for i in set(key)), 20)
        self.assertTrue(all(final[i] == own[i] for i in set(key)))
        # Any other picture moves once, by a few levels, and out of every freed slot.
        ordinary = twins.translate(moved)
        self.assertFalse(set(ordinary) & (attribute | order))
        for i in range(256):
            self.assertLessEqual(max(abs(a-b) for a, b in zip(book[i], final[ordinary[i]])), 4)

    def test_later_scenes_keep_every_socket_and_their_own_inks(self):
        from PIL import Image
        from ui_art import convert, key_print, layout, order_plan, order_print, scene_plan, scene_print
        painted = Image.new('RGBA', (scene_plan.SIDE,)*2, (166, 209, 206))
        painted.paste((190, 91, 54), (140, 140, 292, 292))
        blue = Image.new('RGBA', (scene_plan.SIDE,)*2, (47, 98, 174))
        masters = {f'scene-{name}-{cut}': painted if s.SIDE == scene_plan.SIDE else painted.resize((s.SIDE,)*2)
                   for s in scene_plan.SITTINGS for name, cut in s.MASTERS}
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(scene_print.load(tmp), {})
            with self.assertRaises(ValueError):
                scene_print.save(tmp, dict(list(masters.items())[:1]))
            scene_print.save(tmp, masters)
            shots = scene_print.load(tmp)
            scene_print.save(tmp, {})
            self.assertEqual(scene_print.load(tmp), {})
        self.assertEqual(len(shots), len(masters))
        subjects = [name for s in scene_plan.SITTINGS for name in s.SUBJECTS]
        self.assertEqual(len(subjects), len(set(subjects)))
        # Three sets of inks, one after the other, never in the same slot.
        book = [convert.BOOK_KEY] + [(130+i//3, 130+(i+1)//3, 130+(i+2)//3) for i in range(255)]
        fixed = {0: book[0], **{i: book[i] for i in convert.BOOK_FIXED}}
        spare = convert.SPARE - fixed.keys()
        green = Image.new('RGBA', (30, 30), (30, 190, 40))
        first, twins = convert.attribute_inks(book, [green], fixed, count=2)
        second, _, moved = order_print.inks({k: blue for k in order_plan.MASTERS}, first, spare, fixed, twins)
        so_far = twins.translate(moved)
        final, last = scene_print.inks(shots, second, spare, fixed, so_far)
        sets = [{i for i in range(256) if table[i] != i} for table in (twins, moved, last)]
        self.assertTrue(all(sets))
        self.assertEqual(len(set.union(*sets)), sum(map(len, sets)))
        self.assertTrue(set.union(*sets) <= spare)
        for i in sets[0] | sets[1]:
            self.assertEqual(final[i], second[i])
        self.assertFalse(set(so_far.translate(last)) & set.union(*sets))
        self.assertEqual(scene_print.inks({}, second, spare, fixed, so_far), (second, bytes(range(256))))
        for res in layout.SETS:
            seats = scene_print.seats(res)
            # Gang, pointer and rim use the same record order; the last
            # choice is neutral. Disabled partners keep their slashed tile.
            for i, colour in enumerate(('red', 'green', 'blue', 'gold', 'white')):
                self.assertEqual(seats[24, 22+2*i][0][0], f'men_{colour}:{colour}')
                self.assertNotIn((24, 23+2*i), seats)
            # Both states of the map switch have one full image in the
            # well, including the bottom of the old crew tile.
            _, (x, y, right, bottom), _, _ = seats[24, 32][0]
            _, (a, b, end, foot), _, _ = seats[24, 33][0]
            self.assertEqual((right-x, bottom-y), (end-a, foot-b))
            self.assertEqual((x, y), (22, 54) if res == '800' else (18, 43))
            self.assertFalse(seats.keys() & order_print.seats(res).keys())
            self.assertFalse(any((2, i) in seats for i in range(66, 78)))  # the skill keys
            self.assertFalse(any(key_print.seat(res, *address) for address in seats if address[0] == 0))
            for (bank, frame), wells in seats.items():
                w, h = layout.SIZES[res, bank, frame][:2]
                if w*h > 12000 and (bank, frame) != (0, 82):
                    continue
                base = bytearray(b'\x08'*(w*h))
                base[0] = 0
                result = scene_print.stamp(shots, res, bank, frame, bytes(base), final)
                self.assertEqual([i for i, v in enumerate(result) if not v], [0])
                page = Image.frombytes('L', (w, h), result)
                edge = scene_print.bare_edge(bank, frame)
                for name, rect, state, circular in wells:
                    rect = rect[0]-edge, rect[1]-edge, rect[2]+edge, rect[3]+edge
                    self.assertTrue(0 <= rect[0] < rect[2] <= w and 0 <= rect[1] < rect[3] <= h, (bank, frame))
                    self.assertGreater(len(set(page.crop(rect).tobytes())), 1)
                    page.paste(8, rect)
                page.putpixel((0, 0), 0)
                self.assertEqual(page.tobytes(), bytes(base))
            # Tabs of every shape and the rails without keys are among them.
            self.assertEqual({w[3] for ws in seats.values() for w in ws}, {False, True, 'lip', 'booth', 'face', 'medal'})
            self.assertTrue(any(scene_print.bare_edge(*address) for address in seats))
            # Nothing of the square tile under a lieutenant's tab shows round the new picture.
            for frame in (30, *range(63, 71)):
                w, h = layout.SIZES[res, 0, frame][:2]
                bare = Image.new('L', (w, h), 8)
                tiled = bare.copy()
                for _, (x0, y0, x1, y1), _, _ in seats[0, frame]:
                    tiled.paste(9, (x0-1, y0-2, x0+18, (y0+y1)//2))
                pages = [scene_print.stamp(shots, res, 0, frame, im.tobytes(), final) for im in (bare, tiled)]
                self.assertEqual(*pages, (res, frame))
            # The final stock sitting replaces both the preliminary ink and its mask.
            for frame in scene_plan.STOCK.stock:
                self.assertNotIn((16, frame), seats)
                w, h = layout.SIZES[res, 16, frame][:2]
                base = bytes(0 if (x+y) % 5 == 0 or x == 0 else 8 for y in range(h) for x in range(w))
                result = scene_print.stamp(shots, res, 16, frame, base, final)
                self.assertEqual(result, scene_print.stamp(shots, res, 16, frame, bytes(w*h), final))
                self.assertTrue(any(result))
                self.assertIn(0, result)

    def test_stock_edges_and_market_spacing(self):
        from itertools import combinations
        from PIL import Image, ImageDraw
        from ui_art import layout, scene_plan, scene_print

        # A sloping edge with fractional coverage. Colour under transparent
        # pixels must never bleed into a highlight, even after rotation.
        alpha = Image.new('L', (320, 96))
        ImageDraw.Draw(alpha).polygon([(0, 12), (300, 0), (319, 95), (30, 72)], 255)
        alpha = alpha.resize((160, 48), Image.Resampling.LANCZOS)
        pictures = []
        for hidden in ('magenta', 'lime'):
            master = Image.new('RGBA', alpha.size, hidden)
            master.paste('#684632', mask=alpha.point(lambda a: 255 if a else 0))
            master.putalpha(alpha)
            pictures.append(dict.fromkeys(scene_plan.STOCK.MASTERS, master))
        for res in layout.SETS:
            bounds = {}
            for frame, spec in scene_plan.STOCK.stock.items():
                size = layout.SIZES[res, 16, frame][:2]
                a, b = [scene_print.stock(shots, *spec, size) for shots in pictures]
                self.assertEqual(a.tobytes(), b.tobytes(), (res, frame))
                self.assertEqual(set(a.getchannel('A').tobytes()), {0, 255}, (res, frame))
                bounds[frame] = a.getbbox()
            # Compare every pair of visible boxes, including pressed and
            # disabled variants anchored at the resting button origin.
            for sheet, faces in layout.MARKET_FACES.items():
                boxes = []
                for (cx, cy), first in zip(layout.MARKET[sheet][res][1], faces, strict=True):
                    self.assertEqual(bounds[first], bounds[first+1], (res, first))
                    w, h, dx, dy = layout.SIZES[res, 16, first]
                    for frame in range(first, first+3):
                        _, _, x, y = layout.SIZES[res, 16, frame]
                        left, top, right, bottom = bounds[frame]
                        x, y = x + cx - w//2 - dx, y + cy - h//2 - dy
                        boxes.append((first, frame, x+left, y+top, x+right, y+bottom))
                for (i, f, l, t, r, b), (j, g, u, v, x, y) in combinations(boxes, 2):
                    if i != j:
                        self.assertTrue(r < u or x < l or b < v or y < t, (res, f, g))

    def test_street_keys_keep_their_outline_and_palette(self):
        from PIL import Image
        from ui_art import layout, scene_plan, scene_print
        side = scene_plan.STREET.SIDE
        master = Image.new('RGBA', (side, side), (180, 60, 40))
        master.paste((40, 90, 170), (120, 120, 300, 300))
        places = {**scene_plan.STREET.street, **scene_plan.MENU.street}
        names = {scene_print.base_of(key[0]) for keys in places.values() for key in keys}
        self.assertLessEqual({*scene_plan.STREET.SUBJECTS, *scene_plan.MENU.SUBJECTS}, names)
        shots = {(name, cut): master for s in scene_plan.SITTINGS for name, cut in s.MASTERS if name in names}
        self.assertEqual({name for name, _ in shots}, names)
        colours = [(255, 0, 255)] + [(i, (i*7) % 256, 255-i) for i in range(1, 256)]
        sizes = {scene_print.BANKS.get(bank): specs for bank, specs in layout.CITY.items()}
        sizes.update(prompts=[scene_plan.prompt_size(i) for i in range(16)], menu=layout.MENU_BUTTONS, flags=layout.flags())
        self.assertEqual({at[1] for at in places if at[0] == 'flags'}, set(layout.flags()))
        for (bank, frame), keys in places.items():
            w, h = sizes[bank][frame][:2]
            base = bytes(0 if x == 0 and y in (0, h-1) else 8 for y in range(h) for x in range(w))
            result = scene_print.stamp_street(shots, bank, frame, (w, h), base, colours)
            self.assertEqual(bytes(map(bool, result)), bytes(map(bool, base)))
            page = Image.frombytes('L', (w, h), result)
            for name, box, state, form in keys:
                self.assertTrue(0 <= box[0] < box[2] <= w and 0 <= box[1] < box[3] <= h, (bank, frame))
                self.assertGreater(len(set(page.crop(box).tobytes())), 1, (bank, frame))
                page.paste(8, box)
            # Nothing outside the keys, and nothing at all without the studio's pictures.
            self.assertLessEqual(set(page.tobytes()), {0, 8})
            self.assertEqual(scene_print.stamp_street({}, bank, frame, (w, h), base, colours), base)
        self.assertEqual(scene_print.stamp_street(shots, 'icons', 8, (32, 24), bytes(768), colours), bytes(768))

    def test_mixed_button_inks_stop_at_the_socket(self):
        from unittest.mock import patch
        from PIL import Image
        from ui_art import convert, render
        studio = render.mixed
        colours = [(255, 0, 255)] + [(i, i, i) for i in range(255)]
        old = Image.new('RGBA', (24, 20))
        old.paste((84, 84, 84, 255), (3, 3, 21, 17))
        with patch.dict(studio.masters, {f'controls-{i}': Image.new('RGB', (40, 40), 'white')
                                         for i in (0, 22, 23, 24)}):
            for key in ('boot', 'pistol', 'check'):
                for state in ('n', 'p', 'b'):
                    new = studio.control(key, old, state, key == 'check')
                    raw = convert.print_insert(new, colours, old)
                    self.assertEqual(bytes(bool(v) for v in raw), bytes(bool(a) for a in old.getchannel('A').tobytes()))
                    self.assertNotEqual(raw, convert.indexed(old, colours, True))

    def test_card_privacy_and_weekly_use_different_faces(self):
        from unittest.mock import patch
        from PIL import Image
        from ui_art import render
        # Zone 189: help 314 is privacy, 320 is weekly repeat. Use contrasting
        # masters so a swapped assignment is visible even after fading.
        masters = {f'controls-{n}': Image.new('RGB', (40, 40), colour)
                   for n, colour in ((0, 'gray'), (31, 'black'), (33, 'white'))}
        with patch.dict(render.mixed.masters, masters, clear=True):
            for res in ('800', '640'):
                def centre(index):
                    w, h = render.layout.page_sprites(res)[7, index][:2]
                    image = render.page_sprite(res, 7, index, w, h)
                    return image.getpixel((w//2, h//2))[0]
                for privacy, weekly in ((2, 93), (7, 94), (12, 95)):
                    self.assertLess(centre(privacy), centre(weekly))

    def test_mixed_sort_and_listener_states(self):
        from unittest.mock import patch
        from PIL import Image
        from ui_art import render
        art = {f'{key}-{i}': Image.new('RGB', (46, 46), (45+i*12, 80, 20))
               for key, n in (('profiles', 12), ('attributes', 11)) for i in range(n)}
        with patch.dict(render.mixed.masters, art):
            for side in (32, 40):
                for i in range(11):
                    normal = render.skills.tile(i, side)
                    down = render.skills.tile(i, side+4, pressed=True)
                    self.assertEqual(normal.getpixel((8, 8)), down.getpixel((10, 10)))
                    self.assertEqual(normal.getpixel((8, 8))[0], 45+i*12)
            for slot in range(6):
                states = [render.paintings.profile(44, 64, slot, down, disabled)
                          for down, disabled in ((False, False), (True, False), (False, True))]
                self.assertEqual(len({tile.getpixel((18, 28)) for tile in states}), 3)

    def test_attribute_scenes_leave_the_shared_emblems_alone(self):
        from unittest.mock import patch
        from PIL import Image
        from ui_art import render
        # Crew, cash and iron also mark map layers and the listening keys.
        # A rating scene there would name the wrong thing.
        art = {f'attributes-{i}': Image.new('RGB', (40, 40), 'red') for i in range(11)}
        art.update({f'marks-{i}': Image.new('RGB', (40, 40), 'blue') for i in range(3)})
        with patch.dict(render.mixed.masters, art, clear=True):
            for name in ('hat', 'dollar', 'pistol'):
                self.assertEqual(render.city.street_mark(name, 24).getpixel((10, 10))[:3], (0, 0, 255))
            self.assertEqual(render.paintings.key('crew', 40, 40).getpixel((20, 20))[:3], (0, 0, 255))
            for i in range(11):
                self.assertEqual(render.skills.tile(i, 40).getpixel((20, 20))[:3], (255, 0, 0))

    def test_attribute_inks_use_twin_slots(self):
        from PIL import Image
        from ui_art import convert
        colours = [convert.BOOK_KEY] + [(i, i, i) for i in range(255)]
        scene = Image.new('RGBA', (30, 30), (30, 190, 40))
        scene.paste((250, 220, 60), (0, 0, 30, 15))
        fixed = {0: colours[0], 91: colours[91]}
        full, twins = convert.attribute_inks(colours, [scene], fixed, count=2)
        moved = [i for i in range(256) if twins[i] != i]
        self.assertEqual(len(moved), 2)
        self.assertTrue(set(moved) <= convert.SPARE - fixed.keys())
        # 0x629CF0: text records name these slots. 16 is the white card title.
        named = set(convert.BOOK_FIXED) | {0, 2, 5, 6, 7, 16, 102, 124, 204, 245, 252}
        self.assertFalse(convert.SPARE & named)
        self.assertEqual({full[i] for i in moved}, {(30, 190, 40), (250, 220, 60)})
        for i in range(256):
            # The other pictures move by a level, never into a new ink.
            self.assertNotIn(twins[i], moved)
            self.assertLessEqual(max(abs(a-b) for a, b in zip(colours[i], full[twins[i]])), 2)
        self.assertEqual(convert.attribute_inks(colours, [], fixed), (colours, bytes(range(256))))

    def test_corner_office_keys_out_the_plate_in_both_banks(self):
        from unittest.mock import patch
        from PIL import Image
        from ui_art import layout, render
        art = {'insert-corner_office': Image.new('RGBA', (90, 120), 'brown'),
               'insert-corner_lit': Image.new('RGBA', (90, 120), 'gold')}
        with patch.dict(render.enamel.ART, art):
            for res in layout.SETS:
                frames = []
                for state in (0, 1):
                    key = render.streets_button(res, state)
                    size = layout.page_sprites(res)[18, 27+state][:2]
                    self.assertEqual(key.size, layout.SPRITES[res][2, 123+state][:2])
                    # the compact frame is the foot of the page's cell, with nothing printed above it
                    page = render.page_sprite(res, 18, 27+state, *size)
                    foot = size[1] - key.height
                    self.assertEqual(key.tobytes(), page.crop((0, foot, *size)).tobytes())
                    self.assertIsNone(page.crop((0, 0, size[0], foot)).getbbox() if foot else None)
                    self.assertEqual(key.getpixel((0, key.height//2))[3], 0)
                    frames.append(key)
                self.assertEqual(frames[0].getbbox(), frames[1].getbbox())
                self.assertNotEqual(frames[0].tobytes(), frames[1].tobytes())

    def test_mixed_daybreak_and_street_marks(self):
        from unittest.mock import patch
        from PIL import Image
        from ui_art import render
        studio = render.mixed
        art = {f'{key}-{i}': Image.new('RGB', (40, 40), (120, 75, 50))
               for key, n in (('actions', 8), ('avenue', 9)) for i in range(n)}
        with patch.dict(studio.masters, art), patch.dict(studio.references, {}, clear=True):
            for r in ('640', '800'):
                for pressed in (True, False):
                    studio.draw(r, render.streets_button, r, pressed)
            self.assertEqual(len(studio.references), 2)
            new = studio.street_set(lambda: {'street': render.city.key('streets')})
            self.assertNotEqual(new['street'].tobytes(), studio.references['street'].tobytes())

    def test_mixed_report_and_tender_masks(self):
        from unittest.mock import patch
        from PIL import Image
        from ui_art import layout, render
        studio = render.mixed
        art = {f'{key}-{i}': Image.new('RGB', (40, 40), (200, 55+i, 11))
               for key, n in (('reports', 8), ('tender', 7)) for i in range(n)}
        with patch.dict(studio.masters, art), patch.dict(studio.references, {}, clear=True):
            for r in layout.SETS:
                # Even a complete sitting with the old slip must leave both
                # overlays empty and out of the mixed palette references.
                for bank, slot in ((12, 0), (27, 19)):
                    name = layout.sprite_name(r, bank, slot)
                    size = layout.page_sprites(r)[bank, slot][:2]
                    overlay = studio.draw(name, render.page_sprite, r, bank, slot, *size)
                    self.assertIsNone(overlay.getbbox())
                    self.assertNotIn(name, studio.references)
                for bank, start, n in ((0, 31, 4), (1, 5, 11), (12, 1, 11),
                                       (27, 1, 4), (27, 5, 11), (27, 20, 11),
                                       (20, 12, 2), (20, 18, 2), (20, 30, 2)):
                    for slot in range(start, start+n):
                        name = layout.sprite_name(r, bank, slot)
                        size = layout.page_sprites(r)[bank, slot][:2]
                        tile = studio.draw(name, render.page_sprite, r, bank, slot, *size)
                        old = studio.references[name]
                        self.assertEqual(tile.getchannel('A').tobytes(), old.getchannel('A').tobytes())
                        self.assertNotEqual(tile.tobytes(), old.tobytes())

    def test_painted_book_inserts(self):
        from ui_art import layout, render
        for res in layout.SETS:
            for file in (0, 2):
                rail = render.strip(res, file)
                for i in range(4):
                    w, h, dx, _ = layout.SPRITES[res][file, i+1]
                    x = layout.TAB_X[res][i]+dx+4
                    y = layout.TAB_Y[res]+6
                    for pressed in (False, True):
                        art = render.paintings.cell('tabs', res, file*2+i+8*pressed)
                        if pressed:
                            # The selected tile covers the resting one: the same inset, its cell's middle.
                            selected = render.tab_pressed(res, file, i+1)
                            cut = selected.crop((4, 6, w-4, h-3))
                            art = art.crop((1, 3, art.width-1, art.height))
                            self.assertEqual(selected.getchannel('A').getbbox(), (1, 3, w-1, h))
                        else:
                            cut = rail.crop((x, y, x+w-8, y+h-9))
                        self.assertEqual(art.tobytes(), cut.tobytes())
            # Every disabled variant must fit, including the short second selected tab.
            for i in (*range(1,11), *range(35,63)):
                w, h = layout.SIZES[res,24,i][:2]
                tile = render.page_sprite(res,24,i,w,h)
                self.assertEqual(tile.size, (w,h))
                self.assertEqual(tile.getpixel((0,0))[3], 0)
            for i, index in ((247, 'members'), (248, 'members-in'), (250, 'members-off')):
                w,h = layout.SIZES[res,26,i][:2]
                tile = render.page_sprite(res,26,i,w,h)
                art = render.paintings.cell('keys', res, render.paintings.KEYS.index(index))
                x,y = (w-art.width)//2, (h-art.height)//2
                if i == 247:
                    a,b,n = render.catalog.sockets(w,h,26247,2)[0]
                    x,y = a+(n-art.width)//2, b+(n-art.height)//2
                # The diagonal frame meets the four extreme corner pixels.
                cut = tile.crop((x+1, y, x+art.width-1, y+art.height))
                self.assertEqual(cut.tobytes(), art.crop((1, 0, art.width-1, art.height)).tobytes())

    def test_court_navigation(self):
        from ui_art import layout, render
        for res in layout.SETS:
            for slot in (24, 25, 26, 27, 31, 32, 33, 34, 35, 36, 43, 44):
                size = layout.page_sprites(res)[9, slot][:2]
                key = render.page_sprite(res, 9, slot, *size)
                self.assertEqual(key.size, size)
                self.assertEqual(key.getbbox() is None, slot in (33, 36, 43, 44))

    def test_ballot_ink(self):
        from ui_art import layout, render
        for res in layout.SETS:
            for i in range(6, 17):
                size = layout.page_sprites(res)[10, i][:2]
                digit = render.page_sprite(res, 10, i, *size)
                _, top, _, bottom = digit.getbbox()
                self.assertGreaterEqual(min(top, size[1]-bottom), 2)

    def test_studio_money_clip(self):
        from unittest.mock import patch
        from PIL import Image
        from ui_art import layout, render
        # An asymmetric studio stand-in detects a rotated or cropped fold.
        wad = Image.new('RGBA', (648, 660))
        wad.paste('green', (80, 32, 568, 626))
        wad.paste('red', (80, 32, 568, 104))
        wad.paste('blue', (12, 280, 636, 420))
        art = {'extension-tender': wad}
        for res in layout.SETS:
            for bank, slot in ((0, 97), (27, 0), (0, 31), (1, 8), (12, 0), (27, 19), (27, 30)):
                size = layout.SIZES[res, bank, slot][:2]
                painted = render.page_sprite(res, bank, slot, *size)
                with patch.object(render.enamel, 'ART', art):
                    frame = render.page_sprite(res, bank, slot, *size)
                self.assertEqual(frame.size, size)
                if (bank, slot) in ((0, 97), (27, 0)):
                    x, h = frame.width//2, frame.height
                    self.assertEqual(frame.getpixel((x, h//10)), (255, 0, 0, 255))
                    self.assertEqual(frame.getpixel((x, h//2)), (0, 0, 255, 255))
                    self.assertEqual(frame.getpixel((x, 9*h//10)), (0, 128, 0, 255))
                    self.assertEqual(frame.getpixel((1, h//10))[3], 0)
                    # The balance must sit directly on this same green face.
                    self.assertEqual(frame.getpixel((x, 3*h//4)), (0, 128, 0, 255))
                elif (bank, slot) in ((12, 0), (27, 19)):
                    self.assertIsNone(frame.getbbox())
                else:
                    self.assertEqual(frame.tobytes(), painted.tobytes())

    def test_market_catalogue_prints_a_photograph_under_every_item(self):
        from ui_art import layout, render

        for res in layout.SETS:
            for sheet in (0, 13):
                w, h = layout.SIZES[res, 17, sheet][:2]
                page = render.page_sprite(res, 17, sheet, w, h).convert('RGBA')
                _, centres = layout.MARKET[sheet][res]
                for (cx, cy), face in zip(centres, layout.MARKET_FACES[sheet], strict=True):
                    fw, fh = layout.SIZES[res, 16, face][:2]
                    # The photograph's warm studio tones, not the grey newsprint, all round the item's face.
                    for x, y in ((cx, cy), (cx-fw//2+2, cy-fh//2+2), (cx+fw//2-2, cy+fh//2-2)):
                        r, g, b, a = page.getpixel((x, y))
                        self.assertEqual(a, 255, (res, sheet, x, y))
                        self.assertGreaterEqual(r-b, 20, (res, sheet, x, y, (r, g, b)))

    def test_market_bar_matches_the_notes_not_the_knobs(self):
        from PIL import Image, ImageDraw
        from ui_art import convert, layout, render

        for res in layout.SETS:
            arch = render.page_sprite(res, 1, 27, *layout.SIZES[res, 1, 27][:2])
            w, h = layout.SIZES[res, 0, 97][:2]
            roll = Image.new('RGBA', (w, h))
            d = ImageDraw.Draw(roll)
            d.rectangle((9, 4, w-8, h-4), 'white')
            d.rectangle((0, h//2, w-1, h//2+3), 'grey')
            spec, bar = convert.dealer_bar(roll, arch)
            left, _, right, _ = bar.getchannel('A').point(lambda a: 255 if a >= 128 else 0).getbbox()
            self.assertEqual((spec[2]+left, spec[2]+right), (9, w-7))
            self.assertEqual(bar.height, arch.height)

    def test_independent_tab_gutters(self):
        from ui_art import registration, render, layout
        for res in layout.SETS:
            for bank in (0, 2):
                rail = render.strip(res, bank).getchannel("A")
                result = registration.fit_tabs(rail, res)
                self.assertEqual(result.tobytes(), registration.fit_tabs(result, res).tobytes())
                for x, y, w, h in registration.tab_cells(res):
                    left, _, right, _ = result.crop((x, y, x+w, y+h)).getbbox()
                    self.assertEqual((left, right), (1, w-1))

    def test_money_clip_layers(self):
        from PIL import ImageChops, ImageStat
        from ui_art import layout, render

        for res in layout.SETS:
            def frame(bank, slot):
                size = layout.page_sprites(res)[bank, slot][:2]
                im = render.page_sprite(res, bank, slot, *size)
                self.assertEqual(im.size, size)
                self.assertTrue(im.getbbox())
                self.assertEqual(set(im.getchannel('A').tobytes()), {0, 255})
                return im

            back = frame(1, 27)
            self.assertEqual(back.getpixel((0, 0))[3], 0)
            self.assertEqual(back.getpixel((back.width//2, 3))[3], 255)
            # Window records have a separate compact set even with the large book.
            for bank, start, printed in ((1, 5, True), (12, 1, False), (27, 5, True), (27, 20, False)):
                row = [frame(bank, start+i) for i in range(11)]
                self.assertEqual(len({im.tobytes() for im in row}), 11)
                heights = [im.getbbox()[3] - im.getbbox()[1] for im in row[:10]]
                self.assertLessEqual(max(heights) - min(heights), 1, (res, bank, heights))
                for im in row:
                    ink = [rgb[:3] for n, rgb in im.getcolors(1024) if rgb[3]]
                    # A hard alpha key with intermediate shades along the
                    # strokes, not a binary staircase or a black bevel.
                    self.assertGreater(len(ink), 4)
                    if printed:
                        self.assertTrue(any(r > 230 and g > 210 and b > 155 for r, g, b in ink))
                        self.assertTrue(any(145 < r < 218 for r, g, b in ink))
                        self.assertTrue(all(r > 128 and r > g > b for r, g, b in ink))
                    else:
                        self.assertTrue(any(g < 65 for r, g, b in ink))
                        self.assertTrue(any(90 < g < 185 for r, g, b in ink))
                        self.assertTrue(all(r > g and r > b for r, g, b in ink))
            for bank, panel, first in ((0, 97, 31), (27, 0, 1)):
                roll = frame(bank, panel)
                self.assertGreater(min(roll.getpixel((roll.width//2, roll.height*3//4))[:3]), 155)
                for slot in (first, first+2):
                    up, pressed = frame(bank, slot), frame(bank, slot+1)
                    self.assertNotEqual(up.tobytes(), pressed.tobytes())
                    self.assertEqual(up.getbbox(), pressed.getbbox())
                    left, top, right, bottom = up.getbbox()
                    self.assertLessEqual(abs(left+right-up.width), 2)
                    self.assertLessEqual(abs(top+bottom-up.height), 2)
                    # Check the painted rim against the plain brass end it
                    # covers. The arrow changes, but the rim must not jump.
                    x = 0 if slot == first else roll.width-up.width
                    y = round(roll.height * .53) - up.height//2
                    end = roll.crop((x, y, x+up.width, y+up.height))
                    delta = ImageChops.difference(end, up)
                    mean = ImageStat.Stat(delta, up.getchannel('A')).mean
                    self.assertLess(sum(mean[:3])/3, 25)
            if res == '800':
                for i in range(31):
                    small = render.page_sprite('640', 27, i, *layout.SIZES['640', 27, i][:2])
                    large = render.page_sprite('800', 27, i, *layout.SIZES['800', 27, i][:2])
                    self.assertEqual(large.tobytes(), small.tobytes())

    def test_offer_and_page_states(self):
        from ui_art import layout, render
        for res in layout.SETS:
            def face(f, i):
                return render.page_sprite(res, f, i, *layout.page_sprites(res)[f, i][:2])
            live = [face(24, i).tobytes() for i in range(22, 32, 2)]
            self.assertEqual(len(set(live)), 5)
            for i in range(23, 32, 2):
                self.assertNotIn(face(24, i).tobytes(), live)
            for i in (21, 24):
                self.assertIsNone(face(18, i+2).getbbox())
                self.assertNotEqual(face(18, i).tobytes(), face(18, i+1).tobytes())

    def test_squad_paper_clearance(self):
        from ui_art import layout, render
        for res, clearance in (('800', 12), ('640', 10)):
            size = layout.page_sprites(res)[1, 2][:2]
            panel = render.page_sprite(res, 1, 2, *size)
            self.assertEqual(panel.size, size)
            self.assertGreater(panel.getbbox()[1], clearance)
            self.assertLess(panel.getbbox()[1], clearance + 4)
            # The first name and nickname straddle the generic card rule.
            size = layout.page_sprites(res)[1, 54][:2]
            names = render.page_sprite(res, 1, 54, *size)
            plain = render.pieces.card(*size, 1054, header=False)
            self.assertEqual(names.tobytes(), plain.tobytes())

    def test_office_controls(self):
        from ui_art import layout, render
        for res in layout.SETS:
            def sprite(bank, slot):
                w, h = layout.page_sprites(res)[bank, slot][:2]
                image = render.page_sprite(res, bank, slot, w, h)
                self.assertEqual(image.size, (w, h))
                return image

            # The market mark doesn't fill the click rectangle. Both directions
            # to the market have a visible pressed state.
            for first in (76, 78):
                up, down = sprite(16, first), sprite(16, first+1)
                self.assertNotEqual(up.tobytes(), down.tobytes())
                for face in (up, down):
                    x, y, right, bottom = face.getbbox()
                    self.assertGreater(min(x, y, face.width-right, face.height-bottom), 0)
                    self.assertLess(bottom-y, face.height/2)
            # Status progresses clockwise from an empty bezel to full red glass.
            levels = []
            for slot in range(30, 43):
                dial = sprite(1, slot)
                levels.append(sum(count for count, (r, g, b, a) in dial.getcolors(dial.width*dial.height)
                                  if a and r > 2*g))
            self.assertTrue(all(a < b for a, b in zip(levels, levels[1:])))
            # The face of the tax switch agrees with the key printed on the rail.
            compact = res == '640'
            side = 28 if compact else 36
            up = render.pieces.tile(side, side, 13003, 'dollar')
            down = sprite(13, 5)
            dx, dy = (down.width-side)//2, (down.height-side)//2
            box = (4, 4, side-4, side-4)
            self.assertEqual(up.crop(box).tobytes(),
                             down.crop((dx+4, dy+4, dx+side-4, dy+side-4)).tobytes())

    def test_tax_ruling(self):
        from ui_art import layout, render
        for res in layout.SETS:
            w, h = layout.page_sprites(res)[14, 0][:2]
            inset = render.page_sprite(res, 14, 0, w, h).convert('L')
            # Seven dividers and the bottom edge. The last band ends at the paper edge.
            for x in (w//4, w*3//4):
                rules = [y for y in range(1, h)
                         if inset.getpixel((x, y-1)) - inset.getpixel((x, y)) > 30]
                self.assertEqual(len(rules), 8)
                self.assertEqual(rules[-1], h-1)
                self.assertEqual(len({b-a for a, b in zip(rules, rules[1:-1])}), 1)
            w, h = layout.page_sprites(res)[14, 2][:2]
            backing = render.page_sprite(res, 14, 2, w, h)
            self.assertGreater(backing.getpixel((w-4, h-4))[0], 160)

    def test_side_tabs_leave_the_binding_visible_between_seats(self):
        from ui_art import layout, render
        for res in layout.SETS:
            for bank, frame, count in ((0, 30, 8), (24, 0, 5)):
                size = layout.SIZES[res, bank, frame][:2]
                alpha = render.page_sprite(res, bank, frame, *size).getchannel('A')
                for x, y, w, h in layout.side_slots(*size, count):
                    self.assertEqual(alpha.getpixel((x+w//2, y+h//2)), 255)
                    self.assertIsNone(alpha.crop((0, y-1, size[0], y)).getbbox())

    def test_ring_relief_meets_at_the_gutter_without_changing_the_page_keys(self):
        from PIL import Image, ImageChops
        from ui_art import layout, render
        for res in layout.SETS:
            k, g = layout.SCALE[res], layout.GUTTER[res]
            pair = render.ring_pair(k)
            w, h = pair.width//2, pair.height//2
            # The hole must stay visible between the wire and the lower cut edge.
            centre = -6 if res == '800' else 0
            for dx in (centre-23, centre+23):
                for dy in (-7, 7):
                    x = round(w + dx*k - .5)
                    y = round(h + dy*k - .5)
                    hole = pair.getpixel((x, y + round(4*k)))
                    rim = pair.getpixel((x, y + round(5.5*k)))
                    self.assertEqual(hole[3], 255)
                    self.assertLess(hole[0], pair.getpixel((x, y))[0])
                    self.assertGreater(rim[0], hole[0] + 50)
            for file, x in ((1, g), (3, 0)):
                page = Image.new('RGBA', layout.SPRITES[res][file, 0][:2], 'white')
                page.putpixel((x, render.ring_rows(k)[0]), (0, 0, 0, 0))
                bound = render.bind_page(page, res, file)
                self.assertEqual(bound.getchannel('A').tobytes(), page.getchannel('A').tobytes())
                diff = ImageChops.difference(page.convert('RGB'), bound.convert('RGB'))
                for y in render.ring_rows(k):
                    # Both leaves carry the same arch across their overlap.
                    for dy in (-round(7*k), round(7*k)):
                        for u in range(12):
                            self.assertEqual(bound.getpixel((x+u, y+dy)), pair.getpixel((w+u, h+dy)))
                    self.assertIsNotNone(diff.crop((x, y-h, x+12, y+h)).getbbox())
                    diff.paste((0, 0, 0), (x-w, y-h, x+w, y+h))
                self.assertIsNone(diff.getbbox())

    def test_sheet_and_binding(self):
        from ui_art import layout, render
        for res in layout.SETS:
            w,h = layout.SIZES[res,15,1][:2]
            sheet = render.page_sprite(res,15,1,w,h)
            # Ring cutouts on this sheet must not uncover the whole gutter.
            alpha = sheet.getchannel('A')
            self.assertEqual(alpha.crop((32,0,w,h)).getextrema(),(255,255))
            self.assertEqual(alpha.getpixel((2,h//4)),255)
            self.assertGreater(sum(alpha.getpixel((2,y)) == 0 for y in range(h)),20)
            # The rule changes columns below the split accounts.
            for u,v in ((.45,.22),(.52,.81)):
                x,y = round(w*u), round(h*v)
                self.assertLess(sheet.getpixel((x,y))[0],sheet.getpixel((x+3,y))[0])

    def test_rating_paper_has_eleven_equal_rows(self):
        from ui_art import layout, render
        for res in layout.SETS:
            pitch = 13 if res == '640' else 16
            for index in (2, 53):
                paper = render.fittings.skill_paper(res, index)
                lines = [y for y in range(paper.height) if paper.getpixel((80, y))[:3] == (177, 185, 186)]
                self.assertEqual(len(lines), 11)
                self.assertEqual({b-a for a, b in zip(lines, lines[1:])}, {pitch})

    def test_member_stars_and_action_column_are_clear(self):
        from ui_art import layout, render
        for res in layout.SETS:
            small = res == '640'
            card = render.fittings.member_card(res)
            paper = render.fittings.skill_paper(res, 53)
            left, right, depth = (68, 147, 6) if small else (87, 182, 9)
            self.assertIsNone(card.crop((left, 0, right, depth)).getbbox())
            self.assertLess(paper.getbbox()[2], 184 if small else 230)
            self.assertGreater(paper.getbbox()[1], 8 if small else 13)

    def test_rating_halves(self):
        from ui_art import layout, render
        for res in layout.SETS:
            w, h = layout.page_sprites(res)[1, 3][:2]
            hw = layout.page_sprites(res)[1, 4][0]
            full = render.page_sprite(res, 1, 3, w, h)
            half = render.page_sprite(res, 1, 4, hw, h)
            with render.edges.on(render.edges.ground(res, 1, 3)):
                empty = render.pieces.star(w, h, 1003, empty=True)
            self.assertEqual(empty.getchannel('A').tobytes(), full.getchannel('A').tobytes())
            split = (w+1)//2
            left = (0, 0, split, h)
            self.assertEqual(half.getchannel('A').crop(left).tobytes(), full.getchannel('A').crop(left).tobytes())
            self.assertEqual(half.getchannel('A').getbbox()[2], split)
            empty.paste(half, (0,0), half)
            self.assertNotEqual(empty.tobytes(), full.tobytes())
            self.assertEqual(empty.getpixel((w//3,h//2))[:2], full.getpixel((w//3,h//2))[:2])
            # The last staff star must clear the car socket (which shares the rating band).
            frame, x, y, pitch = (84, 74, 72, 16) if res == '640' else (85, 91, 91, 19)
            card = render.page_sprite(res, 1, frame, *layout.page_sprites(res)[1, frame][:2])
            right = x + 4*pitch + w
            band = card.crop((x, y+3, right+1, y+h-3))
            self.assertTrue(all(lo == hi for lo, hi in band.getextrema()))

    def test_press_seals(self):
        from ui_art import layout, render
        import numpy as np
        for res in layout.SETS:
            for i in range(3, 9):
                w, h = layout.page_sprites(res)[18, i][:2]
                image = render.page_sprite(res, 18, i, w, h)
                radius = (min(w, h)-1)*.435
                y, x = np.mgrid[:h, :w]
                distance = np.hypot(x+.5-w/2, y+.5-h/2)
                # Both signs need to occupy the centre but leave the inner ink ring clear.
                tone = np.array(image.convert('L'))
                mark = (tone < (190 if i % 3 == 2 else 130)) & (distance < radius-6.5)
                rows, cols = np.where(mark)
                self.assertGreater(np.ptp(cols), 1.18*radius)
                self.assertGreater(np.ptp(rows), .8*radius)
                self.assertLess(distance[mark].max(), radius-6.9)
                if i < 6:
                    # An open centre to either side and a connecting chain above the gap.
                    for u, v in ((-.38, -.015), (.36, .17)):
                        self.assertFalse(mark[round(h/2+v*radius), round(w/2+u*radius)])
                    self.assertTrue(mark[:h//2, w//2].any())

    def test_vault_spread(self):
        from ui_art import layout, render
        from unittest.mock import patch
        for res in layout.SETS:
            w, h = layout.page_sprites(res)[23, 0][:2]
            room = render.page_sprite(res, 23, 0, w, h)
            self.assertEqual(room.size, (w, h))
            self.assertEqual(room.getchannel('A').getextrema(), (255, 255))
            # A studio punch must not cover the framed cup. Keep its three button states.
            w, h = layout.page_sprites(res)[22, 64][:2]
            with patch.dict(render.enamel.ART, {'trophy': None}):
                cuts = [render.page_sprite(res, 22, i, w, h) for i in range(64, 67)]
            self.assertEqual(len({im.tobytes() for im in cuts}), 3)
            self.assertEqual(cuts[0].tobytes(), render.page_sprite(res, 22, 64, w, h).tobytes())

    def test_book_rails_share_the_same_empty_and_pressed_keys(self):
        from ui_art import layout, render
        keys = render.fittings
        for res, side in (('800', 40), ('640', 30)):
            frames = {(f, i): pic for f, i, pic in keys.rails(res)}
            blank = keys.socket(side)
            for (bank, index), pic in frames.items():
                self.assertEqual(pic.size, layout.SIZES[res, bank, index][:2])
                if pic.height < 50:
                    self.assertEqual(pic.crop(pic.getbbox()).size, blank.size, (res, bank, index))
            for bank, bg, pressed, empty in keys.groups():
                if res == '640' and (bank, bg) == (9, 1):
                    empty += 1
                if bank in (2, 11):
                    rail = frames[bank, bg]
                    self.assertTrue(rail.getpixel((0, rail.height // 2))[3], (res, bank, bg))
                cover = frames[bank, empty]
                self.assertEqual(cover.crop(cover.getbbox()).tobytes(), blank.tobytes())
                face = frames[bank, pressed]
                self.assertNotEqual(face.crop(face.getbbox()).tobytes(), blank.tobytes())
                if res == '640' and bank in (0, 9, 13):
                    # Compact staff keys sit on the same baseline even on
                    # the narrower rail with a nonzero left bearing.
                    dx, dy = layout.SIZES[res, bank, bg][2:]
                    first = render.catalog.L[bank][bg][1][0]
                    x, y = 33-dx-side//2, 55-dy-side//2
                    art = frames[bank, bg].crop((x, y, x+side, y+side))
                    self.assertEqual(art.tobytes(), keys.socket(side, first).tobytes())

    def test_resource_selectors_print_the_casts_in_black(self):
        from unittest.mock import patch
        from PIL import Image
        from ui_art import layout, render
        # An asymmetric two-colour cut with a transparent hole. Neither the
        # original colours nor a separately drawn icon should survive.
        cast = Image.new('RGBA', (100, 100))
        cast.paste('red', (0, 0, 35, 100))
        cast.paste('blue', (65, 0, 100, 60))
        with patch.dict(render.enamel.ART, dict.fromkeys(('hat', 'showroom-badge', 'pistol'), cast)):
            for res in layout.SETS:
                small = res == '640'
                keys = {i: pic for f, i, pic in render.fittings.round_keys(res) if f == 16}
                for row in range(3):
                    x, y, side = layout.mode_key(res, row)
                    dx, dy = layout.mode_cover(res, row+1)
                    # The idle row on the olive rail is grey-olive with dark casts; a pressed cover prints black.
                    for face, left, top, ink in ((keys[0], x, y, 60), (keys[row+1], dx, dy, 6)):
                        def sample(u, v):
                            return face.getpixel((left+round(side*u), top+round(side*v)))[:3]
                        for u, v in ((.27, .5), (.73, .4)):
                            # Allow rounding at the compact key's filtered edge.
                            self.assertLessEqual(max(sample(u, v)), ink)
                        for u, v in ((.5, .5), (.73, .7)):
                            self.assertGreater(min(sample(u, v)), 140)

    def test_round_resource_covers_erase_the_whole_idle_rim(self):
        from PIL import Image
        from ui_art import layout, render
        for res in layout.SETS:
            keys = {i: pic for f, i, pic in render.fittings.round_keys(res) if f == 16}
            side = layout.mode_key(res, 0)[2]
            expected_rail = Image.new('L', keys[0].size)
            disc = render.fittings.socket(side, circular=True).getchannel('A')
            for row in range(3):
                expected_rail.paste(disc, layout.mode_key(res, row)[:2])
            self.assertEqual(keys[0].getchannel('A').tobytes(), expected_rail.tobytes())
            for i in range(1, 7):
                self.assertEqual(keys[i].size, layout.SIZES[res, 16, i][:2])
                # Pressed and disabled overlays replace exactly the idle disc.
                mask = keys[i].getchannel('A')
                expected = Image.new('L', mask.size)
                expected.paste(render.fittings.socket(side, circular=True).getchannel('A'), layout.mode_cover(res, i))
                self.assertEqual(mask.tobytes(), expected.tobytes())
            # The compact first pressed cover starts a pixel to the right.
            if res == '640':
                self.assertEqual(keys[4].crop((1, 0, 28, 28)).tobytes(),
                                 keys[5].crop((0, 0, 27, 28)).tobytes())
            self.assertEqual(keys[5].tobytes(), keys[6].tobytes())

    def test_deck_turns_fill_the_button_and_card_edges_are_solid(self):
        from unittest.mock import patch
        from PIL import Image
        from ui_art import layout, render
        cast = Image.new('RGBA', (64, 64), 'red')
        with patch.dict(render.enamel.ART, {'insert-deck': cast, 'insert-turn': cast, 'scales': cast}):
            for res in layout.SETS:
                pics = {(f, i): pic for f, i, pic in render.fittings.card_controls(res)}
                for i in (24, 25, 26, 27):
                    key = pics[9, i]
                    self.assertEqual(key.size, layout.SIZES[res, 9, i][:2])
                    _, _, right, bottom = key.getbbox()
                    self.assertGreater(right, key.width*.7)
                    self.assertGreater(bottom, key.height*.8)
                matte = pics[10, 0].getchannel('A')
                for y in range(matte.height):
                    row = matte.crop((0, y, matte.width, y+1)).tobytes()
                    self.assertNotIn(0, row.strip(b'\0'))

    def test_menu_mounts_have_four_pixels_around_each_photo(self):
        from PIL import Image
        from ui_art import tabletop
        for page, positions in [('details', [(288, 28)]), ('new', [(288, 40)]),
                                ('hall1', [(288, 40), (128, 224), (448, 224)]),
                                ('hall2', [(24+304*i, 36+96*j) for i in range(2) for j in range(4)])]:
            for studio in (False, True):
                image = tabletop.controls(Image.new('RGB', (640, 480)), page, studio)
                for x, y in positions:
                    self.assertEqual(image.getpixel((x-4, y-4)), (237, 206, 141))
                    self.assertEqual(image.getpixel((x+64, y+64)), (191, 156, 104))

    def test_lower_clipboard_inset_fits_the_visible_page(self):
        from PIL import Image
        from ui_art import insets, layout
        for res, limits in [('800', (82, 28, 26)), ('640', (135, 20, 18))]:
            for i, limit in zip((247, 249, 251), limits):
                source = Image.new('RGBA', layout.SIZES[res, 26, i][:2], 'blue')
                result = insets.fit_building_switch(source, res, i)
                self.assertEqual(result.size, source.size)
                self.assertNotIn((0, 0, 255, 255), [c for n, c in result.crop(
                    (0, limit, result.width, result.height)).getcolors()])

    def test_studio_pointer_stays_inside_every_clipboard_rim(self):
        from PIL import Image
        from ui_art import insets, layout, scene_print
        colours = [(i, i, i) for i in range(256)]
        for res in layout.SETS:
            shots = {('pointer', cut): Image.new('RGBA', (128, 128), 'black') for cut in ('small', 'large')}
            for frame in (247, 249, 251):
                w, h = layout.SIZES[res, 26, frame][:2]
                x, y, width, height = insets.building_switch_box(res, frame)
                pixels = bytes([255]) * (w*h)
                result = scene_print.stamp(shots, res, 26, frame, pixels, colours, fitted_switch=True)
                changed = [(i % w, i // w) for i, value in enumerate(result) if value != 255]
                self.assertTrue(changed)
                for u, v in changed:
                    self.assertTrue(x+2 <= u < x+width-2 and y+2 <= v < y+height-2)

    def test_clip_meets_the_jaw(self):
        from ui_art import layout, render
        for res in layout.SETS:
            board = render.fittings.clipboard(res)
            cap = render.pieces.clasp(*layout.SIZES[res, 26, 254][:2], 26254)
            centre = round(.555*board.width)
            board.alpha_composite(cap, (centre-cap.width//2, 0))
            for y in range(cap.height-2, round(.13*board.height)):
                self.assertEqual(board.getpixel((centre, y))[3], 255)

    def test_decision_stamps(self):
        from PIL import Image
        from ui_art import decisions
        for side in (11, 13, 20, 21):
            x = decisions.stamp(side).getchannel('A')
            for flip in (Image.Transpose.FLIP_LEFT_RIGHT, Image.Transpose.FLIP_TOP_BOTTOM,
                         Image.Transpose.TRANSPOSE):
                self.assertEqual(x.tobytes(), x.transpose(flip).tobytes())
            tick = decisions.stamp(side, tick=True).getchannel('A')
            # No break at the elbow, even before coverage is flattened.
            for col in range(1, side-1):
                self.assertGreaterEqual(max(tick.getpixel((col, y)) for y in range(side)), 128)

    def test_deck_close_has_a_mark_in_each_book(self):
        from ui_art import layout, render
        for res in layout.SETS:
            keys = {(f, i): key for f, i, key in render.fittings.close_keys(res)}
            for (bank, index), face in keys.items():
                self.assertEqual(face.size, layout.SIZES[res, bank, index][:2])
                r, g, b, a = face.getpixel((face.width//2, face.height//2))
                self.assertTrue(a and r > 2*g and r > 2*b)
            for bank, idle, down in ((9, 40, 41), (26, 245, 246)):
                base = keys[bank, idle]
                self.assertEqual(base.tobytes(), render.fittings.seated_mark(res, bank, idle).tobytes())
                self.assertNotEqual(base.tobytes(), keys[bank, down].tobytes())

    def test_pay_marks_keep_their_meaning_when_pressed(self):
        from ui_art import layout, render
        for res in layout.SETS:
            for bank, i, key in render.fittings.pay_keys(res):
                side = min(key.size)
                x, y = (key.width-side)//2, (key.height-side)//2

                def ink(row):
                    return sum(key.getpixel((x+col, y+row))[0] < 130 for col in range(4, side-4))

                shoulder = round(side*.42)
                self.assertEqual(ink(shoulder) > ink(side-1-shoulder), i < (33 if bank == 0 else 3))

    def test_folded_page_corner(self):
        from ui_art import render
        for res in render.layout.SETS:
            image = render.fittings.page_corner(res)
            self.assertEqual(image.size, render.layout.SIZES[res, 0, 62][:2])
            self.assertEqual(set(image.getchannel('A').tobytes()), {0, 255})
            self.assertEqual(image.getpixel((0, image.height-1))[3], 0)
            self.assertGreater(image.getpixel((image.width-3, 3))[0], 220)

    def test_mode_rings_do_not_move_between_pages(self):
        from ui_art import layout, render
        for res in layout.SETS:
            seats = {}
            for f, i, key in render.fittings.round_keys(res):
                if f != 0 or i >= 41:
                    continue
                dx, dy = layout.SIZES[res, f, i][2:]
                l, t, r, b = key.getbbox()
                self.assertEqual(r-l, b-t)
                seats.setdefault(i < 38, set()).add((l+dx, t+dy, r+dx, b+dy))
            self.assertEqual([len(seat) for seat in seats.values()], [1, 1])

    def test_staff_strip(self):
        from ui_art import layout, render
        for res in layout.SETS:
            def bounds(index):
                w, h = layout.page_sprites(res)[0, index][:2]
                return render.page_sprite(res, 0, index, w, h).getchannel('A').getbbox()

            # The frame origins differ even with the same visual baseline.
            origins = (50, 50, 50, 49, 49, 49) if res == '800' else (42, 41, 42, 41, 41, 41)
            intervals = set()
            for index, origin in enumerate(origins, 35):
                left, top, right, bottom = bounds(index)
                self.assertEqual(right-left, bottom-top)
                intervals.add((origin+top, origin+bottom))
            self.assertEqual(len(intervals), 1)
            # Each disabled cover needs a square recess, narrower than the group pitch.
            from PIL import Image, ImageChops
            for bank, first in ((0, 47), (9, 8), (13, 7)):
                w, h = layout.page_sprites(res)[bank, first][:2]
                slot = render.page_sprite(res, bank, first, w, h).convert('RGB')
                flat = Image.new('RGB', slot.size, slot.getpixel((0, 0)))
                left, top, right, bottom = ImageChops.difference(slot, flat).getbbox()
                self.assertEqual(right-left, bottom-top)
                self.assertLess(right-left, 43 if res == '800' else 34)
            # The clipboard must fit inside the body, not merely inside its wider frame.
            for index in (99, 100):
                left, top, right, bottom = bounds(index)
                self.assertEqual(right-left, bottom-top)
                self.assertLess(right-left, 47 if res == '800' else 37)
            w, h = layout.page_sprites(res)[16, 0][:2]
            layer = render.page_sprite(res, 16, 0, w, h).getchannel('A')
            if res == '640':
                self.assertIsNone(layer.crop((0, 0, w, 38)).getbbox())

    def test_news_index_keeps_four_inner_columns(self):
        from ui_art import layout, render
        for res in layout.SETS:
            w, h = layout.SIZES[res, 19, 7][:2]
            page = render.page_sprite(res, 19, 7, w, h)
            for i in (1, 2, 3):
                self.assertEqual(page.getpixel((i*w//4, h//2))[:3], render.broadsheet.HAIR)

    def test_newspaper_cuts(self):
        from ui_art import press_type
        # Flat-ended stems, an open counter and a straight-sided bowl.
        cut = lambda ch, role='HEADLINE': press_type.letter(ch, role, None)
        h, o = cut('H'), cut('O')
        self.assertEqual(h.getpixel((0, 5)), 255)
        self.assertEqual(o.getpixel((9, 20)), 0)
        self.assertEqual(o.crop((0, 14, 19, 15)).tobytes(), o.crop((0, 24, 19, 25)).tobytes())
        stem = cut('l', 'TITLE')
        coverage = sum(stem.crop((0, 16, stem.width, 17)).tobytes()) / 255
        self.assertTrue(3.5 < coverage < 4.5)

    def test_plain_squad_note(self):
        from ui_art import layout, render
        edges = render.edges
        for res in layout.SETS:
            w, h = layout.SIZES[res, 1, 2][:2]
            sheet = render.page_sprite(res, 1, 2, w, h)
            with edges.on(edges.PAGE):
                self.assertEqual(sheet.tobytes(), render.pieces.paper(w, h, 1002, lines=True).tobytes())
            w, h = layout.SIZES[res, 0, 21][:2]
            button = render.page_sprite(res, 0, 21, w, h)
            self.assertEqual(button.size, (w, h))
            self.assertIsNone(button.getchannel('A').getbbox())

    def test_table_wordmark(self):
        from unittest.mock import patch
        from ui_art import render
        from PIL import Image, ImageChops
        import sign
        def draw():
            canvas = Image.new('RGB', (640*3, 100*3))
            sign.marquee(render.tabletop.Brush(canvas))
            return canvas
        approved = draw()
        with patch.object(sign, 'TITLE', sign.TITLE.with_suffix('.missing')):
            fallback = draw()
        self.assertIsNotNone(fallback.getbbox())
        self.assertIsNotNone(ImageChops.difference(approved, fallback).getbbox())
        # The soft shadow fades beyond the bounds of the lettering.
        left, top, right, bottom = approved.convert('L').point(lambda v: 255 if v > 128 else 0).getbbox()
        self.assertEqual((left//3, top//3, (right+2)//3, (bottom+2)//3), (222, 13, 416, 80))

    def test_option_marks_use_the_full_face(self):
        from ui_art import render
        for i in (13, 14):
            button = render.menu_button(i)
            mark = [(x, y) for y in range(button.height) for x in range(button.width)
                    if (p := button.getpixel((x, y)))[3] and abs(p[0] - p[1]) >= 50]
            for axis in (0, 1):
                values = [xy[axis] for xy in mark]
                self.assertGreaterEqual(max(values) - min(values) + 1, 22)
                self.assertLessEqual(abs(min(values) + max(values) - button.size[axis] + 1), 2)

    def test_menu_wells_register_with_the_controls(self):
        from PIL import Image
        from ui_art import render
        for page, box in [('load', (59, 33, 581, 219)), ('lessons', (59, 33, 581, 219)),
                          ('missions', (59, 33, 581, 219)), ('advanced', (193, 52, 447, 338)),
                          ('gameoptions', (53, 72, 591, 183)), ('details', (271, 227, 369, 245))]:
            image = render.tabletop.controls(Image.new('RGB', (640, 480)), page, True)
            left, top, right, bottom = box
            x = left + 10
            self.assertEqual(image.crop((0, top, 640, bottom)).getbbox(), (left, 0, right, bottom-top))
            self.assertNotEqual(image.getpixel((x, top)), (0, 0, 0))
            self.assertEqual(image.getpixel((x, bottom)), (0, 0, 0))

    def test_menu_backdrop_dots_soften_light_but_leave_flat_fields_plain(self):
        from PIL import Image
        from ui_art import convert
        colours = [(0, 255, 0), (0, 0, 0), (250, 20, 20)] + [(min(255, 40*i),)*3 for i in range(1, 8)] + [(255, 255, 255)]*246
        image = Image.new('RGB', (64, 32))
        image.putdata([(x*2+60,)*3 if y < 20 else (70, 70, 70) for y in range(32) for x in range(64)])
        out = convert.screened(image, colours, {2})
        rows = [out[64*y:64*y+64] for y in range(32)]
        self.assertFalse({0, 2} & set(out))
        self.assertGreater(sum(a != b for a, b in zip(rows[8], rows[8][1:])), 12)
        self.assertEqual(len(set(b''.join(rows[21:]))), 1)

    def test_new_game_text_well_stays_dark_under_white_type(self):
        from PIL import Image
        from ui_art import render
        for shade in (0, 90, 180, 255):
            image = render.tabletop.controls(Image.new('RGB', (640, 480), (shade,)*3), 'new', True)
            well = image.crop((63, 199, 577, 328)).convert('L').getextrema()
            self.assertLess(well[1], 112, shade)
            self.assertEqual(image.getpixel((30, 260)), (shade,)*3)

    def test_book_scene_controls_keep_their_record_sizes(self):
        from unittest.mock import patch
        from PIL import Image
        from ui_art import render

        with patch.object(render.enamel, 'ART', {}), tempfile.TemporaryDirectory() as tmp:
            folder = pathlib.Path(tmp)
            for name in render.enamel.SOLIDS | {'clerk', 'counsel', 'hat', 'west', 'east', 'book-vault'}:
                Image.new('RGB', (8, 8), (75, 80, 90)).save(folder / (name + '.png'))
            with self.assertRaisesRegex(ValueError, 'Missing book scene'):
                render.enamel.load(folder)
            for name in ('city', 'deposit', 'withdraw', 'trophy', 'note', 'disc', 'exit'):
                Image.new('RGB', (8, 8), (75, 80, 90)).save(folder / f'book-{name}.png')
            for key in ('insert-informant', 'insert-deck', 'insert-frontage', 'insert-vacant'):
                Image.new('RGB', (8, 8), (87, 80, 90)).save(folder / f'{key}.png')
            render.enamel.load(folder)
            self.assertEqual(render.city.storefront().size, (64, 64))
            for res in render.layout.SETS:
                def frame(bank, index):
                    size = render.layout.page_sprites(res)[bank, index][:2]
                    image = render.page_sprite(res, bank, index, *size)
                    self.assertEqual(image.size, size)
                    return image
                for bank, index in [(10, 0), (14, 3), (25, 2)]:
                    shot = frame(bank, index)
                    self.assertEqual(shot.getpixel((0, 0)), (87, 80, 90, 255))
                    self.assertEqual(shot.getchannel('A').getextrema(), (255, 255))
                for bank, index in [(23, 0), (25, 1)]:
                    shot = frame(bank, index)
                    self.assertEqual(shot.tobytes(), frame(bank, index).tobytes())
                    self.assertTrue(55 < shot.getpixel((0, 0))[0] < 95)
                for i in (16, 19, 40, 42, 57, 64):
                    base = frame(22, i).getpixel((0, 0))
                    self.assertEqual(base, (75, 80, 90, 255))
                    self.assertNotEqual(frame(22, i+1).getpixel((0, 0)), base)
                    if i not in (40, 42):
                        self.assertNotEqual(frame(22, i+2).getpixel((0, 0)), base)

            (folder / 'insert-deck.png').unlink()
            with self.assertRaisesRegex(ValueError, 'Missing book insert'):
                render.enamel.load(folder)
            Image.new('RGB', (800, 600)).save(folder / 'extension-short.png')
            with self.assertRaisesRegex(ValueError, 'extension-hall2'):
                render.enamel.load(folder)
            for name in ('hall2', 'lessons', 'credits', 'network'):
                Image.new('RGB', (800, 600)).save(folder / f'extension-{name}.png')
            Image.new('RGB', (1024, 768)).save(folder / 'extension-desk.png')
            with self.assertRaisesRegex(ValueError, 'extension-tender'):
                render.enamel.load(folder)

    def test_team_photo_is_ruled_on_the_card_not_the_oversize_plate(self):
        from ui_art import render
        for res in render.layout.SETS:
            w, h = render.layout.page_sprites(res)[1, 1][:2]
            self.assertIsNone(render.page_sprite(res, 1, 1, w, h).getbbox())
            w, h = render.layout.page_sprites(res)[1, 29][:2]
            card = render.page_sprite(res, 1, 29, w, h)
            x, y, side = (2, 24, 64) if res == '640' else (3, 25, 80)
            for point in ((x-1, y), (x, y-1), (x+side, y), (x, y+side)):
                self.assertEqual(card.getpixel(point)[:3], render.kit.RULE)

    def test_hat_stamp_centres_on_both_cards_at_display_sizes(self):
        from unittest.mock import patch
        from PIL import Image, ImageChops
        from ui_art import render
        for side in (18, 22):
            left, top, right, foot = render.pieces.counter_hat(side).getchannel('A').point(lambda v: 255 if v > 127 else 0).getbbox()
            self.assertAlmostEqual((left+right)/2, side/2, delta=1)
            self.assertAlmostEqual((top+foot)/2, side/2, delta=1)
        # A solid ink probe in place of the hat.
        with patch.object(render.pieces, 'counter_hat', lambda side: Image.new('RGBA', (side, side), 'magenta')):
            for res in render.layout.SETS:
                w, h = render.layout.page_sprites(res)[1, 29][:2]
                card = render.page_sprite(res, 1, 29, w, h)
                for scale in (1, 1.5, 2):
                    image = card.resize((round(w*scale), round(h*scale)), Image.Resampling.NEAREST)
                    mask = ImageChops.subtract(image.getchannel('B'), image.getchannel('G'))
                    l, t, r, b = mask.point(lambda v: 255 if v > 128 else 0).getbbox()
                    self.assertAlmostEqual((l+r)/2, image.width*100/260, delta=scale)
                    self.assertAlmostEqual((t+b)/2, image.height*99/158, delta=scale)

    def test_weapon_print_lifts_black_and_keys_after_the_shadow(self):
        from unittest.mock import patch
        from PIL import Image
        from ui_art import render

        studio = render.enamel
        with patch.object(studio, 'WEAPON_ART', {'weapon-test': Image.new('RGBA', (12, 8), 'black')}):
            image = studio.weapon(15, 11, 'test', 'lit')
            muted = studio.weapon(15, 11, 'test', 'inactive')
            self.assertEqual(image.getchannel('A').tobytes(), muted.getchannel('A').tobytes())
            self.assertEqual(image.getpixel((0, 0))[3], 0)
            centre = image.getpixel((7, 5))[0]
            self.assertGreater(centre, 0)
            # The rim is tinted, not transparent black or an opaque cut.
            for left, right in [((0, 5), (13, 5)), ((7, 0), (7, 9))]:
                rim, shade = (image.getpixel(pos) for pos in (left, right))
                self.assertEqual((rim[3], shade[3]), (255, 255))
                self.assertLess(centre, shade[0])
                self.assertLess(shade[0], rim[0])
                self.assertLess(rim[0], render.kit.SECTION[0])

    def test_vehicle_transfers_reverse_only_the_arrow(self):
        from ui_art import layout, render
        for res in layout.SETS:
            keys = {i: pic for _, i, pic in render.fittings.transfer_keys(res)}
            self.assertEqual(len({pic.getbbox() for pic in keys.values()}), 1)
            empty = (33, 36, 57, 69) if res == '640' else (33, 36, 57, 69, 84)
            self.assertEqual(len({keys[i].crop(keys[i].getbbox()).tobytes() for i in empty}), 1)
            for a, b in ((31, 67), (34, 55), (32, 68), (35, 56)):
                arrow = (0, 0, keys[a].width, keys[a].height//3)
                self.assertEqual(keys[a].crop(arrow).tobytes(), keys[b].crop(arrow).tobytes())
            self.assertEqual(keys[57].tobytes(), keys[69].tobytes())
            for first in (55, 56):
                back, give = keys[first], keys[first+12]
                car = (0, back.height//2, back.width, back.height)
                self.assertEqual(back.crop(car).tobytes(), give.crop(car).tobytes())
                self.assertNotEqual(back.tobytes(), give.tobytes())
                for key, left in ((give, True), (back, False)):
                    key = key.crop(key.getbbox())  # exclude the unequal frame shoulders
                    head = [sum(key.getpixel((x, y))[0] > 2*key.getpixel((x, y))[1]
                                for y in range(4, key.height//3))
                            for x in range(6, key.width-6)]
                    self.assertEqual(head.index(max(head)) < len(head)//2, left)

    def test_weapon_transfer_points_to_the_receiving_page(self):
        from unittest.mock import patch
        import numpy as np
        from PIL import Image
        from ui_art import render

        # A blue bar stands in for the full-size side view. Both buttons
        # must turn it down to the right, even as the arrow changes ends.
        source = Image.new('RGBA', (600, 60), 'blue')
        with patch.object(render.enamel, 'WEAPON_ART', {'weapon-tommy': source}):
            for res in render.layout.SETS:
                for first in (31, 34):
                    # The large book uses one empty socket for both directions.
                    disabled = 84 if res == '800' else first+2
                    for index in (first, first+1, disabled):
                        w, h = render.layout.page_sprites(res)[16, index][:2]
                        key = np.asarray(render.page_sprite(res, 16, index, w, h), dtype=int)
                        r, g, b = key[3:-3, 3:-3, :3].T
                        gun = b > 2*r
                        arrow = r > 2*g
                        if index == disabled:
                            self.assertFalse(arrow.any() or gun.any())
                            continue
                        self.assertGreater(np.corrcoef(*np.nonzero(gun))[0, 1], .9)
                        x, y = np.nonzero(arrow)
                        self.assertAlmostEqual(x.mean()+3, w*2/3, delta=2)
                        self.assertAlmostEqual(y.mean()+3, h/3, delta=1)
                        # The thickest part of the arrow is its head.
                        head = arrow.sum(axis=1).argmax()
                        self.assertEqual(head < x.mean(), first == 31)
                        if index == first:
                            resting = key
                        else:
                            self.assertFalse(np.array_equal(resting, key))
                            np.testing.assert_array_equal(resting[3:-3, 3:-3], key[3:-3, 3:-3])

    def test_resource_prints_stay_centred_when_stock_changes(self):
        from ui_art import layout
        for res in layout.SETS:
            frames = layout.page_sprites(res)
            # Include the holder and pool vehicle prints, not the market triples.
            for first in (*range(37, 55, 2), *range(70, 76, 2)):
                w, h, x, y = frames[16, first]
                ww, hh, xx, yy = frames[16, first+1]
                self.assertLessEqual(abs((x+w/2) - (xx+ww/2)), .5)
                self.assertLessEqual(abs((y+h/2) - (yy+hh/2)), .5)

    def test_weapon_studio_rows_and_states(self):
        from unittest.mock import patch
        from PIL import Image
        from ui_art import render

        subjects = ('twins', 'tommy', 'rifle', 'shotgun', 'revolver', 'dynamite')
        with patch.object(render.enamel, 'ART', {}), patch.object(render.enamel, 'WEAPON_ART', {}), \
                tempfile.TemporaryDirectory() as tmp:
            for k, name in enumerate(subjects):
                Image.new('RGBA', (16, 8), (50 + 20*k, 80, 60, 255)).save(
                    pathlib.Path(tmp) / f'weapon-{name}.png')
            render.enamel.load(tmp)
            for res in render.layout.SETS:
                for k, start in enumerate((22, 13, 19, 16, 28, 25)):
                    states = ('normal', 'pressed', 'disabled', 'inactive', 'lit')
                    for index, state in zip((start, start+1, start+2, 37+2*k, 38+2*k), states):
                        w, h = render.layout.page_sprites(res)[16, index][:2]
                        actual = render.page_sprite(res, 16, index, w, h)
                        expected = render.enamel.weapon(w, h, subjects[k], state)
                        self.assertEqual(actual.size, (w, h))
                        self.assertEqual(actual.tobytes(), expected.tobytes())
                        alpha = set(actual.getchannel('A').tobytes())
                        self.assertIn(255, alpha)
                        self.assertLessEqual(alpha, {0, 255})
            (pathlib.Path(tmp) / 'weapon-twins.png').unlink()
            with self.assertRaisesRegex(ValueError, 'Incomplete weapon'):
                render.enamel.load(tmp)

    def test_office_studio_and_painted_fallback(self):
        from unittest.mock import patch
        from PIL import Image
        from ui_art import render

        studio = render.enamel
        with patch.object(studio, 'ART', {}), tempfile.TemporaryDirectory() as tmp:
            folder = pathlib.Path(tmp)
            for name in studio.SOLIDS | {'clerk', 'counsel', 'hat', 'west', 'east'}:
                Image.new('RGBA', (8, 8)).save(folder / (name + '.png'))
            painted = render.menu_main().tobytes()
            studio.load(folder)
            self.assertEqual(render.menu_main().tobytes(), painted)
            other = render.menu_page('short').tobytes()
            for key in studio.OFFICE.values():
                Image.new('RGB', (800, 600), (124, 71, 48)).save(folder / f'office-{key}.png')
            credit = folder / 'office-credits.md'
            credit.write_bytes(b'prop credit')
            studio.load(folder)
            self.assertEqual(studio.OFFICE_CREDIT, b'prop credit')
            credit.unlink()
            studio.load(folder)
            self.assertIsNone(studio.OFFICE_CREDIT)
            self.assertEqual(len(studio.OFFICE), 8)
            for page in studio.OFFICE:
                image = render.menu_page(page)
                self.assertEqual(image.size, (640, 480))
                self.assertEqual(image.getpixel((0, 0)), (47, 26, 18), page)
            self.assertNotEqual(render.menu_main().tobytes(), painted)
            self.assertEqual(render.menu_page('short').tobytes(), other)
            (folder / 'office-load.png').unlink()
            with self.assertRaisesRegex(ValueError, 'office-load'):
                studio.load(folder)

    def test_desk_keeps_the_trim_and_binding(self):
        from unittest.mock import patch
        from PIL import Image
        from ui_art import render
        layout = render.layout
        wide = Image.new('RGBA', layout.DESK_WIDE, 'green')
        book = Image.new('RGBA', layout.BOOK['800'], 'red')
        for x in (32, 495, 1296, 1759):
            wide.putpixel((x, 100), (180, 120, 40, 255))
        with patch.object(render.enamel, 'ART', {'extension-desk': wide}):
            self.assertIs(render.enamel.desk_surface('unused'), wide)
        desk = render.desk(wide, book)
        self.assertEqual(desk.size, layout.DESK)
        self.assertEqual(desk.crop((112, 84, 912, 684)).tobytes(), book.tobytes())
        for x in (32, 111, 912, 991):
            self.assertEqual(desk.getpixel((x, 100)), (180, 120, 40, 255))

    def test_pens_clear_controls(self):
        try:
            import numpy  # noqa: F401
            from PIL import Image
        except ImportError:
            self.skipTest('numpy and Pillow are required for the desk renderer')
        from ui_art import tabletop
        # Bounds of the available paper or desk, above the bottom button bar.
        safe = {'office': (400, 335, 590, 434), 'missions': (420, 224, 606, 428),
                'short': (492, 148, 619, 410)}
        for place, (left, top, right, bottom) in safe.items():
            canvas = Image.new('RGBA', (640*3, 640*3))
            tabletop.pen(canvas, place)
            x, y, r, b = canvas.getchannel('A').getbbox()
            self.assertTrue(3*left <= x < r <= 3*right and 3*top <= y < b <= 3*bottom, place)
            self.assertLessEqual(max(r-x, b-y), 3*108)

    def test_every_dollar_sign_has_its_bar(self):
        """One stroke from end to end, over the S and clear of it: never a bare S with two stubs."""
        try:
            from PIL import Image
        except ImportError:
            self.skipTest('Pillow is not available')
        from blender.buildings import emblems
        from ui_art import dollar, press_type, render, window_type as wt
        height = max(y for _, y in dollar.bowls())
        (_, low), (_, high) = dollar.bar()
        self.assertGreater(high, height+.3)
        self.assertLess(low, -height-.3)

        def bar(mask):
            """The columns inked over the whole height of the sign. It must stand clear at both ends."""
            left, top, right, bottom = mask.getbbox()
            columns = [x for x in range(left, right) if all(mask.getpixel((x, y)) > 90 for y in range(top, bottom))]
            self.assertTrue(columns)
            self.assertLess(len(columns), .3*(right-left))
            for y in (top, bottom-1):
                row = [x for x in range(left, right) if mask.getpixel((x, y)) > 90]
                self.assertEqual(row, columns)

        for role in press_type.FACES:
            bar(press_type.letter('$', role, None))
        for size in ((5, 7), (5, 9)):
            bar(wt.glyph(ord('$'), True, size))
        for size in ((7, 11), (9, 13)):
            bar(wt.glyph(ord('$'), False, size))
        for size in ((13, 23), (11, 19)):
            for part in (True, False):
                sign = render.paintings.figures(*size, '$', part).getchannel('A').point(lambda v: 255 if v else 0)
                bowl = render.paintings.figures(*size, '5', part).getchannel('A').point(lambda v: 255 if v else 0)
                self.assertGreater(sign.getbbox()[3]-sign.getbbox()[1], bowl.getbbox()[3]-bowl.getbbox()[1])
        for x in (15, 16):  # the bank's roof sign
            coin = emblems.glyph('coin')
            self.assertEqual({coin.getpixel((x, y))[:3] for y in range(5, 27)}, {(23, 37, 57)})
        coin = emblems.small_coin(14)
        self.assertEqual({coin.getpixel((7, y))[:3] for y in range(3, 12)}, {(23, 37, 57)})

    def test_window_type(self):
        try:
            from PIL import Image  # noqa: F401
        except ImportError:
            self.skipTest('Pillow is required for the optional type cuts')
        from ui_art import window_type as wt
        own = dict(wt.banks(art.framed_bank))
        self.assertEqual(set(own), {wt.WINDOW, wt.TIP})
        for data in own.values():
            bank = read_bank(data)
            self.assertEqual(len(bank), 256)
            self.assertFalse(any(bank[32][6]))
            self.assertTrue(all(any(g[6]) for g in bank[33:127]))
            self.assertNotEqual(bank[ord('a')][6], bank[ord('A')][6])
            self.assertLess(bank[ord('i')][0], bank[ord('m')][0])
            self.assertEqual({v for g in bank for v in g[6]}, {0, 255})
        tip = read_bank(own[wt.TIP])
        self.assertLess(tip[0x8D][6].count(255), tip[0x8E][6].count(255))
        # CText advances one beyond the ink. Test whole synthetic lines, not a glyph table.
        window = read_bank(own[wt.WINDOW])
        from string import ascii_lowercase, ascii_uppercase
        for text, advance in [(ascii_uppercase, 227), (ascii_lowercase, 170), ('01/23/45', 50)]:
            self.assertEqual(sum(window[ord(c)][0] + 1 for c in text), advance)
        self.assertEqual(max(g[1] + g[3] for g in window), 15)
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            (root/'Graphics').mkdir()
            # Synthetic descriptors, no glyph stream. An attempt to read artwork would fail.
            cells = [(6+i%4, 8, 1, i%3, 12, 13) for i in range(256)]
            header = struct.pack('<I', len(cells)) + b''.join(struct.pack('<6hI', *c, 999999) for c in cells)
            for name in own:
                (root/name).write_bytes(header)
            for res in ('640', '800'):
                directory = root/'Graphics'/'Interface'/res
                directory.mkdir(parents=True)
                (directory/'Font.spr').write_bytes(header)
                face = read_bank(wt.book_bank(art.framed_bank, res, root))
                self.assertEqual([g[:6] for g in face], cells)
                self.assertTrue(any(face[0x8D][6]))
            fitted = dict(wt.banks(art.framed_bank, root))
            for name, data in fitted.items():
                self.assertEqual([g[:6] for g in read_bank(data)], cells)
                self.assertNotEqual(data, own[name])
                (root/name).write_bytes(header + b'no effect')
            self.assertEqual(dict(wt.banks(art.framed_bank, root)), fitted)
            for malformed in (header[:-1], bytes(len(header)), header[:4] + bytes(len(header)-4)):
                (root/wt.WINDOW).write_bytes(malformed)
                with self.assertRaises(ValueError):
                    wt.metrics(root/wt.WINDOW)

    def test_period_sans_cells(self):
        from ui_art import typecase
        for compact in (True, False):
            glyphs = [typecase.slug(i, compact) for i in range(256)]
            for i, (metrics, dots) in enumerate(glyphs):
                w = 6 if compact else typecase.NARROW.get(chr(i), 5)
                h = 8 if compact else 10
                self.assertEqual(metrics, (w, h, 0, 0, w, h), i)
                self.assertEqual(len(dots), w*h, i)
                self.assertEqual(bool(any(dots)), i not in (32, 160), i)
                self.assertLessEqual(set(dots), {0, 255})
            # The badge is a shield, not the control-cell placeholder frame.
            (w,*_), badge = glyphs[0x8D]
            self.assertEqual(badge[w:2*w].count(255),5)
            self.assertEqual(badge[-2*w:-w].count(255),1)
            # Keep the dot separate and the counters open at native size.
            self.assertEqual(len(set(glyphs[33:127])), 94)
            for ch in 'ij':
                (w, *_), dots = glyphs[ord(ch)]
                self.assertTrue(any(dots[:w]))
                self.assertFalse(any(dots[w:2*w]))
            for ch in 'Amo':
                (w, *_), dots = glyphs[ord(ch)]
                self.assertIn(bytes((255, 0, 255)), dots[3*w:4*w])

    def test_enamel_sockets(self):
        from ui_art import render
        from PIL import Image
        enamel = render.enamel
        with tempfile.TemporaryDirectory() as tmp:
            # Synthetic studio portraits and a solid stand-in for one turned object.
            for name in enamel.SOLIDS | {'clerk', 'counsel', 'hat', 'west', 'east'}:
                Image.new('RGBA', (48, 48), (80, 107, 191, 255)).save(pathlib.Path(tmp) / (name+'.png'))
            try:
                enamel.load(tmp)
                for size in (32, 40):
                    faces = [render.pieces.tile(size, size, 1, 24, mode) for mode in 'npb']
                    self.assertEqual(len({face.tobytes() for face in faces}), 3)
                    self.assertEqual(faces[0].tobytes(), render.pieces.tile(size, size, 1, 'fist').tobytes())
                    roundel = render.pieces.round_button(size, size, 1, 'dollar')
                    self.assertEqual(set(roundel.getchannel('A').tobytes()), {0, 255})
            finally:
                enamel.load(None)

    def test_interface_catalog_names_real_sprites(self):
        import sys
        sys.path.insert(0, str(pathlib.Path(__file__).with_name('ui_art')))
        import catalog
        from ui_art import layout
        for file, entries in catalog.L.items():
            for index, spec in entries.items():
                self.assertIn(('800', file, index), layout.SIZES, (file, index))
                self.assertIsInstance(spec, tuple)
        for file, table in catalog.ALIGN_640.items():
            for i640, i800 in table.items():
                self.assertIn(('640', file, i640), layout.SIZES)
                self.assertIn(('800', file, i800), layout.SIZES)
        # every covered file has sizes in both sets (the 640 set has no page-bottom bank)
        for file in layout.covered_files():
            self.assertTrue(any(k[:2] == ('800', file) for k in layout.SIZES), file)


if __name__ == '__main__':
    unittest.main()
