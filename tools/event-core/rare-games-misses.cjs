// Fixed games for what probe games found after the finals of Gens 1-8: see rare-games.cjs.
//   node tools/event-core/gate-rare.cjs scripts misses --engine 'target/debug/vgc sim'
'use strict';
const { rows } = require('../allgens/rows.json');
const format = (gen, doubles) => rows.find(r => r.id === `gen${gen}${doubles ? 'doubles' : 'singles'}`).format;
const mon = (species, ability, moves, o = {}) => ({
	name: species, species, item: o.item || '', ability, moves, evs: { hp: 252, atk: 0, def: 4, spa: 0, spd: 0, spe: o.fast ? 252 : 0 }, nature: 'Serious', level: 100,
	gender: '', ivs: { hp: 31, atk: 31, def: 31, spa: 31, spd: 31, spe: 31 },
});
const cases = [];
const game = (gen, doubles, name, p1, p2, turns, want) => cases.push({
	name: `gen${gen}${doubles ? 'doubles' : ''} ${name}`, format: format(gen, doubles), teams: [p1, p2], turns: [...(gen < 5 ? [] : [doubles ? ['team 1234', 'team 1234'] : ['team 123456', 'team 123456']]), ...turns], want, illegal: true, from: 0, seeds: 200,
});
const wall = () => mon('Blissey', 'Natural Cure', ['Soft-Boiled']);

// Nothing stops the Red Orb and the Blue Orb: not Magic Room, not Embargo, not Klutz (sim/pokemon.ts:901).
for (const g of [6, 7]) for (const [sp, ability, item, name] of [['Groudon', 'Drought', 'Red Orb', 'Groudon'], ['Kyogre', 'Drizzle', 'Blue Orb', 'Kyogre']]) {
	const primal = [`|detailschange|p1a: ${name}|${name}-Primal`, `|-primal|p1a: ${name}|${item}`];
	const orb = mon(sp, ability, ['Rest', 'Body Slam'], { item });
	const foe = mon('Mew', 'Synchronize', ['Magic Room', 'Embargo', 'Rest'], { fast: true });
	for (const d of [false, true]) game(g, d, `${name} brings its orb into Magic Room`, d ? [wall(), wall(), orb] : [wall(), orb], d ? [foe, wall()] : [foe],
		d ? [['move 1, move 1', 'move 1, move 1'], ['switch 3, move 1', 'move 3, move 1'], ['move 2 1, move 1', 'move 3, move 1']] : [['move 1', 'move 1'], ['switch 2', 'move 3'], ['move 2', 'move 3']], primal);
	game(g, false, `${name} in Magic Room until it ends, and again without it`, [wall(), orb], [foe], [['move 1', 'move 1'], ['switch 2', 'move 3'], ...Array(5).fill(['move 2', 'move 3']), ['switch 2', 'move 3'], ['switch 2', 'move 3'], ['move 2', 'move 2']], [...primal, '|-fieldend|move: Magic Room']);
	game(g, false, `${name} with Klutz has its orb`, [wall(), mon(sp, 'Klutz', ['Rest', 'Body Slam'], { item })], [foe], [['switch 2', 'move 3'], ['move 2', 'move 2'], ['move 2', 'move 1']], primal);
	game(g, false, `${name} flings nothing and keeps its orb`, [wall(), mon(sp, ability, ['Fling', 'Body Slam'], { item })], [mon('Mew', 'Synchronize', ['Magic Room', 'Knock Off', 'Trick'], { fast: true })], [['move 1', 'move 1'], ['switch 2', 'move 2'], ['move 1', 'move 3'], ['move 1', 'move 2']], [...primal, '|Fling|']);
	game(g, false, `${name} takes Embargo by Baton Pass and has its orb`, [mon('Smeargle', 'Own Tempo', ['Baton Pass', 'Splash']), orb], [foe], [['move 2', 'move 2'], ['move 1', 'move 3'], ['move 2', 'move 3']], [...primal, 'Embargo']);
}

