# SPDX-License-Identifier: GPL-3.0-or-later
"""Independent business roles by file record. Civic and charity signs use local subtypes."""

from typing import NamedTuple


class Role(NamedTuple):
    name: str
    sign: str = ""
    beat: bool = False
    guards: int = 0
    squads: tuple[int, int] = (0, 0)
    outlet: str = ""


COMMERCIAL = [
    Role("Baker"),  # 0
    Role("Butcher"),  # 1
    Role("Grocer", outlet="notes"),  # 2
    Role("Greengrocer"),  # 3
    Role("Fishmonger"),  # 4
    Role("Dairy"),  # 5
    Role("Confectioner"),  # 6
    Role("Tobacconist", outlet="notes"),  # 7
    Role("Wax and Wick"),  # 8
    Role("Cooper"),  # 9
    Role("Cobbler"),  # 10
    Role("Tailor"),  # 11
    Role("Milliner"),  # 12
    Role("Draper"),  # 13
    Role("Haberdasher"),  # 14
    Role("Hatter"),  # 15
    Role("Glover"),  # 16
    Role("Saddler"),  # 17
    Role("Barber"),  # 18
    Role("Apothecary"),  # 19
    Role("Bookseller"),  # 20
    Role("Stationer"),  # 21
    Role("Printer"),  # 22
    Role("Newsagent", outlet="notes"),  # 23
    Role("Gem Cutter", outlet="resale"),  # 24
    Role("Watchmaker", outlet="resale"),  # 25
    Role("Pawnbroker", outlet="resale"),  # 26
    Role("Ironmonger"),  # 27
    Role("Tools and Nails"),  # 28
    Role("Locksmith"),  # 29
    Role("Glazier"),  # 30
    Role("Grand Hotel", "bag", True, outlet="liquor"),  # 31
    Role("Upholsterer"),  # 32
    Role("Furniture Maker"),  # 33
    Role("Joinery Shop"),  # 34
    Role("Wheelwright"),  # 35
    Role("Coachbuilder"),  # 36
    Role("Harness Maker"),  # 37
    Role("Rifle Workshop"),  # 38
    Role("Tinsmith"),  # 39
    Role("Potter"),  # 40
    Role("Florist"),  # 41
    Role("Seedsman"),  # 42
    Role("Corn Merchant"),  # 43
    Role("Wine Merchant", outlet="liquor"),  # 44
    Role("Brewer's Tap", outlet="liquor"),  # 45
    Role("Tavern", outlet="liquor"),  # 46
    Role("Coffee House", outlet="notes"),  # 47
    Role("Tea Room"),  # 48
    Role("Oyster Bar"),  # 49
    Role("Chop House"),  # 50
    Role("Boarding House"),  # 51
    Role("Hotel", outlet="liquor"),  # 52
    Role("Laundry"),  # 53
    Role("Dyer"),  # 54
    Role("Umbrella Maker"),  # 55
    Role("Music Shop"),  # 56
    Role("Piano Maker"),  # 57
    Role("Picture Framer"),  # 58
    Role("Portrait Rooms"),  # 59
    Role("Dentist"),  # 60
    Role("Chemist"),  # 61
    Role("Optician"),  # 62
    Role("Undertaker"),  # 63
    Role("Skittle Alley"),  # 64
    Role("Insurance Office"),  # 65
    Role("Solicitor"),  # 66
    Role("Harbour Bank", "coin", True, outlet="resale"),  # 67
    Role("Quayside Hotel", "key", True, outlet="notes"),  # 68
    Role("Notary"),  # 69
    Role("Land Agent"),  # 70
    Role("Auctioneer", outlet="resale"),  # 71
    Role("Coal Merchant"),  # 72
    Role("Timber Yard"),  # 73
    Role("Stable"),  # 74
    Role("Livery"),  # 75
    Role("Carrier"),  # 76
    Role("Cab Rank"),  # 77
    Role("Bicycle Shop"),  # 78
    Role("Toy Shop"),  # 79
    Role("Sweet Shop"),  # 80
    Role("Pastry Cook"),  # 81
    Role("Pie Shop"),  # 82
    Role("Ice Merchant"),  # 83
    Role("Cheesemonger"),  # 84
    Role("Poulterer"),  # 85
    Role("Game Dealer"),  # 86
    Role("Tripe Dresser"),  # 87
    Role("Rag Merchant"),  # 88
    Role("Second Hand Shop", outlet="resale"),  # 89
    Role("Clockmaker"),  # 90
    Role("Engraver"),  # 91
    Role("Lithographer"),  # 92
    Role("Bookbinder"),  # 93
    Role("Bath House"),  # 94
    Role("Barber Surgeon"),  # 95
    Role("Midwife"),  # 96
    Role("Herbalist"),  # 97
    Role("Palm Reader"),  # 98
    Role("Dance Hall", outlet="notes"),  # 99
    Role("Music Hall"),  # 100
    Role("Billiard Room"),  # 101
    Role("Union Bank", beat=True, outlet="notes"),  # 102, ordinary roof
    Role("Station Hotel", "bed"),  # 103
    Role("Fishing Tackle"),  # 104
    Role("Gun Club"),  # 105
    Role("Riding School"),  # 106
    Role("Tutor"),  # 107
    Role("Copy Clerk"),  # 108
    Role("Cutler"),  # 109
    Role("Currier"),  # 110
    Role("Fruiterer"),  # 111
    Role("Hosier"),  # 112
    Role("Mercer"),  # 113
    Role("Pewterer"),  # 114
    Role("Turner"),  # 115
    Role("Thatcher"),  # 116
]

