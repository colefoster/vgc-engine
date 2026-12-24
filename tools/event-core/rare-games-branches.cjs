// Fixed games of gens 3-8 for single branches that the source review found no game for: see rare-games.cjs.
//   node tools/event-core/gate-rare.cjs scripts branches --engine 'target/debug/vgc sim'
//
// No battle of these rows runs:
//   King's Shield, Baneful Bunker, Spiky Shield and Obstruct answering a Max Move's contact: no Max Move has the contact flag, and
//     none takes it from its base move (sim/battle-actions.ts, getActiveMaxMove). Obstruct and a Z-Move: they share no generation.
//   Focus Energy's `false`: Dragon Cheer is of gen 9 (data/moves.ts:5989). Forest's Curse's second: only Terastal (sim/pokemon.ts:2156).
//   Attract's failed event: the one handler of it, Destiny Knot's, answers nothing (data/items.ts:1409).
//   Entrainment's refused setAbility: its onTryHit has looked at the same flags before (data/moves.ts:4874, sim/pokemon.ts:1940).
//   Bide's `-miss`: getRandomTarget always has a foe, if a fainted one (sim/battle.ts:2542, :2554).
//   Conversion's and Conversion 2's refused setType in gen 3: only Stellar, Arceus, Silvally and Terastal (sim/pokemon.ts:2133).
//   Lunar Dance's return for another slot in gen 4: it targets its user, so its slot is the user's (data/mods/gen4/moves.ts:792).
//   A shield's `lockedmove` delete in gens 6 and 8, Obstruct's too: it needs a second attack in the turn that the rampage was set, which
//     only Dancer gives (data/conditions.ts:256; rampages have failinstruct), and Oricorio is not in gen 8.
//   Beat Up's `-activate` in gens 3 and 4: every row has Beat Up Nicknames Mod (data/mods/gen4/moves.ts:90).
//   Fly's animation target in gen 8: more than two sides (data/mods/gen8/moves.ts:162).
//   Disable without a last move in gens 3 and 4: its onTryHit has failed before (data/moves.ts:3661).
'use strict';
process.env.PS_DIST = process.env.PS_DIST || require('path').join(__dirname, '../../../ps-pin/dist/sim');
const { Dex, TeamValidator } = require(process.env.PS_DIST);
const { rows } = require('../allgens/rows.json');
const format = (gen, doubles) => rows.find(r => r.id === `gen${gen}${doubles ? 'doubles' : 'singles'}`).format;
const BULK = { hp: 252, atk: 0, def: 128, spa: 0, spd: 128, spe: 0 };
const FAST = { hp: 0, atk: 252, def: 0, spa: 4, spd: 0, spe: 252 };
const mon = (species, ability, moves, o = {}) => ({
	name: species, species, item: o.item || '', ability, moves, evs: o.evs || BULK, nature: o.nature || 'Serious', level: o.level || 100,
	gender: o.gender || '', ivs: { hp: 31, atk: 31, def: 31, spa: 31, spd: 31, spe: 31, ...o.ivs }, ...o.set,
});
const validators = new Map();
/** The first species of the generation that can have this set, and passes `fits`. */
function who(gen, moves, o = {}, fits = () => true) {
	const id = format(gen);
	if (!validators.has(id)) validators.set(id, new TeamValidator(id));
	const dex = Dex.mod(`gen${gen}`);
	for (const s of dex.species.all()) {
		if (s.gen > gen || s.isNonstandard || s.battleOnly || s.forme || !fits(s)) continue;
		for (const ability of o.ability ? [o.ability] : Object.values(s.abilities)) {
			if (!Object.values(s.abilities).includes(ability)) continue;
			const set = mon(s.name, ability, moves, o);
			if (!validators.get(id).validateSet(JSON.parse(JSON.stringify(set)), {})) return set;
		}
	}
	throw new Error(`gen ${gen}: nobody has ${moves.join(', ')}`);
}
const cases = [];
/** `gen` is a number, or 'N doubles'. `n` games on seeds far apart. Gens 3 and 4 have no Team Preview, so no turn for it. */
const game = (gen, name, p1, p2, turns, want, n = 1, o = {}) => {
	const [g, d] = `${gen}`.split(' ');
	for (let i = 0; i < n; i++) {
		cases.push({ name: `gen${g}${d || ''} ${name}${n > 1 ? ` ${i + 1}` : ''}`, format: format(+g, d), teams: [p1, p2], turns: turns.slice(g < 5 ? 1 : 0), want, from: i * 200, seeds: 200, ...o });
	}
};
const times = (n, pair) => Array(n).fill(pair);
const start = d => (d ? ['team 1234', 'team 1234'] : ['team 123456', 'team 123456']);
const slow = s => s.baseStats.spe < 60 && s.baseStats.hp > 60;

