#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Build an invented actor and map art pack without reading game data."""
import argparse
import json
import pathlib
import struct

import make_placeholder_pack

DIRECTIONS = 8
VEHICLE_DIRECTIONS = 16
FRAMES = 4
VEHICLE_FRAMES = 8
PEOPLE_ANIMS = 256
VEHICLE_TYPES = 64
VEHICLE_ANIMS = 256
SIZE = 32
LOOK_COUNT = 65536
LOOK_VARIANTS = 4
LOOK_GROUPS = 8
LOOK_GROUP_MEMBERS = 256
DIGITIZED = ('light', 'medium', 'strong')
CITY_SATURATION = .80  # Street masonry and the summer tree kit; 1 keeps the full colour.
BRICK_SATURATION = 1  # Red brick inks stay a clear red, as the original street's brick is.

# Plan categories supplied as IDs and class names; these contain no image data.
PLAN_CLASSES = {
    0: 'industrial_block',
    **dict.fromkeys((1, 2, 3, 15, 16, 17, 18), 'city_block_roof'),
    **dict.fromkeys((4, 6, 7, 8, 9, *range(42, 58)), 'landmark_icon'),
    **dict.fromkeys((5, 68, 69, 70), 'park_with_wall_edge'),
    **dict.fromkeys(range(10, 15), 'warehouse_roof'),
    19: 'water',
    **dict.fromkeys(range(20, 25), 'water_edge'),
    **dict.fromkeys((*range(25, 34), *range(62, 68)), 'grass_lot'),
    **dict.fromkeys(range(34, 37), 'road'),
    37: 'road_curb',
    **dict.fromkeys((*range(38, 42), *range(58, 61)), 'rail_with_buildings'),
    61: 'rail_dark',
    **dict.fromkeys(range(71, 80), 'unused'),
}


def framed_bank(records):
    offset = 4 + 16 * len(records)
    out = bytearray(struct.pack('<I', len(records)))
    for (w, h, x, y, fw, fh), image in records:
        assert len(image) == w * h
        out.extend(struct.pack('<hhhhhhI', w, h, x, y, fw, fh, offset))
        offset += len(image)
    for _, image in records:
        out.extend(image)
    return bytes(out)


def square(image):
    return (SIZE, SIZE, 0, 0, SIZE, SIZE), image


def bank(images):
    return framed_bank([square(image) for image in images])


def person(direction, frame, variant=0):
    p = bytearray(SIZE * SIZE)
    def rect(x0, y0, x1, y1, colour):
        for y in range(y0, y1):
            for x in range(x0, x1):
                if 0 <= x < SIZE and 0 <= y < SIZE:
                    p[y * SIZE + x] = colour
    rect(13, 3, 19, 9, 210)
    rect(11, 9, 21, 21, 80 + variant * 4)
    rect(9, 11, 11, 20, 210)
    rect(21, 11, 23, 20, 210)
    shift = (-2, -1, 1, 2)[frame]
    rect(12 + shift, 21, 15 + shift, 29, 160)
    rect(17 - shift, 21, 20 - shift, 29, 160)
    rect(14 + (direction % 3) - 1, 5, 16 + (direction % 3) - 1, 7, 250)
    if direction >= 4:
        rect(12, 3, 20, 5, 160)
    return bytes(p)


def vehicle(kind, direction):
    p = bytearray(SIZE * SIZE)
    for y in range(6, 26):
        for x in range(5, 27):
            xx, yy = x - 16, y - 16
            if direction % 4 in (1, 3):
                inside = abs(xx + yy) < 13 and abs(xx - yy) < 10
            elif direction % 4 == 0:
                inside = abs(xx) < 8 and abs(yy) < 11
            else:
                inside = abs(xx) < 11 and abs(yy) < 8
            if inside:
                p[y * SIZE + x] = 40 + kind % 16 * 5
            if inside and abs(xx) < 4 and abs(yy) < 4:
                p[y * SIZE + x] = 220
            if inside and ((abs(xx) in (6, 7) and abs(yy) in (6, 7)) if direction % 4 == 0 else (abs(xx) in (8, 9) and abs(yy) in (5, 6))):
                p[y * SIZE + x] = 160
    return bytes(p)


def description():
    # The parser expands this versioned procedural rule into the actor metadata. Repeating every
    # vehicle frame dominated the old JSON tree. v2 = the pictures of v1 plus our own timing rules
    # for the simulation (animation lengths and steps, door parts, manoeuvres): docs/status/stage5-step10.md.
    return {'generated': 'procedural-v2'}


