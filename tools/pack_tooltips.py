# SPDX-License-Identifier: GPL-3.0-or-later
"""Project-written hover help (tooltips) for the independent pack, by tooltip id.

The ids are the game's own control ids (the same numbers as `docs/player/help-more.md`). Every text here is ours: short
control names use the ordinary words any game's interface uses, anything longer is our own wording. `make_data_pack.py`
writes them as `Help/Tooltips.idx` + `Help/Tooltips.dat` (docs/formats/help.md); `~` in a text is a line break.
"""

# The city views' button strips. The street view's strip starts at id 1, the Rooftop view's at 20, the City Plan's
# at 39 (which has its own buttons at 43, 47 and 48).
_STRIP = ["Pause", "Help", "City Plan", "Rooftop view", "Street view", "Centre on your headquarters",
          "Tagged people", "Close tagged windows", "Territory", "Areas by lieutenant", "Businesses you control",
          "Land value", "Security", "Hostility", "Kinds of business", "Where crimes happen", "Latest events",
          "Remove the overlays", "Messages"]

_GANGS = ["Red gang", "Green gang", "Blue gang", "Orange gang"]

_SKILLS = ["Intelligence", "Organisation", "Business", "Firearms", "Fists", "Knives", "Arson", "Explosives",
           "Intimidation", "Driving", "Stealth"]

_DIRECTIONS = ["North", "North-east", "East", "South-east", "South", "South-west", "West", "North-west", "Centre"]

_JOBS = {
    182: "Bribe", 183: "Intimidate", 184: "Extort", 185: "Raid", 186: "Kidnap", 187: "Spy", 188: "Smash up",
    189: "Assault", 190: "Torch", 191: "Bomb", 192: "Kill", 193: "Ambush",
}

_PLAN_JOBS = ["Bribe", "Extort", "Intimidate", "Kidnap", "Raid", "Ambush", "Assault", "Bomb", "Kill", "Smash up",
              "Torch"]


