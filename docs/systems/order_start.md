# Starting the plans (0x48FF60 chain)

Rust: `sim::order_run::start_week` (`crates/sim/src/order_run.rs`), tests `crates/sim/tests/order_run_week.rs`.
`start_plans` (older shortcut: lieutenant leads one group) is kept for callers that expect that.

Chain (code-read, ported where marked): `Gang_ai` / week start -> **0x48FF60** (plans `+0x200` -> `+0x258`, schedule,
people) -> **Lieutenant_reschedule 0x496310** (ported: `reschedule`) -> **form_squad 0x495C00** (ported: leader =
best rank 0x1F > 0x1C > 0x1D, a hood is made a gangster 0x1C, followers in `+0x114` with `+0xBC`; the leader's
`+0x64` bit 19 is not written there: `Civilian_ctor` 0x5D1D20 sets it for every person, run 49 d7) -> **take_plan_order 0x4C8BB0** (ported: `take_plan_order`, per-type head changes, types 4, 10, 11, 22,
32+ are not taken, type 5 applied at once by 0x4C9820, not ported) -> leader's queue `+0x88`.

What 0x48FF60 does (Rust: `plans::check_layout` + `start_week_with`): the plan check 0x4917D0 is the dry run of the
same schedule (`plans::Layout`: whole-week plans, preferred-person groups, the four lists, the slots). Real run:
1. person groups: preferred person leads (+ max men - 1 squad hoods);
2. whole-week plans: own squad of `men` hoods (the lieutenant leads when the squad is too small);
3. the rest: schedule slots (one per remaining hood, the lieutenant last), `reschedule` starts hour 0.

`reschedule`: slots with the same current plan (first non-empty hour) and state 0 / 2 form a group. No plan: members
away from the HQ tile get **return to base** (16), state 3. State 0 and fewer people than `men`: **gathering** goto
(flags 0x80A0, state 1). Enough people: the plan's order to the leader, state 3, plan `+0x54` = 1 (state 2: his
current order is dropped first).

Week copies `+0x258` ported (`plans::world::make_week_copies`, order_chain.md "plancopies").
TODO(verify): 0x49B540 person choice (skill score, `g_order_fight_table`; here squad order); the sort 0x4A1FB0 of the copies;
0x494410 / 0x49C530; 0x494D50 cleanup at the start of reschedule; group position objects `+0x14`; 0x5674D0 gathering
place; `Lieutenant_order_done` 0x495770 (tick stub: slots never go back to state 0, so only the first group of each
slot runs until it is ported) and the `+0x179` reschedule call in `Hood1F_tick`; form_squad turning a member 0x1C into
a hood; no EmuCall golden for take_plan_order / reschedule / form_squad (code-read only).
