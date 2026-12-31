# Orders

Read down the list to find who can do a job. Then check where it can stall. **A successful plan check only reserves resources.** A shooter can still reach the street without a gun.

## All order kinds

<!-- reference -->


> Source: player order-skills, orders::OrderType and tick::order_steps.

## How a job advances

The planner budgets people, hours, money, cars and travel. For Ambush and Kill it compares available non-bomb weapons with manpower. Bomb checks bombs already committed. At assignment, the lieutenant considers the toughest work in a slot. Commercial jobs favour Business and Organisation, pressure favours Intimidation, fighting draws on seven skills. Intelligence contributes to selection. A shared draw affects the pick and the first strictly highest score wins.

On later ticks the leader can choose a destination, issue a walk or drive goal, wait for the squad, check the street, line up, enter, work and report. Each job uses only the stages it needs. A movement goal can take many ticks. Priority can bypass the rival check and relax the numbers test. A separate officer check looks for visible officers within 10 tiles outside the target squad.


<details><summary>When does the team use a car?</summary><p>The normal travel test needs an assigned car with a known position. Measure each axis separately. Far means more than 1,800 position units (18¾ tiles) away on either axis. Drive when the car is far from the destination, except when the destination is a building close to the leader. Otherwise drive only if the leader and destination have different nonzero map sides. Patrol has a separate rule.</p></details>

> Source: plans::check, lt_week_start::pick_hood, patrol::point::drives, order_steps::walk_to_target, order_steps3::officers_near and order_fight::outnumber_calc.

## Movement and buildings

- **0, 13, 16.** Wait for readiness, find the approach, move and test arrival. Lie low can finish quietly without a usable approach. Return must reach base.
- **1, 14, 23, 30.** Guard lines up and holds for a 12,000 tick stop goal on site. Patrol and Ambush pick random points in the area. Patrol uses an assigned car. Ambush uses the usual distance check. A temporary wait can put the active job back in the queue. Whether it restarts depends on the job and phase.
- **2 and 9.** Approach, gather, check rivals. Setup also checks vacancy. Management marks the manager before the countdown, setup at completion. Each working tick subtracts speed while the timer is positive. On the next check at zero or below, the manager stays put.
- **5, 6, 8.** A rate change takes effect without travel. Buying checks entry and control, then charges at settlement. Donation lines up, enters and counts down from 166 in the documented rules. Completion adds a report entry. The newspaper only tallies it.
- **12 and 15.** Explore tests sites for hidden connections. Area recruitment enters, processes candidates, runs the visit timer, clears that site and searches again. The documented timer resets to 166. See [recruiting](hoods.md).
- **21 and 31.** A raid takes time inside, then assigns [cash and cargo](protection.md). Export finds a dock vehicle, makes the trip and checks unloading.


> Source: order_steps, order_steps2, order_steps3, order_steps4, order_run and order_explore.

## People and violence

- **7, 17–19.** Collection reads the account. Demands, threats and offers compare different ratings on arrival. See [the three resistance checks](protection.md).
- **20, 24, 26, 29.** Search can pit Intelligence plus a draw against Stealth. Once located, a street target can bring numbers and recognition into play. In an unarmed kidnapping each side adds a draw to its total Fists. Captives can be made to stand still. A gunless Kill becomes Assault in pursuit. Tail switches between foot and vehicle goals and can face another check at a club.
- **25, 27, 28.** Indoor attacks check the approach for officers before entry and count down inside. Outside, nearby police can cause a 166 tick stop. With a clear approach the attacker faces the site and pauses for 32 ticks before the next stage. See [defence and damage](combat.md).


A shopkeeper bribe normally takes effect after entry in phase 3. A summoned resident can take the offer at the meeting marker in phase 1. A named intimidation target faces the check at the start of the work timer. An area intimidation visit runs down the timer first, acts on the shopkeeper, then returns to site selection.

> Source: order_business::bribe_step and intimidate_step, order_steps3::attack_step, order_steps4::kidnap_step, order_fight and tail.

## Staff and special cases

Audit (36) requires an eligible workplace, travel and a work timer. Evasion (37) toggles a [weekly calculation](week.md). Police employment (38) searches an area. Official bribery (41) travels to a named meeting. [The lawyer](politics.md) changes candidacy or clean status for 39, 40, 42 and 43.

Kinds 3 and 4 are internal goals. Separate actions for 10, 11 and 22 and full staff timing for 32–35 are **not yet verified**. Kinds 44–60 identify operations in the following order. Their separate tick paths are not yet verified. These numbers do not select rows in the income calculation.

IDs | Activities in ID order
---|---
44–48 | Antique dealing, cards, casino, counterfeiting, dice
49–53 | Distilling, gambling den, confidence tricks, insider trades, loans
54–57 | Numbers, prostitution, prize fights, illicit bar
58–60 | Union racket, laundering, fencing


> Source: orders::OrderType, accountant_orders, lawyer_orders and order_steps.
