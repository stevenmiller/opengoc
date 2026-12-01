# SPDX-License-Identifier: GPL-3.0-or-later
# Whole-week sweep (docs/week-sweep.md): for every saved game in two folders of COPIES, run the original's week end
# ("end") and week end + processing ("proc") in the Ghidra emulator (tools/run_week_oracle.ps1) and compare the original's
# saved game with the port's, field by field, with a frozen build of the compare test (a private copy of
# crates/sim/tests/wf_install.rs, built once: `cargo test --release -p sim --test wf_sweep --no-run`, then copy the exe).
# One row per save and kind in <Work>\results.tsv:
#   id <TAB> class <TAB> kind <TAB> seconds <TAB> status <TAB> loader seed <TAB> differences <TAB> fields <TAB> top 3 fields
# Save names never appear in the results: the ids are I01.. (install copies) and P1.. (port-made saves, the repo's folder);
# the id -> name map is <Work>\map.tsv (private).
#
#   powershell -ExecutionPolicy Bypass -File tools\run_week_sweep.ps1 -Work D:\scratch\sweep `
#       -InstallSaves D:\scratch\sweep\in -PortSaves D:\scratch\sweep\pt -CompareExe D:\scratch\sweep\wf_sweep.exe `
#       -GameDir "<selected-install-folder>" -Ghidra C:\Tools\ghidra_12.1.4_PUBLIC `
#       -Jdk21 C:\Tools\jdk-21 -Project D:\scratch\gproj -Lanes 2
#
# Needs what run_week_oracle.ps1 needs (Ghidra 12.1.4, JDK 21, an analysed project copy, cargo for the unpacker, the door
# table). Each lane gets its own copy of the project (<Work>\proj<k>) and its own work folder, so lanes can run at
# once; keep -Lanes at 2 on a shared machine.
# A run that takes longer than -TimeoutMin minutes is stopped (taskkill of the process tree this script started) and
# the row says "oracle failed: timeout". Files that are not saved games (Hall Of Fame.dat) are skipped. The gang count of
# every save is read with the compare exe's `count_gangs` test (the port's loader); a save it cannot load gets one row
# "port cannot load".
param(
    [Parameter(Mandatory = $true)][string]$Work,
    [Parameter(Mandatory = $true)][string]$InstallSaves,
    [string]$PortSaves = "",
    [Parameter(Mandatory = $true)][string]$CompareExe,
    [Parameter(Mandatory = $true)][string]$GameDir,
    [Parameter(Mandatory = $true)][string]$Ghidra,
    [Parameter(Mandatory = $true)][string]$Jdk21,
    [Parameter(Mandatory = $true)][string]$Project,
    [int]$Lanes = 2,
    [int]$TimeoutMin = 20,
    [string]$Doors = "",      # a doors.bin to copy into every lane (else made by the oracle script)
    [string]$Worker = "",     # internal: lane number of a worker process
    [string]$Kinds = "end,proc"
)
$ErrorActionPreference = "Continue"
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { $env:PATH += ";$env:USERPROFILE\.cargo\bin" }
$repo = Split-Path -Parent $PSScriptRoot
$results = Join-Path $Work "results.tsv"
$queue = Join-Path $Work "queue.tsv"
$counter = Join-Path $Work "next.txt"

function Add-Row([string]$line) {
    $m = New-Object System.Threading.Mutex($false, "week_sweep_results")
    [void]$m.WaitOne()
    try { [IO.File]::AppendAllText($results, $line + "`r`n") } finally { $m.ReleaseMutex() }
}

