# SPDX-License-Identifier: GPL-3.0-or-later
# Run one of our Ghidra scripts against the project, headless (Ghidra GUI must be closed).
#   powershell -ExecutionPolicy Bypass -File tools\ghidra.ps1 Decompile.java FUN_00401000
#   powershell -ExecutionPolicy Bypass -File tools\ghidra.ps1 -Write RenameFunctions.java   # save changes
#   powershell -ExecutionPolicy Bypass -File tools\ghidra.ps1 -Alt EmuCall.java ...   # second, read-only copy
# The analysis project is not in git; set OPENGOC_GHIDRA_PROJECT and OPENGOC_GHIDRA_PROGRAM before running.
# so long read-only jobs can use the copy in ghidra_proj2 (-Alt); refresh it by copying ghidra_proj after -Write runs.
param(
    [Parameter(Mandatory = $true, Position = 0)][string]$Script,
    [switch]$Write,
    [switch]$Alt,
    [int]$Proj = 0,
    [Parameter(ValueFromRemainingArguments = $true)][string[]]$ScriptArgs
)
# -Proj 3 / -Proj 4: further read-only copies (ghidra_proj3, ghidra_proj4) for helper agents.
$root = Split-Path -Parent $PSScriptRoot
$env:JAVA_HOME = [Environment]::GetEnvironmentVariable("JAVA_HOME", "Machine")
# run 34 M: let HotSpot compile the JIT emulator's huge passages (~10 % CPU, output unchanged)
if ($env:JAVA_TOOL_OPTIONS -notmatch "DontCompileHugeMethods") { $env:JAVA_TOOL_OPTIONS = ("$env:JAVA_TOOL_OPTIONS -XX:-DontCompileHugeMethods").Trim() }
$headless = Join-Path $env:LOCALAPPDATA "Programs\ghidra_12.1.4_PUBLIC\support\analyzeHeadless.bat"

$projDir = if ($Proj -gt 0) { "$root\ghidra_proj$Proj" } elseif ($Alt) { "$root\ghidra_proj2" } else { "$root\ghidra_proj" }
if (($Alt -or $Proj -gt 0) -and $Write) { throw "-Alt / -Proj copies are read-only" }
if ([string]::IsNullOrWhiteSpace($env:OPENGOC_GHIDRA_PROJECT) -or [string]::IsNullOrWhiteSpace($env:OPENGOC_GHIDRA_PROGRAM)) { throw "Set OPENGOC_GHIDRA_PROJECT and OPENGOC_GHIDRA_PROGRAM." }
$argList = @($projDir, $env:OPENGOC_GHIDRA_PROJECT, "-process", $env:OPENGOC_GHIDRA_PROGRAM, "-noanalysis")
if (-not $Write) { $argList += "-readOnly" }
$argList += @("-scriptPath", "$root\tools\ghidra_scripts", "-postScript", $Script)
if ($ScriptArgs) { $argList += $ScriptArgs }

$stdout = [IO.Path]::GetTempFileName()
$stderr = [IO.Path]::GetTempFileName()
try {
    # Keep Ghidra's Java console hidden and collect output for the same filtered report as before.
    $quotedArgs = @($argList | ForEach-Object { '"' + $_.Replace('"', '\"') + '"' })
    $run = Start-Process -FilePath $headless -ArgumentList $quotedArgs -WindowStyle Hidden -Wait -PassThru `
        -RedirectStandardOutput $stdout -RedirectStandardError $stderr
    $log = @(Get-Content -LiteralPath $stdout) + @(Get-Content -LiteralPath $stderr)
    # Show only what the script printed, plus errors.
    $name = [regex]::Escape($Script)
    foreach ($line in $log) {
        $s = "$line"
        if ($s -match "$name> (.*?)(\s+\(GhidraScript\))?\s*$") { $Matches[1] }
        elseif ($s -match "ERROR|Exception") { $s }
    }
    if ($run.ExitCode -ne 0) { throw "Ghidra exited with code $($run.ExitCode). See the errors above." }
} finally {
    Remove-Item $stdout, $stderr -Force -ErrorAction SilentlyContinue
}
