# SPDX-License-Identifier: GPL-3.0-or-later
# End-to-end release-publisher regression test. All repositories and artifacts are temporary/local; no push or network.
# Usage: powershell -ExecutionPolicy Bypass -File tools/test_release_publish.ps1 -GameDir <your install>
[CmdletBinding()]
param([string]$GameDir = '')

$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$git = Get-Command git -ErrorAction Stop
$python = Get-Command python -ErrorAction Stop
$robocopy = Get-Command robocopy.exe -ErrorAction Stop
$powershell = Get-Command powershell.exe -ErrorAction Stop
if (-not $GameDir) { $GameDir = $env:OPENGOC_GAME_DIR }
if (-not $GameDir -or -not (Test-Path -LiteralPath $GameDir -PathType Container)) {
    throw 'Pass -GameDir or set OPENGOC_GAME_DIR to the root of your own install; the public-tree scan requires it.'
}
$gameFull = (Resolve-Path -LiteralPath $GameDir).Path

function Invoke-TestNative([string]$File, [string[]]$Arguments, [string]$WorkingDirectory) {
    Push-Location -LiteralPath $WorkingDirectory
    $strict = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $lines = @(& $File @Arguments 2>&1 | ForEach-Object { $_.ToString() })
        $code = $LASTEXITCODE
    } catch {
        $lines = @($_.Exception.Message)
        $code = 1
    } finally {
        $LASTEXITCODE = 0
        $ErrorActionPreference = $strict
        Pop-Location
    }
    [pscustomobject]@{ ExitCode = $code; Output = $lines }
}

function Require-TestSuccess($Result, [string]$Action) {
    if ($Result.ExitCode -ne 0) {
        $Result.Output | ForEach-Object { Write-Host "  $_" }
        throw "$Action failed with exit $($Result.ExitCode)."
    }
}

