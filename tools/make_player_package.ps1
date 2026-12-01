# SPDX-License-Identifier: GPL-3.0-or-later
# Build a minimal Windows player folder outside the repository; no game data is copied.
# Usage: powershell -ExecutionPolicy Bypass -File tools/make_player_package.ps1 -Out <new folder> [-IncludeMods]
# The root NOTICE must be owner-approved. -TestOnly is for local packaging tests only and emits a conspicuous
# placeholder NOTICE; that output must never be distributed.
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Out,
    [switch]$IncludeMods,
    [switch]$TestOnly
)

$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path

function Fail([string]$Message) {
    throw "make_player_package: $Message"
}

function Invoke-Native([string]$File, [string[]]$Arguments, [string]$WorkingDirectory) {
    Push-Location $WorkingDirectory
    $strict = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $lines = @(& $File @Arguments 2>&1 | ForEach-Object { $_.ToString() })
    $code = $LASTEXITCODE
    $LASTEXITCODE = 0
    $ErrorActionPreference = $strict
    Pop-Location
    [pscustomobject]@{ ExitCode = $code; Output = $lines }
}

function Require-File([string]$Path, [string]$Label) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { Fail "required $Label is missing: $Path" }
}

function Assert-OutsideGitWorktree([string]$Path) {
    $cursor = Get-Item -LiteralPath $Path
    while ($null -ne $cursor) {
        if (Test-Path -LiteralPath (Join-Path $cursor.FullName '.git')) {
            Fail "output must be outside every Git worktree; found .git at $($cursor.FullName)"
        }
        $cursor = $cursor.Parent
    }
}

$cargo = Get-Command cargo -ErrorAction SilentlyContinue
if (-not $cargo -and $env:USERPROFILE) {
    $cargoExe = Join-Path $env:USERPROFILE '.cargo/bin/cargo.exe'
    if (Test-Path -LiteralPath $cargoExe -PathType Leaf) {
        $env:PATH = (Split-Path -Parent $cargoExe) + ';' + $env:PATH
        $cargo = Get-Command cargo -ErrorAction SilentlyContinue
    }
}
if (-not $cargo) { Fail 'Cargo was not found; install Rust or put cargo on PATH.' }

$rootFiles = @('README.md', 'LICENSE', 'AUTHORS.md', 'LICENSES/MIT-original-source.txt')
foreach ($relative in $rootFiles) { Require-File (Join-Path $repo $relative) $relative }
$noticeSource = Join-Path $repo 'NOTICE'
$testNotice = [bool]$TestOnly
if (Test-Path -LiteralPath $noticeSource -PathType Leaf) {
    $noticeText = [System.IO.File]::ReadAllText($noticeSource)
    if ($noticeText -match '(?i)\bDRAFT\b|\bTODO\b|\[[^\]]+\]') {
        Fail 'NOTICE contains draft markers. Obtain owner/legal approval before packaging.'
    }
} elseif ($TestOnly) {
    Write-Warning 'No approved root NOTICE exists; this test-only package will contain a placeholder NOTICE and must not be distributed.'
} else {
    Fail 'root NOTICE is missing. The owner must approve and add it before creating a player package; -TestOnly is only for local validation.'
}

