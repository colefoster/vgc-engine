// Fixed games of gens 3-8 for handlers that ran in no random game and no scenario: see rare-games.cjs.
//   node tools/event-core/gate-rare.cjs scripts unrun --engine 'target/debug/vgc sim'
//
// These have no game, for no battle of gens 3-8 runs them:
//   allyswitch.condition: only its onPrepareHit adds it, which data/mods/gen8/moves.ts:5 takes away in gens 5-8.
//   happyhour.onTryHit: a move on a side gets TryHitSide instead (sim/battle-actions.ts:573, :909, :1102).
//   skydrop.condition.onRedirectTarget: its holder uses nothing but Sky Drop, which tracks its target (sim/pokemon.ts:850).
//   ejectpack.onAnyAfterMega: the item is of gen 8, where every Mega Stone and Mega is Past, so no team has one.
//   multitype.onSetAbility in gen 4: both that run the event look at a flag of the ability first (sim/pokemon.ts:1940, sim/battle.ts:1340).
//   helpinghand.condition.onRestart in gens 3-6: an ally moves once a turn before Instruct.
'use strict';
const { rows } = require('../allgens/rows.json');
const format = (gen, doubles) => rows.find(r => r.id === `gen${gen}${doubles ? 'doubles' : 'singles'}`).format;
const mon = (species, ability, moves, o = {}) => ({
	name: species, species, item: o.item || '', ability, moves, evs: { hp: 252, atk: 0, def: 4, spa: 0, spd: 0, spe: 0, ...o.evs }, nature: 'Serious', level: o.level || 100,
	gender: '', ivs: { hp: 31, atk: 31, def: 31, spa: 31, spd: 31, spe: 31, ...o.ivs }, ...o.set,
});
const cases = [];
/** `gen` is a number, or 'N doubles'. `n` games on seeds far apart. Gen 4 has no Team Preview, so no turn for it. */
const game = (gen, name, p1, p2, turns, want, n = 1, o = {}) => {
	const [g, d] = `${gen}`.split(' ');
	for (let i = 0; i < n; i++) {
		cases.push({ name: `gen${g}${d || ''} ${name}${n > 1 ? ` ${i + 1}` : ''}`, format: o.format || format(+g, d), teams: [p1, p2], turns: turns.slice(g < 5 ? 1 : 0), want, illegal: true, from: i * 200, seeds: 200 });
	}
};
const times = (n, pair) => Array(n).fill(pair);
const start = d => (d ? ['team 1234', 'team 1234'] : ['team 123456', 'team 123456']);

