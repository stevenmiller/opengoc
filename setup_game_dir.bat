@echo off
rem Select the game executable (writes opengoc.toml here; nothing is copied).
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0tools\setup_game_dir.ps1" -Out "%~dp0opengoc.toml"
pause
