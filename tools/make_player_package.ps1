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
. (Join-Path $PSScriptRoot 'check_exe_icon.ps1')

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

function New-MatchingPe([string]$Path) {
    $bytes = [byte[]]::new(1000000)
    [Array]::Copy([Text.Encoding]::ASCII.GetBytes('MZ'), 0, $bytes, 0, 2)
    [Array]::Copy([BitConverter]::GetBytes([int]0x80), 0, $bytes, 0x3c, 4)
    [Array]::Copy([Text.Encoding]::ASCII.GetBytes("PE`0`0"), 0, $bytes, 0x80, 4)
    [Array]::Copy([BitConverter]::GetBytes([uint16]0x14c), 0, $bytes, 0x84, 2)
    [Array]::Copy([BitConverter]::GetBytes([uint16]0x10b), 0, $bytes, 0x98, 2)
    [System.IO.File]::WriteAllBytes($Path, $bytes)
}

function Get-PeSubsystem([string]$Path) {
    $stream = [System.IO.File]::OpenRead($Path)
    $reader = [System.IO.BinaryReader]::new($stream)
    try {
        if ($reader.ReadUInt16() -ne 0x5A4D) { Fail "not a PE executable: $Path" }
        $stream.Position = 0x3c
        $peOffset = $reader.ReadInt32()
        if ($peOffset -lt 64 -or $peOffset -gt $stream.Length - 96) { Fail "invalid PE header offset: $Path" }
        $stream.Position = $peOffset
        if ($reader.ReadUInt32() -ne 0x00004550) { Fail "invalid PE signature: $Path" }
        $stream.Position = $peOffset + 24 + 68
        return $reader.ReadUInt16()
    } finally {
        $reader.Dispose()
    }
}

