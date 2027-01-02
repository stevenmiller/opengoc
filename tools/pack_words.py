# SPDX-License-Identifier: GPL-3.0-or-later
"""Project-written words for the independent pack. Numeric keys are existing
reader IDs (including record addresses, not their string pointers)."""


def catalogue():
    from pack_tooltips import ACCOUNTANT

    words = {
        # Property, crime and leader fields.
        0x7BC94C: "No one manages this site.", 0x7BC97C: "Manager not identified.",
        0x7BBDCC: "These premises are vacant.", 0x7BBDEC: "The firm has folded.",
        0x7BBE30: "A house of worship.", 0x7BBE4C: "A home for children.",
        0x7BBC34: "Beyond the town limits.", 0x7BBC54: "Civic property.",
        0x7BBC88: "A service lane.", 0x7BBD34: "The firm is insolvent.",
        0x7BBDA8: "Storage depot.", 0x7BBE10: "Community dining hall.",
        # Building window titles (unexplored site, lane, other, front suffix).
        0x7BC908: "Unexplored", 0x7BC910: "Side lane", 0x7BC91C: "Unexplored", 0x7BC924: "Unexplored",
        0x7BC92C: " (cover)",
        0x7BBCC4: "Close the doors for good?", 0x7A2804: "a criminal charge",
        0x7A2884: "unpaid taxes", 0x7A2860: "bribery allegations", 0x7A28A4: "illicit trade",
        # Crime headlines use the same anonymous subject for either generic role.
        # Keep the building and street in separate slots, as in the news reader.
        0x7A266C: "One", 0x7A2670: "One", 0x7A2610: "Lawyer",
        0x7A29DC: "%s killed %s", 0x7A29CC: "%s killed %s %s",
        0x7A1268: "Robin", 0x7A12A0: "Quay", 0x7A12D8: "Skipper",
        0x7B2960: "WATERWAY", 0x7B296C: "RAIL LINE",
        # News places follow an incident. The newspaper expands initial "the" to "at the".
        0x7B3028: "the corner of %s and %s",
        0x7B2A08: "on %s at %s", 0x7B2A14: "on %s between %s and %s",
        0x7B2A2C: "where %s meets %s", 0x7B2FD8: "inside the block bounded by %s, %s, %s and %s",
        0x7B2974: "where %s meets %s by the %s railway",
        0x7B29A0: "on %s between %s and %s by the %s railway",
        0x7B29CC: "along the %s railway through %s", 0x7B29E8: "along the %s railway between %s and %s",
        0x7B2A68: "near %s and %s by the %s river",
        0x7B2A84: "on %s between %s and %s by the %s river",
        0x7B2AAC: "the %s river crossing on %s", 0x7B2AC8: "along the %s river between %s and %s",
        0x7B2B68: "the corner of %s and %s by the %s river",
        0x7B2C34: "by the %s river between %s, %s, %s and %s",
        0x7B2F38: "on the %s railway bridge near %s", 0x7B2F54: "on the %s railway bridge",
        0x7B2F6C: "on the %s bridge near %s", 0x7B2F80: "on the %s bridge",
        0x7B2F90: "in %s park between %s, %s, %s and %s",
        0x7B2938: "NW", 0x7B2940: "NE", 0x7B294C: "SW", 0x7B2958: "SE",
        # Front door, setup and saved sessions. Buttons and short field names use the standard words any game's
        # menus use (owner decision 2026-12-23); sentences and descriptions stay our own.
        0x7B416C: "Dockside", 0x7B4174: "New Game", 0x7B4180: "Continue Game",
        0x7B4198: "Load Game", 0x7B41A4: "Multiplayer", 0x7B41B8: "Tutorial",
        0x7B41C4: "Hall of Fame", 0x7B41D4: "Credits", 0x7B41DC: "Quit",
        0x7B4448: "Next", 0x7B4534: "Top", 0x7B4554: "Are you sure?",
        0x7B458C: "Gang Leader", 0x7B4598: "Change Details", 0x7B45A8: "Game Options",
        0x7B45B8: "Start Game", 0x7B45FC: "First Name", 0x7B4608: "Nickname",
        0x7B4614: "Last Name", 0x7B4620: "Gang Colour", 0x7B47E4: "Screen Resolution",
        0x7B4800: "Opponents", 0x7B481C: "Businesses", 0x7B483C: "Short Game",
        0x7B488C: "Aggressive", 0x7B48A0: "Restore Defaults", 0x7B48B4: "Advanced Options",
        0x7B4A7C: "Load Scenario", 0x7B4AF4: "Short Games", 0x7B4B10: "Territory",
        0x7B4DCC: "Enable Sound", 0x7B4DE8: "Enable CD Music", 0x7B4E00: "Enable VSync",
        0x7B4E1C: "Enable MMX", 0x7B4E34: "Swap Mouse Buttons",
        0x7B4BE8: "Claim city blocks.", 0x7B4BA8: "Build a fortune.", 0x7B4B58: "Lead at the deadline.",
        0x7B5038: "Load Tutorial", 0x7B5050: "Overview", 0x7B6444: "Previous",
        0x7B5B58: "Make a name for yourself.", 0x7B5B84: "Claim %i blocks.",
        0x7B5BE8: "Build a fortune of ", 0x7B5C00: "%s.", 0x7B5C50: "Lead after %i weeks.",
        0x7B5CBC: "640 x 480", 0x7B5CC4: "800 x 600", 0x7B5CCC: "1024 x 768",
        # Setup_describe separates the three settings by a blank line.
        0x7B5CDA: "Screen resolution: %s", 0x7B5D08: "Economy: %s", 0x7B5D38: "Opponents: %s",
        0x7B879C: "Open campaign", 0x7B87B0: "Target: %i blocks", 0x7B87FC: "Target: %s",
        0x7B884C: "Deadline: week %i", 0x7B88B9: "Economy: %s\n", 0x7B88EC: "Opponents: %s",
        # Questions, notifications and standings.
        0x79D738: "No guide for this item.", 0x7A3E5C: "Leave town and end the game?",
        0x7A5414: "Start in another city?", 0x7A5440: "Play this city from the start?",
        0x7A547C: "End this campaign?", 0x7BDA70: "Session restored.",
        0x7BDA28: "This save cannot be opened.", 0x7BDAC8: "Could not write the save.",
        0x7BDC30: "Building streets...", 0x7BDC8C: "Rebuilding streets...",
        0x7BDBD8: "Automatic save failed.", 0x7BDBC8: "Writing...", 0x7A5704: "Run the week?",
        0x7A557C: "Put this recruit in command?", 0x7A55C0: "Replace your accountant?",
        0x7A55F8: "Replace your lawyer?", 0x7BD9FC: "Empty",
        0x7A4418: "%s '%s' %s runs it. Proceed?", 0x7A4450: "%s %s runs it. Proceed?",
        0x7BDE38: "City brief", 0x7BDE48: "Campaign standings\n", 0x7BDE78: "Influence\n",
        0x7BDF24: "Claim %i blocks\n", 0x7BDF5C: "Blocks held\n",
        0x7BE004: "Reach %s\n", 0x7BE040: "Fortune\n", 0x7BE0E4: "Lead after %i weeks\n",
        0x7BE128: "Influence\n", 0x7BE1D4: "\n%cBrief: ", 0x7C0E6C: "Relations",
        0x7BD2C4: "Partners", 0x7BD2D8: "Truce", 0x7BD2E4: "Hostile",
        0x7C117C: "One recruit ready.", 0x7C11A4: "Nobody ready to join.",
        # Order and staff cards.
        0x7A3E94: "Buy property", 0x7A3EC8: "Open shop", 0x7A3ED8: "Take charge",
        0x7A3EA4: "Collect dues", 0x7A3E80: "Change dues", 0x7A3F08: "Stand watch",
        0x7A3F28: "Pressure", 0x7A3F64: "Wreck", 0x7A3FFC: "Choose a recruit",
        0x7A4014: "Mark a district", 0x7A4028: "Select a target", 0x7A4058: "Mark a site",
        0x7A4078: "Choose someone", 0x7A4088: "Level 0", 0x7A4094: "Level 1",
        0x7A40A0: "Level 2", 0x7A40B0: "Level 3", 0x7A40BC: "Level 4",
        0x7A417C: "Area selected", 0x7A41B0: "Set the target", 0x7A4230: "New hand",
        0x7A43C4: "Issue this order again?", 0x7A2604: ACCOUNTANT, 0x7A2618: "Squad leader",
        0x79AEDC: "Not known", 0x79C1C8: "Active", 0x79C204: "In custody", 0x79C210: "Held",
        0x79CB14: "(A recruit)", 0x79CAE8: "(A squad leader)", 0x79CAF8: "(A crew member)",
        0x79D290: "No selection", 0x79CFC0: "Severe", 0x79BFDC: "Intelligence", 0x79B914: "Not present",
        0x7BCF9C: "Low risk", 0x7BCFA8: "Some risk", 0x7BCFB4: "High risk", 0x7BCFC0: "the authorities",
        0x7A297C: "Extortion charge", 0x7A2988: "Threats", 0x7A2998: "Illegal dealing",
        0x7BAAD4: "Off duty", 0x7BAB98: "Busy", 0x7BABEC: "Giving to", 0x7BAC00: "Scouting",
        0x7BAC0C: "On rounds", 0x7BAC18: "Hiring", 0x7BAC24: "Heading back to HQ", 0x7BAC40: "Demanding dues",
        0x7BAC4C: "Pressuring", 0x7BAC5C: "Taking a hostage", 0x7BAC70: "Lying in wait",
        0x7BAC7C: "Fighting", 0x7BAC98: "Wrecking", 0x7BACA4: "Setting fire to", 0x7BACC0: "Shipping goods",
    }
    def group(keys, labels):
        for key, label in zip(keys, labels, strict=True):
            if key in words:
                raise ValueError(f"duplicate text id {key:x}")
            words[key] = label

    group(range(57), [f"Plan {i}" for i in range(57)])
    for base in (0x7B5CF0, 0x7B88A0):
        group([base, base + 8, base + 16], ["Weak", "Normal", "Strong"])
    for base in (0x7B5D14, 0x7B88C8):
        group([base, base + 8, base + 16, base + 28], ["Passive", "Normal", "Aggressive", "Random"])
    group([0x7C0E1C, 0x7C0E28, 0x7C0E30, 0x7C0E3C, 0x7C0E48], ["Partners", "Peaceful", "Truce", "Hostile", "At war"])
    for start in (0x7BDE94, 0x7BDF74, 0x7BE054, 0x7BE144):
        group(range(start, start + 4 * 36, 36), ["%c%s '%s' %s: %i\n"] * 4)
    group([0x7C06CC, 0x7C06E4, 0x7C06F4, 0x7C0700, 0x7C070C, 0x7C071C, 0x7C0730, 0x7C074C, 0x7C075C, 0x7C0768, 0x7C0778],
          [f"outcome{i}" for i in (2, 3, 4, 5, 6, 7, 9, 12, 13, 14, 15)])
    # Keep uncertain categories numbered rather than guessing what they mean.
    group([0x7A3F88, 0x7A3F98, 0x7A3FB4, 0x7A3FC4, 0x7A3FA4], ["Use police", "Go legal", "Seek election", "Quit race", "Return to crime"])
    group([0x7A42C8, 0x7A42E0, 0x7A423C], ["Hire an accountant", "Hire a lawyer", "Hire a crew member"])
    group([0x7BACD0, 0x7BACDC, 0x7BACE8, 0x7BACFC, 0x7BAD0C], ["Checking books", "Hiding income", "Using police", "Going legal", "Seeking office"])
    # legal::case_status: three active states, then state 3 with verdict 0..3.
    group([0x7BD088, 0x7BD0A0, 0x7BD0B4, 0x7BD0C8, 0x7BD0DC, 0x7BD0F0, 0x7BD100],
          ["Questioning", "Hearing underway", "Adjourned", "No verdict", "Acquitted", "Convicted", "Charges dropped"])
    # City Plan block labels (plan::block_label); the clipboard reuses the three district labels.
    from blender.buildings.roles import CIVIC, ROLES
    group([0x79C68C, 0x79C698, 0x79C6B0, 0x79C6C0, 0x79C6CC, 0x79C6E0, 0x79C6EC, 0x79C6F8,
           0x79C71C, 0x79C730, 0x79C740, 0x79C750, 0x79C75C, 0x79C768, 0x79C77C, 0x79C78C, 0x79C79C,
           0x79C7B0, 0x79C7CC, 0x79C7D8, 0x79C7E8, 0x79C7F8, 0x79C814],
          ["Homes", ROLES[142].name, CIVIC[8].name, ROLES[139].name, CIVIC[13].name, ROLES[152].name,
           "Factories", "Shops and offices", CIVIC[10].name, "Rail bridge", "Rail crossing", CIVIC[0].name,
           CIVIC[5].name, CIVIC[7].name, CIVIC[2].name, CIVIC[4].name, CIVIC[12].name, ROLES[31].name,
           CIVIC[1].name, CIVIC[9].name, "Site 53", CIVIC[3].name, ROLES[155].name])  # TODO(verify): block 0x35 has no new-city builder.
    group([0x7A2554, 0x7A2564, 0x7A257C, 0x7A2594], ["Trade news", "Police desk", "Good works", "Civic news"])
    group([0x79AF2C, 0x79AF38, 0x79AF50, 0x79AF64, 0x79AF78, 0x79AF90, 0x79AFA8, 0x79AFB4, 0x79AFD4],
          ["Share", "Local power", "Wealth", "Blocks", "Turf", "Hoods", "Percent", "Allegiance", "Heat level"])
    # Text embedded in layout records: use the record ID, never dereference a pointer.
    # Use the same labels as the independent skill hints.
    from pack_tooltips import SKILLS as skills
    for start in (0x7AA8E0, 0x7AB460 + 0x4B4, 0x7ABDE8 + 0x4B4):
        group(range(start, start + 11 * 24, 24), skills)
    group([0x79BFFC, 0x79C00C, 0x79C018, 0x79C03C, 0x79C048], skills[1:4] + skills[7:9])
    group([0x7AD758 + 0x2E8 + 24 * i for i in range(8)], [f"Period {i + 1}" for i in range(8)])
    group([0x7AD758 + off for off in (0x2A8, 0x4F0, 0x508, 0x520)], ["Hidden tax", "Takings", "Paid in", "Skimmed"])
    # accountant::sheet draws expenses in ledger order wages, 0x500, 0x508, 0x504.
    # Other includes donations, campaigning and work on existing premises.
    group([0x7ADFB0 + off for off in (0x124, 0x13C, 0x168, 0x194, 0x1C0, 0x200, 0x22C, 0x258, 0x2DC, 0x308,
                                      0x38C, 0x3A4, 0x3D0, 0x3FC, 0x334, 0x360, 0x428, 0x284, 0x2B0)],
          ["Receipts", "Legal", "Illicit", "Other", "In / out", "Surplus", "Tax due", "Tax sent", "After tax",
           "Funds", "Costs", "Payroll", "Bribes", "Property", "Holdings", "Wealth", "Other", "At risk", "Exposure"])
    return words
