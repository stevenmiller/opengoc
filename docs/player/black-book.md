# The Little Black Book

A short book of things the game never tells you, handed down by the boss before you. In the organiser, click the small
black book in the top-left corner. The X closes it. Esc leaves a search first, then closes the book.
Reading it never changes your game.

Work in progress: the book is not offered in the launcher yet while it grows into a fuller guide. Testers can start the game with `--fix-bug GU47`.
**Use original behavior** hides it too.

It has five sections, each with a pencil sketch by the old boss himself. Click a name at the foot of the left-hand page,
or use the left and right arrow keys, to flick between them:

- **Fronts**: which shops hide which operation, and which operations a shop hides.
- **Raids**: whose skills count in a raid, and what for.
- **Jobs**: the skill behind each job, and whether it is the leader's or the whole crew's.
- **Which job?**: when to use Extort, Intimidate, Assault, Raid, Smash up, Torch or Bomb, why that one and why not another.
- **Lieutenants**: who to promote, who he sends on a job, how to choose the man yourself, and how to keep him loyal.

Pick a line on the right-hand page to read more about it. When a sheet holds more than it can show, use its brass arrows
or the mouse wheel. The organiser's tabs still work: a click on one closes the book and goes there.
To judge a shop you already run, see [how to judge a front](fronts.md).

To look up a business, open **Fronts** and start typing its name, or click **Find a business**. Type the start of a
word or at least three letters from the middle. Capitals don't matter. If nothing matches all your words, the book
tries them separately. The sheet below shows which rackets the ringed business hides well or fairly well.
Click another name or use the up and down arrow keys. Esc or the red cross takes you back to the operations.

The advice follows your game. Where a fix or a game rule changes what works, the book says what is true with your
settings: whether a threat gets a witness off your case, whether a smashed shop opens again, whether you can use a bombed
lot, and whether a refusal can tip off the police.

## How this file works

The game shows the text below the line `# Pages`. Each page starts with `## key | title`, and the pages come in the order
they have here. A line starting with `> ` is the old boss's remark at the top. A paragraph with a `**bold**` start is a
tip on the notepaper, its start shown in colour. The other paragraphs are written on the page itself.

A table is the right-hand page: `### ` is the question above it, each row a line to pick. The first two columns show in
the list; a click shows the whole row. The page with the key `fronts` has the operations and the search there instead.

Where the advice depends on a switch, write both: `{GW15: words with it on // words with it off}`. The id is a fix, an
Extra or a game rule of the [bug register](../BUGS.md), in capitals. Leave out `//` and what follows to say nothing when
it's off. It can stand in any line below, but not inside another one, and without a `|`.

