# SPDX-License-Identifier: GPL-3.0-or-later
"""Cut joined overhead buildings *after* downsampling, not one roof at a time."""
from PIL import Image, ImageEnhance

from . import emblems, overhead_layout as layout, overhead_convert as overhead


# Use only spare map slots. Do not re-quantize streets, water or ordinary roofs.
INKS = list(range(1, 64)) + list(range(192, 256))
# Brighter whites, not brighter roofs: a curve about the slate midtones.
LEVELS = [max(0, min(255, round(85 + (i - 85) * 1.21))) for i in range(256)] * 3 + list(range(256))


def pictures(source):
    for family, key in layout.LANDMARKS:
        path = source / (layout.landmark_name(family, key) + '.png')
        with Image.open(path) as raw:
            if raw.mode != 'RGBA' or raw.size != (60 * layout.SAMPLES,) * 2:
                raise ValueError(f'expected a joined overhead render: {path}')
            overhead.solid(raw, path, False)
            # The yard opens towards the water. The small hotel has two axes.
            turns = 4 if key == 124 else 2 if key == 103 else 1
            for turn in range(turns):
                model = raw.rotate(-90*turn)
                roof = model.resize((60, 60), Image.Resampling.LANCZOS).point(LEVELS)
                plan = model.resize((24, 24), Image.Resampling.LANCZOS)
                plan = ImageEnhance.Contrast(plan).enhance(1.35)
                emblems.stamp(roof, family, key, turn)
                # On an ordinary shopping block the plan shows roofs, not
                # separate signs for the single charity or three-cell hotel.
                # Keep the actual model in its slot and its sign at close zoom.
                if (family, key) not in ((7, 0), (3, 103)):
                    emblems.stamp(plan, family, key, turn)
                yield (family, key, turn), roof, plan


def replace(folder, colours, source, framed_bank):
    bank, index = folder / 'landmarks.spr', folder / 'landmarks.tsv'
    if source is None or not any(source.glob('landmark-*.png')):
        bank.unlink(missing_ok=True)
        index.unlink(missing_ok=True)
        return
    models = list(pictures(source))
    sheet = Image.new('RGB', (84, 60 * len(models)))
    for j, (_, roof, plan) in enumerate(models):
        sheet.paste(roof, (0, 60*j))
        sheet.paste(plan, (60, 60*j))
    indexed = sheet.quantize(colors=len(INKS), method=Image.Quantize.MEDIANCUT)
    ramp = indexed.getpalette()
    for i, slot in enumerate(INKS):
        if 3*i < len(ramp):
            colours[slot] = tuple(ramp[3*i:3*i+3])
    indexed = indexed.point(INKS + [0]*(256-len(INKS)), 'L')
    records, rows = [], ['# emblems-v1\n']
    for j, (identity, _, _) in enumerate(models):
        family, key, turn = identity
        rows.append(f'{family}\t{key}\t{turn}\t{len(records)}\n')
        for slot in range(9):
            x, y = 20*(slot % 3), 60*j + 20*(slot // 3)
            records.append(((20, 20, 0, 0, 20, 20), indexed.crop((x, y, x+20, y+20)).tobytes()))
        # Plan stamps leave the street ring intact. Narrow buildings cover
        # only their row or column; keep adjacent parcels and rail approaches.
        plan = indexed.crop((60, 60*j, 84, 60*j+24))
        if identity[:2] == (7, 0):
            plan = plan.crop((8, 8, 16, 16))
        elif identity[:2] in ((7, 1), (3, 103)) and not turn:
            plan = plan.crop((0, 8, 24, 16))
        elif identity[:2] == (8, 10) or (key == 103 and turn):
            plan = plan.crop((8, 0, 16, 24))
        w, h = plan.size
        records.append(((w, h, 0, 0, w, h), plan.tobytes()))
    bank.write_bytes(framed_bank(records))
    index.write_text(''.join(rows), encoding='ascii')
