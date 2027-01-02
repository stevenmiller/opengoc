# Getting started

OpenGOC is a free, open-source engine for GOC, the 1998 gangster strategy game. You run a gang in a city you can watch street by street. Each week you plan jobs in the organiser, then watch your people carry them out.

**You need your own copy of GOC.** OpenGOC contains none of its files. It reads your installed copy and never changes it.

## Install and start

Every download is on the [latest release](https://github.com/OpenGOC/opengoc/releases/latest) page.

### Windows

1. Download the file ending in `windows.zip` and unzip it somewhere writable, outside the GOC folder.
2. Run **OpenGOC.exe**. Use **Browse...** to choose the GOC executable, then press **Play**.
3. If Windows warns about an unrecognised app, choose **More info**, then **Run anyway**.

### Linux

The Linux build is early and has no launcher window. Copy your installed GOC folder to the Linux machine, unpack the file ending in `linux-x86_64.tar.gz` and run `./opengoc.sh` followed by the folder's path. The [full Linux steps](https://github.com/OpenGOC/opengoc#3-playing-on-linux) list the libraries you need.

### macOS

The Mac build is experimental and the team has not yet played it on a real Mac. Copy your installed GOC folder to the Mac, unzip the file ending in `macos.zip` and drag the app to Applications. The first time, right-click it and choose **Open**. See the [full Mac steps](https://github.com/OpenGOC/opengoc/blob/main/docs/platforms/macos.md).

> Source: README, platforms/macos.

## How a week works

1. **Plan.** In the organiser, give each lieutenant jobs for the week. Every job uses time for the journey, the work and waiting for the team.
2. **Hit the Streets.** The clock runs and your people go to work. You can watch, pause, change speed and give direct orders.
3. **Read the results.** Money, deaths, arrests and failed jobs come in at the end of the week. Wages are paid from your cash.

Ending a week with less than $1 [loses the game](endings.md), so check the wage bill before you spend. The game saves by itself as you leave the planning screen.

> Source: player help-more entries 100 and 109, game_end.

## The organiser

Section | What you do there
---|---
Lieutenants | Give [orders](orders.md), manage [teams and pay](hoods.md), read reports and hire recruits
Accountant | Evade tax and audit your people. See [money and the week](week.md)
Lawyer | Bribe officials, hire police and [run for office](politics.md)
Diplomacy | Set your stance towards each [rival gang](rivals.md) and buy information
Newspaper | Read last week's deals, arrests, trials and crimes
Graphs | Compare the gangs' power, assets, territory and suspicion
City maps | Choose targets on the [City Plan](city.md) or Rooftop view
Game options | Save, load, change the sound, restart or quit
Clipboard | Look up the people and buildings your gang knows

> Source: player help-more entries 100-107 and 114.

## The city views

- **City Plan** shows the whole city. Its overlays compare blocks by territory, land value, security, hostility, business type and crime.
- **Rooftop view** is the middle zoom. It is the easiest way to follow a team across several blocks.
- **Street view** is the closest. Only here can you pick your own people and give them direct orders such as Kill, Assault, Tail, Go to and Flee.

**Tagged Characters** lists everyone of yours on the streets and what each one is doing. Click a name to follow that person.

> Source: player help-more entries 3-7, 9-16 and 50-55.

## Get help

Press **/** or the question mark button, then click any control to read what it does.

Ready to play? Follow [your first week](first-week.md). If something goes wrong, [report a bug](https://github.com/OpenGOC/opengoc/issues/new/choose) with your OpenGOC version, what you did and the exact error message. Please don't attach GOC's files or your saves. For questions, use [Discussions](https://github.com/OpenGOC/opengoc/discussions).

> Source: player help-more entry 2, CONTRIBUTING.