// A shield answers the contact of a signature Z-Move, which goes through it (data/mods/gen7/moves.ts:515, data/moves.ts:1027, :17581).
const SHIELDS = [["King's Shield", mon('Aegislash', 'Stance Change', ["King's Shield", 'Swords Dance']), '|-unboost|p1a: '], ['Baneful Bunker', mon('Toxapex', 'Merciless', ['Baneful Bunker', 'Recover']), '|psn'], ['Spiky Shield', mon('Chesnaught', 'Overgrow', ['Spiky Shield', 'Synthesis']), 'Spiky Shield']];
const Z = [mon('Snorlax', 'Thick Fat', ['Giga Impact', 'Rest'], { item: 'Snorlium Z' }), mon('Pikachu', 'Static', ['Volt Tackle', 'Protect'], { item: 'Pikanium Z' }), mon('Incineroar', 'Blaze', ['Darkest Lariat', 'Protect'], { item: 'Incinium Z' }), mon('Mimikyu', 'Disguise', ['Play Rough', 'Splash'], { item: 'Mimikium Z' })];
for (const [shield, holder, line] of SHIELDS) {
	for (const z of Z) if (z.species !== 'Snorlax' || shield !== "King's Shield") game(7, `${z.item} into ${shield}`, [z], [holder], [start(), ['move 1 zmove', 'move 1'], ['move 2', 'move 2']], ['|-zpower|', line]);
	const holder8 = shield === 'Spiky Shield' ? who(8, ['Spiky Shield', 'Rest']) : holder;
	game(8, `a Max Move into ${shield}`, [mon('Snorlax', 'Thick Fat', ['Body Slam', 'Rest'])], [holder8], [start(), ['move 1 dynamax', 'move 1'], ['move 1', 'move 2']], ['|Max Strike|']);
	// The rampage ends if a shield stops it while its count is new (data/moves.ts:9946): only a Dancer attacks again in that turn, and
	// with Petal Dance only one that took the ability by Role Play. Gen 6 and gen 8 have no Dancer.
	game('7 doubles', `a second Petal Dance of the turn into ${shield}`, [mon('Smeargle', 'Own Tempo', ['Role Play', 'Petal Dance', 'Protect'], { level: 49, evs: { spe: 252 } }), mon('Vileplume', 'Chlorophyll', ['Petal Dance', 'Protect'], { level: 49 })], [holder, mon('Oricorio', 'Dancer', ['Roost', 'Protect'])],
		[start(1), ['move roleplay 2, move protect', 'move 2, move roost'], ['move petaldance, move petaldance', 'move 1, move roost'], ['move petaldance, move petaldance', 'move 2, move roost'], ['move protect, move protect', 'move 2, move roost']], ['ability: Dancer', new RegExp('\\|move\\|p1a: Smeargle\\|Petal Dance\\|p2b[^]*\\|p1a: Smeargle\\|ability: Dancer\\n\\|move\\|p1a: Smeargle\\|Petal Dance\\|p2a[^\\n]*\\n\\|-activate\\|p2a')], 1, { seeds: 1000 });
}

