# `Graphics/VehicleScript.vs` — vehicle manoeuvre scripts

Status: **structure verified** (loader `0x6A5150` emulated with EmuCall; `formats::vehscript` consumes all 2003
bytes). The script header and name are read and dropped by 0x6A4AC0 (only the steps are kept, game `+0x2590`);
step fields: `sim::tick::vehicle_move` (heading change, length, items).

```
u16 n                                         14
n x Script {                                  0x6A4AC0
    u32 w0, w1; u8 b0, b1; u32 words[11]; u8 bytes[5]
    u16 steps
    char name[50]                             TURN_RIGHT_SLOW, TURN_LEFT_SLOW, PARK, PULL_OUT, U_TURN,
                                              DRIVE_AROUND, SKID_RIGHT_1, SKID_LEFT_1, PULL_IN_2, PULL_OUT_2,
                                              CHANGE_TO_LEFT_LANE, CHANGE_TO_RIGHT_LANE, PULL_OUT_FROM_PARKED,
                                              PULL_IN_FROM_PARKED
    steps x Step {                            0x6A4620
        u16 k; u8 a; u16 b
        k x { u8; u8; u16 }
    }
}
```
