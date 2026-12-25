#!/usr/bin/env node
// The recorded games that `cargo test -p vgc-engine-event --test gate` replays: a few per row, as Showdown played them.
//
//   node tools/event-core/gate.cjs --record [ROW,...] [--vgc target/debug/vgc]   picks games and writes tests/gate/*.txt
//        [--tries 24] [--keep 4] [--out DIR]                                   more games, e.g. for GATE_DIR (tests/allocations.rs)
//   node tools/event-core/gate.cjs --add NAME FILE                              adds a hand-made game (a write per line) to hand.txt
//        [--refused]                                                            one in which Showdown refuses a choice
//   node tools/event-core/gate.cjs --show 'KEY'                                  Showdown's output for a recorded game
//
// The teams come from the row's whole pool, less what still lacks a handler (ported.cjs), so most games reach the end.
//
// Until a row's handlers are all there, few of its games can be played to the end. Those are cut where the engine
// first stops or differs, so a file holds what works on the day it was made. It is a regression test and says nothing
// about the score. Record again as handlers land: the games get longer.
//
// A line is a hash of the output (FNV-1a, 32 bits; `|t:|` times are left out) and the write.
'use strict';
const path = require('path');
const fs = require('fs');
const LIB = path.join(__dirname, '../allgens/lib');
process.env.PS_DIR = process.env.PS_DIR || path.join(__dirname, '../../../ps-pin');
process.env.PS_DIST = path.join(process.env.PS_DIR, 'dist/sim');
const { gameOptions, playGame } = require(`${LIB}/play.js`);
const { loadPool } = require(`${LIB}/pool.js`);
const { loadRow } = require(`${LIB}/rows.js`);
const { prepare } = require(`${LIB}/team.js`);
const { runEngine } = require(`${LIB}/engine.js`);
process.argv.push('--all-mechanics');
const { filter } = require('./ported.cjs');
process.argv.pop();
const arg = process.argv.slice(2);
const val = (k, d) => (arg.includes(k) ? arg[arg.indexOf(k) + 1] : d);
const DIR = path.resolve(val('--out', path.join(__dirname, '../../crates/vgc-engine-event/tests/gate')));
const ROWS = [...[1, 2, 3, 4, 5, 6, 7, 8].flatMap(g => [`gen${g}singles`, ...(g > 2 ? [`gen${g}doubles`] : [])]), 'champnd', 'champnddraft'];
const [TRIES, KEEP] = [+val('--tries', 24), +val('--keep', 4)];

const text = messages => messages.join('\n\n').replace(/^\|t:\|\d+$/gm, '|t:|').replace(/\n+$/, '');
function fnv(s) {
	let h = 0x811c9dc5;
	for (const b of Buffer.from(s)) h = Math.imul(h ^ b, 0x01000193);
	return (h >>> 0).toString(16).padStart(8, '0');
}
const pools = new Map();
/** Showdown's answers to some writes, up to the end of the game. */
function answers(all) {
	const { BattleStream } = require(process.env.PS_DIST);
	const [writes, segments] = [[], []];
	const s = new BattleStream({ keepAlive: true });
	s.push = m => segments[segments.length - 1].push(m);
	for (const w of all) {
		writes.push(w);
		segments.push([]);
		s.write(w);
		if (segments[segments.length - 1].some(m => m.startsWith('end\n'))) break;
	}
	return { writes, segments };
}
/** A recorded game again, from its writes: the pool it came from grows. */
async function recorded(key) {
	const lines = fs.readFileSync(path.join(DIR, `${key.split('|')[0]}.txt`), 'utf8').split('\n');
	const at = lines.findIndex(l => l.startsWith(`# ${key} `));
	if (at < 0) throw new Error(`${key} is not recorded`);
	const writes = [];
	for (let i = at + 1; lines[i] && !lines[i].startsWith('# '); i++) writes.push(JSON.parse(lines[i].slice(9)));
	return answers(writes);
}
async function game(key) {
	const [row, kind, n] = key.split('|');
	const r = loadRow(row);
	const pool = pools.get(row) || prepare(r, kind === 'gate' && r.gen > 2 && row.startsWith('gen') ? filter(row).pool : loadPool(r));
	pools.set(row, pool);
	const g = playGame(r, pool, key, gameOptions(r, pool, { part: +n % 2 ? 'mechanics' : 'uniform' }));
	return g.crash ? null : g;
}

(async () => {
	if (arg.includes('--show')) {
		const g = await recorded(val('--show'));
		g.segments.forEach((s, i) => console.log(`---- write ${i}: ${g.writes[i]}\n${text(s)}`));
		return;
	}
	if (arg.includes('--add')) {
		const [name, file] = arg.slice(arg.indexOf('--add') + 1);
		const { writes, segments } = answers(fs.readFileSync(file, 'utf8').split('\n').filter(Boolean));
		const bad = segments.flat().find(m => m.includes('|error|'));
		if (bad && !arg.includes('--refused')) throw new Error(bad);
		fs.appendFileSync(path.join(DIR, 'hand.txt'), `# hand|${name} ${writes.length}/${writes.length}\n${writes.map((w, i) => `${fnv(text(segments[i]))} ${JSON.stringify(w)}\n`).join('')}`);
		return;
	}
	if (!arg.includes('--record')) throw new Error('--record, --add or --show');
	const vgc = [path.resolve(val('--vgc', 'target/debug/vgc')), 'sim'];
	const only = val('--record');
	fs.mkdirSync(DIR, { recursive: true });
	for (const row of only && !only.startsWith('--') ? only.split(',') : ROWS) {
		const found = [];
		await Promise.all(Array.from({ length: 6 }, async (_, k) => {
			for (let n = k; n < TRIES; n += 6) {
				const key = `${row}|gate|${n}`;
				const g = await game(key);
				if (!g) continue;
				const e = await runEngine(g.writes, vgc);
				// The runner can credit an answer to the write before or after, so the messages are compared in order.
				const flat = l => l.flatMap((ms, w) => (ms || []).map(m => [text([m]), w]));
				const [ps, us] = [flat(g.segments), flat(e.segments)];
				let i = 0;
				while (i < ps.length && i < us.length && ps[i][0] === us[i][0]) i++;
				const upTo = i < ps.length ? ps[i][1] : g.writes.length;
				found.push({ key, n, upTo, g });
			}
		}));
		found.sort((a, b) => b.upTo - a.upTo || a.n - b.n);
		const keep = found.slice(0, KEEP);
		const out = keep.map(({ key, g, upTo }) => `# ${key} ${upTo}/${g.writes.length}\n${g.writes.slice(0, upTo).map((w, i) => `${fnv(text(g.segments[i]))} ${JSON.stringify(w)}\n`).join('')}`);
		fs.writeFileSync(path.join(DIR, `${row}.txt`), out.join(''));
		console.log(`${row}: ${keep.map(f => `${f.key} ${f.upTo}/${f.g.writes.length}`).join(', ')}`);
	}
	process.exit(0);
})().catch(e => { console.error(e); process.exit(1); });