function Assert-GuiSubsystem([string]$Path, [string]$Label) {
    $subsystem = Get-PeSubsystem $Path
    if ($subsystem -ne 2) { Fail "$Label must use the Windows GUI subsystem (PE subsystem 2); found $subsystem in $Path" }
    Write-Host "make_player_package: $Label PE subsystem 2 (Windows GUI)"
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

$rootFiles = @('README.md', 'LICENSE', 'AUTHORS.md', 'LICENSES/MIT-original-source.txt', 'LICENSES/OFL-1.1-fonts.txt', 'LICENSES/BSD-3-Clause-crypto.txt')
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
if (-not $env:CARGO_BUILD_JOBS) { $env:CARGO_BUILD_JOBS = '4' }
try {
    $env:CARGO_TARGET_DIR = Join-Path $repo 'target'
    $launcherArt = if ($env:OPENGOC_LAUNCHER_ART) { $env:OPENGOC_LAUNCHER_ART } else { Join-Path $repo 'target/launcher-art' }
    foreach ($name in @('desk.jpg', 'desk-mods.jpg')) {
        if (-not (Test-Path -LiteralPath (Join-Path $launcherArt $name) -PathType Leaf)) {
            Write-Warning "No $name in $launcherArt, so this launcher shows a plain drawn desk. Run tools/make_launcher_art.py first for the rendered one."
        }
    }
    $bookArt = if ($env:OPENGOC_BLACK_BOOK_ART) { $env:OPENGOC_BLACK_BOOK_ART } else { Join-Path $repo 'target/black-book-art' }
    $bookSections = @('fronts', 'raids', 'jobs', 'choosing', 'leaders')
    $sheetSide = 296
    foreach ($section in $bookSections) {
        $sheet = Get-Item -LiteralPath (Join-Path $bookArt "$section.lead") -ErrorAction SilentlyContinue
        if ($sheet -isnot [System.IO.FileInfo] -or $sheet.Length -ne $sheetSide * $sheetSide) {
            Write-Warning "The Little Black Book drawing $section.lead is missing or incomplete in $bookArt. Run tools/make_black_book_art.py first."
            break
        }
    }
    Write-Host 'make_player_package: building plain game and launcher'
    foreach ($args in @(@('build', '--release', '-p', 'game'), @('build', '--release', '-p', 'launcher'))) {
        $result = Invoke-Native $cargo.Source $args $repo
        if ($result.ExitCode -ne 0) {
            $result.Output | ForEach-Object { Write-Host "  $_" }
            Fail "cargo $($args -join ' ') failed with exit $($result.ExitCode)."
        }
    }
    $plain = Join-Path $repo 'target/release/game.exe'
    $launcher = Join-Path $repo 'target/release/opengoc.exe'
    $modsLauncher = Join-Path $repo 'target/release/opengoc-mods.exe'
    Require-File $plain 'release game build'
    Require-File $launcher 'vanilla launcher build'
    if ($IncludeMods) { Require-File $modsLauncher 'mods launcher build' }
    Assert-GuiSubsystem $plain 'plain game build'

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
        Assert-GuiSubsystem $mods 'mods-enabled game build'
    }

    foreach ($relative in @('README.md', 'LICENSE', 'AUTHORS.md')) {
        Copy-Item -LiteralPath (Join-Path $repo $relative) -Destination (Join-Path $stage $relative)
    }
    New-Item -ItemType Directory -Path (Join-Path $stage 'LICENSES') | Out-Null
    foreach ($relative in @('LICENSES/MIT-original-source.txt', 'LICENSES/OFL-1.1-fonts.txt', 'LICENSES/BSD-3-Clause-crypto.txt')) {
        Copy-Item -LiteralPath (Join-Path $repo $relative) -Destination (Join-Path $stage $relative)
    }
    Copy-Item -LiteralPath $plain -Destination (Join-Path $stage 'game.exe')
    Copy-Item -LiteralPath $launcher -Destination (Join-Path $stage 'OpenGOC.exe')
    if ($IncludeMods) { Copy-Item -LiteralPath $modsLauncher -Destination (Join-Path $stage 'OpenGOC Mods.exe') }
    if ($testNotice) {
        [System.IO.File]::WriteAllText((Join-Path $stage 'NOTICE'), "TEST ONLY - NOT FOR DISTRIBUTION.`r`nNo owner-approved project notice was available; this placeholder exists only to exercise local package staging.`r`n")
    } else {
        Copy-Item -LiteralPath $noticeSource -Destination (Join-Path $stage 'NOTICE')
    }
    if ($IncludeMods) {
        New-Item -ItemType Directory -Path (Join-Path $stage 'mods') | Out-Null
        Copy-Item -LiteralPath $mods -Destination (Join-Path $stage 'mods/game.exe')
    }

    $modsText = if ($IncludeMods) { @'
OpenGOC Mods.exe manages profiles and runs the mods-enabled game in the mods
folder; see README.md. The launchers share install and display settings.


'@ } else { '' }
    $quickstart = @'
OpenGOC - Quick start

1. Unzip this folder somewhere writable, outside the game install.
2. Run OpenGOC.exe. Use Browse... to select the original game's 32-bit executable itself, then press Play. If several executables are listed, choose the game's executable, not an installer or store launcher.

Optional: open Advanced for Individual fixes (corrections) or Extras (such as
mouse wheel zoom). Use original behavior turns both off. For balance choices
saved with the game, go to New Game > Game Options > Game Rules.


'@ + $modsText + @'
Saves are stored in the per-user OpenGOC data folder. The selected install is
read-only; no original game data is included.

See README.md for known issues and options. LICENSE, AUTHORS.md, NOTICE and
the LICENSES folder contain the accompanying legal and credit texts.
'@
    [System.IO.File]::WriteAllText((Join-Path $stage 'QUICKSTART.txt'), $quickstart, [System.Text.Encoding]::UTF8)

    # Validate the exact staged, relocatable folder before making it the requested output.
    Write-Host 'make_player_package: testing clean staged folder'
    $launcherNames = @('OpenGOC.exe')
    if ($IncludeMods) { $launcherNames += 'OpenGOC Mods.exe' }
    foreach ($name in @('game.exe') + $launcherNames) { Assert-ExeIcon (Join-Path $stage $name) }
    if ($IncludeMods) { Assert-ExeIcon (Join-Path $stage 'mods/game.exe') }
    foreach ($launcherName in $launcherNames) {
        $selfTest = Invoke-Native (Join-Path $stage $launcherName) @('--self-test') $stage
        $selfTest.Output | ForEach-Object { Write-Host "  $_" }
        if ($selfTest.ExitCode -ne 0 -or -not ($selfTest.Output -match 'self-test: ok')) {
            Fail "$launcherName --self-test failed (exit $($selfTest.ExitCode)). Staging folder retained at $stage"
        }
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

    $gameProbe = Join-Path $stage 'game.exe'
    $probeRoot = Join-Path ([System.IO.Path]::GetTempPath()) ('opengoc-install-probes-' + [guid]::NewGuid().ToString('N'))
    $missing = Join-Path $probeRoot 'missing'
    $wrong = Join-Path $probeRoot 'wrong'
    $multiple = Join-Path $probeRoot 'multiple'
    New-Item -ItemType Directory -Path $wrong, $multiple -Force | Out-Null
    [System.IO.File]::WriteAllText((Join-Path $wrong 'readme.txt'), 'not a game install')
    New-MatchingPe (Join-Path $multiple 'first.exe')
    New-MatchingPe (Join-Path $multiple 'second.exe')
    $failureCases = @(
        @{ Name = 'missing folder'; Folder = $missing; Expected = 'Choose the correct game-install folder' },
        @{ Name = 'wrong folder'; Folder = $wrong; Expected = 'Choose the correct game-install folder' },
        @{ Name = 'multiple executable folder'; Folder = $multiple; Expected = 'multiple possible 32-bit game executables' }
    )
    foreach ($case in $failureCases) {
        $result = Invoke-Native $gameProbe @('--game-dir', $case.Folder, '--no-message-box') $stage
        $text = $result.Output -join "`n"
        $result.Output | ForEach-Object { Write-Host "  $_" }
        if ($result.ExitCode -ne 1 -or $text -notmatch [regex]::Escape($case.Expected) -or
            $text -notmatch 'Browse\.\.\.|--game-exe|Choose the correct game-install folder') {
            Fail "$($case.Name) behavior was unexpected (exit $($result.ExitCode)); expected an actionable diagnostic and exit 1. Staging folder retained at $stage"
        }
    }
    Remove-Item -LiteralPath $probeRoot -Recurse -Force

    if ($testNotice) {
        $stagedNotice = [System.IO.File]::ReadAllText((Join-Path $stage 'NOTICE'))
        if ($stagedNotice -notmatch 'TEST ONLY - NOT FOR DISTRIBUTION') {
            Fail 'test-only package is missing its conspicuous placeholder NOTICE.'
        }
    }

    $allowed = @('AUTHORS.md', 'LICENSE', 'NOTICE', 'QUICKSTART.txt', 'README.md', 'game.exe', 'OpenGOC.exe', 'LICENSES/MIT-original-source.txt', 'LICENSES/OFL-1.1-fonts.txt', 'LICENSES/BSD-3-Clause-crypto.txt')
    if ($IncludeMods) { $allowed += @('OpenGOC Mods.exe', 'mods/game.exe') }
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
