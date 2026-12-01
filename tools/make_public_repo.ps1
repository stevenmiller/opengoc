# SPDX-License-Identifier: GPL-3.0-or-later
# make_public_repo.ps1 - the first-history step: a fresh, single-commit git repository from a candidate public tree.
#
# usage: powershell -ExecutionPolicy Bypass -File tools/make_public_repo.ps1 `
#            -Source <candidate public tree, OUTSIDE any git repository> -Out <empty folder, OUTSIDE any git repository> `
#            -AuthorName "<neutral name>" -AuthorEmail "<neutral address>" [-GameDir <install>] [-Message "<commit subject>"] `
#            [-Force] [-SkipBuild] [-PrivateOut <folder outside both trees>]
#
# What it does
#   1. Checks the inputs: Source is a folder and is not inside a git work tree; Out is absent or empty and is not
#      inside a git work tree; Out is not inside Source. It refuses rather than guess.
#   2. Copies the candidate tree into Out (hidden files too), runs `git init` there, stages everything
#      (`git add -A`) and makes ONE commit. The author identity is the one given on the command line; nothing is read
#      from the owner's or an agent's git configuration, no remote is added and nothing is pushed. The commit count
#      and the (empty) remote list are checked afterwards.
#   3. Runs the gates on the new repository and prints a table of exit bits:
#        bit  1  public guard, all tracked files (tools/public_guard.py --all)
#        bit  4  source text scan, strict (tools/source_text_scan.py; unreviewed content candidates)
#        bit  8  the source text scan or the quoted-text report could not run (no install, --SkipBuild style refusal)
#        bit 16  docs privacy scan (tools/docs_privacy_scan.py)
#        bit 32  quoted-text report (tools/source_text_scan.py --quoted-report; interface text quoted in a comment
#                 or doc line, unreviewed spans)
#        bit 64  build and tests of the candidate tree (tools/check_public_tree.ps1)
#   4. Refuses (exit 1) when any gate failed, unless -Force is given; -Force prints the same table and exits 0. The
#      new repository is always left in place for inspection.
#
# The first commit is the whole history of the public repository: there is no earlier revision to recover the
# private working history from, which is the point of this step. The candidate tree must come from
# tools/make_public_tree.py (its own guard, docs and scan gates already passed there). Windows PowerShell 5.1.

[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Source,
    [Parameter(Mandatory = $true)][string]$Out,
    [Parameter(Mandatory = $true)][string]$AuthorName,
    [Parameter(Mandatory = $true)][string]$AuthorEmail,
    [string]$GameDir = $env:OPENGOC_GAME_DIR,
    [string]$Message = 'Initial public release',
    [string]$PrivateOut = '',
    [switch]$SkipBuild,
    [switch]$Force
)

$ErrorActionPreference = 'Continue'  # every gate's exit code is checked explicitly

function Fail([string]$text) {
    Write-Host "make_public_repo: refused: $text"
    exit 1
}

function ExitBits([int]$code) {
    switch ($code) {
        0 { return 'OK' }
        1 { return 'FAILED' }
        default { return "exit $code" }
    }
}

function Invoke-Git([string]$dir, [string[]]$gitArgs) {
    # A native command's stderr is normal output here (e.g. `rev-parse` outside a repository): keep it from
    # becoming a terminating error, and report the exit code instead.
    $old = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try { $out = & git -C $dir @gitArgs 2>&1 } finally { $ErrorActionPreference = $old }
    return @{ Code = $LASTEXITCODE; Text = ($out | Out-String).Trim() }
}

if (-not (Get-Command git -ErrorAction SilentlyContinue)) { Fail 'git is not on PATH' }
if (-not (Get-Command python -ErrorAction SilentlyContinue)) { Fail 'python is not on PATH' }
if ([string]::IsNullOrWhiteSpace($AuthorName) -or [string]::IsNullOrWhiteSpace($AuthorEmail)) {
    Fail '-AuthorName and -AuthorEmail are required (a neutral identity, never the owner''s or an agent''s default)'
}
if ($AuthorName -match '\s<|\s>$' -or $AuthorEmail -notmatch '^[^@\s]+@[^@\s]+$') {
    Fail '-AuthorName / -AuthorEmail must be a plain name and a plain address'
}

$sourcePath = (Resolve-Path -LiteralPath $Source -ErrorAction Stop).Path
if (-not (Test-Path -LiteralPath $sourcePath -PathType Container)) { Fail "Source $sourcePath is not a folder" }
if ((Invoke-Git $sourcePath @('rev-parse', '--show-toplevel')).Code -eq 0) {
    Fail "Source $sourcePath is inside a git work tree; point it at the tools/make_public_tree.py output, not at a checkout"
}
foreach ($tool in @('tools/public_guard.py', 'tools/source_text_scan.py', 'tools/docs_privacy_scan.py', 'tools/check_public_tree.ps1')) {
    if (-not (Test-Path -LiteralPath (Join-Path $sourcePath $tool))) {
        Fail "Source has no $tool; it is not a candidate public tree"
    }
}

