//! Action-independence classifier for the factored enumerator (PR-I).
//!
//! Design: `docs/design/pr-i-action-independence.md`; soundness argument and
//! measurements: `docs/solver/action-factoring.md`.
//!
//! [`factor_groups`] splits the acting slots of one `(Battle, joint choice)`
//! cell into groups whose chance draws can be enumerated separately
//! ([`crate::factored`]). A wrong split silently corrupts the frontier, so
//! the gate is **deny by default**: every mon on the field and every chosen
//! action must be on an allow-list with a known effect class. Anything
//! unlisted (a mechanic added later, an unknown ability, item, move or
//! volatile) refuses the cell. A refusal or an over-merged group only costs
//! speed.
//!
//! **The argument.** The enumerator merges a group's draw tuples that give
//! the same canonical state with every other draw pinned, then replays one
//! real `step()` per combination of merged classes. That is exact when no
//! group's draws can change what another group's draws do or how their
//! effects show in the final state. The gate builds groups so that:
//!
//! 1. **One writer per mon.** For each mon, every action whose draws can
//!    change it is in one group: attackers (spread targets included),
//!    status-move users, and the mon's own action when it changes itself
//!    (recoil, drain, Life Orb, Shell Bell, a self stat change, contact
//!    punishment it takes, a status move on itself, waking / thawing,
//!    confusion). The target's own reactions to a hit (Focus Sash, Sturdy,
//!    berries, fainting) belong to the hit.
//! 2. **Reads follow writes.** When a mon's action reads its own state that
//!    an earlier action of another group may have changed (a secondary
//!    effect or status move on it, an on-hit ability / item such as
//!    Berserk or Weakness Policy, an HP-threshold ability such as Blaze),
//!    the writer joins the reader's group. Turn order comes from the
//!    resolved queue; a speed tie refuses the cell, a Mega Evolution makes
//!    every writer count as earlier.
//! 3. **No other channels.** No draw-dependent field, side or ally effect
//!    (weather, terrain, screens, redirection, Helping Hand, ally-presence
//!    abilities), no reordering (speed changes before acting, Unburden after
//!    a hit), no pivots, no forced moves (Encore), no mid-turn picks.
//!
//! A mon's fainting only removes its own action (its draws go unconsumed),
//! which the enumerator checks. The enumerator's runtime guards (every draw
//! keyed to an acting slot and one of its declared targets; consumption and
//! counter-factual checks) back the gate up, see [`crate::factored`].

use vgc_engine_core::data::{self, ability_id, item_id, move_id};
use vgc_engine_core::{action_order, Battle, Choice, Pokemon, Rng, SideRef, Status, VolatileKind};

/// Result of the factorability pre-check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Factorability {
    /// Every acting slot enumerates on its own.
    FullyFactor,
    /// Acting slots (absolute: P1 0-1, P2 2-3) that must enumerate jointly;
    /// the groups are independent of each other. Slots with no action are
    /// omitted.
    PartialFactor { groups: Vec<Vec<u8>> },
    /// No independent split: use the full cross product.
    NoFactor,
}

// Damaging-move effect classes.
const SPREAD: u8 = 1;
/// Changes the target beyond HP (status, volatile, stat stages, item).
const EFFECT: u8 = 2;
/// Changes the user's HP (recoil, drain, crash damage).
const SELF_HP: u8 = 4;
/// Changes the user's stat stages.
const SELF_STAGES: u8 = 8;
const MULTI: u8 = 16;
/// Reads its user's own state (HP, speed, stat stages, item).
const READS_SELF: u8 = 32;

