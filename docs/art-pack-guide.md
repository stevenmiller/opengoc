# Helping with the replacement art pack

OpenGOC can run with a replacement art pack instead of the original pictures. The pack is made from our own
Blender models, rendered from the game's cameras into sprites and street pieces, the way the original team made
its art. Help is welcome, especially from people with an eye for 3D modelling or pixel art.

Ready to add art? Follow the step-by-step recipe for modelling, mapping and checks.
For technical detail see asset stage 4 and the pack format.

## Third-party models

- [\[Retro\] Model 12 Trench](https://sketchfab.com/3d-models/retro-model-12-trench-cd8aa62aebb449dcbd6e9da38fb2a46c) by Firewarden3D, [CC BY 4.0](http://creativecommons.org/licenses/by/4.0/). Owner-approved exception for Resources only: unmodified; rendered to small pictures.

- [Low Poly revolver](https://sketchfab.com/3d-models/low-poly-revolver-9e31d23389aa41b58d9663a2e925258b) by Blenderust, [CC BY 4.0](http://creativecommons.org/licenses/by/4.0/). Owner-approved exception for Resources only: textures reduced; rendered to small pictures.

- [Gangster Tommy Gun](https://sketchfab.com/3d-models/gangster-tommy-gun-fcf362cddad7452f84ba6c04e307b52e) by Pieter Ferreira, [CC BY 4.0](http://creativecommons.org/licenses/by/4.0/). Owner-approved exception for Resources only: textures reduced; rendered to small pictures.

- [Winchester Model 1873](https://sketchfab.com/3d-models/winchester-model-1873-f1f57078e79e49289e14f0a551b5b60e) by Tuuttipingu, [CC BY 4.0](http://creativecommons.org/licenses/by/4.0/). Owner-approved exception for Resources only: material rebuilt with reduced textures; rendered to small pictures.

- M1911 model by we3d1234, [CGTrader item 6172186](https://www.cgtrader.com/items/6172186), Royalty Free License (No AI); only rendered images are used; the model is not distributed. The build reads the owner's private copy from `OPENGOC_M1911_FBX` and draws our own pistol without it. Never add the model or its textures to the repository or a download ([note](../tools/blender/third_party/m1911/ATTRIBUTION.md)).

For the weapon pictures, use Blender 5.2. The full
interface studio includes them. To add these models to the basic UI kit:

```
blender -b --factory-startup -t 2 --python-exit-code 1 -P tools/blender/gunshop.py -- <out>/studio
python tools/ui_art/render.py <out>/ui --studio <out>/studio
```

Pass that UI directory to `--ui-pngs` below. Keep the generated
`weapon-credits.md` with any distributed pack.

## Rules

- **Make everything yourself.** Build models from primitives, curves or your own meshes in Blender scripts. Do not
  import downloaded models, textures, rigs, HDRIs or AI-generated images, and do not enable add-ons that fetch them.
- **Never use the original art as material.** You may look at the original game for reference: what a piece shows,
  its proportions, the period style. Do not trace it, sample its pixels or colours, or rescale or recolour it.
- **Commit scripts, not pictures.** Rendered PNGs, generated packs and screenshots stay outside the repository. The
  same script and seed must give the same bytes.
- **Keep the default unchanged.** New art goes behind an optional flag of `tools/make_art_pack.py`. Without flags
  the generated pack must stay byte-identical, and the normal install mode must not change.
- Follow the general development rules and the [keep-out list](keep-out.md).

## Try it

Use Blender 5.2 on the command line and Python with Pillow (and numpy for the interface kit).
The UI renderer uses Blender for the book miniatures, writing surface and money clip unless you supply an
up-to-date studio. If Blender is not on the path, pass its executable to the UI renderer with
`--blender`. Use directories outside the repository:

```
blender -b --factory-startup -t 2 --python-exit-code 1 -P tools/blender/vehicles/render.py -- <out>/vehicles
blender -b --factory-startup -t 2 --python-exit-code 1 -P tools/blender/vehicles/sundries.py -- <out>/vehicles
blender -b --factory-startup -t 2 --python-exit-code 1 -P tools/blender/people/render.py -- <out>/people
blender -b --factory-startup -t 2 --python-exit-code 1 -P tools/blender/people/chalk_pose.py -- <out>/people
blender -b --factory-startup -t 2 --python-exit-code 1 -P tools/blender/buildings/render.py -- <out>/buildings
blender -b --factory-startup -t 2 --python-exit-code 1 -P tools/blender/buildings/overhead.py -- <out>/overhead
blender -b --factory-startup -t 2 --python-exit-code 1 -P tools/blender/portraits/render.py -- <out>/portraits
python tools/ui_art/render.py <out>/ui
python tools/make_art_pack.py <out>/pack --vehicle-pngs <out>/vehicles --people-pngs <out>/people --building-pngs <out>/buildings --overhead-pngs <out>/overhead --portrait-pngs <out>/portraits --ui-pngs <out>/ui
python tools/test_make_art_pack.py
```

For a private build with matching traffic, add `--traffic-layout "<private copy>/Graphics/MEDMAP_VEHICLES.spr"`
to the pack command. This reads only the frame directory to size and centre the new renders. The generated pack
requests local actor rules even with strict pictures. Do not distribute this local build. Without this option the
standalone artwork remains available; strict procedural simulation has no turn scripts and vehicles can drift.

### Refresh just the trees

The regular vehicle render includes all five tree types. To update an existing vehicle folder, run:

```bash
blender -b --factory-startup -t 2 --python-exit-code 1 -P tools/blender/vehicles/render.py -- "$out/vehicles" --trees-only
```

Repeat the pack command with `--vehicle-pngs "$out/vehicles"`. No extra switch is needed.
The four forms stay put when the view turns. Parks mix two green crowns, one deep blue-green
and one copper per set, with a low spreading form for type 40. The kit covers the 16 direction
slots for each body and shadow; it has no separate seasonal frames.

A complete old vehicle folder without the 44 new pictures still uses the old trees. A partial
set of new pictures fails conversion instead of mixing the two kits.

### Refresh just the car bodies

With complete vehicle and overhead folders already rendered, refresh the selected coachwork
in both views. Keep the other PNGs. Rebuild the pack with the same flags as before, then check
all 16 headings of each paint against the separate shadow bank:

```bash
blender -b --factory-startup -t 2 --python-exit-code 1 -P tools/blender/vehicles/render.py -- "$out/vehicles" --cars-only
blender -b --factory-startup -t 2 --python-exit-code 1 -P tools/blender/buildings/overhead.py -- "$out/overhead" traffic-
# Repeat the full pack command above before making the sheets.
python tools/blender/vehicles/car_turntables.py "$out/pack" "$out/vehicles" "$out/car-review"
```

The saloon has six paints plus the yellow and black taxi (last choice of type 9).
The police car is type 13 and always navy. The roadster and panel van each have
four paints. Only the blue roadster has whitewalls. Paint follows the vehicle, not its heading.

### Optional flags of `tools/make_art_pack.py`

Each flag adds one kit; without it the pack and the default install mode are unchanged.

| Flag | Adds | How to make the input |
|---|---|---|
| `--sound` | Eight raw cues, a test WAV, street bank, gain curve and six MP3s. No voices. | Python with NumPy, FFmpeg with libmp3lame on PATH or add `--ffmpeg EXE`. The converted blast is included; no downloads needed. |
| `--voices <dir>` | AI-generated voice clips (street lines, job errors, prisoner sounds, tutorial narration, sound test); each clip the folder lacks still comes from the install | `tools/voice_generate.py` (OpenAI text-to-speech, run by the owner with their own key), then `tools/voice_pack.py`; see [Voices](#voices) |
| `--vehicle-pngs`, `--people-pngs`, `--building-pngs`, `--overhead-pngs`, `--portrait-pngs`, `--ui-pngs` | the six main kits in the table below | the commands above |
| `--tree-pngs <dir>` | override the trees in `--vehicle-pngs` with a separate set | `blender -b --factory-startup -t 2 --python-exit-code 1 -P tools/blender/vehicles/render.py -- <dir> --trees-only` (use a separate directory) |
| `--damage-pngs <dir>` | damaged, burning and ruined building pictures, the debris pieces and the work-mask inserts; needs `--building-pngs` | `blender -b --factory-startup --python-exit-code 1 -P tools/blender/buildings/render.py -- <dir> --damage` (damage kit) |
| `--cursor-pngs <dir>` | the mouse pointers and watch poses, the map dots, and the loading and prison pictures; works alone | `blender ... -P tools/blender/loading/render.py -- <dir>`, then `python tools/ui_art/cursors.py <dir>` (cursor kit) |
| `--font-metrics <private game folder>` | with `--ui-pngs`: sizes our organiser, window and tooltip lettering to the installed cell sizes (reads sizes only; a private build) | none |
| `--traffic-layout <private MEDMAP_VEHICLES.spr>` | frame sizes and centres for the new vehicle art (see above; a private build) | none |

The current tree kit reserves eight vehicle colours for foliage. This can also change
the closest colours available to cars and other street furniture. Tree shadows are indexed sprites:
each pixel is opaque or clear. The summer kit fades the shade and the density of single dots
towards the edge, instead of drawing a fixed checkerboard.

For roofs that follow the wall style, render the full building folder together. The row house,
terrace and works share roof cells baked into their wall pictures: refreshing only the separate
roofs or using `--facades-only` does not upgrade an old kit. Keep the nine `swatch-*` pictures too.
They preserve the existing 64 street inks during conversion and are not extra roof choices. Use a
matching engine build for the new `cap` rows. Older four- and eight-choice kits without swatches
still convert with their previous selection rules. See
Street variation for the checks.

The kit pictures themselves stay outside the repository. asset-ui describes the interface kit.

Then start the game with `OPENGOC_ASSET_PACK=<out>/pack`. `OPENGOC_ASSET_MODE=packonly` shows only pack art (strict
mode). The default mixed mode falls back to the install for anything the pack does not supply.

### Audio credits and use

Run `python tools/make_art_pack.py ../city-pack --sound` in place of the ordinary art step. Combine it with the artwork switches above. For a standalone game, run `python tools/make_data_pack.py ../city-pack` next and follow the [manual start instructions](player/independent-mode.md#manual-setup) **without** `--mute`. Use a new output folder, never an installation. Rebuilding without the flag restores placeholder audio. Keep the generated checksum file beside the manifest so the builder can identify its own gain curve and bank.

Explosion B (default, chosen by the owner on 2026-12-18): [Nearby explosion with debris.wav by juskiddink](https://freesound.org/people/juskiddink/sounds/108641/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), trimmed, converted to 22,050 Hz mono, level adjusted and faded. Only the selected recording goes into the pack. Keep B's attribution in the pack manifest when sharing it.

Explosion A (`--sound --explosion a`): [Explosion.mp3 by florianreichelt](https://freesound.org/people/florianreichelt/sounds/563010/), **CC0-1.0**, trimmed and converted for both blast cues. See [licence and edits](../tools/sound_samples/third_party/ATTRIBUTION.md).

Car engine (slot 2): a loop cut from [R03-39-Large Old Auto Starts and Leaves.wav by craigsmith](https://freesound.org/people/craigsmith/sounds/481679/), **CC0-1.0**, pitch-steadied, converted to 22,050 Hz mono, low-passed, level adjusted and looped. Truck engine (slots 3 and 5): one shared loop cut from [R20-30-Truck Drives in Low Gear.wav by craigsmith](https://freesound.org/people/craigsmith/sounds/487162/), **CC0-1.0**, converted, low-passed, level adjusted and looped the same way. Car horn (slot 4): cut from [1964 Chrysler Horn Honk (Short) by lonemonk](https://freesound.org/people/lonemonk/sounds/217138/), **CC BY 4.0**, trimmed to the honk and the start of its ring (0.95 s), converted to 22,050 Hz mono, level adjusted and faded. Police siren (slot 45): one wail cut from [Old Police Siren.wav by CGEffex](https://freesound.org/people/CGEffex/sounds/121902/), **CC BY 4.0**, from 400 Hz rising to about 790 Hz and back (3.06 s), converted to 22,050 Hz mono, level adjusted and looped. Rain (slot A, one of the street sounds): six seconds cut from [003 - Rain on Driveway.wav by Trashcan_Studios](https://freesound.org/people/Trashcan_Studios/sounds/575465/), **CC BY 4.0**, converted to 22,050 Hz mono, low rumble filtered, level adjusted and faded in and out. The tram (slot 0: motor and gear whine over the wheels' hum, no wheel-joint beat) and its foot gong (slot 1) are synthesized.

Places in the city (the street-bank place slots, owner request 2026-12-21; slot A is the rain above): each is cut from one recording, converted to 22,050 Hz mono, rumble filtered, level adjusted and faded in and out. 07 sparrows chirping: [Sparrows03.wav by Kimskell](https://freesound.org/people/Kimskell/sounds/628953/), **CC0-1.0**; 08 an American robin singing: [210504 American Robin, dawn song close, roof, urban residential, TORONTO 5am.wav by TRP](https://freesound.org/people/TRP/sounds/616969/), **CC0-1.0**; 09 a northern cardinal singing: [Northern Cardinal Closeup by itinerantmonk108](https://freesound.org/people/itinerantmonk108/sounds/737543/), **CC0-1.0**; 0B a distant dog bark: [Distant Dog Bark by qubodup](https://freesound.org/people/qubodup/sounds/813116/), **CC0-1.0**; 0C an antique cash register ringing up a sale: [sh_Antique_Cash_Register_Sale_Ringup.wav by shall555](https://freesound.org/people/shall555/sounds/140222/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/); 0D a shop door opening with its bell, then closing: [sh_shop_door_bell_openclose.wav by shall555](https://freesound.org/people/shall555/sounds/72197/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/); 16 a roulette ball running round the wheel: [roulette_casino_evian.aif by f_ilippo](https://freesound.org/people/f_ilippo/sounds/59194/), **CC0-1.0**; 17 a church bell tolling twice: [Church Bell by freekit](https://freesound.org/people/freekit/sounds/863045/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/); 18 one church bell strike: [BELL.wav by kgeshev](https://freesound.org/people/kgeshev/sounds/378799/), **CC0-1.0**; 19 a platen letterpress running: [Original Heidelberg Platen Press by simongray](https://freesound.org/people/simongray/sounds/490547/), **CC0-1.0**; 1A three gavel raps: [Wooden Gavel Hits by Stefan021](https://freesound.org/people/Stefan021/sounds/798872/), **CC0-1.0**; 1C a hospital trolley rolling down a hallway: [HOSPITAL TROLLEY 1.wav by hja](https://freesound.org/people/hja/sounds/67287/), **CC0-1.0**; 1D a ticker tape machine ticking: [Ticker Tape Machine FF652.aif by martinimeniscus](https://freesound.org/people/martinimeniscus/sounds/199484/), **CC0-1.0**; 1E liquid bubbling and boiling: [ambient bubbling liquid.aif by plamdi1](https://freesound.org/people/plamdi1/sounds/95052/), **CC0-1.0**; 1F deep water bubbles: [Single Water Bubbles by Kinoton](https://freesound.org/people/Kinoton/sounds/395556/), **CC0-1.0**; 20 a newspaper press running: [Printing press room.wav by mr101986](https://freesound.org/people/mr101986/sounds/94713/), **CC0-1.0**; 21 a boxing bell rung once: [180820 Boxing bell, various rings dings pulses close distant, Soulpepper TORONTO.flac by TRP](https://freesound.org/people/TRP/sounds/571096/), **CC0-1.0**; 22 Morse code over radio static: [morse static.wav by ERH](https://freesound.org/people/ERH/sounds/34418/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/); 23 an old hand bell rung: [Hand Bell.wav by WebbFilmsUK](https://freesound.org/people/WebbFilmsUK/sounds/200318/), **CC0-1.0**; 24 chalk writing on a blackboard: [writing-chalk-med-03.wav by newagesoup](https://freesound.org/people/newagesoup/sounds/377836/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/); 25 honky-tonk saloon piano: [Saloon piano, honky tonk by vdublin](https://freesound.org/people/vdublin/sounds/428149/), **CC0-1.0**; 46 bed springs creaking: [Bed Creak Slow by bmusic92](https://freesound.org/people/bmusic92/sounds/251449/), **CC0-1.0**; 47 coins counted out by hand: [coins out of wooden box in hand counting.wav by jankisjes](https://freesound.org/people/jankisjes/sounds/187148/), **CC0-1.0**; 48 dice shaken and thrown on a wooden table: [Shaking and Throwing Plastic Dice on a Wooden Table SFX by AnikadeBeer_231312](https://freesound.org/people/AnikadeBeer_231312/sounds/707911/), **CC0-1.0**. Keep the CC BY credits (shall555, freekit, ERH, newagesoup) in the pack manifest when sharing it; the build writes them.

Window break (slot 4A): [break-window.mp3 by Kneeling](https://freesound.org/people/Kneeling/sounds/448004/), **CC0-1.0**, trimmed, converted to 22,050 Hz mono, level adjusted and faded.

Loading-screen construction: Jackhammer is cut from [jackhammer.wav by Tomlija](https://freesound.org/people/Tomlija/sounds/98859/), [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/). Bulldozer is [bulldozer.wav by jasonlee3071](https://freesound.org/people/jasonlee3071/sounds/688611/), **CC0-1.0**. Excavator is [AMBCnst_Excavator At work.Huge Pile Of soil.Embankment.Renovation 1_EM.wav by newlocknew](https://freesound.org/people/newlocknew/sounds/706600/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Saw is [WOOD_SAW_LONG_001.wav by JoelAudio](https://freesound.org/people/JoelAudio/sounds/135860/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Hammering is ["Hammering Nails, Close, A.wav" by InspectorJ (www.jshaw.co.uk) of Freesound.org](https://freesound.org/people/InspectorJ/sounds/406048/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). All converted to 22,050 Hz mono, trimmed, level adjusted and faded. Keep these credits in the pack manifest when sharing it.

### Voices

`--voices <dir>` copies voice clips made by `tools/voice_pack.py` into the pack. The owner writes the lines (our own
wording, never the original's) and generates the takes with OpenAI text-to-speech using `tools/voice_generate.py`
and their own key from `OPENAI_API_KEY`. `--dry-run` shows every prompt and sends nothing. `voice_pack.py` turns
the chosen takes into mono 16-bit 22,050 Hz clips. It trims the silence, adds short fades and sets each clip to
-14 LUFS with peaks under -1 dBFS. The clips keep the file names the game asks for. The pack manifest's
`voice_provenance` states that the voices are AI-generated and names the model and voices. Say so in the credits
of any pack you share. A build without `--voices` removes the clips an earlier build copied. The tests use only
synthetic tones and a mocked network: `python tools/test_voice_tools.py`.

OpenGOC contributors composed and synthesized the music and all other effects in [the sound scripts](../tools/sound_samples/). Generated audio and compositions: **CC0-1.0**. FFmpeg is an encoder dependency, not included. See the cue inventory and playback checks.

## What exists

| Family | Scripts | State |
|---|---|---|
| Vehicles | `tools/blender/vehicles/` | Period road vehicles, 16 headings each, separate shadows: saloon with a taxi, convertible, police car, pickup, loaded flatbed, covered pickup and panel van. The police car and taxi each have one livery; the others have a stable choice of period paints. The tram has four facings and its own shadow. Top-down and map traffic art lives in the overhead kit and is kept separate from the traffic rules. The street kit adds the raised train and the remaining starting furniture. Checked moving traffic in the three starting scenes; for strict art use `--traffic-layout` above to retain local manoeuvre scripts. |
| People | `tools/blender/people/` | One jointed figure, four outfit slots with four seeded variants each (colours, skin, hair, fedora, wide brim, bowler, flat cap, cloche); walk, stand, shoot, fall and run in 8 directions, and a chalk body outline (`chalk_pose.py`, run after `render.py` into the same folder; the line is drawn at pack time). The walk matches the usual two-unit step in sampled views; running and falling are illustrated cycles, not measured motion matches. |
| Portraits | `tools/blender/portraits/` | Studio busts cast by face ID: each keeps the complexion, age, build and hair of that ID, with 192 garments and hats matched to the costume choices, including the small cards' own colours. The cards, menu and newspaper use 80 or 64 px layers. The install still supplies the face and outfit selection tables. |
| Buildings | `tools/blender/buildings/` | Stackable floors, roof variants, cutaways, a stone civic hall, a gothic church, an elevated station and optional editable previews. Covers all counted building and ground cells of the 27 startable maps (coverage). The optional damage kit (`--damage-pngs`) adds damaged, burning and ruined states with debris. Wall styles combine six designs with eight paint schemes, selected once for the whole building. To refresh an existing kit, add `--facades-only` after the building output folder, then rebuild the pack. |
| Rooftop and plan | `tools/blender/buildings/overhead.py` | 89 roofs, the map edge, 80 plan blocks with their framed pictures, the gang, event and civic markers and top-down traffic, all modelled on the printed pixel grid to match the original at each number. See coverage and frame selection. |
| Street surfaces | `tools/blender/buildings/surfaces.py` | Weathered asphalt, paving, kerbs, corners, double tracks, natural mown lawns that carry across street, rooftop and plan views, verges, hedges, quays and water. Strict packs vary open water and quay masonry by map position. Road wear (oil, patches, cracks, tyre scuffs, manholes) is seeded per street piece. |
| Interface | `tools/ui_art/` | A mixed kit (Pillow, numpy and Blender, with an optional full studio): leather, walnut, brass, ivory and paper, frames, plates, tabs, rails, cards, gauges, a stroke font for numbers and about sixty ink pictograms. Every sprite of the organiser's 30 banks in the 800 and 640 sets, the book and desk, the main menu with a cast title sign, all menu button faces and the gang flags, plus all 199 frames of seven city banks (toolbar, building, clock, log and list), the newspaper in period press type, two office faces, and a restyled organiser checked screen by screen at both sizes. Pointers, map dots and loading pictures are the separate cursor kit. See the interface inventory. |
| Pointers, dots and loading pictures | `tools/blender/loading/`, `tools/ui_art/cursors.py` | Optional (`--cursor-pngs`): 14 pointers (the four order pointers carry lit models over an open ring) and 12 watch poses, all 23 rooftop and plan dots, and two lit scenes for the loading and prison pictures. Art only: pointer choice and hit tests are the game's. |
| Early pilot | `tools/blender/*.py` | Superseded per-tile experiments; kept for reference. |

## Where help is most useful

The art audit lists every graphics file the game loads, what the pack supplies, and what is still
a stand-in or read from the install, most visible first. Start there.

1. **Buildings in play:** check the damage kit and the construction pictures outside the starting map count. Check every use of a shared piece.
2. **Ground and props:** more embankment detail, and road wear that also varies along one long straight (the same piece still repeats there).
3. **Variety:** more outfits and faces for people, more vehicle body styles (a bus, a hearse).
4. **Checks in play:** walking and driving animation, and anything that looks wrong in a real game.

## Sending your work

Open a pull request with the scripts and doc changes only. In the description, say what you modelled, and include
screenshots of pack-only (strict) views. Do not include pictures of the original game. Mark the work as your own,
or AI-assisted where that applies.
