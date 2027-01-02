# Help: more about each control

OpenGOC's help window shows the original game's short help line first. Below it, after a thin line, it adds the
text on this page: what the control really does, what helps and what hurts, and what to try. Turn help on with the
question mark button (or the `/` key), then click a control.

The texts are written from OpenGOC's own research notes. Where OpenGOC's default rules or fixes differ from the
1998 game, the text says what OpenGOC does. `--keep-bug GU36` or **Use original behavior** in the launcher shows the
short line only.

## How this file works

Each entry starts with a line `## numbers | label`. The numbers are the help entries it belongs to, separated by
commas: a number (`100`), a range (`132-139`), `order N` for the order checks of the
[order guide](order-skills.md) or `rating N` for its hood ratings (0 = Intelligence ... 10 = Stealth). The label is
only for people reading this file. The text runs until the next `##` line. A blank line starts a new paragraph, a
line starting with `- ` is a list item, and `**bold**` marks are removed in the game. An entry whose text is
`(none: reason)` deliberately adds nothing.

An asset pack can replace this file with its own `Help/help-more.md` in the same format. Keep each entry short
enough to fit a 640 x 480 screen: the game's tests check that.

# City views and their buttons

## 1, 20, 39 | Pause

The game clock stops, so nobody on the streets moves and no week time is used. It is a good moment to read your
messages, look at a building or plan a street fight before it starts.

The clock panel's shoulders change the speed instead. While time runs fast, a new message drops it back to normal
so you notice it; the message log's filter switches can stop that.

## 2, 21, 40, 108 | Help

Turn help on, then click any button, window or map to read about it. The `/` key turns it on too.

Under the game's own line you get OpenGOC's notes, like this one. Drag the window by its title bar. Clicking another
control in help mode replaces the text. If a text is taller than the screen, the mouse wheel scrolls it.

To see only the game's own line, untick GU36 under Advanced → Extras or start with `--keep-bug GU36`.

## 3, 22, 41, 217 | City Plan

The whole city at once. This is where the map overlays (territory, land value, security, hostility, crime) are most
useful, because you can compare blocks across the city.

With OpenGOC the mouse wheel steps between the street view, the Rooftop view and the City Plan, centred on the
pointer. To turn this off, open Advanced → Extras in the launcher and untick Mouse wheel zoom.

## 4, 23, 42, 218 | Rooftop view

The middle zoom. You see where people and cars are without the street view's detail, so it is the easiest view to
follow a squad across several blocks.

A building's roof opens its window with the business details. The same overlays as on the City Plan can be shown
here.

## 5 | Street view

The closest view. Only here can you pick your own people and give them direct orders from the order column (Kill,
Assault, Tail, Go to, Flee, Cancel).

Click one of your gangsters once to open his small window with Centre, Change View, Cancel Order, Wait / Continue
and Get out of Vehicle. Watching a job from close up is also the best way to see why it went wrong.

## 6, 24, 219 | Centre on headquarters

Jumps the view to your headquarters. Your hoods return there at the end of each week, and the gang's cars are
parked there.

If your headquarters is lost, the gang moves to another suitable building it holds. A gang left with nowhere to go
is out of the game.

## 7 | Tagged characters

The list holds everyone of yours who is out on the streets this week, grouped under their lieutenant, with the
order each one is carrying out. Click a name to open a window that follows that person.

This is the quickest way to find a squad that has gone quiet: open its window and see whether it is walking,
waiting or fighting.

## 8 | Clear tagged windows

Closes every person window at once. Nothing happens to the people themselves; their orders go on.

## 9, 220 | Territory

Your blocks and the rival blocks your gang knows about.

Territory matters in several ways:

- it is part of each gang's power rating on the Graphs page;
- some scenarios are won (or lost) by the number of blocks held;
- in an election your votes come from your own blocks, so you need a large territory to run for mayor;
- rival gangs weigh how close your territory is to theirs when they choose whom to attack.

## 10, 221 | Lieutenant's area

Hand each lieutenant part of your territory. His area orders (such as Collect Protection and Patrol) then start from
his blocks, which saves picking them every week.

Give each lieutenant blocks close to each other. Travel takes week time, and a lieutenant whose men walk across the
city gets fewer jobs done.

## 11, 222 | Controlled businesses

Marks every business you own or protect. Owned businesses bring takings; protected ones pay you a fee when your men
collect it.

Keep an eye on the balance between legal and illegal income. The F.B.I.'s suspicion of your gang grows each week
with your illegal income compared with your legal income, so legal businesses are also your cover.

## 12, 223 | Land value

Business takings and running costs both depend on the land value of the block: the same business earns more on a
rich block, and also costs more to run.

A raid lowers the land value of the block where it happens. Running for mayor costs a share of the land value of
all your blocks every week, so a rich territory makes a campaign expensive.

## 13, 224 | Security

Where police or gang members are thick on the ground. Jobs there are riskier: officers nearby can interrupt an
approach (a bribe, a threat, a protection demand) or stop your men getting in.

The police send extra officers to places that had trouble, so security tends to rise where you have been violent.

## 14, 225 | Hostility

How much the people of each block dislike your gang. It is one of the most important numbers in the game:

- a person who dislikes your gang more than he fears it can become a witness against you;
- hostile people refuse to join you, refuse bribes and are harder to threaten;
- jurors who dislike your gang are more likely to convict;
- in an election, hostile blocks do not vote for you.

Fear works against hostility: what counts is a person's dislike minus his fear, which is why threats help. An
accepted bribe also softens the dislike.

## 15, 226 | Business types

Colours every building by its type, so you can find targets: empty lots for new businesses, warehouses for goods,
banks and shops to raid, churches and the orphanage for donations. With the extra donation rule, look for schools and hospitals too.

Only buildings your gang knows are shown in detail. Explore orders reveal more of them.

## 16, 227 | Crime hot spots

The places with the most trouble last week: bodies left in the street, bombings, fires and raids, compared with the
worst block in the city.

The police use the same count to decide where to put guards and patrols, so a hot block will have more officers
next week. Quiet blocks are safer for your next job. The count starts again when you hit the streets.

