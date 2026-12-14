# SPDX-License-Identifier: GPL-3.0-or-later
# Prepare a release in a temporary folder. Pushes only with -Push; creates only a DRAFT GitHub release with -Draft.
# Usage: powershell -ExecutionPolicy Bypass -File tools/release_publish.ps1 -Version <semver> [-ReleaseRepo <URL>] [-GameDir <install>] [-PrivateNames <file>] [-Push] [-Draft]
# Test seam: add -SimulatePushDraft -FakeGhPath <outside-worktree fake command> to skip push and exercise only fake gh.
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Version,
    [string]$ReleaseRepo = '',
    [string]$GameDir = '',
    [string]$PrivateNames = '',
    [string]$FakeGhPath = '',
    [switch]$Push,
    [switch]$Draft,
    [switch]$SimulatePushDraft
)

$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
. (Join-Path $PSScriptRoot 'check_exe_icon.ps1')
$git = Get-Command git -ErrorAction SilentlyContinue
if (-not $git) { throw 'Git was not found on PATH.' }
$python = Get-Command python -ErrorAction SilentlyContinue
if (-not $python) { throw 'Python 3 was not found on PATH.' }
$robocopy = Get-Command robocopy.exe -ErrorAction SilentlyContinue
if (-not $robocopy) { throw 'robocopy.exe was not found; this release script requires Windows.' }

function Invoke-Native([string]$File, [string[]]$Arguments, [string]$WorkingDirectory, [string]$LogPath = '', [switch]$ShowOutput) {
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
    if ($LogPath) { [System.IO.File]::WriteAllLines($LogPath, [string[]]$lines) }
    if ($ShowOutput) { $lines | ForEach-Object { Write-Host $_ } }
    [pscustomobject]@{ ExitCode = $code; Output = $lines }
}

function Get-GitConfigValue([string]$Key) {
    $value = & $git.Source -C $repo config --get $Key 2>$null
    $code = $LASTEXITCODE
    $LASTEXITCODE = 0
    if ($code -ne 0) { return '' }
    return ([string]$value).Trim()
}

