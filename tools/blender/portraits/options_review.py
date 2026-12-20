# SPDX-License-Identifier: GPL-3.0-or-later
"""python tools/blender/portraits/options_review.py CURRENT_STRIPS STUDY PAGE.html

Use the existing render.py output for Current and all unchanged atlas cells.
STUDY contains the three directories made by options.py. No pack is read or written.
For --hats supply the previous kit as CURRENT_STRIPS, the six B strips under
STUDY/B and the new hat, bonnet and uniform strips under STUDY/hats.
For the full contact sheet use --full NEW_STRIPS PAGE.html.
"""
import argparse
import base64
from collections import Counter
import io
import shutil
import sys
import tempfile
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from blender.portraits import convert, layout
from blender.portraits.options import CAST


OPTIONS = {
    'Current': ('Current', 'The existing heads, clothes and hats.'),
    'A': ('A · Softened', 'The same faces with a rounded crown and a narrower, lifted jaw.'),
    'B': ('B · Classic', 'A new oval head with softer cheeks, lower ears and swept hair.'),
    'C': ('C · Character', 'Varied builds, noses and expressions, with warmer cheeks and a slight head turn.'),
}


def sheet(current, study, option, fitted=False):
    if option == 'Current':
        return convert.atlas(current)
    # One real atlas per direction: both resolutions and all costume strips
    # participate in the palette, but only the six new sittings need rendering.
    with tempfile.TemporaryDirectory() as tmp:
        changed = {f'face-{n}' for _, n, *_ in CAST}
        for name in convert.STRIPS:
            src = study / option if name in changed else current
            if fitted and name in ('hat', 'bonnet', 'uniform'):
                src = study / 'hats'
            shutil.copyfile(src / f'{name}.png', Path(tmp) / f'{name}.png')
        return convert.atlas(tmp)


def photo(cells, palette, sitter, size):
    _, number, hair, eyes, nose, mouth, costume = sitter
    takes = [cells[size, f'face-{number}', i] for i in range(6)]
    layers = list(convert.parts(takes, layout.female(number), convert.photo_ground(size, palette)))
    result = layers[-1].copy()

    def put(layer):
        result.paste(layer, mask=layer.point(lambda v: 255 if v else 0))

    # Same keyed layers as the card compositor: clothes, face parts, hat.
    hats = [cell for cell in costume if cell[0] in ('hat', 'bonnet') or cell == ('uniform', 0)]
    for cell in costume:
        if cell not in hats:
            put(cells[(size,) + cell])
    for index in (0, 1+hair, 5+eyes, 11+nose, 13+mouth):
        put(layers[index])
    for cell in hats:
        put(cells[(size,) + cell])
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


STUDIES = '''<h1>Portrait studies</h1>
<p>Card 80 × 80 on the left · Small 64 × 64 on the right<br>Same six sitters, wardrobe and lighting.</p>
<input type="checkbox" id="zoom">
<nav><a href="#Current">Current</a><a href="#A">A</a><a href="#B">B</a><a href="#C">C</a>
<label for="zoom">2× zoom</label></nav>'''


def figure(label, atlas, sitter):
    data = pair(*atlas, sitter)
    alt = label if label == sitter[0] else f'{sitter[0]}: {label}'
    return (f'<figure><img width="152" height="80" alt="{alt}" '
            f'src="data:image/jpeg;base64,{data}"><figcaption>{label}</figcaption></figure>')


def studies(current, study):
    html = [HEADER, STUDIES]
    for option, (title, description) in OPTIONS.items():
        atlas = sheet(current, study, option)
        html.append(f'<section id="{option}"><h2>{title}</h2><p>{description}</p><div class="grid">')
        html.extend(figure(sitter[0], atlas, sitter) for sitter in CAST)
        html.append('</div></section>')
    return html


def hats(current, study):
    html = [HEADER, '''<h1>Classic · Hat fitting</h1>
<p>Same B faces and outfits. Each pair shows the 80 px card and 64 px small portrait.</p>
<input type="checkbox" id="zoom"><nav><label for="zoom">2× zoom</label></nav>
<section><div class="grid compare">''']
    old = sheet(current, study, 'B')
    new = sheet(current, study, 'B', fitted=True)
    # Dress the previously bare heads too, to show the full range of shapes.
    extra = {2: ('hat', 1), 24: ('hat', 7), 36: ('bonnet', 7)}
    for name, n, *takes, outfit in CAST:
        sitter = (name, n, *takes, outfit + [extra[n]] if n in extra else outfit)
        html.append(f'<h2>{name}</h2>')
        for label, atlas in [('Old fit', old), ('Smaller fit', new)]:
            html.append(figure(label, atlas, sitter))
    html.append('</div></section>')
    return html


def cast():
    """One studio example per face; cycle through actual pack outfit choices."""
    outfits = {i: layout.costume(i) for i in layout.COSTUMES}
    used = Counter()
    for n in range(layout.FACES):
        choices = [i for i, cells in outfits.items()
                   if any(c and c[0] == 'dress' for c in cells) == layout.female(n)]
        outfit = min(choices, key=used.__getitem__)
        used[outfit] += 1
        clothes = []
        # The uniform file stores the cap and the jacket in opposite halves.
        frames = outfits[outfit]
        if outfit == 2:
            clothes = frames[::-1]
        else:
            for sheet_name in ('suit', 'dress', 'tie', 'scarf', 'pin', 'hat', 'bonnet'):
                options = [c for c in frames if c and c[0] == sheet_name]
                if options:
                    cell = min(options, key=used.__getitem__)
                    used[cell] += 1
                    clothes.append(cell)
        # Offset the cycles so the same expression need not imply the same hair.
        yield (f'Face {n:02} · Outfit {outfit:02}', n, n%4, (n+n//4)%6,
               (n//2)%2, (n+n//5)%4, clothes)


def full(current):
    atlas = convert.atlas(current)
    sitters = list(cast())
    html = [HEADER, '''<h1>Classic · Full cast</h1>
<p>One look per face, across all 21 outfits.<br>Card 80 × 80 on the left · Small 64 × 64 on the right</p>
<input type="checkbox" id="zoom"><nav>''']
    starts = range(0, len(sitters), 16)
    html.extend(f'<a href="#row{i}">{i:02}</a>' for i in starts)
    html.append('<label for="zoom">2× zoom</label></nav>')
    for i in starts:
        group = sitters[i:i+16]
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
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--hats', action='store_true')
    mode.add_argument('--full', action='store_true')
    parser.add_argument('strips', type=Path)
    parser.add_argument('study', nargs='?', type=Path)
    parser.add_argument('page', type=Path)
    args = parser.parse_args()
    if args.full:
        if args.study:
            parser.error('--full needs only the new strips and output page')
        html = full(args.strips)
    else:
        if not args.study:
            parser.error('Specify the study directory before the output page')
        build = hats if args.hats else studies
        html = build(args.strips, args.study)
    save(html, args.page)
