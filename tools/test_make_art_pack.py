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
                self.assertEqual(layers[-1][-1], bytes([255]) * size**2)
                for start, count in ((1, 4), (5, 6), (11, 2), (13, 4)):
                    choices = [r[-1] for r in layers[start:start+count]]
                    self.assertEqual(len(set(choices)), count)
                    self.assertTrue(all(any(pixels) for pixels in choices))
                for i, runs in layout.COSTUMES.items():
                    layers = read_bank((dest / f'outfit-{i}.spr').read_bytes())
                    self.assertEqual(len(layers), 2 * sum(run[1] for run in runs if run))
                    first, count = runs[0]
                    self.assertTrue(all(any(r[-1]) for r in layers[first:first+count]))
                    if runs[3] or i == 2:
                        self.assertTrue(any(any(r[-1]) for r in layers[:len(layers)//2]))
            art.make(root)
            self.assertFalse(any(p.is_file() for p in portraits.rglob('*')))

    def test_portrait_cuts_follow_both_sittings(self):
        try:
            from PIL import Image
        except ImportError:
            self.skipTest('Pillow is required for the optional Blender converter')
        from blender.portraits import convert, layout
        for n in convert.SIZES:
            for woman in (False, True):
                takes = [Image.new('L', (n, n), i + 1) for i in range(6)]
                parts = list(convert.parts(takes, woman))
                # The brow and glasses must move together, not with the nose
                # or hair, even when the smaller sitting is raised in frame.
                landmarks = [(0, 65, 1), (7, 52, 5), (12, 48, 5), (5, 43.5, 5),
                             (0, 39, 11), (5, 32, 13)]
                if woman:
                    landmarks.append((13, 24, 1))  # Long curl below the jaw.
                for x, z, part in landmarks:
                    u, v = layout.fit(woman, x, z)
                    point = (round((40+u)*n/80), round((80-v)*n/80))
                    hits = [i for i in (1, 5, 11, 13) if parts[i].getpixel(point)]
                    self.assertEqual(hits, [part], (n, woman, point))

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

    def test_building_cells_masks_and_default_reset(self):
        try:
            from PIL import Image, ImageDraw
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
            shapes = art.street_shapes()
            for piece, shape in (convert.NAVE | convert.STATION | convert.TOWER).items():
                self.assertGreater(convert.mask(shape).count(255), convert.mask(shapes[piece]).count(255))
                shapes[piece] = shape
            shapes.update(convert.FENCE | convert.PLINTH)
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
            counts = {p: n for m, n in layout.VARIED.items() for p, _, _ in layout.cells(m)}
            self.assertCountEqual([row[0] for row in whole], counts.keys())
            appended = [p for row in whole for p in row[1:]]
            self.assertCountEqual(appended, range(len(original[0])//1028, len(rendered[0])//1028))
            masks = (tiles / 'street-masks.tsv').read_text().splitlines()
            self.assertEqual(len(masks), len(rendered[0])//1028)
            for row in whole:
                self.assertEqual(len(row), counts[row[0]])
                for k, p in enumerate(row):
                    self.assertEqual(masks[p], f'{p}\t{shapes[row[0]]}')
                    start = 1028*p
                    ink = next(i for i in rendered[0][start:start+1024] if i)
                    self.assertEqual(rendered[1].splitlines()[3+ink], f'100 40 {30+30*k}'.encode())
                    shapes[p] = shapes[row[0]]
            self.assertCountEqual([p for group in groups for p in group], [p for p, _, _ in layout.cells('water')])
            for group in groups:
                self.assertGreater(len(group), 1)
                self.assertEqual(len({shapes[p] for p in group}), 1)
            expected = bytearray(original[0])
            expected.extend(bytes(len(appended)*1028))
            for row in whole:
                for p in row[1:]:
                    start = 1028*row[0]
                    expected[p*1028+1024:p*1028+1028] = original[0][start+1024:start+1028]
            for piece in ids.union(appended):
                start = piece * 1028
                pixels = rendered[0][start:start+1024]
                mask = convert.mask(shapes[piece])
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
            self.assertEqual(rendered[0], expected)  # includes metadata and every other ID
            self.assertEqual(convert.mask('cut_1_0_b').count(255), 768)
            self.assertEqual(convert.mask('cut_-1_64_a').count(255), 784)
            mark = rendered[0][1593 * 1028 + 16*32 + 16]
            self.assertEqual(rendered[1].splitlines()[3+mark], b'0 240 0')
            art.make(root, building_pngs=root)
            self.assertEqual(rendered, (street.read_bytes(), street_palette.read_bytes()))
            art.make(root)
            self.assertFalse(street_palette.exists())
            self.assertFalse(variants.exists())
            self.assertEqual(original, (street.read_bytes(), palette.read_bytes()))
            Image.new('RGBA', (layout.WIDTH * scale, layout.HEIGHT * scale)).save(root / 'shop.png')
            with self.assertRaisesRegex(ValueError, 'does not cover'):
                art.make(root, building_pngs=root)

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
            art.make(root, overhead_pngs=pngs)
            palette = (tiles / 'map.pal').read_text(encoding='ascii').splitlines()
            self.assertEqual((root / 'Graphics' / 'game.pal').read_bytes(), game_palette)
            self.assertEqual(len(palette), 259)
            base = (game_palette.decode('ascii').splitlines())
            for slot in (0, 32, 43, 63, 192, 255):
                self.assertEqual(palette[3 + slot], base[3 + slot])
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
            self.assertEqual(set(roofs[2 * 19 * 400 + 400:2 * 19 * 400 + 800]), {0})   # road: fully tinted
            self.assertEqual(roofs[2 * 18 * 400:2 * 18 * 400 + 400], roofs[2 * 18 * 400 + 400:2 * 18 * 400 + 800])
            rail = roofs[2 * 61 * 400:2 * 61 * 400 + 400]
            self.assertEqual(rail[0], 0)
            self.assertEqual(set(rail[:5]), {0})
            self.assertNotEqual(rail[10], 0)
            # the rest of the generated banks is left as it was
            self.assertEqual(roofs[2 * layout.ROOFS * 400:], before['mediumroofs.tyl'][2 * layout.ROOFS * 400:])
            borders = after['medborders.tyl']
            self.assertEqual(borders[:4], before['medborders.tyl'][:4])
            self.assertEqual(borders[4 + layout.BORDERS * 400:], before['medborders.tyl'][4 + layout.BORDERS * 400:])
            self.assertEqual(after['lowborders.tyl'][4 + layout.LOWBORDERS * 1024:], before['lowborders.tyl'][4 + layout.LOWBORDERS * 1024:])
            self.assertTrue(set(after['maptiles.tyl']) <= own and 0 not in after['maptiles.tyl'])
            # lots keep their rim opaque over a tint, water and landmarks are never tinted
            eco = after['EcoOverlay.tyl']
            self.assertEqual(eco[5 * 1024:6 * 1024].count(0) > 0, True)
            self.assertEqual(eco[19 * 1024:20 * 1024], after['maptiles.tyl'][19 * 1024:20 * 1024])
            # repeatable, and the default pack comes back when the flag is dropped
            art.make(root, overhead_pngs=pngs)
            self.assertEqual(after, {name: (tiles / name).read_bytes() for name in files})
            # Old kits leave the spare roof pairs alone. A complete variant
            # row uses three of those pairs and repeats the base overlay cut.
            table = tiles / 'roof-variants.tsv'
            self.assertFalse(table.exists())
            base, ids = next(iter(layout.VARIANTS.items()))
            self.assertLess(max(max(row) for row in layout.VARIANTS.values()), len(roofs)//800)
            for n in ids:
                (pngs / layout.roof_name(n)).write_bytes((pngs / layout.roof_name(base)).read_bytes())
            art.make(root, overhead_pngs=pngs)
            self.assertEqual(list(map(int, table.read_text().split())), [base, *ids])
            varied = (tiles / 'mediumroofs.tyl').read_bytes()
            for n in ids:
                self.assertEqual(varied[n*800:n*800+800], varied[base*800:base*800+800])
            art.make(root)
            self.assertFalse(table.exists())
            self.assertEqual(before, {name: (tiles / name).read_bytes() for name in files})
            self.assertFalse((tiles / 'map.pal').exists())
            Image.new('RGBA', (layout.ROOF_SIZE * scale, layout.ROOF_SIZE * scale)).save(pngs / layout.roof_name(3))
            with self.assertRaisesRegex(ValueError, 'holes'):
                art.make(root, overhead_pngs=pngs)
            (pngs / layout.roof_name(3)).write_bytes(b'')
            with self.assertRaises(Exception):
                art.make(root, overhead_pngs=pngs)

    def test_vehicle_turntables_and_shadow_indices(self):
        try:
            from PIL import Image, ImageDraw
        except ImportError:
            self.skipTest('Pillow is required for the optional Blender converter')
        from blender.vehicles import convert, layout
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
            self.assertEqual(len(cars), len(flat) + shadows_count + extra * layout.DIRECTIONS)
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
            self.assertEqual(used, len(cars))
            # The police car keeps its one look, and every type that has turntables also keeps its plain one.
            self.assertNotIn(13, convert.VARIANTS)
            self.assertTrue(set(convert.VARIANTS) <= set(convert.TYPES))
            art.make(root, root)
            self.assertEqual(rendered, (bank.read_bytes(), palette.read_bytes(), shadows.read_bytes()))
            art.make(root)
            self.assertFalse(shadows.exists())
            self.assertFalse(variants.exists())
            self.assertEqual(original, (bank.read_bytes(), palette.read_bytes()))

    def test_walk_plant_matches_street_step(self):
        import math
        from blender.people import layout
        from blender.vehicles.layout import SCALE
        for d in range(layout.DIRECTIONS):
            travel = 2 * layout.LEG * SCALE * math.sin(layout.walk_swing(d, SCALE))
            yaw = layout.yaw(d)
            # A planted ankle cancels the anchor's movement in each view axis.
            dx, dy = travel * math.cos(yaw), travel * math.sin(yaw) / 2
            self.assertAlmostEqual(abs(dx), 2 if d % 2 else 4 if d % 4 else 0)
            self.assertAlmostEqual(abs(dy), 1 if d % 2 else 0 if d % 4 else 2)

    def test_people_pose_blocks_anchor_and_default_reset(self):
        try:
            from PIL import Image, ImageDraw
        except ImportError:
            self.skipTest('Pillow is required for the optional Blender converter')
        from blender.people import convert, layout
        from blender.vehicles import convert as vehicles
        self.assertFalse(set(convert.INKS) & set(vehicles.INKS))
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
            art.make(root)
            self.assertFalse(poses.exists())
            self.assertEqual(original, [p.read_bytes() for p in paths])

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
        body = [n for n in ast.parse(source).body if isinstance(n, ast.Assign) and n.targets[0].id == 'PAINTS']
        scope = {}
        exec(compile(ast.Module(body, []), 'render.py', 'exec'), scope)
        from blender.vehicles import convert, layout
        cars = [m for m in layout.MODELS if m not in layout.PROPS]
        self.assertEqual(set(scope['PAINTS']), set(cars))
        for repainted, count in layout.REPAINTS.items():
            colours = [scope['PAINTS'][repainted if k == 0 else f'{repainted}{k}'] for k in range(count + 1)]
            self.assertEqual(len(set(colours)), len(colours), repainted)
        # types 16 and 18 got body styles of their own; the taxi is one of the saloon's turntables
        self.assertEqual((convert.TYPES[16], convert.TYPES[18]), ('crates', 'van'))
        self.assertIn('taxi', convert.VARIANTS[9])
        for models in convert.VARIANTS.values():
            self.assertTrue(set(models) <= set(cars))

    def test_people_outfits_are_distinct_and_seeded(self):
        try:
            import bpy  # noqa: F401
            self.skipTest('needs plain Python, not Blender')
        except ImportError:
            pass
        import ast
        source = (pathlib.Path(__file__).parent / 'blender/people/render.py').read_text(encoding='utf-8')
        tree = ast.parse(source)
        wanted = {'COLOURS', 'LISTS', 'ORIGINAL', 'SKIN', 'HAIR', 'outfit'}
        body = [n for n in tree.body if (isinstance(n, ast.Assign) and n.targets[0].id in wanted)
                or (isinstance(n, ast.FunctionDef) and n.name in wanted)]
        scope = {'random': __import__('random')}
        exec(compile(ast.Module(body, []), 'render.py', 'exec'), scope)
        from blender.people import layout
        for model in layout.MODELS:
            looks = [scope['outfit'](model, k) for k in range(layout.VARIANTS)]
            self.assertEqual(looks, [scope['outfit'](model, k) for k in range(layout.VARIANTS)])
            for key in ('cloth', 'skin', 'hair'):
                self.assertEqual(len({l[key] for l in looks}), layout.VARIANTS, (model, key))
            self.assertEqual(looks[0]['cloth'], scope['ORIGINAL'][model]['cloth'])
            for l in looks:
                for name in (l['cloth'], l['hat'], l['band'], l['trim'], l['pants'], l['skin'], l['hair']):
                    self.assertIn(name, scope['COLOURS'])
        hats = {scope['outfit'](m, k)['style'] for m in layout.MODELS for k in range(layout.VARIANTS)}
        self.assertTrue({'fedora', 'wide', 'flat', 'cloche'} <= hats)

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
            self.assertEqual(metadata, {'generated': 'procedural-v1'})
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
            self.assertEqual(set(after), set(before))
            changed = {str(p).replace('\\', '/') for p in after if after[p] != before[p]}
            banks = {r: sorted({f for f, _ in {**layout.SPRITES[r], **layout.page_sprites(r)}}) for r in layout.SETS}
            expected = {f'Graphics/Interface/{r}/{n}' for r in layout.SETS for n in [layout.FILE_NAMES[f] for f in banks[r]] + ['Newspaper.bmp']}
            if layout.flags_covered():
                expected.add('Graphics/Menu/' + layout.FLAGS_FILE)
                flags = read_bank(after[pathlib.Path('Graphics', 'Menu', layout.FLAGS_FILE)])
                self.assertEqual(len(set(flags[4][6])), 5)
            expected |= {'Graphics/Interface/800/Newspaper1024.bmp', 'Graphics/Menu/Menu Buttons.spr'}
            card_font = 'Graphics/Interface/800/Font.spr'
            expected.add(card_font)
            cards = read_bank(after[pathlib.Path(card_font)])
            self.assertEqual(len(cards), 256)
            self.assertNotEqual(cards[ord('a')], cards[ord('A')])
            self.assertLess(cards[ord('i')][0], cards[ord('m')][0])
            self.assertIn(255, cards[ord('g')][6][-5:])
            for role, size in [('TITLE', (16,25)), ('HEADLINE', (14,32))]:
                name = f'Graphics/Interface/800/SP_{role}_FONT.spr'
                expected.add(name)
                glyphs = read_bank(after[pathlib.Path(name)])
                self.assertEqual(len(glyphs), 256)
                self.assertEqual(glyphs[65][:2], size)
                self.assertEqual(set(glyphs[65][6]), {0,255})
            expected |= {str(p).replace('\\', '/') for p in before if p.suffix == '.bmp' and 'Menu' in p.parts}
            self.assertEqual(changed, expected)
            frames, buttons = [read_bank(path.read_bytes()) for path in dialog]
            self.assertEqual(frames[2][:2], (32,21))
            self.assertEqual(frames[3][:2], (4,32))
            self.assertEqual(buttons[10][:6], read_bank(original_dialog[1])[10][:6])
            self.assertEqual(buttons[14], read_bank(original_dialog[1])[14])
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
            Image.new('RGB', layout.MENU_SIZE, (78,23,42)).save(pngs / layout.menu_page_name('details'))
            generate(pngs)
            updated = files()
            details = updated[pathlib.Path('Graphics/Menu/Change Details.bmp')]
            fallback = updated[pathlib.Path('Graphics/Menu/Load Game.bmp')]
            self.assertEqual(details[54:1078], fallback[54:1078])
            self.assertNotEqual(details[1078:], fallback[1078:])
            generate()
            self.assertEqual(files(), before)
            self.assertEqual([path.read_bytes() for path in dialog], original_dialog)
            Image.new('RGBA', (5, 5)).save(pngs / layout.MENU_MAIN_NAME)
            with self.assertRaisesRegex(ValueError, 'expected'):
                generate(pngs)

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
                kind = catalog.entry(file, layout.index_800(res, file, index), w, h)[0]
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
