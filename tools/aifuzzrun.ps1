# SPDX-License-Identifier: GPL-3.0-or-later
# Run 36 E: runs every case of <Dir>/cases.txt that has no .gold in the emulator (one JVM at a time, waits while >= 3
# java/cargo run), writes <case>.out / <case>.gold.
#   powershell -ExecutionPolicy Bypass -File tools\aifuzzrun.ps1 <Dir> <frozen scripts dir> [-Proj N] [-Max n]
# Dir has cases.txt + the specs (run35_aifuzz write_specs); create <Dir>\STOP to stop after the current case.
param([string]$Dir, [string]$Frozen, [int]$Proj = 10, [int]$Max = 1000)
$root = Split-Path -Parent $PSScriptRoot
$map = @{ w25='Saved Games_Week 25.011'; sds='Saved Games_sds.02'; sad='Saved Games_sadasd.01'; w25p2='r35l2_w4_Week 25.011'; sdsp2='r35l2_w4_sds.02'; sadp2='r35l2_w4_sadasd.01'; w25p3='r35l2_w5_Week 25.011' }
Set-Location $root
$n = 0
foreach ($l in Get-Content "$Dir\cases.txt") {
  if (-not $l.Trim()) { continue }
  $t = $l -split '\s+'; $name = $t[0]; $b = $t[1]
  if (Test-Path "$Dir\$name.gold") { continue }
  if ($n -ge $Max) { break }
  if (Test-Path "$Dir\STOP") { break }
  while ($true) { $c = @(Get-Process java, cargo -ErrorAction SilentlyContinue).Count; if ($c -lt 3) { break }; Start-Sleep 60 }
  $played = if ($b -like '*p?') { 'played' } else { '' }
  $aa = (& python -I tools\aifuzzcase.py args $played).Trim()
  $bin = "re\extract\state\$($map[$b]).bin"
  $argl = @('-Proj', "$Proj", '-Out', "$Dir\$name.out", '-ScriptDir', $Frozen, 're\original', $bin, "$Dir\$name.spec", 'Yre\notes\doors_r20.bin', 'trig', 'pc53', 'fastscale') + ($aa -split ' ')
  $sw = [Diagnostics.Stopwatch]::StartNew()
  & powershell -NoProfile -ExecutionPolicy Bypass -File tools\emustream.ps1 @argl
  & python -I tools\aifuzzcase.py golden "$Dir\$name.out" | Out-File "$Dir\$name.gold" -Encoding ascii
  "$name done $([int]$sw.Elapsed.TotalSeconds)s" | Add-Content "$Dir\progress.log"
  $n++
}
"finished" | Add-Content "$Dir\progress.log"
