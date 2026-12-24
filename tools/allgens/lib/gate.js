#!/usr/bin/env node
// Runs the recorded scenarios on an engine. Needs Node and the engine, not Showdown.
//
//   node tools/allgens/lib/gate.js --engine <vgc> [--sets gen9,champions] [--match move:surf] [--jobs N] [--update --commit <sha>]
//   node tools/allgens/lib/gate.js --engine showdown    checks the recordings (this one does need Showdown)
//
// Each scenario stores a hash of what Showdown answered to every write. docs/accuracy/scenarios.json lists the ones that
// fail today, with the hash of the scenario file and the engine commit they were run on; the gate fails when any other one
// does, or when a listed one passes. --update rewrites that list. `allgens.js scenario ROW TARGET` shows a failure next to
// Showdown's text.
'use strict';
const { createHash } = require('crypto');
const fs = require('fs');
const os = require('os');
const path = require('path');
const zlib = require('zlib');
const { segmentHash } = require('./compare.js');
const { runEngine } = require('./engine.js');

const DIR = path.join(__dirname, '../scenarios');
const STATUS = path.join(__dirname, '../../../docs/accuracy/scenarios.json');

const EXT = '.jsonl.br';
const fileOf = set => path.join(DIR, `${set}${EXT}`);
/** { header, scenarios, sha } of a set's file; sha is of its text. */
function load(set) {
	const text = zlib.brotliDecompressSync(fs.readFileSync(fileOf(set))).toString();
	const [header, ...scenarios] = text.split('\n').filter(Boolean).map(JSON.parse);
	return { header, scenarios, sha: createHash('sha256').update(text).digest('hex').slice(0, 12) };
}
function store(set, header, scenarios) {
	const text = Buffer.from(`${[header, ...scenarios].map(l => JSON.stringify(l)).join('\n')}\n`);
	fs.mkdirSync(DIR, { recursive: true });
	fs.writeFileSync(fileOf(set), zlib.brotliCompressSync(text, { params: { [zlib.constants.BROTLI_PARAM_QUALITY]: 11, [zlib.constants.BROTLI_PARAM_LGWIN]: 24, [zlib.constants.BROTLI_PARAM_SIZE_HINT]: text.length } }));
}
const recorded = () => (fs.existsSync(DIR) ? fs.readdirSync(DIR).filter(f => f.endsWith(EXT)).map(f => f.replace(EXT, '')).sort() : []);
const status = () => (fs.existsSync(STATUS) ? JSON.parse(fs.readFileSync(STATUS, 'utf8')) : {});
/** What the last recorded run says about a set as it is now: { engine, failing: Set }, or null when it says nothing. */
function result(set, { scenarios, sha }, all = status()) {
	const st = all[set];
	if (!st || !st.engine || st.file !== sha || !scenarios.length || st.ran !== scenarios.length) return null;
	return { engine: st.engine, failing: new Set(st.failing === 'all' ? scenarios.map(s => s.t) : st.failing.split(' ').filter(Boolean)) };
}

/** The writes a scenario stands for. */
function writes(header, s) {
	return [
		`>start ${JSON.stringify({ formatid: header.formats[s.r], seed: `sodium,${s.s}` })}`,
		`>player p1 ${JSON.stringify({ name: 'Player 1', team: s.a })}`,
		`>player p2 ${JSON.stringify({ name: 'Player 2', team: s.b })}`,
		...s.c.split('\n').filter(Boolean).map(c => `>${c}`),
	];
}

/** null when the engine answers every write as Showdown did, else what went wrong first. */
async function check(header, s, command) {
	const w = writes(header, s);
	const { segments, failure } = await runEngine(w, command);
	for (let i = 0; i < w.length; i++) {
		if (failure && failure.write <= i && failure.kind !== 'crash') return failure.kind;
		if (segmentHash(segments[i] || []) !== s.h.slice(8 * i, 8 * i + 8)) return failure ? failure.kind : `write ${i}`;
	}
	return failure ? failure.kind : null;
}

/** Runs a set's scenarios: { ran, failing: { target: why } }. */
async function gate({ header, scenarios }, command, jobs) {
	const failing = {};
	let next = 0;
	let ran = 0;
	await Promise.all(Array.from({ length: jobs }, async () => {
		while (next < scenarios.length) {
			const s = scenarios[next++];
			const why = await check(header, s, command);
			ran++;
			if (why) failing[s.t] = why;
		}
	}));
	return { ran, failing };
}

async function main() {
	const arg = (name, fallback) => (process.argv.includes(`--${name}`) ? process.argv[process.argv.indexOf(`--${name}`) + 1] : fallback);
	const sets = arg('sets') ? arg('sets').split(',') : recorded();
	const [engine, match, commit] = [arg('engine', process.env.VGC_BIN), arg('match'), arg('commit', null)];
	const update = process.argv.includes('--update');
	if (!engine) throw new Error('--engine <vgc>');
	// `--engine showdown` runs them on Showdown itself, to check the recording.
	const command = engine === 'showdown' ? [process.execPath, path.join(__dirname, 'ps-stdio.js')] : [engine, 'sim'];
	fs.accessSync(command[0], fs.constants.X_OK);
	if (update && (match || !commit)) throw new Error('--update records whole sets, with the --commit the engine was built from');
	const known = status();
	let bad = 0;
	let total = 0;
	for (const set of sets) {
		const file = load(set);
		const some = match ? { ...file, scenarios: file.scenarios.filter(s => s.t.includes(match)) } : file;
		const { ran, failing } = await gate(some, command, +arg('jobs', Math.max(2, os.cpus().length - 6)));
		total += ran;
		const names = Object.keys(failing).sort();
		const before = result(set, file, known);
		const fresh = before ? names.filter(t => !before.failing.has(t)) : names;
		const fixed = before ? some.scenarios.map(s => s.t).filter(t => before.failing.has(t) && !failing[t]) : [];
		const say = (what, list) => (list.length ? `; ${what}: ${list.slice(0, 20).join(', ')}${list.length > 20 ? ` and ${list.length - 20} more` : ''}` : '');
		console.log(`${set}: ${ran - names.length}/${ran} pass${say(before ? 'newly failing' : 'failing', fresh)}${say('now passing', fixed)}`);
		const why = {};
		for (const w of Object.values(failing)) why[w.replace(/ \d+$/, '')] = (why[w.replace(/ \d+$/, '')] || 0) + 1;
		if (names.length) console.log(`  because: ${Object.entries(why).sort((a, b) => b[1] - a[1]).map(([w, n]) => `${w === 'write' ? 'another answer' : w} ${n}`).join(', ')}`);
		bad += fresh.length + fixed.length;
		known[set] = { engine: commit, file: file.sha, ran, date: new Date().toISOString().slice(0, 10), failing: names.length === ran ? 'all' : names.join(' ') };
	}
	if (!total) throw new Error('no scenario ran');
	if (update) fs.writeFileSync(STATUS, `{\n${Object.keys(known).sort().map(k => ` ${JSON.stringify(k)}: ${JSON.stringify(known[k])}`).join(',\n')}\n}\n`);
	else if (bad) {
		console.log('not as docs/accuracy/scenarios.json has it');
		process.exitCode = 1;
	}
}

module.exports = { check, DIR, fileOf, gate, load, recorded, result, store, writes };

if (require.main === module) {
	main().catch(e => {
		console.error(e.message);
		process.exitCode = 1;
	});
}
