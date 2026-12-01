# Main loop, program states, simulation tick

Status: **first draft** (the tick itself: **[tick.md](tick.md)**, per-class methods: [object_update.md](object_update.md)) from reading `0x69EDC0`, `0x729700`, `0x663EF0`, `0x672EF0`. Per-object update order and
the game-speed rule need confirmation (`TODO(verify)`).

## Windows message loop (`0x69EDC0`, WinMain body)
Single-instance check (the already-running box), disk-space check, the main window (full screen size,
style 0x82080000), then forever:

```
r = MsgWaitForMultipleObjects(1, &input_event, FALSE, 0, QS_ALLINPUT)
r == 0           -> 0x72CAB0 -> 0x765000: drain DirectInput keyboard buffer (16-byte items)
r == 1 (message) -> PeekMessage/Translate/Dispatch all pending messages (WM_QUIT ends the program)
timeout          -> (if 0x7C0008) 0x7653F0; then 0x729700 = one "frame" of the program state machine
```

The program never sleeps: the frame function runs as fast as the machine allows; simulation pacing comes from
`GetTickCount` (below).

**Sim thread (run 49 g, code-read).** `App_start_game` 0x72BA90 starts a thread (`_beginthreadex`, 0x729D90, handle
`0x7C0050`, run flag `0x7C004C`) when `0x7C0060` is set, which 0x72CBA0 does unconditionally (`SetThreadPriority`
2 when `0x7C005C`); `App_restore` 0x72D4E0 restarts it. So in normal play state 10 below does **not** tick (it ticks
only while `0x7C0050 == 0`); the thread loops 0x729DD0 under the UI critical section 0x8FCD18:
- game speed `+0x16D8` == 10 and `+0x14E4` == 0 and no end of week `+0x16E8`: `Net_frame_update` + `Game_tick`
  **back to back until 400 ms of `GetTickCount` have passed**, then `Sleep(5)` ("full speed": as many ticks as the
  machine manages, the screen updated only between the bursts);
- otherwise one `Net_frame_update` + `Game_tick`, then `Sleep` until 30 ms after the tick started (about 33 ticks/s).
The port (crates/game/src/main.rs window loop) does the same per frame: at speed 10 ticks for 400 ms, render,
sleep 5 ms; below 10 one tick per 30 ms.

## Program state machine (`0x729700`, state in global `0x7C0054`)

| State | Action |
|------:|--------|
| 0 | init, set 640×480 (`0x5CE370`), → 2 |
| 1 | `0x72A5E0` |
| 2 | create the DirectDraw display 640×480 (`0x5CDE70`); failure → message "Unable to start game…" → 13 |
| 3 | create the video player (0x301C-byte object), play the opening video → 4 (or 5) |
| 4 | until the video ends; then `Video\Cut\Intro.smk` once (flag `0x7C0098`) → 5 |
| 5 | free the video player, `0x5D0A80` → 6 |
| 6 | `0x72AC00` (front-end menus) |
| 7 | `0x63BD00` (a menu screen); result 1/5 → 13 (5 also launches Mplaynow), 2/3/4/6 → 8 |
| 8 | `0x72ADD0` |
| 9 | `0x72BA90`; 0 → `0x7C007C = 4`, → 6 |
| 10 | **in game**: if `0x7C0044 == 0` → `0x673370`; else every **30 ms** of `GetTickCount` time (`next = now + 30`, global `0x902700`) and only while `0x7C0050 == 0` (no sim thread, see above): `0x672EA0` then **`0x663EF0` (simulation tick)**; then always `0x729CB0` (draw). If game object `+0x16D0` is set → 11. |
| 11 | `0x72C570` (end of game) |
| 12 | play a cut-scene video (`0x7C0078`), then → 6 or 13 |
| 13 | close the window; optionally `WinExec("Mplaynow.exe")` |

## Simulation tick (`0x663EF0`, `this` = game object, global pointer `0x7C0024`)