Write skills by their names in the [order guide](order-skills.md#reading-a-hood-card). The book shows them as the hood
card of the game you play with spells them.

Keep shop names and figures out of this file. Shops, ratings and suspicion are read from the game you play with, so mods and
independent mode show their own. `{housing}` stands for the operations that housing hides. A tip that uses it is left
out when there are none.

An asset pack can replace pages, or add its own, with a `Help/black-book.md` in the same format. A page it leaves out
stays as it is here. Keep the text short enough to fit the paper; longer ones have to be scrolled.

# Pages

## fronts | Fronts

> Every racket needs a respectable face, kid.

**Poor cover is no cover.** It leaves as much suspicion as no front.

**Keep it standing.** While a front is wrecked, it hides nothing.

**Housing is fair cover for** {housing}.

**Never mind the profit.** A shop that loses money can still hide a racket.

**Dodging tax?** It can raise suspicion on all your rackets.

## raids | Raids

> I robbed half this city before you could shave.

On my first raid I put my best Firearms man in charge. We won the fight and came home with half the money.
Next time I sent my best Business man in first, with that same good shot at his back.

**Let Business lead.** Break ties with Stealth.

**Put his name on the job.** Your lieutenant looks for brains and fighting skills on a raid.

**Bring good shots.** Leave room in the car for goods.

**Don't rob a shop two weeks running.** It earns nothing the week you raid it.

### Which skills count?

| Skill | Whose | What it does |
|---|---|---|
| Business | The leader's | No profit last week, no cash. A man with no Business takes about half the profit. An expert can take up to the lot. Extra men add no cash. |
| Firearms | Each fighter's | Inside, your men fight rivals or police one at a time. Each uses his own Firearms, whatever he's carrying. Luck counts too. |
| Stealth | The best in the crew | One quiet man can improve the odds for every fighter on your side. |
| Stealth | The leader's | He can cut down the witnesses to the raid. Stealth alone won't shake the last one. A detective needs a witness to solve it on his weekly check. |

## jobs | Jobs

> Send the right skill, kid, not your best friend.

The leader is the man at the door. Your lieutenant leads if he's there. On a big patch the men can split into
separate crews. Each has its own leader. Only the men with him count on that visit.

**Extort counts the leader alone.** Give each round a good talker.

**Intimidate counts the crew.** Send them together to one holdout.

**Recruit counts the leader alone.** Send your clever men on separate rounds.

**Driving?** I've seen no sign it gets a job done faster.

### What's the job?

| Job | Skill | Whose | Good to know |
|---|---|---|---|
| Extort | Intimidation | The leader's alone | He has to overcome the shopkeeper's hostility. Fear helps. Extra men add nothing to the demand. |
| Intimidate | Intimidation | The leader and his men, added up | Fear helps here too. {GO5: A witness who gives in drops out of the case. // A threat won't get a witness off your case. Try a bribe.} |
| Bribe | Intimidation + Intelligence | The leader's, added up | You pay only if he accepts. A bribed witness drops out if the case names one of your gang. |
| Assault | Fists | Leader and three best helpers | Against a shopkeeper the leader counts most. Each helper counts less in turn. On the street a man with a knife uses Knives. |
| Smash up | Fists | Each thrower's outside, the leader's inside | A stronger arm can do more damage. Police nearby can delay a throw or stop you going in. |
| Torch | Arson | The leader's | He must at least match the best Stealth among rival hoods there. Police on the spot count as guards too. |
| Bomb | Explosives | The leader's | Same test as Torch, but police count for less. Even a failed throw from the street costs a bomb. |
| Kidnap | Fists | Both crews, each added up | If your man is unarmed and takes on a rival squad, both sides get a roll. A tie goes to the kidnapper. |
| Recruit | Intelligence | The leader's alone | Hostility hurts. On a round, a bigger gang can attract more skilled hoods. Approach a rival hood directly and his loyalty counts too. |
| Explore | Stealth | The leader's | At a front, high Stealth helps him uncover the racket behind it. A more suspicious racket is easier to spot. |
| Run a shop | Business + Organisation | The manager's | Both help income. They carry more weight in a racket than in an honest shop. |

## choosing | Which job?

> Do you want his money, or do you want to hurt a rival?

For protection money, try Extort first. If he refuses, come back with a crew to Intimidate him. Save Assault for the
stubborn ones. Once he's yours, send a collector.

To shut a shop, use Smash up, Torch or Bomb.

**Watch who runs it.** You can take protection from a rival, but you can't Extort a shop his gang runs.

**He hates you?** Fear can still swing it. {GTIP: A refusal won't tip off the police. //
If he refuses, he may tip off the police.}

**Word gets round.** Violence scares nearby shopkeepers, especially the ones who pay you.

### When do I use it?

| Job | Use it when | Why this one? | Why not another? | What it costs you |
|---|---|---|---|---|
| Extort | It's your first visit | If he agrees, he pays now or owes the fee if he's short. | To oust a rival, both gangs' influence and the shopkeeper's feelings count too. | {GTIP: No tip on refusal. // He may call the police if he refuses.} Collect again later. |
| Intimidate | He refused Extort | A crew can scare a man your leader can't. Area orders skip shops marked as refusals. | It can win a free shop, but can't take one from a rival. | No cash now. {GTIP: No tip on refusal. // A refusal can bring a tip.} |
| Assault | Threats don't work | Fists can win a free shop however much the shopkeeper hates you. | The shop stays open. Beating him won't take it away from a rival. | You risk a police case even if you fail. You still have to collect. |
| Raid | You need cash now | You can take up to last week's profit in one go. | A raid pays once. Protection gives you a chance to collect week after week. | The shop loses this week's income and the man running it resents you. |
| Smash up | You want it shut | The shop loses income during repairs. {GW15: A shopkeeper can reopen when repairs end. // A shopkeeper can finish repairs and still stay shut.} | No bomb needed. There's no test against the guards' Stealth. | You risk a police case. There may still be cash in the till. |
| Torch | You want more damage | Fire damage usually takes longer to fix than smashed windows. A rival gang can pay for repairs and reopen. | It saves a bomb, but the guards can foil you. | You risk a police case and the fire can hurt people inside. |
| Bomb | You want it gone | An ordinary shop hit by a bomb comes down at week's end. {GX18: Wait for the lot to clear before buying or building. // A marked lot can still block your men from buying or building after cleanup.} | Smash up and Torch leave the building standing. | A bomb and the risk of a police case. |

## leaders | Lieutenants

> Clever isn't always best, kid.

Your lieutenant can send a clever man with a weak voice to Extort a shop. Brains help him get picked. Only his
Intimidation counts at the door.

Want your own man to lead? Open a new job card and click his name in the team list.

**Click the name first, then add the crew.** The click sets the crew back to one.

**Want a pair?** On a single job with a named leader, ask for three if the card allows it.

**A name ties him up for the week.** Put him on several jobs by name.

**Mind the mix.** Rough work on the same schedule can put a fighter on a talking job.

### What do you want to know?

| Question | Answer | Why? | What to do |
|---|---|---|---|
| Who do I promote? | A loyal man | You can pick a hood from the team list to lead a job. You can't pick the lieutenant that way. | Keep specialists you want to name in the ranks. Promote a man you'd trust to lead if needed. |
| His own skills? | Close calls | His Intelligence and Organisation can cut the guesswork. He adjusts every man's score alike, so rounding can settle a close call. | Neither adds to another man's skill at the door. Give him skills for jobs he may lead himself. |
| Who does he send? | Brains help | He weighs each man's Intelligence with Intimidation for Extort, Intimidate and Bribe, fighting skills for rough jobs like Raid, and Business and Organisation for Recruit and Explore. | Name the man with the skill the job actually needs. |
| Who joins his team? | Up to nine hoods | That's nine besides the lieutenant. A big area can break into rounds, each with its own leader. | Give each protection round a good talker and each recruiting round a clever man. |
| Does he go too? | If needed | He can fill in when he runs out of men. If he joins a crew, he leads it. | Watch his own skills if you send the lot on one job. |
| Will he stay loyal? | Pay helps | Full pay builds loyalty. A small shortfall can leave it unchanged. Pay well below his demand and he can sour enough to quit. | Keep up with his demands. Killing your own men hurts loyalty across the gang. |
| Is he robbing me? | Check his pay | If his hatred outweighs his fear by enough, short pay can cost you part of his team's takings. | Meet his demand to stop him skimming. |
| Do I demote him? | Only if you must | He and his squad go back to the pool. He keeps his pay and resents the demotion when the week starts. | Promote him again before then to avoid the grudge. |
| What if I lose him? | Check the pool | If he's killed or under arrest at week's end, look there for his available men. They still draw wages. | Assign them to another team. |