$testRoot = Join-Path ([System.IO.Path]::GetTempPath()) ('opengoc-release-publish-test-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $testRoot | Out-Null
$publicSeed = Join-Path $testRoot 'public-seed'
$source = Join-Path $testRoot 'source-main'
$seed = Join-Path $testRoot 'release-seed'
$bare = Join-Path $testRoot 'release-bare.git'
$fakeGh = Join-Path $testRoot 'fake-gh.cmd'
$fakeGhLog = Join-Path $testRoot 'fake-gh.log'
$report = Join-Path $testRoot 'public-tree-report.txt'

try {
    Write-Host 'test_release_publish: creating a public candidate in the temporary test folder'
    $exportArgs = @('tools/make_public_tree.py', $publicSeed, '--tree', '.', '--tracked-or-untracked', '--game-dir', $gameFull, '--report', $report)
    $export = Invoke-TestNative $python.Source $exportArgs $repo
    Require-TestSuccess $export 'Public-tree export'
    $export.Output | ForEach-Object { Write-Host "  $_" }

    $copy = Invoke-TestNative $robocopy.Source @($publicSeed, $source, '/E', '/COPY:DAT', '/DCOPY:DAT', '/R:1', '/W:1', '/NFL', '/NDL', '/NJH', '/NJS', '/NP') $repo
    if ($copy.ExitCode -ge 8) { throw 'Copying the public candidate into the temporary source fixture failed.' }
    $allowlist = Join-Path $source 'docs/release/public-docs.txt'
    New-Item -ItemType Directory -Path (Split-Path -Parent $allowlist) -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $repo 'docs/release/public-docs.txt') -Destination $allowlist
    $initSource = Invoke-TestNative $git.Source @('-C', $source, 'init', '-b', 'main') $repo
    Require-TestSuccess $initSource 'Initializing the temporary main checkout'
    Require-TestSuccess (Invoke-TestNative $git.Source @('-C', $source, 'config', 'user.name', 'OpenGOC Test') $repo) 'Configuring the temporary identity'
    Require-TestSuccess (Invoke-TestNative $git.Source @('-C', $source, 'config', 'user.email', 'test@noreply.invalid') $repo) 'Configuring the temporary identity'
    Require-TestSuccess (Invoke-TestNative $git.Source @('-C', $source, 'add', '--all') $repo) 'Staging the temporary source fixture'
    Require-TestSuccess (Invoke-TestNative $git.Source @('-C', $source, 'commit', '-m', 'Temporary public source fixture') $repo) 'Committing the temporary source fixture'

    $manifest = [System.IO.File]::ReadAllText((Join-Path $source 'Cargo.toml'))
    $version = [regex]::Match($manifest, '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
    if (-not $version) { throw 'Could not read the workspace version from the public source fixture.' }
    Require-TestSuccess (Invoke-TestNative $git.Source @('-C', $source, 'config', 'opengoc.privateremote', 'https://github.com/test-owner/private-development.git') $repo) 'Configuring the private-target guard fixture'

    Write-Host 'test_release_publish: creating a local bare release target with a seed commit (no push)'
    New-Item -ItemType Directory -Path $seed | Out-Null
    [System.IO.File]::WriteAllText((Join-Path $seed 'README.md'), "Local release fixture only.`r`n")
    Require-TestSuccess (Invoke-TestNative $git.Source @('-C', $seed, 'init', '-b', 'main') $repo) 'Initializing the release seed'
    Require-TestSuccess (Invoke-TestNative $git.Source @('-C', $seed, 'config', 'user.name', 'OpenGOC Test') $repo) 'Configuring the release seed identity'
    Require-TestSuccess (Invoke-TestNative $git.Source @('-C', $seed, 'config', 'user.email', 'test@noreply.invalid') $repo) 'Configuring the release seed identity'
    Require-TestSuccess (Invoke-TestNative $git.Source @('-C', $seed, 'add', 'README.md') $repo) 'Staging the release seed'
    Require-TestSuccess (Invoke-TestNative $git.Source @('-C', $seed, 'commit', '-m', 'Temporary release seed') $repo) 'Committing the release seed'
    Require-TestSuccess (Invoke-TestNative $git.Source @('clone', '--bare', '--', $seed, $bare) $repo) 'Cloning the seed into the local bare target'
    $before = Invoke-TestNative $git.Source @('--git-dir', $bare, 'rev-parse', 'refs/heads/main') $repo
    Require-TestSuccess $before 'Reading the initial bare-target ref'

    $fakeGhText = "@echo off`r`n>>`"%OPEN_GOC_FAKE_GH_LOG%`" echo %*`r`nexit /b 0`r`n"
    [System.IO.File]::WriteAllText($fakeGh, $fakeGhText, [System.Text.Encoding]::ASCII)
    $env:OPEN_GOC_FAKE_GH_LOG = $fakeGhLog
    try {
        Write-Host 'test_release_publish: running the complete publisher with simulated push and fake gh'
        $publisher = Join-Path $source 'tools/release_publish.ps1'
        $runArgs = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $publisher,
            '-Version', $version, '-ReleaseRepo', $bare, '-GameDir', $gameFull,
            '-Push', '-Draft', '-SimulatePushDraft', '-FakeGhPath', $fakeGh)
        $result = Invoke-TestNative $powershell.Source $runArgs $source
        $result.Output | ForEach-Object { Write-Host "  $_" }
        if ($result.ExitCode -ne 0) { throw "The publisher simulation failed with exit $($result.ExitCode)." }
    } finally {
        Remove-Item Env:OPEN_GOC_FAKE_GH_LOG -ErrorAction SilentlyContinue
    }

    if (-not (Test-Path -LiteralPath $fakeGhLog -PathType Leaf)) { throw 'The fake gh command was not invoked.' }
    $fakeGhArgs = [System.IO.File]::ReadAllText($fakeGhLog)
    if ($fakeGhArgs -notmatch 'release create' -or $fakeGhArgs -notmatch ('v' + [regex]::Escape($version)) -or
        $fakeGhArgs -notmatch '--repo whatif-local/release' -or $fakeGhArgs -notmatch '--draft' -or
        $fakeGhArgs -notmatch 'OpenGOC-.*-windows\.zip') {
        throw 'The fake gh command did not receive the expected tag, ZIP attachment, repo and draft arguments.'
    }
    $after = Invoke-TestNative $git.Source @('--git-dir', $bare, 'rev-parse', 'refs/heads/main') $repo
    Require-TestSuccess $after 'Reading the bare-target ref after simulation'
    if ($before.Output[0].Trim() -ne $after.Output[0].Trim()) { throw 'The simulated publish changed the bare release branch.' }
    $remoteTag = Invoke-TestNative $git.Source @('--git-dir', $bare, 'tag', '--list', ('v' + $version)) $repo
    Require-TestSuccess $remoteTag 'Checking the bare target for a release tag'
    if ($remoteTag.Output.Count -gt 0) { throw 'The simulated publish created a remote tag.' }
    $clean = Invoke-TestNative $git.Source @('-C', $source, 'status', '--porcelain') $repo
    Require-TestSuccess $clean 'Checking the temporary source checkout'
    if ($clean.Output.Count -gt 0) { throw 'The publisher modified the temporary source checkout.' }

    Write-Host 'test_release_publish: PASS - full path reached fake gh; local bare branch/tag unchanged; no push or network.'
    Write-Host "test_release_publish: temporary fixtures retained outside the repository at $testRoot"
} catch {
    Write-Host "test_release_publish: FAILED: $($_.Exception.Message)" -ForegroundColor Red
    Write-Host "test_release_publish: fixtures retained at $testRoot"
    exit 1
}
$global:LASTEXITCODE = 0