## 17, 228 | Recent events

Marks last week's major crimes on the map, by type. Use it with the newspaper's Crimes page to see what the rival
gangs are doing and where.

## 18, 229 | Clear

Turns every overlay off. Territory edges and the other overlays can be combined, so clear them when the map gets hard
to read.

## 19 | Messages

Opens the message log window, where the messages are kept to read later. Read the failed orders after each week:
they tell you which job went wrong, and Last Week's Orders lets you retry it.

## 47 | Flip screen

Turns the street view around, so you can see the side of a street that buildings hide. Click the button, then click
where you want the view turned.

## 48 | Remove buildings

Hides the buildings, so you can see people and cars behind them. Click again to bring the buildings back. It only
changes the view.

# Street view order column

## 50 | Kill (street order)

Your selected men go after the next person you click. Shooting uses Firearms: the range, the target's defence and
luck decide each shot. A man without a gun fights with Fists or Knives instead.

Killings are among the first cases to get a detective, because the police rank cases by how serious they are.
Passers-by who dislike your gang more than they fear it can become witnesses; a stealthy squad leaves fewer of them.

## 51 | Assault (street order)

A beating, not a killing. Bare hands use Fists; a man with a knife uses Knives. A defender's Stealth helps him.

An assault is a lesser crime than a killing. When the detectives are busy, the police give them to the most serious
cases first, so a lesser case may never be looked at.

## 52, order 29 | Tail (street order)

Your men follow the next person you click. Following uses Intelligence. If the target goes into a club, getting in
after him depends on your best intimidator, how the regulars feel about both gangs and the target's Stealth.

Tailing is the way to find where a rival lives or works before a hit.

## 53 | Go to (street order)

Your men walk (or drive, if they have a car) to the place you click and wait outside. A car helps over long distances.

## 54 | Flee (street order)

Use it when a fight turns against you or the police arrive. An arrested hood is only kept if an open police case
names him. With OpenGOC's default rules a held hood named in an open case goes to trial, so getting away matters.

## 55 | Cancel (street order)

Clears the order you were about to give. It does not stop orders already being carried out; use the person
window's Cancel Order for that.

# Person windows

## 63, 534 | Centre (person window)

Centres the main view on this person. Handy before you give a street order.

## 64, 535 | Change view (person window)

Swaps this window between a street picture and a rooftop picture. The rooftop picture shows more of the
surroundings: useful to see police or rivals coming.

## 65, 536 | Cancel order (person window)

He drops the order he is on and moves to the next one. The button is grey when he has no order. For an ordinary hood
it acts on the order of the gangster he follows.

## 66, 537 | Wait / continue (person window)

Holds him (and those following him) where he is until you press it again. Use it to time a job, for example to let
a police patrol pass. Grey when he has no order; for an ordinary hood it acts on his leader's order.

## 67, 538 | Get out of vehicle (person window)

Everybody in the car gets out and carries on on foot. Useful when a car is stuck in traffic or you want to
approach quietly.

## 506 | Person windows

A window that follows one person. Open it by clicking one of your gangsters in the street view, or through the
Tagged Characters list. Its buttons sit just below the name bar.

# Objectives and the recruit pool

## 68 | Objectives

How a game ends:

- In a free game you win by becoming mayor, by going straight and staying straight for a few weeks, or when no
  rival gang is left.
- A scenario may instead ask for a number of blocks, a net worth, or the best net worth by a given week; a rival
  that gets there first makes you lose.
- You lose when your boss is convicted, when your gang is out of the game, or when your cash is below one dollar at
  the end of a week.

The last one catches people out: keep some money in hand when the week ends.

## 69 | Unused

(none: the control has no function)

## 70 | Hire all for the pool

Hires every hood on offer at the wage he asks for. Each one adds to the weekly wage bill, and an underpaid hood loses
loyalty fast, so check that you can pay them all.

# Message log

## 71-76, 93-98, 529-532 | Message log buttons

Move through the stored messages: the earliest, the latest, or one back and forward. View Event moves the main view
to where it happened (when it has a place), and Clear removes the message from the log.

## 84-87, 524-528 | Message lamps

Each lamp lights up when a message of its kind arrives: fights, sightings of rivals and police, failed orders,
men waiting or on a priority job, and city events. Click a lamp to read the message; right click to look at the
place.

Failed orders are worth reading every time. A failed job can be retried from Last Week's Orders in the organiser.

## 88-92, 540-545 | Message filters

While time runs fast, a new message drops the speed back so you notice it. These switches stop the chosen kind of
message (or the messages about one gang, the police or the F.B.I.) from slowing time. The messages are still kept in
the log.

A good set-up: keep failed orders and fights on, filter the rest when you just want the week to pass.

## 533 | Message text

The current message. Its place, when it has one, can be shown with View Event.

# Building window

## 77, 511 | Stop or start trading

A business that is not trading takes no money, but it still pays part of its running costs. Stop trading only for
a reason, for example while it is damaged or while you decide what to do with it.

## 78, 512 | Repair business

Bombs, fires and smash-ups damage a business. While it is under repair the window shows the cost and the weeks
left. The work is paid a part each week, not all at once.

## 79, 513 | Shutdown

The building is cleared and the lot stays yours. Do this when you want a different business on the site: the Set
Up Business order needs an empty lot.

## 80, 514 | Sell business

The business is sold at the end of the week and its value is paid into your cash. Some kinds of building cannot be
sold this way.

Remember that a business counts towards your net worth; selling only turns it into cash. Selling an illegal
business is also a way to cut your illegal income before you go straight.

## 81-83, 508-510 | Business list filters

Show all your businesses, only the ones you own, or only the ones you protect. Owned ones bring takings and need a
manager; protected ones only pay the fee your men collect.

## 507 | Building window

What your gang knows about the building. You see the most about your own businesses: takings, costs, stock of goods
and their value.

The figures are last week's. A business's takings depend on its type, the block's land value and, above all, the
skills of the man who runs it.

## 515 | Sack the manager

