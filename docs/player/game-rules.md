# Game Rules

## Fixes, Extras, Game Rules and mods

- **Fixes** correct mistakes. In the launcher, open **Advanced → Individual fixes**. Experimental fixes are off by default.
- **Extras** add conveniences without changing how the game plays. Open **Advanced → Extras** for mouse wheel zoom, resizable lists and more.
- **Game Rules** change how the city plays. Choose them in the game. They stay with your save.
- **Mods** are packages made by other people that you install separately. You don't need any for these settings.

**Use original behavior** turns off both launcher pages and starts a new game on Classic. **Reset to recommended** restores the defaults on both pages. Neither rewrites a saved game.

## Diplomacy extras

In **Advanced → Extras**, you can turn on either of these single-player options. Both start off.

- **Rival personalities (GU56)** shows a computer rival’s personality. Hover over the name for a description and the profile group. A Random opponent can belong to any group.
- **Enhanced Diplomacy (GU57)** shows how hostile that rival is towards you. Higher numbers mean more hostility. A red plus means relations worsened last week, a green minus means they improved, and zero means no change. A dash appears until you complete a week after starting or loading a game. The history stays out of your save.

## Where to find it

**New Game → Game Options → Game Rules** (the button above OK). Choose a preset or set each rule yourself, then
press **OK**. **Cancel** (or Esc) puts back what was there when the page opened. **Restore Defaults** chooses
Standard.

The rules apply to the new game you start (a new city or a scenario). A saved game keeps the rules it was started
with; loading it does not use the page's current choice (see "Saves" for saves that have none).

## Presets

| Preset | Detectives | Witnesses | AI expansion | Your collections | Evaluate block |
|---|---|---|---|---|---|
| **Classic** | 40 | Rare | Normal | 1 block | Off |
| **Standard** | 40 | Standard | Normal | 1 block | Off |
| **Easier** | 40 | Rare | Slow | +4 neighbours | On |
| **Harder** | 80 | Common | Fast | 1 block | Off |

All four presets use **Original** for **Raids (GA16)** and **Skills (G1)**, with Standard frequencies for both hood types, and leave both donation rules and No squealer tips off. Changing any rule so that it no longer matches a preset makes the preset **Custom**.

- **Classic**: the 1998 game's value of every rule. Bugs are still fixed unless you choose original behaviour in the
  launcher.
- **Standard**: OpenGOC's recommended values. This is what every new game had before this page existed.
- **Easier**: rival gangs grow slowly (they plan new purchases, takeovers and extortion only every other week and
  search less), and witnesses against your hoods are as rare as in 1998, so the police seldom solve your street
  crimes. Detectives stay at 40. Your collections also reach the four blocks sharing a side.
- **Harder**: rival gangs grow fast (they search twice as far for extortion targets and give buying and protection
  jobs first choice of their staff), the police can put up to 80 detectives on cases, so more of your minor crimes
  are investigated, and witnesses are common, so many more police cases reach a trial.
- **Custom** appears by itself when your choices match none of the presets.

Collection reach affects only your gang. The extra donations apply only to rivals. No squealer tips applies to every gang. Rare witnesses also protect the rival gangs' hoods, and more detectives
also investigate the rivals' crimes; the presets are named for what they mean for you, the player who commits
most of the crimes that the police have to solve.

When **Use original behavior** is ticked in the launcher, a new game starts with **Classic** chosen. You can still
change it. Your choices are remembered for the next new game, except under original behaviour, where every new
game starts with Classic again and the choice you made in normal mode is kept for it.

## The rules

Each rule is a row of buttons. The selected button has a gold border. The settings marked "1998" make up Classic.

### Police & courts

**Detectives: 40 (1998), 60 or 80.** How many officers the police may put on investigations when it assigns cases
each week. More detectives mean more minor crimes get one (in a test with a long queue of minor cases, 0, 20 and
40 of them got a detective), but fewer officers are left on patrol. It does not guarantee an investigation or a
conviction.

