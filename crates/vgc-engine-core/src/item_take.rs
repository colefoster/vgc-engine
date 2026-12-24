//! Whether an item lets go of its holder: PS `Pokemon.takeItem`'s TakeItem event and the
//! `singleEvent('TakeItem', ...)` of the moves that hand an item over (sim/pokemon.ts:1874-1889;
//! data/items.ts `onTakeItem`; data/mods/champions/items.ts).

use crate::battle::Battle;
use crate::data::{self, item_id as i};
use crate::pokemon::Pokemon;
use crate::side::SideRef;

/// `singleEvent('TakeItem', item, _, target, source)`: false when the item stays put. `target` is the Pokemon it is
/// checked against (its holder, or the one it is offered to), `source` the taker or giver.
///
/// Every check reads `baseSpecies`, which Transform leaves alone. A Mega Stone and an Ogerpon mask look at the
/// target only; Arceus's plates and the other forme items at either Pokemon.
pub(crate) fn allows(item: u16, target: &Pokemon, source: &Pokemon) -> bool {
    if item == u16::MAX {
        return true;
    }
    let own = target.mega_check_species();
    if stone_of(item, own) {
        return false;
    }
    let num = |p: &Pokemon| data::SPECIES[p.mega_check_species() as usize].num;
    let either = |n: i32| num(target) as i32 == n || num(source) as i32 == n;
    match item {
        i::CORNERSTONEMASK | i::HEARTHFLAMEMASK | i::WELLSPRINGMASK => num(target) != 1017,
        i::BOOSTERENERGY => !is_paradox(num(target) as i32),
        i::RUSTEDSWORD => !either(888),
        i::RUSTEDSHIELD => !either(889),
        i::ADAMANTCRYSTAL => !either(483),
        i::LUSTROUSGLOBE => !either(484),
        i::GRISEOUSCORE => !either(487),
        _ if plate_type(item).is_some() => !either(493),
        // An orb looks at the holder's base species only.
        i::REDORB => num(target) != 383,
        i::BLUEORB => num(target) != 382,
        i::DOUSEDRIVE | i::SHOCKDRIVE | i::BURNDRIVE | i::CHILLDRIVE => !either(649),
        _ if data::ITEMS[item as usize].slug.ends_with("memory") => !either(773),
        // Z-Crystals: `onTakeItem: false`.
        _ if data::ITEMS[item as usize].slug.ends_with("iumz") => false,
        _ => true,
    }
}

/// A Mega Stone of the target's own species, in any forme: Galarian Slowbro keeps Slowbronite. Floettite, Meowsticite
/// and Tatsugirinite ask for the exact formes (data/mods/champions/items.ts).
fn stone_of(item: u16, species: u16) -> bool {
    let num = |s: u16| data::SPECIES[s as usize].num;
    data::MEGA_STONES.iter().filter(|m| m.item_id == item).any(|m| {
        m.base_species_id == species
            || m.mega_species_id == species
            || (num(m.base_species_id) == num(species) && !matches!(data::ITEMS[item as usize].slug, "floettite" | "meowsticite" | "tatsugirinite"))
    })
}

/// The species with the Paradox tag (data/pokedex.ts), which leaves out Gouging Fire, Raging Bolt, Iron Boulder and
/// Iron Crown.
fn is_paradox(num: i32) -> bool {
    matches!(num, 984..=995 | 1005 | 1006 | 1009 | 1010)
}

/// PS `item.onPlate`: the type a plate gives Arceus and Judgment.
pub(crate) fn plate_type(item: u16) -> Option<u8> {
    Some(match item {
        i::FLAMEPLATE => 1,
        i::SPLASHPLATE => 2,
        i::ZAPPLATE => 3,
        i::MEADOWPLATE => 4,
        i::ICICLEPLATE => 5,
        i::FISTPLATE => 6,
        i::TOXICPLATE => 7,
        i::EARTHPLATE => 8,
        i::SKYPLATE => 9,
        i::MINDPLATE => 10,
        i::INSECTPLATE => 11,
        i::STONEPLATE => 12,
        i::SPOOKYPLATE => 13,
        i::DRACOPLATE => 14,
        i::DREADPLATE => 15,
        i::IRONPLATE => 16,
        i::PIXIEPLATE => 17,
        _ => return None,
    })
}

impl Pokemon {
    /// The held item when nothing but the item itself has a say in it leaving for `source`.
    pub(crate) fn item_for(&self, source: &Pokemon) -> Option<u16> {
        (self.item_id != u16::MAX && allows(self.item_id, self, source)).then_some(self.item_id)
    }
}

impl Battle {
    /// [`Pokemon::item_for`] for two actives. Sticky Hold is the caller's ([`Battle::sticky_hold_blocks`]).
    pub(crate) fn item_for(&self, holder: (SideRef, u8), source: (SideRef, u8)) -> Option<u16> {
        self.side(holder.0).active_mon(holder.1 as usize)?.item_for(self.side(source.0).active_mon(source.1 as usize)?)
    }
}
