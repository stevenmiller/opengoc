# Hit effects `Order_hit_effects` 0x4DE430

`(ECX = the acting gangster, amount, target)`; called by the attack acts (bomb 100, smash 0x32, torch 400 on the
tile's controller), the fight acts (assault / kill 100 / 200) and the plan walk (orders 0x18 / 0x1A, 50).
Rust: `sim::tick::order_business::hit_effects` (disassembly read, run 24 C). `me` = the gangster's gang byte
`+0x84 & 0x1F`; nothing changes an attitude for `me` > 3. `k10 = amount × 10 / 100 + 100`,
`k20 = amount × 0x14 / 100 + 100`. vt `+0x68` = `Actor_set_hostility` 0x5A2C50 (low byte, no clamp) for every
person class, the gang boss 0x1E `Gang_set_hostility` 0x6DF6C0 (at least 0x6A); vt `+0x6C` = `Actor_hostility_add`
0x5A2B10 for every class (i16, clamped 0..255). Checked with `VtSlot` on the vtables of classes 0x0F..0x24.

## 1. The target (class byte `+0x0A`; no target = 0x0F)

| Class | Effect |
|-------|--------|
| 0x0F | fear += `amount × 0x30 / 100` (`Actor_change_fear` 0x5A2BB0) |
| 0x10 | witness (`+0x64` bit 16): off his crime event (police 0x579470, else FBI 0x4F8620; 0x723BB0), fear += `amount × 32 / 100`; else fear = fear × k10 / 100 |
| 0x11, 0x12, 0x15, 0x16, 0x18, 0x19, 0x20, 0x21, 0x23 | fear = fear × k10 / 100 (`Actor_set_gang_attr2` 0x5A42E0, clamped) |
| 0x13, 0x14, 0x22 | hostility = hostility × k20 / 100 (vt `+0x68`) |
| 0x1A, 0x1B | no gang (`+0x84 & 0x1F` = 0xF): the fear as above; else hostility × k10 / 100 |
| 0x1C..0x1F | hostility = hostility × k10 / 100 (vt `+0x68`) |
| other | nothing (the function returns) |

## 2. Who else hears of it (vt `+0x6C`, `(amount << n) / 100`)

Mayor = game `+0x2A4`, police = `+0x29C`, FBI = `+0x2A0` (each its civilian part `+0x48`). Police force =
iterator 0x573BA0 / 0x573CA0 / 0x573EC0 (detectives `+0x118..+0x198` each with squad `+0x98`, then the pool
`+0x1B8`); FBI force = 0x4F7A80 / 0x4F7AE0 / 0x4F7B80 (leaders `+0xB8` each with squad `+0x9C`, then agents `+0xD8`).
Judges = game list `+0xE4` (type 0x15), attorneys = `+0x104` (type 0x16).

| Class | Effect |
|-------|--------|
| 0x0F, 0x10, 0x1A..0x1F (with a target) | every g with byte `+0x6A + g` of the target's block set: mayor and police += n 2; then the inner 3 × 3 tiles of the blocks within 2 (order flag bit 2) or 5 blocks: a business (vt `+0x20` kind 1..10) whose controller (vt `+0xA8`) is class 0x0F: fear += `amount × 0x30 / 100` (our business, vt `+0xB0` = `+0x74`) or `amount × 8 / 100`, then 0x5A2AE0 (that block's `+0x6A` bytes, n 3) |
| 0x11, 0x12 | mayor n 3; with a police: police n 4, police force n 3 |
| 0x13, 0x14 | mayor n 3; with an FBI: FBI n 4, FBI force n 3 |
| 0x15 | mayor, police, FBI n 4; judges but the target n 5; attorneys n 4 |
| 0x16 | mayor, police, FBI n 4; judges n 4; attorneys but the target n 5 |
| 0x18 | mayor n 6, police n 6, FBI n 5; judges, attorneys n 5; class-0x18 residents (game `+0x04`) but the target n 6; every type 0x23 (`+0x44`) and its members `+0x7C` n 4 |
| 0x19, 0x23 | every type 0x23 and its members, the target excepted, n 6 |
| 0x20 | with a police: police n 6, police force n 3; with an FBI: FBI n 6, FBI force n 3; judges, attorneys n 5 |
| 0x21 | mayor n 6, FBI n 6, police force n 3 (no police test), judges, attorneys n 4 |
| 0x22 | mayor n 6, FBI n 6, FBI force n 3, judges, attorneys n 4 |

The block hostility overlay `Block_hostility` 0x555C10 that 0x5A2C50 / 0x5A2B10 refresh on a class-0x0F actor is
not kept by the World.

## Verified

- `a simulator test` (36 cases: controllers 0x0F / 0x1C / 0x1E, amounts 100 / 0x32 /
  400) now compares the controller's hostility too: 0 differences.
- `a simulator test`: 0x4DE430 called directly in the emulator, one target per class found
  in save A x 2 gangsters x amounts 100 / 400 x order flag 0 / 4 (136 cases, 5440 reads of hostility and
  fear): 0 differences. No class-0x10 witness in that save, so that branch is unchecked.