**Witnesses: Rare (1998), Standard or Common.** A passer-by who sees a crime becomes a witness when he dislikes the
criminal's gang more than he fears it by a margin: 64 points for Rare, 16 for Standard, any margin for Common. A
police street-crime case can only be solved when it has a witness, so this decides how often your hoods' street
crimes lead to a trial. Measured in 32-week games (new city, every gang played by the computer, every bug fix on):

| Witnesses | Police cases reaching a trial, per game | City seeds |
|---|---|---|
| Rare (1998) | 0, 0, 0 | 1, 2, 3 |
| Standard | 5, 6, 10 | 1, 2, 3 |
| Common | 6, 25, 18 | 1, 2, 3 |

Three games per setting are a small sample and each game is different, so read these as "none", "a few" and "many".
The F.B.I.'s cases (raids on gang bosses, tax evasion) need no witness and reach a trial with every setting (0 to 6
per game in the same runs).

### Rival gangs

**AI expansion: Slow, Normal (1998) or Fast.** How quickly the computer gangs buy businesses and demand protection
money. Slow plans purchases, protection takeovers and extortion only every other week, halves the extortion search
and gives those jobs later choice of staff; Fast doubles the search and gives them first choice. Collections and
other goals are unchanged, and so are prices, combat and success chances. This is not a raid-frequency setting.

**Raids (GA16): Original or More targets.** More targets lets rivals find more businesses to rob. It does not set a particular number of raids. **Opponents** on Game Options still sets their personality.

### New hoods (G1)

**Skills (G1): Original or By label.** By label uses the skill names in the recognised original table to assign skills to new hoods. This can change the balance from the first week. It also lets you choose **Fewer**, **Standard** or **More** separately
for **All-rounders** and **Businessmen**. Fewer halves the type's weight in the random draw. More raises it by half.
Every preset uses Standard for both, keeping the original weights. The actual numbers vary from game to game.

This affects random new hoods for every gang, not existing people or scripted choices. The game keeps these
settings in the save but only applies them with G1 and the recognised table. A text override or a pack that
supplies its own skill table keeps its own weights.

### Your collections

**1 block (1998), +4 neighbours or +8 neighbours.** A successful protection stop normally collects
only on that block (Classic, Standard and Harder). With **+4 neighbours** (Easier) it also reaches
the blocks sharing a side. **+8 neighbours** includes the diagonals too.

Give a smaller Collect Protection order: select a block that pays rather than painting the whole
district. The organiser still budgets time for every block you select. The extra shops must be
accessible, under your protection and willing and able to pay. An empty-handed stop doesn't spread,
and a shop can't pay twice that week. You still need collectors each week. Patrols and rivals' orders
haven't changed.

### Accountant: Evaluate block

**Off or On.** Easier turns this on. Choose **Evaluate block** under the accountant's Orders and click a
highlighted block. The visit takes the week, including travel. Open **Block reports** on his page to read
the report: land value, known attacks, nearby shops and weekly estimates for suitable vacant sites. Original behaviour hides this rule and the reports.
Loading a save that way cancels an unfinished visit.

### Schools and hospitals take donations

**Off in every preset.** Turn it on to let any gang donate to schools and hospitals too. Choose **Donate**
in a lieutenant's orders, then pick the building on the map or under **Buildings → Municipal**.
The card quotes the usual price for that block. A donation lowers hostility among nearby business owners
and some officials. It doesn't change fear.

### Rival gangs donate now and then

**Off in every preset.** Every 26 weeks, each rival with at least $50,000 in cash and $50,000 left in
its planning budget has a 50% chance to try a donation near its territory. This adds at most two
attempts in 52 weeks. The usual donation rules and effects still apply.

The three rival-gang rules share one row near the bottom of the page. Click a button to switch that rule on or off;
the button shows the current setting.

### Rival gangs bribe more

**Off in every preset** (`GRBRIBE`). Normally a rival bribes an official only when something pushes it to: a
court case, an election, or a police chief who dislikes it a lot. Money alone never makes it bribe. With this
rule, every 8 weeks each rival also tries to bribe the police chief when all of these hold:

- the chief dislikes the gang more than he fears it;
- the gang has at least $25,000 in cash, and the bribe costs at most a tenth of its cash;
- the bribe costs at most a quarter of what the gang may spend this week.

