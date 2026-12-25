// Fixed games of gens 4-8, each of which catches a bug that a reviewer planted and that the gate and the scenarios missed: see
// rare-games.cjs. Several seeds where the bug shows only by luck.
//   node tools/event-core/gate-rare.cjs scripts planted --engine 'target/debug/vgc sim'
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

// Harvest draws no coin in the sun.
for (const g of [5, 6, 7, 8]) {
	game(g, 'Harvest in the sun', [mon('Exeggutor', 'Harvest', ['Sunny Day', 'Protect'])], [mon('Blissey', 'Natural Cure', ['Body Slam', 'Soft-Boiled'])],
		[start(), ['move 1', 'move 2'], ...times(4, ['move 1', 'move 1'])], ['Sunny Day', 'Body Slam'], 3);
}
// Pickup takes only what was used in this turn.
for (const g of [5, 6, 7, 8]) {
	game(g, 'Pickup comes in the turn after', [mon('Snorlax', 'Immunity', ['Splash', 'Protect']), mon('Pachirisu', 'Pickup', ['Protect'])], [mon('Blissey', 'Natural Cure', ['Belly Drum', 'Protect'], { item: 'Sitrus Berry' })],
		[start(), ['move 1', 'move 1'], ['switch 2', 'move 2'], ['move 1', 'move 2']], ['-enditem|p2a: Blissey|Sitrus Berry', '|switch|p1a: Pachirisu']);
}
// G-Max Centiferno and G-Max Sandblast hold on after their user leaves.
for (const [sp, ab, move, name] of [['Centiskorch', 'Flash Fire', 'Flame Charge', 'G-Max Centiferno'], ['Sandaconda', 'Shed Skin', 'Earthquake', 'G-Max Sandblast']]) {
	game(8, `${name} after its user leaves`, [mon(sp, ab, [move, 'Protect'], { set: { gigantamax: true } }), mon('Blissey', 'Natural Cure', ['Protect'])], [mon('Snorlax', 'Thick Fat', ['Protect', 'Rest'])],
		[start(), ['move 1 dynamax', 'move 2'], ['switch 2', 'move 2'], ...times(2, ['move 1', 'move 2'])], [`|${name}|`, '|switch|p1a: Blissey']);
}
// Eject Button does not answer Future Sight.
for (const g of [5, 6, 7, 8]) {
	game(g, 'Eject Button and Future Sight', [mon('Slowbro', 'Own Tempo', ['Future Sight', 'Splash'])], [mon('Blissey', 'Natural Cure', ['Soft-Boiled'], { item: 'Eject Button' }), mon('Snorlax', 'Immunity', ['Protect'])],
		[start(), ['move 1', 'move 1'], ...times(3, ['move 2', 'move 1'])], ['|-end|p2a: Blissey|move: Future Sight']);
}
// The end of Neutralizing Gas starts abilities by Speed, whatever their slots.
for (const foes of [['Torkoal', 'Pelipper'], ['Pelipper', 'Torkoal']]) {
	const weather = { Torkoal: 'Drought', Pelipper: 'Drizzle' };
	game('8 doubles', `Neutralizing Gas leaves ${foes.join(' and ')}`, [mon('Weezing-Galar', 'Neutralizing Gas', ['Protect']), mon('Blissey', 'Natural Cure', ['Protect']), mon('Snorlax', 'Thick Fat', ['Protect'])], foes.map(x => mon(x, weather[x], ['Protect'])),
		[start(1), ['switch 3, move 1', 'move 1, move 1'], ['move 1, move 1', 'move 1, move 1']], ['ability: Drought', 'ability: Drizzle']);
}
// Symbiosis gives nothing to a holder that is about to switch.
for (const g of [7, 8]) {
	game(`${g} doubles`, 'Symbiosis and Eject Button', [mon('Snorlax', 'Immunity', ['Protect', 'Splash'], { item: 'Eject Button' }), mon('Florges', 'Symbiosis', ['Protect', 'Wish'], { item: 'Leftovers' }), mon('Blissey', 'Natural Cure', ['Protect'])],
		[mon('Garchomp', 'Rough Skin', ['Dragon Claw', 'Protect']), mon('Skarmory', 'Sturdy', ['Protect', 'Roost'])], [start(1), ['move 2, move 2', 'move 1 1, move 1'], ['move 1, move 1', 'move 1 2, move 1']], ['-enditem|p1a: Snorlax|Eject Button']);
}
// Gen 4's Focus Sash holds on a hit of exactly the HP left: a level 5 Chansey has the 40 HP that Dragon Rage takes.
const hp40 = [...Array(32).keys()].find(iv => Math.floor((500 + iv) * 5 / 100) + 15 === 40);
game(4, 'Focus Sash on an exactly lethal hit', [mon('Dragonite', 'Inner Focus', ['Dragon Rage'])], [mon('Chansey', 'Natural Cure', ['Soft-Boiled'], { item: 'Focus Sash', level: 5, ivs: { hp: hp40 }, evs: { hp: 0, def: 0 } })],
	[start(), ['move 1', 'move 1'], ['move 1', 'move 1']], ['Dragon Rage', 'Focus Sash']);
// Anticipation shudders at a one-hit KO move that is not very effective.
for (const g of [4, 5]) {
	game(g, 'Anticipation and Horn Drill', [mon('Rhyperior', 'Solid Rock', ['Horn Drill'])], [mon('Blissey', 'Natural Cure', ['Protect']), mon('Wormadam', 'Anticipation', ['Protect'])], [start(), ['move 1', 'switch 2'], ['move 1', 'move 1']], [/Wormadam.*Anticipation/]);
}
// Gen 4's Trace picks among all foes, and only then fails on one it cannot copy.
game('4 doubles', 'Trace and a foe it cannot copy', [mon('Gardevoir', 'Trace', ['Protect']), mon('Snorlax', 'Immunity', ['Protect'])], [mon('Porygon2', 'Trace', ['Protect']), mon('Blissey', 'Natural Cure', ['Protect'])],
	times(3, ['move 1, move 1', 'move 1, move 1']), ['Trace'], 6);
// Sleep Clause Mod does not count a Pokemon that put itself to sleep.
game(5, 'Sleep Clause and Rest', [mon('Breloom', 'Effect Spore', ['Spore', 'Mach Punch'])], [mon('Snorlax', 'Thick Fat', ['Rest', 'Protect']), mon('Blissey', 'Natural Cure', ['Protect', 'Soft-Boiled'])],
	[start(), ['move 2', 'move 2'], ['move 2', 'move 1'], ['move 1', 'switch 2']], ['|-status|p2a: Blissey|slp'], 1, { format: 'gen5ubers' });

module.exports = cases;
