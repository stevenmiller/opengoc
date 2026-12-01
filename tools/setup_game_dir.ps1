# SPDX-License-Identifier: GPL-3.0-or-later
# Select the player's game executable and write its explicit path to opengoc.toml.
# Nothing is copied or changed in the selected installation. Run setup_game_dir.bat to use the picker.
param([string]$GameExe = "", [string]$Out = "")

$ErrorActionPreference = 'Stop'
if (-not $Out) { $Out = Join-Path (Split-Path -Parent $PSScriptRoot) "opengoc.toml" }
if (-not $GameExe) {
    Add-Type -AssemblyName System.Windows.Forms
    $dialog = New-Object System.Windows.Forms.OpenFileDialog
    $dialog.Title = "Select the game executable"
    $dialog.Filter = "Executable files (*.exe)|*.exe|All files (*.*)|*.*"
    $dialog.CheckFileExists = $true
    $dialog.Multiselect = $false
    if ($dialog.ShowDialog() -ne [System.Windows.Forms.DialogResult]::OK) { exit 1 }
    $GameExe = $dialog.FileName
}
if (-not (Test-Path -LiteralPath $GameExe -PathType Leaf)) {
    Write-Host "Selected executable not found: $GameExe" -ForegroundColor Red
    exit 1
}
$GameExe = [System.IO.Path]::GetFullPath($GameExe)
$escaped = $GameExe -replace '\\', '/'
$lines = @()
if (Test-Path -LiteralPath $Out) { $lines = Get-Content -LiteralPath $Out | Where-Object { $_ -notmatch '^\s*game_exe\s*=' } }
$lines = @('game_exe = "' + $escaped + '"') + $lines
Set-Content -LiteralPath $Out -Value $lines -Encoding ASCII
Write-Host "Selected executable recorded in $Out" -ForegroundColor Green
Write-Host "The program validates the selected file when it starts."
