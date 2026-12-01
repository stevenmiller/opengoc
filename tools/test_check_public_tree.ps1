# SPDX-License-Identifier: GPL-3.0-or-later
# Self-test for tools/check_public_tree.ps1: the refusals and the argument checks.
#
# usage: powershell -NoProfile -ExecutionPolicy Bypass -File tools/test_check_public_tree.ps1
#
# Every case fails before cargo runs, so the test is fast, needs no game data and no network, and writes only into
# the system temp folder. A build or test run is NOT part of this test (it takes minutes; run the real check on a
# candidate tree for that).

$ErrorActionPreference = 'Stop'

$script = Join-Path $PSScriptRoot 'check_public_tree.ps1'
if (-not (Test-Path -LiteralPath $script -PathType Leaf)) { Write-Host 'test: check_public_tree.ps1 not found'; exit 1 }
$temp = Join-Path $env:TEMP ('opengoc-check-selftest-' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
New-Item -ItemType Directory -Path $temp | Out-Null
$failures = 0

function Run-Case([string]$name, [string[]]$scriptArgs, [int]$wantedExit, [string]$wantedText) {
    $out = & powershell -NoProfile -ExecutionPolicy Bypass -File $script @scriptArgs 2>&1 | Out-String
    $code = $LASTEXITCODE
    $ok = ($code -eq $wantedExit) -and ($out -like ('*' + $wantedText + '*'))
    if ($ok) {
        Write-Host ("test: ok   {0} (exit {1})" -f $name, $code)
    }
    else {
        $global:failures++
        Write-Host ("test: FAIL {0}: exit {1} (wanted {2}); output:" -f $name, $code, $wantedExit)
        Write-Host $out
    }
}

# 1. A tree that does not exist.
Run-Case 'missing tree' @('-Tree', (Join-Path $temp 'nope')) 1 'not a folder'

# 2. A tree that is a git work tree (a candidate tree must not be one).
$gitTree = Join-Path $temp 'with-git'
New-Item -ItemType Directory -Path (Join-Path $gitTree '.git') -Force | Out-Null
Set-Content -LiteralPath (Join-Path $gitTree 'Cargo.toml') -Value "[workspace]`nmembers = []`n" -Encoding ascii
Run-Case 'tree with .git' @('-Tree', $gitTree) 1 'git work tree'

# 3. A tree with no Cargo.toml.
$noCargo = Join-Path $temp 'no-cargo'
New-Item -ItemType Directory -Path $noCargo -Force | Out-Null
Set-Content -LiteralPath (Join-Path $noCargo 'README.md') -Value 'x' -Encoding ascii
Run-Case 'tree without Cargo.toml' @('-Tree', $noCargo) 1 'no Cargo.toml'

# 4. Both steps switched off is not a check.
$plain = Join-Path $temp 'plain'
New-Item -ItemType Directory -Path $plain -Force | Out-Null
Set-Content -LiteralPath (Join-Path $plain 'Cargo.toml') -Value "[workspace]`nmembers = []`n" -Encoding ascii
Run-Case 'nothing to check' @('-Tree', $plain, '-SkipBuild', '-SkipTests') 1 'nothing to check'

# 5. A work folder that already exists is never reused.
New-Item -ItemType Directory -Path (Join-Path $temp 'work') -Force | Out-Null
Run-Case 'work folder exists' @('-Tree', $plain, '-Work', (Join-Path $temp 'work'), '-SkipTests') 1 'already exists'

# 6. A cargo binary that does not exist is reported, not guessed.
Run-Case 'missing cargo' @('-Tree', $plain, '-Cargo', (Join-Path $temp 'no-cargo.exe'), '-SkipTests') 1 'cargo not found'

Write-Host ("test: {0} failure(s)" -f $failures)
Write-Host ("test: temporary folder {0}" -f $temp)
if ($failures -eq 0) { Write-Host 'test: OK (6 cases)' }
exit $(if ($failures -eq 0) { 0 } else { 1 })
