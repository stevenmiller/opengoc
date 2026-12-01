# SPDX-License-Identifier: GPL-3.0-or-later
# Runs the original's per-tick routine Game_tick 0x663EF0 (this = game) N times in the Ghidra p-code emulator on one
# loaded saved game, and writes the original's own saved game (Game_save 0x65D320, EmuWeekSave.java "gamesave") after
# each checkpoint tick. The Rust side compares those files field by field (docs/tick-compare.md).
#
#   powershell -ExecutionPolicy Bypass -File tools\run_tick_oracle.ps1 -Save "<save>" -Ticks "1,10,100" -Work D:\scratch\tc `
#       -GameDir "<selected-install-folder>" -Ghidra C:\Tools\ghidra_12.1.4_PUBLIC `
#       -Jdk21 C:\Tools\jdk-21 -Project D:\scratch\gproj -SaveDir D:\scratch\saves
#
# -Ticks: the checkpoints (ascending): one emulator run goes to the last; after tick k (k in the list) the original's
# save is written to <Work>\<save>_t<k><Tag>.bin. Game_save is called on the running state between checkpoints (whether it
# leaves the state unchanged is measured in docs/tick-compare.md, not assumed). -SeedEvery <c>: the game seed (global
# 0x9008E4) is printed after every c-th tick ("pre #9008e4 = .." lines of the log; 0 = only at the checkpoints).
# Emulator options as the tick runs of tools/manifest_run.ps1 ("trig grids"; static constructors, sprites, heads and
# x87 53-bit rounding are EmuWeekSave's defaults), plus "nodraws" (no breakpoint on the game rand(): faster, same
# results). Needs what tools/run_week_oracle.ps1 needs (a COPY of the analysed Ghidra project; a work folder outside
# the repo: the outputs are game data and must never be committed). The game folder is only read.
param(
    [Parameter(Mandatory = $true)][string]$Save,
    [Parameter(Mandatory = $true)][string]$Ticks,   # "1,10,100" (a string: powershell -File does not pass arrays)
    [Parameter(Mandatory = $true)][string]$Work,
    [Parameter(Mandatory = $true)][string]$GameDir,
    [Parameter(Mandatory = $true)][string]$Ghidra,
    [Parameter(Mandatory = $true)][string]$Jdk21,
    [Parameter(Mandatory = $true)][string]$Project,
    [string]$Drive = "R:",
    [string]$SaveDir = "",   # a folder holding COPIES of the saves; default: the install's "Saved Games"
    [int]$SeedEvery = 0,
    [string]$Tag = "",       # added to the output names (several runs of one save side by side)
    [string]$Extra = "",     # more EmuWeekSave arguments, space-separated (probes: "X<addr>" prints ECX, the return address ..)
    [string]$Reads = "",     # memory read at each checkpoint before the save: "<expr>:<bytes>;<expr>:<bytes>" (e.g. "g+2ee4:4")
    [switch]$WeekEnd         # after the last tick also Week_end 0x65FA00 (with the UI jumps of tools/weeksavecase.py) and a
                             # save to <Work>\<save>_t<last>_we<Tag>.bin: the "play a week" path (ticks to the flag, then the week end)
)
$ErrorActionPreference = "Continue"  # native tools write progress to stderr; PowerShell 5.1 would treat that as an error under "Stop"
$repo = Split-Path -Parent $PSScriptRoot
$short = ($Save -replace '[^A-Za-z0-9]', '').ToLower()
$cps = @($Ticks -split '[, ]+' | Where-Object { $_ } | ForEach-Object { [int]$_ } | Sort-Object -Unique)
$last = $cps[-1]
New-Item -ItemType Directory -Force $Work | Out-Null
$bin = Join-Path $Work "$short.bin"
$doors = Join-Path $Work "doors.bin"
$name = "${short}_tick$last$Tag"
$spec = Join-Path $Work "$name.spec"
$log = Join-Path $Work "$name.out"

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH" }
Push-Location $repo
try {
    cargo run --release -q -p formats --example unpack_save -- (Join-Path ($(if ($SaveDir) { $SaveDir } else { Join-Path $GameDir "Saved Games" })) $Save) $bin | Out-Null
    if (-not (Test-Path $doors)) {
        $env:DOORS_OUT = $doors; $env:OPENGOC_GAME_DIR = $GameDir
        cargo test --release -q -p sim --test run14_doors -- --ignored dump_doors_bin | Out-Null
    }
} finally { Pop-Location }

