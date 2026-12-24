#!/usr/bin/env node
// Every legal standard gen 9 move, played on Showdown and on the engine.
//
//   PS_DIST=<ps>/dist/sim VGC_BIN=<vgc> node tools/protocol/ps-moves.js [--only surf,tackle] [--record]
//
// Each move gets two three-turn doubles battles: used by a Mew, and by a species that learns it (so
// species-locked moves work), against foes that hit back. A damaging move gets a third, one turn
// long, against foes it knocks out. Any difference in the log, a request or the
// result counts, damage rolls included, so an effect that never rolls shows up even when it wouldn't
// have landed. ps-moves/known-failures.json lists the moves that differ today, with the reason. The
// check fails on a move that differs and isn't listed, and on a listed one that no longer differs.
//
// --record also rewrites ps-moves/battles.jsonl, Showdown's side of the same battles, which
// crates/vgc-engine-conformance/tests/ps_moves.rs replays without needing Showdown. Record again after
// moving the Showdown reference or changing the battles below.
//
// One use on two or three targets doesn't cover every interaction of a move. ps-suite.js and
// ps-fuzz.cjs (FUZZ_FORMAT=gen9vgc2025regi) go deeper.
'use strict';
const fs = require('fs');
const os = require('os');
const path = require('path');

const { flat, runEngine, runShowdown } = require('./ps-run.js');
const { BattleStream, Dex, Teams } = require(path.join(process.env.PS_DIST, 'index.js'));

const DIR = path.join(__dirname, 'ps-moves');
const FORMAT = 'gen9doublescustomgame';
const only = process.argv.includes('--only') ? new Set(process.argv[process.argv.indexOf('--only') + 1].split(',')) : null;
const record = process.argv.includes('--record');
if (record && only) throw new Error('--record needs every move');

const dex = Dex.forFormat(Dex.formats.get('gen9vgc2025regi'));
const legal = x => x.exists && !x.isNonstandard;
const MOVES = dex.moves.all().filter(m => legal(m) && !m.isZ && !m.isMax);

// The first legal species, in Pokédex order, that learns each move itself.
const learner = new Map();
for (const species of dex.species.all().filter(s => legal(s) && !s.battleOnly).sort((a, b) => a.num - b.num)) {
	const learnset = dex.species.getLearnsetData(species.id).learnset || {};
	for (const [move, sources] of Object.entries(learnset)) {
		if (!learner.has(move) && sources.some(s => s.startsWith('9'))) learner.set(move, species);
	}
}

const set = (species, ability, moves, item = '', level = 50) => ({
	name: species, species, ability, moves, item, nature: 'Hardy', level, gender: '',
	evs: { hp: 252, atk: 0, def: 0, spa: 0, spd: 0, spe: 0 }, ivs: { hp: 31, atk: 31, def: 31, spa: 31, spd: 31, spe: 31 },
});

function battles(move) {
	const own = learner.get(move.id) || dex.species.get('Mew');
	const back = set('Blissey', 'Natural Cure', ['Splash']);
	return [
		{
			seed: '1,2,3,4', turns: 3,
			p1: [set('Mew', 'Synchronize', [move.name, 'Splash']), set('Snorlax', 'Thick Fat', ['Splash']), back],
			p2: [set('Umbreon', 'Synchronize', ['Tackle']), set('Milotic', 'Marvel Scale', ['Tackle']), back],
		},
		{
			seed: '5,6,7,8', turns: 3,
			p1: [set(own.name, own.abilities[0], [move.name, 'Splash']), set('Snorlax', 'Thick Fat', ['Splash']), back],
			p2: [set('Haxorus', 'Mold Breaker', ['Tackle'], 'Leftovers'), set('Emboar', 'Blaze', ['Tackle'], 'Sitrus Berry'), back],
		},
		...(move.category === 'Status' ? [] : [{
			seed: '9,10,11,12', turns: 1,
			p1: [set('Mew', 'Synchronize', [move.name, 'Splash']), set('Snorlax', 'Thick Fat', ['Splash']), back],
			p2: [set('Ditto', 'Limber', ['Tackle'], '', 5), set('Sentret', 'Run Away', ['Tackle'], '', 5), back, back],
		}]),
	];
}