// Encore fails: nothing to repeat, a move it cannot hold, or none of its PP left (data/moves.ts:4743, data/mods/gen4/moves.ts:405).
for (const g of [3, 4, 5, 6, 7, 8]) {
	const user = who(g, ['Encore', 'Rest'], { evs: FAST }, s => s.baseStats.spe > 80);
	const other = who(g, ['Encore', 'Rest'], {}, slow);
	game(g, 'Encore before a move and of an Encore', [user], [other], [start(), ['move encore', 'move encore'], ['move encore', 'move rest'], ['move rest', 'move rest']], ['|-fail|']);
}
// No PP: Trump Card has 5 and takes no PP Ups, and Pressure takes two.
for (const g of [4, 5, 6, 7]) {
	const last = who(g, ['Trump Card', 'Rest'], { level: 60, evs: { hp: 252 } });
	for (const by of ['Encore', 'Disable']) {
		const sets = [who(g, [by, 'Rest'], { evs: FAST }, s => s.baseStats.spe > 80), mon('Suicune', 'Pressure', ['Rest', 'Calm Mind'], { evs: { hp: 252, spd: 252, spe: 4 } })];
		game(g, `${by} of a move without PP`, [last], [sets[1], sets[0]], [start(), ...times(2, ['move 1', 'move 1']), ['move 1', 'switch 2'], ['move 1', 'move 1'], ...times(3, ['move 1', 'move 1'])], ['|Trump Card|', new RegExp(`\\|turn\\|4\\n[^]*?\\|${by}\\|\\|\\[still\\]\\n\\|-fail\\|p2a[^]*\\|turn\\|5\\n`)], 2);
	}
}
// A Z-Move or a Dynamaxed foe, for Encore, Disable and Torment.
for (const by of ['Encore', 'Disable', 'Torment']) {
	const user = g => who(g, [by, 'Rest'], {}, slow);
	game(7, `${by} after a Z-Move`, [mon('Snorlax', 'Thick Fat', ['Body Slam', 'Rest'], { item: 'Normalium Z' })], [user(7)], [start(), ['move 1 zmove', 'move 1'], ['move 1', 'move 1']], ['|-zpower|'], 2);
	game(8, `${by} on a Dynamaxed Pokemon`, [mon('Snorlax', 'Thick Fat', ['Body Slam', 'Rest'])], [user(8)], [start(), ['move 1 dynamax', 'move 1'], ...times(4, ['move 1', 'move 1'])], ['|Dynamax'], 2);
}
// Disable of a move that is no longer in a slot: Mimic has taken its own (data/mods/gen4/moves.ts:314).
for (const g of [3, 4]) {
	game(g, 'Disable of a Mimic that worked', [who(g, ['Mimic', 'Protect'], { evs: FAST })], [who(g, ['Disable', 'Rest'], {}, slow)], [start(), ['move 1', 'move 2'], ['move 1', 'move 1'], ['move 1', 'move 1']], ['Mimic', '|Disable|', '|-fail|'], 3);
	game(g, 'Disable before a move', [who(g, ['Disable', 'Rest'], { evs: FAST }, s => s.baseStats.spe > 80)], [who(g, ['Rest', 'Protect'], {}, slow)], [start(), ['move 1', 'move 1'], ['move 1', 'move 1'], ['move 1', 'move 1']], ['|-fail|'], 2);
}

// Cursed Body answers a Dancer's copy before that Pokemon has a last move (data/moves.ts:3680).
game('7 doubles', "Cursed Body against a Dancer's first move", [mon('Oricorio', 'Dancer', ['Roost', 'Protect'], { nature: 'Relaxed' }), mon('Volcarona', 'Flame Body', ['Fiery Dance', 'Protect'], { evs: { hp: 252, spe: 252 } })], [mon('Jellicent', 'Cursed Body', ['Recover', 'Protect']), mon('Blissey', 'Natural Cure', ['Soft-Boiled'])], [start(1), ['move roost, move fierydance 1', 'move recover, move 1'], ['move roost, move protect', 'move recover, move 1']], ['ability: Dancer'], 12);

