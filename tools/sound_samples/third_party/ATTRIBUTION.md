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
- Converted SHA-256: `a48f2ffd8186f17567dab27d8d844cf283dd0052bea4b8e28aa46c090a487699`.

FFmpeg decoded the MP3 to mono 22,050 Hz floating point. We used the stretch from 12.6 seconds in, where the car pulls away in low gear and its engine note holds steady near 185 Hz. A straight-line fit of that note was used to resample the stretch to one pitch. We rolled off everything above 3.5 kHz (tape hiss) and below 35 Hz, evened out the level with a one-second loudness envelope (the car is driving away), and kept 77,175 frames (3.5 seconds). The half second that follows was blended into the first half second, so the clip loops without a seam. We removed the mean, set the level to −21.5 LUFS integrated (the other vehicle loops measure −21.3 to −22.1) and rounded to headerless signed 16-bit little-endian PCM. It replaced a synthesized engine whose pulsing sounded like a train (owner report, 2026-12-20). In a second edit we held the recording's dominant engine tone at one pitch (650 cycles per loop). We concentrated the energy around 186 Hz into that single harmonic, leaving the rest of the recorded texture in place. We evened out the level with a circular RMS envelope, matched the old RMS and rotated the loop to start near zero. It still measures −21.5 LUFS. The tram (slot 0) and its bell (slot 1) are synthesized in `bank.py`, not recorded.

## Truck engine: truck.pcm (slots 3 and 5)