A gang without a lawyer first tries to hire one. The usual bribe rules still apply: the lawyer goes to the chief,
who may refuse, and the money is paid only when he accepts.

### Rival gangs spread their cars

**Off in every preset** (`GRCARS`). Normally every car a rival buys appears next to its headquarters, so a
row of cars can show you where the boss is. With this rule, the cars a rival buys take turns: the first near the
headquarters, the next near another of its buildings, and so on. Cars it already has stay where they are, and
the start cars of a new game still begin at the headquarters. Price and purchase are unchanged.

### No squealer tips

**Off in every preset.** A *squealer* is someone who dislikes a gang so much that he tells the police
about it. Normally, when a squealer refuses a protection demand, turns down a bribe, shrugs off
intimidation or beats an assault, he tips off the police: a new police case is opened with some evidence,
he appears in the **Squealers** list and he is marked as having talked. The same happens when your
lawyer's bribe is refused by a squealing official, and when a failed attack on a building is reported by
its squealing owner.

Turn the rule on and none of those tips are made, for any gang (yours and the rivals'). Everything else
stays the same:

- the refusal itself still counts (the business still refuses you, and the order still fails);
- crimes that are always reported, such as an assault or a killing, still open a police case;
- passers-by can still become witnesses;
- F.B.I. checks on businesses and the interrogation of prisoners work as before;
- cases already open and people who already talked stay as they are.

This makes the protection game easier. It does not stop murder investigations or the police's case
queue.

## Saves

The game stores rule changes with your save. If you used **G1** or **GA16** in the old launcher, those choices carry over to Game Rules and to old saves that had no setting of their own. A new choice saved with the game takes priority over the old launcher setting. Keep your old launcher settings when upgrading: a save alone cannot tell us which switches were on. For command-line runs you can still use `--fix-bug G1,GA16` or `--keep-bug G1,GA16`.

If you set both Skills and Raids to Original, a save that records those choices keeps them
even after you load and save again with another launcher profile.

Without stored choices or old switches, saves load with the
current mode's default: **Standard** normally, **Classic** when **Use original behavior** is ticked. So a 1998 save
played with original behaviour keeps the 1998 witness margin, as before. One edge case: a game saved in normal mode
with Standard witnesses stores nothing, so loading it with original behaviour ticked gives it the Classic
witnesses (Rare); its detectives and expansion are kept. An older OpenGOC build can load a newer save but ignores the rules it
does not know: a build from before this page uses its own fixed witness margin, one from before the detectives rule also uses 40 detectives and Normal expansion. It drops
the rules it does not know when it saves again, so keep a copy if you want to go back.

For testing, `--keep-bug GL9` on the command line forces the 1998 witness margin (64) whatever the game's rule
says.

## Possible additions

These are possibilities, not settings you can change on Game Rules today.

**Balance: could move to Game Rules later** (each is an existing, decoded switch with a known effect):

| Change | Today | Suggested group |
|---|---|---|
| `GL10`: an arrest of one of your hoods brings his open police case to court | on with the bug fixes | Police & courts |
| `GL11`: the lawyer can bribe the detective investigating your gang | on with the bug fixes | Police & courts |

`GL10` and `GL11` are, like the witness margin, gameplay improvements and not confirmed defects of the 1998 game, so
they are the first candidates; moving them would make them per-game rules saved with the game, as the witnesses
now are.

**Other launcher choices:**

| Change | Why it stays |
|---|---|
| Every confirmed defect fix (the G*, GA*, GB*, GP*, GU* ... rows of the bug register), for example `GP1` / `GP2` (the detective's witness test) and `GL1` (trials with no verdict) | the 1998 game is wrong there |
| `GU34`: a held level arrow stops at Zero / Very high | a control that runs past its end, not balance |
| `GU33`, `GU35`: show missing list entries | Fixes |
| `GU56`, `GU57` for rival personalities and hostility | Extras |
| `GU30`, `GU31`, `GU32`, `GU36`: extra information, scaling and longer help | Extras |

**Other new-game and launcher settings: stay where they are.** Economy, Opponents, money, hoods and businesses are
the 1998 game's own Game Options. The launcher's View size and UI scale are display settings.
