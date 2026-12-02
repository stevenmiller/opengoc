# SPDX-License-Identifier: GPL-3.0-or-later
# make_mod_bundle.ps1 - packages the launcher and both game builds outside the repository.
# The launcher defaults to game.exe (mods build); game-vanilla.exe is available in the Game program field.
#
#   powershell -ExecutionPolicy Bypass -File tools/make_mod_bundle.ps1 -Out D:/OpenGOC-Launcher
#
# Build the programs first:
#   cargo build --release -p launcher -p game
#   set CARGO_TARGET_DIR=target-mods & cargo build --release -p game --features mods
#
# -Launcher / -Game / -StandardGame override inputs. The output folder must be outside the repo; game files
# or runtime data from the player's install are never copied into it.
param(
    [Parameter(Mandatory = $true)][string]$Out,
    [string]$Launcher = "",
    [string]$Game = "",
    [string]$StandardGame = ""
)
$ErrorActionPreference = "Stop"
$repo = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if (-not $Launcher) { $Launcher = Join-Path $repo "target/release/opengoc-mods.exe" }
if (-not $StandardGame) { $StandardGame = Join-Path $repo "target/release/game.exe" }
if (-not $Game) { $Game = Join-Path $repo "target-mods/release/game.exe" }

foreach ($p in @($Launcher, $StandardGame, $Game)) {
    if (-not (Test-Path -LiteralPath $p -PathType Leaf)) {
        throw "missing $p`n  build it first: cargo build --release -p launcher -p game; set CARGO_TARGET_DIR=target-mods & cargo build --release -p game --features mods"
    }
}

# The launcher reads the game program's own answer line out of the file instead of starting the program
# (docs/mods-launcher.md section 4), so a stale game.exe built before that line existed would leave
# "Play with mods" off — and an older launcher would have started the game while checking. Refuse to
# bundle a program that carries no answer at all, and warn when it is the plain build.
$bytes = [System.IO.File]::ReadAllBytes($Game)
$gameText = [System.Text.Encoding]::GetEncoding(28591).GetString($bytes)   # one char per byte
$hasMods = $gameText.Contains("mods-supported: yes")
$hasPlain = $gameText.Contains("mods-supported: no")
if (-not ($hasMods -or $hasPlain)) {
    Write-Host "make_mod_bundle: the game program has no mod-support answer: it is a stale or unrelated build." -ForegroundColor Red
    Write-Host "  rebuild it: cargo build --release -p launcher; set CARGO_TARGET_DIR=target-mods & cargo build --release -p game --features mods"
    exit 1
}
if (-not $hasMods) {
    throw "-Game must be the mods build (mods-supported: yes)"
}
$standardBytes = [System.IO.File]::ReadAllBytes($StandardGame)
$standardText = [System.Text.Encoding]::GetEncoding(28591).GetString($standardBytes)
if (-not $standardText.Contains("mods-supported: no")) {
    throw "-StandardGame must be a plain build (mods-supported: no)"
}
Write-Host "game.exe: mod layer present; game-vanilla.exe: standard build (both answer lines found)"