// Entrainment and Gastro Acid on abilities they cannot change (data/moves.ts:4874, :6442).
for (const g of [4, 5, 6, 7, 8]) {
	const targets = [...(g < 8 ? [['Multitype', mon('Arceus', 'Multitype', ['Recover', 'Refresh'], g > 4 ? {} : { evs: { hp: 100, def: 100, spd: 100 } })]] : []), ...(g > 5 ? [['Stance Change', mon('Aegislash', 'Stance Change', ['Swords Dance', 'Rest'])]] : [])];
	for (const [what, t] of targets) {
		game(g, `Gastro Acid on ${what}`, [who(g, ['Gastro Acid', 'Rest'])], [t], [start(), ['move 1', 'move 1'], ['move 1', 'move 1']], ['|Gastro Acid|', '|-fail|']);
		if (g > 4) game(g, `Entrainment on ${what}`, [who(g, ['Entrainment', 'Rest'])], [t], [start(), ['move 1', 'move 1'], ['move 1', 'move 1']], ['|Entrainment|', '|-fail|']);
	}
	if (g < 5) continue;
	const user = who(g, ['Entrainment', 'Rest']);
	game(g, 'Entrainment of the same ability', [user], [{ ...user }], [start(), ...times(2, ['move 1', 'move 1'])], ['|-fail|']);
	game(g, 'Entrainment on Truant', [user], [mon(g === 8 ? 'Durant' : 'Slaking', 'Truant', ['Rest', 'Protect'])], [start(), ...times(2, ['move 1', 'move 1'])], ['|-fail|']);
}
game(8, 'Entrainment on a Dynamaxed Pokemon', [who(8, ['Entrainment', 'Rest'])], [mon('Snorlax', 'Thick Fat', ['Body Slam', 'Rest'])], [start(), ...times(1, ['move 1', 'move 1 dynamax']), ['move 1', 'move 1']], ['|-fail|']);

// A flung Berry is eaten: Cheek Pouch answers (data/moves.ts:5761).
for (const g of [6, 7, 8]) {
	const pouch = who(g, ['Rest', 'Protect'], { ability: 'Cheek Pouch' });
	for (const item of ['Sitrus Berry', 'Leppa Berry', 'Occa Berry']) game(g, `Fling of a ${item} at Cheek Pouch`, [who(g, ['Fling', 'Rest'], { item })], [pouch], [start(), ['move 1', 'move 2'], ['move 1', 'move 1'], ['move 2', 'move 1']], ['|Fling|', '-enditem']);
	const hurt = who(g, ['Seismic Toss', 'Fling'], { item: 'Sitrus Berry', evs: FAST });
	game(g, 'Fling of a Berry at a hurt Cheek Pouch', [hurt], [{ ...pouch, moves: ['Protect', 'Quick Attack'] }], [start(), ['move 1', 'move 2'], ['move 2', 'move 2']], ['ability: Cheek Pouch']);
	game(g, "Forest's Curse on a Grass type", [mon('Trevenant', 'Natural Cure', ["Forest's Curse", 'Rest'])], [who(g, ['Rest', 'Protect'], {}, s => s.types.includes('Grass'))], [start(), ['move 1', 'move 1'], ['move 1', 'move 1']], ["|Forest's Curse|", '|-fail|']);
}

// Gen 4's Lunar Dance heals who comes in at once, or whom the rocks have left alive (data/mods/gen4/moves.ts:791).
for (const d of ['', ' doubles']) {
	const with2 = l => (d ? [l[0], mon('Blissey', 'Natural Cure', ['Soft-Boiled']), ...l.slice(1)] : l);
	const c = (x, y) => (d ? [`${x}, move 1`, `${y}, move 1`] : [x, y]);
	const at = d && ' 1';
	const back = d ? 3 : 2;
	game(`4${d}`, 'Lunar Dance for a hurt Pokemon', with2([mon('Charizard', 'Blaze', ['Roost', 'Protect'], { evs: { hp: 4 } }), mon('Cresselia', 'Levitate', ['Lunar Dance', 'Rest'])]), with2([mon('Umbreon', 'Synchronize', ['Toxic', 'Taunt', 'Protect']), mon('Snorlax', 'Immunity', ['Rest'])]),
		[start(d), c('move roost', `move toxic${at}`), c('move roost', 'move protect'), c(`switch ${back}`, 'move protect'), c('move lunardance', 'move protect'), c('move roost', 'move protect'), c('move roost', `move taunt${at}`)], ['[from] move: Lunar Dance', '|Toxic|']);
	game(`4${d}`, 'Lunar Dance for one that the rocks knock out', with2([mon('Charizard', 'Blaze', ['Roost', 'Protect'], { evs: { hp: 4 }, level: 49 }), mon('Cresselia', 'Levitate', ['Lunar Dance', 'Rest']), mon('Snorlax', 'Immunity', ['Rest'])]), with2([mon('Bronzong', 'Levitate', ['Stealth Rock', 'Extrasensory', 'Protect'], { level: 49 }), mon('Snorlax', 'Immunity', ['Rest'])]),
		[start(d), c('move protect', 'move stealthrock'), c('move roost', `move extrasensory${at}`), c('move roost', `move extrasensory${at}`), c(`switch ${back}`, 'move protect'), c('move lunardance', 'move protect'), c('move 1', 'move protect'), c('move 1', 'move protect')], ['|Lunar Dance|', '|faint|p1a: Charizard'], 1, { seeds: 400 });
}

