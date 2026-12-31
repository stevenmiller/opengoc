# Elections and officials

Put money aside before the lawyer enters you. Standing for office makes a weekly claim on your cash. The cost climbs with the land value of your territory.

## Campaign calendar

Run for office enters an eligible boss once. Withdraw removes the candidacy. The weekly charge is the sum of all your territory's land values divided by 4. If paying would leave negative cash, you drop out. The election clock has a hold that can delay advancement for one update. It refreshes candidates and shares before advancing. At election week 6 the first highest share wins. The next advance clears the contest. An elected boss wins a free game at the ending check.


> Source: lawyer_orders, gang_week finance close, election_week and game_end.

## Turning territory into votes

Gang campaigns start with a copy of territory. Campaign offices give weight 1 or 3, with the larger weight for the special qualifying front. Without an office the weight is zero. A candidate receives its weight times the eligible free blocks divided by total weight, dropping fractions. These additions affect the vote calculation.

For ordinary contested blocks the game averages local controller attitudes, temporarily ignoring hostility for your own people. No controller gives an average of zero. Some special layouts bypass this test. GX13 starts on so a lieutenant's hidden operation counts for the right gang.

<details><summary>Details and formulas</summary><p>Below 64 keep the block. At 164 or more drop it. For the middle group keep count × (164 − group mean) / 100, in column order. The two civilian candidates divide at least 500 neutral votes even if fewer neutral blocks remain. Whole percentage shares leave any rounding remainder to the first candidate.</p></details>

GL4 prevents a judge's election from displacing another judge's candidacy. An ordinary [street bribe](protection.md) uses different skills from an official meeting.


> Source: election_shares::gang_votes, election::civilian_votes and fix_registry.

## What the lawyer can buy

For a named official, the lawyer travels to the target's building. A dead or missing target ends the attempt. Attitude above Intelligence + 48 causes refusal and adds 16 hostility. A squealer rating above 200 can trigger a tip. A successful meeting charges the quoted price. An assigned detective or judge may drop a case. An attorney can reveal witnesses and jurors. The ordinary influence branch multiplies hostility by 80% and fear by 110%, subject to limits.

Employ police instead searches visible street positions on the lawyer's tile and out through 9 rings. At the meeting, hostility minus fear above Intelligence fails and adds 16 hostility. Acceptance can lead to a 160–319 tick watch and adds eligible officers at 50 + attitude / 2 each. GL5 fixes the reply and GL6 removes dropped officials from payroll by default.


> Source: lawyer_orders::bribe_officials, detective_bribe, add_bribe and fix_registry.
