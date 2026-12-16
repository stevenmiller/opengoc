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
            for module in layout.MODULES:
                size = (layout.WIDTH * scale, layout.height(module) * scale)
                image = Image.new('RGBA', size, (100, 40, 30, 255))
                if module == 'shop':
                    # Interior of column 1, top full cell, half a row higher than column 0.
                    ImageDraw.Draw(image).rectangle(tuple(n * scale for n in (40, 72, 55, 87)), (0, 240, 0, 255))
                image.save(root / f'{module}.png')
                ids.update(piece for piece, _, _ in layout.cells(module))
            self.assertTrue(set(range(1583, 1605)) <= ids)
            art.make(root, building_pngs=root)
            street_palette = tiles / 'street.pal'
            self.assertEqual(palette.read_bytes(), original[1])
            rendered = street.read_bytes(), street_palette.read_bytes()
            shapes = art.street_shapes()
            variants = tiles / 'street-variants.tsv'
            groups = [list(map(int, line.split())) for line in variants.read_text().splitlines()]
            self.assertCountEqual([p for group in groups for p in group], [p for p, _, _ in layout.cells('water')])
            for group in groups:
                self.assertGreater(len(group), 1)
                self.assertEqual(len({shapes[p] for p in group}), 1)
            expected = bytearray(original[0])
            for piece in ids:
                start = piece * 1028
                pixels = rendered[0][start:start+1024]
                self.assertEqual(bytes(255 if p else 0 for p in pixels), convert.mask(shapes[piece]))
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
            art.make(root)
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
            def __init__(self, cells):
                self.cells, self.boxes = tuple(cells), []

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
            for name in layout.MODULES:
                if not surfaces.is_ground(name):
                    continue
                m = Recorder(layout.cells(name))
                marks.clear()
                surfaces.BUILDERS[surfaces.base(name)](m)
                for (cx, cy), found in marks.items():
                    for kind, boxes in found:
                        kinds.add(kind)
                        ground_marks += 1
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
        self.assertGreater(ground_marks, 100)
        self.assertGreater(len(signatures), 100)
        self.assertEqual(kinds, {'oil', 'patch', 'crack', 'scuff', 'manhole', 'hairline'})
        # seeded: the same pieces give the same wear
        a, b = Recorder(layout.cells('kerb_s')), Recorder(layout.cells('kerb_s'))
        surfaces.BUILDERS['kerb_s'](a)
        surfaces.BUILDERS['kerb_s'](b)
        self.assertEqual(a.boxes, b.boxes)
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


if __name__ == '__main__':
    unittest.main()
