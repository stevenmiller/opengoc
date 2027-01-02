# Independent mode (in progress)

> **In progress, not released.** Independent mode is still being built. It is not in the downloads, only in builds made from the source, and cities, rules and saves may change between versions.

Independent mode supplies OpenGOC's own city data, people, art and wording. You can use it without a GOC installation. Expect different business matches and opening conditions.

## Start a practice city

From a source checkout use stable Rust with Cargo, Python 3.10 or newer and Blender 5.2 or newer. Even the quick build renders interface art. Install the image dependencies with `python -m pip install Pillow numpy`. Build the game with `cargo build --release -p game`. In the repository root run `python tools/independent.py ../my-city` using a fresh destination. Set `OPENGOC_ASSET_PACK` to the absolute path of the resulting pack directory and `OPENGOC_ASSET_MODE` to `independent`. Leave the install settings unset. Launch OpenGOC with `--mute` and open New Game → Game Options → Scenarios.

For a gentle opening try Dockside Dues. Seed 8596 gives six hoods, one business, $6,000 and peace with the three rivals. For a harder comparison, Last Train to Cinder starts with $3,400, two businesses and a weak economy on seed 19492.


> Source: player independent-mode and independent.py.

## What changes

Use the same checkout to build data and pictures. The helper's `--full` option builds the larger artwork set. Add `--sound` for project sound effects. Music, voices, videos and playable tutorials are unavailable. Use [Getting started](index.md) for a first-week exercise and GU45 for the pairings actually in your pack.


> Source: player independent-mode and fronts.