```
if game+0x14E4 == 0 and game+0x16E8 == 0:
    (multiplayer housekeeping when 0x7C0020 and game+0x16D8 > 4)
    if TickGate(game) (0x672EF0):
        if game+0x504 == 0:                       # the byte tick counter wrapped: every 256 ticks
            g_tick_counter (0x90286C) += 1
            g_last_random (0x902710) = rand()     # one RNG draw per 256 ticks
        clamp 0x80CBA4 to 0..0x548
        4 x 0x6D7AD0, 0x56CD30, 0x4F3C80
        for each object list L in game (+0x21C, +0x23C, +0x25C, ... +0x84, +0xA4, +0xC4, +0x164, +0x184):
            for each object o in L: o->vtable[0x38]()      # update; the list may be modified while iterating
        then the per-subsystem updates: decoded and named in tick.md (fast half every tick: vehicles;
        slow half every second tick: effects, people, hoods, gangs, police, FBI; then the clock)
```

`TickGate` (`0x672EF0`, `this` = the players object 0x7C0014, not the game): returns 1 when not networked (`+0x170 == 0`). Networked: lock-step bookkeeping —
every 256 frames it stores `rand_peek()` in `+0x2C0` and compares it with the other player's value `+0x2C8`
(**desync detection via the RNG**; mismatch → state 9 / error). `+0x20` (players object) is a frame-skip divider of
networked games only (counter global `0x7B9F08`); single player never reaches it.

## What this means for the Rust version
- The simulation advances in discrete ticks; one tick per 30 ms of real time (≈33 per second) at speeds 1, 2, 4
  and 8, as many as fit in 400-ms bursts at speed 10 (sim thread above); the speed byte `+0x16D8` scales the step
  sizes (clock += 30 × speed, animation and movement counters += speed), see tick.md. The clock panel offers
  {1, 2, 4, 8, 10} (crates/game/src/clock.rs).
- Every 256th tick (byte counter `+0x504` = 0) draws one random number before the object updates.
- Object update order = list order (lists are linked lists in the game object; order in the save = order of
  insertion), so the Rust `sim` must keep the same list order.

## Game clock

Status: read from `Game_tick` (`0x663EF0`, tail at `0x664CF5`), `0x5C3BC0`, `0x5C3C50`, the loaders.

| Field (game object) | Meaning |
|---------------------|---------|
| `+0x86E4` | week length = **720 000** (set by the constructor/loaders/new city) |
| `+0x86E8` | hour length = **12 000** → a week is 60 game hours (5 days × 12 h; the clock shows MON–FRI) |
| `+0x16DC` | game time (same unit; starts at `GetTickCount()` when a week is set up) |
| `+0x944`  | game time at the start of the current week |
| `+0x16D8` | game speed (byte) |
| `+0x504`  | tick counter (byte, wraps; also gates the per-tick `rand()` in `Game_tick`) |
| `+0x16E8` | end-of-week flag |
| `+0x120C` | `0xFFFFFFFF / week_length` — scale for the clock display (`0x5C3BC0` returns the remaining week × this) |
| global `0x7C4754` | `hour_length / 24` = 500 |
| global `0x7C4750` | `week_length / (500 × 60)` = 24 (used as an array length, e.g. by type 0x1F) |

Per simulation tick, at the end of `Game_tick`:
```
if time > week_start and time - week_start >= week_length - 60: end_of_week = 1
time += speed * 30
tick_byte += 1
```
So at speed 1 a week lasts 720 000 / 30 = 24 000 ticks = 12 minutes of real time (30 ms per tick).
`0x5C3C50` starts a week: `week_start = time = GetTickCount()`. `0x5C3BC0` clamps the time to the end of the week
and, when the end-of-week flag is set, runs the end-of-week processing (`0x62ECF0`, `0x62ED80`, `0x65FA00`) —
`TODO(verify)` and decode the weekly turn. Both time fields are saved (chunk 2), so absolute values persist.
