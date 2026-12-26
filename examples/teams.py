"""Two Champions teams (Regulation M-D) that the other examples share.

A team is a JSON list of sets. `evs` are ordinary EVs, in Champions too: s Stat Points are 8 * s - 4 EVs.
"""

import json

FORMAT = "gen9championsvgc2026regmd"


def _set(species, ability, item, nature, moves, **evs):
    return {"species": species, "ability": ability, "item": item, "nature": nature, "moves": moves, "evs": evs, "level": 50}


SUN = json.dumps([
    _set("Charizard", "Blaze", "Charizardite Y", "Timid", ["Heat Wave", "Solar Beam", "Air Slash", "Protect"], spa=252, spe=252),
    _set("Whimsicott", "Prankster", "Focus Sash", "Timid", ["Tailwind", "Moonblast", "Encore", "Protect"], spa=252, spe=252),
    _set("Garchomp", "Rough Skin", "Life Orb", "Jolly", ["Earthquake", "Dragon Claw", "Rock Slide", "Protect"], atk=252, spe=252),
    _set("Incineroar", "Intimidate", "Sitrus Berry", "Careful", ["Fake Out", "Flare Blitz", "Parting Shot", "Darkest Lariat"], hp=252, spd=252),
])
SAND = json.dumps([
    _set("Tyranitar", "Sand Stream", "Leftovers", "Adamant", ["Rock Slide", "Crunch", "Low Kick", "Protect"], hp=252, atk=252),
    _set("Dragapult", "Clear Body", "Choice Specs", "Timid", ["Shadow Ball", "Draco Meteor", "U-turn", "Flamethrower"], spa=252, spe=252),
    _set("Rillaboom", "Grassy Surge", "Miracle Seed", "Adamant", ["Fake Out", "Grassy Glide", "Wood Hammer", "U-turn"], hp=252, atk=252),
    _set("Kingambit", "Defiant", "Black Glasses", "Adamant", ["Kowtow Cleave", "Sucker Punch", "Iron Head", "Protect"], hp=252, atk=252),
])