// The other lines of ignoringItem(), sim/pokemon.ts:902 to :906.
for (const g of [4, 5, 6, 7, 8]) {
	const foe = mon('Mew', 'Synchronize', ['Embargo', g > 4 ? 'Magic Room' : 'Rest', 'Tackle', 'Skill Swap'], { fast: true });
	const embargo = g < 8;
	for (const item of ['Leftovers', 'Iron Ball', 'Macho Brace']) {
		game(g, false, `${item} and Fling with Klutz`, [mon('Lopunny', 'Klutz', ['Fling', 'Tackle'], { item })], [mon('Mew', 'Synchronize', ['Tackle', 'Rest'])], [['move 2', 'move 1'], ['move 2', 'move 1'], ['move 1', 'move 1'], ['move 1', 'move 2']], ['|Fling|']);
		if (embargo) game(g, false, `${item} and Fling under Embargo`, [mon('Snorlax', 'Immunity', ['Fling', 'Tackle'], { item })], [foe], [['move 2', 'move 3'], ['move 2', 'move 1'], ['move 1', 'move 3'], ['move 2', 'move 3']], ['Embargo', '|Fling|']);
		if (g > 4) game(g, false, `${item} and Fling in Magic Room`, [mon('Snorlax', 'Immunity', ['Fling', 'Tackle'], { item })], [foe], [['move 2', 'move 3'], ['move 2', 'move 2'], ['move 1', 'move 3'], ['move 2', 'move 2'], ['move 1', 'move 3']], ['Magic Room', '|Fling|']);
	}
}

// Recharge is no move: it has no category for Taunt or Prankster, and Dancer can take the turn that was due (sim/battle-actions.ts:340).
for (const g of [7, 8]) for (const d of [false, true]) {
	const dancer = mon('Oricorio', 'Dancer', ['Hyper Beam', 'Rest', 'Swords Dance']);
	const foe = mon('Mew', 'Synchronize', ['Swords Dance', 'Taunt', 'Rest'], { fast: true });
	const both = (a, b, c, e) => (d ? [`${a}${/1$/.test(a) ? ' 1' : ''}, move 1`, `${b}, ${e || 'move 1'}`] : [a, b]);
	const nopp = '|nopp|recharge';
	const p2 = d ? [foe, mon('Blissey', 'Natural Cure', ['Soft-Boiled', 'Taunt'])] : [foe];
	const p1 = d ? [dancer, wall()] : [dancer];
	game(g, d, 'Dancer dances on the turn it recharges', p1, p2, [both('move 1', 'move 3'), both('move 1', 'move 1').map((x, i) => (i ? x : x.replace('move 1 1', 'move 1'))), both('move 2', 'move 3')], [nopp]);
	game(g, d, 'a taunted Dancer dances on the turn it recharges', p1, p2, [both('move 1', d ? 'move 2 1' : 'move 2'), both('move 1', 'move 1').map((x, i) => (i ? x : x.replace('move 1 1', 'move 1'))), both('move 1', 'move 3')], [nopp, 'move: Taunt']);
}
for (const g of [5, 6, 7, 8]) game(g, false, 'Prankster does not hurry a recharge', [mon('Sableye', 'Prankster', ['Hyper Beam', 'Rest'])], [mon('Mew', 'Synchronize', ['Tackle', 'Rest'], { fast: true })],
	[['move 1', 'move 2'], ['move 1', 'move 1'], ['move 2', 'move 1']], ['|recharge']);

// The same with a choice lock: the recharge is another move than the locked one (data/conditions.ts:342).
const traced = [[mon('Gardevoir', 'Trace', ['Hyper Beam', 'Rest'], { item: 'Choice Specs' })], [mon('Oricorio', 'Dancer', ['Swords Dance', 'Roost'], { fast: true })],
	[['move 1', 'move 2'], ['move 1', 'move 1'], ['move 1', 'move 2']], ['|recharge||[still]']];
game(7, false, 'a choice-locked Dancer dances on the turn it recharges', ...traced);
game(7, false, 'a choice-locked Dancer dances on the turn it recharges, in Champions National Dex', ...traced);
Object.assign(cases.at(-1), { format: rows.find(r => r.id === 'champnd').format, name: cases.at(-1).name.replace(/^gen7 /, 'champnd ') });

// Me First takes the queued recharge. It has no target type, so it hits one foe (sim/pokemon.ts:812, the default case).
for (const foe of ['1', '2']) game(7, true, `Me First at ${foe} on the recharge of a Dancer`,
	[mon('Oricorio', 'Dancer', ['Hyper Beam', 'Rest']), mon('Blissey', 'Natural Cure', ['Soft-Boiled', 'Hyper Beam'])],
	[mon('Mew', 'Synchronize', ['Swords Dance', 'Rest'], { fast: true }), mon('Persian', 'Limber', ['Me First', 'Rest'])],
	[['move 1 1, move 1', 'move 2, move 2'], ['move 1, move 1', `move 1, move 1 ${foe}`], ['move 2, move 1', 'move 2, move 2']], foe === '1' ? ['|recharge|'] : ['Me First']);

module.exports = cases;