/// Damaging moves with their effect classes. Generated from PS
/// `data/moves.ts` with the `champions` / `championsregmb` mods applied: a
/// move is listed only when every key of its entry is plain data or one of
/// `secondary` / `secondaries` (target status, volatile or stat stages, or
/// user stat stages), `recoil`, `drain`, `self` / `selfBoost` (stat stages
/// only), `multihit`, `hasCrashDamage`, `mindBlownRecoil`, `thawsTarget`;
/// no callbacks, charge / recharge turns, future moves or pledges; target
/// single or all-adjacent.
const DAMAGING_MOVES: &[(u16, u8)] = &[
    (move_id::ABSORB, SELF_HP),
    (move_id::ACCELEROCK, 0),
    (move_id::ACID, EFFECT | SPREAD),
    (move_id::ACIDSPRAY, EFFECT),
    (move_id::AERIALACE, 0),
    (move_id::AEROBLAST, 0),
    (move_id::AIRCUTTER, SPREAD),
    (move_id::AIRSLASH, EFFECT),
    (move_id::ANCIENTPOWER, SELF_STAGES),
    (move_id::APPLEACID, EFFECT),
    (move_id::AQUACUTTER, 0),
    (move_id::AQUAJET, 0),
    (move_id::AQUASTEP, SELF_STAGES),
    (move_id::AQUATAIL, 0),
    (move_id::ARMORCANNON, SELF_STAGES),
    (move_id::ARMTHRUST, MULTI),
    (move_id::ASTONISH, EFFECT),
    (move_id::ASTRALBARRAGE, SPREAD),
    (move_id::ATTACKORDER, 0),
    (move_id::AURASPHERE, 0),
    (move_id::AURORABEAM, EFFECT),
    (move_id::BEHEMOTHBASH, 0),
    (move_id::BEHEMOTHBLADE, 0),
    (move_id::BITE, EFFECT),
    (move_id::BITTERBLADE, SELF_HP),
    (move_id::BITTERMALICE, EFFECT),
    (move_id::BLAZEKICK, EFFECT),
    (move_id::BLOODMOON, 0),
    (move_id::BLUEFLARE, EFFECT),
    (move_id::BODYPRESS, 0),
    (move_id::BODYSLAM, EFFECT),
    (move_id::BOLTSTRIKE, EFFECT),
    (move_id::BONERUSH, MULTI),
    (move_id::BOOMBURST, SPREAD),
    (move_id::BRANCHPOKE, 0),
    (move_id::BRAVEBIRD, SELF_HP),
    (move_id::BREAKINGSWIPE, EFFECT | SPREAD),
    (move_id::BRUTALSWING, SPREAD),
    (move_id::BUBBLEBEAM, EFFECT),
    (move_id::BUGBUZZ, EFFECT),
    (move_id::BULLDOZE, EFFECT | SPREAD),
    (move_id::BULLETPUNCH, 0),
    (move_id::BULLETSEED, MULTI),
    (move_id::CHARGEBEAM, SELF_STAGES),
    (move_id::CHILLINGWATER, EFFECT),
    (move_id::CLANGINGSCALES, SPREAD | SELF_STAGES),
    (move_id::CLOSECOMBAT, SELF_STAGES),
    (move_id::CONFUSION, EFFECT),
    (move_id::CRABHAMMER, 0),
    (move_id::CROSSCHOP, 0),
    (move_id::CROSSPOISON, EFFECT),
    (move_id::CRUNCH, EFFECT),
    (move_id::CRUSHCLAW, EFFECT),
    (move_id::DARKESTLARIAT, 0),
    (move_id::DARKPULSE, EFFECT),
    (move_id::DAZZLINGGLEAM, SPREAD),
    (move_id::DISARMINGVOICE, SPREAD),
    (move_id::DISCHARGE, EFFECT | SPREAD),
    (move_id::DOUBLEEDGE, SELF_HP),
    (move_id::DOUBLEHIT, MULTI),
    (move_id::DOUBLEKICK, MULTI),
    (move_id::DRACOMETEOR, SELF_STAGES),
    (move_id::DRAGONASCENT, SELF_STAGES),
    (move_id::DRAGONBREATH, EFFECT),
    (move_id::DRAGONCLAW, 0),
    (move_id::DRAGONHAMMER, 0),
    (move_id::DRAGONPULSE, 0),
    (move_id::DRAGONRUSH, EFFECT),
    (move_id::DRAININGKISS, SELF_HP),
    (move_id::DRAINPUNCH, SELF_HP),
    (move_id::DRILLPECK, 0),
    (move_id::DRILLRUN, 0),
    (move_id::DRUMBEATING, EFFECT),
    (move_id::DUALWINGBEAT, MULTI),
    (move_id::DYNAMAXCANNON, 0),
    (move_id::DYNAMICPUNCH, EFFECT),
    (move_id::EARTHPOWER, EFFECT),
    (move_id::EARTHQUAKE, SPREAD),
    (move_id::ELECTROWEB, EFFECT | SPREAD),
    (move_id::EMBER, EFFECT),
    (move_id::ENERGYBALL, EFFECT),
    (move_id::ESPERWING, SELF_STAGES),
    (move_id::EXTRASENSORY, EFFECT),
    (move_id::EXTREMESPEED, 0),
    (move_id::FAIRYWIND, 0),
    (move_id::FALSESURRENDER, 0),
    (move_id::FIERYDANCE, SELF_STAGES),
    (move_id::FIERYWRATH, EFFECT | SPREAD),
    (move_id::FIREBLAST, EFFECT),
    (move_id::FIREFANG, EFFECT),
    (move_id::FIRELASH, EFFECT),
    (move_id::FIREPUNCH, EFFECT),
    (move_id::FLAMECHARGE, SELF_STAGES),
    (move_id::FLAMETHROWER, EFFECT),
    (move_id::FLAMEWHEEL, EFFECT),
    (move_id::FLAREBLITZ, EFFECT | SELF_HP),
    (move_id::FLASHCANNON, EFFECT),
    (move_id::FLEURCANNON, SELF_STAGES),
    (move_id::FLOWERTRICK, 0),
    (move_id::FOCUSBLAST, EFFECT),
    (move_id::FORCEPALM, EFFECT),
    (move_id::FREEZINGGLARE, EFFECT),
    (move_id::FROSTBREATH, 0),
    (move_id::FURYATTACK, MULTI),
    (move_id::FURYSWIPES, MULTI),
    (move_id::GIGADRAIN, SELF_HP),
    (move_id::GIGATONHAMMER, 0),
    (move_id::GLACIALLANCE, SPREAD),
    (move_id::GLACIATE, EFFECT | SPREAD),
    (move_id::GUNKSHOT, EFFECT),
    (move_id::GUST, 0),
    (move_id::HAMMERARM, SELF_STAGES),
    (move_id::HEADBUTT, EFFECT),
    (move_id::HEADLONGRUSH, SELF_STAGES),
    (move_id::HEADSMASH, SELF_HP),
    (move_id::HEATWAVE, EFFECT | SPREAD),
    (move_id::HIGHHORSEPOWER, 0),
    (move_id::HORNATTACK, 0),
    (move_id::HORNLEECH, SELF_HP),
    (move_id::HYDROPUMP, 0),
    (move_id::HYDROSTEAM, EFFECT),
    (move_id::HYPERDRILL, 0),
    (move_id::HYPERVOICE, SPREAD),
    (move_id::ICEBEAM, EFFECT),
    (move_id::ICEFANG, EFFECT),
    (move_id::ICEHAMMER, SELF_STAGES),
    (move_id::ICEPUNCH, EFFECT),
    (move_id::ICESHARD, 0),
    (move_id::ICICLECRASH, EFFECT),
    (move_id::ICICLESPEAR, MULTI),
    (move_id::ICYWIND, EFFECT | SPREAD),
    (move_id::INFERNO, EFFECT),
    (move_id::IRONHEAD, EFFECT),
    (move_id::IRONTAIL, EFFECT),
    (move_id::JETPUNCH, 0),
    (move_id::KOWTOWCLEAVE, 0),
    (move_id::LAVAPLUME, EFFECT | SPREAD),
    (move_id::LEAFAGE, 0),
    (move_id::LEAFBLADE, 0),
    (move_id::LEAFSTORM, SELF_STAGES),
    (move_id::LEECHLIFE, SELF_HP),
    (move_id::LICK, EFFECT),
    (move_id::LIQUIDATION, EFFECT),
    (move_id::LOWSWEEP, EFFECT),
    (move_id::LUMINACRASH, EFFECT),
    (move_id::LUNGE, EFFECT),
    (move_id::LUSTERPURGE, EFFECT),
    (move_id::MACHPUNCH, 0),
    (move_id::MAGICALLEAF, 0),
    (move_id::MAKEITRAIN, SPREAD | SELF_STAGES),
    (move_id::MALIGNANTCHAIN, EFFECT),
    (move_id::MATCHAGOTCHA, EFFECT | SELF_HP | SPREAD),
    (move_id::MEGADRAIN, SELF_HP),
    (move_id::MEGAHORN, 0),
    (move_id::MEGAKICK, 0),
    (move_id::MEGAPUNCH, 0),
    (move_id::METALCLAW, SELF_STAGES),
    (move_id::METEORMASH, SELF_STAGES),
    (move_id::MIGHTYCLEAVE, 0),
    (move_id::MISTBALL, EFFECT),
    (move_id::MOONBLAST, EFFECT),
    (move_id::MOUNTAINGALE, EFFECT),
    (move_id::MUDDYWATER, EFFECT | SPREAD),
    (move_id::MUDSHOT, EFFECT),
    (move_id::MUDSLAP, EFFECT),
    (move_id::MYSTICALFIRE, EFFECT),
    (move_id::MYSTICALPOWER, SELF_STAGES),
    (move_id::NIGHTDAZE, EFFECT),
    (move_id::NIGHTSLASH, 0),
    (move_id::NUZZLE, EFFECT),
    (move_id::ORIGINPULSE, SPREAD),
    (move_id::OVERDRIVE, SPREAD),
    (move_id::OVERHEAT, SELF_STAGES),
    (move_id::PARABOLICCHARGE, SELF_HP | SPREAD),
    (move_id::PAYDAY, 0),
    (move_id::PECK, 0),
    (move_id::PETALBLIZZARD, SPREAD),
    (move_id::PINMISSILE, MULTI),
    (move_id::PLAYROUGH, EFFECT),
    (move_id::POISONFANG, EFFECT),
    (move_id::POISONJAB, EFFECT),
    (move_id::POISONSTING, EFFECT),
    (move_id::POISONTAIL, EFFECT),
    (move_id::POUNCE, EFFECT),
    (move_id::POUND, 0),
    (move_id::POWDERSNOW, EFFECT | SPREAD),
    (move_id::POWERGEM, 0),
    (move_id::POWERWHIP, 0),
    (move_id::PRECIPICEBLADES, SPREAD),
    (move_id::PSYBEAM, EFFECT),
    (move_id::PSYCHIC, EFFECT),
    (move_id::PSYCHICNOISE, EFFECT),
    (move_id::PSYCHOBOOST, SELF_STAGES),
    (move_id::PSYCHOCUT, 0),
    (move_id::PSYSHIELDBASH, SELF_STAGES),
    (move_id::PSYSHOCK, 0),
    (move_id::PSYSTRIKE, 0),
    (move_id::PYROBALL, EFFECT),
    (move_id::QUICKATTACK, 0),
    (move_id::RAZORLEAF, SPREAD),
    (move_id::RAZORSHELL, EFFECT),
    (move_id::ROCKBLAST, MULTI),
    (move_id::ROCKSLIDE, EFFECT | SPREAD),
    (move_id::ROCKSMASH, EFFECT),
    (move_id::ROCKTHROW, 0),
    (move_id::ROCKTOMB, EFFECT),
    (move_id::SACREDFIRE, EFFECT),
    (move_id::SACREDSWORD, 0),
    (move_id::SCALD, EFFECT),
    (move_id::SCALESHOT, MULTI | SELF_STAGES),
    (move_id::SCORCHINGSANDS, EFFECT),
    (move_id::SCRATCH, 0),
    (move_id::SECRETSWORD, 0),
    (move_id::SEEDBOMB, 0),
    (move_id::SEEDFLARE, EFFECT),
    (move_id::SHADOWBALL, EFFECT),
    (move_id::SHADOWCLAW, 0),
    (move_id::SHADOWPUNCH, 0),
    (move_id::SHADOWSNEAK, 0),
    (move_id::SHOCKWAVE, 0),
    (move_id::SKITTERSMACK, EFFECT),
    (move_id::SLAM, 0),
    (move_id::SLASH, 0),
    (move_id::SLUDGE, EFFECT),
    (move_id::SLUDGEBOMB, EFFECT),
    (move_id::SLUDGEWAVE, EFFECT | SPREAD),
    (move_id::SMARTSTRIKE, 0),
    (move_id::SMOG, EFFECT),
    (move_id::SNARL, EFFECT | SPREAD),
    (move_id::SPACIALREND, 0),
    (move_id::SPARK, EFFECT),
    (move_id::SPINOUT, SELF_STAGES),
    (move_id::SPIRITBREAK, EFFECT),
    (move_id::SPRINGTIDESTORM, EFFECT | SPREAD),
    (move_id::STEAMERUPTION, EFFECT),
    (move_id::STEELWING, SELF_STAGES),
    (move_id::STOMP, EFFECT),
    (move_id::STONEEDGE, 0),
    (move_id::STRANGESTEAM, EFFECT),
    (move_id::STRENGTH, 0),
    (move_id::STRUGGLEBUG, EFFECT | SPREAD),
    (move_id::SUPERPOWER, SELF_STAGES),
    (move_id::SURF, SPREAD),
    (move_id::SURGINGSTRIKES, MULTI),
    (move_id::SWIFT, SPREAD),
    (move_id::TACHYONCUTTER, MULTI),
    (move_id::TACKLE, 0),
    (move_id::TAILSLAP, MULTI),
    (move_id::TAKEDOWN, SELF_HP),
    (move_id::THUNDERBOLT, EFFECT),
    (move_id::THUNDERFANG, EFFECT),
    (move_id::THUNDEROUSKICK, EFFECT),
    (move_id::THUNDERPUNCH, EFFECT),
    (move_id::THUNDERSHOCK, EFFECT),
    (move_id::TORCHSONG, SELF_STAGES),
    (move_id::TRAILBLAZE, SELF_STAGES),
    (move_id::TRIPLEARROWS, EFFECT),
    (move_id::TRIPLEDIVE, MULTI),
    (move_id::TROPKICK, EFFECT),
    (move_id::TWINBEAM, MULTI),
    (move_id::TWISTER, EFFECT | SPREAD),
    (move_id::VACUUMWAVE, 0),
    (move_id::VINEWHIP, 0),
    (move_id::VISEGRIP, 0),
    (move_id::VOLTTACKLE, EFFECT | SELF_HP),
    (move_id::WATERFALL, EFFECT),
    (move_id::WATERGUN, 0),
    (move_id::WATERPULSE, EFFECT),
    (move_id::WAVECRASH, SELF_HP),
    (move_id::WICKEDBLOW, 0),
    (move_id::WILDCHARGE, SELF_HP),
    (move_id::WINGATTACK, 0),
    (move_id::WOODHAMMER, SELF_HP),
    (move_id::XSCISSOR, 0),
    (move_id::ZAPCANNON, EFFECT),
    (move_id::ZENHEADBUTT, EFFECT),
    (move_id::ZINGZAP, EFFECT),
];

