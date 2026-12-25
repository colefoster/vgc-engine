"""Look up damage: one matchup, then a small table.

    python examples/damage.py
"""

import vgc_engine

ATTACKER = "Garchomp @ Life Orb / Jolly / 252 Atk"
DEFENDERS = ["Incineroar / Careful / 252 HP", "Tyranitar @ Leftovers / 252 HP", "Dragapult", "Rillaboom / 252 HP"]
MOVES = ["Earthquake", "Dragon Claw", "Rock Slide"]

if __name__ == "__main__":
    # A set is "Species @ Item / Nature / 252 Atk / 40%", where the last part is its current HP. All but the species is optional.
    r = vgc_engine.calc(ATTACKER, DEFENDERS[0], "Earthquake", spread=True, doubles=True, reflect=True)
    print(f"{r['min']}-{r['max']} of {r['defender_max_hp']} HP ({r['min_pct']:.1f}%-{r['max_pct']:.1f}%): {r['multi_hit']['label']}")
    print("rolls:", r["rolls"])

    print(f"\n{'':32}" + "".join(f"{m:>16}" for m in MOVES))
    for defender in DEFENDERS:
        cells = [vgc_engine.calc(ATTACKER, defender, move, spread=move != "Dragon Claw") for move in MOVES]
        print(f"{defender:32}" + "".join(f"{c['min_pct']:>9.0f}-{c['max_pct']:.0f}%".rjust(16) for c in cells))