function Get-RemoteInfo([string]$Value, [string]$Label, [switch]$AllowLocal) {
    $raw = $Value.Trim()
    $hostName = ''
    $path = ''
    if ($raw -match '^(https|ssh)://') {
        try { $uri = [Uri]$raw } catch { throw "$Label is not a valid HTTPS or SSH repository URL." }
        if (-not $uri.IsAbsoluteUri -or $uri.Query -or $uri.Fragment -or $uri.Scheme -notin @('https', 'ssh') -or
            ($uri.UserInfo -and ($uri.Scheme -ne 'ssh' -or $uri.UserInfo.Contains(':')))) {
            throw "$Label must be an HTTPS or SSH repository URL without embedded credentials."
        }
        $hostName = $uri.Host.ToLowerInvariant()
        $path = [Uri]::UnescapeDataString($uri.AbsolutePath).Trim('/')
    } elseif ($AllowLocal -and (Test-Path -LiteralPath $raw -PathType Container)) {
        $hostName = 'local'
        $path = (Resolve-Path -LiteralPath $raw).Path.Replace('\', '/')
    } elseif ($raw -match '^[A-Za-z]:[\\/]') {
        throw "$Label local paths are permitted only for the no-push simulation test."
    } elseif ($raw -match '^(?:[^@]+@)?(?<host>[A-Za-z0-9.-]+):(?<path>[^?#]+)$') {
        $hostName = $Matches.host.ToLowerInvariant()
        $path = $Matches.path.Trim('/')
    } else {
        throw "$Label must be a credential-free HTTPS, SSH, or scp-style repository URL."
    }
    if (-not $path) { throw "$Label does not name a repository." }
    if ($path.EndsWith('.git', [StringComparison]::OrdinalIgnoreCase)) { $path = $path.Substring(0, $path.Length - 4) }
    $path = $path.Trim('/')
    if (-not $path) { throw "$Label does not name a repository." }
    $segments = @($path -split '/')
    [pscustomobject]@{
        Host = $hostName
        Path = $path
        Identity = ($hostName + '/' + $path).ToLowerInvariant()
        Name = $segments[-1]
    }
}

function Assert-OutsideGitWorktree([string]$Path) {
    $cursor = [System.IO.Path]::GetFullPath($Path)
    while ($cursor) {
        if (Test-Path -LiteralPath (Join-Path $cursor '.git')) {
            throw "Temporary release output must be outside every Git worktree; found a Git marker at $cursor."
        }
        $parent = [System.IO.Directory]::GetParent($cursor)
        if ($null -eq $parent) { break }
        $cursor = $parent.FullName
    }
}

function Require-NativeSuccess($Result, [string]$Action, [string]$LogPath = '') {
    if ($Result.ExitCode -ne 0) {
        $suffix = if ($LogPath) { " See the private log at $LogPath" } else { '' }
        throw "$Action failed (exit $($Result.ExitCode)).$suffix"
    }
}

if ($Version -notmatch '^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(-[0-9A-Za-z.-]+)?(\+[0-9A-Za-z.-]+)?$') {
    throw 'Version must be semantic version text without the leading v (for example 1.2.3 or 1.2.3-rc.1).'
}
$manifestText = [System.IO.File]::ReadAllText((Join-Path $repo 'Cargo.toml'))
$manifestVersion = [regex]::Match($manifestText, '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
if (-not $manifestVersion -or $manifestVersion -ne $Version) {
    throw "Version must match the workspace Cargo.toml version ($manifestVersion)."
}
if ($Draft -and -not $Push) { throw '-Draft requires -Push; a draft release needs its branch and tag pushed first.' }
if ($FakeGhPath -and -not $SimulatePushDraft) { throw '-FakeGhPath is test-only and requires -SimulatePushDraft.' }
if ($SimulatePushDraft -and -not $Push) { throw '-SimulatePushDraft requires -Push so it exercises the guarded publish branch.' }
if ($FakeGhPath) {
    if (-not (Test-Path -LiteralPath $FakeGhPath -PathType Leaf)) { throw 'The fake gh test command does not exist.' }
    Assert-OutsideGitWorktree (Resolve-Path -LiteralPath $FakeGhPath).Path
}

$branchResult = Invoke-Native $git.Source @('-C', $repo, 'branch', '--show-current') $repo
Require-NativeSuccess $branchResult 'Reading the current branch'
if ($branchResult.Output.Count -ne 1 -or $branchResult.Output[0].Trim() -ne 'main') {
    throw 'Release preparation must run from the main branch.'
}
$dirtyResult = Invoke-Native $git.Source @('-C', $repo, 'status', '--porcelain', '--untracked-files=all') $repo
Require-NativeSuccess $dirtyResult 'Checking the source worktree'
if ($dirtyResult.Output.Count -gt 0) { throw 'The source worktree is not clean; commit or remove local changes before preparing a release.' }

if (-not $ReleaseRepo) { $ReleaseRepo = Get-GitConfigValue 'opengoc.releaseremote' }
if (-not $ReleaseRepo) { throw 'Pass -ReleaseRepo or configure git config opengoc.releaseremote.' }
$privateRemote = Get-GitConfigValue 'opengoc.privateremote'
if (-not $privateRemote) { throw 'Configure git config opengoc.privateremote so the private development repository can be excluded.' }
$targetInfo = Get-RemoteInfo $ReleaseRepo 'ReleaseRepo' -AllowLocal:$SimulatePushDraft
$privateInfo = Get-RemoteInfo $privateRemote 'opengoc.privateremote'
if ($targetInfo.Identity -eq $privateInfo.Identity) {
    throw 'ReleaseRepo resolves to the configured private repository; refusing to target the development repository.'
}
$origin = Get-GitConfigValue 'remote.origin.url'
if ($origin) {
    $originInfo = Get-RemoteInfo $origin 'the current repository origin'
    if ($targetInfo.Identity -eq $originInfo.Identity) {
        throw 'ReleaseRepo resolves to the current repository origin; refusing to target the development repository.'
    }
}
if ($targetInfo.Identity.IndexOf($privateInfo.Name, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
    throw 'ReleaseRepo contains the configured private repository name; refusing to target the development repository.'
}

$gamePath = $GameDir
if (-not $gamePath) { $gamePath = $env:OPENGOC_GAME_DIR }
if (-not $gamePath -or -not (Test-Path -LiteralPath $gamePath -PathType Container)) {
    throw 'Set OPENGOC_GAME_DIR or pass -GameDir with the root of your own game install; the strict public scan requires it.'
}
$gameFull = (Resolve-Path -LiteralPath $gamePath).Path
$privateFull = ''
if ($PrivateNames) {
    if (-not (Test-Path -LiteralPath $PrivateNames -PathType Leaf)) { throw 'The private-name list does not exist.' }
    $privateFull = (Resolve-Path -LiteralPath $PrivateNames).Path
    Assert-OutsideGitWorktree $privateFull
}

$githubRepo = ''
if ($Draft) {
    if ($SimulatePushDraft) {
        if ($targetInfo.Host -eq 'github.com') { $githubRepo = $targetInfo.Path }
        else { $githubRepo = 'whatif-local/release' }
    } else {
        if ($targetInfo.Host -ne 'github.com') { throw '-Draft currently requires a github.com release repository.' }
        $slugParts = @($targetInfo.Path -split '/')
        if ($slugParts.Count -ne 2) { throw '-Draft requires a GitHub owner/repository URL.' }
        $githubRepo = $targetInfo.Path
        if (-not (Get-Command gh -ErrorAction SilentlyContinue)) { throw 'GitHub CLI (gh) is required for -Draft.' }
    }
}

$run = Join-Path ([System.IO.Path]::GetTempPath()) ('opengoc-release-publish-' + $Version + '-' + [guid]::NewGuid().ToString('N'))
Assert-OutsideGitWorktree $run
New-Item -ItemType Directory -Path $run | Out-Null
$logs = Join-Path $run 'logs'
New-Item -ItemType Directory -Path $logs | Out-Null
$candidate = Join-Path $run 'public-tree'
$buildSource = Join-Path $run 'package-build-source'
$package = Join-Path $run ('OpenGOC-' + $Version)
$zip = Join-Path $run ('OpenGOC-' + $Version + '-windows.zip')
$clone = Join-Path $run 'release-repo'
$tag = 'v' + $Version

try {
    Write-Host 'release_publish: checking all source files and building the public candidate from main/HEAD'
    $guard = Invoke-Native $python.Source @('tools/public_guard.py', '--all') $repo (Join-Path $logs 'public-guard.log') -ShowOutput
    Require-NativeSuccess $guard 'Public guard' (Join-Path $logs 'public-guard.log')
    $exportArgs = @('tools/make_public_tree.py', $candidate, '--ref', 'HEAD', '--game-dir', $gameFull, '--report', (Join-Path $run 'public-tree-report.txt'))
    if ($privateFull) { $exportArgs += @('--private-names', $privateFull) }
    $export = Invoke-Native $python.Source $exportArgs $repo (Join-Path $logs 'public-tree.log') -ShowOutput
    Require-NativeSuccess $export 'Public candidate export and strict scan' (Join-Path $logs 'public-tree.log')

    Write-Host 'release_publish: building and validating the player package with vanilla and mods-enabled programs'
    $copy = Invoke-Native $robocopy.Source @($candidate, $buildSource, '/E', '/COPY:DAT', '/DCOPY:DAT', '/R:1', '/W:1', '/NFL', '/NDL', '/NJH', '/NJS', '/NP') $repo (Join-Path $logs 'package-source-copy.log')
    if ($copy.ExitCode -ge 8) { throw 'Copying the clean public source for package builds failed.' }
    $powershell = Get-Command powershell.exe -ErrorAction SilentlyContinue
    if (-not $powershell) { throw 'powershell.exe was not found.' }
    $packageArgs = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', (Join-Path $buildSource 'tools/make_player_package.ps1'), '-Out', $package, '-IncludeMods')
    $packageResult = Invoke-Native $powershell.Source $packageArgs $buildSource (Join-Path $logs 'player-package.log') -ShowOutput
    Require-NativeSuccess $packageResult 'Player package build' (Join-Path $logs 'player-package.log')
    Compress-Archive -Path (Join-Path $package '*') -DestinationPath $zip -CompressionLevel Optimal
    if (-not (Test-Path -LiteralPath $zip -PathType Leaf)) { throw 'The player package archive was not created.' }
    $packageExtract = Join-Path $run 'package-extracted'
    Expand-Archive -LiteralPath $zip -DestinationPath $packageExtract
    $expectedFiles = @('AUTHORS.md', 'LICENSE', 'NOTICE', 'QUICKSTART.txt', 'README.md', 'game.exe', 'OpenGOC.exe', 'OpenGOC Mods.exe', 'LICENSES/MIT-original-source.txt', 'mods/game.exe')
    $actualFiles = @(Get-ChildItem -LiteralPath $packageExtract -File -Recurse | ForEach-Object { $_.FullName.Substring($packageExtract.Length + 1).Replace('\', '/') } | Sort-Object)
    if (($expectedFiles | Sort-Object) -join "`n" -ne ($actualFiles -join "`n")) {
        throw 'The extracted player ZIP does not match the expected allowlisted layout.'
    }
    foreach ($name in @('game.exe', 'OpenGOC.exe', 'OpenGOC Mods.exe', 'mods/game.exe')) { Assert-ExeIcon (Join-Path $packageExtract $name) }
    $archiveNotice = [System.IO.File]::ReadAllText((Join-Path $packageExtract 'NOTICE'))
    if ($archiveNotice -match 'TEST ONLY - NOT FOR DISTRIBUTION') { throw 'The player ZIP unexpectedly contains a test-only NOTICE.' }
    foreach ($launcherName in @('OpenGOC.exe', 'OpenGOC Mods.exe')) {
        $launcherTest = Invoke-Native (Join-Path $packageExtract $launcherName) @('--self-test') $packageExtract (Join-Path $logs ($launcherName.Replace(' ', '-') + '-self-test.log'))
        if ($launcherTest.ExitCode -ne 0 -or -not ($launcherTest.Output -match 'self-test: ok')) { throw "The extracted player ZIP failed $launcherName --self-test." }
    }
    $plainProbe = Invoke-Native (Join-Path $packageExtract 'game.exe') @('--mods-supported') $packageExtract (Join-Path $logs 'archive-plain-support.log')
    if ($plainProbe.ExitCode -ne 0 -or -not ($plainProbe.Output -match 'mods-supported: no')) { throw 'The extracted plain game failed its support probe.' }
    $modsProbe = Invoke-Native (Join-Path $packageExtract 'mods/game.exe') @('--mods-supported') $packageExtract (Join-Path $logs 'archive-mods-support.log')
    if ($modsProbe.ExitCode -ne 0 -or -not ($modsProbe.Output -match 'mods-supported: yes')) { throw 'The extracted mods game failed its support probe.' }
    foreach ($binary in @('game.exe', 'mods/game.exe')) {
        $versionProbe = Invoke-Native (Join-Path $packageExtract $binary) @('--version') $packageExtract (Join-Path $logs (($binary -replace '/', '-') + '-version.log'))
        if ($versionProbe.ExitCode -ne 0 -or -not (($versionProbe.Output -join "`n") -match [regex]::Escape($Version))) {
            throw "The extracted $binary does not report workspace version $Version."
        }
    }
    $emptyInstall = Join-Path $run ('empty-install-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $emptyInstall | Out-Null
    $missingProbe = Invoke-Native (Join-Path $packageExtract 'game.exe') @('--game-dir', $emptyInstall, '--no-message-box') $packageExtract (Join-Path $logs 'archive-missing-install.log')
    $missingText = $missingProbe.Output -join "`n"
    if ($missingProbe.ExitCode -ne 1 -or $missingText -notmatch 'OpenGOC could not (identify|find)' -or
        $missingText -notmatch '(?i)(select the executable file|select the game.s executable|choose the correct game-install folder)') {
        throw 'The extracted player ZIP failed the missing-install diagnostic check.'
    }
    Write-Host 'release_publish: extracted ZIP layout, launcher self-test, support probes and missing-install check passed'

    Write-Host 'release_publish: cloning the release repository into the temporary folder'
    $cloneResult = Invoke-Native $git.Source @('clone', '--quiet', '--', $ReleaseRepo, $clone) $repo ''
    if ($cloneResult.ExitCode -ne 0) { throw 'Cloning the release repository failed; check its URL and your Git credentials.' }
    $releaseBranchResult = Invoke-Native $git.Source @('-C', $clone, 'branch', '--show-current') $repo
    Require-NativeSuccess $releaseBranchResult 'Reading the release repository branch'
    if ($releaseBranchResult.Output.Count -ne 1 -or -not $releaseBranchResult.Output[0].Trim()) {
        throw 'The release repository has no checked-out default branch; refusing to create a release commit.'
    }
    $releaseBranch = $releaseBranchResult.Output[0].Trim()
    $existingTag = Invoke-Native $git.Source @('-C', $clone, 'tag', '--list', $tag) $repo
    Require-NativeSuccess $existingTag 'Checking for an existing release tag'
    if ($existingTag.Output -contains $tag) { throw "Tag $tag already exists in the release repository." }

    Get-ChildItem -LiteralPath $clone -Force | Where-Object { $_.Name -ne '.git' } | Remove-Item -Recurse -Force
    $treeCopy = Invoke-Native $robocopy.Source @($candidate, $clone, '/E', '/COPY:DAT', '/DCOPY:DAT', '/R:1', '/W:1', '/NFL', '/NDL', '/NJH', '/NJS', '/NP') $repo (Join-Path $logs 'release-tree-copy.log')
    if ($treeCopy.ExitCode -ge 8) { throw 'Replacing the release clone contents with the public candidate failed.' }
    $releaseName = Get-GitConfigValue 'opengoc.releasename'
    $releaseEmail = Get-GitConfigValue 'opengoc.releaseemail'
    if (-not $releaseName -or $releaseEmail -notmatch '@users\.noreply\.github\.com$' -or $releaseEmail -eq 'noreply@users.noreply.github.com') {
        throw 'Set git config opengoc.releasename and opengoc.releaseemail (the maintainer GitHub noreply address, ID+login@users.noreply.github.com) before releasing; the bare noreply address belongs to another GitHub account.'
    }
    $add = Invoke-Native $git.Source @('-C', $clone, 'add', '--all') $repo
    Require-NativeSuccess $add 'Staging the public candidate in the release clone'
    $status = Invoke-Native $git.Source @('-C', $clone, 'status', '--porcelain') $repo
    Require-NativeSuccess $status 'Checking the staged release candidate'
    if ($status.Output.Count -eq 0) { throw 'The public candidate is identical to the release repository tree; refusing an empty release commit.' }
    # Contributors whose ported changes ship in releases; GitHub lists them from these trailers.
    $coauthors = @('Co-authored-by: Kevin Wood <16917568+woodk123@users.noreply.github.com>')
    $commit = Invoke-Native $git.Source @('-C', $clone, '-c', ('user.name=' + $releaseName), '-c', ('user.email=' + $releaseEmail), 'commit', '-m', ('Release OpenGOC ' + $tag), '-m', ($coauthors -join "`n")) $repo
    Require-NativeSuccess $commit 'Creating the neutral-identity release commit'
    $tagResult = Invoke-Native $git.Source @('-C', $clone, '-c', ('user.name=' + $releaseName), '-c', ('user.email=' + $releaseEmail), 'tag', '-a', $tag, '-m', ('OpenGOC ' + $tag)) $repo
    Require-NativeSuccess $tagResult 'Creating the neutral-identity release tag'

    $head = Invoke-Native $git.Source @('-C', $clone, 'rev-parse', '--short', 'HEAD') $repo
    Require-NativeSuccess $head 'Reading the prepared release commit'
    Write-Host "release_publish: candidate commit $($head.Output[0].Trim()), branch $releaseBranch, tag $tag"
    Write-Host "release_publish: player archive $zip"
    if ($Push) {
        if ($SimulatePushDraft) {
            Write-Host 'release_publish: SIMULATION - branch/tag push skipped; no remote refs will change'
            $pushResult = [pscustomobject]@{ ExitCode = 0; Output = @('simulated push success') }
        } else {
            Write-Host 'release_publish: pushing branch and tag to the validated release repository (no force)'
            $pushResult = Invoke-Native -File $git.Source -Arguments @('-C', $clone, 'push', '--atomic', '--porcelain', 'origin', ('HEAD:' + $releaseBranch), ('refs/tags/' + $tag)) -WorkingDirectory $repo -LogPath ''
        }
        if ($pushResult.ExitCode -ne 0) { throw 'Push failed. No force push was attempted; the remote may have advanced or rejected the update.' }
        if ($Push -isnot [System.Management.Automation.SwitchParameter]) {
            throw 'Internal release error: the -Push switch was overwritten by a command result.'
        }
        if ($Draft) {
            if ($SimulatePushDraft -and -not $FakeGhPath) {
                Write-Host 'release_publish: SIMULATION - GitHub draft command skipped; no release will be created'
            } else {
                Write-Host 'release_publish: creating a GitHub draft release with the package archive attached'
                if ($SimulatePushDraft) { $gh = (Resolve-Path -LiteralPath $FakeGhPath).Path }
                else { $gh = (Get-Command gh -ErrorAction Stop).Source }
                $draftArguments = @('release', 'create', $tag, $zip, '--repo', $githubRepo, '--draft', '--title', ('OpenGOC ' + $Version), '--generate-notes')
                $draftResult = Invoke-Native -File $gh -Arguments $draftArguments -WorkingDirectory $repo -LogPath ''
                if ($draftResult.ExitCode -ne 0) {
                    if ($SimulatePushDraft) { throw 'The fake GitHub draft command failed.' }
                    throw 'The branch and tag were pushed, but GitHub did not create the draft release.'
                }
                if ($SimulatePushDraft) { Write-Host 'release_publish: fake gh command completed; no GitHub release was created' }
            }
        }
        if ($SimulatePushDraft) { Write-Host 'release_publish: simulation complete; no push or draft release was performed.' }
        else { Write-Host 'release_publish: push completed; the script did not change repository visibility or publish a public release.' }
    } else {
        Write-Host 'release_publish: DRY RUN - the release commit and tag exist only in the temporary clone; nothing was pushed or published.'
        Write-Host 'release_publish: pass -Push to push the branch and tag; add -Draft to create a GitHub draft with the ZIP attached.'
    }
    Write-Host "release_publish: temporary work and artifacts: $run"
}
catch {
    Write-Host "release_publish: FAILED: $($_.Exception.Message)" -ForegroundColor Red
    if (Test-Path -LiteralPath $run) { Write-Host "release_publish: temporary work and artifacts retained at $run" }
    exit 1
}
$global:LASTEXITCODE = 0
