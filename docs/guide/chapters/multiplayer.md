# Multiplayer

OpenGOC's two-player mode is an early preview. Both computers simulate the city. Use matching builds, data, asset modes and fix switches. Each player needs local files.

## Meet in the lobby

Start on a private LAN with someone you trust. The host selects Multiplayer, sets this PC's address and hosts a game. The other player enters the host address and current join code, or finds the host in the LAN list. Hosting defaults to TCP 38421 and LAN discovery uses UDP on that port. If the identity check fails, stop and verify the connection.

Compare Rules and fixes. Game Rules come from the host for this game only. A switch mismatch blocks joining. A scenario mismatch prevents readiness. Choose matching local copies or generate a city together.


> Source: player multiplayer, lobby and rules.

## Share the week

Plan simultaneously. The host accepts the first conflicting request. Both players must finish planning before street play. Orders arrive at the next common step. Pause affects both players and the person who paused resumes. Speed is shared unless restricted to the host. Each player sees their own reports and must confirm the week box.

A win ends the game for both. A knocked-out player can watch and the computer takes over next week. Going straight is a personal exit here. A disconnect pauses play.


> Source: player multiplayer, weekly play and endings.

## Resume

The host keeps the last six checkpoints per game, separate from ordinary saves. A checkpoint is made at week start. Manual host saving uses the last agreed state. Choose Resume saved game on the host and rejoin from the original second PC with a fresh code. The two copies check agreement before continuing.


> Source: player multiplayer, saving and resuming.
