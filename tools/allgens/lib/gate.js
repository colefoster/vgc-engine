#!/usr/bin/env node
// Runs the recorded scenarios on an engine. Needs Node and the engine, not Showdown.
//
//   node tools/allgens/lib/gate.js --engine <vgc> [--sets gen9,champions] [--match move:surf] [--jobs N] [--update]
//   node tools/allgens/lib/gate.js --engine showdown    checks the recordings (this one does need Showdown)
//
// Each scenario stores a hash of what Showdown answered to every write. docs/accuracy/scenarios.json has a record for
// each set and engine commit: the ones that failed, with the hash of the scenario file. The gate fails when any other one
// than in the newest record does, or when one of those passes. --update writes this engine's record and leaves those of
// other engines, which rows with finals on them need; the commit comes from the engine.json that `build` put next
// to the binary, and Showdown's own answers are never recorded. `allgens.js scenario ROW TARGET` shows a failure next to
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
const RESULTS = path.join(__dirname, '../../../docs/accuracy/scenarios.json');
// A throwaway ledger has results of its own.
const STATUS = process.env.ALLGENS_LEDGER ? path.join(path.dirname(path.resolve(process.env.ALLGENS_LEDGER)), 'docs/scenarios.json') : RESULTS;

const EXT = '.jsonl.br';
const fileOf = set => path.join(DIR, `${set}${EXT}`);
// While scenarios are being recorded, this process and those it starts read and write a draft beside the set.
const draftOf = set => `${fileOf(set)}.draft`;
const drafting = () => process.env.ALLGENS_DRAFT === '1';
/** { header, scenarios, sha } of a set's file; sha is of its text. */
function load(set) {
	const text = zlib.brotliDecompressSync(fs.readFileSync(drafting() && fs.existsSync(draftOf(set)) ? draftOf(set) : fileOf(set))).toString();
	const [header, ...scenarios] = text.split('\n').filter(Boolean).map(JSON.parse);
	return { header, scenarios, sha: createHash('sha256').update(text).digest('hex').slice(0, 12) };
}
function store(set, header, scenarios) {
	const text = Buffer.from(`${[header, ...scenarios].map(l => JSON.stringify(l)).join('\n')}\n`);
	fs.mkdirSync(DIR, { recursive: true });
	fs.writeFileSync(drafting() ? draftOf(set) : fileOf(set), zlib.brotliCompressSync(text, { params: { [zlib.constants.BROTLI_PARAM_QUALITY]: 11, [zlib.constants.BROTLI_PARAM_LGWIN]: 24, [zlib.constants.BROTLI_PARAM_SIZE_HINT]: text.length } }));
}
const recorded = () => (fs.existsSync(DIR) ? [...new Set(fs.readdirSync(DIR).map(f => (drafting() ? f.replace(/\.draft$/, '') : f)).filter(f => f.endsWith(EXT)).map(f => f.replace(EXT, '')))].sort() : []);
const status = () => {
	const file = [STATUS, RESULTS].find(f => fs.existsSync(f));
	return file ? JSON.parse(fs.readFileSync(file, 'utf8')) : {};
};
/** A set's records, oldest first. A file from before there was one for each engine has just the last. */
const recordsOf = (set, all) => [all[set] || []].flat().sort((a, b) => (a.date < b.date ? -1 : a.date > b.date ? 1 : 0));
/** The recorded runs of a set as it is now, oldest first: [{ engine, failing: Set }]. A run on other scenarios says nothing. */
const results = (set, { scenarios, sha }, all = status()) => recordsOf(set, all)
	.filter(st => st.engine && st.file === sha && scenarios.length && st.ran === scenarios.length)
	.map(st => ({ engine: st.engine, failing: new Set(st.failing === 'all' ? scenarios.map(s => s.t) : st.failing.split(' ').filter(Boolean)) }));
