# Game rules

OpenGOC has two separate kinds of change from the 1998 game. This page is about the second kind.

- **Bug fixes** repair things the 1998 game got wrong: broken lists, features that never worked (such as police
  trials), crashes. They are on by default and they are not balance choices, so no preset on this page changes them.
  The only switch for them is the launcher's **Use original behavior** (for testing also `--original-bugs`, or
  `--keep-bug ID` for one fix). The Game Rules page shows a one-line note saying whether the original bugs are on
  or off; it is read only.
- **Game rules** are balance choices: how hard or easy the city is. They live on the Game Rules page and are saved
  with each game.

## Where to find it

**New Game → Game Options → Game Rules** (the button above OK). Choose a preset or set each rule yourself, then
press **OK**. **Cancel** (or Esc) puts back what was there when the page opened. **Restore Defaults** chooses
Standard.

The rules apply to the new game you start (a new city or a scenario). A saved game keeps the rules it was started
with; loading it does not use the page's current choice (see "Saves" for saves that have none).

## Presets

| Preset | Detectives | Witnesses | AI expansion |
|---|---|---|---|
| **Classic** | 40 | Rare | Normal |
| **Standard** | 40 | Standard | Normal |
| **Easier** | 40 | Rare | Slow |
| **Harder** | 80 | Common | Fast |

- **Classic**: the 1998 game's value of every rule. Bugs are still fixed unless you choose original behaviour in the
  launcher.
- **Standard**: OpenGOC's recommended values. This is what every new game had before this page existed.
- **Easier**: rival gangs grow slowly (they plan new purchases, takeovers and extortion only every other week and
  search less), and witnesses against your hoods are as rare as in 1998, so the police seldom solve your street
  crimes. Detectives stay at 40.
- **Harder**: rival gangs grow fast (they search twice as far for extortion targets and give buying and protection
  jobs first choice of their staff), the police can put up to 80 detectives on cases, so more of your minor crimes
  are investigated, and witnesses are common, so many more police cases reach a trial.
- **Custom** appears by itself when your choices match none of the presets.

The rules work the same way for every gang. Rare witnesses also protect the rival gangs' hoods, and more detectives
also investigate the rivals' crimes; the presets are named for what they mean for you, the player who commits
most of the crimes that the police have to solve.

When **Use original behavior** is ticked in the launcher, a new game starts with **Classic** chosen. You can still
change it. Your choices are remembered for the next new game, except under original behaviour, where every new
game starts with Classic again and the choice you made in normal mode is kept for it.

## The rules

Each rule is a row of buttons. The chosen one is drawn pressed; the 1998 game's value is marked "1998".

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
There is a separate choice in the launcher's **Advanced → Individual fixes → AI gangs**: the recommended robbery
fix lets rivals find ordinary businesses the original usually missed. Turn off that fix to keep the original search
without changing police or trial rules. **Opponents** on Game Options still sets
their personality. Your own orders are never affected.

## Saves

A game's rules are stored in its save, and a save that has them keeps them whichever mode you load it in. Standard
values store nothing in normal mode, so a Standard game's save is the same as before; under original behaviour a
Standard witness choice is stored, because there a save without it means Classic (next paragraph).

Saves made by older OpenGOC builds, and the 1998 game's own saves, have no rules stored. They load with the
current mode's default: **Standard** normally, **Classic** when **Use original behavior** is ticked. So a 1998 save
played with original behaviour keeps the 1998 witness margin, as before. One edge case: a game saved in normal mode
with Standard witnesses stores nothing, so loading it with original behaviour ticked gives it the Classic
witnesses (Rare); its detectives and expansion are kept. An older OpenGOC build can load a newer save but ignores the rules it
does not know: a build from before this page uses its own fixed witness margin, one from before the detectives rule also uses 40 detectives and Normal expansion. It drops
the rules it does not know when it saves again, so keep a copy if you want to go back.

For testing, `--keep-bug GL9` on the command line forces the 1998 witness margin (64) whatever the game's rule
says.

## Possible additions

Other OpenGOC changes that are balance choices rather than bug fixes, and where they belong. Nothing below has
moved yet.

**Balance: could move to Game Rules later** (each is an existing, decoded switch with a known effect):

| Change | Today | Suggested group |
|---|---|---|
| `GL10`: an arrest of one of your hoods brings his open police case to court | on with the bug fixes | Police & courts |
| `GL11`: the lawyer can bribe the detective investigating your gang | on with the bug fixes | Police & courts |
| Gang merger (Fan edition): a bankrupt computer gang is taken over by the strongest gang that pays | Gangs page | Rival gangs |
| Hold the City win and the "a rival holds the city" loss (Fan edition) | Gangs page | a new "Winning" group |
| Rival Gangs difficulty per rival (Fan edition) | Rival Gangs page | Rival gangs |

`GL10` and `GL11` are, like the witness margin, gameplay improvements and not confirmed defects of the 1998 game, so
they are the first candidates; moving them would make them per-game rules saved with the game, as the witnesses
now are. The Fan edition pages already work per game; they could stay where they are or move as groups.

**Real bug fixes or interface changes: stay with the fixes** (not balance; the launcher's Use original behavior):

| Change | Why it stays |
|---|---|
| Every confirmed defect fix (the G*, GA*, GB*, GP*, GU* ... rows of the bug register), for example `GP1` / `GP2` (the detective's witness test) and `GL1` (trials with no verdict) | the 1998 game is wrong there |
| `GU34`: a held level arrow stops at Zero / Very high | a control that runs past its end, not balance |
| `GU30`, `GU31`, `GU33`, `GU35`: more information on cards and lists, longer clipboard pages | presentation only, no effect on play |
| `GU32`: the interface fills a large view | display |

**Other new-game and launcher settings: stay where they are.** Economy, Opponents, money, hoods and businesses are
the 1998 game's own Game Options. The number of gangs and the city size (Fan edition) shape the city rather than
balance it. The launcher's View size and UI scale are display settings.
