# Rivals and diplomacy

A rival's hostility can change without an attack. Distance, your progress toward victory and the stance you show all affect its next decision. GU56 and GU57 are optional diplomacy displays for personality and hostility history.

## Personality and power

Each gang draws a profile once. Passive draws among profiles 0–7, Normal 8–15, Aggressive 16–23 and Random across all 24. Caution affects assessment, temper changes the speed of reactions and volatility adds variation. The computer rebuilds its lieutenant assignments each week before sending teams out.

<details><summary>Details and formulas</summary><p>Round power share down to a multiple of caution if caution is nonzero. For nonzero border distance multiply by 10 and divide by distance. Then apply 0%, 40%, 70%, 100% or 140% for alliance, peace, ceasefire, aggression or war. GN1 corrects the distance calculation by default.</p></details>

In a territory or money race a rival ahead of the assessing gang and over 60% of target can become the focus. A richer opponent above $200,000 can also qualify in any mode. The chosen leader can draw an extra 200 hostility.


> Source: gang_ai::pick_personality, power_assessment and gang_ai_turn.

## Why peace breaks down

The gang hostility setter floors at 106 and caps at 255. For rising hostility, measure the adjusted value against these bands. When hostility holds or falls, average it first with the opposing stance value. GA1 defaults on and uses the opponent's actual stance toward the deciding gang. GOC can read the opponent's stance toward itself.

Stance | Decision band | Value when averaging
---|---|---
Alliance | Never selected by this automatic check | 106
Peace | Below 156 | 139
Ceasefire | 156–188 | 172
Aggression | 189–221 | 205
War | 222 or higher | 238

Temper 0 halves rises and multiplies falls by 1.5. Temper 2 does the reverse. An opponent more hostile in stance can push the next hostility value up. Aggression, caution and a volatility draw modify the change. Four weeks of hostility memory can affect later decisions. For an [alliance victory](endings.md) check both directions.


> Source: gang_ai::diplomacy_week, apply_hostility_memory and game_end.

## After a rival falls

In the documented split path fewer than 3 available hoods or fewer than 100 free blocks ends the gang. Members with loyalty above 192 take a separate branch. Among the rest, hostility minus fear above 64 can send a hood to the breakaway group when another slot is available. The successor needs a leader and office. A breakaway also needs a spare office and slot.

Before any split, compare size, territory and cash separately against the other live gangs. Each figure must reach both the smallest rival figure and one fifth of the largest, rounded down. Cash must also reach $2,000. The highest Intelligence + 4 × Organisation leads the successor group.

The successor gets the nearer properties first. Vehicles are picked randomly for its percentage share. GX16 counts all members being split when dividing cash and weapons, preventing a share above 100% and a negative remainder. The exact outcome for the high-loyalty branch in ordinary play is **not yet verified** here.


> Source: gang_split and succession.