/// Damaging moves with callbacks, audited by hand: their callbacks read only
/// state the gate keeps fixed (weather, weights, the turn count) or the
/// target's item (written only by the target's own group).
///
/// - Weather / terrain readers (fixed within the turn): Weather Ball,
///   Hurricane, Blizzard, Thunder, Grassy Glide, Rising Voltage, Terrain
///   Pulse, Expanding Force (spread in Psychic Terrain: its extra target's
///   draws fail the enumerator's site check), Solar Beam / Blade and Electro
///   Shot (charge or fire: either way only the user changes).
/// - Weight / last-turn readers: Low Kick, Grass Knot, Heavy Slam, Heat
///   Crash, Stomping Tantrum.
/// - Target effects: Fake Out, Knock Off (also reads the target's item),
///   Throat Chop, Dire Claw, Feint.
/// - Readers of the user's own state (HP, speed, stages, item): Eruption,
///   Water Spout, Dragon Energy, Final Gambit, Gyro Ball, Electro Ball,
///   Power Trip, Stored Power, Acrobatics.
/// - User-only effects: Hyper Beam, Giga Impact (recharge), Double Shock.
const AUDITED_DAMAGING: &[(u16, u8)] = &[
    (move_id::WEATHERBALL, 0),
    (move_id::HURRICANE, EFFECT),
    (move_id::BLIZZARD, EFFECT),
    (move_id::THUNDER, EFFECT),
    (move_id::GRASSYGLIDE, 0),
    (move_id::RISINGVOLTAGE, 0),
    (move_id::TERRAINPULSE, 0),
    (move_id::EXPANDINGFORCE, 0),
    (move_id::SOLARBEAM, SELF_STAGES),
    (move_id::SOLARBLADE, SELF_STAGES),
    (move_id::ELECTROSHOT, SELF_STAGES),
    (move_id::LOWKICK, 0),
    (move_id::GRASSKNOT, 0),
    (move_id::HEAVYSLAM, 0),
    (move_id::HEATCRASH, 0),
    (move_id::STOMPINGTANTRUM, 0),
    (move_id::FAKEOUT, EFFECT),
    (move_id::KNOCKOFF, EFFECT),
    (move_id::THROATCHOP, EFFECT),
    (move_id::DIRECLAW, EFFECT),
    (move_id::FEINT, EFFECT),
    (move_id::ERUPTION, SPREAD | READS_SELF),
    (move_id::WATERSPOUT, SPREAD | READS_SELF),
    (move_id::DRAGONENERGY, SPREAD | READS_SELF),
    (move_id::FINALGAMBIT, READS_SELF | SELF_HP),
    (move_id::GYROBALL, READS_SELF),
    (move_id::ELECTROBALL, READS_SELF),
    (move_id::POWERTRIP, READS_SELF),
    (move_id::STOREDPOWER, READS_SELF),
    (move_id::ACROBATICS, READS_SELF),
    (move_id::HYPERBEAM, SELF_STAGES),
    (move_id::GIGAIMPACT, SELF_STAGES),
    (move_id::DOUBLESHOCK, SELF_STAGES),
];

/// Screen breakers: plain single-target hits when the target's side has no
/// Reflect, Light Screen or Aurora Veil (screens cannot appear mid turn:
/// every screen-setting move is unlisted).
const SCREEN_BREAKERS: &[u16] = &[move_id::PSYCHICFANGS, move_id::BRICKBREAK, move_id::RAGINGBULL];

/// Protect-likes with no side effect (a repeated use draws; that draw stays
/// in the user's own group).
const SHIELD_MOVES: &[u16] = &[move_id::PROTECT, move_id::DETECT];

/// Protect-likes that also hurt or status a contact attacker (no draw): the
/// attacker changes itself, like contact punishment.
const PUNISH_SHIELD_MOVES: &[u16] =
    &[move_id::SPIKYSHIELD, move_id::KINGSSHIELD, move_id::BANEFULBUNKER, move_id::BURNINGBULWARK];

/// Status moves that only change their user, deterministically.
const SELF_STATUS_MOVES: &[u16] = &[
    move_id::SWORDSDANCE, move_id::NASTYPLOT, move_id::CALMMIND, move_id::BULKUP, move_id::DRAGONDANCE,
    move_id::SHELLSMASH, move_id::COIL, move_id::QUIVERDANCE, move_id::IRONDEFENSE, move_id::AMNESIA,
    move_id::AGILITY, move_id::ROCKPOLISH, move_id::RECOVER, move_id::ROOST, move_id::SLACKOFF,
    move_id::SOFTBOILED, move_id::SHOREUP, move_id::SYNTHESIS, move_id::MOONLIGHT, move_id::MORNINGSUN,
    move_id::FOCUSENERGY, move_id::CLANGOROUSSOUL, move_id::WORKUP, move_id::GROWTH, move_id::COSMICPOWER,
    move_id::ACIDARMOR, move_id::VICTORYDANCE, move_id::FILLETAWAY, move_id::BELLYDRUM,
];

/// Single-target status moves whose effect stays on the target.
const TARGET_STATUS_MOVES: &[u16] = &[
    move_id::WILLOWISP, move_id::THUNDERWAVE, move_id::TOXIC, move_id::TAUNT, move_id::HYPNOSIS,
    move_id::SPORE, move_id::SLEEPPOWDER, move_id::GLARE, move_id::STUNSPORE, move_id::CONFUSERAY,
    move_id::CHARM, move_id::FAKETEARS, move_id::SCREECH, move_id::SCARYFACE, move_id::METALSOUND,
    move_id::FEATHERDANCE, move_id::DISABLE, move_id::TORMENT,
];

/// Abilities with no draw-dependent effect on anyone: static modifiers,
/// immunities, entry-only effects (resolved deterministically before any
/// draw), own end-of-turn effects, switching rules. Nothing that protects
/// or boosts an ally (it lapses when the holder faints: the Veils, Damp).
const STATIC_ABILITIES: &[u16] = &[
    ability_id::INTIMIDATE, ability_id::DROUGHT, ability_id::DRIZZLE, ability_id::SANDSTREAM,
    ability_id::SNOWWARNING, ability_id::ELECTRICSURGE, ability_id::GRASSYSURGE, ability_id::PSYCHICSURGE,
    ability_id::MISTYSURGE, ability_id::HOSPITALITY, ability_id::FRISK, ability_id::ANTICIPATION,
    ability_id::FOREWARN, ability_id::SCREENCLEANER, ability_id::PRESSURE,
    ability_id::ADAPTABILITY, ability_id::TECHNICIAN, ability_id::TOUGHCLAWS, ability_id::HUGEPOWER,
    ability_id::PUREPOWER, ability_id::SHEERFORCE, ability_id::IRONFIST, ability_id::STRONGJAW,
    ability_id::SHARPNESS, ability_id::MEGALAUNCHER, ability_id::PIXILATE, ability_id::AERILATE,
    ability_id::REFRIGERATE, ability_id::GALVANIZE, ability_id::SNIPER, ability_id::SUPERLUCK,
    ability_id::TINTEDLENS, ability_id::PUNKROCK, ability_id::LIQUIDVOICE, ability_id::STEELWORKER,
    ability_id::DRAGONSMAW, ability_id::TRANSISTOR, ability_id::ROCKYPAYLOAD, ability_id::SANDFORCE,
    ability_id::STAKEOUT, ability_id::MERCILESS, ability_id::NEUROFORCE, ability_id::SCRAPPY,
    ability_id::MINDSEYE, ability_id::KEENEYE, ability_id::COMPOUNDEYES, ability_id::NOGUARD,
    ability_id::HUSTLE, ability_id::GUTS, ability_id::TOXICBOOST, ability_id::FLAREBOOST,
    ability_id::SUPREMEOVERLORD, ability_id::ORICHALCUMPULSE, ability_id::HADRONENGINE,
    ability_id::PROTOSYNTHESIS, ability_id::QUARKDRIVE, ability_id::UNSEENFIST, ability_id::INFILTRATOR,
    ability_id::MOLDBREAKER, ability_id::TERAVOLT, ability_id::TURBOBLAZE, ability_id::LONGREACH,
    ability_id::ROCKHEAD, ability_id::PARENTALBOND, ability_id::SKILLLINK,
    ability_id::LEVITATE, ability_id::THICKFAT, ability_id::FILTER, ability_id::SOLIDROCK,
    ability_id::PRISMARMOR, ability_id::FLUFFY, ability_id::ICESCALES, ability_id::FURCOAT,
    ability_id::MULTISCALE, ability_id::SHADOWSHIELD, ability_id::HEATPROOF, ability_id::WATERBUBBLE,
    ability_id::MARVELSCALE, ability_id::UNAWARE, ability_id::STURDY, ability_id::BATTLEARMOR,
    ability_id::SHELLARMOR, ability_id::OVERCOAT, ability_id::BULLETPROOF, ability_id::SOUNDPROOF,
    ability_id::QUEENLYMAJESTY, ability_id::DAZZLING, ability_id::ARMORTAIL,
    ability_id::CLEARBODY, ability_id::WHITESMOKE, ability_id::FULLMETALBODY, ability_id::HYPERCUTTER,
    ability_id::BIGPECKS, ability_id::INNERFOCUS, ability_id::OBLIVIOUS, ability_id::OWNTEMPO,
    ability_id::GOODASGOLD, ability_id::PURIFYINGSALT, ability_id::MAGICGUARD,
    ability_id::INSOMNIA, ability_id::VITALSPIRIT, ability_id::LIMBER, ability_id::IMMUNITY,
    ability_id::WATERVEIL, ability_id::MAGMAARMOR, ability_id::LEAFGUARD, ability_id::STALWART,
    ability_id::PROPELLERTAIL,
    ability_id::CHLOROPHYLL, ability_id::SWIFTSWIM, ability_id::SANDRUSH, ability_id::SLUSHRUSH,
    ability_id::QUICKFEET, ability_id::SPEEDBOOST, ability_id::SOLARPOWER, ability_id::RAINDISH,
    ability_id::ICEBODY, ability_id::POISONHEAL,
    ability_id::PRANKSTER, ability_id::REGENERATOR, ability_id::NATURALCURE, ability_id::RUNAWAY,
    ability_id::SHADOWTAG, ability_id::ARENATRAP, ability_id::MAGNETPULL,
];

