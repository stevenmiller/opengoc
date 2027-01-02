# OpenGOC for macOS (experimental)

The app is designed for Apple silicon and Intel Macs. It does not contain the original game.
It reads your own Windows installation as data; it does not run the Windows executable.
The Mac build starts the game directly, without the Windows mod manager or its update check.

## Install and play

1. On Windows, install the original game you own. Copy **the whole installed folder** to
   a folder on your Mac, keeping the executable and all subfolders together. An installer
   or a shortcut is not sufficient. Keep the copy separate from the app and its settings.
2. Download `OpenGOC-<version>-macos.zip` from the [latest release](https://github.com/OpenGOC/opengoc/releases/latest),
   unzip it and drag `OpenGOC.app` to Applications. One app runs on Apple silicon and Intel Macs.
3. The build is ad-hoc signed, not notarized. Only open a build you trust. The first time,
   right-click the app in Finder, choose **Open**, then confirm **Open**. If Gatekeeper
   does not offer that choice, try opening the app once, then go to **System Settings →
   Privacy & Security** and choose **Open Anyway** for this app.
4. Choose the copied folder containing the original Windows executable. OpenGOC remembers
   the folder after it loads. If the folder moves, choose it again.

To change the choice, use Finder's **Go → Go to Folder** and enter
`~/Library/Application Support/OpenGOC`. Remove just the `game-dir` preference, then
reopen the app. Settings, the `Saved Games` folder and crash reports are under this same
OpenGOC folder. Do not put the original installation there.

When the copy contains several matching executables, select the right one explicitly
in Terminal (replace the example path). This one-off choice does not change the preference:

```sh
/Applications/OpenGOC.app/Contents/MacOS/OpenGOC --game-exe "$HOME/Games/My Copy/game.exe" --windowed
```

Use **Command-Q** to request a normal close. In the multiplayer waiting room the host
can copy the invitation with **Command-C**. The joining player can paste with **Command-V**.
Do not share invitations publicly. The window uses the Mac's backing resolution for
drawing and mouse input. If the default menu font is unavailable, set `OPENGOC_FONT`
and `OPENGOC_FONT_BOLD` to readable regular and bold TrueType files before starting.

## Build on a Mac

Install Xcode Command Line Tools (`xcode-select --install`) and stable Rust with rustup.
From the source root:

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo test --locked -p platform -p formats -p fix_registry -p launcher
bash tools/macos/build_app.sh
```

The script builds both release targets, uses `lipo` to combine them, makes the icon
from the project's PNG and signs the bundle locally. The default output is
`target/OpenGOC-macos.zip` (under `CARGO_TARGET_DIR` if set). An optional first argument
sets the output zip path. The macOS workflow is manual only.

## Verification still needed

Cross-target Rust checks do not link Apple frameworks or run the app. No physical Mac
has been tested yet. On both architectures, check linking, icon generation, signing,
Gatekeeper, folder selection and relaunch, save and reload, and the close confirmation.
Check Retina and external displays, fullscreen switching, mouse alignment, text and
clipboard shortcuts. Listen for effects and MP3 music including pause, resume and track
changes. With an audio device connected, the ignored queue smoke test can be run with
`cargo test -p platform audio_queue_recycles_buffers -- --ignored`.
