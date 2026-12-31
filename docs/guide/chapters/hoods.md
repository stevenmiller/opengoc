# Hoods

Choose people for the check they will actually make. For instance, take a good business operator on a raid even if someone else needs to fight at the door.

## Reading the card

<!-- reference -->

G1 is off in all presets. Turning it on changes how new recruits receive their skills, so the opening roster can differ even on the same map. G7 starts on and gives new members the intended fear setting. GU43 adds sorting on the recruitment page if enabled.


> Source: player order-skills, hoods::roll and fix_registry.

## From the hiring pool to command

An area recruiter looks inside accessible sites, passes over unsuitable or rival-controlled buildings and can add up to 5 willing people per visit to your candidates. An empty search area ends the job. A named approach instead weighs the person's loyalty to the current employer as well as hostility. An introduction puts someone on your hiring list. Check your payroll before taking them on.

Unassigned members are your reserve. A lieutenant commands a squad and has a schedule. A hood can work as a gangster during the week and return to ordinary duty at the weekly changeover. Managers stay attached to their businesses. Jailed members from a dissolved team are unavailable for reassignment.

Promote a plain hood from a squad or the reserve. The new lieutenant's pay and demand are set together using the higher base and the $20 demand rule below. Demoting cancels plans and returns the team to the pool. The former lieutenant keeps the wage. Favour Organisation and Intelligence when picking someone to assemble a crew.

<details><summary>Details and formulas</summary><p>For an area hire, hostility must be at most 128 + Intelligence / 2. A plain hood's peak must also be at most (recruiter Intelligence + recruitment allowance) / 4. Average and peak must each fit your gang size plus their separate allowances. These allowances come from the active rules. A larger gang can attract stronger people.</p></details>


For a named recruit the recruiter needs 128 + Intelligence / 2 **strictly above** hostility + loyalty. Count loyalty as zero for an unaffiliated target. At Intelligence 120 the threshold is 188, so a combined 187 passes and 188 fails.

> Source: actions::promote and demote, order_steps4::recruit_step and recruit_person, hoods::recruit_accepts, lt_week_start::pick_hood and gang_member_week.

## Wages and loyalty

A gap of $20 can hold loyalty steady. At $21 short, the fraction you pay suddenly matters. Meeting demand adds 4 loyalty, capped at 255. Being $1–20 short leaves loyalty unchanged. Larger gaps also raise hostility.

Paid as % of demand when over $20 short | Loyalty lost
---|---
77 or more | 4
52–76 | 8
27–51 | 16
2–26 | 32
Below 2 | 64

A free member with loyalty below 16 or a departure flag can leave. Arrest blocks this departure check. Watch the whole [wage bill](week.md) too.

<details><summary>Details and formulas</summary><p>Use Intelligence / 4 alongside the ten skills to find the highest and the average of eleven. For staff without those skills use Intelligence / 4 for both. Demand = base + (raw Intelligence + highest − fear + hostility + average) / 4 + 10 per skill above 52. Base is 50 for ordinary and working hoods, 100 for lieutenants, lawyers and accountants. The recorded demand rises to at least current pay. A fresh estimate replaces it only if more than 20 higher.</p></details>


> Source: hoods::wage_demand, wage_week, leaves_gang and Abilities.
