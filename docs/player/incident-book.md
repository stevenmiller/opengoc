# Incident Book

A notebook of the trouble you may have missed. It writes down attacks, losses and arrests as they happen and sums up each week when it closes. Reading it never changes the game.

Enable **Advanced → Extras → Incident Book (GU50)** in the launcher, or start with `--fix-bug GU50`. It starts off. Original behaviour and multiplayer do without it.

## Reading a week

Press **N** or click the small tab at the bottom left of the organiser or in the city toolbar. The clock waits while you read. The number on the tab counts new trouble since you last looked. While you type in a text box, such as a crew's name, N is a letter: click the tab, or press Enter first.

The left page lists one week in three parts. The right page tells the whole story of the report you pick.

| Part | What goes there |
| --- | --- |
| Trouble | Attacks on your people and property, deaths, arrests, kidnaps, raids, war, convictions and missed wages |
| Needs attention | Open police files, rising FBI suspicion, shops that refused you, jobs not done, businesses in trouble, pay demands, people who left, and how much you can spend before payday when money is tight |
| For the record | Your own attacks and kills, the week's books, and matters that have not changed since last week |

A red dot marks a report you have not seen. The book opens at the first new trouble of the latest week. If the arrow to earlier weeks has a red frame, there is unread trouble further back.

Scenario selection compares income with wages. The book estimates what you can spend before payday by adding this week's takings to cash in hand and subtracting the next wage bill. It assumes you take in the same amount again.

An attack on your shop, the deaths there and an arrest at the door a little later can all go under one title. An event more than a block away or over an hour after the last one starts a new report, and so does an attack on another building. Once you open the book, later events get a new report so you can spot them.

An attacker your people do not know stays unknown. The police and the FBI go by their agency.

**Show on the map** marks the address on a city map. If a report has more than one address, step through them with the arrows or click a pin. In the city you can also go straight there.

### Where the money went

Open **Legal shop takings** or **Racket takings** under **For the record**. The book lists shops and rackets you run at the end of the week. It leaves out headquarters and shops you only protect. The numbers match the pins on the map. When the whole profit or loss went to the gang, one figure covers both.

- **Trading profit** is what the business made after its running costs. The gang pays wages separately.
- **Kept by shop** means money went into the shop's own bank. This can happen when the shop finishes trading before your crew takes it over. A loss can reduce that bank, shown as **Shop bank change**.
- **Paid to gang** is what reached your accounts, after any money skimmed by the manager. It can include takings from earlier in the week.
- **Other entries** is the rest of that income line in the gang's books. It can include takings from orders or a business you no longer run.

For a long list, the last page shows the totals for all pages. The book records these payments when you play the week. Loading an older save without its book can recover the gang totals, but it cannot recover the individual payments.

## Rival watch

Press **Tab** to see where you stand with the other gangs. Pick one to list what your own reports say about it.

## Keys

| Key | Action |
| --- | --- |
| N or Esc | Close the book |
| Up / Down, Home / End | Pick a report or a rival |
| Left / Right | Earlier or later week. On the map, the previous or next address |
| Tab | Reports or Rival watch |
| Enter | Show on the map, then go there |
| Page Up / Page Down | Turn the sheets of a long report |
| F | Full Intelligence, only with the cheat below |

The mouse wheel moves through the list on the left page, turns the sheets on the right one and steps through the addresses on the map.

## Full Intelligence (CHEAT) · GU51

**This gives an unfair advantage.** It is meant for finding out why something happened. It shows:

- who was behind an attack when your people do not know
- the evidence and witnesses in police files, a federal case in preparation and a raid on its way
- who is about to walk out on you
- which of your addresses each rival has, and who found them, when and how

Tick **Full Intelligence (CHEAT)** under **Advanced → Extras**. This also ticks the Incident Book. From the command line use `--fix-bug GU50,GU51`. Neither `--fix-bugs` nor `fix_bugs = "all"` includes it.

The book still opens on your own reports. Press **F** or the red button to see everything, and again to go back. A **CHEAT MODE** stamp marks these pages and maps, and closing the book switches them off.

In Rival watch, F lists the addresses a rival has. An address known before the book was started shows **No record**, because the game saves who knows an address but not who gave it away. A rival who knows the front beside your office has not found the office.

## Saves

The book is kept in a file of its own in **Incident Books** beside your saves. Copy that folder with your saves to keep the notes. The saved game itself is unchanged and does not need the book. The file also holds the private facts, so it can contain spoilers even with the cheat off.

A manual save's book has the full filename of the save with `.json` added. If you rename the save outside the game, rename its book to match. The weekly autosaves use `weekly.011.json` and `weekly.012.json`. The book only opens with the exact save it belongs to.

If the book is missing, damaged or belongs to another save, a new one starts with whatever the organiser still has on last week. If the book cannot be written, your game still saves. Try a new slot to keep your notes.

It holds the latest 4,096 reports and drops the oldest first. Books from earlier versions still open.
