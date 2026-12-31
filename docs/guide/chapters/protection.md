# Rackets and protection

For a first demand send your best individual intimidator. If a shop resists, a separate threat uses the entire squad. A shop run directly by a gang is ineligible for a demand, even if you can reach the door.

## Three ways to face resistance

Attitude = (hostility − fear + 256) / 2. With equal hostility and fear it is 128. Lower is easier.

Action | Must strictly exceed attitude | At attitude 128
---|---|---
Demand | Leader Intimidation + 108 | 21 Intimidation
Intimidate | Total squad Intimidation including leader + 120 | 9 combined
Street bribe | Leader Intimidation + Intelligence | 129 combined

If another gang owns the protection, the shop must first favour a switch. Add its attitude toward you, the owner's influence grid count and 20. This must be **lower** than its attitude toward the owner plus your grid count. Equality keeps the old owner.

A successful demand lowers hostility by 16 and raises fear by 16, sets ownership and immediately tries to collect. A refused skill check marks the shop, reports failure and can trigger a tip. GTIP can disable squealer tips. A successful threat to an unclaimed shop or one you own changes hostility by −32 and fear by +32. A rival-owned shop keeps its owner on that branch.


> Source: hoods::attitude, order_business::extort_act, take_over, intimidate_act and bribe_act.

## Why collections fall short

Rate changes work without a visit. Fee = block rate × trade protection value × 50 / 100. A collector checks the inner sites once per business, skipping your own operations and already collected accounts. The ordinary civilian check needs attitude below 180 and a clear rival check.

The till must cover the full current fee or it moves into arrears. The collector then tries to take arrears in full. Each unsuccessful debit returns −1. The two results are added, so a paid fee of $50 with unaffordable arrears can add just $49 to the collector. A negative sum marks failure and can prompt a tip.

On Easier a positive collection can also reach the four side neighbours. Those stops must qualify without another walk and cannot spread again. GO6 is experimental and skips empty businesses when enabled.


> Source: order_run::adjust_protection, order_business::protection_amount, take_fee, collect_block and collect_act.

## Raid or collect?

A raid depends on last week's positive profit. Zero or a loss leaves no raid cash. The empty business record is excluded. The leader's Business sets the cash after entry. A bigger crew may help at the door but adds nothing to this calculation. Goods also need stock and spare vehicle space.

<details><summary>Details and formulas</summary><p>Raid cash = Business × profit / 126 + profit / 2. At profit $201 and Business 42 the two pieces are $67 and $100. A collector or manager can also skim when underpaid and hostility exceeds fear by at least 65. For ordinary positive amounts the cut is attitude × takings / 256.</p></details>


> Source: order_steps3::raid_take_value, raid_goods and hoods::skim.