/** The run on an engine, or without one the newest; null when there is none. */
const result = (set, file, all, engine) => results(set, file, all).filter(r => !engine || r.engine === engine).at(-1) || null;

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

/** The commit that a binary was built from, as `build` recorded it. */
function builtFrom(engine) {
	if (engine === 'showdown') throw new Error("Showdown's own answers are not a result of any engine: they can't be recorded");
	const file = path.join(path.dirname(engine), 'engine.json');
	if (!fs.existsSync(file)) throw new Error(`no engine.json next to ${engine}: only an engine made by \`allgens.js build\` can be recorded`);
	const info = JSON.parse(fs.readFileSync(file, 'utf8'));
	if (!info.from || createHash('sha256').update(fs.readFileSync(engine)).digest('hex') !== info.sha256) throw new Error(`${engine} is not the binary its engine.json describes`);
	return info.commit + (info.dirty ? '-dirty' : '');
}

async function main() {
	const arg = (name, fallback) => (process.argv.includes(`--${name}`) ? process.argv[process.argv.indexOf(`--${name}`) + 1] : fallback);
	const sets = arg('sets') ? arg('sets').split(',') : recorded();
	const [given, match] = [arg('engine', process.env.VGC_BIN), arg('match')];
	const update = process.argv.includes('--update');
	if (!given) throw new Error('--engine <vgc>');
	// A bare name would be looked up on PATH.
	const engine = given === 'showdown' ? given : path.resolve(given);
	// `--engine showdown` runs them on Showdown itself, to check the recording.
	const command = engine === 'showdown' ? [process.execPath, path.join(__dirname, 'ps-stdio.js')] : [engine, 'sim'];
	fs.accessSync(command[0], fs.constants.X_OK);
	if (process.argv.includes('--commit')) throw new Error('--commit is gone: the commit is the one in the engine.json next to the binary');
	if (update && match) throw new Error('--update records whole sets');
	const commit = update ? builtFrom(engine) : null;
	const beside = path.join(path.dirname(engine), 'engine.json');
	const info = engine !== 'showdown' && fs.existsSync(beside) ? JSON.parse(fs.readFileSync(beside, 'utf8')) : {};
	const on = engine === 'showdown' ? 'on Showdown itself' : info.commit ? `on engine ${info.commit.slice(0, 12)}${info.dirty ? '-dirty' : ''}` : 'on an engine without engine.json';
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
		console.log(`${set}: ${ran - names.length}/${ran} pass ${on}${say(before ? 'newly failing' : 'failing', fresh)}${say('now passing', fixed)}`);
		const why = {};
		for (const w of Object.values(failing)) why[w.replace(/ \d+$/, '')] = (why[w.replace(/ \d+$/, '')] || 0) + 1;
		if (names.length) console.log(`  because: ${Object.entries(why).sort((a, b) => b[1] - a[1]).map(([w, n]) => `${w === 'write' ? 'another answer' : w} ${n}`).join(', ')}`);
		bad += fresh.length + fixed.length;
		known[set] = [...recordsOf(set, known).filter(r => r.engine !== commit), { engine: commit, file: file.sha, ran, date: new Date().toISOString(), failing: names.length === ran ? 'all' : names.join(' ') }];
	}
	if (!total) throw new Error('no scenario ran');
	if (update) fs.mkdirSync(path.dirname(STATUS), { recursive: true });
	if (update) fs.writeFileSync(STATUS, `{\n${Object.keys(known).sort().map(k => ` ${JSON.stringify(k)}: [\n${recordsOf(k, known).map(r => `  ${JSON.stringify(r)}`).join(',\n')}\n ]`).join(',\n')}\n}\n`);
	else if (bad) {
		console.log('not as docs/accuracy/scenarios.json has it');
		process.exitCode = 1;
	}
}

module.exports = { check, DIR, draftOf, fileOf, gate, load, recorded, result, results, store, writes };

if (require.main === module) {
	main().catch(e => {
		console.error(e.message);
		process.exitCode = 1;
	});
}
