# Businesses and fronts

When a shop looks disappointing, separate its trading profit from the protection it gives the business behind it. Open **Advanced → Extras → GU45** for the accounts and comparison table. This readout starts off.

## Compare sites

Check the legal shop first. Compare the same trade across land bands, then compare two sites in the same band. The market is citywide. At 100% supply matches demand. Above that the trade has more demand than supply. Opening another branch can affect your existing ones.

Legal kinds 3 and 9 use the shop account. An empty lot, a linked piece of a larger shop and a hidden operation are different cases. The list of trades and their prices depends on the data pack. When setting up, scroll past the first 10 entries. For a dated area survey, enable Evaluate block in Game Rules and send the accountant for the week. Read the report after he finishes.


> Source: building_window, legal_business, player fronts and order-skills.

## Follow a week's sales

Check that the building is active with a working controller. Assigning it directly to the gang yields zero trading income. Costs can continue. A running closure countdown takes priority over the weekly calculation.

<details><summary>Details and formulas</summary><p>For a hood, manager factor = 80 + (Business + Organisation) × 20 / 126. Otherwise use 100. Start with efficiency × manager factor × demand × band income / (supply × 10,000), then add the trade's flat income. In calculation order, consume up to one thirtieth of that amount from the first stock and add 10 per unit. Recalculate the limit for the second stock as one sixth of the new amount and add 2 per unit consumed. Finally multiply by the city's income percentage and divide by 100.</p></details>

For example, $300 before stock with ample supplies becomes $400 after 10 units, then $532 after 66 more. At a city rate of 90% that leaves $478 before costs.

Costs start with the band charge plus the normal-state surcharge. Multiply by the trade's cost percentage and divide by 100. Civilian controllers pay 100%. Gang rates depend on how many of that kind the gang runs. Without owner or controller cost is zero. K7 corrects which record supplies charges and shares for one kind by default.

Profit goes to the hood's takings, the gang account or the civilian shop bank according to control. A civilian bank below zero resets to zero and starts an 8-week closure. The trend rises on a gain or falls on a loss, between 0 and 15.


> Source: business_week::golden_legal_week, running_costs, trend_and_bankrupt and player fronts.

## Choose cover and check hidden earnings

Read across GU45's Front table for one shop, or sort on an operation to find promising shops. The bracketed suspicion is the uncovered comparison. Equal figures mean no protection. Check the actual building again after damage. Housing has separate pairings. Independent data and mods can change the pairings.

The operation earns separately. Even excellent cover leaves you exposed to [income-based FBI suspicion](law.md). A manager's skills have greater weight here than in a legal shop.

<details><summary>Details and formulas</summary><p>Use 80 + (Business + Organisation) × 50 / 126 for a hood, otherwise 100. Multiply efficiency, this factor, the operation profit lookup and band income, then divide by 1,000,000. Apply the city percentage before adding flat income. Economic kinds 2, 8 and 10 skip the manager bonus. Kind 12 caps sales at available stock and consumes it. These are economic kinds, separate from order IDs.</p></details>

G9 defaults on so high casino profit reaches the manager without turning negative through a narrow storage field. Saved building figures can still reach their limits.


> Source: business_week::golden_illegal, casino_profit_is_wide_until_the_save_fields and player fronts.

## How much does cover help?

Each weekly reset starts with the operation's crime suspicion. No cover, poor cover or an inactive front means four times that figure. A working fair front gives twice the figure. Good cover gives the figure itself. Working housing halves the uncovered amount for economic kinds 0, 3, 4, 5, 7 and 9. The other housing pairings give no reduction.

The accountant's unlaundered balance then changes the result. Add (balance − 1,000) / 1,000, rounding toward zero. A zero balance subtracts 1, $1–1,999 changes nothing and $2,000–2,999 adds 1. The score wraps at 256. When an explorer stands on the matching front of a hidden central operation, Stealth plus the site's suspicion must exceed 60 to reveal it on that check.

> Source: illegal_suspicion::reset_value, gang_week::kind2_byte_delta and order_explore::big_building.