He leaves your gang and the business needs a new manager: send one with the Run Business order. A man who has been
with you a while costs every member a little loyalty when he goes.

## 421, 516 | Manager back to base

He leaves the business and goes back to headquarters. Use it before giving him a different job.

## 517 | Manager's pay

A manager who dislikes your gang and is paid less than he asks keeps back part of the takings for himself. Paying
what he asks stops that. An audit by your accountant tells you whether a manager is skimming.

# The organiser

## 100 | Lieutenants section

How a week works: here you give each lieutenant his jobs for the coming week, then Hit the Streets plays the week
out. Your men carry the jobs out on the map, and the results (money, deaths, arrests, failed jobs) come in at the
end of the week.

Each lieutenant has limited time. Every job uses some for the journey, the work and waiting for his men, so plan a
few jobs close together rather than many across the city.

Who actually does a job is picked by the lieutenant from his team, so the team's skills matter as much as his own.

## 101 | Accountant section

The accountant handles the money side:

- tax is taken from each week's profit; a week with a loss pays none;
- Evade Tax lets him hide part of the tax, more the smarter he is;
- hidden money has to be laundered through your legal income, a little each week;
- Audit checks a lieutenant or a business for skimming.

A smart accountant also slows the growth of the F.B.I.'s suspicion of your gang. Without one, the F.B.I. counts your
illegal income against your legal income with no help at all.

## 102 | Lawyer section

The lawyer is your link to the law. He bribes officials (only he can reach the mayor, judges, attorneys and police
chiefs), puts police on your payroll, enters elections and takes the gang straight.

At a trial his Intelligence is your defence. Without a lawyer the court uses a stand-in of middling skill; a smart
lawyer does much better.

## 103 | Diplomacy section

Set your stance towards each rival gang, see what your gang knows about them, and buy information from snitches.

Your stance tells your own men whom to fight on sight. Rival gangs also react to it: if you are more hostile to them
than they are to you, their hostility grows; a calmer stance lets it cool.

## 104 | Newspaper

Last week's news: business deals, arrests and trials, crimes, charity, deaths, politics and elections. Trials that
ended last week are reported here.

Reading the crimes and deaths pages tells you what the rival gangs did, even outside your territory.

## 105 | Graphs

Compares the gangs over the last weeks: power, assets, territory, men, loyalty, crimes and suspicion. Use it to see
who is growing fastest and who is drawing the F.B.I.'s attention.

## 106 | City maps

The City Plan and the Rooftop View inside the organiser, with the same overlays as in the street. Picking targets
for orders happens on these maps.

## 107 | Game options

Save and load, sound and music, restart, a new city and quit.

The game also saves by itself when you hit the streets, using the two autosave slots in turn.

## 109 | Hit the streets

Starts the working week with the jobs you planned. Wages are paid from your cash when the week ends: if it does not
cover the bill, everyone is paid half or nothing, and loyalty drops across the gang. Ending a week with less than one
dollar loses the game.

The game saves by itself as you leave the planning screen.

## 114 | Clipboard

The lists of people and buildings your gang knows. When an order needs a target, the clipboard can pick it.

In OpenGOC every list shows the ten names that fit on the page, a count such as 11-20 of 48, and scrolls one name
at a time with the mouse wheel. Typing a name jumps to it.

# Lieutenants page

## 115 | Time left

Every job uses week time: the journey (shorter with a car), the work itself and any wait for the squad. Splitting an
area between men can change how much ground each covers.

When the bar is full the lieutenant cannot take more jobs. Priority jobs are done first.

## 116 | Lieutenant's name

The lieutenant whose team and jobs this page shows. His tab on the left selects him.

## 117, 399 | Gangster pool

The hoods who belong to no team. They are paid but do no work until you give them to a lieutenant.

Sort them by a skill to find the best man for a job: a raider with Business, a protection collector with
Intimidation, a gunman with Firearms.

## 118, 127, 420 | Sack

He leaves your gang and is free for anyone to hire again, now disliking your gang. If he had been with you for at
least a week, every member loses a little loyalty when he goes. A sacked lieutenant's hoods go back to the pool.

## 119, 128 | Kill a member

Killing your own man shakes the whole gang: every member loses loyalty. Those near him come to fear you more. Killing
a hood in a team also makes his lieutenant dislike your gang.

Fear is not all bad: a person's attitude is his dislike minus his fear, and fear lowers what members ask to be paid.

## 120 | Team and ratings

Switches between the lieutenant's team and his own ratings. They count when he goes on a job himself. They hardly
change who he picks for the others.

## 121 | Demote lieutenant

He goes back to being a hood in the pool, and so does his team.

## 122, 131 | Team slots

(none: our notes do not cover these controls)

## 123, 130, 142-144, 327, 340-342, 358, 369, 370, 422 | Pay

What a member asks for grows with his Intelligence, his best skill, how many strong skills he has and how much he
dislikes your gang. Fear of your gang lowers it. Lieutenants, lawyers and accountants start from a higher base. A
demand never goes down.

Each week:

- paid what he asks: his loyalty rises;
- a little short: nothing changes;
- well short: loyalty falls, fast for big gaps, and he dislikes your gang more.

A member whose loyalty falls very low deserts. A business manager who dislikes your gang and is underpaid keeps part
of the takings.

## 124, 125 | Team member

A hood in this lieutenant's team. The lieutenant chooses which of them does each job, so a team with a spread of
skills can take on more kinds of work.

## 126 | Send to pool

He leaves this team and waits in the pool, still on full pay. Use it to move a man with the right skills to
another lieutenant.

## 129 | Promote hood

He becomes a lieutenant with his own tab. A lieutenant's wage demand starts from a higher base. Pick a loyal man
you can spare: you can't choose a lieutenant to lead a job, and his own skills hardly change who he picks.

## 132-139, 372-383 | Lieutenant tab

Selects this lieutenant. Each lieutenant plans his own week, so more lieutenants means more jobs at the same time.

## 140, 141 | Protection level arrows

Sets the protection level on the Adjust Protection card. In OpenGOC a held arrow stops at the lowest and the highest
level instead of running past them.

## 145 | Reports

