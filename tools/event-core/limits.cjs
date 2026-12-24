#!/usr/bin/env node
// Legal games that need more room than a fixed buffer of the event core once had, played on Showdown alone.
//   PS_DIR=../ps-pin node tools/event-core/limits.cjs      writes crates/vgc-engine-event/tests/gate/limits.txt
// `cargo test -p vgc-engine-event --test gate` replays it. docs/all-gens/HANDLERS.md has the limits and their reasons.
'use strict';
const fs = require('fs');
const path = require('path');
const PS = process.env.PS_DIR = path.resolve(process.env.PS_DIR || path.join(__dirname, '../../../ps-pin'));
const { BattleStream, Teams, TeamValidator } = require(`${PS}/dist/sim`);
const { loadRow } = require('../allgens/lib/rows.js');
const OUT = path.join(__dirname, '../../crates/vgc-engine-event/tests/gate/limits.txt');

/** The answer to one write, as tests/gate.rs hashes it. */
function fnv(messages) {
	const s = messages.join('\n\n').replace(/^\|t:\|\d+$/gm, '|t:|').replace(/\n+$/, '');
	let h = 0x811c9dc5;
	for (const b of Buffer.from(s)) h = Math.imul(h ^ b, 0x01000193);
	return (h >>> 0).toString(16).padStart(8, '0');
}
const mon = (species, moves, o = {}) => ({
	name: species, species, item: '', ability: 'No Ability', level: 100, nature: 'Serious', gender: '', moves,
	evs: { hp: 252, atk: 0, def: 252, spa: 0, spd: 4, spe: 0 }, ...o, ivs: { hp: 31, atk: 31, def: 31, spa: 31, spd: 31, spe: 31, ...o.ivs },
});
const smeargle = (gender, moves, o) => mon('Smeargle', moves, { ability: 'Technician', gender, ...o });

const GAMES = [{
	name: '17 volatiles on one Pokemon', rows: ['gen5doubles', 'gen6doubles', 'gen7doubles'], want: 17,
	most: b => Math.max(...b.p1.pokemon.map(p => Object.keys(p.volatiles).length)),
	p1: [
		smeargle('M', ['Aqua Ring', 'Ingrain', 'Focus Energy', 'Stockpile'], { ivs: { spe: 0 } }),
		smeargle('M', ['Foresight', 'Miracle Eye', 'Gastro Acid', 'Torment']),
		smeargle('M', ['Disable', 'Encore', 'Taunt', 'Splash']),
	],
	p2: [
		smeargle('F', ['Leech Seed', 'Attract', 'Mean Look', 'Perish Song']),
		smeargle('F', ['Splash']),
		smeargle('F', ['Heal Block', 'Embargo', 'Confuse Ray', 'Yawn']),
	],
	turns: [
		['default', 'default'],
		['move aquaring, move foresight -1', 'move leechseed 1, move splash'],
		['move ingrain, move miracleeye -1', 'move attract 1, switch 3'],
		['move focusenergy, move gastroacid -1', 'move meanlook 1, move healblock'],
		['move stockpile, move torment -1', 'move attract 2, move embargo 1'],
		['move aquaring, switch 3', 'move perishsong, move confuseray 1'],
		['move ingrain, move disable -1', 'move attract 2, move yawn 1'],
		['move focusenergy, move encore -1', 'move attract 2, move yawn 1'],
		['move focusenergy, move taunt -1', 'move attract 2, move yawn 1'],
	],
}];

/** `game` with one seed: the writes, Showdown's answers, and the most of what the game is about at any moment. */
function play(row, game, n) {
	const out = { writes: [], hashes: [], most: 0 };
	const s = new BattleStream({ keepAlive: true });
	let messages = [];
	s.push = m => messages.push(m);
	const write = w => {
		messages = [];
		s.write(w);
		out.writes.push(w);
		out.hashes.push(fnv(messages));
	};
	write(`>start ${JSON.stringify({ formatid: row.format, seed: `sodium,${n.toString(16).padStart(32, '0')}` })}`);
	const add = s.battle.add;
	s.battle.add = function (...a) {
		out.most = Math.max(out.most, game.most(this));
		return add.apply(this, a);
	};
	for (const [i, t] of [game.p1, game.p2].entries()) write(`>player p${i + 1} ${JSON.stringify({ name: `Player ${i + 1}`, team: Teams.pack(t) })}`);
	for (const turn of game.turns) {
		for (const [i, c] of turn.entries()) {
			const side = s.battle.sides[i];
			if (s.battle.ended || !side.activeRequest || side.activeRequest.wait || side.isChoiceDone()) continue;
			for (const choice of [c, 'default']) {
				write(`>p${i + 1} ${choice}`);
				if (!side.choice.error) break;
			}
		}
	}
	s.battle.destroy();
	return out;
}

let text = '';
for (const game of GAMES) {
	for (const id of game.rows) {
		const row = loadRow(id);
		for (const team of [game.p1, game.p2]) {
			const why = new TeamValidator(row.format).validateTeam(JSON.parse(JSON.stringify(team)));
			if (why) throw new Error(`${id}, ${game.name}: ${why.join('; ')}`);
		}
		let g = { most: 0 };
		for (let n = 0; n < 3000 && g.most < game.want; n++) g = play(row, game, n);
		if (g.most < game.want) throw new Error(`${id}, ${game.name}: no seed got there`);
		text += `# limits|${id} ${game.name}\n${g.writes.map((w, i) => `${g.hashes[i]} ${JSON.stringify(w)}\n`).join('')}`;
		console.log(`${id}: ${g.most}, ${game.name}`);
	}
}
fs.writeFileSync(OUT, text);
process.exit(0);