$outFull = [System.IO.Path]::GetFullPath($Out)
if (Test-Path -LiteralPath $outFull) { Fail "output already exists; choose a new folder: $outFull" }
$parent = Split-Path -Parent $outFull
if (-not (Test-Path -LiteralPath $parent -PathType Container)) { Fail "output parent folder does not exist: $parent" }
Assert-OutsideGitWorktree $parent
$leaf = Split-Path -Leaf $outFull
if (-not $leaf) { Fail 'output must name a new folder.' }
if ($testNotice -and $leaf -notmatch '(?i)test|dry-run') { Fail 'when using the test-only NOTICE placeholder, the output folder name must include "test" or "dry-run".' }
$stage = Join-Path $parent ('.' + $leaf + '.staging-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $stage | Out-Null

$oldJobs = $env:CARGO_BUILD_JOBS
$oldTarget = $env:CARGO_TARGET_DIR
$env:CARGO_BUILD_JOBS = '4'
try {
    $env:CARGO_TARGET_DIR = Join-Path $repo 'target'
    Write-Host 'make_player_package: building plain game and launcher'
    foreach ($args in @(@('build', '--release', '-p', 'game'), @('build', '--release', '-p', 'launcher'))) {
        $result = Invoke-Native $cargo.Source $args $repo
        if ($result.ExitCode -ne 0) {
            $result.Output | ForEach-Object { Write-Host "  $_" }
            Fail "cargo $($args -join ' ') failed with exit $($result.ExitCode)."
        }
    }
    $plain = Join-Path $repo 'target/release/game.exe'
    $launcher = Join-Path $repo 'target/release/launcher.exe'
    Require-File $plain 'release game build'
    Require-File $launcher 'release launcher build'

    $mods = $null
    if ($IncludeMods) {
        Write-Host 'make_player_package: building optional mods-enabled game'
        $env:CARGO_TARGET_DIR = Join-Path $repo 'target-mods'
        $result = Invoke-Native $cargo.Source @('build', '--release', '-p', 'game', '--features', 'mods') $repo
        if ($result.ExitCode -ne 0) {
            $result.Output | ForEach-Object { Write-Host "  $_" }
            Fail "mods-enabled game build failed with exit $($result.ExitCode)."
        }
        $mods = Join-Path $repo 'target-mods/release/game.exe'
        Require-File $mods 'mods-enabled game build'
    }

    foreach ($relative in @('README.md', 'LICENSE', 'AUTHORS.md')) {
        Copy-Item -LiteralPath (Join-Path $repo $relative) -Destination (Join-Path $stage $relative)
    }
    New-Item -ItemType Directory -Path (Join-Path $stage 'LICENSES') | Out-Null
    Copy-Item -LiteralPath (Join-Path $repo 'LICENSES/MIT-original-source.txt') -Destination (Join-Path $stage 'LICENSES/MIT-original-source.txt')
    Copy-Item -LiteralPath $plain -Destination (Join-Path $stage 'game.exe')
    Copy-Item -LiteralPath $launcher -Destination (Join-Path $stage 'launcher.exe')
    if ($testNotice) {
        [System.IO.File]::WriteAllText((Join-Path $stage 'NOTICE'), "TEST ONLY - NOT FOR DISTRIBUTION.`r`nNo owner-approved project notice was available; this placeholder exists only to exercise local package staging.`r`n")
    } else {
        Copy-Item -LiteralPath $noticeSource -Destination (Join-Path $stage 'NOTICE')
    }
    if ($IncludeMods) {
        New-Item -ItemType Directory -Path (Join-Path $stage 'mods') | Out-Null
        Copy-Item -LiteralPath $mods -Destination (Join-Path $stage 'mods/game.exe')
    }

    $quickstart = @'
OpenGOC - Quick start

1. Keep this folder separate from your game install and make sure it is writable.
2. Run launcher.exe and use Browse... to choose the root folder of your own game install.
   Or run game.exe --game-dir "<path-to-your-install>".
3. Choose Play vanilla, or select a profile and choose Play (with these mods).
4. Keep backups of saves. The game install is read-only; saves are written beside the
   working folder from which the game is started.

If you have no install, the launcher opens but Play is unavailable. Starting game.exe
with a missing or incorrect folder shows a Windows message box and prints the same friendly
error explaining how to select an install, then exits with code 1. No game data is included.

Optional mods build (only when the package has a mods folder): In the launcher, Browse...
next to Game program and select mods\game.exe to enable the modded Play option. The root
game.exe remains available for a vanilla start.

See README.md for options, saves, known issues and troubleshooting. LICENSE, AUTHORS.md,
NOTICE and LICENSES\MIT-original-source.txt contain the accompanying legal and credit texts.
'@
    [System.IO.File]::WriteAllText((Join-Path $stage 'QUICKSTART.txt'), $quickstart, [System.Text.Encoding]::UTF8)

    # Validate the exact staged, relocatable folder before making it the requested output.
    Write-Host 'make_player_package: testing clean staged folder'
    $selfTest = Invoke-Native (Join-Path $stage 'launcher.exe') @('--self-test') $stage
    $selfTest.Output | ForEach-Object { Write-Host "  $_" }
    if ($selfTest.ExitCode -ne 0 -or -not ($selfTest.Output -match 'self-test: ok')) {
        Fail "launcher --self-test failed (exit $($selfTest.ExitCode)). Staging folder retained at $stage"
    }

    $plainProbe = Invoke-Native (Join-Path $stage 'game.exe') @('--mods-supported') $stage
    $plainProbe.Output | ForEach-Object { Write-Host "  $_" }
    if ($plainProbe.ExitCode -ne 0 -or -not ($plainProbe.Output -match 'mods-supported: no')) {
        Fail "the packaged plain build failed --mods-supported (exit $($plainProbe.ExitCode)). Staging folder retained at $stage"
    }
    if ($IncludeMods) {
        $modsProbe = Invoke-Native (Join-Path $stage 'mods/game.exe') @('--mods-supported') $stage
        $modsProbe.Output | ForEach-Object { Write-Host "  $_" }
        if ($modsProbe.ExitCode -ne 0 -or -not ($modsProbe.Output -match 'mods-supported: yes')) {
            Fail "the optional mods build failed --mods-supported (exit $($modsProbe.ExitCode)). Staging folder retained at $stage"
        }
    }

    $missing = Join-Path ([System.IO.Path]::GetTempPath()) ('opengoc-no-install-' + [guid]::NewGuid().ToString('N'))
    $missingResult = Invoke-Native (Join-Path $stage 'game.exe') @('--game-dir', $missing, '--no-message-box') $stage
    $missingText = $missingResult.Output -join "`n"
    $missingResult.Output | ForEach-Object { Write-Host "  $_" }
    if ($missingResult.ExitCode -ne 1 -or
        $missingText -notmatch 'OpenGOC could not identify' -or
        $missingText -notmatch 'Select the executable file') {
        Fail "missing-install behavior was unexpected (exit $($missingResult.ExitCode)); expected a friendly diagnostic and exit 1. Staging folder retained at $stage"
    }

    if ($testNotice) {
        $stagedNotice = [System.IO.File]::ReadAllText((Join-Path $stage 'NOTICE'))
        if ($stagedNotice -notmatch 'TEST ONLY - NOT FOR DISTRIBUTION') {
            Fail 'test-only package is missing its conspicuous placeholder NOTICE.'
        }
    }

    $allowed = @('AUTHORS.md', 'LICENSE', 'NOTICE', 'QUICKSTART.txt', 'README.md', 'game.exe', 'launcher.exe', 'LICENSES/MIT-original-source.txt')
    if ($IncludeMods) { $allowed += 'mods/game.exe' }
    $actual = @(Get-ChildItem -LiteralPath $stage -File -Recurse | ForEach-Object { $_.FullName.Substring($stage.Length + 1).Replace('\', '/') })
    $unexpected = @($actual | Where-Object { $_ -notin $allowed })
    if ($unexpected.Count -gt 0 -or $actual.Count -ne $allowed.Count) {
        Fail "staged package has unexpected or missing files; unexpected: $($unexpected -join ', '); actual: $($actual.Count), expected: $($allowed.Count)"
    }

    Move-Item -LiteralPath $stage -Destination $outFull
    Write-Host "make_player_package: OK - package at $outFull"
    Write-Host "make_player_package: files $($allowed -join ', ')"
    if ($TestOnly) {
        Write-Warning 'TEST-ONLY package: NOTICE is a placeholder. Do not distribute this folder.'
    }
    Write-Host 'make_player_package: checks ran against the staged folder; test output was not added to the package.'
}
catch {
    Write-Host "make_player_package: FAILED: $($_.Exception.Message)" -ForegroundColor Red
    if (Test-Path -LiteralPath $stage) { Write-Host "make_player_package: staging folder retained at $stage" }
    exit 1
}
finally {
    if ($null -eq $oldJobs) { Remove-Item Env:CARGO_BUILD_JOBS -ErrorAction SilentlyContinue } else { $env:CARGO_BUILD_JOBS = $oldJobs }
    if ($null -eq $oldTarget) { Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue } else { $env:CARGO_TARGET_DIR = $oldTarget }
}
$global:LASTEXITCODE = 0