/// Abilities and moves whose holder can speed up (or gain priority) mid
/// turn: a weather / terrain change from a switch-in, a status, a lost item,
/// a popped Air Balloon. Any of them makes the turn order unreliable.
const SPEED_DYNAMIC_ABILITIES: &[u16] = &[
    ability_id::CHLOROPHYLL, ability_id::SWIFTSWIM, ability_id::SANDRUSH, ability_id::SLUSHRUSH,
    ability_id::QUICKFEET, ability_id::PROTOSYNTHESIS, ability_id::QUARKDRIVE, ability_id::UNBURDEN,
];

/// Abilities whose holder's own later action reads its HP.
const HP_READER_ABILITIES: &[u16] =
    &[ability_id::BLAZE, ability_id::TORRENT, ability_id::OVERGROW, ability_id::SWARM, ability_id::DEFEATIST];

/// Abilities that change their holder (not its speed) when it is hit:
/// stat stages, an absorb heal or boost, a charge.
const ON_HIT_ABILITIES: &[u16] = &[
    ability_id::STAMINA, ability_id::BERSERK, ability_id::JUSTIFIED, ability_id::ANGERPOINT,
    ability_id::WATERCOMPACTION, ability_id::THERMALEXCHANGE, ability_id::ELECTROMORPHOSIS,
    ability_id::WINDPOWER, ability_id::SAPSIPPER, ability_id::FLASHFIRE, ability_id::WATERABSORB,
    ability_id::VOLTABSORB, ability_id::EARTHEATER, ability_id::WELLBAKEDBODY, ability_id::DEFIANT,
    ability_id::COMPETITIVE, ability_id::DRYSKIN,
];

/// Abilities that damage a contact attacker (no draw).
const CONTACT_PUNISH_ABILITIES: &[u16] = &[ability_id::ROUGHSKIN, ability_id::IRONBARBS];

/// Items with no draw-dependent effect on anyone but their holder's one
/// writer group (static modifiers, reactions to a hit, own residuals).
/// Mega stones are allowed separately.
const STATIC_ITEMS: &[u16] = &[
    item_id::LEFTOVERS, item_id::BLACKSLUDGE, item_id::SITRUSBERRY, item_id::ORANBERRY,
    item_id::LUMBERRY, item_id::FOCUSSASH, item_id::CHOICESCARF, item_id::CHOICEBAND,
    item_id::CHOICESPECS, item_id::ASSAULTVEST, item_id::EXPERTBELT, item_id::MUSCLEBAND,
    item_id::WISEGLASSES, item_id::SCOPELENS, item_id::RAZORCLAW, item_id::WIDELENS,
    item_id::BRIGHTPOWDER, item_id::SAFETYGOGGLES, item_id::COVERTCLOAK, item_id::CLEARAMULET,
    item_id::ABILITYSHIELD, item_id::PROTECTIVEPADS, item_id::PUNCHINGGLOVE, item_id::LOADEDDICE,
    item_id::EVIOLITE, item_id::LIGHTCLAY, item_id::TERRAINEXTENDER, item_id::HEATROCK,
    item_id::DAMPROCK, item_id::SMOOTHROCK, item_id::ICYROCK, item_id::BOOSTERENERGY,
    item_id::GRASSYSEED, item_id::ELECTRICSEED, item_id::PSYCHICSEED, item_id::MISTYSEED,
    item_id::CHARCOAL, item_id::MYSTICWATER, item_id::MIRACLESEED, item_id::MAGNET,
    item_id::NEVERMELTICE, item_id::BLACKBELT, item_id::POISONBARB, item_id::SOFTSAND,
    item_id::SHARPBEAK, item_id::TWISTEDSPOON, item_id::SILVERPOWDER, item_id::HARDSTONE,
    item_id::SPELLTAG, item_id::DRAGONFANG, item_id::BLACKGLASSES, item_id::METALCOAT,
    item_id::SILKSCARF, item_id::FAIRYFEATHER,
    item_id::OCCABERRY, item_id::PASSHOBERRY, item_id::WACANBERRY, item_id::RINDOBERRY,
    item_id::YACHEBERRY, item_id::CHOPLEBERRY, item_id::KEBIABERRY, item_id::SHUCABERRY,
    item_id::COBABERRY, item_id::PAYAPABERRY, item_id::TANGABERRY, item_id::CHARTIBERRY,
    item_id::KASIBBERRY, item_id::HABANBERRY, item_id::COLBURBERRY, item_id::BABIRIBERRY,
    item_id::CHILANBERRY, item_id::ROSELIBERRY,
];

/// Items that change their holder's HP when it attacks.
const SELF_HP_ITEMS: &[u16] = &[item_id::LIFEORB, item_id::SHELLBELL];

/// Items that change their holder (not its speed) when it is hit.
const ON_HIT_ITEMS: &[u16] = &[
    item_id::WEAKNESSPOLICY, item_id::ABSORBBULB, item_id::CELLBATTERY, item_id::LUMINOUSMOSS,
    item_id::SNOWBALL, item_id::KEEBERRY, item_id::MARANGABERRY, item_id::AIRBALLOON,
];

/// Volatiles with no draw and no cross-mon effect this turn.
const STATIC_VOLATILES: &[VolatileKind] = &[
    VolatileKind::None, VolatileKind::Taunt, VolatileKind::Disable, VolatileKind::Torment,
    VolatileKind::HealBlock, VolatileKind::Embargo, VolatileKind::Imprison, VolatileKind::FocusEnergy,
    VolatileKind::LaserFocus, VolatileKind::Charge, VolatileKind::Stockpile, VolatileKind::Foresight,
    VolatileKind::MiracleEye, VolatileKind::Tarshot, VolatileKind::GlaiveRush, VolatileKind::SaltCure,
    VolatileKind::DragonCheer, VolatileKind::ThroatChop, VolatileKind::Minimize, VolatileKind::PowerTrick,
    VolatileKind::LockOn, VolatileKind::JustSwitchedIn, VolatileKind::ToxicCounter, VolatileKind::Locked,
    VolatileKind::Encore, VolatileKind::Stall, VolatileKind::Ingrain, VolatileKind::AquaRing,
    VolatileKind::MagnetRise, VolatileKind::Telekinesis, VolatileKind::GastroAcid,
    VolatileKind::SmackdownGrounded, VolatileKind::GravityGrounded, VolatileKind::NoRetreat,
    VolatileKind::PerishSong, VolatileKind::FlashFire, VolatileKind::Attract,
    // Changes its own holder (self-hit / wake-up): makes the holder a writer of itself.
    VolatileKind::Confusion, VolatileKind::Sleep,
];

fn is_mega_stone(item: u16) -> bool {
    data::MEGA_STONES.iter().any(|m| m.item_id == item)
}

/// Why a mon refuses the cell, or `None` if all its traits are listed.
fn mon_refusal(mon: &Pokemon) -> Option<&'static str> {
    let ab = mon.effective_ability_id();
    let item = mon.effective_item_id();
    if !(STATIC_ABILITIES.contains(&ab)
        || HP_READER_ABILITIES.contains(&ab)
        || ON_HIT_ABILITIES.contains(&ab)
        || CONTACT_PUNISH_ABILITIES.contains(&ab)
        || ab == ability_id::UNBURDEN)
    {
        return Some("ability");
    }
    if !(item == 0
        || STATIC_ITEMS.contains(&item)
        || SELF_HP_ITEMS.contains(&item)
        || ON_HIT_ITEMS.contains(&item)
        || item == item_id::ROCKYHELMET
        || is_mega_stone(item))
    {
        return Some("item");
    }
    if mon.volatiles.items[..mon.volatiles.len as usize].iter().any(|v| !STATIC_VOLATILES.contains(&v.kind)) {
        return Some("volatile");
    }
    None
}

/// The mon changes itself through its own draws when it tries to act
/// (wake-up / thaw, confusion self-hit).
fn self_changing_state(mon: &Pokemon) -> bool {
    matches!(mon.status, Status::Sleep | Status::Freeze)
        || mon.volatiles.items[..mon.volatiles.len as usize]
            .iter()
            .any(|v| matches!(v.kind, VolatileKind::Confusion | VolatileKind::Sleep))
}

fn reacts_to_hits(mon: &Pokemon) -> bool {
    let ab = mon.effective_ability_id();
    HP_READER_ABILITIES.contains(&ab) || ON_HIT_ABILITIES.contains(&ab) || ON_HIT_ITEMS.contains(&mon.effective_item_id())
}

fn punishes_contact(mon: &Pokemon) -> bool {
    CONTACT_PUNISH_ABILITIES.contains(&mon.effective_ability_id()) || mon.effective_item_id() == item_id::ROCKYHELMET
}

/// Absolute slot (`side * 2 + slot`, the `RngKey` encoding).
fn abs(side: SideRef, slot: u8) -> usize {
    match side {
        SideRef::P1 => slot as usize,
        SideRef::P2 => 2 + slot as usize,
    }
}