INDUSTRY = [
    Role("Meat Packers", "cleaver"),  # 117
    Role("Tool Works", "hammer"),  # 118
    Role("Cannery", "tin"),  # 119
    Role("Cement Works", "mixer"),  # 120
    Role("Pottery Works", "urn"),  # 121
    Role("Candle Works", "candle"),  # 122
    Role("Tannery", "hide"),  # 123
    Role("Dockyard", "anchor"),  # 124
    Role("Machine Works", "gear"),  # 125
    Role("Clay Pit", "spade"),  # 126
    Role("Engine Works", "wrench"),  # 127
    Role("Windmill", "mill"),  # 128
    Role("Flour Mill", "grain"),  # 129
    Role("Truck Works", "truck"),  # 130
    Role("Animal Feed Mill", "paw"),  # 131
    Role("Glass Works", "pane"),  # 132
    Role("Ice Works", "snow"),  # 133
    Role("Nail Works", "nail"),  # 134
    Role("Saw Mill", "saw"),  # 135
    Role("Magnet Works", "magnet"),  # 136
    Role("Timber Mill", "pine"),  # 137
    Role("Bottling Works", "bottle"),  # 138
    Role("Press Office", "news"),  # 139
    Role("Packing Works", "parcel"),  # 140
    Role("Pulp and Paper", "paper"),  # 141
    Role("Radio Studio", "mast"),  # 142
    Role("Clothing Factory", "shears"),  # 143
    Role("Iron Foundry", "anvil"),  # 144
    Role("Brick Works", "brick"),  # 145
    Role("Boot Factory", "boot"),  # 146
    Role("Spinning Mill", "spool"),  # 147
    Role("Weaving Mill", "loom"),  # 148
    Role("Wheel Works", "wheel"),  # 149
]

CIVIC = [
    Role("Town Hall", "flag", True, guards=1),
    Role("Court House", "scales", True),
    Role("Labour Bureau", "case", True),
    Role("Federal Office", "shield", True),
    Role("Fire House", "helmet"),
    Role("City Infirmary", "cross", True),
    Role("Civic Museum", "columns", True),
    Role("City Police HQ", "badge", True, squads=(13, 16)),
    Role("Electric Company", "bolt", True),
    Role("Washhouse", "bath"),
    Role("Railway Depot", "train", True),
    Role("Schoolhouse", "book"),
    Role("Post Office", "mail", True),
    Role("City Reservoir", "drop", True),
]
CHARITY = [Role("Relief Kitchen", "soup"), Role("Mission Hall", "church"), Role("Children's Home", "home")]
WAREHOUSE = Role("Goods Warehouse", "crate")
ROLES = (COMMERCIAL + INDUSTRY + [Role("Vacant Plot"), Role("Lodging Block"), WAREHOUSE]
         + CHARITY + CIVIC + [Role("Row House")])