# the spec: one case, the ticks, a seed read and a save at each checkpoint (ASCII: the emulator rejects a byte-order mark)
$lines = New-Object System.Collections.Generic.List[string]
$lines.Add("case tc"); $lines.Add("nodraws"); $lines.Add("readpre #9008e4 4")
$at = @{}; foreach ($k in $cps) { $at[$k] = $true }
for ($k = 1; $k -le $last; $k++) {
    $lines.Add("pre 663ef0 g")
    if ($at.ContainsKey($k)) {
        $lines.Add("readpre #9008e4 4")
        foreach ($rd in ($Reads -split ';' | Where-Object { $_ })) { $lines.Add("readpre " + ($rd -replace ':', ' ')) }
        $lines.Add("gamesave " + ((Join-Path $Work "${short}_t$k$Tag.bin") -replace '\\', '/'))
    } elseif ($SeedEvery -gt 0 -and ($k % $SeedEvery) -eq 0) {
        $lines.Add("readpre #9008e4 4")
    }
}
$jumps = @()
if ($WeekEnd) {
    $lines.Add("pre 65fa00 g")
    $lines.Add("readpre #9008e4 4")
    $lines.Add("gamesave " + ((Join-Path $Work "${short}_t${last}_we$Tag.bin") -replace '\\', '/'))
    Push-Location $repo
    $jumps = (python -I tools\weeksavecase.py args) -split ' '
    Pop-Location
}
[System.IO.File]::WriteAllLines($spec, $lines, (New-Object System.Text.ASCIIEncoding))

$GameShort = ((New-Object -ComObject Scripting.FileSystemObject).GetFolder($GameDir).ShortPath) -replace "\\", "/"  # 8.3 path: no spaces or parentheses, so Ghidra's .bat launcher takes it; no drive mapping (subst) needed
$t0 = Get-Date
try {
    $env:JAVA_HOME = $Jdk21
    $env:JAVA_TOOL_OPTIONS = "-XX:-DontCompileHugeMethods"
    if ([string]::IsNullOrWhiteSpace($env:OPENGOC_GHIDRA_PROJECT) -or [string]::IsNullOrWhiteSpace($env:OPENGOC_GHIDRA_PROGRAM)) { throw "Set OPENGOC_GHIDRA_PROJECT and OPENGOC_GHIDRA_PROGRAM." }
    $argList = @($Project, $env:OPENGOC_GHIDRA_PROJECT, "-process", $env:OPENGOC_GHIDRA_PROGRAM, "-noanalysis", "-readOnly",
        "-scriptPath", "$repo\tools\ghidra_scripts", "-postScript", "EmuWeekSave.java", "$GameShort", $bin, $spec,
        "Y$doors", "trig", "grids") + $jumps + @($Extra -split ' ' | Where-Object { $_ })
    & "$Ghidra\support\analyzeHeadless.bat" $argList *>&1 | ForEach-Object { "$_" } | Out-File $log -Encoding ascii
} finally { }
$secs = [int]((Get-Date) - $t0).TotalSeconds

# the loader seed (decimal) the emulator ended up with: the Rust side needs it as the port's starting seed
$seed = (Select-String -Path $log -Pattern 'loader: true seed=(-?\d+)').Matches[0].Groups[1].Value
"log: $log"
"loader seed: $seed = 0x{0:X8}" -f [uint32](([int64]$seed + 4294967296) % 4294967296)
"saves: " + (Select-String -Path $log -Pattern 'gamesave .* reached=').Count + " of " + $cps.Count
"emulator run: $secs s for $last ticks"
