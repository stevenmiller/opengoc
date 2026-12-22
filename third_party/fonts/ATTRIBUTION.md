# Fonts of the Sharp text option

These fonts stand in for the game's own small pixel fonts when **Sharp text** is on (docs/design/sharp-text.md). They
were chosen for a close shape and width. Nothing in them is drawn from, traced from or fitted to the game's files.

All are under the SIL Open Font License 1.1; each folder has the licence as its authors publish it. The files are
unchanged copies from the Google Fonts repository at commit `8ffebe29130c319ffde1a8846a65a1ca77f26f53`. None of the
four licences names a reserved font name.

| Font | File | Used for | Source | SHA-256 |
|---|---|---|---|---|
| Open Sans, copyright 2020 The Open Sans Project Authors | `open-sans/OpenSans-wdth-wght.ttf` | windows and dialog boxes (weight 650, width 100), organiser (640, 75), tooltips (500, 100) | [opensans](https://github.com/google/fonts/tree/8ffebe29130c319ffde1a8846a65a1ca77f26f53/ofl/opensans) | `36643644f318a812aab2d2ed3bb98f8cf0872527f835fe9398d95fe6b9adb878` |
| Anton Regular, copyright 2020 The Anton Project Authors | `anton/Anton-Regular.ttf` | newspaper headline | [anton](https://github.com/google/fonts/tree/8ffebe29130c319ffde1a8846a65a1ca77f26f53/ofl/anton) | `a4ba3a92350ebb031da0cb47630ac49eb265082ca1bc0450442f4a83ab947cab` |
| Manufacturing Consent Regular, copyright 2019 The Manufacturing Consent Project Authors | `manufacturing-consent/ManufacturingConsent-Regular.ttf` | newspaper masthead | [manufacturingconsent](https://github.com/google/fonts/tree/8ffebe29130c319ffde1a8846a65a1ca77f26f53/ofl/manufacturingconsent) | `5a965329cc99d7b8b22ddbdbf98ee3dfef111c68b5e7aba80128dbefb5427db3` |
| Barlow Condensed SemiBold, copyright 2017 The Barlow Project Authors | `barlow-condensed/BarlowCondensed-SemiBold.ttf` | newspaper sub-headline and article | [barlowcondensed](https://github.com/google/fonts/tree/8ffebe29130c319ffde1a8846a65a1ca77f26f53/ofl/barlowcondensed) | `7b619d14bc2327509a9ef32b0890f709626f7ecc9ff61191c2a4314c5499d2d9` |

The fonts are built into the game program, so every release package carries `LICENSES/OFL-1.1-fonts.txt`.
