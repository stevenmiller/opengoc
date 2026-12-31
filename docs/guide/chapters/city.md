# The city

Use Territory to see who has influence, then switch to Land value and Business types before pricing a site. Check Security and Hostility separately. A valuable block can be difficult to work.

## Reading a block

A standard city has 40 × 32 blocks. A block spans 5 × 5 tiles, with 9 inner positions. A large shop can occupy several positions. Its main tile counts once for collections and the weekly building tally.

Each week the city works through blocks in rows. Within a block it checks sites by column, counts down vacant lots, attempts eligible construction and processes businesses. A changed count of legal business anchors can change the value of every location on that block.

<details><summary>Details and formulas</summary><p>New value = old value × new count / old count, stored in one byte and raised to the block minimum if necessary. Above 255 it wraps. An old count of zero skips rescaling. Halving the count at value 150 gives 75 before the minimum. Land band = value / 16, so 79 and 80 sit on opposite sides of a price boundary.</p></details>

GW16 is experimental and off. It changes how the count and minimum are written to new saves.


> Source: city_week::rescale_land_value, legal_business::band, order_business::collect_block and player help-more.

## Districts, water and transport

A standard generated layout starts with a 20-way draw. One outcome gives river only, one railway only and 18 give both. The river starts on block row 16–19. Rail placement retries diagonal river columns. The [election](politics.md) excludes the river trace including crossings from the neutral vote.

Districts also matter to movement. In the random destination search, when crossing is disabled, the two districts must match unless either is zero. A suitable tile still needs sufficient density and a random density check. This rule alone cannot predict a squad's route.

Four east-west and four north-south tram avenues start with 8 trams apiece, 4 each way. Along a row they begin 40 tiles apart, along a column 32. For a job across town, check the actual road approach and car assignment. Driving skill has no confirmed effect on the order time estimate.


> Source: new_city::layout, spawn_trams, behaviour, election and plans::order_time.
