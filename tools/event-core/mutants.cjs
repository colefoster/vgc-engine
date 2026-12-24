#!/usr/bin/env node
// Plants thousands of one-place bugs in the core, all in one build, and finds the ones that no recorded game notices.
//
//   node tools/event-core/mutants.cjs stage                 writes .cache/mut: a copy of the crates with every mutant behind a switch
//                                                           (places that do not compile are left out), and list.tsv naming them
//   node tools/event-core/mutants.cjs games OUT ROWS|FILE.. the recorded games (gate files and scenarios) of those rows as the
//                                                           runner reads them, with Showdown's answers played again
//   node tools/event-core/mutants.cjs random OUT ROW N [FROM]
//                                                           N new games of a row that lean on every mechanic, in the same form: what
//                                                           to try on the survivors
//   node tools/event-core/mutants.cjs keep GAMES RESULTS..  the fewest of those games that catch all that they caught, as a gate file
//                                                           on stdout
//   node tools/event-core/mutants.cjs report RESULTS..      catch rate and the survivors
//
// The runner is mutants/runner.rs: it first plays every game without a bug, which shows the mutants each game reaches, then
// each mutant on those games until one differs from Showdown.
'use strict';
const { spawnSync } = require('child_process');
const fs = require('fs');
const path = require('path');
const REPO = path.join(__dirname, '../..');
const STAGE = path.join(REPO, '.cache/mut');
const CRATE = 'crates/vgc-engine-event';
const run = (c, a, o) => {
	const r = spawnSync(c, a, { encoding: 'utf8', maxBuffer: 1 << 30, ...o });
	if (r.error) throw r.error;
	return r;
};

