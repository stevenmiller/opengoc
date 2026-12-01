# SPDX-License-Identifier: GPL-3.0-or-later
# check_public_tree.ps1 - does the candidate public tree build, and do the tests that need no game data pass?
#
# usage: powershell -ExecutionPolicy Bypass -File tools/check_public_tree.ps1 -Tree <candidate tree> [-Work <folder>]
#                                                                                   [-SkipBuild] [-SkipTests] [-Cleanup]
#
# What it does
#   1. Copies <candidate tree> into a new work folder (default under %TEMP%) and builds there, with its own
#      CARGO_TARGET_DIR, so a build cannot pass on a cache filled from the private working copy. That is the one
#      deliberate exception to "cargo builds share one target folder": a release candidate has to compile from
#      nothing but the files that would be published.
#   2. Runs the test packages that need no game data (see the list below) with OPENGOC_GAME_DIR REMOVED from the
#      environment, so a test that needs the install has to skip itself: a test that needs input and fails instead
#      is a defect of the public tree, and this script fails for it.
#   3. Prints counts (build result, passed / failed / ignored per the cargo "test result" lines, the skip lines it
#      saw) and exits 1 when the build or a test failed. Logs stay in the work folder.
#
# Test packages here: formats, platform, mods and launcher (no game data), plus editor_core (its tests skip
# themselves when OPENGOC_GAME_DIR is missing). The game, sim and editor packages are NOT run: their
# test modules include files the public tree does not carry, so they do not compile there - see
# docs/release/test-inputs.md. Use -SkipTests for a build-only check of those packages.
#
# The script writes nothing into the candidate tree and never touches the game install.

[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Tree,
    [string]$Work = '',
    [switch]$SkipBuild,
    [switch]$SkipTests,
    [switch]$Cleanup,
    [string]$Cargo = 'cargo'
)

$ErrorActionPreference = 'Stop'

function Fail([string]$message) {
    Write-Host "check_public_tree: FAILED: $message"
    exit 1
}

# Find cargo: an explicit -Cargo must exist; otherwise the PATH, else the usual rustup install under the profile.
$cargoPath = ''
if ($Cargo -ne 'cargo') {
    if (Test-Path -LiteralPath $Cargo -PathType Leaf) {
        $cargoPath = (Resolve-Path -LiteralPath $Cargo).Path
    }
    else {
        $found = Get-Command $Cargo -ErrorAction SilentlyContinue
        if ($found) { $cargoPath = $found.Source }
    }
    if ($cargoPath -eq '') { Fail "cargo not found at -Cargo $Cargo" }
}
else {
    $found = Get-Command 'cargo' -ErrorAction SilentlyContinue
    if ($found) { $cargoPath = $found.Source }
    if ($cargoPath -eq '') {
        $guesses = @()
        if ($env:USERPROFILE) { $guesses += (Join-Path $env:USERPROFILE '.cargo/bin/cargo.exe') }
        if ($env:CARGO_HOME) { $guesses += (Join-Path $env:CARGO_HOME 'bin/cargo.exe') }
        foreach ($guess in $guesses) {
            if (Test-Path -LiteralPath $guess -PathType Leaf) { $cargoPath = $guess; break }
        }
    }
    if ($cargoPath -eq '') { Fail "cargo not found: pass -Cargo <path to cargo.exe>, or put it on PATH" }
}
if ($SkipBuild -and $SkipTests) {
    Fail 'nothing to check: -SkipBuild and -SkipTests are both set'
}

if (-not (Test-Path -LiteralPath $Tree -PathType Container)) { Fail "not a folder: $Tree" }
$source = (Resolve-Path -LiteralPath $Tree).Path
if (Test-Path -LiteralPath (Join-Path $source '.git')) {
    Fail "$source is a git work tree, not a candidate public tree (build it with tools/make_public_tree.py)"
}
if (-not (Test-Path -LiteralPath (Join-Path $source 'Cargo.toml'))) { Fail "$source has no Cargo.toml" }
$top = @(Get-ChildItem -LiteralPath $source -Force)
if ($top.Count -eq 0) { Fail "$source is empty" }

