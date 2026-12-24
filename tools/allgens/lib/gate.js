#!/usr/bin/env node
// Runs the recorded scenarios on an engine. Needs Node and the engine, not Showdown.
//
//   node tools/allgens/lib/gate.js --engine <vgc> [--rows gen9singles,regmd] [--jobs N] [--update --commit <sha>]
//
// Each scenario stores a hash of what Showdown answered to every write. docs/accuracy/scenarios.json lists the ones that
// fail today; the gate fails when any other one does, or when a listed one passes. --update rewrites that list.
// `allgens.js scenario ROW TARGET` shows a failure next to Showdown's text.
'use strict';
const fs = require('fs');
const os = require('os');
const path = require('path');
const zlib = require('zlib');
const { segmentHash } = require('./compare.js');
const { runEngine } = require('./engine.js');

const DIR = path.join(__dirname, '../scenarios');
const STATUS = path.join(__dirname, '../../../docs/accuracy/scenarios.json');

/** { header, scenarios } of a row's file. */
function load(row) {
	const [header, ...scenarios] = zlib.gunzipSync(fs.readFileSync(path.join(DIR, `${row}.jsonl.gz`))).toString().split('\n').filter(Boolean).map(JSON.parse);
	return { header, scenarios };
}
const recorded = () => (fs.existsSync(DIR) ? fs.readdirSync(DIR).filter(f => f.endsWith('.jsonl.gz')).map(f => f.replace('.jsonl.gz', '')) : []);
const status = () => (fs.existsSync(STATUS) ? JSON.parse(fs.readFileSync(STATUS, 'utf8')) : {});

/** The writes a scenario stands for. */
function writes(header, s) {
	return [
		`>start ${JSON.stringify({ formatid: header.format, seed: `sodium,${s.s}` })}`,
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

async function gate(rows, command, jobs) {
	const out = {};
	for (const row of rows) {
		const { header, scenarios } = load(row);
		const failing = [];
		let next = 0;
		await Promise.all(Array.from({ length: jobs }, async () => {
			while (next < scenarios.length) {
				const s = scenarios[next++];
				const why = await check(header, s, command);
				if (why) failing.push(s.t);
			}
		}));
		out[row] = { total: scenarios.length, failing: failing.length === scenarios.length ? 'all' : failing.sort() };
	}
	return out;
}

module.exports = { check, DIR, gate, load, recorded, status, STATUS, writes };

if (require.main === module) {
	const arg = (name, fallback) => (process.argv.includes(`--${name}`) ? process.argv[process.argv.indexOf(`--${name}`) + 1] : fallback);
	const rows = arg('rows') ? arg('rows').split(',') : recorded();
	const engine = arg('engine', process.env.VGC_BIN);
	if (!engine) throw new Error('--engine <vgc>');
	gate(rows, [engine, 'sim'], +arg('jobs', Math.max(2, os.cpus().length - 6))).then(results => {
		const known = status();
		let bad = 0;
		for (const [row, r] of Object.entries(results)) {
			const all = r.failing === 'all' ? load(row).scenarios.map(s => s.t) : r.failing;
			const before = known[row] ? (known[row].failing === 'all' ? null : new Set(known[row].failing)) : new Set();
			const fresh = before ? all.filter(t => !before.has(t)) : [];
			const fixed = before ? [...before].filter(t => !all.includes(t)) : r.failing === 'all' ? [] : ['(some)'];
			console.log(`${row}: ${r.total - all.length}/${r.total} pass${fresh.length ? `, newly failing: ${fresh.slice(0, 20).join(', ')}${fresh.length > 20 ? ' ...' : ''}` : ''}${fixed.length ? `, now passing: ${fixed.slice(0, 20).join(', ')}` : ''}`);
			bad += fresh.length + fixed.length;
			known[row] = { engine: arg('commit', null), date: new Date().toISOString().slice(0, 10), ...r };
		}
		if (process.argv.includes('--update')) fs.writeFileSync(STATUS, `${JSON.stringify(known, null, 1)}\n`);
		else if (bad) {
			console.log('run with --update to record this');
			process.exitCode = 1;
		}
	});
}
