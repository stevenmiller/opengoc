# Weekly turn

Status: **outline only**. Entry: `0x5C3BC0` (clock) sees the end-of-week flag (`game+0x16E8`) and calls
`0x62ECF0`, `0x62ED80`, then **`Week_end` 0x65FA00** (3692 bytes). It increments the week counter (`game+0x2594`),
writes `"WEEK %d"` to EventLog.txt (when `0x7C008C` is set), normalises a per-block value (`block+0x76` → `+0x74`
scaled to 0..255 by the maximum), clears per-week lists and then calls the functions below in this order (first
call site order in the pseudo-C; some are conditional or in loops). Each is a subsystem to decode
(`docs/systems/<name>.md`).

| Function | Size | Name (the name table) | Comment / first string |
|----------|-----:|---------------------|------------------------|
| `0x6ABA70` | 243 |  |  |
| `0x46AAD0` | 39 |  |  |
| `0x74E470` | 90 |  |  |
| `0x6635D0` | 1069 |  |  |
| `0x482450` | 599 |  |  |
| `0x62CC00` | 2753 |  |  |
| `0x62EBD0` | 15 |  |  |
| `0x4A6010` | 74 |  |  |
| `0x62ECF0` | 6 |  |  |
| `0x753150` | 97 |  |  |
| `0x51CE40` | 74 |  |  |
| `0x4A1740` | 289 |  |  |
| `0x46EE80` | 495 |  |  |
| `0x5511A0` | 1074 |  |  |
| `0x6654C0` | 402 |  |  |
| `0x46C4B0` | 18 |  |  |
| `0x6D1410` | 8941 |  |  |
| `0x6E0890` | 2126 |  |  |
| `0x557A40` | 171 |  |  |
| `0x660B70` | 739 |  |  |
| `0x663080` | 792 |  |  |
| `0x4BD310` | 1109 |  |  |
| `0x484CF0` | 783 |  |  |
| `0x6CFB30` | 6298 |  |  |
| `0x4F5860` | 627 |  | EventLog.txt |
| `0x669390` | 1013 |  |  |
| `0x624550` | 758 |  |  |
| `0x47F150` | 143 |  |  |
| `0x41E260` | 4458 |  |  |
| `0x663A00` | 1150 |  |  |
| `0x5D1D20` | 205 | Civilian_ctor | type 0x10 0x70 bytes |
| `0x434660` | 553 |  |  |
| `0x6633F0` | 137 |  |  |
| `0x661160` | 6765 |  |  |
| `0x6608E0` | 617 |  |  |
| `0x5C4C20` | 508 |  |  |
| `0x43B370` | 1385 |  |  |
| `0x666F40` | 2829 |  |  |
| `0x667DA0` | 1271 |  | Data\Hall Of Fame.dat |
