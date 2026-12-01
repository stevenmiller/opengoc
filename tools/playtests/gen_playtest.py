#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Run 35 A play-test scripts for the headless driver (`game --png OUT --script FILE`, crates/game/src/playscript.rs).

    python tools/playtests/gen_playtest.py NAME WEEKS [--save-every K] [--slot S] [--lts N] > NAME.txt

Each week, through the real organiser UI (800 x 600): the newspaper; on the Lieutenants page every lieutenant tab
gets four job cards (the 23 card classes rotate, so every class incl. Set up business is given each week), each
picked on its map (`pick near`, Set up business through its type panel) and given, a box answered with Enter (Yes);
the squad hood card (pay, promote, sack / to the pool / kill in turn), the Recruit page (Hire All), weapons and the
black market, vehicles, the Accountant and Lawyer pages (their job cards), diplomacy offers, graphs, maps; every K
weeks Save with a typed name, Load it back and the soaks' reload check (`reload`). Then Hit the streets, the street
view (lieutenant keys, pause, Rooftop, message log), the rest of the week, a PNG, OK and `reload`.
"""
import argparse

# (category, verb) of the 23 job card classes 1..0x17 (Lieutenants page, Orders sheet)
CLASSES = [(0, v) for v in range(7)] + [(1, v) for v in range(5)] + [(2, v) for v in range(5)] + [(3, v) for v in range(6)]
TAB_Y = [83, 148, 214, 279, 344, 409]


def order(out, k):
    c, v = CLASSES[k % len(CLASSES)]
    out += ["press Rep(Reports)", "press Rep(Orders)", f"press Rep(Cat({c}))", f"press Rep(Verb({v}))"]
    if (c, v) == (0, 1):  # Set up business: the type panel, the illegal tab's first type, the lot, its front
        out += ["biz", "press Biz(Tab(4))", "press Biz(Row(0))", "pick 0", "press Biz(FrontRow(0))", "press Biz(FrontOk)"]
    else:
        out += ["pick near"]
    out += ["press Ord(Give)", "press BoxBtn", "frames 2", "status"]


def week(out, name, w, a):
    out += [f"# ---- week block {w}", "frames 2", "press Nav(4)", "news", "press Nav(0)"]
    for k in range(a.lts):
        out += [f"click 35,{TAB_Y[k]}"]
        for j in range(4):
            order(out, w * 7 + k * 4 + j)
    out += ["press Rep(Reports)", "plans"]
    # squad hood card of the first lieutenant
    out += ["click 35,83", "click 191,369", "press HoodPay", "click 446,521", "press Act(Promote)", "press BoxBtn", "frames 2", "status"]
    act = ["Act(Sack)", "Act(ToPool)", "Act(Kill)", None][w % 4]
    if act:
        out += ["click 35,148", "click 191,385", f"press {act}", "press BoxBtn", "frames 2", "status"]
    # recruit page (report tab 5, when a recruit order found candidates)
    out += ["press Rep(Tab(5))", "press HireAll", "frames 1", "status", "press Rep(Tab(5))"]
    # weapons + black market, vehicles (run 35 N3, for N2's Resources rules: an arrow is only there while it can act,
    # the pool arrows act on the release, a market item opens the buy panel (Accept Price buys one at the full
    # price), the holder's arrow in the market opens the sell panel (Accept Price sells one at half the price))
    k, m = w % 6, w % 3
    for kind, n, out_b, in_b in (("2", 6, "WeaponOut", "WeaponIn"), ("1", 3, "VehicleOut", "VehicleIn")):
        j = k if kind == "2" else m
        out += [f"press Mode({kind})", f"press Res({in_b}({j}))", f"press Res({out_b}({j}))", "status",
                "press Market(true)", f"press Res(Pick({j}))", "press Res(Accept)", "status",
                f"press Res({out_b}({j}))", "press Res(Accept)", "status", "press Market(false)"]
    out += ["press Mode(0)"]
    # accountant and lawyer
    out += ["press Nav(1)", "buttons Acc(Tab", "press Acc(Orders)", "press Act(EvadeTax)", "press BoxBtn", "status"]
    out += ["press Nav(2)", "press Law(Orders)", f"press Law(Tab({[0, 2, 3, 4, 5][w % 5]}))", "pick near", "press Law(Give)", "press BoxBtn",
            "frames 2", "status", "press Law(Reports)"]
    # diplomacy, graphs, maps
    out += ["press Nav(3)", f"press GangTab({1 + w % 3})", f"press Offer(1, {w % 5})", "press BoxBtn", "frames 2", "status",
            "press Nav(5)", f"press Pg(GraphCat({w % 7}))", "press Nav(6)", f"press Pg(MapOverlay({w % 10}))"]
    if a.save_every and w % a.save_every == a.save_every - 1:
        nm = f"{name[:6]} w{w}"
        out += ["press Nav(7)", "press OptPanel(Save)", f"press Slot({a.slot})", "type " + "<" * 12 + nm, "frames 1",
                "press Pg(Accept)", "press BoxBtn", "frames 4", "status",
                "press OptPanel(Load)", f"press Slot({a.slot})", "press Pg(Accept)", "press BoxBtn", "frames 4", "status",
                "press BoxBtn", "frames 1", "reload", "press Nav(0)"]
    # Hit the streets: the Begin box (Enter), the saving box and the leave states
    out += ["press HitStreets", "frames 2", "press BoxBtn", "frames 8", "status",
            "street", "ticks 600", "key 0x31", "lt 1", "target near", "key 0x50", "key 0x50", "ticks 300",
            "key 0x24", "street", "key 0x74", "key 0x1B", f"png {name}_w{w}_street.png",
            "week", f"png {name}_w{w}_end.png", "ok", "frames 2", "status", "reload"]


def main():
    p = argparse.ArgumentParser()
    p.add_argument("name")
    p.add_argument("weeks", type=int)
    p.add_argument("--save-every", type=int, default=3)
    p.add_argument("--slot", type=int, default=4)
    p.add_argument("--lts", type=int, default=6)
    p.add_argument("--org", default="news", help="first step: org PAGE (the game starts in the organiser)")
    a = p.parse_args()
    out = [f"# {a.name}: {a.weeks} weeks (tools/playtests/gen_playtest.py)", f"org {a.org}", "status", "reload"]
    for w in range(a.weeks):
        week(out, a.name, w, a)
    print("\n".join(out))


if __name__ == "__main__":
    main()
