# SPDX-License-Identifier: GPL-3.0-or-later
# Local, offline release check. All generated output stays outside the repository.
# Usage: powershell -ExecutionPolicy Bypass -File tools/release_check.ps1 -GameDir <your install> -Out <new export folder> [-PrivateNames <private list>] [-CleanExport] [-ScreenWalk]
# -CleanExport (optional, slow): also export HEAD with `git archive` into a temporary folder and run
# `cargo test --release --workspace` there - a tree with none of the gitignored private fixtures, i.e. the test
# suite a fresh clone sees (docs/release-checklist.md "Local release check").
# -ScreenWalk (optional): render supported UI frames and compare them with the private baseline; see docs/status/render-oracle.md.
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$GameDir,
    [Parameter(Mandatory = $true)][string]$Out,
    [string]$PrivateNames = '',
    [switch]$CleanExport,
    [switch]$ScreenWalk,
    [string]$ScreenWalkSave = '',
    [switch]$MonkeySoak
)

$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$python = Get-Command python -ErrorAction SilentlyContinue
if (-not $python) { throw 'Python was not found on PATH. Install Python 3 and try again.' }
$cargo = Get-Command cargo -ErrorAction SilentlyContinue
if (-not $cargo -and $env:USERPROFILE) {
    $cargoExe = Join-Path $env:USERPROFILE '.cargo/bin/cargo.exe'
    if (Test-Path -LiteralPath $cargoExe -PathType Leaf) {
        $env:PATH = (Split-Path -Parent $cargoExe) + ';' + $env:PATH
        $cargo = Get-Command cargo -ErrorAction SilentlyContinue
    }
}
if (-not $cargo) { throw 'Cargo was not found. Install Rust or put cargo on PATH, then try again.' }
if (-not (Test-Path -LiteralPath $GameDir -PathType Container)) { throw "Game folder not found: $GameDir" }