fn side_of(abs_slot: usize) -> (SideRef, usize) {
    if abs_slot < 2 { (SideRef::P1, abs_slot) } else { (SideRef::P2, abs_slot - 2) }
}

/// One slot's action as the gate models it.
#[derive(Clone, Copy)]
enum Act {
    Pass,
    /// Protect-like; `punish` = also changes a contact attacker.
    Shield { punish: bool },
    Switch(u8),
    /// Status move on the user only.
    SelfStatus,
    /// Damaging move (`flags`: effect classes) or single-target status move
    /// (`flags == EFFECT`), with the slots it can change.
    Hit { flags: u8, targets: u8, contact: bool },
}

fn act_of(battle: &Battle, side: SideRef, c: &Choice, active: usize) -> Result<Act, &'static str> {
    let (slot, move_slot, target) = match *c {
        Choice::Pass { .. } => return Ok(Act::Pass),
        Choice::Switch { team_index, .. } => return Ok(Act::Switch(team_index)),
        Choice::Move { actor_slot, move_slot, target }
        | Choice::Terastallize { actor_slot, move_slot, target }
        | Choice::MegaEvolve { actor_slot, move_slot, target } => (actor_slot, move_slot, target),
    };
    let mon = battle.side(side).active_mon(slot as usize).ok_or("actor")?;
    // Struggle / recharge sentinels and empty slots are not listed.
    let mid = *mon.moves.get(move_slot as usize).ok_or("move")?;
    let def = battle.moves().get(mid as usize).ok_or("move")?;
    if SHIELD_MOVES.contains(&mid) {
        return Ok(Act::Shield { punish: false });
    }
    if PUNISH_SHIELD_MOVES.contains(&mid) {
        return Ok(Act::Shield { punish: true });
    }
    if SELF_STATUS_MOVES.contains(&mid) {
        return Ok(Act::SelfStatus);
    }
    let alive = |a: usize| {
        let (s, i) = side_of(a);
        i < active && battle.side(s).active_mon(i).is_some_and(|m| m.is_alive())
    };
    let me = abs(side, slot);
    let flags = if TARGET_STATUS_MOVES.contains(&mid) {
        EFFECT
    } else if SCREEN_BREAKERS.contains(&mid) {
        let t = target.ok_or("target")?;
        let c = &battle.side(t.side).conditions;
        if c.reflect_turns > 0 || c.light_screen_turns > 0 || c.aurora_veil_turns > 0 {
            return Err("move");
        }
        0
    } else if let Some(&(_, f)) = DAMAGING_MOVES.iter().chain(AUDITED_DAMAGING).find(|(m, _)| *m == mid) {
        f
    } else if def.category == 2 {
        return Err("status_move");
    } else {
        return Err("move");
    };
    let targets = if flags & SPREAD != 0 {
        // allAdjacent (5) also hits the ally; allAdjacentFoes (6) does not.
        let mut t = 0u8;
        for a in 0..4 {
            let foe = (a < 2) != (me < 2);
            if a != me && alive(a) && (foe || def.target == 5) {
                t |= 1 << a;
            }
        }
        t
    } else {
        let t = target.ok_or("target")?;
        let a = abs(t.side, t.slot);
        // A fainted or empty target retargets: outside the model.
        if a == me || !alive(a) {
            return Err("dead_target");
        }
        1 << a
    };
    Ok(Act::Hit { flags, targets, contact: def.makes_contact })
}

/// Decide whether the cell's acting slots can be enumerated independently.
/// Deny by default; see the module docs for the argument.
pub fn classify_factorability(battle: &Battle, p1_choices: &[Choice], p2_choices: &[Choice]) -> Factorability {
    match factor_groups(battle, p1_choices, p2_choices) {
        Err(_) => Factorability::NoFactor,
        Ok(g) => {
            let mut groups: Vec<Vec<u8>> = Vec::new();
            for s in 0..4u8 {
                if g.acting & (1 << s) == 0 {
                    continue;
                }
                match groups.iter_mut().find(|v| g.group[v[0] as usize] == g.group[s as usize]) {
                    Some(v) => v.push(s),
                    None => groups.push(vec![s]),
                }
            }
            if groups.len() < 2 {
                Factorability::NoFactor
            } else if groups.iter().all(|v| v.len() == 1) {
                Factorability::FullyFactor
            } else {
                Factorability::PartialFactor { groups }
            }
        }
    }
}

/// The first gate rule the cell fails (`None` = it can be split).
/// Diagnostics; [`classify_factorability`] is the API.
pub fn factorability_refusal(battle: &Battle, p1: &[Choice], p2: &[Choice]) -> Option<&'static str> {
    factor_groups(battle, p1, p2).err()
}

/// The gate's split of a cell's acting slots.
#[derive(Debug, Clone, Copy)]
pub struct FactorGroups {
    /// Group id per absolute slot (meaningful for acting slots).
    pub group: [u8; 4],
    /// Bit per absolute slot that has an action (move or switch).
    pub acting: u8,
    /// Bit mask per absolute slot of the targets its draws may be keyed to.
    pub targets: [u8; 4],
}

fn find(p: &mut [u8; 4], x: usize) -> usize {
    let mut r = x;
    while p[r] as usize != r {
        r = p[r] as usize;
    }
    p[x] = r as u8;
    r
}

fn union(p: &mut [u8; 4], a: usize, b: usize) {
    let (ra, rb) = (find(p, a), find(p, b));
    if ra != rb {
        p[ra.max(rb)] = ra.min(rb) as u8;
    }
}

/// Split the cell's acting slots into independent groups, or say why not.
pub fn factor_groups(battle: &Battle, p1: &[Choice], p2: &[Choice]) -> Result<FactorGroups, &'static str> {
    let active = battle.format().active_count();
    if active > 2 {
        return Err("format");
    }
    let mut acts: [Option<Act>; 4] = [None; 4];
    for (side, choices) in [(SideRef::P1, p1), (SideRef::P2, p2)] {
        // Exactly one choice per active slot (no mid-turn picks).
        if choices.len() != active {
            return Err("choice_count");
        }
        for c in choices {
            let slot = c.actor_slot();
            if slot as usize >= active || acts[abs(side, slot)].is_some() {
                return Err("choice_count");
            }
            acts[abs(side, slot)] = Some(act_of(battle, side, c, active)?);
        }
    }
    // The mon in each slot when the slot's attackers hit it: a switch's
    // incoming mon replaces the active one before any move.
    let mut occupant: [Option<&Pokemon>; 4] = [None; 4];
    for (a, occ) in occupant.iter_mut().enumerate() {
        let (side, i) = side_of(a);
        if i >= active {
            continue;
        }
        *occ = match acts[a] {
            Some(Act::Switch(ti)) => Some(battle.side(side).team.get(ti as usize).ok_or("switch")?),
            _ => battle.side(side).active_mon(i).filter(|m| m.is_alive()),
        };
        if let Some(m) = *occ {
            mon_refusal(m).map_or(Ok(()), Err)?;
        }
        // The mon switching out (if alive) is on the field until then.
        if let Some(m) = battle.side(side).active_mon(i).filter(|m| m.is_alive()) {
            mon_refusal(m).map_or(Ok(()), Err)?;
        }
    }
    // A Mega Evolution changes the evolving mon's ability.
    let mut any_mega = false;
    for (side, choices) in [(SideRef::P1, p1), (SideRef::P2, p2)] {
        for c in choices {
            if let Choice::MegaEvolve { actor_slot, .. } = *c {
                any_mega = true;
                let m = battle.side(side).active_mon(actor_slot as usize).ok_or("mega")?;
                let row = data::MEGA_STONES
                    .iter()
                    .find(|r| r.item_id == m.effective_item_id() && r.base_species_id == m.species_id)
                    .ok_or("mega")?;
                let ab = row.mega_ability_id;
                if !(STATIC_ABILITIES.contains(&ab) || HP_READER_ABILITIES.contains(&ab) || ON_HIT_ABILITIES.contains(&ab)) {
                    return Err("mega_ability");
                }
            }
        }
    }

    // Turn order, checked for ties: the resolved slot sequence must not
    // depend on the tiebreak nonce.
    let order_a = action_order(battle, p1, p2, &mut Rng::new(0x1111_2222_3333_4444));
    let order_b = action_order(battle, p1, p2, &mut Rng::new(0xAAAA_BBBB_CCCC_DDDD));
    let seq = |o: &vgc_engine_core::order::ActionOrder| -> Vec<usize> {
        o.as_slice().iter().map(|a| abs(a.side, a.actor_slot)).collect()
    };
    let seq_a = seq(&order_a);
    if seq_a != seq(&order_b) {
        return Err("speed_tie");
    }
    let mut pos = [usize::MAX; 4];
    for (i, &s) in seq_a.iter().enumerate() {
        if s < 4 && pos[s] == usize::MAX {
            pos[s] = i;
        }
    }
    // `w` resolves before `s`? The pre-turn order is only reliable when no
    // mon can speed up mid turn. Otherwise (a Mega Evolution's new speed,
    // Trick Room turning a speed drop into a speed-up, a switch-in that can
    // change weather or terrain, a speed-dynamic ability on the field,
    // Grassy Glide's terrain priority) every writer counts as earlier.
    // Effects that only slow a mon down can only drop reads.
    let mut speed_dynamic = false;
    for (a, occ) in occupant.iter().enumerate() {
        let (sd, i) = side_of(a);
        let on_field = if i < active { battle.side(sd).active_mon(i) } else { None };
        for m in [*occ, on_field].into_iter().flatten() {
            speed_dynamic |= SPEED_DYNAMIC_ABILITIES.contains(&m.effective_ability_id());
        }
    }
    let grassy_glide = [(SideRef::P1, p1), (SideRef::P2, p2)].iter().any(|(sd, cs)| {
        cs.iter().any(|c| match *c {
            Choice::Move { actor_slot, move_slot, .. }
            | Choice::Terastallize { actor_slot, move_slot, .. }
            | Choice::MegaEvolve { actor_slot, move_slot, .. } => battle
                .side(*sd)
                .active_mon(actor_slot as usize)
                .and_then(|m| m.moves.get(move_slot as usize))
                .is_some_and(|&mid| mid == move_id::GRASSYGLIDE),
            _ => false,
        })
    });
    let any_switch = acts.iter().any(|a| matches!(a, Some(Act::Switch(_))));
    let unordered = any_mega || battle.trick_room_turns > 0 || any_switch || speed_dynamic || grassy_glide;
    let before = |w: usize, s: usize| unordered || pos[w] < pos[s];

    // 1. Writers of each slot's mon.
    let mut writers = [0u8; 4];
    let mut targets = [0u8; 4];
    let mut acting = 0u8;
    for s in 0..4 {
        let Some(act) = acts[s] else { continue };
        let actor = occupant[s];
        match act {
            Act::Pass => continue,
            Act::Switch(_) => {}
            // A repeated Protect draws whether it holds, which decides what
            // the slot's attackers do to it.
            Act::Shield { .. } | Act::SelfStatus => writers[s] |= 1 << s,
            Act::Hit { flags, targets: t, contact, .. } => {
                targets[s] = t;
                for a in 0..4 {
                    if t & (1 << a) == 0 {
                        continue;
                    }
                    writers[a] |= 1 << s;
                    // Contact punishment changes the attacker.
                    let shield = matches!(acts[a], Some(Act::Shield { punish: true }));
                    if contact && (shield || occupant[a].is_some_and(punishes_contact)) {
                        writers[s] |= 1 << s;
                    }
                }
                if flags & (SELF_HP | SELF_STAGES) != 0 || actor.is_some_and(|m| SELF_HP_ITEMS.contains(&m.effective_item_id())) {
                    writers[s] |= 1 << s;
                }
            }
        }
        if actor.is_some_and(self_changing_state) {
            writers[s] |= 1 << s;
        }
        acting |= 1 << s;
    }
    let mut parent = [0u8, 1, 2, 3];
    for w in writers {
        let mut first = None;
        for s in 0..4 {
            if w & (1 << s) != 0 {
                match first {
                    None => first = Some(s),
                    Some(f) => union(&mut parent, f, s),
                }
            }
        }
    }
    // 2. Reads follow writes: an action that reads its own mon's changed
    //    state joins every other-group writer that resolves first.
    for s in 0..4 {
        let Some(act) = acts[s] else { continue };
        if matches!(act, Act::Pass | Act::Switch(_)) {
            continue;
        }
        let Some(me) = occupant[s] else { continue };
        for w in 0..4 {
            if w == s || writers[s] & (1 << w) == 0 || !before(w, s) {
                continue;
            }
            if me.effective_ability_id() == ability_id::UNBURDEN {
                // An item lost to an earlier hit doubles the speed of a mon
                // still to act: reorders the turn.
                return Err("unburden");
            }
            let effect = matches!(acts[w], Some(Act::Hit { flags, .. }) if flags & EFFECT != 0);
            let reads_self = matches!(act, Act::Hit { flags, .. } if flags & READS_SELF != 0);
            if effect || reads_self || reacts_to_hits(me) {
                union(&mut parent, w, s);
            }
        }
    }
    let mut group = [0u8; 4];
    for (s, g) in group.iter_mut().enumerate() {
        *g = find(&mut parent, s) as u8;
    }
    Ok(FactorGroups { group, acting, targets })
}

