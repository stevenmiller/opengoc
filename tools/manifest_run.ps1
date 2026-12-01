# SPDX-License-Identifier: GPL-3.0-or-later
# Routine manifest (docs/routine-manifest.md): one emulator run with a call count of every function.
#   -Kind end|proc   the weekly oracle (tools/weeksavecase.py; CovWeekSave.java): Week_end, or Week_end + processing
#   -Kind tick       -Ticks Game_tick 0x663EF0 calls (tools/tickdrawcase.py spec; CovMarker.java; options trig grids)
#   -Kind list       ListFuncs.java: the table of all functions (-Tsv = funcs.tsv)
# All outputs go to -Work (a private folder outside the repo: they hold the original's function names).
#   powershell -ExecutionPolicy Bypass -File tools\manifest_run.ps1 -Kind proc -Save "Week 10.012" -SaveDir <copies> -Work <dir> `
#       -GameDir "<selected-install-folder>" -Ghidra <ghidra> -Jdk21 <jdk> -Project <copy of the analysed project> -Gangs 4
# Needs the unpack_save example (cargo), doors.bin in -Work (tools\run_week_oracle.ps1 shows how).
param(
    [Parameter(Mandatory = $true)][ValidateSet("end", "proc", "tick", "list")][string]$Kind,
    [string]$Save = "", [string]$SaveDir = "", [Parameter(Mandatory = $true)][string]$Work,
    [Parameter(Mandatory = $true)][string]$GameDir, [Parameter(Mandatory = $true)][string]$Ghidra,
    [Parameter(Mandatory = $true)][string]$Jdk21, [Parameter(Mandatory = $true)][string]$Project,
    [int]$Gangs = 4, [int]$Ticks = 24000
)
$ErrorActionPreference = "Continue"
$repo = Split-Path -Parent $PSScriptRoot
New-Item -ItemType Directory -Force $Work | Out-Null
$short = ($Save -replace '[^A-Za-z0-9]', '').ToLower()
$tag = if ($Kind -eq "tick") { "tick$Ticks.$short" } elseif ($Kind -eq "list") { "funcs" } else { "$Kind.$short" }
$tsv = Join-Path $Work "$tag.tsv"; $log = Join-Path $Work "$tag.log"
$env:JAVA_HOME = $Jdk21
$env:JAVA_TOOL_OPTIONS = "-XX:-DontCompileHugeMethods"
$env:COV_OUT = $tsv; $env:FUNCS_OUT = $tsv
if ([string]::IsNullOrWhiteSpace($env:OPENGOC_GHIDRA_PROJECT) -or [string]::IsNullOrWhiteSpace($env:OPENGOC_GHIDRA_PROGRAM)) { throw "Set OPENGOC_GHIDRA_PROJECT and OPENGOC_GHIDRA_PROGRAM." }
$GameShort = ((New-Object -ComObject Scripting.FileSystemObject).GetFolder($GameDir).ShortPath) -replace "\\", "/"
$base = @($Project, $env:OPENGOC_GHIDRA_PROJECT, "-process", $env:OPENGOC_GHIDRA_PROGRAM, "-noanalysis", "-readOnly", "-scriptPath", "$repo\tools\ghidra_scripts;$repo\tools\oracle", "-postScript")
if ($Kind -eq "list") {
    $argList = $base + @("ListFuncs.java")
} else {
    $bin = Join-Path $Work "$short.bin"; $doors = Join-Path $Work "doors.bin"
    Push-Location $repo
    cargo run --release -q -p formats --example unpack_save -- (Join-Path $SaveDir $Save) $bin | Out-Null
    $spec = Join-Path $Work "$tag.spec"
    if ($Kind -eq "tick") {
        python -I tools\tickdrawcase.py spec $Ticks | Out-File -Encoding ascii $spec
        $argList = $base + @("CovMarker.java", $GameShort, $bin, $spec, "Y$doors", "trig", "grids")
    } else {
        python tools\weeksavecase.py spec $Kind (Join-Path $Work "$tag.out.bin" -replace '\', '/') $Gangs | Out-File -Encoding ascii $spec
        $jumps = (python tools\weeksavecase.py args) -split ' '
        $argList = $base + @("CovWeekSave.java", $GameShort, $bin, $spec, "Y$doors", "trig", "pc53") + $jumps
    }
    Pop-Location
}
& "$Ghidra\support\analyzeHeadless.bat" $argList *>&1 | ForEach-Object { "$_" } | Out-File $log -Encoding ascii
"table: $tsv"
