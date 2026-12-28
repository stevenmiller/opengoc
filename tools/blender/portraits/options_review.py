# SPDX-License-Identifier: GPL-3.0-or-later
"""python tools/blender/portraits/options_review.py STRIPS PAGE.html

An offline contact sheet of the whole cast from the output of render.py: every face ID in one of
the costumes, at 80 and 64 pixels, through the pack's own palette. No pack is read or written.
"""
import argparse
import base64
from collections import Counter
import io
import sys
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from blender.portraits import cast, convert, layout


def photo(cells, palette, sitter, size):
    _, number, hair, eyes, nose, mouth, costume = sitter
    takes = [cells[size, f'face-{number}', i] for i in range(6)]
    layers = list(convert.parts(takes, layout.female(number), convert.photo_ground(size)))
    result = layers[-1].copy()
    # The card compositor's order: the back of the hat, the parts of the head, then the clothes and the hat over them.
    rear = [cells[(size,) + layout.REAR[cell]] for cell in costume if cell in layout.REAR]
    for layer in rear + [layers[i] for i in (0, 1+hair, 5+eyes, 11+nose, 13+mouth)] + [cells[(size,) + cell] for cell in costume]:
        result.paste(layer, mask=layer.point(lambda v: 255 if v else 0))
    result.putpalette(bytes(c for rgb in palette for c in rgb))
    return result.convert('RGB')


def pair(cells, palette, sitter):
    # Encode integer blocks, not tiny JPEGs whose chroma would bleed across
    # several face pixels. The page starts at native display size.
    strip = Image.new('RGB', (152, 80), '#122222')
    strip.paste(photo(cells, palette, sitter, 80))
    strip.paste(photo(cells, palette, sitter, 64), (88, 16))
    data = io.BytesIO()
    strip.resize((608, 320), Image.Resampling.NEAREST).save(
        data, 'JPEG', quality=80, subsampling=2, optimize=True)
    return base64.b64encode(data.getvalue()).decode('ascii')


HEADER = '''<!doctype html>
<html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Portrait studio</title>
<style>
*{box-sizing:border-box}
body{margin:0 auto;padding:0 8px 36px;max-width:720px;background:#122222;color:#f8efdd;
font:15px/1.36 system-ui,sans-serif;text-align:center}
h1,h2{font:normal 29px Georgia,serif;margin:18px 0 6px}h2{font-size:24px;color:#edc782}
p{margin:6px auto 16px;color:#d1d5cc;text-wrap:balance}
nav{position:sticky;top:0;background:#122222;padding:9px 0;display:flex;justify-content:center;gap:5px;
border-block:1px solid #806b45}
a,label{background:#233939;padding:9px 12px;text-decoration:none;color:inherit;cursor:pointer;border-radius:4px}
input{position:fixed;left:0;top:0;opacity:0}input:checked~nav label,a:active{background:#edc782;color:#122222}
input:focus-visible~nav label{outline:2px solid white}
section{scroll-margin-top:76px;margin-bottom:26px}
.grid{display:grid;grid-template-columns:repeat(2,minmax(0,152px));justify-content:center;gap:16px 14px}
figure{margin:0}img{display:block;width:100%;height:auto}figcaption{font-size:13px;margin-top:5px}
input:checked~section .grid{grid-template-columns:repeat(auto-fit,minmax(min(100%,304px),304px))}
@media(min-width:540px){.grid:not(.compare){grid-template-columns:repeat(3,152px)}}
.compare h2{grid-column:1/-1;margin:0;font-size:19px}
</style>'''


def figure(label, atlas, sitter):
    data = pair(*atlas, sitter)
    alt = label if label == sitter[0] else f'{sitter[0]}: {label}'
    return (f'<figure><img width="152" height="80" alt="{alt}" '
            f'src="data:image/jpeg;base64,{data}"><figcaption>{label}</figcaption></figure>')


def sitters():
    """One example per face; cycle through the choices of the costumes made for that sex."""
    used = Counter()
    for n in range(layout.FACES):
        outfits = [i for i, runs in layout.GARMENTS.items()
                   if any(w and w.startswith('lady') for names in runs.values() for w in names) == layout.female(n) and runs]
        clothes, outfit = [], 20
        if n not in cast.DRESSED:
            outfit = min(outfits, key=used.__getitem__)
            used[outfit] += 1
            half = sum(run[1] for run in layout.COSTUMES[outfit] if run)
            for run in filter(None, layout.COSTUMES[outfit]):  # innermost first
                cell = layout.costume(outfit)[run[0]-half + used[outfit, run] % run[1]]
                used[outfit, run] += 1
                if cell:  # a blank choice is a bare head or no overcoat
                    clothes.append(cell)
        # Offset the cycles so the same expression need not imply the same hair.
        yield (f'Face {n:02} · Outfit {outfit:02}', n, n%4, (n+n//4)%6, (n//2)%2, (n+n//5)%4, clothes)


def full(strips):
    atlas = convert.atlas(strips)
    people = list(sitters())
    html = [HEADER, '''<h1>The card portraits</h1>
<p>One look per face, across all the outfits.<br>Card 80 × 80 on the left · Small 64 × 64 on the right</p>
<input type="checkbox" id="zoom"><nav>''']
    starts = range(0, len(people), 16)
    html.extend(f'<a href="#row{i}">{i:02}</a>' for i in starts)
    html.append('<label for="zoom">2× zoom</label></nav>')
    for i in starts:
        group = people[i:i+16]
        html.append(f'<section id="row{i}"><h2>Faces {i:02}–{group[-1][1]:02}</h2><div class="grid">')
        html.extend(figure(sitter[0], atlas, sitter) for sitter in group)
        html.append('</div></section>')
    return html


def save(html, page):
    html.append('</html>')
    contents = '\n'.join(html).encode('utf8')
    if len(contents) > 2_500_000:
        raise ValueError('Review page exceeds the mobile budget')
    page.write_bytes(contents)
    print(f'{page.name}: {len(contents):,} bytes')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('strips', type=Path)
    parser.add_argument('page', type=Path)
    args = parser.parse_args()
    save(full(args.strips), args.page)