$outPath = [System.IO.Path]::GetFullPath($Out)
if ($outPath.TrimEnd('\') -eq $sourcePath.TrimEnd('\') -or $outPath.StartsWith($sourcePath.TrimEnd('\') + '\')) {
    Fail 'Out must not be inside Source'
}
if (Test-Path -LiteralPath $outPath) {
    if (-not (Test-Path -LiteralPath $outPath -PathType Container)) { Fail "Out $outPath is not a folder" }
    $existing = @(Get-ChildItem -LiteralPath $outPath -Force)
    if ($existing.Count -gt 0) { Fail "Out $outPath is not empty ($($existing.Count) item(s))" }
} else {
    New-Item -ItemType Directory -Path $outPath -Force | Out-Null
}
# Out must stay outside any git work tree, including the one above it (the check walks up from Out itself).
$probe = $outPath
$inside = $null
while ($probe) {
    if (Test-Path -LiteralPath (Join-Path $probe '.git')) { $inside = $probe; break }
    $parent = Split-Path -Parent $probe
    if (-not $parent -or $parent -eq $probe) { break }
    $probe = $parent
}
if ($inside) { Fail "Out $outPath is inside the git work tree $inside" }

if ([string]::IsNullOrWhiteSpace($PrivateOut)) {
    $privateDir = Join-Path ([System.IO.Path]::GetTempPath()) ("make-public-repo-" + [guid]::NewGuid().ToString('N'))
} else {
    $privateDir = [System.IO.Path]::GetFullPath($PrivateOut)
    if ($privateDir.StartsWith($outPath.TrimEnd('\') + '\') -or $privateDir.TrimEnd('\') -eq $outPath.TrimEnd('\') -or
        $privateDir.StartsWith($sourcePath.TrimEnd('\') + '\') -or $privateDir.TrimEnd('\') -eq $sourcePath.TrimEnd('\')) {
        Fail '-PrivateOut must be outside both trees'
    }
}
New-Item -ItemType Directory -Path $privateDir -Force | Out-Null

Write-Host "make_public_repo: source $sourcePath"
Write-Host "make_public_repo: out    $outPath"
Write-Host "make_public_repo: author $AuthorName <$AuthorEmail>"

# 1. copy the tree (hidden files too: .gitignore and friends)
Get-ChildItem -LiteralPath $sourcePath -Force | ForEach-Object {
    Copy-Item -LiteralPath $_.FullName -Destination $outPath -Recurse -Force
}
$copied = @(Get-ChildItem -LiteralPath $outPath -Force)
if ($copied.Count -eq 0) { Fail 'the copy is empty' }

# 2. one commit, the given identity, no remote
$init = Invoke-Git $outPath @('init', '-q')
if ($init.Code -ne 0) { Fail "git init failed: $($init.Text)" }
$add = Invoke-Git $outPath @('add', '-A')
if ($add.Code -ne 0) { Fail "git add -A failed: $($add.Text)" }
$commit = Invoke-Git $outPath @('-c', "user.name=$AuthorName", '-c', "user.email=$AuthorEmail", '-c', 'commit.gpgsign=false',
    '-c', 'user.useConfigOnly=false', 'commit', '-q', "--author=$AuthorName <$AuthorEmail>", '-m', $Message)
if ($commit.Code -ne 0) { Fail "git commit failed: $($commit.Text)" }
$count = Invoke-Git $outPath @('rev-list', '--count', 'HEAD')
$remotes = Invoke-Git $outPath @('remote')
$top = Invoke-Git $outPath @('rev-parse', '--show-toplevel')
$files = Invoke-Git $outPath @('ls-files')
$nFiles = @($files.Text -split "`r?`n" | Where-Object { $_.Trim() -ne '' }).Count
Write-Host ("make_public_repo: commit {0}, {1} file(s), remotes '{2}'" -f $count.Text, $nFiles, $remotes.Text)
if ($count.Text -ne '1') { Fail "the new repository has $($count.Text) commits, not 1" }
if ($remotes.Text -ne '') { Fail "the new repository has a remote: $($remotes.Text)" }
$topPath = $top.Text.Trim() -replace '/', '\'
if ($topPath.TrimEnd('\') -ne $outPath.TrimEnd('\')) { Fail "git reports the work tree as $topPath, not $outPath" }

# 3. the gates; one row per gate
$rows = New-Object System.Collections.ArrayList
$bits = 0
function Add-Gate([string]$name, [int]$bit, [bool]$ok, [string]$detail) {
    $script:bits = $script:bits -bor $(if ($ok) { 0 } else { $bit })
    [void]$rows.Add([pscustomobject]@{ Gate = $name; Bit = $bit; Result = $(if ($ok) { 'OK' } else { 'FAILED' }); Detail = $detail })
}

$python = (Get-Command python).Source
$env:PYTHONIOENCODING = 'utf-8'

# 3a. public guard over every tracked file
$guard = & $python (Join-Path $outPath 'tools/public_guard.py') --all 2>&1
$guardText = ($guard | Out-String).Trim()
$guardOk = ($LASTEXITCODE -eq 0)
Add-Gate 'public guard (--all)' 1 $guardOk (($guardText -split "`r?`n" | Select-Object -Last 1))

# 3b. strict source scan and 3c. quoted text report (both need the install)
if ([string]::IsNullOrWhiteSpace($GameDir) -or -not (Test-Path -LiteralPath $GameDir -PathType Container)) {
    Add-Gate 'source text scan (strict)' 8 $false 'no selected install folder: pass -GameDir or set OPENGOC_GAME_DIR'
    Add-Gate 'quoted text report' 8 $false 'no selected install folder: pass -GameDir or set OPENGOC_GAME_DIR'
} else {
    $scanOut = Join-Path $privateDir 'scan.tsv'
    $scan = & $python (Join-Path $outPath 'tools/source_text_scan.py') --game-dir $GameDir --private-out $scanOut 2>&1
    $scanText = ($scan | Out-String)
    $open = @($scanText -split "`r?`n" | Where-Object { ($_ -split "`t")[4] -eq 'content candidate' }).Count
    Add-Gate 'source text scan (strict)' 4 ($LASTEXITCODE -eq 0 -and $open -eq 0) ("$open unreviewed candidate line(s)")
    $quotedOut = Join-Path $privateDir 'quoted.tsv'
    $quoted = & $python (Join-Path $outPath 'tools/source_text_scan.py') --quoted-report --game-dir $GameDir --private-out $quotedOut 2>&1
    $quotedText = ($quoted | Out-String).Trim()
    $quotedLine = ($quotedText -split "`r?`n" | Where-Object { $_ -like 'quoted spans:*' } | Select-Object -Last 1)
    Add-Gate 'quoted text report' 32 ($LASTEXITCODE -eq 0) "$quotedLine"
}

# 3d. docs privacy scan
$docs = & $python (Join-Path $outPath 'tools/docs_privacy_scan.py') $outPath 2>&1
$docsText = ($docs | Out-String).Trim()
$docsOk = ($LASTEXITCODE -eq 0)
Add-Gate 'docs privacy scan' 16 $docsOk (($docsText -split "`r?`n" | Select-Object -Last 1))

# 3e. build and tests of the candidate tree, from a clean target folder
if ($SkipBuild) {
    Add-Gate 'build + tests' 64 $false 'skipped (-SkipBuild)'
} else {
    # check_public_tree.ps1 refuses a git work tree (it wants the builder's output), so export the COMMITTED tree
    # and build that: the bytes are the ones the commit holds.
    $checkTree = Join-Path $privateDir 'committed'
    $archive = Join-Path $privateDir 'head.zip'
    New-Item -ItemType Directory -Path $checkTree -Force | Out-Null
    $export = Invoke-Git $outPath @('archive', '--format=zip', '-o', $archive, 'HEAD')
    if ($export.Code -ne 0) {
        Add-Gate 'build + tests' 64 $false "git archive failed: $($export.Text)"
    } else {
        $unpacked = $true
        try { Expand-Archive -LiteralPath $archive -DestinationPath $checkTree -Force } catch { $unpacked = $false }
        if (-not $unpacked) {
            Add-Gate 'build + tests' 64 $false 'the committed tree could not be unpacked (Expand-Archive)'
        } else {
            $checker = Join-Path $checkTree 'tools/check_public_tree.ps1'
            $check = & powershell -NoProfile -ExecutionPolicy Bypass -File $checker -Tree $checkTree -Cleanup 2>&1
            $checkText = ($check | Out-String).Trim()
            $checkOk = ($LASTEXITCODE -eq 0)
            Add-Gate 'build + tests' 64 $checkOk (($checkText -split "`r?`n" | Select-Object -Last 1))
        }
    }
}

# 4. the table and the verdict
Write-Host ''
Write-Host 'gate                       bit  result  detail'
foreach ($row in $rows) {
    Write-Host ("{0,-26} {1,3}  {2,-7} {3}" -f $row.Gate, $row.Bit, $row.Result, $row.Detail)
}
Write-Host ("exit bits: {0}" -f $bits)
if ($bits -eq 0) {
    Write-Host 'make_public_repo: ready - one commit, no remote, every gate passed'
    exit 0
}
if ($Force) {
    Write-Host 'make_public_repo: gates failed above; -Force given, so the repository stays and this exits 0'
    exit 0
}
Write-Host "make_public_repo: refused - gate bit(s) $bits failed; the repository at $outPath stays for inspection. Re-run with -Force only if you accept the failures."
exit 1