// Gen 3's Conversion with no other type to take, and Conversion 2 after nothing, a typeless move and Struggle (data/mods/gen3/moves.ts:122, :141).
game(3, 'Conversion with Normal moves alone', [mon('Porygon2', 'Trace', ['Conversion', 'Recover', 'Return'])], [mon('Snorlax', 'Immunity', ['Rest'])], [start(), ...times(2, ['move 1', 'move 1'])], ['|Conversion|', '|-fail|']);
game(3, 'Conversion 2 after nothing and after Curse', [mon('Porygon2', 'Trace', ['Conversion 2', 'Recover'], { evs: { spe: 252 } })], [mon('Snorlax', 'Immunity', ['Curse', 'Body Slam'], { nature: 'Brave' })], [start(), ['move 1', 'move 1'], ['move 1', 'move 1'], ['move 1', 'move 2'], ['move 1', 'move 2']], ['|Conversion 2|', '|-fail|', 'typechange'], 2);

// A fifth hit of Rollout or Ice Ball, one of them taken by Disguise, leaves its power to the next (data/moves.ts:9275, data/conditions.ts:947).
for (const by of ['Ice Ball', 'Rollout']) {
	const roller = who(7, [by, 'Defense Curl'], { level: by === 'Rollout' ? 12 : 10, evs: { hp: 252 }, item: 'Wide Lens' });
	game(7, `${by} into Disguise, six turns`, [roller], [mon('Mimikyu', 'Disguise', ['Splash'], { evs: { hp: 252, def: 252, spd: 4 }, nature: 'Impish' })], [start(), ['move 2', 'move 1'], ...times(7, ['move 1', 'move 1'])], ['ability: Disguise'], 1, { want: ['ability: Disguise', new RegExp(`(\\|move\\|p1a: [^|]*\\|${by}\\|p2a: Mimikyu[^]*?){6}`)] });
}

// Octolock lowers both defenses each turn, until its user goes (data/moves.ts:12984).
const octopus = mon('Grapploct', 'Limber', ['Octolock', 'Protect'], { evs: FAST });
game(8, 'Octolock until its user leaves', [octopus, mon('Snorlax', 'Thick Fat', ['Rest'])], [mon('Blissey', 'Natural Cure', ['Soft-Boiled'])], [start(), ['move 1', 'move 1'], ['move 2', 'move 1'], ['switch 2', 'move 1'], ['move 1', 'move 1']], ['move: Octolock', '|-unboost|p2a: Blissey|spd|1', 'Octolock|[partiallytrapped]']);
// G-Max Meltdown's Torment ends after three turns (data/moves.ts:19725).
game(8, "G-Max Meltdown's Torment ends", [mon('Melmetal', 'Iron Fist', ['Double Iron Bash', 'Protect'], { set: { gigantamax: true } })], [mon('Corviknight', 'Pressure', ['Roost', 'Protect'])], [start(), ['move 1 dynamax', 'move 1'], ['move 2', 'move 1'], ['move 2', 'move 1'], ...times(3, ['move 2', 'move 1'])], ['|G-Max Meltdown|', '|-end|p2a: Corviknight|Torment']);

module.exports = cases;
