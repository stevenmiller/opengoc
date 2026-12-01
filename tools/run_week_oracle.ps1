# SPDX-License-Identifier: GPL-3.0-or-later
# Runs the original's week end (or week end + processing) in the Ghidra p-code emulator on one saved game and writes
# the original's own saved game after it. The Rust side compares that file field by field (see docs/exactness-scoreboard.md 2c).
#
#   powershell -ExecutionPolicy Bypass -File tools\run_week_oracle.ps1 -Save "Week 1.011" -Kind end -Work D:\scratch\wk `
#       -GameDir "<selected-install-folder>" -Ghidra C:\Tools\ghidra_12.1.4_PUBLIC `
#       -Jdk21 C:\Tools\jdk-21 -Project D:\scratch\gproj
#
# Needs: Ghidra 12.1.4 and a JDK 21; a COPY of the analysed Ghidra project (set OPENGOC_GHIDRA_PROJECT and
# OPENGOC_GHIDRA_PROGRAM); a work folder outside the repo (the outputs
# are game data and must never be committed); Python; cargo (for the save unpacker and the door table).
# The game folder is passed as its 8.3 short path because Ghidra's launcher breaks on "(x86)" in a path. The game
# folder is only read.
param(
    [Parameter(Mandatory = $true)][string]$Save,
    [ValidateSet("end", "proc")][string]$Kind = "end",
    [Parameter(Mandatory = $true)][string]$Work,
    [Parameter(Mandatory = $true)][string]$GameDir,
    [Parameter(Mandatory = $true)][string]$Ghidra,
    [Parameter(Mandatory = $true)][string]$Jdk21,
    [Parameter(Mandatory = $true)][string]$Project,
    [string]$SaveDir = "",   # a folder holding COPIES of the saves (the install's save folder changes while the game is played); default: the install's
    [int]$Gangs = 3   # for -Kind proc: gang 0 takes its human turn, gangs 1..Gangs-1 their AI turn: pass the number of gangs in the save
)
$ErrorActionPreference = "Continue"  # native tools write progress to stderr; PowerShell 5.1 would treat that as an error under "Stop"
$repo = Split-Path -Parent $PSScriptRoot
$short = ($Save -replace '[^A-Za-z0-9]', '').ToLower()
New-Item -ItemType Directory -Force $Work | Out-Null
$bin = Join-Path $Work "$short.bin"
$doors = Join-Path $Work "doors.bin"
$spec = Join-Path $Work "${short}_$Kind.spec"
$out = Join-Path $Work "${short}_$Kind.bin"      # the original's saved game after the week
$log = Join-Path $Work "${short}_$Kind.out"

Push-Location $repo
try {
    cargo run --release -q -p formats --example unpack_save -- (Join-Path ($(if ($SaveDir) { $SaveDir } else { Join-Path $GameDir "Saved Games" })) $Save) $bin | Out-Null
    if (-not (Test-Path $doors)) {
        $env:DOORS_OUT = $doors; $env:OPENGOC_GAME_DIR = $GameDir
        cargo test --release -q -p sim --test run14_doors -- --ignored dump_doors_bin | Out-Null
    }
    # python writes the spec (PowerShell's > would add a byte-order mark the emulator rejects)
    python tools\weeksavecase.py spec $Kind ($out -replace '\\', '/') $Gangs | Out-File -Encoding ascii $spec
    $jumps = (python tools\weeksavecase.py args) -split ' '
} finally { Pop-Location }

$GameShort = ((New-Object -ComObject Scripting.FileSystemObject).GetFolder($GameDir).ShortPath) -replace "\\", "/"  # 8.3 path: no spaces or parentheses, so Ghidra's .bat launcher takes it; no drive mapping (subst) needed
try {
    $env:JAVA_HOME = $Jdk21
    $env:JAVA_TOOL_OPTIONS = "-XX:-DontCompileHugeMethods"
    if ([string]::IsNullOrWhiteSpace($env:OPENGOC_GHIDRA_PROJECT) -or [string]::IsNullOrWhiteSpace($env:OPENGOC_GHIDRA_PROGRAM)) { throw "Set OPENGOC_GHIDRA_PROJECT and OPENGOC_GHIDRA_PROGRAM." }
    $argList = @($Project, $env:OPENGOC_GHIDRA_PROJECT, "-process", $env:OPENGOC_GHIDRA_PROGRAM, "-noanalysis", "-readOnly",
        "-scriptPath", "$repo\tools\ghidra_scripts", "-postScript", "EmuWeekSave.java", "$GameShort", $bin, $spec,
        "Y$doors", "trig", "pc53") + $jumps
    & "$Ghidra\support\analyzeHeadless.bat" $argList *>&1 | ForEach-Object { "$_" } | Out-File $log -Encoding ascii
} finally { }

# the loader seed (decimal) the emulator ended up with: the Rust side needs it as the port's starting seed
$seed = (Select-String -Path $log -Pattern 'loader: true seed=(-?\d+)').Matches[0].Groups[1].Value  # the emulator prints it signed
"original's save: $out"
"loader seed: $seed = 0x{0:X8}" -f [uint32]([int64]$seed -band 0xFFFFFFFF)
