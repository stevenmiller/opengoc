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
    # The parser expands this versioned procedural rule into the same actor metadata
    # as the former JSON tree. Repeating every vehicle frame dominated the old file.
    return {'generated': 'procedural-v1'}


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


def make(root, vehicle_pngs=None, people_pngs=None, building_pngs=None, overhead_pngs=None, portrait_pngs=None, ui_pngs=None):
    root = pathlib.Path(root)
    graphics = root / 'Graphics'
    graphics.mkdir(parents=True, exist_ok=True)
    cars = [vehicle(t, d) for t in range(VEHICLE_TYPES) for d in range(VEHICLE_DIRECTIONS)]
    (root / 'actors.json').write_text(json.dumps(description()), encoding='utf-8')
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
        poses.write_text(' '.join(convert.layout.POSES) + '\n', encoding='ascii')
    else:
        poses.unlink(missing_ok=True)
        (graphics / 'shadow.spr').write_bytes(make_placeholder_pack.art_bank())
        people = [square(person(d, f, variant)) for variant in range(LOOK_VARIANTS)
                  for d in range(DIRECTIONS) for f in range(FRAMES)]
    (graphics / 'PlaceholderPeople.spr').write_bytes(framed_bank(people))
    records = [square(image) for image in cars]
    shadows = graphics / 'vehicle-shadows.tsv'
    if building_pngs is not None:
        from blender.buildings import convert as buildings
        buildings.replace(tiles, colours, building_pngs, street_shapes())
    if vehicle_pngs is not None:
        from blender.vehicles import convert as vehicles
        inks = vehicles.INKS if building_pngs is None else buildings.VEHICLE_INKS
        table, variants = vehicles.replace(records, colours, vehicle_pngs, VEHICLE_DIRECTIONS, inks)
        shadows.write_text(table, encoding='ascii')
        (graphics / 'vehicle-variants.tsv').write_text(variants, encoding='ascii')
    else:
        shadows.unlink(missing_ok=True)
        (graphics / 'vehicle-variants.tsv').unlink(missing_ok=True)
    (graphics / 'PlaceholderVehicles.spr').write_bytes(framed_bank(records))
    def write_palette(path, palette):
        path.write_text('JASC-PAL\n0100\n256\n' + ''.join(f'{r} {g} {b}\n' for r, g, b in palette), encoding='ascii')

    # Only the street canvas needs the new inks. Keep the clock and both map views unchanged.
    street_palette = tiles / 'street.pal'
    if building_pngs is not None:
        write_palette(street_palette, colours)
        colours = panel
    else:
        street_palette.unlink(missing_ok=True)
        (tiles / 'street-variants.tsv').unlink(missing_ok=True)
    write_palette(graphics / 'game.pal', colours)
    # The rooftop and plan pictures (roof, plan and border tiles) have their own 256 colours: only those
    # pictures use them, so the panel, the clock and the street keep theirs.
    map_palette = tiles / 'map.pal'
    (tiles / 'roof-variants.tsv').unlink(missing_ok=True)
    if overhead_pngs is not None:
        from blender.buildings import overhead_convert as overhead
        map_colours = panel.copy()
        overhead.replace(tiles, map_colours, overhead_pngs)
        write_palette(map_palette, map_colours)
    else:
        map_palette.unlink(missing_ok=True)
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
    if ui_pngs is not None:
        from ui_art import convert as ui_art
        ui_art.replace(root, ui_pngs, framed_bank)
    manifest = root / 'manifest.toml'
    if manifest.exists():
        with manifest.open('a', encoding='utf-8') as out:
            out.write('actor_provenance = "Generated from scratch by tools/make_art_pack.py; CC0-1.0"\n')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=pathlib.Path)
    parser.add_argument('--blender-pngs', type=pathlib.Path, help='optional directory of pre-rendered pilot PNGs')
    parser.add_argument('--vehicle-pngs', type=pathlib.Path, help='optional directory of rendered vehicle directions')
    parser.add_argument('--people-pngs', type=pathlib.Path, help='optional directory of rendered people poses')
    parser.add_argument('--building-pngs', type=pathlib.Path, help='optional directory of rendered street modules')
    parser.add_argument('--overhead-pngs', type=pathlib.Path,
                        help='optional directory of straight-down renders: rooftop roofs and borders, plan blocks')
    parser.add_argument('--portrait-pngs', type=pathlib.Path, help='optional directory of rendered bust and costume strips')
    parser.add_argument('--ui-pngs', type=pathlib.Path,
                        help='optional directory of interface kit pictures (tools/ui_art/render.py): organiser frame, toolbar, main menu')
    args = parser.parse_args()
    if args.blender_pngs is not None and args.building_pngs is not None:
        parser.error('the pilot and modular building options both replace street pieces')
    import sys
    sys.argv = [sys.argv[0], str(args.output)]
    make_placeholder_pack.main()
    make(args.output, args.vehicle_pngs, args.people_pngs, args.building_pngs, args.overhead_pngs, args.portrait_pngs, args.ui_pngs)
    if args.blender_pngs is not None:
        from blender.convert import apply
        apply(args.output, args.blender_pngs)


if __name__ == '__main__':
    main()