function stage() {
	fs.mkdirSync(STAGE, { recursive: true });
	run('rsync', ['-a', '--delete', '--exclude', 'target', `${REPO}/crates`, `${REPO}/Cargo.toml`, `${REPO}/Cargo.lock`, `${REPO}/data`, `${STAGE}/`]);
	const at = f => path.join(STAGE, CRATE, f);
	fs.copyFileSync(path.join(__dirname, 'mutants/mutant.rs'), at('src/mutant.rs'));
	fs.appendFileSync(at('src/lib.rs'), 'pub mod mutant;\n');
	fs.mkdirSync(at('examples'), { recursive: true });
	fs.copyFileSync(path.join(__dirname, 'mutants/runner.rs'), at('examples/mutants.rs'));
	run('cargo', ['build', '-q', '--release'], { cwd: path.join(__dirname, 'mutants'), stdio: 'inherit' });
	const skip = new Set();
	const list = path.join(STAGE, 'list.tsv');
	for (let round = 0; round < 40; round++) {
		fs.writeFileSync(path.join(STAGE, 'skip'), [...skip].join('\n'));
		const m = run(path.join(__dirname, 'mutants/target/release/mutants'), [path.join(REPO, CRATE, 'src'), at('src'), list, path.join(STAGE, 'skip')]);
		if (m.status) throw new Error(m.stderr);
		const r = run('cargo', ['check', '-p', 'vgc-engine-event', '--message-format', 'json'], { cwd: STAGE });
		const bad = new Set();
		const of = {};
		for (const l of fs.readFileSync(list, 'utf8').split('\n').filter(Boolean)) {
			const [id, file, line, op] = l.split('\t');
			of[id] = `${file}:${line}:${op}`;
		}
		const other = [];
		for (const l of r.stdout.split('\n')) {
			if (!l.startsWith('{')) continue;
			const d = JSON.parse(l);
			if (d.reason !== 'compiler-message' || d.message.level !== 'error') continue;
			// The switch that a span starts with; else the last one before the error on its line.
			const ids = new Set();
			const rows = d.message.spans.map(s => [s, fs.existsSync(path.join(STAGE, s.file_name)) ? fs.readFileSync(path.join(STAGE, s.file_name), 'utf8').split('\n')[s.line_start - 1] : '']);
			for (const [s, row] of rows) {
				const m = /^[!( ]*crate::mutant::\w+\((\d+)/.exec([...row].slice(s.column_start - 1).join(''));
				if (m) ids.add(m[1]);
			}
			if (!ids.size) {
				for (const [s, row] of rows.filter(x => x[0].is_primary)) {
					const m = [...[...row].slice(0, s.column_end).join('').matchAll(/mutant::\w+\((\d+)/g)].at(-1);
					if (m) ids.add(m[1]);
				}
			}
			if (!ids.size) other.push(d.message.rendered);
			for (const i of ids) bad.add(of[i]);
		}
		const before = skip.size;
		for (const b of bad) skip.add(b);
		console.log(`round ${round}: ${m.stdout.trim()}, ${bad.size} places do not compile`);
		if (!r.status) return;
		if (skip.size === before) throw new Error(other.slice(0, 3).join('\n') || r.stderr.slice(-2000));
	}
	throw new Error('it still does not compile');
}

function fnv(s) {
	let h = 0x811c9dc5;
	for (const b of Buffer.from(s)) h = Math.imul(h ^ b, 0x01000193);
	return (h >>> 0).toString(16).padStart(8, '0');
}
const text = messages => messages.join('\n\n').replace(/^\|t:\|\d+$/gm, '|t:|').replace(/\n+$/, '');
/** A runner line: the writes with Showdown's answers. */
function answered(key, row, writes) {
	const { BattleStream } = require(path.join(process.env.PS_DIR || path.join(REPO, '../ps-pin'), 'dist/sim'));
	const s = new BattleStream({ keepAlive: true });
	let messages = [];
	s.push = m => messages.push(m);
	const hashes = writes.map(w => {
		messages = [];
		s.write(w);
		return fnv(text(messages));
	});
	if (s.battle) s.battle.destroy();
	return `${key}\t${row}\t${hashes.join(',')}\t${JSON.stringify(writes)}\n`;
}
function games(out, sources) {
	const { readGate } = require('../allgens/lib/replays.js');
	const { load, writes } = require('../allgens/lib/gate.js');
	const lines = [];
	for (const s of sources) {
		if (fs.existsSync(s)) {
			const names = [...fs.readFileSync(s, 'utf8').matchAll(/^# (.*) \d+\/\d+$/gm)].map(m => m[1]);
			readGate(s).forEach((w, i) => lines.push(answered(names[i], path.basename(s, '.txt'), w)));
		} else {
			const set = load(s);
			for (const x of set.scenarios) lines.push(answered(`${s}:${x.r}:${x.t}`, x.r, writes(set.header, x)));
		}
	}
	fs.writeFileSync(out, lines.join(''));
	console.log(`${lines.length} games in ${out}`);
}

function random(out, rowId, count, from) {
	const { playGame } = require('../allgens/lib/play.js');
	const { loadPool } = require('../allgens/lib/pool.js');
	const { loadRow } = require('../allgens/lib/rows.js');
	const { prepare } = require('../allgens/lib/team.js');
	const row = loadRow(rowId);
	const pool = prepare(row, loadPool(row));
	const fd = fs.openSync(out, 'w');
	let crashed = 0;
	for (let n = from; n < from + count; n++) {
		const key = `mutants|${rowId}|${n}`;
		const least = Math.max(row.rules.minTeamSize || 1, row.rules.pickedTeamSize || 1, row.doubles ? 3 : 1);
		const size = Math.min(row.rules.maxTeamSize || 6, least + n % 3);
		const rates = { mega: 0.5, ultra: 0.8, zmove: 0.4, dynamax: 0.4, switch: n % 2 ? 0.08 : 0.2 };
		const g = playGame(row, pool, key, { size, rates, plain: true, stop: b => b.turn > 40 });
		if (g.crash) { crashed++; continue; }
		fs.writeSync(fd, `${key}\t${rowId}\t${g.segments.map(m => fnv(text(m))).join(',')}\t${JSON.stringify(g.writes)}\n`);
	}
	fs.closeSync(fd);
	console.log(`${rowId}: ${count - crashed} games, Showdown crashed in ${crashed}`);
}
/** The runner stops at the first game that catches a mutant, so its answers already name one game each. */
function keep(file, files) {
	const need = new Set([...results(files).values()].filter(x => x.what === 'caught').map(x => x.by));
	for (const l of fs.readFileSync(file, 'utf8').split('\n').filter(Boolean)) {
		const [key, , hashes, writes] = l.split('\t');
		if (!need.has(key)) continue;
		const w = JSON.parse(writes);
		const h = hashes.split(',');
		process.stdout.write(`# ${key} ${w.length}/${w.length}\n${w.map((x, i) => `${h[i]} ${JSON.stringify(x)}\n`).join('')}`);
	}
}

function results(files) {
	const list = new Map(fs.readFileSync(path.join(STAGE, 'list.tsv'), 'utf8').split('\n').filter(Boolean).map(l => [l.split('\t')[0], l.split('\t').slice(1)]));
	const best = new Map();
	const order = { caught: 3, timeout: 2, survived: 1, unreached: 0 };
	for (const f of files) {
		for (const l of fs.readFileSync(f, 'utf8').split('\n').filter(Boolean)) {
			const [id, what, n, by] = l.split('\t');
			if (!best.has(id) || order[what] > order[best.get(id).what]) best.set(id, { id, what, n: +n, by, place: list.get(id) });
		}
	}
	return best;
}
function report(files) {
	const all = [...results(files).values()];
	const count = w => all.filter(x => x.what === w).length;
	const reached = all.length - count('unreached');
	console.log(`${all.length} mutants, ${reached} reached: ${count('caught') + count('timeout')} caught (${(100 * (count('caught') + count('timeout')) / reached).toFixed(1)}%), ${count('survived')} survived; ${count('unreached')} never reached`);
	return all;
}

module.exports = { answered, fnv, results, text, STAGE };
if (require.main === module) {
	const [cmd, ...a] = process.argv.slice(2);
	if (cmd === 'stage') stage();
	else if (cmd === 'games') games(a[0], a.slice(1));
	else if (cmd === 'random') random(a[0], a[1], +a[2], +(a[3] || 0));
	else if (cmd === 'keep') keep(a[0], a.slice(1));
	else if (cmd === 'report') report(a);
	else throw new Error('stage, games, random, keep or report');
}
