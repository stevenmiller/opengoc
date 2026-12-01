# SPDX-License-Identifier: GPL-3.0-or-later
# Golden cases of Sound_play_kind 0x6ABCA0 (docs/systems/tick_stubs.md, crates/sim/src/tick/sounds.rs).
# A fake g_sound at 0x20000000 (+0x27DC = 1 initialised, +0x27C8 = sample table at 0x20100000 with loudness
# 3000 + s, max distance 0x1000 + s, full distance 0x800 + s for sample s), the CRT rand 0x76B160 stubbed to a
# constant r; Sound_queue_at 0x6AB6B0 runs for real and the queued request (+0x2784 head) is read back.
#   tools\soundkindcases.ps1 [-Proj 11] > crates\sim\tests\sound_kind_golden.txt
# Output: kind r x y | priority sample delay loudness max full   ("none" when nothing was queued)
param([int]$Proj = 11)
$root = Split-Path -Parent $PSScriptRoot
$game = Join-Path $root "re\original"
$tmp = Join-Path $env:TEMP "soundkind.tsv"
$w = @("W200027dc:1:4", "W200027c8:20100000:4")
foreach ($s in 0x2D, 0x30, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x40, 0x43, 0x44) {
    $b = 0x20100000 + $s * 0x24
    $w += ("W{0:x}:{1:x}:4" -f ($b + 0x10), (3000 + $s))
    $w += ("W{0:x}:{1:x}:4" -f ($b + 0x14), (0x1000 + $s))
    $w += ("W{0:x}:{1:x}:4" -f ($b + 0x18), (0x800 + $s))
}
$r = @("R20002784:4", "R[20002784]+20:1", "R[20002784]+22:2", "R[20002784]+24:4", "R[20002784]+28:2", "R[20002784]+2c:4", "R[20002784]+30:4", "R[20002784]+18:4", "R[20002784]+1c:4")
$cases = @(@(1, 0), @(1, 1), @(2, 0), @(2, 1), @(3, 0), @(3, 1), @(3, 2), @(3, 3), @(5, 0), @(5, 1), @(6, 0), @(0, 0), @(7, 0), @(9, 1))
foreach ($k in 0..7) { $cases += , @(4, $k) }
$i = 0
foreach ($c in $cases) {
    $kind = $c[0]; $rv = $c[1]
    $x = 0x60 * (3 + $i) + 5; $y = 0x60 * (40 - $i) - 7
    $out = & (Join-Path $root "tools\ghidra.ps1") -Proj $Proj EmuCall.java 6abca0 $game $tmp "@20000000" ("i:{0:x}" -f $x) ("i:{0:x}" -f $y) ("i:{0:x}" -f $kind) ("76b160:0:{0:x}" -f $rv) @w @r
    $v = @{}
    foreach ($l in $out) { if ("$l" -match "^R (\S+) = (\S+)") { $v[$Matches[1]] = $Matches[2] } }
    if ($v["20002784"] -eq "0" -or -not $v.ContainsKey("20002784")) {
        "$kind $rv $x $y | none"
    } else {
        "$kind $rv $($v['[20002784]+18']) $($v['[20002784]+1c']) | $($v['[20002784]+20']) $($v['[20002784]+22']) $($v['[20002784]+24']) $($v['[20002784]+28']) $($v['[20002784]+2c']) $($v['[20002784]+30'])"
    }
    $i++
}
