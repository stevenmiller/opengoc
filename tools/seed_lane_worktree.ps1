# SPDX-License-Identifier: GPL-3.0-or-later
# Seeds a fresh git worktree with the git-ignored private files the main checkout holds (test fixtures, golden
# tables, private notes, the author's Ghidra scripts): a new worktree only has tracked files, so tests that need the
# private inputs would otherwise fail or skip. Copies only; never writes into the main checkout; never copies build folders
# or saves. Run once from inside the new worktree:
#
#   powershell -ExecutionPolicy Bypass -File tools\seed_lane_worktree.ps1 [-Main <main checkout; default: the first worktree git lists>]
#
# The copied files stay git-ignored in the worktree (same .gitignore), so they can never be committed from there.
param([string]$Main = "")
$ErrorActionPreference = "Stop"
if (-not $Main) { $Main = ((git worktree list --porcelain | Select-String "^worktree " | Select-Object -First 1).Line -replace "^worktree ", "") }  # the first worktree git lists is the main checkout
$here = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if ((Resolve-Path $Main).Path -eq $here) { throw "run this inside the NEW worktree, not in the main checkout" }
$list = git -C $Main ls-files --others --ignored --exclude-standard
$n = 0; $bytes = 0
foreach ($rel in $list) {
    if ($rel -match '^(target|target-mods|Saved Games)/' -or $rel -match '(^|/)(target)/') { continue }
    $src = Join-Path $Main $rel
    if (-not (Test-Path -LiteralPath $src -PathType Leaf)) { continue }
    $dst = Join-Path $here $rel
    if (Test-Path -LiteralPath $dst) { continue }
    $dir = Split-Path -Parent $dst
    if (-not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Force $dir | Out-Null }
    Copy-Item -LiteralPath $src -Destination $dst
    $n++; $bytes += (Get-Item -LiteralPath $src).Length
}
"seeded $n ignored files ({0:N1} MB) from $Main into $here" -f ($bytes / 1MB)
