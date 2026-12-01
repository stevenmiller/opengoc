# Business weekly income and costs

Status: **decoded and verified**. Rust: `sim::business_week`. No random numbers anywhere; all arithmetic is
integer (64-bit `__allmul` / `__alldiv` products, then truncated to `i16`; C divisions round toward zero).

Called from `Block_week` 0x5511A0 ([city_week.md](city_week.md)) with the block's land value byte `L` (`+0x68`):
legal businesses (kinds 3/9) through their virtual `+0x10C` = `LegalBusiness_week` 0x626DC0, illegal ones (kind 2)
through `Illegal_business_week` 0x6EC580, which calls 0x6ED5C0(L, 0) and 0x6ED7A0(L).

Tile virtuals (same for vtables 0x780AC0 and 0x781600): `+0xA8` controller `+0x2C`, `+0xB0` owner `+0x30`,
`+0xB8`/`+0xBC` countdown byte `+0x34`, `+0xC8` state `+0x38 & 7`, `+0x88` flag word `+0x38 >> 3`, `+0xD8(x)`
(0x5274F0) bit 4 of `+0x28` = (kind == 1 ? 1 : x).

Game tables: `+0x9E0` legal economics records (0x84 bytes, type `t`), `+0x9F0` income table and `+0x9E8` cost table
(each: pointer per land band `L >> 4` to an `i16` row), `+0x9FC` length and `+0xA00` pointer of a byte percent
table, `u8 +0xA04` global income percent, `+0xA2C` the 15 inline illegal records (0x84 bytes) and the illegal
profit table (`+0xA2C+0x7BC` rows, `+0x7C4` i32 cells).

**active** (both income functions) = state 0, controller non-null, flags `& 0xE0 == 0`, and the controller is not a
gang (type 0x1E) itself; when not active the income is 0 unless the `force` argument is set (weekly calls pass 0).

**percent(share)**: `v = share; if v != 0 { v -= 1 }; v = min(v, len - 1); table[v]` (`percent_of`).

## `LegalBusiness_week` 0x626DC0 (`this` = kind 3/9 tile, arg L)

```
if type +0x44 == 0x96: return 1
if countdown +0x34 != 0: countdown -= 1; return 0
LegalBusiness_income(L, 0); LegalBusiness_costs(L)
+0x51 = 1; p = i16 +0x5C - +0x5E -> +0x56, +0x58
ctrl hood (0x1C):  hood +0x134 += p
ctrl gang (0x1E):  gang +0x4F0 += p (legal income), cash +0x514 += p
else (none/other): bank i32 +0x48 += p; trend +0x50: -1 on a loss (if > 0), +1 on a gain (if < 15)
                   if bank < 0: countdown = 8; virtual +0xD8(1); bank = 0; return 1   (closed 8 weeks)
+0x5A += 1 (i16 weeks); return 1
```

## `LegalBusiness_income` 0x627A20 (L, force) -> i16 `+0x5C`

Record `r` = (game `+0x9E0`)[t].
```
if !active and !force: +0x5C = 0; return
m = hood ? (hood+0xAF + hood+0xB5) * 20 / 126 + 80 : 100
v = (i16)( u8 +0x4C * m * i32 r+0x58 * income[L>>4][r+0x34] / (i32 r+0x64 * 10000) )   (64-bit)
v += u8 r+0x44
if !force:
    q = v / 30; if u16 +0x68 > q: v += 10 q, +0x68 -= q  else: v += 10 * +0x68, +0x68 = 0
    q = v / 6;  if u16 +0x66 > q: v += 2 q,  +0x66 -= q  else: v += 2 * +0x66,  +0x66 = 0
v = u8 game+0xA04 * v / 100
```
So `+0x68` / `+0x66` are stocks that boost the income (10× a thirtieth, 2× a sixth) until used up.

## `LegalBusiness_costs` 0x627C50 (L) -> i16 `+0x5E`

```
if no controller and no owner: 0
pct = ctrl is hood/gang ? percent(i16 r+0x70 + 2 * (ctrl+0x84 & 0x1F)) : 100
(cost[L>>4][r+0x45] + (state == 0 ? u8 r+0x42 : 0)) * pct / 100
```

## `IllegalBusiness_income` 0x6ED5C0 (L, force) -> i16 `+0x64`

Type `t` = `+0x54`, inline record `R` = game `+0xA2C + 0x84 t`.
```
if !active and !force: +0x64 = 0; return 0
profit = IllegalProfit_lookup(t)            (0x4FB880, this = game+0xA2C:
                                             cells[u8 R+0x42 * rows + min(i32 R+0x6C >> 6, rows - 1)])
hood: m = (af + b5) * 50 / 126 + 80, bonus = i16 hood+0x7E;  otherwise m = 100, bonus = 0
v = (i16)( u8 +0x5C * m * profit * income[L>>4][R+0x41] / 1000000 )     (64-bit)
v = u8 game+0xA04 * v / 100 + u8 R+0x4C
if t not in {2, 8, 10}: v += bonus
if t == 12: if u16 +0x68 > v: +0x68 -= v else: v = +0x68, +0x68 = 0
            +0x46 = v - +0x66
```

## `IllegalBusiness_costs` 0x6ED7A0 (L) -> i16 `+0x66`

```
if no controller and no owner: 0
pct = ctrl hood or gang ? percent(i16 (game+0x9E0) + 0x70 + 0x84 t + 2 g) : 100
      (g = +0xF8 of the gang: the controller itself, or a hood's gang +0x74)
(cost[L>>4][R+0x4D] + (state == 0 ? u8 R+0x49 : 0)) * pct / 100
```
Quirk: with an owner but no controller the original reads the type byte of a null controller (crash); the Rust
returns the 100 % costs there. Note it indexes the *legal* record array with the illegal type.

## Verification

EmuCall oracle (`-Proj 4`), `this` = a fabricated tile at 0x20000000 with the real vtable, game at 0x20100000
(`W7c0024`), records/tables/hood/gang at 0x2020_0000..0x2070_0000 (`@20000000` must be quoted in PowerShell).
Six 0x626DC0 runs (hood, bankrupt bank path, gang, stocks partly used, countdown, other controller) and seven
0x6ED5C0 / 0x6ED7A0 runs (type 12 stock cap, type 3, forced gang, unforced gang, three cost percent cases) gave
exactly the values in `sim::business_week` tests `golden_legal_week` and `golden_illegal` (e.g. income 18077,
costs 183, hood `+0x134` 1000 → 18894; bankrupt: `+0x34` = 8, `+0x28` = 0x10, `+0x50` 5 → 4).

`TODO(verify)`: meanings of `+0x4C`/`+0x5C` (size?), `+0x68`/`+0x66` stocks, the record fields' names in the
economics file, type 0x96.