#[cfg(test)]
mod tests {
    use super::*;
    use vgc_engine_core::{BattleConfig, Format, Target, TeamBuilder};
    use vgc_engine_core::data;

    /// Build a doubles battle from two JSON team strings.
    fn doubles_battle(p1_json: &str, p2_json: &str) -> Battle {
        let p1 = TeamBuilder::from_json(p1_json).unwrap();
        let p2 = TeamBuilder::from_json(p2_json).unwrap();
        Battle::new(BattleConfig { format: Format::Doubles, seed: 1 }, p1, p2)
    }

    /// Single-target move targeting a specific foe slot.
    fn mv(actor_slot: u8, move_slot: u8, t_side: SideRef, t_slot: u8) -> Choice {
        Choice::Move {
            actor_slot,
            move_slot,
            target: Some(Target { side: t_side, slot: t_slot }),
        }
    }

    /// A clean 2v2 fixture with vanilla attackers (Tackle in slot 0, listed
    /// abilities and items, distinct speeds). The FullyFactor baseline.
    fn baseline_p1_json() -> &'static str {
        r#"[
            {"species":"furret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]},
            {"species":"sentret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]}
        ]"#
    }
    fn baseline_p2_json() -> &'static str {
        r#"[
            {"species":"bidoof","level":50,"ability":"unaware","item":"choicescarf","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]},
            {"species":"bibarel","level":50,"ability":"unaware","item":"choicescarf","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]}
        ]"#
    }

    fn clean_attack_choices() -> ([Choice; 2], [Choice; 2]) {
        // Each side hits the foe's slot 0 with Tackle from both actors.
        let p1 = [
            mv(0, 0, SideRef::P2, 0),
            mv(1, 0, SideRef::P2, 1),
        ];
        let p2 = [
            mv(0, 0, SideRef::P1, 0),
            mv(1, 0, SideRef::P1, 1),
        ];
        (p1, p2)
    }

    fn assert_no_factor(b: &Battle, p1: &[Choice], p2: &[Choice], reason: &str) {
        match classify_factorability(b, p1, p2) {
            Factorability::NoFactor => {}
            other => panic!(
                "expected NoFactor for {reason}, got {:?}",
                other
            ),
        }
    }

    /// Assert absolute slots `a` and `b` end up in one group.
    fn assert_joined(b: &Battle, p1: &[Choice], p2: &[Choice], x: u8, y: u8, reason: &str) {
        let g = factor_groups(b, p1, p2).unwrap_or_else(|e| panic!("{reason}: refused ({e})"));
        assert_eq!(g.group[x as usize], g.group[y as usize], "{reason}: slots {x} and {y} must share a group");
        assert_ne!(classify_factorability(b, p1, p2), Factorability::FullyFactor, "{reason}");
    }

    #[test]
    fn baseline_clean_attacks_is_fully_factorable() {
        let b = doubles_battle(baseline_p1_json(), baseline_p2_json());
        let (p1, p2) = clean_attack_choices();
        assert_eq!(
            classify_factorability(&b, &p1, &p2),
            Factorability::FullyFactor,
            "clean 4-singleton tackle turn must be FullyFactor",
        );
    }

    // Focus fire: two attackers on one defender enumerate jointly.
    #[test]
    fn mutual_focus_joins_the_attackers() {
        let b = doubles_battle(baseline_p1_json(), baseline_p2_json());
        // BOTH P1 attackers target P2 slot 0: one mon, two writers.
        let p1 = [mv(0, 0, SideRef::P2, 0), mv(1, 0, SideRef::P2, 0)];
        let p2 = [mv(0, 0, SideRef::P1, 0), mv(1, 0, SideRef::P1, 1)];
        assert_joined(&b, &p1, &p2, 0, 1, "mutual focus");
        assert_eq!(
            classify_factorability(&b, &p1, &p2),
            Factorability::PartialFactor { groups: vec![vec![0, 1], vec![2], vec![3]] }
        );
    }