if ($Work -eq '') {
    $Work = Join-Path $env:TEMP ('opengoc-public-check-' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
}
$Work = [System.IO.Path]::GetFullPath($Work)
if (Test-Path -LiteralPath $Work) { Fail "$Work already exists; give a new -Work folder (this script never reuses one)" }
New-Item -ItemType Directory -Path $Work | Out-Null
$copy = Join-Path $Work 'tree'
$target = Join-Path $Work 'target'
$logs = Join-Path $Work 'logs'
New-Item -ItemType Directory -Path $logs | Out-Null

Write-Host "check_public_tree: tree   $source"
Write-Host "check_public_tree: work   $Work"

# Copy the tree. robocopy exit codes below 8 mean success (1..7 are "files copied / extras" notes).
robocopy $source $copy /E /NFL /NDL /NJH /NJS /NP | Out-Null
$copyCode = $LASTEXITCODE
$LASTEXITCODE = 0
if ($copyCode -ge 8) { Fail "copying the tree failed (robocopy exit $copyCode)" }
$files = @(Get-ChildItem -LiteralPath $copy -Recurse -File)
Write-Host "check_public_tree: copied $($files.Count) file(s)"

# Prove the build needs nothing from this machine's game setup.
$saved = @{}
foreach ($name in @('OPENGOC_GAME_DIR', 'CARGO_TARGET_DIR', 'CARGO_BUILD_JOBS', 'RUST_TEST_THREADS')) {
    $saved[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
}
Remove-Item Env:OPENGOC_GAME_DIR -ErrorAction SilentlyContinue
$env:CARGO_TARGET_DIR = $target
$env:CARGO_BUILD_JOBS = '4'
$env:RUST_TEST_THREADS = '2'

$version = (& $cargoPath --version 2>&1 | Select-Object -First 1)
Write-Host "check_public_tree: $cargoPath ($version); OPENGOC_GAME_DIR is unset for every step"

function Write-MissingInputHint([string]$log) {
    # A build that fails on a missing file is the expected symptom when a keep-out file is required by the code.
    $hits = @(Get-Content -LiteralPath $log | Select-String -Pattern "couldn't find file|couldn't read |cannot find the path")
    if ($hits.Count -gt 0) {
        Write-Host ("check_public_tree: hint: {0} missing-file error(s); the code requires a kept-out file (see docs/release/test-inputs.md)" -f $hits.Count)
    }
}

function Invoke-Step([string]$name, [string[]]$cargoArgs, [string]$log) {
    $start = Get-Date
    Write-Host "check_public_tree: $name ..."
    # A native command's stderr lines become error records when redirected; with ErrorActionPreference Stop that
    # would abort the script on the compiler's first progress message, so the preference is relaxed for the call.
    $strict = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    & $cargoPath @cargoArgs 2>&1 | Tee-Object -FilePath $log | Out-Null
    $code = $LASTEXITCODE
    $ErrorActionPreference = $strict
    $LASTEXITCODE = 0
    $elapsed = (Get-Date) - $start
    $seconds = [int]$elapsed.TotalSeconds
    Write-Host ("check_public_tree: {0}: exit {1} after {2} s (log {3})" -f $name, $code, $seconds, $log)
    return $code
}

$manifest = Join-Path $copy 'Cargo.toml'
$result = 0

if (-not $SkipBuild) {
    $code = Invoke-Step 'build' @('build', '--release', '-p', 'game', '--manifest-path', $manifest) (Join-Path $logs 'build.log')
    if ($code -ne 0) {
        $result = 1
        Write-Host 'check_public_tree: build output tail:'
        Get-Content -LiteralPath (Join-Path $logs 'build.log') -Tail 30 | ForEach-Object { Write-Host "  $_" }
        Write-MissingInputHint (Join-Path $logs 'build.log')
        Fail 'the candidate tree does not build with --release -p game'
    }
    $code = Invoke-Step 'build (mods feature)' @('build', '--release', '-p', 'game', '--features', 'mods', '--manifest-path', $manifest) (Join-Path $logs 'build-mods.log')
    if ($code -ne 0) {
        $result = 1
        Write-Host 'check_public_tree: build (mods) output tail:'
        Get-Content -LiteralPath (Join-Path $logs 'build-mods.log') -Tail 30 | ForEach-Object { Write-Host "  $_" }
        Write-MissingInputHint (Join-Path $logs 'build-mods.log')
        Fail 'the candidate tree does not build with --release -p game --features mods'
    }
    # The launcher (docs/mods-launcher.md): a separate app, part of the public tree.
    $code = Invoke-Step 'build (launcher)' @('build', '--release', '-p', 'launcher', '--manifest-path', $manifest) (Join-Path $logs 'build-launcher.log')
    if ($code -ne 0) {
        $result = 1
        Write-Host 'check_public_tree: build (launcher) output tail:'
        Get-Content -LiteralPath (Join-Path $logs 'build-launcher.log') -Tail 30 | ForEach-Object { Write-Host "  $_" }
        Write-MissingInputHint (Join-Path $logs 'build-launcher.log')
        Fail 'the candidate tree does not build with --release -p launcher'
    }
}

if (-not $SkipTests) {
    $packages = @('formats', 'platform', 'mods', 'launcher', 'editor_core')
    $testArgs = @('test', '--release', '--no-fail-fast', '--manifest-path', $manifest)
    foreach ($package in $packages) { $testArgs += @('-p', $package) }
    $log = Join-Path $logs 'tests.log'
    $code = Invoke-Step ('tests: ' + ($packages -join ', ')) $testArgs $log
    $lines = @(Get-Content -LiteralPath $log)
    $passed = 0
    $failed = 0
    $ignored = 0
    foreach ($line in $lines) {
        if ($line -match 'test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored') {
            $passed += [int]$Matches[2]
            $failed += [int]$Matches[3]
            $ignored += [int]$Matches[4]
        }
    }
    $skips = @($lines | Where-Object { $_ -match '^skip|skip:' }).Count
    Write-Host ("check_public_tree: tests: {0} passed, {1} failed, {2} ignored, {3} skip line(s)" -f $passed, $failed, $ignored, $skips)
    if ($code -ne 0 -or $failed -gt 0 -or ($passed + $failed + $ignored) -eq 0) {
        $result = 1
        Write-Host 'check_public_tree: test output tail:'
        $lines | Select-Object -Last 40 | ForEach-Object { Write-Host "  $_" }
        Fail 'a test that needs no game data failed, or no test ran at all'
    }
}

foreach ($name in $saved.Keys) {
    if ($null -eq $saved[$name]) { Remove-Item ("Env:" + $name) -ErrorAction SilentlyContinue }
    else { Set-Item -Path ("Env:" + $name) -Value $saved[$name] }
}

if ($result -eq 0) {
    if ($SkipBuild) {
        Write-Host "check_public_tree: OK - the no-game-data tests pass (build skipped, so this is not a build check)"
    }
    elseif ($SkipTests) {
        Write-Host "check_public_tree: OK - the candidate tree builds (tests skipped)"
    }
    else {
        Write-Host "check_public_tree: OK - the candidate tree builds and the no-game-data tests pass"
    }
}
Write-Host "check_public_tree: logs in $logs"

if ($Cleanup) {
    $reparse = @(Get-ChildItem -LiteralPath $Work -Recurse -Force | Where-Object {
        ($_.Attributes -band [IO.FileAttributes]::ReparsePoint) -eq [IO.FileAttributes]::ReparsePoint })
    $tempRoot = [System.IO.Path]::GetFullPath($env:TEMP)
    if ($reparse.Count -gt 0) {
        Write-Host "check_public_tree: not cleaning up: $($reparse.Count) reparse point(s) under $Work"
    }
    elseif (-not $Work.StartsWith($tempRoot, [StringComparison]::OrdinalIgnoreCase)) {
        Write-Host "check_public_tree: not cleaning up: $Work is not under $tempRoot"
    }
    else {
        Remove-Item -LiteralPath $Work -Recurse -Force
        Write-Host "check_public_tree: removed $Work"
    }
}

exit $result