The lieutenant's reports: this week's and last week's orders, deaths and desertions, rival members seen,
prisoners and people willing to join.

## 146 | Orders

The jobs you can give this lieutenant, in four groups: business, personnel, minor crimes and violent crimes.

## 147 | This week's orders

The jobs planned so far. Open one to change it with Edit, or cancel it. Cancelling an Extort, Guard, Explore,
Collect Protection or Adjust Protection order frees its blocks at once.

## 148 | Last week's orders

What happened to each job. A failed job can be given again with Retry Order.

## 149 | Deaths and desertions

Who died or left last week. Desertion comes from low loyalty: look at pay first. When one member leaves, the others
lose a little loyalty too.

## 150, 161-164 | Other gangs

Rival members your men saw last week. Rivals your gang knows appear in the clipboard's lists, where you can pick
them as targets, for example for a kill or a kidnapping.

## 151 | Prisoners

Rivals your men kidnapped. Each week you hold one:

- he may talk: your gang's best intimidator works for you, his loyalty to his gang works against you;
- his loyalty to his own gang grows;
- for the first weeks his boss grows more hostile to you.

When he talks you learn people of his gang your gang did not know yet, possibly their lawyer and accountant, and
some of their buildings. Kidnapping is the main way to find a rival's lawyer and accountant.

## 165 | Interrogate

Shows what he told you once he has talked: the people and places, one card at a time. A prisoner talks once; after
that he has nothing more.

## 166 | Assault prisoner

Your lieutenants' best Fists lowers his loyalty, and he may then talk at once. Each beating also hurts him; too many
too close together kill him. Smarter lieutenants do less harm with the same Fists.

## 167 | Kill prisoner

He dies and is taken out of his gang. Everyone in his gang becomes much more hostile to yours.

## 168 | Release

He goes free and his record is closed, which also ends the extra anger his boss feels while you hold him.

## 152 | Recruit page

The people your Recruit orders found. They ask for a wage and you pay exactly what they ask when you hire them.

Who accepts depends on the recruiter: a person refuses if he dislikes your gang too much, and a skilled hood refuses
a recruiter who is not smart enough. A small gang only attracts modest hoods; larger gangs attract better ones.

## 153 | Business orders

Jobs that make money: buy premises, set up a business, run a business, collect protection, adjust protection,
export goods and donate.

## 154 | Personnel orders

Jobs about people and places: guard a business, patrol, explore, recruit and go to a place.

## 155 | Minor crimes

Bribe, intimidate, extort (demand protection), raid and kidnap. Each is a crime the police may investigate.

When detectives are scarce the police take cases in this order: ambush, kill, bomb, torch, raid, kidnap, assault,
smash up, extort, bribe, intimidate. The lesser crimes at the end of the list are often never looked at.

## 156 | Violent crimes

Smash up, assault, torch, bomb, kill and ambush. Ambushes, killings, bombings and fires are the first cases the
police give a detective; assaults and smash-ups come after raids and kidnaps.

## 157 | People (clipboard)

Everyone your gang knows, by group. Pick a person to see where he is, if your gang knows.

## 158 | Buildings (clipboard)

Every building your gang knows, by type and by whose territory it is in.

## 160 | Close page

Folds the page away to show the whole map again.

# Orders

## 182, order 17 | Bribe (hood order)

The man making the offer needs Intimidation and Intelligence; together they must beat the target's attitude (his
dislike of your gang minus his fear of it). Police nearby can spoil the approach.

Use it on ordinary people such as citizens and business owners. Officials (police, judges, attorneys, the mayor)
are bribed by your lawyer instead.

## 183, order 19 | Intimidate

The whole squad's Intimidation is added up against the target's attitude. Officers nearby can disrupt the visit.

Threatening a rival-owned shop does not make it change hands.

## 184, order 18 | Extort (demand protection)

The lead gangster's Intimidation counts, not the squad's total, so send your best intimidator in front. A business
your gang runs cannot be extorted. A shop that a rival protects adds a contest between the two gangs' influence and
the owner's feelings about each.

Once a shop pays, remember to collect: protection money only comes in through Collect Protection.

## 185, order 21 | Raid

Once inside, the leader's Business and the shop's last profit decide the cash, not the number of men. Goods taken
depend on the shop's stock and free space in your vehicles.

A raid lowers the block's land value. Raids rank in the middle of the police's list, so with busy detectives many
raid cases wait a long time.

## 186, order 20 | Kidnap

Numbers, weapons, whether they recognise your men and police nearby all matter. In an unarmed struggle with a rival
squad, both sides add their Fists and a random roll.

A kidnapped rival can be questioned on the Prisoners report. It is the main way to learn who a rival's lawyer
and accountant are.

## 187, order 22 | Spy

(none: our notes found no separate action for this order)

## 188, order 27 | Smash up

Damage depends on the building and a random roll; the men's Fists matter. Nearby police can stop your men getting
in or delay them. There is no guard test as for a bomb.

The owner's business takings suffer until it is repaired, so it is a cheaper warning than a bomb or a fire.

## 189, order 24 | Assault (hood order)

Against a shopkeeper, the leader's Fists count most, with less and less help from each extra man. Against people
in the street, numbers, police nearby and the weapon each man uses decide it.

## 190, order 28 | Torch

Your arsonist must match the strongest guard inside. A rival guard's Stealth counts, or an officer's full rating.
Police nearby can stop the entry or delay the throw.

Fires are high on the police's list of cases, just after bombings.

## 191, order 25 | Bomb

Take a bomb along: the job needs one. Your bomber's Explosives must match the strongest guard on site, where a
rival guard counts with his Stealth and an officer with a reduced rating. Police nearby can stop the entry or delay
the throw.

In OpenGOC a cancelled or retried job puts the bomb back in the right stock.

## 192, order 26 | Kill (hood order)

On the street, shooting decides it: Firearms, range and luck. If the men have no gun the job becomes an assault. A
shopkeeper inside is killed by a separate action after the men get in.

A rival in hiding has to be found first: your men take the order without an address and can come back empty-handed.
Tail him first if you can.