/** A side's choice: its lead repeats the move under test, everyone else their only move. */
function choose(request, first) {
	if (request.forceSwitch) return 'default';
	return request.active.map((active, i) => {
		const mon = request.side.pokemon[i];
		if (mon.condition.endsWith(' fnt') || mon.commanding) return 'pass';
		const move = active.moves[0];
		// `-2` is the lead's partner. A locked move (a charge, Rollout) has no `target` and takes none.
		const target = ['normal', 'any', 'adjacentFoe'].includes(move.target) ? ' 1' :
			move.target === 'adjacentAlly' && first ? ' -2' : '';
		return move.disabled ? 'default' : `move 1${target}`;
	}).join(', ').replace(/.*default.*/, 'default');
}

/** Plays the battle on Showdown, answering its requests, and returns the input log. */
function script({ seed, turns, p1, p2 }) {
	const log = [
		`>start ${JSON.stringify({ formatid: FORMAT, seed })}`,
		`>player p1 ${JSON.stringify({ name: 'p1', team: Teams.pack(p1) })}`,
		`>player p2 ${JSON.stringify({ name: 'p2', team: Teams.pack(p2) })}`,
		`>p1 team ${'1234'.slice(0, p1.length)}`, `>p2 team ${'1234'.slice(0, p2.length)}`,
	];
	const stream = new BattleStream();
	let rejected = false;
	stream.push = message => { rejected ||= message.includes('\n|error|'); };
	for (const line of log) stream.write(line);
	const { battle } = stream;
	while (!battle.ended && battle.turn <= turns) {
		const waiting = battle.sides.filter(s => s.activeRequest && !s.activeRequest.wait)
			.map(s => [s.id, choose(s.activeRequest, s.id === 'p1')]);
		if (!waiting.length) break;
		for (const [side, choice] of waiting) {
			for (const line of [`>${side} ${choice}`, `>${side} default`]) {
				rejected = false;
				stream.write(line);
				if (rejected) continue;
				log.push(line);
				break;
			}
			if (rejected) throw new Error(`${side}: ${choice} and default were both rejected`);
		}
	}
	return log;
}

const fnv = lines => {
	let h = 0xcbf29ce484222325n;
	for (const byte of Buffer.from(lines.join('\n'))) h = BigInt.asUintN(64, (h ^ BigInt(byte)) * 0x100000001b3n);
	return h.toString(16).padStart(16, '0');
};

function difference(ps, vgc) {
	for (const [kind, a, b] of [['log', ps.log, vgc.log], ['p1', ps.requests.p1, vgc.requests.p1], ['p2', ps.requests.p2, vgc.requests.p2]]) {
		for (let i = 0; i < Math.max(a.length, b.length); i++) {
			if (a[i] !== b[i]) return { kind, after: a[i - 1] ?? null, showdown: a[i] ?? null, engine: b[i] ?? null };
		}
	}
	return JSON.stringify(ps.end) === JSON.stringify(vgc.end) ? null : { kind: 'end', showdown: ps.end, engine: vgc.end };
}

(async () => {
	const jobs = MOVES.filter(m => !only || only.has(m.id)).flatMap(m => battles(m).map(b => ({ move: m.id, input_log: script(b) })));
	const failing = new Map();
	let next = 0;
	await Promise.all(Array.from({ length: Math.max(2, os.cpus().length - 4) }, async () => {
		while (next < jobs.length) {
			const job = jobs[next++];
			job.expected = flat(runShowdown(job.input_log));
			const diff = difference(job.expected, flat(await runEngine(job.input_log)));
			if (diff && !failing.has(job.move)) failing.set(job.move, diff);
		}
	}));
	if (record) {
		const rows = jobs.map(({ move, input_log, expected }) => JSON.stringify({
			move, input_log,
			log: expected.log.slice(expected.log.indexOf('|start')),
			requests: fnv([...expected.requests.p1, ...expected.requests.p2]),
		}));
		fs.writeFileSync(path.join(DIR, 'battles.jsonl'), rows.join('\n') + '\n');
	}
	const known = JSON.parse(fs.readFileSync(path.join(DIR, 'known-failures.json'), 'utf8'));
	const checked = new Set(jobs.map(j => j.move));
	const fresh = [...failing].filter(([move]) => !(move in known));
	const stale = Object.keys(known).filter(move => (!only || only.has(move)) && !failing.has(move));
	for (const [move, diff] of fresh) console.log(`${move}: ${JSON.stringify(diff)}`);
	for (const move of stale) console.log(`${move}: listed in known-failures.json, but matches Showdown now`);
	console.log(`${checked.size} moves: ${checked.size - failing.size} match Showdown, ${failing.size - fresh.length} known failures, ${fresh.length} new, ${stale.length} stale`);
	process.exitCode = fresh.length || stale.length ? 1 : 0;
})();
