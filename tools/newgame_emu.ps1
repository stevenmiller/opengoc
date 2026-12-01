# SPDX-License-Identifier: GPL-3.0-or-later
# Lane newgame: one emulator run of a new-game start (tools/oracle/EmuNewGameSave.java) -- a scenario load with the
# original's scenario loader 0x450F80, or a generated city with 0x654C50 -- followed by the original's own Game_save
# 0x65D320, written as an unpacked container. That file is the reference the port's save is compared against
# (crates/sim/examples/newgame_fields.rs, docs/newgame-compare.md).
#
#   powershell -ExecutionPolicy Bypass -File tools\newgame_emu.ps1 -Mode scen -Tag scen1 `
#       -Source D:\work\scen1.bin -Work D:\work -GameDir "<selected-install-folder>" `
#       -Project D:\work\proj -Ghidra C:\Tools\ghidra_12.1.4_PUBLIC -Jdk21 C:\Tools\jdk-21 `
#       -Options "limit","1800","fast","pc53","trig"
#
# Needs: Ghidra 12.1.4 + a JDK 21; a COPY of the analysed Ghidra project (set OPENGOC_GHIDRA_PROJECT and
# OPENGOC_GHIDRA_PROGRAM; it is opened read-only); Python 3 (the leader record file). The selected install is mapped to
# a free drive letter for the run (Ghidra's launcher breaks on "(x86)" in a path); the mapping is removed at the end and
# the install is only read. The work folder and everything written into it stay out of the repo (game data).
#
# -Mode scen: -Source is an UNPACKED scenario container, made from the install's packed file with
#   `cargo run --release -p formats --example unpack_save -- <scenario .dat> <out .bin>`.
# -Mode city: -Source is the city seed in hex (e.g. 1). -Setup is the ten launch set-up dwords (hex, separated by "."
#   because the headless analyzer splits its script arguments on commas,
#   default all 0). -LeaderNames "first,second,nick[,sex,group,face-hex]" (or -LeaderFile with the 0x54 bytes as hex)
#   is the player record for gang 0; without either the record is empty (nothing is applied to gang 0).
#   -Ai is the four `GangIsAi` bytes as hex (e.g. 00010101).
# -GameWrites are `<offset hex>:<value hex>:<size>` writes into the game object after the constructor (e.g. the gang
# colours `214:3020100:4`).
param(
    [Parameter(Mandatory = $true)][ValidateSet("scen", "city")][string]$Mode,
    [Parameter(Mandatory = $true)][string]$Tag,
    [Parameter(Mandatory = $true)][string]$Source,  # the unpacked scenario container (scen) or the seed in hex (city)
    [Parameter(Mandatory = $true)][string]$Work,
    [Parameter(Mandatory = $true)][string]$GameDir,
    [Parameter(Mandatory = $true)][string]$Project,
    [Parameter(Mandatory = $true)][string]$Ghidra,
    [Parameter(Mandatory = $true)][string]$Jdk21,
    [string]$Options = "limit,1800,fast,pc53,trig",
    [string]$LeaderNames = "",   # "first,second,nick" (+ optional ",sex,group,face-hex"): the player record 0
    [string]$LeaderFile = "",    # or a file holding the 0x54 bytes as hex (made by tools/newgame_leader.py)
    [string]$Setup = "",
    [string]$Ai = "",
    [string[]]$GameWrites = @()
)
$ErrorActionPreference = "Continue"  # native tools write progress to stderr; PowerShell 5.1 treats that as an error under "Stop"
$repo = Split-Path -Parent $PSScriptRoot
New-Item -ItemType Directory -Force $Work | Out-Null
New-Item -ItemType Directory -Force (Join-Path $Work "logs") | Out-Null
New-Item -ItemType Directory -Force (Join-Path $Work "emu") | Out-Null
New-Item -ItemType Directory -Force (Join-Path $Work "out") | Out-Null
$scripts = Join-Path $Work "scripts"
New-Item -ItemType Directory -Force $scripts | Out-Null
# Ghidra compiles the scripts of one folder: the emulator classes Emu / EmuJit and this run's script together (a
# second -scriptPath entry is rejected by this Ghidra's analyzeHeadless).
foreach ($f in @("$repo\tools\ghidra_scripts\Emu.java", "$repo\tools\ghidra_scripts\EmuJit.java", "$repo\tools\oracle\EmuNewGameSave.java")) {
    Copy-Item -Force $f $scripts
}
$out = Join-Path $Work "emu\$Tag.bin"
$log = Join-Path $Work "logs\$Tag.out"
# dev rule 8: no drive mappings. Ghidra's launcher breaks on the parentheses of "Program Files (x86)",
# so the game folder goes by its 8.3 short path (as tools/run_week_oracle.ps1 / run_tick_oracle.ps1 do).
$short = ((New-Object -ComObject Scripting.FileSystemObject).GetFolder($GameDir).ShortPath) -replace "\\", "/"
$post = @("$short/", $Mode, ($Source -replace '\\', '/'), ($out -replace '\\', '/'))
# the player record 0 (0x54 bytes as hex): built here with python (a byte-order mark or a line break in the argument
# stops the emulator, and PowerShell's ">" would write one)
if ($LeaderNames) {
    $recHex = Join-Path $Work "leader_$Tag.hex"
    $names = $LeaderNames -split ','
    python (Join-Path $PSScriptRoot "newgame_leader.py") $recHex @names | Out-Null
    $post += "R" + (Get-Content $recHex -Raw).Trim()
} elseif ($LeaderFile) {
    if (-not (Test-Path $LeaderFile)) { throw "-LeaderFile: $LeaderFile does not exist" }
    $post += "R" + (Get-Content $LeaderFile -Raw).Trim()
}
# (no argument may hold a comma: the headless analyzer splits its script arguments on commas, so the lists use
# "." here and the emulator script splits on "." or ",")
if ($Setup) { $post += "P" + $Setup }
if ($Ai) { $post += "A" + $Ai }
foreach ($w in ($GameWrites | ForEach-Object { $_ -split '\.' } | Where-Object { $_ })) { $post += "G" + $w }
if ($Options) { $post += ($Options -split ',') }

$env:JAVA_HOME = $Jdk21
    $env:JAVA_TOOL_OPTIONS = "-XX:-DontCompileHugeMethods"
    # EMU_WSPRINTF: Emu.java's Java wsprintfA instead of the stub (Gang_apply_leader 0x669210 writes the gang's short
    # name with it, 0x2BC; without it the emulator leaves that string as the file had it)
    $env:EMU_WSPRINTF = "1"
    if ([string]::IsNullOrWhiteSpace($env:OPENGOC_GHIDRA_PROJECT) -or [string]::IsNullOrWhiteSpace($env:OPENGOC_GHIDRA_PROGRAM)) { throw "Set OPENGOC_GHIDRA_PROJECT and OPENGOC_GHIDRA_PROGRAM." }
    $head = & "$Ghidra\support\analyzeHeadless.bat" $Project $env:OPENGOC_GHIDRA_PROJECT -process $env:OPENGOC_GHIDRA_PROGRAM -noanalysis -readOnly `
        -scriptPath $scripts -postScript "EmuNewGameSave.java" @post 2>&1
    # the whole headless output: the script's own lines are "INFO  EmuNewGameSave.java> ...", errors say ERROR
    $head | ForEach-Object { "$_" } | Out-File -Encoding ascii $log
Get-Content $log | Select-String -Pattern "Game_save reached|SCRIPT ERROR" | Select-Object -Last 1
"original's save: $out (" + (Get-Item $out -ErrorAction SilentlyContinue).Length + " bytes)"
"log: $log"
