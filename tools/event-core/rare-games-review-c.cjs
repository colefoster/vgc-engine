// Fixed games for rare branches of the moves M to Z in gens 3 to 8, in the way of `rare-games.cjs`. Only Showdown decides what
// is recorded.
//
//   node tools/event-core/rare-games-review-c.cjs      writes tests/gate/review-c.txt
//
// A case's turns are pairs of choices. Every `want` must be in Showdown's output, or the recorder says so and fails.
'use strict';
const fs = require('fs');
const path = require('path');
process.env.PS_DIST = process.env.PS_DIST || path.join(__dirname, '../../../ps-pin/dist/sim');
const { BattleStream, Teams } = require(process.env.PS_DIST);
const { rows } = require('../allgens/rows.json');

const mon = (species, moves, o = {}) => ({
	name: o.name || species, species, item: o.item || '', ability: o.ability || 'No Ability', moves, nature: o.nature || 'Serious', level: o.level || 100, gender: o.gender || '',
	evs: { hp: 0, atk: 0, def: 0, spa: 0, spd: 0, spe: 0, ...o.evs }, ivs: { hp: 31, atk: 31, def: 31, spa: 31, spd: 31, spe: 31, ...o.ivs }, ...(o.gigantamax ? { gigantamax: true } : {}),
});
const cases = [];
const game = (row, name, p1, p2, turns, want, o = {}) => cases.push({ name: `${row} ${name}`, format: rows.find(r => r.id === row).format, teams: [p1, p2], turns, want, ...o });
const times = (n, pair) => Array(n).fill(pair);

/** Plays a script. A refused choice is followed by the default one. */
function play(c, seed) {
	const stream = new BattleStream({ keepAlive: true });
	const [writes, segments] = [[], []];
	let messages = [];
	stream.push = m => messages.push(m);
	const write = l => { writes.push(l); segments.push(messages = []); stream.write(l); };
	const pending = side => side.activeRequest && !side.activeRequest.wait && !side.isChoiceDone() && !stream.battle.ended;
	const others = () => {
		for (let k = 0; k < 8 && !stream.battle.ended && stream.battle.requestState !== 'move'; k++) {
			stream.battle.sides.forEach((s, i) => { if (pending(s)) write(`>p${i + 1} default`); });
		}
	};
	write(`>start ${JSON.stringify({ formatid: c.format, seed })}`);
	c.teams.forEach((t, i) => write(`>player p${i + 1} ${JSON.stringify({ name: `Player ${i + 1}`, team: Teams.pack(t) })}`));
	others();
	for (const pair of c.turns) {
		if (stream.battle.ended) break;
		pair.forEach((choice, i) => {
			if (!pending(stream.battle.sides[i])) return;
			write(`>p${i + 1} ${choice}`);
			if (messages.some(m => m.includes('|error|')) && pending(stream.battle.sides[i])) write(`>p${i + 1} default`);
		});
		others();
	}
	return { writes, segments, all: segments.flat().join('\n') };
}

// A Substitute keeps the fraction that Psywave or Metal Burst leaves (data/moves.ts:18348): 37.5 twice is 75.
for (const [row, from] of [['gen3singles', 74], ['gen5singles', 190], ['gen7singles', 22]]) {
	game(row, 'Psywave leaves half a point on a Substitute', [mon('Alakazam', ['Psywave'], { level: 50 })], [mon('Blissey', ['Substitute', 'Soft-Boiled'], { evs: { hp: 252 } })],
		[['move psywave', 'move substitute'], ...times(6, ['move psywave', 'move softboiled'])], [/\|-end\|p2a: Blissey\|Substitute/], { from });
}
for (const row of ['gen4singles', 'gen6singles', 'gen8singles']) {
	game(row, 'Metal Burst leaves half a point on a Substitute', [mon('Snorlax', ['Metal Burst', 'Rest'], { evs: { hp: 252 } })], [mon('Wobbuffet', ['Substitute', 'Tackle'], { evs: { hp: 252, atk: 252 } })],
		[['move rest', 'move substitute'], ...times(9, ['move metalburst', 'move tackle'])], ['Substitute|[damage]', '|-end|p2a: Wobbuffet|Substitute']);
}

for (const row of ['gen5singles', 'gen6singles', 'gen8singles']) {
	game(row, 'Magic Bounce goes by the Speed stat alone, so before the Magic Coat of the same slowed Pokemon', [mon('Espeon', ['Magic Coat', 'Splash'], { ability: 'Magic Bounce' })], [mon('Swampert', ['Rock Tomb', 'Stealth Rock'])],
		[...times(3, ['move splash', 'move rocktomb']), ...times(2, ['move magiccoat', 'move stealthrock'])], ['|-unboost|p1a: Espeon|spe|1', '[from] ability: Magic Bounce']);
}
for (const row of ['gen5doubles', 'gen7doubles']) {
	game(row, 'A called move that Gravity stops draws one more target', [mon('Snorlax', ['Sleep Talk', 'Splash']), mon('Breloom', ['Spore', 'Gravity', 'Seed Bomb'])], [mon('Blissey', ['Seismic Toss', 'Tackle']), mon('Skarmory', ['Tackle', 'Brave Bird'])],
		[['move splash, move gravity', 'move tackle 1, move tackle 1'], ['move sleeptalk, move spore -1', 'move tackle 1, move tackle 1'], ...times(3, ['move sleeptalk, move seedbomb 1', 'move tackle 1, move tackle 1'])],
		['|cant|p1a: Snorlax|move: Gravity|Splash'], { size: 2 });
}

module.exports = { cases, play };
if (require.main === module) {
	const text = messages => messages.join('\n\n').replace(/^\|t:\|\d+$/gm, '|t:|').replace(/\n+$/, '');
	const fnv = s => {
		let h = 0x811c9dc5;
		for (const b of Buffer.from(s)) h = Math.imul(h ^ b, 0x01000193);
		return (h >>> 0).toString(16).padStart(8, '0');
	};
	const out = [];
	for (const c of cases) {
		let g = null;
		for (let n = c.from || 0; n < (c.seeds || 400) && !g; n++) {
			const x = play(c, `sodium,${n.toString(16).padStart(32, '0')}`);
			if (c.want.every(w => (w instanceof RegExp ? w.test(x.all) : x.all.includes(w)))) g = x;
		}
		if (!g) { console.log(`${c.name}: a wanted line never came`); process.exitCode = 1; continue; }
		out.push(`# review-c|${c.name} ${g.writes.length}/${g.writes.length}\n${g.writes.map((w, i) => `${fnv(text(g.segments[i]))} ${JSON.stringify(w)}\n`).join('')}`);
	}
	fs.writeFileSync(path.join(__dirname, '../../crates/vgc-engine-event/tests/gate/review-c.txt'), out.join(''));
	console.log(`${out.length} of ${cases.length} games`);
}
