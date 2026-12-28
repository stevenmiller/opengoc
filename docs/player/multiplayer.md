# Two people on a LAN or over the internet (early preview)

Play a whole game with a friend, on your home network or over the internet. You each control one gang with the normal organiser and street view. The computer controls the other two gangs. You can also try both sides on one PC.

## Before starting

- Use the same unmodified OpenGOC build on both PCs, with matching game data, asset mode and fix settings. Each PC needs its own local files. There are no downloads from the host.
- If the two PCs differ, joining stops with a message that says what is different: the build, Independent mode (only one PC uses the independent pack), the fix settings (it lists each fix that is on only on one PC) or the game data. Change the launcher settings on one PC so that both match, then try again.
- The connection is encrypted, and the joining PC checks that it reached the right host before it sends anything secret. Only someone with the host's current join code or invitation can join. This does not protect you against the other player: both PCs run the whole game, so play with people you know.
- If Windows asks whether to allow the game through the firewall, allow **Private networks** only for LAN play. OpenGOC never changes the firewall. Hosting uses TCP port **38421** unless you type another port. Finding games uses UDP on the same port, on the LAN only.

## Host on the first PC

1. In Windows, open **Settings → Network & internet** and look at the properties of your connected Wi-Fi or Ethernet network. Find the **IPv4 address**. Use that PC's own address, not the router's address.
2. Start OpenGOC and choose **Multiplayer**. Click **Edit this PC address** and type that address. For two windows on one computer, leave **127.0.0.1** in both instead.
3. Choose **Host**. The waiting room shows a **join code** of four groups of four letters and digits, for example `7KQ2-M4XD-9TAC-PW3E`. Tell the other player the address and the code. Stay on this page while they join.
4. A code works **once**, for **15 minutes**. **New invitation** makes a new code; the old one stops working. If someone tries many wrong codes, the host makes a new code by itself.

## Join on the other PC

1. Open **Multiplayer**. Click **Edit host address** and type the host's address. Click **Edit join code** and type the code from the host's screen (capital or small letters, dashes or not). Choose **Join**.
2. Alternatively, enter this PC's own address under **Edit this PC address**, choose **Find LAN games**, type the code, then **Join LAN game** beside the host. The list expires. Some Wi-Fi networks block discovery; use the address instead.
3. If joining fails, the page says why: a mistyped or used code, a code from an earlier game, or a host that does not answer. Check that both machines are on the same private network and not on an isolated guest network, and that both run the same build, data and fix options. A player whose game does not match is turned away, and the host keeps waiting with a new code.
4. **"The host's identity does not match"** means the PC that answered is not the one that made the code. Nothing secret was sent. Check the address. If it happens again with a fresh code, do not join: something on the network may be in between.

## Playing over the internet

There is **no OpenGOC server**. One player hosts on their own PC and the other connects straight to it. Only the host needs to change anything.

### On the host's side

1. **Forward one TCP port.** In your router's settings (often under *Port forwarding*, *Virtual server* or *NAT*), forward **TCP port 38421** to this PC's own LAN address (the IPv4 address from step 1 above). Forward TCP only. Discovery's UDP is never needed over the internet. If you use another port, type it after the address, for example `192.168.1.20:40000`, and forward that one.
2. **Allow it in the firewall, only while hosting.** When Windows asks, allow OpenGOC on the network you use, or add a rule for TCP 38421 yourself. Remove or turn off the rule when you finish playing. OpenGOC never changes the firewall or the router for you.
3. **Set the two addresses.** Under **Edit this PC address**, enter your PC's LAN address, not the default `127.0.0.1`. Choose **Host**, then **Edit invitation address** and enter the public address shown on your router's internet (WAN) status page. If both players have IPv6, you can instead use your PC's public IPv6 address in square brackets, for example `[2001:db8::20]`, for both addresses. IPv6 normally needs no port forwarding, but still needs the firewall rule.
4. Click **Copy invitation** and send the text privately to the other player through a channel you trust. Short join codes are only for private networks. On a system without clipboard support, read and type the invitation from the host's screen. It is one line starting with `ogoc1:`. It holds your address and port, your PC's key fingerprint and a secret that works **once**, for **15 minutes**. Make a **New invitation** if it expires or goes to the wrong person.

