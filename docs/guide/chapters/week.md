# Money and the week

Keep cash for payroll, officials, a campaign and tax. A shop's profit, your cash and the wealth used for victory answer different questions.

## Week end in order

1. Advance the week, reset clock state and references, clear the wanted list, scale block heat and clear old messages and temporary objects.
2. Move city demand, process blocks and update property flags. Resolve computer gang succession, rebuild property lists and clear destroyed buildings.
3. Update people and buildings, replenish court staff and run the election. Process the mayor, police and FBI, including investigators, custody, cases and new assignments.
4. Advance court cases. Update each gang, including its people and accounts. Apply FBI income suspicion, then tally businesses.
5. Update officials and junctions. Clear map slots, update vehicles and trams, process deliveries, storage, backlog and sales, then clean up expired objects.
6. Restore civilians and update informers, population, power shares, most wanted and history. Mark human eliminations for later. Check endings and rankings before resolving deferred succession.

Opening the organiser also prepares news. On leaving planning, the human bookkeeping runs before rival planning. This ordering explains why a report can reflect an earlier step than the current map.


> Source: week, weekly_turn_C and goods.

## Make payroll

When cash covers the bill, pay it in full. Otherwise if you can pay half, rounded down, the gang pays that amount and each affected member gains 8 hostility and loses 16 loyalty. Below that, nothing goes out and the changes are +32 and −48. This comes on top of the individual [wage demand](hoods.md) calculation.


> Source: hoods::pay_wages and gang_week_update::wage_hostility.

## Tax and the accountant

After campaign spending and lawyer payments, add the three income categories and deduct the four expense categories. Negative profit owes no tax. Otherwise tax is 20% of profit. A player's accountant needs Evade tax selected. Computer gangs use the cut automatically. An arrested accountant cannot provide it.

<details><summary>Details and formulas</summary><p>Cut = Intelligence × tax / 256. Profit of $5,000 owes $1,000. At Intelligence 128 the cut is $500 and the gang pays $500. The accountant tracks 16 weeks of cuts. Earlier in the week update, a free accountant reduces the outstanding hidden amount by Intelligence × legal income / 31, with a floor of zero on the balance.</p></details>


> Source: gang_week::accountant_cut, gang_week_update and accountant_orders.

## Read the reports together

Start with the order result to see what finished. Compare the business window's latest profit, the manager's takings and the gang expenses. Use the weekly history for blocks, hoods and net worth. The newspaper can combine donations into a single story. GU50 adds an optional Incident Book for trouble you may have missed.

Weapons contribute half the price times quantity with each category halved separately. Recognised cars and trucks count at half price. The base land calculation uses 6/5 of the relevant empty land cost. Assets can therefore improve your standing without leaving enough cash for next week.


OD1 starts on. When a job finishes, the gang receives the takings actually handed over. If the order total looks high compared with the cash received, check whether the hood [kept a share](protection.md).

> Source: weekly_report, net_worth::weapons_value, vehicle_value, land_price, fix_registry and player incident-book.