// A foe's Instruct makes the ally help twice.
for (const g of [7, 8]) {
	game(`${g} doubles`, 'Helping Hand twice', [mon('Snorlax', 'Thick Fat', ['Body Slam', 'Rest']), mon('Minun', 'Minus', ['Helping Hand', 'Protect'])], [mon('Oranguru', 'Telepathy', ['Instruct', 'Protect'], { evs: { spe: 252 } }), mon('Blissey', 'Natural Cure', ['Soft-Boiled'])],
		[start(1), ...times(2, ['move 1 2, move 1 -1', 'move 1 2, move 1'])], ['move: Instruct']);
}
// Gen 4's Griseous Orb keeps its holder's ability (data/mods/gen4/items.ts:182), and Multitype cannot be changed.
for (const [by, ability] of [['Worry Seed', 'Synchronize'], ['Skill Swap', 'Synchronize'], ['Role Play', 'Synchronize'], ['Splash', 'Trace']]) {
	const foe = mon('Mew', ability, [by, 'Rest']);
	game(4, `${ability === 'Trace' ? ability : by} on a holder of Griseous Orb`, [mon('Giratina-Origin', 'Levitate', ['Rest', 'Role Play', 'Skill Swap'], { item: 'Griseous Orb' })], [foe], [start(), ['move 1', 'move 1'], ['move roleplay', 'move 1'], ['move skillswap', 'move 1']], ['Giratina']);
	game(4, `Griseous Orb on the user of ${ability === 'Trace' ? ability : by}`, [mon('Snorlax', 'Immunity', ['Rest', 'Worry Seed'])], [{ ...foe, item: 'Griseous Orb' }], [start(), ['move 1', 'move 1'], ['move worryseed', 'move 1'], ['move worryseed', 'move 1']], ['Snorlax']);
	game(4, `${ability === 'Trace' ? ability : by} on Arceus`, [mon('Arceus', 'Multitype', ['Rest', 'Role Play', 'Skill Swap'])], [foe], [start(), ['move 1', 'move 1'], ['move roleplay', 'move 1'], ['move skillswap', 'move 1']], ['Arceus']);
}
// G-Max Snooze and Steel Roller that hit a Substitute.
game(8, 'G-Max Snooze on a Substitute', [mon('Grimmsnarl', 'Prankster', ['Darkest Lariat', 'Rest'], { set: { gigantamax: true } })], [mon('Blissey', 'Natural Cure', ['Substitute', 'Soft-Boiled'], { evs: { spe: 252 } })], [start(), ['move 1 dynamax', 'move 1'], ...times(3, ['move 1', 'move 1'])], ['|G-Max Snooze|'], 3);
game(8, 'Steel Roller on a Substitute', [mon('Pincurchin', 'Electric Surge', ['Steel Roller', 'Rest'])], [mon('Blissey', 'Natural Cure', ['Substitute', 'Soft-Boiled'], { evs: { spe: 252 } })], [start(), ...times(3, ['move 1', 'move 1'])], ['|Steel Roller|', '|-fieldend|']);
// The three pledge fields, from start to end.
for (const g of [5, 6, 7, 8]) {
	for (const [a, b, what] of [['Fire', 'Water', 'Water Pledge'], ['Water', 'Grass', 'Grass Pledge'], ['Grass', 'Fire', 'Fire Pledge']]) {
		game(`${g} doubles`, `${a} Pledge and ${b} Pledge`, [mon('Mew', 'Serene Grace', [`${a} Pledge`, 'Air Slash']), mon('Celebi', 'Natural Cure', [`${b} Pledge`, 'Protect'])], [mon('Blissey', 'Natural Cure', ['Soft-Boiled']), mon('Snorlax', 'Magic Guard', ['Tackle', 'Rest'])],
			[start(1), ['move 1 1, move 1 1', 'move 1, move 1 1'], ...times(5, ['move 2 1, move 2', 'move 1, move 1 1'])], ['|-sidestart|', '|-sideend|', what]);
	}
}
// Baton Pass hands on Power Trick, and Sky Drop holds against Roar.
for (const g of [4, 5, 6, 7, 8]) {
	game(g, 'Power Trick by Baton Pass', [mon('Mew', 'Synchronize', ['Power Trick', 'Baton Pass']), mon('Shuckle', 'Sturdy', ['Tackle', 'Power Trick'])], [mon('Snorlax', 'Immunity', ['Tackle'])], [start(), ['move 1', 'move 1'], ['move 2', 'move 1'], ['move 1', 'move 1'], ['move 2', 'move 1'], ['move 1', 'move 1']], ['Power Trick', '|switch|p1a: Shuckle']);
}
for (const g of [5, 6, 7]) {
	const two = [mon('Aerodactyl', 'Pressure', ['Sky Drop', 'Protect'], { evs: { spe: 252 } }), mon('Snorlax', 'Immunity', ['Roar', 'Rest']), mon('Mew', 'Synchronize', ['Rest'])];
	game(`${g} doubles`, 'Roar at Sky Drop', two, [mon('Pidgeot', 'No Guard', ['Roar', 'Rest']), mon('Machamp', 'No Guard', ['Roar', 'Rest']), mon('Mew', 'Synchronize', ['Rest'])], [start(1), ['move 1 1, move 2', 'move 2, move 1 1'], ['move 1 1, move 1 2', 'move 2, move 2']], ['Sky Drop', '|Roar|'], 2);
}

module.exports = cases;