### On the joining side

Copy the whole invitation line, open **Multiplayer**, click **Paste invitation** (or Ctrl+V in the host address box) and choose **Join**. No join code is needed. Some internet providers share one public address between many customers (carrier-grade NAT). Then nobody can connect in, and port forwarding does not help. Ask the provider for a public address, use IPv6, or let the other player host.

### Risks

- While you host, anyone on the internet can reach that port. They cannot join without the current invitation. Each wrong attempt is refused and closed, and a code works once. But the open port is a way into your PC's network software, so open it only while you play.
- Your public address goes to the other player in the invitation, and they see it whenever you play.
- The other player's PC runs the whole game. A modified program could read things the game hides from them, such as your gang's plans. Play with people you trust.
- Play needs a steady connection. On a slow or distant link the two games still stay together. The host runs a little further ahead, and orders and pauses take effect a moment later. A link that drops for a while pauses the game (see below).

## Start

Each person chooses a gang and colour. Each gang comes with its own leader. The host can also choose who sets the clock speed with **Change speed rule**: **anyone** (the default) or **host only**. When both have clicked **Ready to start**, the host clicks **Start**. Only the host has the **Start** button; a line under the buttons says what each of you is waiting for. Changing the roster, the speed rule or the game clears both ready marks.

### Choosing the game

The host chooses what to play. The other player sees the choice but cannot change it.

- **Change game** steps through the scenarios in the host's list, then a generated city, then back to the first scenario. In Independent mode the list is the independent pack's.
- For a generated city, **New seed** picks a new random seed. To use your own seed, type its digits (the line shows them), then click **Use typed seed**. In Independent mode a seed must pass the same city checks as in single player; a typed seed that fails is refused, and a random one is drawn again until a city passes. **City size** switches between a standard and a huge city (Independent mode only).
- Each PC uses its own copy of the scenario. If the other PC does not have the chosen scenario, or has a different file under that number, both PCs say so. That player cannot click **Ready to start**, and the host cannot start. Choose another game, or use the same game data on both PCs.

### Rules in force

Click **Rules and fixes** in the lobby to see every Game Rule and the fix settings. Both players can look. **Back to lobby** or **Esc** returns without changing either ready mark.

- **Game Rules** are the host's: the ones on the host's **Game Rules** page (New Game, Game Options). They apply to both gangs in this game. The other PC uses them for this game only; its own Game Rules for single player are not changed or saved.
- **Fixes** (the bug-fix switches and "Use original behavior" in the launcher) must be the same on both PCs, because each PC runs the whole city with its own settings. The lobby shows how many are on. The details page lists the shorter group by ID and says how all the others are set. If they differ, joining stops and the message lists the differences.

## Each week