- Title: **R20-30-Truck Drives in Low Gear.wav** by **craigsmith**
- Source: [Freesound, sound 487162](https://freesound.org/people/craigsmith/sounds/487162/) ("Large truck slowly driving by in very low gear"). Taken on 2026-12-20 from the site's high-quality MP3 preview of the recording, after checking the licence on the sound's page.
- Licence: [Creative Commons Zero 1.0 Universal (CC0)](http://creativecommons.org/publicdomain/zero/1.0/). No attribution required; credited anyway.
- Input SHA-256 (the MP3 preview): `92012b2f1dcc88f79296c0a96a04853ce321e0e15798a05b9cf95c1cf408a1b6`.
- Converted SHA-256: `8f7a245110728021dd6f0466ff418b09e8864a62219c25b8bbe1e180f42dd96c`.

Both moving states play the same 3.5-second loop. The earlier cuts rose and fell by about 20 Hz. For this edit FFmpeg decoded the preview to mono 22,050 Hz. Starting 10.6 seconds in, we tracked the engine's harmonics and resampled the recording to hold its note at 162 Hz, correcting residual drift against its second harmonic. We rolled off frequencies below 35 Hz and above 1.8 kHz, blended the following 120 ms into the start with a raised-cosine crossfade, and evened out the level with a circular RMS envelope. We removed the mean, matched the previous slot 3 RMS, rotated the loop to start near zero and rounded to headerless signed 16-bit little-endian PCM. The result measures −22.8 LUFS integrated.

## Car horn: horn.pcm (slot 4)

- Title: **1964 Chrysler Horn Honk (Short)** by **lonemonk**
- Source: [Freesound, sound 217138](https://freesound.org/people/lonemonk/sounds/217138/) (a single short honk of a 1964 Chrysler Windsor, recorded with a GoPro), supplied by the project owner on 2026-12-21.
- Licence: [Creative Commons Attribution 4.0 International (CC BY 4.0)](https://creativecommons.org/licenses/by/4.0/). Retain credit, links and notice of changes when redistributing this recording or a pack containing it.
- Input SHA-256: `610c9cb4020005efde4571281ab3e6888f0b9fd4c2b62d3a8eb29adfb441ae91`.
- Converted SHA-256: `0b13f4dbdf014cdec9fcbe1908a75e9d7e4e746a71eeceb315825a450ccf46cf`.

FFmpeg downmixed the 48 kHz stereo WAV and resampled it to 22,050 Hz mono floating point. We kept 20,948 frames (0.95 seconds) from frame 801, just before the honk: the honk itself (about 0.25 seconds) and the start of its ring. We removed the mean, applied a 110-frame linear fade-in and a 0.55-second squared fade-out, matched the loudness of the honk to the synthesized horn it replaces (RMS over the first quarter second), which put the peak at 0.90 of full scale, and rounded to headerless signed 16-bit little-endian PCM. It replaced a synthesized "ah-oo-gah" motor horn (owner choice, 2026-12-21).

## Police siren: siren.pcm (slot 45)

- Title: **Old Police Siren.wav** by **CGEffex**
- Source: [Freesound, sound 121902](https://freesound.org/people/CGEffex/sounds/121902/) (a loud old police siren run off a car battery, recorded on a Tascam DR-03), supplied by the project owner on 2026-12-21 as a 7.7-second MP3 they had cut from the recording in AudioMass: one wind-up and wind-down of the siren.
- Licence: [Creative Commons Attribution 4.0 International (CC BY 4.0)](https://creativecommons.org/licenses/by/4.0/). Retain credit, links and notice of changes when redistributing this recording or a pack containing it.
- Input SHA-256 (the owner's MP3 cut): `0735dc2c63fcd1291d7cbc8b76eb90a160f67b417fc090467c9dea417a6cfdfe`.
- Converted SHA-256: `a515f57f32e31bc1c15dd294609f4d7760243bb782d8e6f807f155b5ed4ad4a3`.

FFmpeg downmixed the 44.1 kHz stereo MP3 and resampled it to 22,050 Hz mono floating point. The siren's pitch rises from about 300 Hz to 790 Hz, holds and falls back. We kept the 67,465 frames (3.06 seconds) from frame 10,245, where the rising pitch passes 400 Hz, to where the falling pitch passes 400 Hz again. The 0.12 seconds that follow were blended into the first 0.12 seconds with an equal-power crossfade, so the clip loops without a seam. We removed the mean, scaled it towards the loudness of the synthesized wail it replaces (capped at a peak of 0.90 of full scale) and rounded to headerless signed 16-bit little-endian PCM. It replaced a synthesized three-second wail (owner choice, 2026-12-21).

## Rain: rain.pcm (slot A)

- Title: **003 - Rain on Driveway.wav** by **Trashcan_Studios**
- Source: [Freesound, sound 575465](https://freesound.org/people/Trashcan_Studios/sounds/575465/) (part of the author's "003 - Rain" pack), supplied by the project owner on 2026-12-21. The author asks to be told where their sounds are used.
- Licence: [Creative Commons Attribution 4.0 International (CC BY 4.0)](https://creativecommons.org/licenses/by/4.0/). Retain credit, links and notice of changes when redistributing this recording or a pack containing it.
- Input SHA-256: `3f0ffc6387df837e790c8a859c3a55e4b88077e09025330dda45d3d0dd0df228`.
- Converted SHA-256: `112a7d83eb45fc38e6c3fbdc54c3f1a24c8afa7d351e67b918715c01f367b760`.

FFmpeg downmixed the 48 kHz 24-bit stereo WAV and resampled it to 22,050 Hz mono floating point. We kept 132,300 frames (6.0 seconds) from 0.5 seconds in, where the rain is steady, rolled off the rumble below about 60 Hz, removed the mean, faded in over 1.0 second and out over 1.5 seconds (squared sine), scaled it towards the loudness of the synthesized rain it replaces (capped at a peak of 0.90 of full scale) and rounded to headerless signed 16-bit little-endian PCM. It replaced 3.2 seconds of synthesized filtered noise with drops, one of the street beds in slots 7 to B (owner choice, 2026-12-21).

## Places in the city (24 street-bank slots, the files in places/)

Owner request, 2026-12-21: many of the synthesized place sounds were bad and did not fit their place. Each slot now plays a cut of a recording chosen for the site the game plays it at (the table in docs/status/sound-inventory.md). Slot A (rain) is the separate recording above. All were taken on 2026-12-21 from the site's high-quality MP3 preview of the recording, after checking the licence on the sound's page; none is AI-generated (checked on each page). The CC0 ones need no credit and are credited anyway.

Common processing: FFmpeg decoded the MP3 preview to mono 22,050 Hz floating point. We kept the stretch named below, rolled off the rumble below the cut-off named (a fourth-order slope; the Morse cut also above 6 kHz), removed the mean, applied a linear fade-in and a squared-sine fade-out so the clip starts and ends at zero, set the level to about -23.5 LUFS integrated (the middle of the synthesized places it replaced, -14 to -33.5) unless the peak would pass 0.90 of full scale, and rounded to headerless signed 16-bit little-endian PCM. They are one-shots, not loops.

## Place, slot 07: places/07_sparrows.pcm

- Title: **Sparrows03.wav** by **Kimskell**
- Source: [Freesound, sound 628953](https://freesound.org/people/Kimskell/sounds/628953/): sparrows chirping (street bed).
- Licence: [Creative Commons Zero 1.0 Universal (CC0)](http://creativecommons.org/publicdomain/zero/1.0/). No attribution required; credited anyway.
- Input SHA-256 (the MP3 preview): `ed57447a61c4356af9b0c2cbf32a5be4f6a56d42643c02dad5247b75e6ad1add`.
- Converted SHA-256: `31f6c263ff51788ac795b2f77b2a8078c24ddcb32df7337fbc9e79cba4126816`.
- Cut: 70,560 frames (3.20 s) from 1.00 s in; filtered below 150 Hz; fades 0.25 s in and 0.6 s out; -23.5 LUFS, peak 0.44.

## Place, slot 08: places/08_robin.pcm

- Title: **210504 American Robin, dawn song close, roof, urban residential, TORONTO 5am.wav** by **TRP**
- Source: [Freesound, sound 616969](https://freesound.org/people/TRP/sounds/616969/): an American robin singing (street bed). A dawn song recorded from a city roof in Toronto.
- Licence: [Creative Commons Zero 1.0 Universal (CC0)](http://creativecommons.org/publicdomain/zero/1.0/). No attribution required; credited anyway.
- Input SHA-256 (the MP3 preview): `c0db859c40f9157abfa98b804b2172166d25b7243d1dbf1b4f0b342d6936e6be`.
- Converted SHA-256: `2eb6c3ec8b11c5e204fd383307c4a671d423fae58cba71d227f33a2e0c51c7b5`.
- Cut: 66,150 frames (3.00 s) from 53.03 s in; filtered below 300 Hz; fades 0.2 s in and 0.5 s out; -23.5 LUFS, peak 0.42.

## Place, slot 09: places/09_cardinal.pcm

- Title: **Northern Cardinal Closeup** by **itinerantmonk108**
- Source: [Freesound, sound 737543](https://freesound.org/people/itinerantmonk108/sounds/737543/): a northern cardinal singing (street bed).
- Licence: [Creative Commons Zero 1.0 Universal (CC0)](http://creativecommons.org/publicdomain/zero/1.0/). No attribution required; credited anyway.
- Input SHA-256 (the MP3 preview): `783553afde6764f618ef6a85b96f4a1e0157a6352cf7fbbbba4db19dcfce6ee1`.
- Converted SHA-256: `970d657bb97a79b6fae26384e69ac14fd9c4292b206924e79e7fb5931534e1ca`.
- Cut: 70,560 frames (3.20 s) from 1.00 s in; filtered below 150 Hz; fades 0.25 s in and 0.6 s out; -23.5 LUFS, peak 0.34.

## Place, slot 0B: places/0b_dog_bark.pcm

- Title: **Distant Dog Bark** by **qubodup**
- Source: [Freesound, sound 813116](https://freesound.org/people/qubodup/sounds/813116/): a distant dog bark (street bed). The author cut it from [Thuir Distant dog bark - 2025 03 14 00h01 - XY H2N](https://freesound.org/people/Sadiquecat/) by Sadiquecat (CC0), took one channel, normalized and faded it.
- Licence: [Creative Commons Zero 1.0 Universal (CC0)](http://creativecommons.org/publicdomain/zero/1.0/). No attribution required; credited anyway.
- Input SHA-256 (the MP3 preview): `3a135e1075fdebe18b5aa2248e17fde6ac23725b5c37a8194a1d945c6ccbe759`.
- Converted SHA-256: `98adf17313f23d542c95a17dec84d235815af391e19146e7bd45dc0ed55dbb8c`.
- Cut: 22,050 frames (1.00 s) from 0.00 s in (the recording is shorter; the rest is silence); filtered below 80 Hz; fades 0.005 s in and 0.4 s out; -23.5 LUFS, peak 0.23.

## Place, slot 0C: places/0c_cash_register.pcm

- Title: **sh_Antique_Cash_Register_Sale_Ringup.wav** by **shall555**
- Source: [Freesound, sound 140222](https://freesound.org/people/shall555/sounds/140222/): an antique cash register ringing up a sale. A brass manual register from about 1900 to 1910.
- Licence: [Creative Commons Attribution 4.0 International (CC BY 4.0)](https://creativecommons.org/licenses/by/4.0/). Retain credit, links and notice of changes when redistributing this recording or a pack containing it.
- Input SHA-256 (the MP3 preview): `3cb270f8d2c29cfb5331799061ad7c252216264516852b8bbaba7050d2c359d2`.
- Converted SHA-256: `f35a98eec80aa8428733bba66214375777c8a7a1aec87a792faea93591eaec84`.
- Cut: 61,739 frames (2.80 s) from 1.55 s in; filtered below 60 Hz; fades 0.005 s in and 0.4 s out; -23.9 LUFS (peak-limited), peak 0.90.

## Place, slot 0D: places/0d_shop_door_bell.pcm

- Title: **sh_shop_door_bell_openclose.wav** by **shall555**
- Source: [Freesound, sound 72197](https://freesound.org/people/shall555/sounds/72197/): a shop door opening with its bell, then closing.
- Licence: [Creative Commons Attribution 4.0 International (CC BY 4.0)](https://creativecommons.org/licenses/by/4.0/). Retain credit, links and notice of changes when redistributing this recording or a pack containing it.
- Input SHA-256 (the MP3 preview): `78a7f4fe1799044f165bf339fe09cdecfb407656ead3eb38d29d69c17b3403fa`.
- Converted SHA-256: `bcb2033453b72bf78e42b085ec23a141e2cd2e5cc962ece71632446894962fa0`.
- Cut: 130,095 frames (5.90 s) from 0.45 s in; filtered below 60 Hz; fades 0.005 s in and 0.4 s out; -25.8 LUFS (peak-limited), peak 0.90.

## Place, slot 16: places/16_roulette.pcm

- Title: **roulette_casino_evian.aif** by **f_ilippo**
- Source: [Freesound, sound 59194](https://freesound.org/people/f_ilippo/sounds/59194/): a roulette ball running round the wheel. A croupier at the Evian casino spinning a roulette wheel while the room was closed; the cut keeps only the ball, not his call.
- Licence: [Creative Commons Zero 1.0 Universal (CC0)](http://creativecommons.org/publicdomain/zero/1.0/). No attribution required; credited anyway.
- Input SHA-256 (the MP3 preview): `cd5adc0a99de5e6ee32e00503a8b491954f6c79d2a95c4f193cd0828774a4d5c`.
- Converted SHA-256: `80c11b37be753fc97aaa768605171f62c74563450f647f76766bb8c350f9e4b3`.
- Cut: 44,100 frames (2.00 s) from 20.00 s in; filtered below 150 Hz; fades 0.05 s in and 0.4 s out; -27.7 LUFS (peak-limited), peak 0.90.

## Place, slot 17: places/17_church_bell_tolls.pcm

- Title: **Church Bell** by **freekit**
- Source: [Freesound, sound 863045](https://freesound.org/people/freekit/sounds/863045/): a church bell tolling twice.
- Licence: [Creative Commons Attribution 4.0 International (CC BY 4.0)](https://creativecommons.org/licenses/by/4.0/). Retain credit, links and notice of changes when redistributing this recording or a pack containing it.
- Input SHA-256 (the MP3 preview): `4f91413d922c5273b955a0204855cd7f82d30fdc441ef6cc3fed046433f2c41b`.
- Converted SHA-256: `a15d49890447bbfe4794da0b55cfd632275f4b774fa5520d99b4211a1fa5d194`.
- Cut: 110,250 frames (5.00 s) from 10.00 s in; filtered below 50 Hz; fades 0.003 s in and 1.5 s out; -23.5 LUFS, peak 0.51.

## Place, slot 18: places/18_church_bell.pcm

- Title: **BELL.wav** by **kgeshev**
- Source: [Freesound, sound 378799](https://freesound.org/people/kgeshev/sounds/378799/): one church bell strike.
- Licence: [Creative Commons Zero 1.0 Universal (CC0)](http://creativecommons.org/publicdomain/zero/1.0/). No attribution required; credited anyway.
- Input SHA-256 (the MP3 preview): `cad92c88133bcb8ca5c3680070a0a6d269ee4d1e7f6a7921c4dee6233eef723b`.
- Converted SHA-256: `5765b882aef2fc471c7fd48466a07fde9ae9987ab405af5b523bbac55d06cb86`.
- Cut: 70,560 frames (3.20 s) from 0.00 s in; filtered below 50 Hz; fades 0.003 s in and 1.2 s out; -23.5 LUFS, peak 0.41.

## Place, slot 19: places/19_platen_press.pcm

- Title: **Original Heidelberg Platen Press** by **simongray**
- Source: [Freesound, sound 490547](https://freesound.org/people/simongray/sounds/490547/): a platen letterpress running. A Heidelberg platen press at a heritage park.
- Licence: [Creative Commons Zero 1.0 Universal (CC0)](http://creativecommons.org/publicdomain/zero/1.0/). No attribution required; credited anyway.
- Input SHA-256 (the MP3 preview): `1a4738f07b6cd49b4d156253aa9787943c331fb9bdf23f1c41aa419c23329e91`.
- Converted SHA-256: `057f3893554cc0cc26ae7059455e7d889023b5d02cc7fddb8fda83cfacf6bf67`.
- Cut: 59,535 frames (2.70 s) from 37.28 s in; filtered below 50 Hz; fades 0.1 s in and 0.4 s out; -23.5 LUFS, peak 0.37.

## Place, slot 1A: places/1a_gavel.pcm

- Title: **Wooden Gavel Hits** by **Stefan021**
- Source: [Freesound, sound 798872](https://freesound.org/people/Stefan021/sounds/798872/): three gavel raps.
- Licence: [Creative Commons Zero 1.0 Universal (CC0)](http://creativecommons.org/publicdomain/zero/1.0/). No attribution required; credited anyway.
- Input SHA-256 (the MP3 preview): `c33d5709c1be779548d74707f249612db4facf7d3bb9ebea86580e6947d3d0bb`.
- Converted SHA-256: `e6f2a5210fd0824b534ed0245a908fac0cefbe056ae71f57cb0a0627d851af5e`.
- Cut: 39,690 frames (1.80 s) from 3.90 s in; filtered below 60 Hz; fades 0.003 s in and 0.3 s out; -23.5 LUFS, peak 0.76.

## Place, slot 1C: places/1c_hospital_trolley.pcm

- Title: **HOSPITAL TROLLEY 1.wav** by **hja**
- Source: [Freesound, sound 67287](https://freesound.org/people/hja/sounds/67287/): a hospital trolley rolling down a hallway.
- Licence: [Creative Commons Zero 1.0 Universal (CC0)](http://creativecommons.org/publicdomain/zero/1.0/). No attribution required; credited anyway.
- Input SHA-256 (the MP3 preview): `9a63787254cb25867739d1cadb54abbdbd6f51e9967b690fcdb8589201cdd3ad`.
- Converted SHA-256: `3356866ae50ec08b6d6c2316f7217bd9735f4dab0fea155b27fd24f5b275b2fc`.
- Cut: 77,175 frames (3.50 s) from 8.00 s in; filtered below 80 Hz; fades 0.3 s in and 0.6 s out; -23.5 LUFS, peak 0.37.

## Place, slot 1D: places/1d_ticker_tape.pcm

- Title: **Ticker Tape Machine FF652.aif** by **martinimeniscus**
- Source: [Freesound, sound 199484](https://freesound.org/people/martinimeniscus/sounds/199484/): a ticker tape machine ticking.
- Licence: [Creative Commons Zero 1.0 Universal (CC0)](http://creativecommons.org/publicdomain/zero/1.0/). No attribution required; credited anyway.
- Input SHA-256 (the MP3 preview): `1eca1f1ec8bb308de0ee26726391ce932c5e7b00b4d601adf5828a8fc9ead1d9`.
- Converted SHA-256: `ca2f4c8c83b05cfbe87943a85c3569be788c284e1fe1fa5a5d94bf137e59b987`.
- Cut: 52,920 frames (2.40 s) from 43.93 s in; filtered below 80 Hz; fades 0.05 s in and 0.3 s out; -24.2 LUFS (peak-limited), peak 0.90.

## Place, slot 1E: places/1e_bubbling.pcm

- Title: **ambient bubbling liquid.aif** by **plamdi1**
- Source: [Freesound, sound 95052](https://freesound.org/people/plamdi1/sounds/95052/): liquid bubbling and boiling.
- Licence: [Creative Commons Zero 1.0 Universal (CC0)](http://creativecommons.org/publicdomain/zero/1.0/). No attribution required; credited anyway.
- Input SHA-256 (the MP3 preview): `21a8fd9d37661d365e9d5d99b0e2065b6c88100aef7a7b5077b5c0a4c70eb916`.
- Converted SHA-256: `ccb27beaaa8fd294eacf4452c562dd4c2189acf79ca95ca256738d3affd12b75`.
- Cut: 52,920 frames (2.40 s) from 6.95 s in; filtered below 60 Hz; fades 0.2 s in and 0.4 s out; -23.5 LUFS, peak 0.54.

## Place, slot 1F: places/1f_bubbles.pcm

- Title: **Single Water Bubbles** by **Kinoton**
- Source: [Freesound, sound 395556](https://freesound.org/people/Kinoton/sounds/395556/): deep water bubbles.
- Licence: [Creative Commons Zero 1.0 Universal (CC0)](http://creativecommons.org/publicdomain/zero/1.0/). No attribution required; credited anyway.
- Input SHA-256 (the MP3 preview): `57cd124e4aaa78da65a3b09f29cd8446108db129e1892ca234b69d7dc4b75070`.
- Converted SHA-256: `598c849466978f989c5a5450ecc91dc1307f6a66a1aac7915055ef52b4f3150d`.
- Cut: 52,920 frames (2.40 s) from 0.20 s in; filtered below 80 Hz; fades 0.05 s in and 0.3 s out; -23.5 LUFS, peak 0.65.

## Place, slot 20: places/20_newspaper_press.pcm

- Title: **Printing press room.wav** by **mr101986**
- Source: [Freesound, sound 94713](https://freesound.org/people/mr101986/sounds/94713/): a newspaper press running. A paper press in a newspaper company.
- Licence: [Creative Commons Zero 1.0 Universal (CC0)](http://creativecommons.org/publicdomain/zero/1.0/). No attribution required; credited anyway.
- Input SHA-256 (the MP3 preview): `69d8482f52a46f330042591024d60a7df3de27966d6dcca3b4b8b1abcdb847b6`.
- Converted SHA-256: `16eb28c80162b19443aef15934afb6a0ed0289c7ec138897fbd0a00ffc100e14`.
- Cut: 55,125 frames (2.50 s) from 10.00 s in; filtered below 50 Hz; fades 0.2 s in and 0.5 s out; -23.5 LUFS, peak 0.29.

## Place, slot 21: places/21_boxing_bell.pcm

- Title: **180820 Boxing bell, various rings dings pulses close distant, Soulpepper TORONTO.flac** by **TRP**
- Source: [Freesound, sound 571096](https://freesound.org/people/TRP/sounds/571096/): a boxing bell rung once. A boxing bell at a Toronto theatre, rung in many ways; the cut takes one clean ring.
- Licence: [Creative Commons Zero 1.0 Universal (CC0)](http://creativecommons.org/publicdomain/zero/1.0/). No attribution required; credited anyway.
- Input SHA-256 (the MP3 preview): `9e13c6490ec88bc9cd1d02f34190fb2802bde82988c8b341c6a8112c25713a24`.
- Converted SHA-256: `0b237a3e262d6020fb1dff50eb45e52b8e3d0e1c55abb17f4c06c2c1b94b98ca`.
- Cut: 70,560 frames (3.20 s) from 28.80 s in; filtered below 80 Hz; fades 0.003 s in and 1 s out; -23.5 LUFS, peak 0.75.

## Place, slot 22: places/22_morse.pcm

- Title: **morse static.wav** by **ERH**
- Source: [Freesound, sound 34418](https://freesound.org/people/ERH/sounds/34418/): Morse code over radio static.
- Licence: [Creative Commons Attribution 4.0 International (CC BY 4.0)](https://creativecommons.org/licenses/by/4.0/). Retain credit, links and notice of changes when redistributing this recording or a pack containing it.
- Input SHA-256 (the MP3 preview): `8679191126ec03239b7834fc67dded4e9aefbaa11d397e28be9ccc51028ed4c4`.
- Converted SHA-256: `9732f29b36bc7684d6c6ecea5d9d5b39a6a11434e4ba149752b693619ca8afaa`.
- Cut: 55,125 frames (2.50 s) from 0.95 s in; filtered below 200 Hz and above 6 kHz; fades 0.05 s in and 0.3 s out; -23.5 LUFS, peak 0.19.

## Place, slot 23: places/23_hand_bell.pcm

- Title: **Hand Bell.wav** by **WebbFilmsUK**
- Source: [Freesound, sound 200318](https://freesound.org/people/WebbFilmsUK/sounds/200318/): an old hand bell rung.
- Licence: [Creative Commons Zero 1.0 Universal (CC0)](http://creativecommons.org/publicdomain/zero/1.0/). No attribution required; credited anyway.
- Input SHA-256 (the MP3 preview): `e28414dbd6cc5425b4deb36723d3d28bfce4ddabedf7b7a516008ce9b4a852d3`.
- Converted SHA-256: `0c7762e26eeab17bbb18c4b98f724239b0c80153d43f865cc1d2e0f23dc41be7`.
- Cut: 121,275 frames (5.50 s) from 0.00 s in; filtered below 150 Hz; fades 0.05 s in and 1 s out; -23.5 LUFS, peak 0.42.

## Place, slot 24: places/24_chalk.pcm

- Title: **writing-chalk-med-03.wav** by **newagesoup**
- Source: [Freesound, sound 377836](https://freesound.org/people/newagesoup/sounds/377836/): chalk writing on a blackboard.
- Licence: [Creative Commons Attribution 4.0 International (CC BY 4.0)](https://creativecommons.org/licenses/by/4.0/). Retain credit, links and notice of changes when redistributing this recording or a pack containing it.
- Input SHA-256 (the MP3 preview): `f5dce1567b7108c9995af891bcec6003db5c6eb50e23d89d37d66b2242816aab`.
- Converted SHA-256: `87497abdfe5be33e7349a2488fd4f8d04bde95e5844335492e58649a152fdd32`.
- Cut: 52,920 frames (2.40 s) from 0.00 s in; filtered below 150 Hz; fades 0.05 s in and 0.3 s out; -27.4 LUFS (peak-limited), peak 0.90.

## Place, slot 25: places/25_saloon_piano.pcm

- Title: **Saloon piano, honky tonk** by **vdublin**
- Source: [Freesound, sound 428149](https://freesound.org/people/vdublin/sounds/428149/): honky-tonk saloon piano. Composed and played by the author.
- Licence: [Creative Commons Zero 1.0 Universal (CC0)](http://creativecommons.org/publicdomain/zero/1.0/). No attribution required; credited anyway.
- Input SHA-256 (the MP3 preview): `1f0e5d4c35616ce2c18dccfd40e4ea56f7e1cfc37e6c93f8fffeeca20652e05d`.
- Converted SHA-256: `bc68d45a4fcfdd72d483066da81bf4c5bea82b306741435824c9b0fa24cd4ed3`.
- Cut: 132,300 frames (6.00 s) from 0.05 s in; filtered below 60 Hz; fades 0.5 s in and 1 s out; -23.5 LUFS, peak 0.40.

## Place, slot 46: places/46_bed_creaks.pcm

- Title: **Bed Creak Slow** by **bmusic92**
- Source: [Freesound, sound 251449](https://freesound.org/people/bmusic92/sounds/251449/): bed springs creaking.
- Licence: [Creative Commons Zero 1.0 Universal (CC0)](http://creativecommons.org/publicdomain/zero/1.0/). No attribution required; credited anyway.
- Input SHA-256 (the MP3 preview): `0ef876c2493c14b6fe2500ff1bc65a2a11f0e92c0ff273ff61091181d3e7350a`.
- Converted SHA-256: `b66ea5ce370351e2c48fd872d09b6ca6108c9885b64402c9e04b084355940cc2`.
- Cut: 50,714 frames (2.30 s) from 15.44 s in; filtered below 80 Hz; fades 0.1 s in and 0.4 s out; -23.5 LUFS, peak 0.45.

## Place, slot 47: places/47_coins.pcm

- Title: **coins out of wooden box in hand counting.wav** by **jankisjes**
- Source: [Freesound, sound 187148](https://freesound.org/people/jankisjes/sounds/187148/): coins counted out by hand.
- Licence: [Creative Commons Zero 1.0 Universal (CC0)](http://creativecommons.org/publicdomain/zero/1.0/). No attribution required; credited anyway.
- Input SHA-256 (the MP3 preview): `1a440a942dd90c449393c5fffebaac17fae62fa54edf6e601351c37f800a6bc0`.
- Converted SHA-256: `13058586784dccf892497f91d4873b46a00257e90c11f6779e0f21e6a77c96e5`.
- Cut: 52,920 frames (2.40 s) from 2.00 s in; filtered below 80 Hz; fades 0.05 s in and 0.4 s out; -23.5 LUFS, peak 0.85.

## Place, slot 48: places/48_dice.pcm

- Title: **Shaking and Throwing Plastic Dice on a Wooden Table SFX** by **AnikadeBeer_231312**
- Source: [Freesound, sound 707911](https://freesound.org/people/AnikadeBeer_231312/sounds/707911/): dice shaken and thrown on a wooden table.
- Licence: [Creative Commons Zero 1.0 Universal (CC0)](http://creativecommons.org/publicdomain/zero/1.0/). No attribution required; credited anyway.
- Input SHA-256 (the MP3 preview): `a4c1835c928f4321ad647086d622e86f2b844bc884a0a380ef409a72c207ba6c`.
- Converted SHA-256: `e838f5a6b7079b61a0250b71c7ac126b9cbda9b07ae25b4c5d30950930a76dd8`.
- Cut: 52,920 frames (2.40 s) from 0.90 s in; filtered below 80 Hz; fades 0.01 s in and 0.4 s out; -23.5 LUFS, peak 0.77.
