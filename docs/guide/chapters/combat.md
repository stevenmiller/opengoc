# Combat and weapons

Check the weapon actually carried and where the fight happens. Getting past defenders, landing a shot and putting someone down are three separate checks.

## Street shooting

A shot is resolved as the firing animation wraps. A rifle, shotgun, submachine gun and pistol have different range lookups. Twin pistols normally use the single pistol row. Experimental GC2 selects dedicated twin tables where available.

<details><summary>Details and formulas</summary><p>Measure straight-line distance in units of 1/96 tile and drop partial tiles for range. Attack = Firearms / 8 + 1. Against a hood use Stealth / 8 + 1 for defence. Ordinary police and agents use their dodge rating the same way. Other targets can draw defence from 1 to 4. Threshold = range table chance × random integer from 80 through 119 × attack / (defence × 100). A second roll from 1 through 100 must be strictly lower.</p></details>

With a final threshold of 60 only rolls 1–59 hit. Damage is a separate lookup. Gun results 3 and 4 put the target down. Results 0–2 do not. A successful accuracy roll alone is no guarantee.


> Source: combat::shoot, combat hit roll and fix_registry.

## Entry and close quarters

At a contested building the best attacker Stealth and the building affect defensive weight. Living opponents pair off. The contest uses Firearms or an officer's rating. On the street bare hands and clubs use Fists, a knife uses Knives. Against a shopkeeper inside, Assault adds diminishing contributions from helpers to the leader's Fists.

For indoor Bomb or Set fire, compare Explosives or Arson with the strongest eligible guard. A rival uses Stealth. An officer uses a quarter rating against bombs and full rating against fire. **Ties pass.** Smash bypasses this gate and uses Fists for damage. GC1 starts on and extends fire and blast effects to people on adjacent tiles once each. Keep your own crew clear.


> Source: squad_enter, combat::melee_hit, order_business::assault_act, order_steps3::attack_test and building_attack.