$outFull = [System.IO.Path]::GetFullPath($Out)
$repoTrim = $repo.TrimEnd('\', '/')
if ($outFull.TrimEnd('\', '/').StartsWith($repoTrim, [StringComparison]::OrdinalIgnoreCase)) {
    throw "the bundle folder must be outside the repo ($repo); pass -Out with a folder elsewhere"
}
New-Item -ItemType Directory -Force -Path $outFull | Out-Null
Copy-Item -LiteralPath $Launcher -Destination (Join-Path $outFull "OpenGOC Mods.exe") -Force
Copy-Item -LiteralPath $Game -Destination (Join-Path $outFull "game.exe") -Force
Copy-Item -LiteralPath $StandardGame -Destination (Join-Path $outFull "game-vanilla.exe") -Force

# ASCII on purpose: Windows PowerShell's `>` writes a byte-order mark, which some readers show as text.
$readme = @"
OpenGOC bundle

  OpenGOC Mods.exe   full profile and mod manager
  game.exe           standard game build with the optional mods layer (launcher default)
  game-vanilla.exe   standard game build with mods compiled out

Setup
  1. Run OpenGOC Mods.exe.
  2. Select your game's executable file with Browse...; no install location is filled in automatically.
  3. The default "Game program" is game.exe beside the launcher. To use the plain build instead, browse
     to game-vanilla.exe. Choose or create a profile and tick the mods you want.
  4. Close the game before starting the next test. Do not test by overwriting or editing a game save.

OWNER TEST SHEET - try each item in order; close the game before changing its profile.

1. Minimap drag and recenter
   In Ctrl+M, enable Minimap, then start with "Play (with these mods)". In Street view, drag the minimap
   panel to another corner/position and release; click a map point without dragging. Switch to City Plan.
   PASS: the panel stays within the game frame, its new position survives closing/reopening the game with
   this profile, the click recentres the Street camera, and the outlined viewport follows in both views.

2. Street zoom cycle, zoom out and quality
   Enable Street zoom. In Street view, wheel in/out through the zoom levels; continue zooming out past 1x
   to 0.75x, 0.5x and 0.25x, then zoom back in. Also try +, -, and Home. Test with the pointer over a
   recognizable tile and then outside the Street client. At 1.25x compare Smooth and Sharp in Ctrl+M.
   PASS: wheel levels cycle without getting stuck; the point under the pointer stays anchored; keyboard
   zoom uses the client centre if the pointer is outside; Home returns to 1x; 0.25x is usable and returns
   to 1x; Smooth/Sharp differ only at fractional zooms above 1x. Close/reopen with the same profile.
   PASS: the selected zoom returns; the game's global display setting and the vanilla profile are unchanged.

3. Unit info
   Enable Unit info and hover people, then a vehicle, in Street view. Hover a hood with a weapon or fight
   order if one is available; do not click the panel.
   PASS: the panel follows the hovered/selected actor and shows only carried values (id/class, position,
   facing, weapon/order/fight health when present). It is read-only; no name or guessed health is invented.

4. Command palette
   Enable Command palette. In Street view press Ctrl+P (F10 is also an alias); use Up/Down, Enter and Esc.
   Repeat in City Plan and the organiser.
   PASS: palette opens/closes, lists only commands available in that view, and Enter invokes the chosen
   existing game action. Street-only zoom/orders do not appear in City Plan; Begin Week appears in organiser.

5. Gang overview
   Enable Gang overview and check Street, then City Plan. Disable it and check both again.
   PASS: the read-only panel shows copied cash, current-week income, territory-block count and FBI
   suspicion (labelled heat); disabling the mod removes it.

6. Launcher profile, Play/build selection and fullscreen UX
   Hover the mod rows to read the descriptions. Choose a custom profile with a mod enabled, then click
   "Vanilla" and switch back to the custom profile.
   PASS: Vanilla selects the empty profile without deleting/changing the custom one; the mod row has
   a one-line description and a full tooltip.
   Edit Game folder and move focus away, close/reopen the launcher.
   PASS: the folder and last profile are remembered. Set Game program to game.exe and test both Play
   buttons; then set it to game-vanilla.exe.
   PASS: game.exe supports the selected mod profile; vanilla Play passes no mod override. game-vanilla.exe
   displays a clear no-mod-support status, disables mod Play, and still starts from "Play vanilla". The
   launcher never launches the game just to probe it.
   With game.exe selected and no prior display preference, click "Play vanilla (no mods)".
   PASS: first launch opens borderless fullscreen at the desktop size. Press F11 (or Alt+Enter) to switch
   to windowed and again to restore fullscreen. A display choice already saved on this PC takes precedence
   over the first-run default; do not delete existing settings just to run this check.

7. Street camera
   Enable Street camera and leave all four of its settings off first. In Street view confirm edge scrolling,
   WASD/arrows, the middle button and the wheel do nothing extra (the game's own controls are unchanged).
   Now tick each setting in turn: edge scroll, keys, middle drag, wheel (off/zoom/scroll).
   PASS: the view pans smoothly inside the map, stops at the map edge, never scrolls while the pointer is
   over a panel or outside the street client, and the game's own click/command behaviour is untouched.

8. Event log and panel stacking
   Enable Event log together with Unit info and the Minimap (all three on one profile) and play a few weeks.
   PASS: the event log sits at the top-right with the unit info directly above/below it - no panel covers
   another at 800x600, 1920x1080 or 2560x1440 - and the log lists the newest week's messages, scrolls with
   the wheel, and never shows an empty line. Turning the log off removes the panel and leaves the others.
   Panel stacking rule: every panel the mods draw takes a slot of its corner, the minimap keeps the bottom-left,
   and panels that ask for the same corner line up under each other with a 4-pixel gap, 6 pixels from the frame
   edge, above the optional bottom HUD's strip. No panel ever overlaps another.

9. View size (hi-res street; off by default)
   In the launcher's View size row choose 1920x1080 (or 2560x1440), then Play. Look at the organiser, the

   building window, the city plan and the street view. Repeat with Street zoom enabled at 0.5x and 2x.
   PASS: the game frame is the chosen size; the organiser book and week-end box stay centred; City Plan and
   Street fill the larger client with the HUD docked; the street shows exactly 1x zoom unless Street zoom is
   enabled. At 0.5x the view shows more city and clamps at the map edge. At 2x the zoom layers on the larger
   client. At 2560x1440 the toolbar icons stay left, message buttons stay right, all frame borders show and
   the close box stays top-left. Open a building window and person popup; PASS: both stay native-sized near
   the top-left. Custom entry: type 1280x720 and Play; an invalid entry (e.g. 800x600) shows a message and
   restores the previous choice. Choose Native to return to 640/800/1024 behavior and parity. A 1920x1080
   frame in a same-size window is 1:1. F11 / Alt+Enter toggles fullscreen; Ctrl+F11 cycles fit/integer/stretch;
   Shift+F11 changes sharp/smooth presentation filtering.
   UI scale (optional): then set UI scale to 2x beside the view size (2560x1440 or 3840x2160). The toolbar,
   the clock, the windows and the organiser are twice as large (a building window and person popup then double
   too) while the street keeps its own tile scale and the same tiles. Eyeball at 2x: building window (title bar,
   strip buttons, portrait square, text, drag, close and resize); person popup; message log; tagged list; week-end
   box; help/tips; quit dialog; organiser pages and save-name/confirm boxes; Street/City Plan toolbar; and every
   enabled mod panel / Bottom HUD. Check the pointer hand and tooltips line up with controls. Then set UI scale
   back to 1x.
   PASS: no window/popup clips or jumps, clicks land on the control under the pointer, the street shows the same
   tiles as at 1x, and setting UI scale back to 1x restores the small UI.

10. Game button click sound
   Ensure game sound is enabled and the game was not launched with --mute. Click an organiser page tab, a toolbar
   button and a message-log button.
   PASS: accepted game-window button presses play the normal short click; map clicks and non-button areas do not
   invent a click. If there is no audio device, note that and continue.

11. Version and safe missing-install message box
   Open PowerShell in this bundle folder and run `.\game.exe --version`; confirm it prints a version/build line and
   exits without opening a game window. To trigger the missing-install dialog safely, create an empty temporary
   folder and point the game only there:
      `New-Item -ItemType Directory -Force "`$env:TEMP\opengoc-empty-install"`
      `.\game.exe --game-dir "`$env:TEMP\opengoc-empty-install"`
   Read and dismiss the error message box with OK. This is deliberately an empty temp folder, not the real install;
   do not edit or move any game files. Remove the empty folder afterward if desired.
   PASS: the first command prints one version/build line and exits; the second explains that the install is missing
   or invalid in a message box, then exits after dismissal. `--no-message-box` is for automation only.

12. Hotkey help
   Enable Hotkey help and the Command palette and Street zoom mods. Press Ctrl+H; inspect the listed game keys and active-mod shortcuts, then press Ctrl+H again. Disable Street zoom and reopen the help.
   PASS: Ctrl+H opens/closes the overlay; enabled mods' declared shortcuts are listed, disabled mods' shortcuts are absent, and the game-key list remains. The overlay does not trigger the underlying game controls.

13. Save backup (use a disposable save only)
   Enable Save backup with 3 copies and use only a disposable save in the port's `Saved Games` folder. Replace it twice through the organiser Save panel; if autosave is tested, use only this disposable setup. Never point the test at the install's Saved Games or a real campaign save.
   PASS: `.bak1` contains the immediately previous bytes, `.bak2` the older bytes, and the configured number of siblings is retained beside the test save. Verify the install folder is unchanged. If no safe disposable setup is available, skip this item.

14. Crash-log handling (do not force a crash)
   Never deliberately crash the game. If an unexpected panic occurs during the other checks, note the message-box
   text and check `%LOCALAPPDATA%\OpenGOC\crash-logs` for the named `crash-*.log`. Keep the file for the report.
   PASS: the diagnostic identifies the log path; the file records build, source location and backtrace, but omits
   the panic text. If no panic occurs, mark this item not triggered.

15. Mod safe mode and panic status
   Run `OpenGOC Mods.exe --self-test`. It uses only temporary test files and checks the safe-mode note and the default
   Play vanilla button without crashing or starting the game. During ordinary play checks, never force a panic. If
   a mod panic is contained or a game panic happens naturally, open Ctrl+M after recovery and inspect the affected
   mod row; relaunch the launcher after a game panic.
   PASS: self-test reports safe mode and Play vanilla as default. After a naturally occurring mod panic, Ctrl+M
   marks the responsible row `[disabled: panic]`; after a game panic, the launcher recommends Play vanilla.
   If no natural panic occurred, mark the live portion not triggered.

16. Profile export and import
   Export a test profile to a `.toml` file under a temporary folder, then import it. Import creates a separate
   `imported` profile; review its enabled mods, order and settings. To verify unknown-ID handling, edit only a
   copy of the exported profile to add a valid `[not-installed]` section with `enabled = true`, then import that
   copy. Do not run any program from an imported file; profile import accepts data only.
   PASS: the exported file is one profile file; import preserves supported settings/order, skips the test unknown
   id with a visible message, and does not overwrite the source profile. Delete the test profile/files afterward.

Test boundary: the overlays are presentation-only. Do not edit the install or test save; report any crash,
clipped panel, overlap, misplaced minimap or zoom point that moves unexpectedly. Keep any crash log for the report.

Profiles:  %LOCALAPPDATA%\OpenGOC\mods\profiles\<name>.toml (vanilla is the empty built-in profile)
Launcher:  %LOCALAPPDATA%\OpenGOC\launcher\settings.ini

This bundle contains executables only, no game data. It needs your own install. "Play vanilla" passes no mod
profile override. The launcher reads a program's mod-support marker from its file; it never runs a program
just to check support. For a manual check: OpenGOC Mods.exe --probe <path to game.exe>.
For the launcher window self-test: OpenGOC Mods.exe --self-test [--png <path>] [--report <path>].
"@
[System.IO.File]::WriteAllText((Join-Path $outFull "README.txt"), $readme, (New-Object System.Text.ASCIIEncoding))

$l = Get-Item -LiteralPath (Join-Path $outFull "OpenGOC Mods.exe")
$g = Get-Item -LiteralPath (Join-Path $outFull "game.exe")
$v = Get-Item -LiteralPath (Join-Path $outFull "game-vanilla.exe")
Write-Host ("make_mod_bundle: {0}" -f $outFull)
Write-Host ("  OpenGOC Mods.exe {0:N0} bytes (from {1})" -f $l.Length, $Launcher)
Write-Host ("  game.exe         {0:N0} bytes (from {1})" -f $g.Length, $Game)
Write-Host ("  game-vanilla.exe {0:N0} bytes (from {1})" -f $v.Length, $StandardGame)
Write-Host "  README.txt"