    #[test]
    fn spread_move_joins_every_writer_of_its_targets() {
        // Furret's slot-1 move is Earthquake (all adjacent, ally included).
        let p1_json = r#"[
            {"species":"furret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["tackle","earthquake","ember","vinewhip"]},
            {"species":"sentret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]}
        ]"#;
        let b = doubles_battle(p1_json, baseline_p2_json());
        let p1 = [mv(0, 1, SideRef::P2, 0), mv(1, 0, SideRef::P2, 1)];
        let p2 = [mv(0, 0, SideRef::P1, 0), mv(1, 0, SideRef::P1, 1)];
        // Earthquake and Sentret both hit P2 slot 1; Earthquake and P2 slot 1
        // both hit Sentret.
        assert_joined(&b, &p1, &p2, 0, 1, "Earthquake + Sentret on P2b");
        assert_joined(&b, &p1, &p2, 0, 3, "Earthquake + P2b on Sentret");
    }

    #[test]
    fn helping_hand_is_no_factor() {
        let p1_json = r#"[
            {"species":"furret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["helpinghand","watergun","ember","vinewhip"]},
            {"species":"sentret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]}
        ]"#;
        let b = doubles_battle(p1_json, baseline_p2_json());
        let p1 = [
            mv(0, 0, SideRef::P1, 1), // Helping Hand on ally
            mv(1, 0, SideRef::P2, 0),
        ];
        let p2 = [
            mv(0, 0, SideRef::P1, 0),
            mv(1, 0, SideRef::P1, 1),
        ];
        assert_no_factor(&b, &p1, &p2, "Helping Hand");
    }

    // (C) Redirector ability (Lightning Rod)
    #[test]
    fn lightning_rod_ability_is_no_factor() {
        let p2_json = r#"[
            {"species":"raichu","level":50,"ability":"lightningrod","item":"choicescarf","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]},
            {"species":"bibarel","level":50,"ability":"unaware","item":"choicescarf","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]}
        ]"#;
        let b = doubles_battle(baseline_p1_json(), p2_json);
        let (p1, p2) = clean_attack_choices();
        assert_no_factor(&b, &p1, &p2, "Lightning Rod present");
    }

    // (C) Redirector volatile (Follow Me set earlier — emulate by setting
    // the volatile directly on a mon).
    #[test]
    fn follow_me_volatile_is_no_factor() {
        let mut b = doubles_battle(baseline_p1_json(), baseline_p2_json());
        // Set Follow Me volatile on P2 slot 0.
        let idx = b.p2.active[0] as usize;
        b.p2.team[idx].set_redirecting(true, false);
        let (p1, p2) = clean_attack_choices();
        assert_no_factor(&b, &p1, &p2, "Follow Me volatile set");
    }

    // (D) KO-trigger ability (Beast Boost)
    #[test]
    fn beast_boost_is_no_factor() {
        let p1_json = r#"[
            {"species":"kartana","level":50,"ability":"beastboost","item":"choicescarf","nature":"hardy","moves":["leafblade","watergun","ember","vinewhip"]},
            {"species":"sentret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]}
        ]"#;
        let b = doubles_battle(p1_json, baseline_p2_json());
        let (p1, p2) = clean_attack_choices();
        assert_no_factor(&b, &p1, &p2, "Beast Boost on attacker");
    }

    // (E) Pivot move (U-turn)
    #[test]
    fn uturn_pivot_is_no_factor() {
        let p1_json = r#"[
            {"species":"furret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["uturn","watergun","ember","vinewhip"]},
            {"species":"sentret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]}
        ]"#;
        let b = doubles_battle(p1_json, baseline_p2_json());
        let p1 = [
            mv(0, 0, SideRef::P2, 0), // U-turn
            mv(1, 0, SideRef::P2, 1),
        ];
        let p2 = [
            mv(0, 0, SideRef::P1, 0),
            mv(1, 0, SideRef::P1, 1),
        ];
        assert_no_factor(&b, &p1, &p2, "U-turn pivot");
    }

    // (E) Eject Button holder
    #[test]
    fn eject_button_holder_is_no_factor() {
        let p2_json = r#"[
            {"species":"bidoof","level":50,"ability":"unaware","item":"ejectbutton","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]},
            {"species":"bibarel","level":50,"ability":"unaware","item":"choicescarf","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]}
        ]"#;
        let b = doubles_battle(baseline_p1_json(), p2_json);
        let (p1, p2) = clean_attack_choices();
        assert_no_factor(&b, &p1, &p2, "Eject Button holder");
    }

    // (F) Weather setter move (Sunny Day)
    #[test]
    fn sunny_day_setter_is_no_factor() {
        let p1_json = r#"[
            {"species":"furret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["sunnyday","watergun","ember","vinewhip"]},
            {"species":"sentret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]}
        ]"#;
        let b = doubles_battle(p1_json, baseline_p2_json());
        let p1 = [
            mv(0, 0, SideRef::P1, 0), // Sunny Day (self-target ok; setter)
            mv(1, 0, SideRef::P2, 0),
        ];
        let p2 = [
            mv(0, 0, SideRef::P1, 0),
            mv(1, 0, SideRef::P1, 1),
        ];
        assert_no_factor(&b, &p1, &p2, "Sunny Day setter");
    }

    // (F) Terrain setter (Electric Terrain)
    #[test]
    fn electric_terrain_setter_is_no_factor() {
        let p1_json = r#"[
            {"species":"furret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["electricterrain","watergun","ember","vinewhip"]},
            {"species":"sentret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]}
        ]"#;
        let b = doubles_battle(p1_json, baseline_p2_json());
        let p1 = [
            mv(0, 0, SideRef::P1, 0),
            mv(1, 0, SideRef::P2, 0),
        ];
        let p2 = [
            mv(0, 0, SideRef::P1, 0),
            mv(1, 0, SideRef::P1, 1),
        ];
        assert_no_factor(&b, &p1, &p2, "Electric Terrain setter");
    }

    // (G) Speed reorder (Trick Room)
    #[test]
    fn trick_room_is_no_factor() {
        let p1_json = r#"[
            {"species":"furret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["trickroom","watergun","ember","vinewhip"]},
            {"species":"sentret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]}
        ]"#;
        let b = doubles_battle(p1_json, baseline_p2_json());
        let p1 = [
            mv(0, 0, SideRef::P1, 0),
            mv(1, 0, SideRef::P2, 0),
        ];
        let p2 = [
            mv(0, 0, SideRef::P1, 0),
            mv(1, 0, SideRef::P1, 1),
        ];
        assert_no_factor(&b, &p1, &p2, "Trick Room");
    }

    // (G) Tailwind
    #[test]
    fn tailwind_is_no_factor() {
        let p1_json = r#"[
            {"species":"furret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["tailwind","watergun","ember","vinewhip"]},
            {"species":"sentret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]}
        ]"#;
        let b = doubles_battle(p1_json, baseline_p2_json());
        let p1 = [
            mv(0, 0, SideRef::P1, 0),
            mv(1, 0, SideRef::P2, 0),
        ];
        let p2 = [
            mv(0, 0, SideRef::P1, 0),
            mv(1, 0, SideRef::P1, 1),
        ];
        assert_no_factor(&b, &p1, &p2, "Tailwind");
    }

    // (H) Ally-presence multiplier (Friend Guard): unlisted.
    #[test]
    fn friend_guard_holder_is_no_factor() {
        let p1_json = r#"[
            {"species":"clefable","level":50,"ability":"friendguard","item":"choicescarf","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]},
            {"species":"sentret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]}
        ]"#;
        let b = doubles_battle(p1_json, baseline_p2_json());
        let (p1, p2) = clean_attack_choices();
        assert_no_factor(&b, &p1, &p2, "Friend Guard ally-presence");
    }

    // (H) Air Balloon pops on the hit; the slower holder joins its attacker.
    #[test]
    fn air_balloon_holder_joins_its_attacker() {
        let p2_json = r#"[
            {"species":"bidoof","level":50,"ability":"unaware","item":"airballoon","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]},
            {"species":"bibarel","level":50,"ability":"unaware","item":"choicescarf","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]}
        ]"#;
        let b = doubles_battle(baseline_p1_json(), p2_json);
        let (p1, p2) = clean_attack_choices();
        assert_joined(&b, &p1, &p2, 0, 2, "Air Balloon holder");
    }

    // (H) Weakness Policy: the slower holder joins its attacker.
    #[test]
    fn weakness_policy_holder_joins_its_attacker() {
        let p2_json = r#"[
            {"species":"bidoof","level":50,"ability":"unaware","item":"weaknesspolicy","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]},
            {"species":"bibarel","level":50,"ability":"unaware","item":"choicescarf","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]}
        ]"#;
        let b = doubles_battle(baseline_p1_json(), p2_json);
        let (p1, p2) = clean_attack_choices();
        assert_joined(&b, &p1, &p2, 0, 2, "Weakness Policy holder");
    }

    // (I) Defiant: an on-hit ability; the slower holder joins its attacker.
    #[test]
    fn defiant_holder_joins_its_attacker() {
        let p2_json = r#"[
            {"species":"bisharp","level":50,"ability":"defiant","item":"choicescarf","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]},
            {"species":"bibarel","level":50,"ability":"unaware","item":"choicescarf","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]}
        ]"#;
        let b = doubles_battle(baseline_p1_json(), p2_json);
        let (p1, p2) = clean_attack_choices();
        assert_joined(&b, &p1, &p2, 0, 2, "Defiant rebounder");
    }

    // (I) Mirror Herb holder
    #[test]
    fn mirror_herb_is_no_factor() {
        let p2_json = r#"[
            {"species":"bidoof","level":50,"ability":"unaware","item":"mirrorherb","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]},
            {"species":"bibarel","level":50,"ability":"unaware","item":"choicescarf","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]}
        ]"#;
        let b = doubles_battle(baseline_p1_json(), p2_json);
        let (p1, p2) = clean_attack_choices();
        assert_no_factor(&b, &p1, &p2, "Mirror Herb holder");
    }

    // (K) Sucker Punch
    #[test]
    fn sucker_punch_is_no_factor() {
        let p1_json = r#"[
            {"species":"furret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["suckerpunch","watergun","ember","vinewhip"]},
            {"species":"sentret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]}
        ]"#;
        let b = doubles_battle(p1_json, baseline_p2_json());
        let p1 = [
            mv(0, 0, SideRef::P2, 0), // Sucker Punch
            mv(1, 0, SideRef::P2, 1),
        ];
        let p2 = [
            mv(0, 0, SideRef::P1, 0),
            mv(1, 0, SideRef::P1, 1),
        ];
        assert_no_factor(&b, &p1, &p2, "Sucker Punch");
    }

    // (K) Wide Guard
    #[test]
    fn wide_guard_is_no_factor() {
        let p1_json = r#"[
            {"species":"furret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["wideguard","watergun","ember","vinewhip"]},
            {"species":"sentret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]}
        ]"#;
        let b = doubles_battle(p1_json, baseline_p2_json());
        let p1 = [
            mv(0, 0, SideRef::P1, 0), // Wide Guard
            mv(1, 0, SideRef::P2, 1),
        ];
        let p2 = [
            mv(0, 0, SideRef::P1, 0),
            mv(1, 0, SideRef::P1, 1),
        ];
        assert_no_factor(&b, &p1, &p2, "Wide Guard");
    }

    // Singles: same rules, one actor per side.
    #[test]
    fn singles_uses_the_same_rules() {
        let p1 = TeamBuilder::from_json(baseline_p1_json()).unwrap();
        let p2 = TeamBuilder::from_json(baseline_p2_json()).unwrap();
        let b = Battle::new(BattleConfig { format: Format::Singles, seed: 1 }, p1, p2);
        let p1c = [mv(0, 0, SideRef::P2, 0)];
        let p2c = [mv(0, 0, SideRef::P1, 0)];
        assert_eq!(classify_factorability(&b, &p1c, &p2c), Factorability::FullyFactor);
        let p1t = TeamBuilder::from_json(baseline_p1_json()).unwrap();
        let p2t = TeamBuilder::from_json(baseline_p2_json()).unwrap();
        let mut b2 = Battle::new(BattleConfig { format: Format::Singles, seed: 1 }, p1t, p2t);
        // Berserk on the slower mon: it reads what the faster hit did.
        let i = b2.p2.active[0] as usize;
        b2.p2.team[i].ability_id = data::ability_id::BERSERK;
        b2.rehydrate_caches();
        assert_no_factor(&b2, &p1c, &p2c, "Berserk on the slower mon in singles");
    }

    /// One-mon override of the baseline P1 slot 0.
    fn p1_with(species: &str, ability: &str, item: &str, moves: &str) -> String {
        format!(
            r#"[
            {{"species":"{species}","level":50,"ability":"{ability}","item":"{item}","nature":"hardy","moves":[{moves}]}},
            {{"species":"sentret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["tackle","watergun","ember","vinewhip"]}}
        ]"#
        )
    }

    // Life Orb recoil: the holder's HP has two writers (its own hit and its
    // attacker).
    #[test]
    fn life_orb_joins_the_users_attacker() {
        let b = doubles_battle(&p1_with("furret", "runaway", "lifeorb", r#""tackle""#), baseline_p2_json());
        let (p1, p2) = clean_attack_choices();
        assert_joined(&b, &p1, &p2, 0, 2, "Life Orb");
    }

    // Recoil move, same reason.
    #[test]
    fn recoil_move_joins_the_users_attacker() {
        let b = doubles_battle(&p1_with("furret", "runaway", "choicescarf", r#""doubleedge""#), baseline_p2_json());
        let (p1, p2) = clean_attack_choices();
        assert_joined(&b, &p1, &p2, 0, 2, "Double-Edge recoil");
    }

    // Self stat change on hit (Close Combat lowers the user's defences,
    // which its own attacker reads).
    #[test]
    fn self_drop_move_joins_the_users_attacker() {
        let b = doubles_battle(&p1_with("furret", "runaway", "choicescarf", r#""closecombat""#), baseline_p2_json());
        let (p1, p2) = clean_attack_choices();
        assert_joined(&b, &p1, &p2, 0, 2, "Close Combat self drop");
    }

    // On-hit trigger that changes the holder's own later attack.
    #[test]
    fn berserk_holder_joins_its_earlier_attacker() {
        let p2_json = r#"[
            {"species":"drampa","level":50,"ability":"berserk","item":"choicescarf","nature":"hardy","moves":["tackle"]},
            {"species":"bibarel","level":50,"ability":"unaware","item":"choicescarf","nature":"hardy","moves":["tackle"]}
        ]"#;
        let b = doubles_battle(baseline_p1_json(), p2_json);
        let (p1, p2) = clean_attack_choices();
        assert_joined(&b, &p1, &p2, 0, 2, "Berserk");
    }

    // Regression (real Switch position, census 2026-12-02): Venusaur (Life
    // Orb, Leaf Storm) vs Drampa (Berserk, Dragon Pulse). The old catalog
    // classifier said FullyFactor and the tensor dropped mass (L1 0.027):
    // Venusaur and Drampa must enumerate jointly.
    #[test]
    fn life_orb_leaf_storm_vs_berserk_is_joined() {
        let p1_json = r#"[
            {"species":"venusaur","level":50,"ability":"chlorophyll","item":"lifeorb","nature":"modest","moves":["leafstorm"]},
            {"species":"incineroar","level":50,"ability":"intimidate","item":"sitrusberry","nature":"careful","moves":["fakeout"]}
        ]"#;
        let p2_json = r#"[
            {"species":"torkoal","level":50,"ability":"whitesmoke","item":"charcoal","nature":"quiet","moves":["heatwave"]},
            {"species":"drampa","level":50,"ability":"berserk","item":"choicescarf","nature":"modest","moves":["dragonpulse"]}
        ]"#;
        let b = doubles_battle(p1_json, p2_json);
        let p1 = [mv(0, 0, SideRef::P2, 1), mv(1, 0, SideRef::P2, 0)];
        let p2 = [mv(0, 0, SideRef::P1, 1), mv(1, 0, SideRef::P1, 0)];
        assert_joined(&b, &p1, &p2, 0, 3, "Life Orb + Leaf Storm vs Berserk");
    }

    // Paralysis: the full-paralysis draw is the paralysed mon's own and only
    // decides whether it acts, so the cell still factors.
    #[test]
    fn paralysis_stays_in_its_own_group() {
        let mut b = doubles_battle(baseline_p1_json(), baseline_p2_json());
        let i = b.p2.active[1] as usize;
        b.p2.team[i].status = Status::Paralysis;
        b.rehydrate_caches();
        let (p1, p2) = clean_attack_choices();
        assert_eq!(classify_factorability(&b, &p1, &p2), Factorability::FullyFactor);
    }

    // An attack on an ally plus a foe's attack on the same mon: two writers.
    #[test]
    fn ally_and_foe_on_one_mon_are_joined() {
        let b = doubles_battle(baseline_p1_json(), baseline_p2_json());
        let p1 = [mv(0, 0, SideRef::P1, 1), mv(1, 0, SideRef::P2, 1)];
        let p2 = [mv(0, 0, SideRef::P1, 0), mv(1, 0, SideRef::P1, 1)];
        assert_joined(&b, &p1, &p2, 0, 3, "ally hit + foe hit on P1 slot 1");
    }

    // Secondary effects: the target joins the user's group unless it has
    // already acted.
    #[test]
    fn secondary_joins_a_target_still_to_act() {
        // Furret (fast) Thunderbolts Bidoof (slow): Bidoof still has to act,
        // and paralysis would gate it.
        let b = doubles_battle(&p1_with("furret", "runaway", "choicescarf", r#""thunderbolt""#), baseline_p2_json());
        let (p1, p2) = clean_attack_choices();
        assert_joined(&b, &p1, &p2, 0, 2, "secondary on a target that has not acted");
        // Same move from slow Sentret onto Bidoof... Bidoof (base 31) still
        // outspeeds Sentret (base 20): the target acted first.
        let p1_json = r#"[
            {"species":"furret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["tackle"]},
            {"species":"sentret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["thunderbolt"]}
        ]"#;
        let b = doubles_battle(p1_json, baseline_p2_json());
        let p1 = [mv(0, 0, SideRef::P2, 1), mv(1, 0, SideRef::P2, 0)];
        let p2 = [mv(0, 0, SideRef::P1, 0), mv(1, 0, SideRef::P1, 1)];
        assert_eq!(classify_factorability(&b, &p1, &p2), Factorability::FullyFactor);
    }

    // A speed tie: the order (and so who can faint first) is a draw.
    #[test]
    fn speed_tie_is_no_factor() {
        let p2_json = r#"[
            {"species":"furret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["tackle"]},
            {"species":"bibarel","level":50,"ability":"unaware","item":"choicescarf","nature":"hardy","moves":["tackle"]}
        ]"#;
        let b = doubles_battle(baseline_p1_json(), p2_json);
        let (p1, p2) = clean_attack_choices();
        assert_no_factor(&b, &p1, &p2, "Furret mirror speed tie");
    }

    // Protect and switches to listed mons keep the cell factorable; a
    // switch to an unlisted mon does not.
    #[test]
    fn protect_and_switch() {
        let p1_json = r#"[
            {"species":"furret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["tackle","protect"]},
            {"species":"sentret","level":50,"ability":"runaway","item":"choicescarf","nature":"hardy","moves":["tackle"]},
            {"species":"raichu","level":50,"ability":"lightningrod","item":"choicescarf","nature":"hardy","moves":["tackle"]},
            {"species":"pikachu","level":50,"ability":"static","item":"lightball","nature":"hardy","moves":["tackle"]}
        ]"#;
        let b = doubles_battle(p1_json, baseline_p2_json());
        let protect = Choice::Move { actor_slot: 0, move_slot: 1, target: None };
        let p2 = [mv(0, 0, SideRef::P1, 0), mv(1, 0, SideRef::P1, 1)];
        // The Protect user joins its attacker (a repeated Protect would draw);
        // the other two attackers stay apart.
        assert_eq!(
            classify_factorability(&b, &[protect, mv(1, 0, SideRef::P2, 1)], &p2),
            Factorability::PartialFactor { groups: vec![vec![0, 2], vec![1], vec![3]] }
        );
        let to_raichu = Choice::Switch { actor_slot: 1, team_index: 2 };
        assert_no_factor(&b, &[mv(0, 0, SideRef::P2, 0), to_raichu], &p2, "switch to Lightning Rod");
    }

    // A third choice (mid-turn pick) is outside the model.
    #[test]
    fn extra_choice_is_no_factor() {
        let b = doubles_battle(baseline_p1_json(), baseline_p2_json());
        let (p1, p2) = clean_attack_choices();
        let p1x = [p1[0], p1[1], Choice::Switch { actor_slot: 0, team_index: 1 }];
        assert_no_factor(&b, &p1x, &p2, "three choices");
    }
}