if ($Worker -eq "") {
    # ---- coordinator: build the queue, start the lanes ----
    New-Item -ItemType Directory -Force $Work | Out-Null
    $tasks = @(); $map = @()
    $groups = @(@("I", "install", $InstallSaves), @("P", "port-made", $PortSaves))
    foreach ($g in $groups) {
        if ($g[2] -eq "" -or -not (Test-Path $g[2])) { continue }
        $i = 0
        foreach ($f in (Get-ChildItem $g[2] -File | Sort-Object Name)) {
            if ($f.Name -notmatch '\.\d+$') { continue }   # saved games end in .<slot>; skips Hall Of Fame.dat
            $i++
            $id = if ($g[0] -eq "I") { "I{0:D2}" -f $i } else { "P$i" }
            $map += "$id`t$($g[1])`t$($g[2])`t$($f.Name)"
            $env:OPENGOC_GAME_DIR = $GameDir
            $env:WF_SAVEDIR = $g[2]; $env:WF_SAVE = $f.Name
            $out = & $CompareExe --ignored count_gangs --nocapture 2>&1 | Out-String
            if ($out -match 'gangs=(\d+)') {
                $gangs = [int]$Matches[1]
                foreach ($k in $Kinds.Split(",")) { $tasks += "$id`t$($g[1])`t$k`t$gangs`t$($g[2])`t$($f.Name)" }
            } else {
                Add-Row "$id`t$($g[1])`t-`t0`tport cannot load`t`t`t`t"
            }
        }
    }
    [IO.File]::WriteAllLines((Join-Path $Work "map.tsv"), $map)
    [IO.File]::WriteAllLines($queue, $tasks)
    "0" | Out-File -Encoding ascii $counter
    $procs = @()
    for ($k = 1; $k -le $Lanes; $k++) {
        $lw = Join-Path $Work "lane$k"; New-Item -ItemType Directory -Force $lw | Out-Null
        $lp = Join-Path $Work "proj$k"
        if (-not (Test-Path $lp)) { Copy-Item -Recurse $Project $lp }
        if ($Doors -ne "" -and -not (Test-Path (Join-Path $lw "doors.bin"))) { Copy-Item $Doors (Join-Path $lw "doors.bin") }
        $argl = @("-ExecutionPolicy", "Bypass", "-File", $PSCommandPath, "-Work", "`"$Work`"", "-InstallSaves", "`"$InstallSaves`"", "-PortSaves", "`"$PortSaves`"",
            "-CompareExe", "`"$CompareExe`"", "-GameDir", "`"$GameDir`"", "-Ghidra", "`"$Ghidra`"", "-Jdk21", "`"$Jdk21`"", "-Project", "`"$lp`"", "-TimeoutMin", $TimeoutMin, "-Worker", "$k|$($letters[$k - 1])")
        $procs += Start-Process powershell -ArgumentList $argl -PassThru -WindowStyle Hidden -RedirectStandardOutput (Join-Path $lw "worker.out") -RedirectStandardError (Join-Path $lw "worker.err")
    }
    $procs | ForEach-Object { $_.WaitForExit() }
    if (Test-Path $results) { "rows: $((Get-Content $results | Measure-Object).Count) in $results" }
    exit 0
}

# ---- worker ----
$lane = $Worker
$lw = Join-Path $Work "lane$lane"
$env:OPENGOC_GAME_DIR = $GameDir
while ($true) {
    $m = New-Object System.Threading.Mutex($false, "week_sweep_queue")
    [void]$m.WaitOne()
    try {
        $n = [int](Get-Content $counter)
        $all = @(Get-Content $queue)
        if ($n -ge $all.Count) { $line = $null } else { $line = $all[$n]; ($n + 1) | Out-File -Encoding ascii $counter }
    } finally { $m.ReleaseMutex() }
    if ($null -eq $line) { break }
    $id, $cls, $kind, $gangs, $dir, $name = $line.Split("`t")
    $t0 = Get-Date
    $short = ($name -replace '[^A-Za-z0-9]', '').ToLower()
    $log = Join-Path $lw "${short}_$kind.out"
    $outBin = Join-Path $lw "${short}_$kind.bin"
    Remove-Item $log, $outBin -ErrorAction SilentlyContinue
    $argl = @("-ExecutionPolicy", "Bypass", "-File", (Join-Path $repo "tools\run_week_oracle.ps1"), "-Save", "`"$name`"", "-Kind", $kind, "-Work", $lw,
        "-GameDir", "`"$GameDir`"", "-Ghidra", $Ghidra, "-Jdk21", $Jdk21, "-Project", $Project, "-SaveDir", $dir, "-Gangs", $gangs)
    $p = Start-Process powershell -ArgumentList $argl -PassThru -WindowStyle Hidden -RedirectStandardOutput (Join-Path $lw "last.stdout") -RedirectStandardError (Join-Path $lw "last.stderr")
    $status = "ok"
    if (-not $p.WaitForExit($TimeoutMin * 60000)) {
        taskkill /T /F /PID $p.Id | Out-Null
        $status = "oracle failed: timeout (> $TimeoutMin min)"
    }
    $secs = [int]((Get-Date) - $t0).TotalSeconds
    $seed = ""
    if ($status -eq "ok") {
        $sel = if (Test-Path $log) { Select-String -Path $log -Pattern 'loader: true seed=(-?\d+)' } else { $null }
        if ($sel -and (Test-Path $outBin)) {
            $seed = "{0:x8}" -f ([uint32]([int64]$sel.Matches[0].Groups[1].Value -band 4294967295L))
        } else {
            $why = if (-not (Test-Path $log)) { "no log" } elseif (-not $sel) { "loader did not finish" } else { "no output save" }
            $status = "oracle failed: $why"
        }
    }
    if ($status -ne "ok") { Add-Row "$id`t$cls`t$kind`t$secs`t$status`t`t`t`t"; continue }
    $env:WF_SAVEDIR = $dir; $env:WF_SAVE = $name; $env:WF_SEED = $seed; $env:WF_KIND = $kind; $env:WF_FILE = $outBin; $env:WF_SHOW = "3"
    $cmp = & $CompareExe --ignored show --nocapture 2>&1 | Out-String
    $cmp | Out-File -Encoding ascii (Join-Path $lw "${short}_$kind.cmp")
    if ($cmp -match '(\d+) differences in (\d+) fields') {
        $d = $Matches[1]; $f = $Matches[2]
        $top = @(([regex]::Matches($cmp, '(?m)^\s+(\d+) (\S+)\s*$') | Select-Object -First 3) | ForEach-Object { "$($_.Groups[1].Value) $($_.Groups[2].Value)" }) -join " ; "
        Add-Row "$id`t$cls`t$kind`t$secs`tok`t$seed`t$d`t$f`t$top"
    } else {
        $why = ($cmp -split "`n" | Where-Object { $_ -match 'panicked|Error|error' } | Select-Object -First 1)
        Add-Row "$id`t$cls`t$kind`t$secs`tcompare failed: $why`t$seed`t`t`t"
    }
}