## 193, order 23 | Ambush

Check weapons when you plan it. The men pick spots in the area at random and wait for rival members to come by.

Your diplomacy stance decides whom they attack: at War every member of that gang; at Aggression, or Cease Fire, it
depends on how much your men dislike that gang (at Cease Fire mostly on your own ground); at Peace or Alliance
nobody.

Ambushes are the first cases the police give a detective, so expect attention afterwards.

## 384, order 6 | Buy premises

There is no skill test. Check the price, that your men can get there, and whether a rival controls the site. The
purchase is settled with the week's results, not when the men arrive.

## 385, order 9 | Set up business

The lot must still be empty and reachable, and setting up takes some weeks. The manager's Business and Organisation
decide its income later.

In OpenGOC the type list shows ten names at a time with a count, and the mouse wheel scrolls it, so the last
illegal business type is no longer hidden.

## 386, order 2 | Run business

No skill test to arrive, but the manager's Business and Organisation decide much of the weekly takings. They count
far more for an illegal business than for a legal one.

A strong manager also makes an F.B.I. case against the business less likely.

## 387, order 7 | Collect protection

The men visit protected shops that have not paid yet. The fee, any arrears and how much money the shop has decide
the take. It is not a new threat.

Owners who refuse are listed on the clipboard's Won't Pay Protection page. In OpenGOC that list shows last week's
refusals (in the original it was always empty).

## 388, order 5 | Adjust protection

No visit is needed: the level you set applies to the eligible shops in the blocks you pick. The card's arrows
choose the level.

## 389, order 31 | Export

A suitable vehicle at the warehouse, its trip to the docks and a successful unload all matter. Goods that your
businesses cannot hold pile up in your warehouses, and this is how you turn them into cash.

The more crates you sell in one week, the lower the price per crate, so steady exports pay best.

## 390, order 8 | Donate

Pick a church or orphanage. The card quotes a price based on local land value. Your team has to reach the building
and get inside. At week end a donation lowers hostility among local owners and some officials, without raising fear.

If you enable donations to schools and hospitals in Game Rules, pick one on the map or under Buildings > Municipal.

## 391-392, order 1 | Guard business

The guards stay on the site for the week and fight anyone who challenges them. Against bombs and fires the
attacker has to match the strongest guard, so one good guard is worth more than several weak ones.

## 393, order 14 | Patrol

The patrol walks to random points in the area and uses a car if it has one. It fights rivals it meets according to
your diplomacy stance.

## 394, order 12 | Explore

Your men check the buildings they can reach in the area. Their Stealth decides whether an extra site is revealed.

Exploring is how your gang learns about buildings it does not know yet.

## 395, order 15 | Recruit

For an area: people who dislike your gang, or who are too good for your gang's size, will not join.

For a named person: the recruiter's Intelligence faces the person's dislike of your gang and his loyalty to his
current gang.

A skilled hood also turns down a recruiter who is not smart enough, so send your most intelligent man.

## 396, order 0 | Go to

The squad must be ready; distance and a car affect the journey. The men stay outside the building.

## 312 | Cancel order

Deletes this job. A bomb set aside for it goes back to the stock.

## 313 | Priority order

A priority job goes first in the lieutenant's week. Priority can also get a squad past a rival group that would
otherwise block it, and let it take on a larger group. It does not guarantee a win.

## 314 | Public or private

A private job is done inside the building. Witnesses are searched for in a smaller area around the door than for a
job done in the street, so fewer people see it.

## 315 | Wait

The squad waits at the start until you tell it to go on, so you can time several jobs together.

## 316 | Confirm order

Stores the job and books its time. A confirmed job can still be changed: open it again and press Edit.

## 317 | Manpower

More men give you more fighters if it comes to a fight, but they do not add their skills to every check. A raid's
take, for example, depends on the leader, not the head count.

## 318, 319 | Previous and next job card

Steps through this lieutenant's jobs.

## 320, 331 | Repeat or retry

Repeat keeps the job for next week too. On a failed job in Last Week's Orders, Retry gives it again.

## 321, 330 | Edit order

Re-opens a confirmed job. To drop one block from an area job: Edit, click the block on the City Plan, then confirm
again. Cancelling out of Edit cancels the whole job.

## 322 | Recipient

The member who received the job.

## 323 | Order type

The kind of job. With help on, the order's name explains which ratings it uses.

## 343-353 | Planned areas

Shows on the map the blocks already chosen for this kind of job, so two lieutenants do not work the same blocks.

## order 3, order 4, order 10, order 11, order 30, order 32-35 | Internal orders

(none: these are internal steps or staff jobs, not jobs you give)

## order 13 | Lie low

The trip needs a usable route. If there is none, the order can end without a failure report.

## order 16 | Return to base

The man walks or drives back to headquarters. Use it before giving a manager a different job.

## order 42, order 43 | Back to crime and leave the election

Back to crime ends your gang's clean period at once. Leaving the election takes your boss off the ballot and stops
the weekly campaign cost.

## order 44-60 | Illegal business types

These are business types, not separate jobs. The manager's ratings decide the income, and a strong manager makes an
F.B.I. case less likely.

# Fronts

## 194, 195 | Accept or reject a front

An illegal business works behind a legal one, its front. Which shop you choose matters: a good match cuts the
business's suspicion the most, a fair one cuts it less, and a poor one is no better than having no front. The front
only helps while it's open and in working order. Its profit makes no difference to the cover.

Each week the F.B.I. may open a case on a racket. It weighs the business's own suspicion level and how fast your
gang's suspicion grew against the Business and Organisation of the man who runs it, so a strong manager is the best
protection. Money your accountant has hidden but not yet laundered also raises the suspicion of your illegal
businesses.

## 196-204 | Front position

(none: these only pick one of the neighbouring lots; see Accept Front)

# The eleven ratings

## 205 | Selected hood

The hood whose ratings are shown. Hover a rating for the jobs that use it; with help on, click it for more.

## 206, rating 0 | Intelligence

The most widely used rating:

