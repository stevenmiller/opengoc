# SPDX-License-Identifier: GPL-3.0-or-later
# Run EmuMarker.java headless on a read-only Ghidra copy and stream what the script prints to a file as it runs
# (tools\ghidra.ps1 prints only at the end). Run 32 A, tools/tickchain.sh.
#   powershell -ExecutionPolicy Bypass -File tools\emustream.ps1 -Proj 14 -Out <file> [-ScriptDir <dir>] <EmuMarker args...>
# Run 34 O: -ScriptDir runs the scripts from another directory (a frozen `git archive HEAD tools/ghidra_scripts` copy,
# so other helpers' edits of Emu*.java cannot reach a long chain); default tools\ghidra_scripts.
param([int]$Proj, [string]$Out, [string]$ScriptDir = "",
    [Parameter(ValueFromRemainingArguments = $true)][string[]]$ScriptArgs)
$root = Split-Path -Parent $PSScriptRoot
if (-not $ScriptDir) { $ScriptDir = "$root\tools\ghidra_scripts" }
$Script = "EmuMarker.java"
$env:JAVA_HOME = [Environment]::GetEnvironmentVariable("JAVA_HOME", "Machine")
# run 34 M: let HotSpot compile the JIT emulator's huge passages (~10 % CPU, output unchanged)
if ($env:JAVA_TOOL_OPTIONS -notmatch "DontCompileHugeMethods") { $env:JAVA_TOOL_OPTIONS = ("$env:JAVA_TOOL_OPTIONS -XX:-DontCompileHugeMethods").Trim() }
$headless = Join-Path $env:LOCALAPPDATA "Programs\ghidra_12.1.4_PUBLIC\support\analyzeHeadless.bat"
Set-Location $root
if ([string]::IsNullOrWhiteSpace($env:OPENGOC_GHIDRA_PROJECT) -or [string]::IsNullOrWhiteSpace($env:OPENGOC_GHIDRA_PROGRAM)) { throw "Set OPENGOC_GHIDRA_PROJECT and OPENGOC_GHIDRA_PROGRAM." }
$argList = @("$root\ghidra_proj$Proj", $env:OPENGOC_GHIDRA_PROJECT, "-process", $env:OPENGOC_GHIDRA_PROGRAM, "-noanalysis", "-readOnly",
    "-scriptPath", $ScriptDir, "-postScript", $Script) + $ScriptArgs
$name = [regex]::Escape($Script)
& $headless $argList *>&1 | ForEach-Object {
    $s = "$_"
    if ($s -match "$name> (.*?)(\s+\(GhidraScript\))?\s*$") { $Matches[1] } elseif ($s -match "ERROR|Exception") { $s }
} | Out-File -FilePath $Out -Encoding ascii