def catalogue():
    """Tooltip id -> our text."""
    tips = {}

    def put(start, texts):
        for i, text in enumerate(texts):
            if start + i in tips:
                raise ValueError(f"duplicate tooltip id {start + i}")
            tips[start + i] = text

    put(1, _STRIP)
    put(20, _STRIP)
    put(39, _STRIP[:4])
    put(44, _STRIP[5:8])
    put(47, ["Turn the view around", "Hide or show the buildings", "Messages"])
    put(50, ["Kill", "Assault", "Follow", "Go to", "Run away", "Call off the order"])
    put(63, ["Centre the view here", "Switch view", "Call off the order", "Wait / carry on", "Leave the vehicle",
             "Objectives"])
    put(70, ["Send every hood to the pool"])
    for start in (71, 93):
        put(start, ["First message", "Latest message", "Previous message", "Next message", "Show where it happened",
                    "Delete the message"])
    put(77, ["Start or stop trading", "Repair the business", "Close the business", "Sell the business",
             "All", "Owned", "Protected"])
    put(84, ["Fight messages", "Hood and police messages", "Messages on failed orders", "Waiting and urgent messages",
             "Show every message", "Hide fight messages", "Hide hood and police messages",
             "Hide failed order messages", "Hide waiting and urgent messages"])
    put(100, ["Lieutenants", "Accountant", "Lawyer", "Diplomacy", "Newspaper", "Graphs", "City maps", "Options",
              "Help", "Back to the city"])
    put(111, ["City maps", "Newspaper", "Businesses", "Clipboard", "Time left this week", "Lieutenant on this card",
              "Hood pool", "Fire the lieutenant", "Have the lieutenant killed", "Team and ratings",
              "Demote to hood", "Second in command", "Wage of the lieutenant", "Team member", "Name of the hood",
              "Send to the pool", "Fire the hood", "Have the hood killed", "Promote to lieutenant", "Wage of the hood",
              "Move to another team"])
    put(132, [f"Lieutenant {i}" for i in range(1, 9)])
    put(140, ["Up", "Down", "Pay", "Raise pay", "Lower pay", "Reports", "Orders", "Orders this week",
              "Orders last week", "Deaths and desertions", "Other gangs", "Prisoners", "Recruit",
              "Orders for businesses", "Staff orders", "Small crimes", "Crimes of violence", "People", "Buildings"])
    put(160, ["Close the page", *_GANGS, "Question", "Assault", "Kill", "Let go"])
    for i, text in _JOBS.items():
        put(i, [text])
    put(194, ["Accept the front", "Refuse the front", *_DIRECTIONS, "Hood", *_SKILLS])
    put(217, ["City Plan", "Rooftop view", "Centre on your headquarters", "Territory", "Areas by lieutenant",
              "Businesses you control", "Land value", "Security", "Hostility", "Kinds of building", "Where crimes happen",
              "Latest events", "Remove the overlays"])
    put(230, ["Every police officer", "Police you pay", "Police on your cases", "Stop paying an officer", "Close the card file",
              "Officials", "Police officers", "Federal agents", "Gang members", "Charity and church people",
              "Reporters", "Business owners", "Citizens", "Mayor", "Police chief", "The federal chief",
              "Judges", "Judges on your cases", "Prosecutors", "Prosecutors on your cases"])
    put(251, ["All federal agents", "Gang leaders", "Rival accountants and lawyers", *_GANGS,
              "Hoods with no gang", "All", "Churches", "Orphanage", "Soup kitchens", "All", "All",
              "Owners who refuse to pay", "Jurors", "Informers", "All", "Witnesses", "Informers"])
    put(271, ["Commercial", "Industrial", "Residential", "Municipal", "Charity and church", "Illegal", "Empty land",
              "All", *(f"{g.split()[0]} territory" for g in _GANGS), "Nobody's territory", "Owned", "Protected",
              "Officials you bribe", "Police you bribe", "Gang members you bribe", "Charity people you bribe",
              "Reporters you bribe", "Business owners you bribe", "Citizens you bribe", "Mayor", "Police chief", "Judges",
              "Judges on your cases", "Prosecutors", "Prosecutors on your cases", "Your lieutenants",
              "Your businesses", "Commercial", "Industrial", "Residential", "Charity", "Illegal",
              "Hire accountants", "Hire lawyers", "Hire hoods", "Close the clipboard", "Scroll up", "Scroll down",
              "Call off the order", "Urgent order", "Public or private", "Wait", "Confirm the order", "Manpower",
              "Previous card", "Next card", "Run the order again", "Edit the order", "Target",
              "Order", "Name of the lawyer", "Fire the lawyer", "Have the lawyer killed", "Wage of the lawyer",
              "Give the car to the lieutenant", "Give the weapon to the lieutenant", "Edit the order",
              "Try the order again", "Pay off officials", "Hire police", "Go legal", "Stand for election", "Risk",
              "Popularity", "Mayor", "Judge", "Raise pay", "Lower pay", "Wage of the lawyer"])
    put(343, _PLAN_JOBS)
    put(354, ["Most wanted", "Name of the accountant", "Fire the accountant", "Have the accountant killed",
              "Wage of the accountant", "Hide income from tax", "Finances", "Bribes", "Police you pay", "Tax dodging",
              "Audit", "Audit", "Name of the officer", "Amount hidden", "Where the lieutenant is", "Raise pay",
              "Lower pay", "Bribe"])
    put(372, ["Lieutenants"] * 12)
    put(384, ["Buy the premises", "Open a business", "Run the business", "Take protection money",
              "Change protection", "Export", "Donate"])
    put(392, ["Guard the business", "Patrol", "Explore", "Recruit", "Go to"])
    put(399, ["Pool", "Vehicles", "Weapons", "Mayor", "Police chief", "Judges", "Prosecutors"])
    put(406, ["Person for hire"] * 6)
    put(412, ["Accountants for hire", "Lawyers for hire", "Hoods for hire", "Hire into the pool",
              "Hire as a new lieutenant", "Hire into this team", "Pay asked", "Hire", "Fire the hood",
              "Back to base", "Wage of the hood", "Move or sell the weapon", "Give the weapon to the lieutenant",
              "Buy weapons", "Weapons you own", "Move or sell the vehicle", "Give the vehicle to the lieutenant",
              "Buy vehicles", "Vehicles you own", "Accept the price", "Refuse the price"])
    put(434, ["Business news", "Police news", "Crime news", "Good deeds", "Deaths", "Politics", "Front page",
              "Previous story", "Next story"])
    put(443, ["Total power", "Assets", "Territory", "Manpower", "Loyalty", "Crimes", "Line graph", "Bar graph",
              "Only your gang", "All gangs", "Save Game", "Load Game", "Load Scenario", "OK", "Cancel",
              "Save slot", *_GANGS, "Hoods with no gang", "Informer", "Informer", "Informer", "Alliance", "Peace",
              "Ceasefire", "Hostile", "War", "Map or members", *(f"About the {g.lower()}" for g in _GANGS),
              "About hoods with no gang", "Accept the offer", "Most wanted", "Informers", "Crimes",
              "Election", "Court cases", "Police on your payroll", "Quit"])
    put(486, ["Volume", "CD music", "Shuffle", "Play on", "Repeat", "City sounds", "Office sounds",
              "Mute effects", "Mute music", "Start this city again", "New city", "Quit the game", "Suspicion",
              "Try the sound effects"])
    put(540, [f"Hide {g.lower()} messages" for g in _GANGS] + ["Hide police messages", "Hide federal messages",
                                                               "Gang members", "Orders"])
    return tips


def index_and_data(tips=None):
    """The `Help/Tooltips.idx` and `.dat` bytes: u16 count, then `count + 1` (offset, length) u16 pairs for ids
    0..=count; the texts follow one another in the `.dat` (no terminators)."""
    tips = catalogue() if tips is None else tips
    count = max(tips)
    idx = bytearray(count.to_bytes(2, "little"))
    dat = bytearray()
    for i in range(count + 1):
        text = tips.get(i, "").encode("ascii")
        if len(dat) + len(text) > 0xFFFF or len(text) > 0xFFFF:
            raise ValueError("tooltip text too long for 16-bit offsets")
        idx += len(dat).to_bytes(2, "little") + len(text).to_bytes(2, "little")
        dat += text
    return bytes(idx), bytes(dat)
