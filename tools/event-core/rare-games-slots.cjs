// Fixed games of gens 3-8 about what Showdown reads where the data says something else, such as a move slot: see rare-games.cjs.
//   node tools/event-core/gate-rare.cjs scripts slots --engine 'target/debug/vgc sim'
'use strict';
const { rows } = require('../allgens/rows.json');
const format = (gen, doubles) => rows.find(r => r.id === `gen${gen}${doubles ? 'doubles' : 'singles'}`).format;
const BULK = { hp: 252, atk: 0, def: 128, spa: 0, spd: 128, spe: 0 };
const FAST = { hp: 0, atk: 252, def: 0, spa: 4, spd: 0, spe: 252 };
const mon = (species, ability, moves, o = {}) => ({
	name: species, species, item: o.item || '', ability, moves, evs: o.evs || BULK, nature: o.nature || 'Serious', level: o.level || 100,
	gender: o.gender || '', ivs: { hp: 31, atk: 31, def: 31, spa: 31, spd: 31, spe: 31, ...o.ivs }, ...o.set,
});
const cases = [];
/** `gen` is a number, or 'N doubles'. */
const game = (gen, name, p1, p2, turns, want, o = {}) => {
	const [g, d] = `${gen}`.split(' ');
	cases.push({ name: `gen${g}${d || ''} ${name}`, format: format(+g, d), teams: [p1, p2], turns, want, illegal: true, seeds: 200, ...o });
};
const start = d => (d ? ['team 1234', 'team 1234'] : ['team 123456', 'team 123456']);

// Mimic and Sketch put `lastMove.target` in the slot (data/moves.ts:11874, :16581), and Curse and Expanding Force change it as
// they are used (data/moves.ts:3279, :4964). Gens 2-4 leave the slot without a target (data/mods/gen4/moves.ts:894, :1213).
for (const g of [3, 4, 5, 6, 7, 8]) {
	for (const [by, ability] of [['Mimic', 'Mimic'], ['Sketch', 'Sketch']]) {
		const copy = [mon('Gengar', 'Levitate', [by, 'Protect', 'Rest']), mon('Smeargle', 'Own Tempo', ['Transform', 'Rest'], { evs: FAST })];
		const foe = [mon('Ninetales', 'Flash Fire', ['Curse', 'Rest'], { evs: FAST }), mon('Snorlax', 'Immunity', ['Rest', 'Splash'])];
		game(g, `${ability} of a Curse on its user`, copy, foe, [start(), ['move 1', 'move curse'], ['move rest', 'move rest'], ['move 1', 'move rest'], ['move protect', 'move rest']], ['|Curse']);
		game(`${g} doubles`, `${ability} of a Curse on its user`, copy, foe,
			[start(1), ['move 1 1, move rest', 'move curse, move rest'], ['move rest, move rest', 'move rest, move rest'], ['move 1, move transform -1', 'move rest, move rest'], ['move 1 1, move 1 2', 'move rest, move rest'], ['move 1, move 1', 'move rest, move rest']], ['|Curse']);
	}
}
for (const by of ['Mimic', 'Sketch']) {
	const copy = [mon('Umbreon', 'Synchronize', [by, 'Protect', 'Rest']), mon('Smeargle', 'Own Tempo', ['Transform', 'Rest'], { item: 'Focus Sash' })];
	for (const on of ['Psychic Surge', 'Magic Guard']) {
		game('8 doubles', `${by} of Expanding Force, ${on}`, copy, [mon('Indeedee', on, ['Expanding Force', 'Rest'], { evs: FAST }), mon('Blissey', 'Natural Cure', ['Soft-Boiled'])],
			[start(1), ['move 1 1, move rest', 'move expandingforce 2, move 1'], ['move 1 2, move rest', 'move rest, move 1'], ['move 1, move transform -1', 'move rest, move 1'], ['move rest, move 1 1', 'move rest, move 1'], ['move rest, move 1', 'move rest, move 1']], [by === 'Mimic' ? '|Mimic|Expanding Force' : 'Sketch|Expanding Force']);
	}
}

// A Z-Move is looked up by the slot's name (sim/battle-actions.ts:1527): Transform puts the type in it (sim/pokemon.ts:1333), Mimic does not.
for (const item of ['Normalium Z', 'Firium Z']) {
	const hp = [mon('Shuckle', 'Sturdy', ['Hidden Power', 'Rest'], { evs: FAST, nature: 'Jolly' })];
	const fire = { item, ivs: { atk: 30, spa: 30, spe: 30 }, set: { hpType: 'Fire' } };
	game(7, `a mimicked Hidden Power with ${item}`, [mon('Snorlax', 'Immunity', ['Mimic', 'Rest'], { ...fire, evs: BULK, nature: 'Brave', ivs: { ...fire.ivs, spe: 0 } })], hp, [start(), ['move 1', 'move hiddenpower'], ['move 1 zmove', 'move rest'], ['move 1', 'move rest']], ['|Mimic|Hidden Power']);
	game(7, `a Hidden Power had by Transform with ${item}`, [mon('Ditto', 'Limber', ['Transform'], fire)], hp, [start(), ['move 1', 'move hiddenpower'], ['move 1 zmove', 'move rest'], ['move 1', 'move rest']], ['|-transform|']);
}

// A Berry with `onEat: false` does not count as eaten by Bug Bite, Pluck and Fling (data/moves.ts:1931, :13461, :5764), so Belch stays shut.
for (const g of [6, 7, 8]) {
	for (const berry of ['Grepa Berry', 'Occa Berry', 'Sitrus Berry']) {
		for (const by of ['Bug Bite', 'Pluck']) {
			game(g, `${by} of a ${berry}, then Belch`, [mon('Swalot', 'Sticky Hold', [by, 'Belch', 'Rest'], { evs: FAST })], [mon('Blissey', 'Natural Cure', ['Soft-Boiled'], { item: berry })], [start(), ['move 1', 'move 1'], ['move belch', 'move 1'], ['move rest', 'move 1']], ['[from] stealeat']);
		}
		game(g, `Fling of a ${berry}, then Belch`, [mon('Snorlax', 'Thick Fat', ['Fling', 'Rest'], { item: berry })], [mon('Swalot', 'Sticky Hold', ['Belch', 'Rest'], { level: 90 })], [start(), ['move 1', 'move rest'], ['move rest', 'move belch'], ['move rest', 'move belch']], ['Fling']);
	}
}

module.exports = cases;