1. **Plan.** The organiser opens on both PCs at the same time. Use it as in a normal game: pay, hire and sack, move hoods between teams, weapons and cars, orders for your lieutenants, accountant and lawyer (including **Retry Order** on last week's report), informers, diplomacy offers, captives, team names and the Lieutenant's Area. Each change goes to the host first and comes back for both PCs. If both players try to use the same thing, the host takes the first request. The other player sees a short message at the top of the screen, and the organiser shows the result.
2. **Hit the streets.** Press the streets button when you are done. A message at the top says you are waiting for the other player. When both are ready, both PCs run the week processing.
3. **The week.** Both PCs run the clock together. Give street orders (kill, assault, tail, go to, flee) as usual. They reach both games a moment later, at the next shared step. **Pause** holds the game for both players until the player who paused presses it again. Speed changes are shared. With the **host only** rule, only the host can change the speed.
4. **Results.** At the week's end you see your own week box. Press OK. The next week starts when both players have pressed OK.

You see only your own gang's newspaper, reports, messages and map knowledge. The normal game window does not show them to the other player.

## Winning and losing

- When a gang wins, the game ends on both PCs and the top line says who won. Press OK on the week box to return to the menu.
- When your gang is knocked out, the top line says so. You can keep watching the city, but you can no longer change anything. The computer takes over a knocked-out gang from the next week.
- **Go straight** (the lawyer's order) ends only your own game, like a knockout. The other player plays on. Your gang's orders for this week still run, and the computer takes your gang over from the next week. You can keep watching. You do not need to press the streets button after going straight.
- If the other player leaves or the connection is lost, the game pauses. See [If a connection drops](#if-a-connection-drops). This is different from losing: nobody was knocked out.

## Saving and resuming

- The host's PC saves a **checkpoint** automatically at the start of every week. On the host's PC, **Save** on the organiser's options page also saves one, from the last point where both games agreed. Checkpoints go in their own **Multiplayer Checkpoints** folder, next to the port's **Saved Games** folder. They never replace a normal save. The host keeps the last six of each game.
- The other PC keeps a small note that it played in this game, with its gang and colour. It does not keep checkpoints. Its **Save** button shows that only the host saves.
- To continue later, the host chooses **Multiplayer**, then **Resume saved game**. This picks the newest checkpoint on that PC. The other player then joins as usual, with a new code or invitation. Only the PC that played the second gang can join, with the same gang and colour. Anyone else is turned away. Both PCs load the checkpoint and check that they match before play continues.
- A checkpoint remembers which scenario or generated city the game uses, so it resumes the right city.

## Load, Restart and New City

These buttons on the organiser's options page work in a multiplayer game, during the planning part of a week. Only the host can use them. The other player must agree.

- **Load** lists the host's checkpoints in the slots, newest first. Choose one and click **Load**.
- **Restart** starts the same game again from its start: the same city, the same gangs and colours, the same rules.
- **New City** starts a new generated city with a new seed, with the same gangs, colours and rules. A scenario game gets a standard-size generated city.

The other player sees a question at the top of the screen. Press **Y** to agree or **N** to refuse. If they refuse, nothing changes and the host sees "The other player said no." If both agree, both PCs replace the game, check that they match, and open the organiser of the new game. If the week has started before the answer arrives, the question is withdrawn and nothing changes.

The other PC refuses a **Load** by itself, and says why, if it did not play the other gang in that checkpoint's game, or if it does not have that game's scenario. If the computer plays the other gang in a checkpoint, resume it from the Multiplayer menu instead. When the host plays alone (the computer took over the other gang), Load, Restart and New City happen at once, without a question.
- If the computer had taken over the other gang, the host resumes alone and nobody needs to join.
- A checkpoint only works with the same OpenGOC build, game data and fix settings. A damaged checkpoint is refused, and the game it came from is not changed.

## If a connection drops

- Play pauses at once on both PCs. The top line says what happened.
- **On the other player's PC:** press **R** to reconnect. Your PC checks the host's identity again and catches up from the last checkpoint and the host's record of everything since. Then play continues where the host is. Changes and orders the host never received are not counted, so check them again. Nothing is counted twice.
- **On the host's PC:** the seat is kept for five minutes. If the other player is not coming back, press **C**. The computer then runs that gang for the rest of the game, including in later checkpoints, and the seat cannot be taken back.
- **If the host's PC is lost**, play stops for the other player. Restart later from the host's last checkpoint with **Resume saved game**. The week in progress is played again from its start.
- **Esc** leaves the game while it waits.

## If the two games differ

Both PCs compare their games at the start of each week, when planning ends, regularly during the week and when the week ends. If they ever differ, play pauses. Both PCs rebuild the game from the last point where they agreed and replay everything since. If both then agree, play continues and you see a short note. If they still differ, play stops. Note the message, including the section name if shown. The host's checkpoints are kept, so you can resume from the start of the week.

## Not available yet

- The automatic save after the streets button is skipped. The host's checkpoints take its place.
- A generated city uses the standard New Game options (only the seed and, in Independent mode, the size can be chosen).
- Any action that would change the game without being sent to the host is undone on the spot with **Not available in a multiplayer game.** If you see it during normal play, please report what you clicked.

There are no chat, mods or sound effects from events in the city yet.