- recruiting: smarter recruiters get better hoods to say yes;
- spotting and tailing people, against their Stealth;
- bribes (with Intimidation for a hood's bribe);
- your lawyer: bribing officials, hiring police and the defence at a trial;
- your accountant: how much tax he hides, how fast he launders it and how long the F.B.I. leaves him alone;
- being picked: a lieutenant adds it to the skills he wants for the job.

Intelligent members also ask for more pay.

## 207, rating 1 | Organisation

A lieutenant looks for it when he picks men for quiet jobs. A business manager's Organisation, together with his
Business, decides much of the weekly takings, and makes an F.B.I. case against the business less likely.

## 208, rating 2 | Business

The raid rating: once inside, the leader's Business and the shop's last profit decide the cash. For a manager,
Business and Organisation together decide the takings, much more so in an illegal business than in a legal one.

## 209, rating 3 | Firearms

Shooting in the street: range, the target's defence and luck decide each shot. Firearms ratings also settle the
fights when your men force their way into a building. The lieutenant gives his guns to the men with the best
Firearms for the most dangerous jobs.

## 210, rating 4 | Fists

Bare hands and clubs: assaults (against a shopkeeper the leader's Fists count most), unarmed kidnappings and the
damage of a smash-up. Your lieutenants' best Fists also decides how hard a prisoner is beaten.

## 211, rating 5 | Knives

Close combat with a knife, in the street or during an assault.

## 212, rating 6 | Arson

Setting fire to a building: your arsonist has to match the strongest guard inside. It also affects the fire damage.

## 213, rating 7 | Explosives

Bombing: your bomber has to match the strongest guard on site. It also affects the blast damage.

## 214, rating 8 | Intimidation

Demanding protection (the lead man's rating counts), threats (the squad's ratings are added), a hood's bribe
(together with Intelligence) and getting into a club while tailing. While you hold a prisoner, your gang's best
intimidator is what makes him talk.

## 215, rating 9 | Driving

Our research found no job that goes faster with a better driver. Driving still counts in a hood's average rating,
which affects whether he will join a small gang, and in his pay.

## 216, rating 10 | Stealth

Exploring (whether an extra site is found), the fight when your men get into a building (the best Stealth in the
group helps), defending in a fight, staying unseen, and fewer witnesses after a crime. A target's Stealth also works
against people tailing or spotting him.

# Clipboard: people

## 230, 236 | Police officers

The city's police. Officers on patrol interrupt jobs nearby; detectives work on cases. The police may put up to a set
number of detectives on cases each week (40 in the original; 60 or 80 with the Detectives game rule).

## 231, 287, 362, 366, 484 | Police on your payroll

Officers your lawyer hired with Employ Police. An officer on your payroll who investigates a case against your gang
drops it. They are paid every week.

Do not overdo it: once a gang has a very large police payroll, the F.B.I. starts removing some of them every other
week, and those leave hating your gang.

## 232 | Police investigating your crimes

The detectives working on cases that name your men. In OpenGOC your lawyer can bribe one through Bribe Officials:
if he accepts, his case is dropped.

## 233 | Sack police

Takes the officer off your payroll. He no longer covers for your gang.

## 234 | Close rolodex

Closes the person cards.

## 235 | Dignitaries

The mayor, the police chief, the F.B.I. head, judges and attorneys. Only your lawyer can bribe them.

## 237, 251 | F.B.I. agents

The F.B.I. works without witnesses. It raids the boss of a gang whose suspicion has grown too high, chases wanted
hoods and accountants who evade tax, and looks into rackets and businesses holding stolen or counterfeit goods.

## 238 | Gang members

Members of all gangs that your gang knows. You learn them by sighting, from snitches, from prisoners who talk and
from the weekly Most Wanted list.

## 239, 259-262, 289 | Charity and religion

Church leaders, the orphanage and soup kitchens. Donate accepts churches and orphanages, not soup kitchens.

## 240, 263, 290 | Reporters

The newspaper's people.

## 241, 264, 291 | Business owners

The owners of the city's businesses, the people your protection jobs deal with.

## 242, 268, 292 | Citizens

Ordinary people. Any of them can become a witness to your crimes or sit on a jury.

## 243, 293, 402 | The mayor

Bribed by your lawyer, the mayor becomes friendlier to your gang. An election can replace him; if your boss wins,
he becomes mayor.

## 244, 294, 403 | The police chief

Bribed by your lawyer, he becomes friendlier to your gang. If he dies, a new chief takes over the whole force at
once.

## 245 | The F.B.I. head

His skill drives every F.B.I. investigation. If he dies, the new head starts with no cases against any gang and
every gang's F.B.I. suspicion back at zero.

## 246, 295, 404 | Judges

A judge sits on each case, the one with the lightest load. If your lawyer bribes the judge on a case, the case is
dropped.

## 247, 296 | Judges on your cases

The judges sitting on cases against your men. Bribing one through your lawyer drops his case.

## 248, 297, 405 | District attorneys

The prosecutors. At a trial the attorney's dislike of the accused's gang and his own rating weigh towards a
conviction. Each case gets the attorney with the lightest load.

## 249, 298 | Attorneys on your cases

Bribing the attorney on a case shows you its witnesses and jurors, which then appear on the clipboard.

## 252 | Gang leaders

The rival bosses. Killing a boss can end his gang if no one takes over.

## 253 | Rival accountants and lawyers

Snitches never sell these names. The ways to learn them are a kidnapped member of that gang who talks, and the
weekly Most Wanted list.

## 254-257 | Known members of a rival gang

The members of that gang your gang knows about, from sightings, prisoners, snitches and the Most Wanted list.

## 258, 463, 477 | Unattached gangsters

Hoods who belong to no gang. They can be recruited, by you or by the rival gangs.

## 265 | Won't pay protection

Owners who refused your Collect Protection order. In OpenGOC this shows last week's refusals; in the original it was
always empty. The list is not saved: after loading a game it is empty until the next week ends.

Persuade them with Intimidate or Extort.

## 266 | Jurors

The jurors on cases against your men. You only see them after your lawyer bribes the attorney on the case.

A jury is drawn from the city's citizens. Their dislike of your gang weighs towards a conviction, so jurors who
dislike you less help your men.

## 267, 270, 480 | Squealers

People who tip off the police about your gang. A tip makes a case's evidence a little stronger, and a squealer who
refuses a bribe reports it.

## 269 | Witnesses

The witnesses on cases against your men, visible after your lawyer bribes the attorney.

A police street case can only be solved while it has a witness, and each witness makes its evidence stronger. A
witness who dies or drops out weakens the case.

## 286 | Bribed dignitaries

Officials your lawyer has bribed.

## 288 | Bribed gang members

Rival members your men have bribed.

# Clipboard: buildings

## 271-285 | Building lists

Pick a group (commercial, industrial, residential, municipal, charity, illegal, empty land), then narrow it by whose
territory it is in, or by the ones you own or protect. Only buildings your gang knows are listed.

In OpenGOC each page shows the ten names that fit, a count tells you where you are, the mouse wheel scrolls and
typing a name jumps to it.

## 309 | Close clipboard

Closes the clipboard. When it was opened to pick a target, the job card is still waiting.

## 310, 311 | Scroll the list

In OpenGOC the mouse wheel does the same one name at a time, and the count under the arrows shows which names you
see.

# Lawyer and accountant pages

## 299 | Your lieutenants (audit)

Pick the lieutenant whose books the accountant should check.

## 300 | Your businesses (audit)

Pick the business whose books the accountant should check.

## 301-305 | Business types to set up

The kinds of business you can build on an empty lot. Illegal ones need a legal front.

In OpenGOC the list pages by the ten names that fit, shows a count and scrolls with the mouse wheel, so no type is
hidden.

## 306-308 | Recruit what kind of person

Choose whether the recruiter looks for accountants, lawyers or hoods. Each kind is found at its own sort of
building.

## 324, 355 | Lawyer or accountant

Your gang has at most one of each. Without a lawyer your defence at trials is weaker and you cannot bribe officials;
without an accountant your tax cannot be evaded and the F.B.I.'s suspicion of your gang grows faster.

## 325, 356 | Sack lawyer or accountant

He leaves your gang. You then need a new one through a Recruit order.

## 326, 357 | Kill lawyer or accountant

He is killed by your gang. Every member loses loyalty, the other adviser fears you more, and every lawyer or
accountant for hire comes to dislike your gang, which makes the next one harder to hire.

## 328, 329, 424, 428 | Give to the lieutenant

Hands one car or weapon to the lieutenant shown on the left. His men use it this week; cars come back to
headquarters at the end of the week.

## 332, order 41 | Bribe officials

Your lawyer must reach the official. His Intelligence faces the official's attitude to your gang. A refusal makes
the official dislike your gang more, and a squealer reports it as a crime.

When it works:

- a detective drops the case he is on (OpenGOC lists the detectives on your cases);
- a judge drops the case he sits on;
- an attorney shows you the witnesses and jurors of his case;
- anyone else dislikes your gang less and fears it more.

## 333, order 38 | Employ police

Your lawyer walks around the area you pick looking for an officer not yet on your payroll. If the officer's dislike
of your gang (less his fear) is above the lawyer's Intelligence he refuses; otherwise he drops a case he has on your
gang and he and his squad join your payroll.

## 334, order 39 | Go straight

Your clean period only starts when your net worth is high enough. Each week it goes on unless your lawyer is under
arrest, a police case against your men is solved or in court, or you still run most kinds of illegal business; any
of those sets it back to the start.

In a free game, staying straight for a few weeks wins the game.

## 335, order 40 | Run for office

Your lawyer can enter your boss in an election while it is in its early weeks, if your territory is large enough
and you can pay the campaign. The campaign costs a share of the land value of all your blocks every week; if you
cannot pay, your boss drops out.

Votes come from your blocks where people do not dislike your gang, plus blocks bought with your campaign offices.
In a free game, winning makes your boss mayor and wins the game.

## 336 | Risk

(none: our notes do not yet establish how this figure is worked out)

## 337 | Popularity

Your share of the vote in the running election. It is worked out from your blocks and how much their people
dislike your gang, so lowering hostility in your territory raises it.

## 338, 339 | The other candidates

The two ordinary candidates. Neutral blocks vote between them according to how people feel about the gangs.

## 354, 479 | Most wanted

The most suspected people in the city who are not under arrest. Everyone on the list becomes known to every
gang, so a man here is easier for rivals to find. A hood's suspicion grows with serious crimes and with dropped
cases against him, and falls a little each week.

When a hood's suspicion gets very high the F.B.I. may make him wanted, and wanted men can be arrested and held.

## 359, order 37 | Evade tax

A switch, not a trip. While it is on, your accountant hides part of each week's tax, more the smarter he is. The
hidden money then has to be laundered through your legal income, and the more is still waiting to be laundered, the more suspicion falls on
your illegal businesses.

If the police or the F.B.I. hold him while he is wanted, his records become tax-evasion cases, a new one every
week he is held. These need no witnesses.

## 360 | Finances

Income, wages, tax, the money in the safe, assets and total wealth. The money in the safe is your cash in hand, not
this week's profit, and a business can show a loss as a negative number.

## 361 | Bribes report

Everyone your gang has bribed and what was paid.

## 363, 367 | Tax evasion report

What your accountant hid in recent weeks. Money not yet laundered raises the suspicion of your illegal businesses,
so keep your legal income up.

## 364, 368 | Audit report

The result of last week's audit. A manager skims only when he dislikes your gang and is paid less than he asks; a
pay rise usually stops it.

## 365, order 36 | Audit

Your accountant has to reach the lieutenant's or the business's premises, and the check takes time. Pick a target
from your own lieutenants or businesses.

## 481 | Crimes report

Your men's crimes of last week. Each one is a police case that may get a detective, depending on how serious it is
and how many detectives are free.

## 482 | Election campaign

How the vote stands, with the two ordinary candidates and any gang bosses. The highest share when the election ends wins.

## 483 | Legal proceedings

Where each case against your men stands: waiting for a detective, being investigated, solved, in court, decided or
dropped.

- A police street case can only be solved while it has a witness.
- With OpenGOC's default rules an arrested man named in an open police case goes to trial.
- While a man waits for trial he may give his partners away if his loyalty is low compared with the detective's
  skill.
- At the trial, the evidence, the jury's and the attorney's dislike of your gang and the attorney's rating face
  your lawyer's Intelligence and luck.
- A convicted man goes to jail and leaves your gang. A convicted boss ends your game.

# Resources and recruits

## 400, 430 | Vehicles

Cars carry a squad and change how far it can go in a week's time. Cars handed to a lieutenant come back to
headquarters at the end of each week.

Our research found no job that goes faster because of a better driver; what matters is having a car at all.

## 401, 426 | Weapons

Guns matter in every fight: without one, a Kill job against someone in the street turns into an assault. For an
Ambush or a Kill the planning check compares the number of weapons with the number of men. Bombs are needed for the
Bomb job and come back to stock when that job is cancelled.

The lieutenant hands his guns to the men with the best Firearms for the most dangerous jobs.

## 423, 427 | Move or sell

Shows what you would get for this item. Selling turns spare equipment back into cash.

## 425, 429 | Market

Buy and sell weapons, explosives and vehicles for the lieutenant shown on the left. The price and your cash appear
on the money clip before you decide.

## 431, 432 | Accept or reject the price

Accepting pays (or receives) the money straight away.

## 406-414 | People for hire

People your Recruit orders found. Each asks for a wage, and hiring pays exactly that. Compare their ratings with
what you need: a raider with Business, a collector with Intimidation, a gunman with Firearms. An accountant or lawyer
should above all be intelligent.

## 415-417, 419 | Hire

Hiring puts the person in the pool, in the shown lieutenant's team, or makes him a new lieutenant (at a higher
wage). Hired people start on what they ask for, so their loyalty grows from the first week as long as you keep paying
it.

# The newspaper

## 112, 434-442 | Newspaper pages

Last week's news, page by page: business deals, arrests and trials, crimes, charity, deaths and politics.

The crimes and deaths pages are a cheap way to follow the rival gangs. Court reports name the accused and the
victim separately in OpenGOC.

# Graphs

## 443 | Overall power

Each gang's share of the city's power. Power is made of cash, the number of people in the gang and territory.

## 444 | Assets

Each gang's net worth: cash, plus the value of its businesses and land, plus half the price of its weapons and
vehicles. Some scenarios are won on net worth.

## 445 | Territory

Blocks held by each gang. Some scenarios are won on blocks, and territory is also where election votes come from.

## 446 | Manpower

The people in each gang. Bigger gangs attract better recruits.

## 447 | Loyalty

The average loyalty of each gang. Loyalty rises when members are paid what they ask and falls fast when they are
not; members with very low loyalty desert.

## 448 | Crimes

Crimes committed by each gang. Every crime is a police case, and serious ones also raise the suspicion of the men
who did them.

## 498 | Suspicion

How suspicious the F.B.I. is of each gang. It grows each week with the gang's illegal income compared with its legal
income, more slowly with a smart accountant, and falls a little each week. When it gets too high, the F.B.I. raids
the gang's boss.

## 449-452 | Graph style

Switch between a line and a bar graph, and between your gang alone and all gangs.

# Game options

## 453-458 | Save and load

Two of the slots are the autosaves, written by the game in turn as you hit the streets. Saving over a slot
replaces what was there, so keep important games in a slot of their own.

## 485, 497 | Quit

Leave the game. Save first if you want to come back to this week.

## 486, 499 | Volume

Sound and music levels. The test button plays a sound at the chosen level.

## 487-494 | Music and sound switches

How the music tracks are played, where the ambient sounds play, and muting sound or music.

## 495 | Restart this city

Starts this city again from its beginning. Everything since then is lost unless you saved it.

## 496 | A new city

A new city. This game is lost unless you saved it.

# Diplomacy

## 459-462 | Rival gang

What your gang knows about this rival: its members (sortable by rating like your own pool) or where they are on the
map.

## 467-471 | Stance

Your stance tells your men how to treat that gang's members on sight:

- War: they attack any of them;
- Aggression: they attack those of that gang they dislike;
- Cease Fire: only those they dislike strongly, more readily on your own ground;
- Peace and Alliance: they never start a fight.

Rival gangs react to your stance: if you are more hostile than they are, their hostility rises; a calmer stance
lets it cool. A computer gang only plans attacks on a gang it is at Cease Fire, Aggression or War with, and its own
stance follows its hostility. The computer gangs never choose an alliance by themselves.

## 464-466 | Snitches

Snitches know hoods, gangsters and lieutenants, never
lawyers or accountants. Each knows more about some gangs than others.

To buy: pick a snitch, choose the gangs you want with the buttons under the picture, then check the price.

## 472 | Map or members

Switches the right page between the rival's members and the map. With the map, pick a name to see where he is, if
your gang knows.

## 473-476 | Information on a gang

Tells the snitch which gangs you want to hear about. The marks only record your choice; nothing is paid yet. If the
snitch knows nothing about your choices, there is no offer.

## 478 | Accept offer

Pays the snitch, and what he knew about your chosen gangs becomes known to yours.

# Views, windows and lists

## 500 | City Plan view

Right-drag to scroll. In OpenGOC the mouse wheel zooms between the views, centred on the pointer.

## 501, 111 | Rooftop view

Right-drag to scroll. A building's roof opens its window. In OpenGOC the mouse wheel zooms between the views.

## 502 | Street view

Click one of your people to select him and open his window, then use the order column for a direct order. Esc
clears the selection.

## 503 | Edit box

Type to change the text. In the clipboard, typing a name jumps the list to it.

## 504 | Drop-down list

Pick an entry from the list.

## 505 | Clock

The week runs from the start of the working week to its end. The shoulders change the speed; while time runs fast,
new messages slow it back down unless you filter them in the message log.

## 518-522, 546, 547 | Gang member lists

Your people and what each is doing. Click a name or an order to follow that person in a window.

## 523 | Not available

(none: this control does nothing at the moment)