def patterned_tile(number, size=SIZE):
    """Invent six tile designs; numeric IDs are not known terrain mappings."""
    pixels = bytearray(size * size)
    kind = number % 6
    for y in range(size):
        for x in range(size):
            if kind == 0:  # road and lane marks
                colour = 32 if not (abs(x - size // 2) < 2 and y % 12 < 6) else 33
            elif kind == 1:  # staggered paving stones
                colour = 35 if y % 8 == 0 or (x + (y // 8 % 2) * 8) % 16 == 0 else 34
            elif kind == 2:  # grass
                colour = 37 if (x * 13 + y * 7) % 23 < 3 else 36
            elif kind == 3:  # water ripples
                colour = 39 if (y + (x // 5) % 2) % 7 == 0 else 38
            elif kind == 4:  # masonry
                colour = 41 if y % 8 == 0 or (x + (y // 8 % 2) * 8) % 16 == 0 else 40
            else:  # overlapping roof shingles
                colour = 43 if y % 6 == 0 or (x + (y // 6 % 2) * 4) % 8 == 0 else 42
            pixels[y * size + x] = colour
    return bytes(pixels)


def street_shapes():
    shapes = {}
    table = pathlib.Path(__file__).with_name('street_tile_shapes.tsv')
    for line in table.read_text(encoding='utf-8').splitlines():
        first, last, name = line.split('\t')
        for i in range(int(first), int(last) + 1):
            shapes[i] = name
    return shapes


def street_mask_file(count):
    shapes = street_shapes()
    return ''.join(f'{i}\t{shapes.get(i, "empty")}\n' for i in range(count))


def street_classes():
    classes = {}
    table = pathlib.Path(__file__).with_name('street_tile_classes.tsv')
    for line in table.read_text(encoding='utf-8').splitlines():
        first, last, kind = line.split('\t')
        for i in range(int(first), int(last) + 1):
            classes[i] = kind
    return classes


def street_tile(kind):
    p = bytearray(SIZE * SIZE)
    for y in range(SIZE):
        for x in range(SIZE):
            if kind == 'asphalt':
                colour = 32 if (x * 13 + y * 7) % 17 else 35
            elif kind in ('pavement', 'kerb_or_edge'):
                colour = 35 if (x + 2 * y) % 16 == 0 or (x - 2 * y) % 16 == 0 else 34
                if kind == 'kerb_or_edge' and y % 12 < 3: colour = 33
            elif kind in ('wood', 'wood_beam', 'wood_plank'):
                colour = 41 if y % 8 == 0 or (x + y) % 17 == 0 else 40
            elif kind in ('roof_tile', 'wall_brick'):
                colour = 41 if y % 8 == 0 or (x + (y // 8 % 2) * 8) % 16 == 0 else 40
            elif kind in ('wall_stone', 'stone_wall', 'roof_flat'):
                colour = 35 if y % 8 == 0 or (x + (y // 8 % 2) * 8) % 16 == 0 else 34
            elif kind in ('roof_slate', 'wall_dark', 'metal_rail', 'interior'):
                colour = 35 if y % 6 == 0 else 32
            elif kind == 'rubble':
                colour = 35 if (x * 5 + y * 11) % 13 < 4 else 34
            else:
                colour = 34
            p[y * SIZE + x] = colour
    return bytes(p)


def plan_tile(number):
    """Draw a block icon without using installed graphics."""
    kind = PLAN_CLASSES.get(number, 'unused')
    p = bytearray([34] * (SIZE * SIZE))
    def rect(x0, y0, x1, y1, colour):
        for y in range(max(y0, 0), min(y1, SIZE)):
            for x in range(max(x0, 0), min(x1, SIZE)):
                p[y * SIZE + x] = colour
    if kind in ('water', 'water_edge'):
        rect(0, 0, 32, 32, 38)
        for y in range(3, 32, 8):
            for x in range(0, 32, 8): rect(x, y, x + 5, y + 1, 39)
        if kind == 'water_edge':
            if number in (20, 23, 24): rect(0, 0, 32, 3, 34)
            if number in (21, 23): rect(0, 0, 3, 32, 34)
            if number in (22, 24): rect(29, 0, 32, 32, 34)
    elif kind in ('grass_lot', 'park_with_wall_edge'):
        rect(0, 0, 32, 32, 36)
        for y in range(1, 32, 5):
            for x in range((y * 3) % 7, 32, 7): rect(x, y, x + 1, y + 2, 37)
        if kind == 'park_with_wall_edge' or number % 2: rect(0, 0, 32, 3, 34)
    elif kind in ('road', 'road_curb', 'rail_with_buildings', 'rail_dark'):
        rect(0, 0, 32, 32, 32)
        if kind.startswith('rail'):
            for x in (12, 19): rect(x, 0, x + 2, 32, 34)
            for y in range(0, 32, 7): rect(10, y, 22, y + 2, 33)
        else:
            for y in range(0, 32, 12): rect(15, y, 17, y + 6, 33)
            if kind == 'road_curb': rect(0, 0, 3, 32, 34)
    elif kind == 'landmark_icon':
        rect(0, 0, 32, 32, 34); rect(5, 5, 27, 27, 40 + number % 4)
        rect(14, 8, 18, 24, 33); rect(8, 14, 24, 18, 33)
        for bit in range(6):
            if number & (1 << bit): rect(7 + bit * 3, 22, 9 + bit * 3, 25, 39)
    elif kind != 'unused':
        rect(0, 0, 32, 32, 34)
        for y in (3, 17):
            for x in (3, 17):
                rect(x, y, x + 12, y + 12, 40 if kind == 'industrial_block' else 42)
                if kind == 'warehouse_roof':
                    for xx in range(x, x + 12, 4): rect(xx, y, xx + 2, y + 12, 38)
                else:
                    rect(x + 2, y + 5, x + 10, y + 7, 43)
    return bytes(p)


def roof_tile(number):
    """Independent roof silhouettes and vents; no installed pixels are used."""
    size = 20
    p = bytearray([34] * (size * size))
    for y in range(2, 18):
        for x in range(2, 18):
            if x in (2, 17) or y in (2, 17): colour = 43
            elif y == 9: colour = 33
            else: colour = 40 if number % 3 == 0 else 42
            if (x + y + number) % 9 == 0: colour = 43
            p[y * size + x] = colour
    if number % 2:
        for y in range(5, 8):
            for x in range(12, 15): p[y * size + x] = 35
    return bytes(p)


def make(root, vehicle_pngs=None, people_pngs=None, building_pngs=None, overhead_pngs=None, portrait_pngs=None,
         ui_pngs=None, damage_pngs=None, cursor_pngs=None, traffic_layout=None, font_metrics=None, shopfront_pngs=None,
         tree_pngs=None, illustrated_trio=False, painted_trio=None, tailored_trio=None, tailored_accountant=None,
         tailored_counsel=None, tailored_rivals=None, tailored_newspaper=None, tailored_options=None,
         tailored_stats=None, tailored_map=False, pixel_tabs=False, digitized_tabs=None, opus_tabs=None,
         opus_buildings=None):
    if opus_tabs is not None:
        if ui_pngs is None:
            raise ValueError('--opus-tabs requires --ui-pngs')
        if pixel_tabs or digitized_tabs is not None:
            raise ValueError('choose only one tab treatment')
    if opus_buildings is not None:
        if building_pngs is None:
            raise ValueError('--opus-buildings requires --building-pngs')
        if shopfront_pngs is not None:
            raise ValueError('--opus-buildings has its own shopfronts: leave out --shopfront-pngs')
    if digitized_tabs is not None:
        if ui_pngs is None:
            raise ValueError('--digitized-tabs requires --ui-pngs')
        if pixel_tabs:
            raise ValueError('choose only one tab treatment')
        if digitized_tabs not in DIGITIZED:
            raise ValueError('unknown digitized tab strength')
    if pixel_tabs and ui_pngs is None:
        raise ValueError('--pixel-tabs requires --ui-pngs')
    if tree_pngs is not None and vehicle_pngs is None:
        raise ValueError('--tree-pngs requires --vehicle-pngs')
    if sum((illustrated_trio, painted_trio is not None, tailored_trio is not None)) > 1:
        raise ValueError('choose only one trio')
    if tailored_map and ui_pngs is None:
        raise ValueError('--tailored-map requires --ui-pngs')
    if tailored_stats is not None and ui_pngs is None:
        raise ValueError('--tailored-stats requires --ui-pngs')
    if tailored_options is not None and ui_pngs is None:
        raise ValueError('--tailored-options requires --ui-pngs')
    if tailored_newspaper is not None and ui_pngs is None:
        raise ValueError('--tailored-newspaper requires --ui-pngs')
    if tailored_rivals is not None and ui_pngs is None:
        raise ValueError('--tailored-rivals requires --ui-pngs')
    if tailored_counsel is not None and ui_pngs is None:
        raise ValueError('--tailored-counsel requires --ui-pngs')
    if tailored_accountant is not None and ui_pngs is None:
        raise ValueError('--tailored-accountant requires --ui-pngs')
    if tailored_trio is not None and ui_pngs is None:
        raise ValueError('--tailored-trio requires --ui-pngs')
    if painted_trio is not None and ui_pngs is None:
        raise ValueError('--painted-trio requires --ui-pngs')
    if illustrated_trio and ui_pngs is None:
        raise ValueError('--illustrated-trio requires --ui-pngs')
    if shopfront_pngs is not None and building_pngs is None:
        raise ValueError('--shopfront-pngs requires --building-pngs')
    if damage_pngs is not None and building_pngs is None:
        raise ValueError('--damage-pngs needs the street palette from --building-pngs')
    root = pathlib.Path(root)
    graphics = root / 'Graphics'
    graphics.mkdir(parents=True, exist_ok=True)
    cars = [vehicle(t, d) for t in range(VEHICLE_TYPES) for d in range(VEHICLE_DIRECTIONS)]
    actors = description()
    if traffic_layout is not None:
        if overhead_pngs is None or not any(overhead_pngs.glob('traffic-*.png')):
            raise ValueError('--traffic-layout requires overhead traffic renders')
        actors['simulation'] = 'install'
    (root / 'actors.json').write_text(json.dumps(actors), encoding='utf-8')
    tiles = graphics / ('Map' + ' Graphics')
    tiles.mkdir(parents=True, exist_ok=True)
    (tiles / 'maptiles.tyl').write_bytes(b''.join(plan_tile(i) for i in range(80)))
    (tiles / 'EcoOverlay.tyl').write_bytes(b''.join(plan_tile(i) for i in range(80)))
    (tiles / 'lowborders.tyl').write_bytes(struct.pack('<I', 256) + b''.join(patterned_tile(i) for i in range(256)))
    classes = street_classes()
    tiles_by_kind = {kind: street_tile(kind) for kind in set(classes.values()) | {'other'}}
    (tiles / 'locations.tyl').write_bytes(b''.join(tiles_by_kind[classes.get(i, 'other')] + struct.pack('<HH', 4 << 13, 0) for i in range(8192)))
    (tiles / 'street-masks.tsv').write_text(street_mask_file(8192), encoding='ascii')
    (tiles / 'mediumroofs.tyl').write_bytes(b''.join(roof_tile(i // 2) for i in range(512)))
    (tiles / 'medborders.tyl').write_bytes(struct.pack('<I', 13) + b''.join(patterned_tile(i, 20) for i in range(13)))
    (graphics / 'MEDMAP_VEHICLES.spr').write_bytes(bank([vehicle(i // DIRECTIONS, i % DIRECTIONS) for i in range(256)]))
    (graphics / 'Headquarters.spr').write_bytes(bank([vehicle(i, i % DIRECTIONS) for i in range(256)]))
    colours = [(i, i, i) for i in range(256)]
    colours[32:44] = [(55, 59, 63), (235, 213, 127), (172, 165, 146), (112, 108, 101), (73, 137, 64), (109, 174, 73), (47, 105, 156), (101, 168, 204), (156, 91, 69), (95, 65, 57), (125, 68, 55), (76, 49, 46)]
    panel = colours.copy()
    poses = graphics / 'people-poses.txt'
    if people_pngs is not None:
        from blender.people import convert
        people = convert.bodies(people_pngs, colours, LOOK_VARIANTS, DIRECTIONS, FRAMES)
        (graphics / 'shadow.spr').write_bytes(framed_bank([convert.shadow()]))
        order = convert.layout.POSES
        if any(people_pngs.glob('*-run-*.png')):
            order += ('run',)
            people.extend(convert.runners(people_pngs, colours))
            if any(people_pngs.glob('*-walk[12]-*.png')):
                order += convert.layout.WALK[1:]
                for pose in convert.layout.WALK[1:]:
                    people.extend(convert.runners(people_pngs, colours, pose))
                # Two more blocks give the run its own twelve-picture stride.
                if any(people_pngs.glob('*-run[12]-*.png')):
                    order += convert.layout.RUN[1:]
                    for pose in convert.layout.RUN[1:]:
                        people.extend(convert.runners(people_pngs, colours, pose))
                    # Last, the chalk line that stays on the ground after a death (people/chalk_pose.py).
                    if any(people_pngs.glob('chalk-*.png')):
                        order += ('outline',)
                        people.extend(convert.outlines(people_pngs))
                        # Then burning, kneeling, lying and sitting (people/layout.py ACTS).
                        if any(people_pngs.glob('*-sit-*.png')):
                            order += convert.layout.ACTS
                            for pose in convert.layout.ACTS:
                                people.extend(convert.acts(people_pngs, colours, pose))
                        if any(people_pngs.glob('*-smoke0-*.png')):
                            order += convert.layout.EXTRA
                            for pose in convert.layout.EXTRA:
                                people.extend(convert.acts(people_pngs, colours, pose))
                            convert.check_actions(people, order)
                        # Last of all, the blood of the falls and the dead (people/blood.py).
                        if any(people_pngs.glob('pool-*.png')):
                            order += convert.layout.BLOOD
                            for kind in convert.layout.BLOOD:
                                people.extend(convert.blood(people_pngs, colours, kind))
        # A production kit includes the blood overlays. Do not ship an
        # old render cache without the actions, even if all gestures are absent.
        if any(people_pngs.glob('pool-*.png')) and not set(convert.layout.EXTRA).issubset(order):
            raise ValueError('render the complete people action bank before packing')
        poses.write_text(' '.join(order) + '\n', encoding='ascii')
    else:
        poses.unlink(missing_ok=True)
        (graphics / 'shadow.spr').write_bytes(make_placeholder_pack.art_bank())
        people = [square(person(d, f, variant)) for variant in range(LOOK_VARIANTS)
                  for d in range(DIRECTIONS) for f in range(FRAMES)]
    (graphics / 'PlaceholderPeople.spr').write_bytes(framed_bank(people))
    records = [square(image) for image in cars]
    shadows = graphics / 'vehicle-shadows.tsv'
    effects_table = graphics / 'street-effects.tsv'
    masonry = []
    if building_pngs is not None:
        from blender import extras
        from blender.buildings import convert as buildings
        buildings.replace(tiles, colours, building_pngs, street_shapes(), damage_pngs, shopfront_pngs)
        if opus_buildings is not None:
            from blender.buildings_opus import convert as second_set
            second_set.replace(tiles, colours, opus_buildings)
    damage = graphics / 'Damage.dat'
    if damage_pngs is not None:
        from blender.buildings import damage_convert
        pile = damage_convert.pile(damage_pngs, colours)
        records[31*VEHICLE_DIRECTIONS:32*VEHICLE_DIRECTIONS] = [pile] * VEHICLE_DIRECTIONS
        damage.write_bytes(damage_convert.overlays(colours))
    else:
        damage.unlink(missing_ok=True)
    if building_pngs is not None:
        # Grade the finished inks, not each roof and wall. Leave the separate
        # lawn ramp alone so the park keeps its contrast against the crowns.
        masonry = buildings.INKS[:-8] if buildings.varied_lawn(building_pngs) else buildings.INKS
        bricks = [i for i in masonry + buildings.ACCENTS if extras.brick_red(colours[i])]
        extras.grade(colours, [i for i in masonry + buildings.ACCENTS if i not in bricks], CITY_SATURATION)
        extras.grade(colours, bricks, BRICK_SATURATION)
    # Keep street inks independent of the panel, including actor-only builds with city controls.
    city = ui_pngs is not None and (pathlib.Path(ui_pngs) / 'city').is_dir()
    own_streets = building_pngs is not None or city
    if vehicle_pngs is not None:
        from blender.vehicles import convert as vehicles
        inks = vehicles.INKS if building_pngs is None else buildings.VEHICLE_INKS
        from blender.vehicles import flock, furniture
        if tree_pngs is None and furniture.has_tree_renders(vehicle_pngs):
            tree_pngs = vehicle_pngs
        summer = tree_pngs is not None
        other = inks[:-len(furniture.GREENS)] if summer else inks
        table, variants = vehicles.replace(records, colours, vehicle_pngs, VEHICLE_DIRECTIONS, other, summer)
        table += furniture.replace(records, vehicle_pngs, colours, inks, VEHICLE_DIRECTIONS, summer)
        if summer:
            shade, forms = furniture.summer_trees(records, tree_pngs, colours, inks, VEHICLE_DIRECTIONS,
                                                  saturation=CITY_SATURATION, masonry=masonry)
            table += shade
            variants += forms
        bird_shadows, poses = flock.replace(records, vehicle_pngs, colours, other, VEHICLE_DIRECTIONS)
        table += bird_shadows
        variants += poses
        # Flashes, flames and marks, after everything that sets a street ink.
        from blender.vehicles import effects
        effects_table.write_text(effects.replace(records, pathlib.Path(vehicle_pngs), colours, other, VEHICLE_DIRECTIONS,
                                                 own_streets, building_pngs is not None), encoding='ascii')
        shadows.write_text(table, encoding='ascii')
        (graphics / 'vehicle-variants.tsv').write_text(variants, encoding='ascii')
    else:
        shadows.unlink(missing_ok=True)
        effects_table.unlink(missing_ok=True)
        (graphics / 'vehicle-variants.tsv').unlink(missing_ok=True)
    (graphics / 'PlaceholderVehicles.spr').write_bytes(framed_bank(records))
    def write_palette(path, palette):
        path.write_text('JASC-PAL\n0100\n256\n' + ''.join(f'{r} {g} {b}\n' for r, g, b in palette), encoding='ascii')

    street_palette = tiles / 'street.pal'
    if own_streets:
        write_palette(street_palette, colours)
        colours = panel
    else:
        street_palette.unlink(missing_ok=True)
    if building_pngs is None:
        (tiles / 'street-variants.tsv').unlink(missing_ok=True)
        (tiles / 'shopfront-variants.tsv').unlink(missing_ok=True)
    write_palette(graphics / 'game.pal', colours)
    # The rooftop and plan pictures (roof, plan and border tiles) have their own 256 colours: only those
    # pictures use them, so the panel, the clock and the street keep theirs.
    map_palette = tiles / 'map.pal'
    (tiles / 'roof-variants.tsv').unlink(missing_ok=True)
    if overhead_pngs is not None:
        from blender.buildings import overhead_convert as overhead
        map_colours = panel.copy()
        overhead.replace(tiles, map_colours, overhead_pngs)
        from blender.buildings import landmark_convert
        landmark_convert.replace(tiles, map_colours, overhead_pngs, framed_bank)
        write_palette(map_palette, map_colours)
    else:
        map_palette.unlink(missing_ok=True)
        for name in ('landmarks.spr', 'landmarks.tsv', 'plan-courts.tyl'):
            (tiles / name).unlink(missing_ok=True)
    portraits = graphics / 'Portraits'
    portrait_palette = portraits / 'portraits.pal'
    if portrait_pngs is not None:
        from blender.portraits import convert as portrait_art
        write_palette(portrait_palette, portrait_art.replace(portraits, portrait_pngs, framed_bank))
    elif portrait_palette.is_file():
        from blender.portraits import layout
        portrait_palette.unlink()
        for size in ('80', '64'):
            for i in range(layout.FACES):
                (portraits / size / f'face-{i}.spr').unlink(missing_ok=True)
            for i in layout.COSTUMES:
                (portraits / size / f'outfit-{i}.spr').unlink(missing_ok=True)
            folder = portraits / size
            if folder.is_dir() and not any(folder.iterdir()):
                folder.rmdir()
        if not any(portraits.iterdir()):
            portraits.rmdir()
    # The interface (organiser frame and toolbar, main menu) replaces entries of the generated placeholder
    # banks and bitmaps, which the placeholder step writes afresh on every run.
    # These optional notices have no placeholder counterparts to overwrite a previous build.
    from ui_art import layout as ui_layout
    print_ui = graphics / 'Interface' / 'print-ui'
    if city:
        print_ui.write_bytes(b'')
    else:
        print_ui.unlink(missing_ok=True)
        for name in ui_layout.CITY_ONLY:
            (root / name).unlink(missing_ok=True)
    for name in ui_layout.NOTICES:
        (graphics / 'Menu' / name).unlink(missing_ok=True)
    for name in (ui_layout.MAIN_MENU, *ui_layout.MENU_PAGES):
        (graphics / 'Menu' / name).with_suffix('.rgb').unlink(missing_ok=True)
    for name in ('office-credits.md', 'weapon-credits.md'):
        if ui_pngs is not None and (pathlib.Path(ui_pngs) / name).is_file():
            (root / name).write_bytes((pathlib.Path(ui_pngs) / name).read_bytes())
        else:
            (root / name).unlink(missing_ok=True)
    pay_layout = graphics / 'Interface' / 'boxed-pay'
    if ui_pngs is not None and (pathlib.Path(ui_pngs) / 'boxed-pay').is_file():
        pay_layout.write_bytes(b'')
    else:
        pay_layout.unlink(missing_ok=True)
    if ui_pngs is not None:
        from ui_art import convert as ui_art
        ui_art.replace(root, ui_pngs, framed_bank, portrait_pngs, building_pngs, font_metrics,
                       illustrated_trio=illustrated_trio, painted_trio=painted_trio, tailored_trio=tailored_trio,
                       tailored_accountant=tailored_accountant, tailored_counsel=tailored_counsel,
                       tailored_rivals=tailored_rivals, tailored_newspaper=tailored_newspaper,
                       tailored_options=tailored_options, tailored_stats=tailored_stats, tailored_map=tailored_map,
                       pixel_tabs=pixel_tabs, digitized_tabs=digitized_tabs, opus_tabs=opus_tabs)
    else:
        for name in ('Desk.bmp', 'DeskProps.rgba', 'DeskClutter.rgba', 'DeskExtras.rgba'):
            (graphics / 'Interface' / '800' / name).unlink(missing_ok=True)
        for res in ui_layout.SETS:
            for name in ('MemberBoard.spr', 'DealerBar.spr', 'StarOutline.spr', 'JailShadow.spr'):
                (graphics / 'Interface' / res / name).unlink(missing_ok=True)
        compact = graphics / 'Interface' / '640' / 'Font.spr'
        if compact.is_file():
            from ui_art import typecase
            from ui_art import window_type
            # Remove our own compact cuts (old or new), not an unrelated font.
            try:
                ours = window_type.book_bank(framed_bank, '640', root)
            except ValueError:
                ours = None
            if compact.read_bytes() in (ours, typecase.bank(framed_bank, compact=True)):
                compact.unlink()
    cursor_palette = graphics / 'cursor.pal'
    if cursor_pngs is not None:
        from ui_art import cursor_convert
        write_palette(cursor_palette, cursor_convert.replace(graphics, cursor_pngs, framed_bank))
    else:
        cursor_palette.unlink(missing_ok=True)
    symbol_palette = graphics / 'map-symbols.pal'
    (graphics / 'map-traffic.spr').unlink(missing_ok=True)
    if overhead_pngs is not None and any(overhead_pngs.glob('traffic-*.png')):
        from blender.vehicles import map_symbols
        write_palette(symbol_palette, map_symbols.replace(graphics, overhead_pngs, framed_bank, traffic_layout))
    else:
        symbol_palette.unlink(missing_ok=True)
    manifest = root / 'manifest.toml'
    if manifest.exists():
        with manifest.open('a', encoding='utf-8') as out:
            out.write('actor_provenance = "Generated from scratch by tools/make_art_pack.py; CC0-1.0"\n')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=pathlib.Path)
    parser.add_argument('--sound', action='store_true', help='synthesize the sound bank and six music tracks (NumPy and FFmpeg)')
    parser.add_argument('--explosion', choices=('a', 'b'), help='with --sound: b = juskiddink (CC BY 4.0, default, owner choice 2026-12-18), a = florianreichelt (CC0)')
    parser.add_argument('--no-music', action='store_true', help='with --sound: build effects only, without FFmpeg')
    parser.add_argument('--ffmpeg', default='ffmpeg', help='FFmpeg executable with libmp3lame for --sound')
    parser.add_argument('--voices', type=pathlib.Path, metavar='DIR',
                        help='AI-generated voice clips cleaned by tools/voice_pack.py; missing ones fall back to the install')
    parser.add_argument('--blender-pngs', type=pathlib.Path, help='optional directory of pre-rendered pilot PNGs')
    parser.add_argument('--tree-pngs', type=pathlib.Path, help='override the trees supplied with --vehicle-pngs')
    parser.add_argument('--vehicle-pngs', type=pathlib.Path, help='optional directory of rendered vehicle directions')
    parser.add_argument('--people-pngs', type=pathlib.Path, help='optional directory of rendered people poses')
    parser.add_argument('--building-pngs', type=pathlib.Path, help='optional directory of rendered street modules')
    parser.add_argument('--opus-buildings', type=pathlib.Path, metavar='DIR',
                        help='with --building-pngs: swap in the second set of street buildings (blender/buildings_opus/render.py)')
    parser.add_argument('--shopfront-pngs', type=pathlib.Path, help='optional trade kit for styled buildings (render.py --shopfronts)')
    parser.add_argument('--damage-pngs', type=pathlib.Path, help='optional damage kit for --building-pngs (render.py --damage)')
    parser.add_argument('--overhead-pngs', type=pathlib.Path,
                        help='optional directory of straight-down renders: rooftop roofs and borders, plan blocks')
    parser.add_argument('--traffic-layout', type=pathlib.Path,
                        help='local MEDMAP_VEHICLES.spr for frame metrics only; use install actor rules with strict art')
    parser.add_argument('--portrait-pngs', type=pathlib.Path, help='optional directory of rendered bust and costume strips')
    parser.add_argument('--cursor-pngs', type=pathlib.Path,
                        help='optional pointers, map dots and loading pictures (tools/ui_art/cursors.py)')
    parser.add_argument('--ui-pngs', type=pathlib.Path,
                        help='optional directory of interface kit pictures (tools/ui_art/render.py): organiser frame, toolbar, main menu')
    trio = parser.add_mutually_exclusive_group()
    trio.add_argument('--illustrated-trio', action='store_true',
                      help='with --ui-pngs: draw three lookouts on the first organiser tab in both states')
    trio.add_argument('--painted-trio', type=pathlib.Path, metavar='PNG',
                      help='with --ui-pngs: brush-finish the plate from portraits/painted_trio.py for the first tab')
    trio.add_argument('--tailored-trio', choices=('A', 'B', 'C'),
                      help='with --ui-pngs: use the soft illustration, A shoulders, B chest, C waist')
    parser.add_argument('--tailored-accountant', choices=('A', 'B', 'C'),
                        help='with --ui-pngs: illustrate the second tab, A portrait, B desk, C wide')
    parser.add_argument('--tailored-counsel', choices=('A', 'B', 'C', 'P1', 'P2'),
                        help='with --ui-pngs: third tab, A portrait and scales, B case, C wide, P1 scales and book, P2 close')
    parser.add_argument('--tailored-rivals', choices=('A', 'B', 'C', 'P1', 'P2'),
                        help='with --ui-pngs: fourth tab, A handshake, B chest, C wide, P1 dagger and dove, P2 close')
    parser.add_argument('--tailored-newspaper', choices=('A', 'B'),
                        help='with --ui-pngs and NEWS_FONT: newspaper tab, A stack, B headline')
    parser.add_argument('--tailored-stats', choices=('A', 'B'),
                        help='with --ui-pngs: statistics tab, A full chart, B bars and arrow')
    treatment = parser.add_mutually_exclusive_group()
    treatment.add_argument('--digitized-tabs', choices=DIGITIZED,
                           help='with --ui-pngs: reduce detail in the chosen paintings and Help')
    treatment.add_argument('--pixel-tabs', action='store_true',
                           help='with --ui-pngs: use native pixel art instead of all eight tab pictures and Help')
    treatment.add_argument('--opus-tabs', type=pathlib.Path, metavar='DIR',
                           help='with --ui-pngs: print the renders from ui_art/tab_models.py instead of all eight tab pictures and Help')
    parser.add_argument('--tailored-map', action='store_true',
                        help='with --ui-pngs: warm the existing City Plan tab on aged paper')
    parser.add_argument('--tailored-options', choices=('A', 'B'),
                        help='with --ui-pngs: options tab, A open safe, B close on the dial and papers')
    parser.add_argument('--font-metrics', type=pathlib.Path,
                        help='with --ui-pngs: fit our lettering to book, window and tip cell sizes from a private game directory')
    args = parser.parse_args()
    # Fail before writing anything if a release would silently use one of
    # the shorter layouts still supported by make() for kit development.
    if args.people_pngs is not None:
        from blender.people import layout
        required = ('chalk-0.png', *(layout.filename(layout.OUTFITS[0], pose, 0, 0)
                                     for pose in (*layout.ACTS, *layout.EXTRA)))
        for name in required:
            if not (args.people_pngs / name).is_file():
                parser.error(f'incomplete people action render: missing {name}')
    if args.digitized_tabs and args.ui_pngs is None:
        parser.error('--digitized-tabs requires --ui-pngs')
    if args.opus_tabs is not None and args.ui_pngs is None:
        parser.error('--opus-tabs requires --ui-pngs')
    if args.pixel_tabs and args.ui_pngs is None:
        parser.error('--pixel-tabs requires --ui-pngs')
    if args.tailored_map and args.ui_pngs is None:
        parser.error('--tailored-map requires --ui-pngs')
    if args.tailored_stats is not None and args.ui_pngs is None:
        parser.error('--tailored-stats requires --ui-pngs')
    if args.tailored_options is not None and args.ui_pngs is None:
        parser.error('--tailored-options requires --ui-pngs')
    if args.tailored_newspaper is not None and args.ui_pngs is None:
        parser.error('--tailored-newspaper requires --ui-pngs')
    if args.tailored_rivals is not None and args.ui_pngs is None:
        parser.error('--tailored-rivals requires --ui-pngs')
    if args.tailored_counsel is not None and args.ui_pngs is None:
        parser.error('--tailored-counsel requires --ui-pngs')
    if args.tailored_accountant is not None and args.ui_pngs is None:
        parser.error('--tailored-accountant requires --ui-pngs')
    if args.tailored_trio is not None and args.ui_pngs is None:
        parser.error('--tailored-trio requires --ui-pngs')
    if args.painted_trio is not None and args.ui_pngs is None:
        parser.error('--painted-trio requires --ui-pngs')
    if args.illustrated_trio and args.ui_pngs is None:
        parser.error('--illustrated-trio requires --ui-pngs')
    if args.font_metrics is not None:
        if args.ui_pngs is None:
            parser.error('--font-metrics requires --ui-pngs')
        if args.output.resolve().is_relative_to(args.font_metrics.resolve()):
            parser.error('keep generated packs outside the reference directory')
    if args.blender_pngs is not None and args.building_pngs is not None:
        parser.error('the pilot and modular building options both replace street pieces')
    if args.shopfront_pngs is not None and args.building_pngs is None:
        parser.error('--shopfront-pngs requires --building-pngs')
    if args.damage_pngs is not None and args.building_pngs is None:
        parser.error('--damage-pngs requires --building-pngs')
    if args.opus_buildings is not None:
        if args.building_pngs is None:
            parser.error('--opus-buildings requires --building-pngs')
        if args.shopfront_pngs is not None:
            parser.error('--opus-buildings has its own shopfronts: leave out --shopfront-pngs')
    import sys
    import shutil
    from sound_samples import build as audio
    if args.explosion and not args.sound:
        parser.error('--explosion requires --sound')
    if args.no_music and not args.sound:
        parser.error('--no-music requires --sound')
    if args.sound and not args.no_music and not shutil.which(args.ffmpeg):
        parser.error('--sound requires FFmpeg on PATH or --ffmpeg EXE')
    audio.check_destination(args.output, args.sound)
    from sound_samples import voices
    if args.voices is not None:
        if args.voices.resolve() == args.output.resolve() or args.voices.resolve().is_relative_to(args.output.resolve()):
            parser.error('--voices must be a folder outside the pack')
        try:
            voices.clips(args.voices)
        except ValueError as e:
            parser.error(f'--voices: {e}')
    voices.reset(args.output)
    sys.argv = [sys.argv[0], str(args.output)]
    explosion = (args.explosion or 'b') if args.sound else None
    licence = 'CC0-1.0'
    if explosion is not None:
        licence += ' AND CC-BY-3.0 AND CC-BY-4.0'
    make_placeholder_pack.main(voice_placeholders=not (args.sound or args.voices), licence=licence)
    make(args.output, args.vehicle_pngs, args.people_pngs, args.building_pngs, args.overhead_pngs,
         args.portrait_pngs, args.ui_pngs, args.damage_pngs, args.cursor_pngs, args.traffic_layout, args.font_metrics,
         args.shopfront_pngs, args.tree_pngs, illustrated_trio=args.illustrated_trio, painted_trio=args.painted_trio,
         tailored_trio=args.tailored_trio, tailored_accountant=args.tailored_accountant,
         tailored_counsel=args.tailored_counsel, tailored_rivals=args.tailored_rivals,
         tailored_newspaper=args.tailored_newspaper, tailored_options=args.tailored_options,
         tailored_stats=args.tailored_stats, tailored_map=args.tailored_map,
         pixel_tabs=args.pixel_tabs, digitized_tabs=args.digitized_tabs, opus_tabs=args.opus_tabs,
         opus_buildings=args.opus_buildings)
    if args.blender_pngs is not None:
        from blender.convert import apply
        apply(args.output, args.blender_pngs)
    if args.sound:
        audio.generate(args.output, None if args.no_music else args.ffmpeg, explosion)
    else:
        audio.reset(args.output)
    if args.voices is not None:
        print(f'Copied {voices.install(args.output, args.voices)} AI-generated voice clips')


if __name__ == '__main__':
    main()