function FullPath([string]$Path) { [System.IO.Path]::GetFullPath($Path) }
function Assert-OutsideRepo([string]$Path, [string]$Label) {
    $full = FullPath $Path
    $prefix = $repo.TrimEnd('\', '/') + [System.IO.Path]::DirectorySeparatorChar
    if ($full.Equals($repo, [StringComparison]::OrdinalIgnoreCase) -or
        $full.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) {
        throw "$Label must be outside the repository: $full"
    }
    return $full
}

$outFull = Assert-OutsideRepo $Out 'Export folder'
if (Test-Path -LiteralPath $outFull) { throw "Export folder already exists; choose a new path: $outFull" }
$gameFull = (Resolve-Path -LiteralPath $GameDir).Path
$privateFull = ''
if ($PrivateNames) {
    if (-not (Test-Path -LiteralPath $PrivateNames -PathType Leaf)) { throw "Private-name list not found: $PrivateNames" }
    $privateFull = Assert-OutsideRepo $PrivateNames 'Private-name list'
}
$total = 6 + [int]([bool]$CleanExport) + [int]([bool]$ScreenWalk) + [int]([bool]$MonkeySoak)
$nextStep = 6
$run = Join-Path ([System.IO.Path]::GetTempPath()) ('opengoc-release-check-' + [guid]::NewGuid().ToString('N'))
$report = Join-Path $run 'export-report.txt'
$work = Join-Path $run 'build-and-test'
New-Item -ItemType Directory -Path $run | Out-Null

Push-Location $repo
try {
    Write-Host "release_check: 1/$total public guard on the working tree"
    & $python.Source tools/public_guard.py --all
    if ($LASTEXITCODE -ne 0) { throw 'Public guard failed.' }

    Write-Host "release_check: 2/$total dry-run public export and source scan"
    $exportArgs = @('tools/make_public_tree.py', $outFull, '--tree', '.', '--tracked-or-untracked', '--game-dir', $gameFull, '--report', $report)
    if ($privateFull) { $exportArgs += @('--private-names', $privateFull) }
    & $python.Source @exportArgs
    if ($LASTEXITCODE -ne 0) { throw "Public export or scan gate failed (exit $LASTEXITCODE). See $report" }

    Write-Host "release_check: 3/$total SPDX header check"
    & $python.Source tools/add_spdx_headers.py $outFull --check
    if ($LASTEXITCODE -ne 0) { throw 'SPDX header check failed.' }

    Write-Host "release_check: 4/$total clean candidate builds and tests (no game files)"
    & powershell -ExecutionPolicy Bypass -File (Join-Path $repo 'tools/check_public_tree.ps1') -Tree $outFull -Work $work
    if ($LASTEXITCODE -ne 0) { throw 'Candidate build or no-game-data tests failed.' }

    Write-Host "release_check: 5/$total test-only player packages (plain and mods-enabled)"
    $packageBuilder = Join-Path $outFull 'tools/make_player_package.ps1'
    $plainPackage = Join-Path $run 'opengoc-player-plain-test'
    $modsPackage = Join-Path $run 'opengoc-player-mods-test'
    & powershell -ExecutionPolicy Bypass -File $packageBuilder -Out $plainPackage -TestOnly
    if ($LASTEXITCODE -ne 0) { throw 'Plain test-only player package failed.' }
    & powershell -ExecutionPolicy Bypass -File $packageBuilder -Out $modsPackage -IncludeMods -TestOnly
    if ($LASTEXITCODE -ne 0) { throw 'Mods-enabled test-only player package failed.' }

    if ($CleanExport) {
        Write-Host "release_check: $nextStep/$total clean-export workspace tests (git archive of HEAD, no private files)"
        $clean = Join-Path $run 'clean-export'
        $zip = Join-Path $run 'clean-export.zip'
        New-Item -ItemType Directory -Path $clean | Out-Null
        & git -C $repo archive --format=zip -o $zip HEAD
        if ($LASTEXITCODE -ne 0) { throw 'git archive of HEAD failed.' }
        # Expand-Archive, not `tar`: Git's MSYS tar.exe can come first on PATH and reads "C:\..." as a remote host
        Expand-Archive -LiteralPath $zip -DestinationPath $clean -Force
        if ($LASTEXITCODE -ne 0) { throw 'Unpacking the clean export failed.' }
        Push-Location $clean
        try {
            $env:OPENGOC_GAME_DIR = $gameFull
            & $cargo.Source test --release --workspace --no-fail-fast
            if ($LASTEXITCODE -ne 0) { throw 'Clean-export workspace tests failed.' }
        }
        finally {
            Pop-Location
        }
        $nextStep++
    }

    if ($ScreenWalk) {
        if (-not $ScreenWalkSave) { throw 'Pass -ScreenWalkSave with the same installed save used to record the private baseline.' }
        Write-Host "release_check: $nextStep/$total headless screen-walk regression gate"
        & $cargo.Source build --release -p game --bin game
        if ($LASTEXITCODE -ne 0) { throw 'Screen-walk game build failed.' }
        & $python.Source tools/screen_walk.py --game-dir $gameFull --save $ScreenWalkSave
        if ($LASTEXITCODE -ne 0) { throw 'Screen-walk regression gate failed.' }
        $nextStep++
    }

    if ($MonkeySoak) {
        Write-Host "release_check: $nextStep/$total short seeded player-action soak (seeds 1..5)"
        $oldGameDir = $env:OPENGOC_GAME_DIR
        $oldSeed = $env:MONKEY_SEED
        $oldWeeks = $env:MONKEY_WEEKS
        $oldTestThreads = $env:RUST_TEST_THREADS
        try {
            $env:OPENGOC_GAME_DIR = $gameFull
            $env:MONKEY_WEEKS = '1'
            $env:RUST_TEST_THREADS = '1'
            foreach ($seed in 1..5) {
                $env:MONKEY_SEED = [string]$seed
                & $cargo.Source test --release -p game --bin game seeded_player_actions_20_weeks -- --ignored
                if ($LASTEXITCODE -ne 0) { throw "Player-action soak failed for seed $seed." }
            }
        }
        finally {
            $env:OPENGOC_GAME_DIR = $oldGameDir
            $env:MONKEY_SEED = $oldSeed
            $env:MONKEY_WEEKS = $oldWeeks
            $env:RUST_TEST_THREADS = $oldTestThreads
        }
        $nextStep++
    }

    Write-Host "release_check: $total/$total local-only dry run complete; nothing was committed, pushed, or published."
    Write-Host "release_check: export $outFull"
    Write-Host "release_check: test packages $plainPackage and $modsPackage (NOT FOR DISTRIBUTION)"
    Write-Host "release_check: logs  $run"
}
catch {
    Write-Host "release_check: FAILED: $($_.Exception.Message)" -ForegroundColor Red
    Write-Host "release_check: private output and logs remain at $run"
    exit 1
}
finally {
    Pop-Location
}
