# Recorded effects

## A (optional, `--explosion a`): explosion.pcm

- Title: **Explosion.mp3** by **florianreichelt**
- Source: [Freesound, sound 563010](https://freesound.org/people/florianreichelt/sounds/563010/), supplied by the project owner on 2026-12-18.
- Licence: [Creative Commons Zero 1.0 Universal (CC0)](http://creativecommons.org/publicdomain/zero/1.0/). Modification and redistribution permitted. No attribution required.
- Input SHA-256: `40aef88d95e5c2f3e120a0618264443ffcd4d6742db51e40f045d872982b8a8d`.
- Converted SHA-256: `d59e1e3392bf1dd88cdd23f84bce11c7ffe99e0b3ffde56cb46b8a1ada198c4a`.

FFmpeg decoded the first MP3 audio stream to mono 22,050 Hz floating-point samples before gain adjustment. We removed the lead-in, keeping 65,048 frames from frame 16,978 (about 0.77 seconds in). We applied a linear fade-in over 110 frames and a squared fade-out over 8,820 frames, scaled the peak to 0.85 of full scale, rounded to signed 16-bit little-endian PCM and stored the 130,096 bytes without a header. No MP3 decoder or download is needed to build effects.

The bank uses this clip directly in slot 27 (hex). Slot 28 adds a squared fade over the final 0.95 seconds, preserving the same length and attack. Neither includes extra glass. The smash sound in 4A is a separate recording (window.pcm below).

## B (default): debris.pcm

- Title: **Nearby explosion with debris.wav** by **juskiddink**
- Source: [Freesound, sound 108641](https://freesound.org/people/juskiddink/sounds/108641/), supplied by the project owner on 2026-12-18.
- Licence: [Creative Commons Attribution 4.0 International (CC BY 4.0)](https://creativecommons.org/licenses/by/4.0/). Retain credit, links and notice of changes when redistributing this recording or a pack containing it.
- Input SHA-256: `65f18c2d7d27856274bcf15f9dc75fbdf8ecd175aa25ca55c4c475c2af10237b`.
- Converted SHA-256: `d9cbebe06d1e0b791ab33445b479e8b3436e26279f3131ff52f1b15c08f2ae33`.

FFmpeg downmixed the stereo WAV and resampled it to 22,050 Hz mono floating point. We kept 65,048 frames from frame 2,205 (0.1 seconds in), including the debris impacts. We applied a 110-frame linear fade-in and 4,410-frame squared fade-out, scaled the peak to 0.94 of full scale and rounded to headerless signed 16-bit little-endian PCM. Slot 27 uses this file as is; slot 28 adds the same final fade as option A.

Only the selected recording is included in the bank. B is the default since the owner's choice on 2026-12-18; whenever B is used the pack manifest includes its credit and terms.

## Window break: window.pcm (slot 4A)

- Title: **break-window.mp3** by **Kneeling**
- Source: [Freesound, sound 448004](https://freesound.org/people/Kneeling/sounds/448004/), supplied by the project owner on 2026-12-18. The author made it in Audacity from two CC0 Freesound clips ([ngruber 204777](https://freesound.org/people/ngruber/sounds/204777/) and [gevaroy 173559](https://freesound.org/people/gevaroy/sounds/173559/)).
- Licence: [Creative Commons Zero 1.0 Universal (CC0)](http://creativecommons.org/publicdomain/zero/1.0/). No attribution required; credited anyway.
- Input SHA-256: `330cd5e6671ddc4a5e8c545c9391fbabfe06fdc10e678badd2780aebd857a2cf`.
- Converted SHA-256: `47ea32060c6b20f072ce246d9c61367406a9f94ac5018fe608cd133938e66e67`.

FFmpeg decoded the stereo MP3 to mono 22,050 Hz floating point. We kept 56,910 frames (about 2.58 seconds) from frame 420, just before the first sound, applied a 110-frame linear fade-in and an 11,025-frame squared fade-out, scaled the peak to 0.60 of full scale (about -17.1 LUFS integrated, matching the earlier synthesized smash) and rounded to headerless signed 16-bit little-endian PCM. Slot 4A uses it as is with both explosion options.

## Loading construction: construction/*.pcm

- Title: **jackhammer.wav** by **Tomlija**
- Source: [Freesound, sound 98859](https://freesound.org/people/Tomlija/sounds/98859/), supplied by the project owner on 2026-12-18. A pneumatic jackhammer on a construction site in Belgrade, with a worker hammering a board in the background.
- Licence: [Creative Commons Attribution 3.0 Unported (CC BY 3.0)](http://creativecommons.org/licenses/by/3.0/). Retain credit, links and notice of changes when redistributing these cuts or a pack containing them. The author also asks to be told where the sound is used.
- Input SHA-256: `2eb4a3c81bbecc8b3f06d7459d7277e6beb9c385d91b69f49590d9e0658028ac`.

FFmpeg downmixed the stereo WAV and resampled it to 22,050 Hz mono floating point. We kept Jackhammer from 10.0 to 13.5 seconds into the recording (earlier Bulldozer, Excavator, Saw and Hammering cuts from it were replaced, see below). Each had its mean removed, a 220-frame linear fade-in and a 0.3-second squared fade-out, and was scaled to a peak of 0.76 of full scale and rounded to headerless signed 16-bit little-endian PCM. The file names are the five loading cue names the game asks for. Owner choice 2026-12-18: Jackhammer carries this recording; Hammering, Saw, Excavator and Bulldozer are the separate recordings below. Both replace the earlier synthesized machine sounds.

## Loading construction: construction/Hammering.pcm

- Title: **Hammering Nails, Close, A.wav** by **InspectorJ** ([www.jshaw.co.uk](http://www.jshaw.co.uk)) of Freesound.org
- Source: [Freesound, sound 406048](https://freesound.org/people/InspectorJ/sounds/406048/), supplied by the project owner on 2026-12-18.
- Licence: [Creative Commons Attribution 4.0 International (CC BY 4.0)](https://creativecommons.org/licenses/by/4.0/). Retain credit, links and notice of changes when redistributing.
- Input SHA-256: `4e4573247d85590c83d899a5a89052edb9537a76b2ae2c2637b99c86a5487955`.
- Converted SHA-256: `66bb32a706df23dc6d442e5b07edb1bf895728956ae615500cfde0f3bc7f62df`.

FFmpeg downmixed the 24-bit stereo WAV and resampled it to 22,050 Hz mono floating point. We kept 59,501 frames from frame 12,069 (0.55 to 3.25 seconds, the hammer blows), removed the mean, applied a 220-frame linear fade-in and a 0.15-second squared fade-out, scaled the peak to 0.76 of full scale and rounded to headerless signed 16-bit little-endian PCM.

## Loading construction: construction/Saw.pcm

- Title: **WOOD_SAW_LONG_001.wav** by **JoelAudio**
- Source: [Freesound, sound 135860](https://freesound.org/people/JoelAudio/sounds/135860/), supplied by the project owner on 2026-12-18. A hand saw cutting wood.
- Licence: [Creative Commons Attribution 4.0 International (CC BY 4.0)](https://creativecommons.org/licenses/by/4.0/). Retain credit, links and notice of changes when redistributing.
- Input SHA-256: `ec6828a201eecdc6b225e57a5c818c873b356f6aab3820a55d2ab194598e4adf`.
- Converted SHA-256: `b1e339193b1190e069cbc641bf5a375c2b12cb786a7d4093e45144dfd40af957`.

FFmpeg resampled the mono WAV to 22,050 Hz floating point. We kept 77,175 frames from 3.0 to 6.5 seconds (steady strokes), removed the mean, applied a 220-frame linear fade-in and a 0.3-second squared fade-out, scaled the peak to 0.76 of full scale and rounded to headerless signed 16-bit little-endian PCM.

## Loading construction: construction/Excavator.pcm

- Title: **AMBCnst_Excavator At work.Huge Pile Of soil.Embankment.Renovation 1_EM.wav** by **newlocknew**
- Source: [Freesound, sound 706600](https://freesound.org/people/newlocknew/sounds/706600/), supplied by the project owner on 2026-12-18.
- Licence: [Creative Commons Attribution 4.0 International (CC BY 4.0)](https://creativecommons.org/licenses/by/4.0/). Retain credit, links and notice of changes when redistributing.
- Input SHA-256: `5f8131c829ae5d359e13119148ba36f1eb3e71b777357f6fc9c93a43a314a46b`.
- Converted SHA-256: `772f35a9c78445bb5a37151b84a14e8027e0b868751970018e79d9911ada7ac6`.

FFmpeg downmixed the 48 kHz stereo WAV and resampled it to 22,050 Hz mono floating point. We kept 77,175 frames from 14.0 to 17.5 seconds of the 125-second recording, removed the mean, applied a 220-frame linear fade-in and a 0.3-second squared fade-out, scaled the peak to 0.76 of full scale and rounded to headerless signed 16-bit little-endian PCM.

## Loading construction: construction/Bulldozer.pcm

- Title: **bulldozer.wav** by **jasonlee3071**
- Source: [Freesound, sound 688611](https://freesound.org/people/jasonlee3071/sounds/688611/), supplied by the project owner on 2026-12-18. A bulldozer on a construction site.
- Licence: [Creative Commons Zero 1.0 Universal (CC0)](http://creativecommons.org/publicdomain/zero/1.0/). No attribution required; credited anyway.
- Input SHA-256: `923af24617ea63c8063e66cf45d6bb937a7b89bd571a4b75a69a818024e12d1a`.
- Converted SHA-256: `4c7d5bcb6779df0c7ed0f2270121128db7feb63f94ecda876fb668b68db25092`.

The recording is already 22,050 Hz mono. We kept 77,175 frames from 10.0 to 13.5 seconds, removed the mean, applied a 220-frame linear fade-in and a 0.3-second squared fade-out, scaled the peak to 0.76 of full scale and rounded to headerless signed 16-bit little-endian PCM.

## Car engine: car.pcm (slot 2)

- Title: **R03-39-Large Old Auto Starts and Leaves.wav** by **craigsmith**
- Source: [Freesound, sound 481679](https://freesound.org/people/craigsmith/sounds/481679/) ("Large old car starts up engine and drives away slowly"). Taken on 2026-12-20 from the site's high-quality MP3 preview of the recording, after checking the licence on the sound's page.
- Licence: [Creative Commons Zero 1.0 Universal (CC0)](http://creativecommons.org/publicdomain/zero/1.0/). No attribution required; credited anyway.
- Input SHA-256 (the MP3 preview): `eaeca2103a1cfec7f5a86beb4153730221083d3873828e779b8e520707b57bfd`.
- Converted SHA-256: `6f7076dea05f4f65639d8cd63c9be39a2fe73671246715947f80f7c9478f6153`.

FFmpeg decoded the MP3 to mono 22,050 Hz floating point. We used the stretch from 12.6 seconds in, where the car pulls away in low gear and its engine note holds steady near 185 Hz. A straight-line fit of that note was used to resample the stretch to one pitch. We rolled off everything above 3.5 kHz (tape hiss) and below 35 Hz, evened out the level with a one-second loudness envelope (the car is driving away), and kept 77,175 frames (3.5 seconds). The half second that follows was blended into the first half second, so the clip loops without a seam. We removed the mean, set the level to −21.5 LUFS integrated (the other vehicle loops measure −21.3 to −22.1) and rounded to headerless signed 16-bit little-endian PCM. It replaced a synthesized engine whose pulsing sounded like a train (owner report, 2026-12-20). The tram (slot 0) and its bell (slot 1) are synthesized in `bank.py`, not recorded.

## Truck engine: truck03.pcm and truck05.pcm (slots 3 and 5)

- Title: **R20-30-Truck Drives in Low Gear.wav** by **craigsmith**
- Source: [Freesound, sound 487162](https://freesound.org/people/craigsmith/sounds/487162/) ("Large truck slowly driving by in very low gear"). Taken on 2026-12-20 from the site's high-quality MP3 preview of the recording, after checking the licence on the sound's page.
- Licence: [Creative Commons Zero 1.0 Universal (CC0)](http://creativecommons.org/publicdomain/zero/1.0/). No attribution required; credited anyway.
- Input SHA-256 (the MP3 preview): `92012b2f1dcc88f79296c0a96a04853ce321e0e15798a05b9cf95c1cf408a1b6`.
- Converted SHA-256: `a28cbbdbcf14188a8a261d4a1197a3d1ef26250f2e59c6c654617ab61dbc9517` (truck03.pcm), `dfd301b73bece5febc1f51ec0bcf3d4f46b0114796b43bd89ae1f471d6b2a60d` (truck05.pcm).

FFmpeg decoded the MP3 to mono 22,050 Hz floating point. Two stretches where the engine runs evenly were used: 9.3 seconds in for slot 3 and 27.3 seconds in for slot 5 (the game plays 5 in one moving state of a truck and 3 in the others). Each was handled like the car engine above, without the pitch step (the note does not drift): everything above 1.8 kHz and below 35 Hz rolled off, level evened out with a one-second envelope, 77,175 frames (3.5 seconds) kept, the following half second blended into the start for a seamless loop, mean removed, level set to −22.8 and −22.9 LUFS integrated (the old truck loops measured −23.5 and −22.1), rounded to headerless signed 16-bit little-endian PCM. They replaced synthesized loops built on the same wheel beat as the train (owner request, 2026-12-20).
