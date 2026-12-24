#!/usr/bin/env node
// Builds tools/protocol/ps-suite/scenarios.jsonl: battles from Showdown's own test suite and
// extra.jsonl, with Showdown's output, for the conformance test ps_suite.rs.
//
// 1. Capture (once per Showdown build), from the Showdown checkout:
//      CORPUS_OUT=/tmp/raw.jsonl npx mocha --no-config --exit --ui bdd \
//        --require <repo>/tools/protocol/ps-suite-capture.cjs test/main.js 'test/sim/**/*.js'
// 2. Build. Keeps gen 9 doubles and Champions battles that Showdown itself reproduces from the
//    input log, and whose moves, abilities and items exist in Reg M-C or that are already in
//    the gate (Showdown retires abilities from the Champions data as regulations change):
//      PS_DIST=<ps>/dist/sim VGC_BIN=<vgc> node tools/protocol/ps-suite.js /tmp/raw.jsonl
//    A scenario the engine doesn't match yet goes to known-gaps.jsonl instead of the gate.
//    The output ends with the captured battles left out, and what they used.
'use strict';
const fs = require('fs');
const path = require('path');

const PS_DIST = process.env.PS_DIST;
if (!PS_DIST) throw new Error('set PS_DIST');
const { Dex, Teams } = require(path.join(PS_DIST, 'index.js'));
const { flat, runEngine, runShowdown } = require('./ps-run.js');
const OUT = path.join(__dirname, 'ps-suite');

const dex = Dex.forFormat(Dex.formats.get('gen9championsvgc2026regmc'));
const available = x => x && x.exists && !x.isNonstandard;

function formatFor(row) {
	if (!/^gen9(anythinggoes|championscustomgame|customgame|doublescustomgame|championsdoublescustomgame)/.test(row.format)) return null;
	const champions = row.format.includes('champions');
	const doubles = row.gameType === 'doubles';
	if (!['singles', 'doubles'].includes(row.gameType)) return null;
	return champions ? (doubles ? 'gen9championsdoublescustomgame' : 'gen9championscustomgame') :
		(doubles ? 'gen9doublescustomgame' : 'gen9customgame');
}

const OUTSIDE = 'uses something outside Reg M-C';

/** The abilities, items and moves in a battle that Reg M-C doesn't have. */
function outsideReg(log) {
	const outside = new Set();
	for (const line of log.filter(x => x.startsWith('>player '))) {
		for (const set of Teams.unpack(JSON.parse(line.slice(line.indexOf('{'))).team) || []) {
			if (set.ability && set.ability !== 'No Ability' && !available(dex.abilities.get(set.ability))) outside.add(set.ability);
			if (set.item && !available(dex.items.get(set.item))) outside.add(set.item);
			for (const move of set.moves || []) if (!available(dex.moves.get(move))) outside.add(dex.moves.get(move).name);
		}
	}
	return [...outside];
}

function fromCapture(row) {
	const format = formatFor(row);
	if (!format || row.gen !== 9) return null;
	const start = JSON.parse(row.input_log[0].slice('>start '.length));
	start.formatid = format;
	const rest = row.input_log.slice(1);
	const players = rest.filter(x => x.startsWith('>player '));
	if (players.length < 2) return null;
	const size = x => (JSON.parse(x.slice(x.indexOf('{'))).team.match(/\]/g) || []).length + 1;
	const order = n => Array.from({ length: n }, (_, i) => i + 1).join(n >= 10 ? ',' : '');
	return {
		game: row.test, format, input_log: [
			`>start ${JSON.stringify(start)}`, ...players,
			`>p1 team ${order(size(players[0]))}`, `>p2 team ${order(size(players[1]))}`,
			...rest.filter(x => !x.startsWith('>player ')),
		],
	};
}

function reproduces(scenario, capturedLog) {
	const body = lines => {
		const shown = lines.filter(l => l && l !== '|' && !l.startsWith('|t:|') && !l.startsWith('|debug|') && !l.startsWith('|split|'));
		const i = shown.indexOf('|start');
		return shown.slice(i < 0 ? 0 : i).map(l => l.replace(/\b\d+\/\d+\b/g, 'H')).filter((l, k, a) => l !== a[k - 1]);
	};
	return JSON.stringify(body(flat(runShowdown(scenario.input_log)).log)) === JSON.stringify(body(capturedLog));
}

(async () => {
	const rows = fs.readFileSync(process.argv[2], 'utf8').split('\n').filter(Boolean).map(JSON.parse);
	const seen = new Set();
	const gate = path.join(OUT, 'scenarios.jsonl');
	const kept = new Set(fs.existsSync(gate) ? fs.readFileSync(gate, 'utf8').split('\n').filter(Boolean).map(l => JSON.parse(l).game) : []);
	const scenarios = [];
	const skipped = {};
	const skip = (why, names) => {
		const s = skipped[why] || (skipped[why] = { count: 0, for: {} });
		s.count++;
		for (const name of names || []) s.for[name] = (s.for[name] || 0) + 1;
	};
	for (const row of rows) {
		const s = fromCapture(row);
		if (!s) { skip('format'); continue; }
		if (seen.has(s.game)) { skip('duplicate'); continue; }
		const outside = kept.has(s.game) ? [] : outsideReg(s.input_log);
		if (outside.length) { skip(OUTSIDE, outside); continue; }
		seen.add(s.game);
		let ok = false;
		try { ok = reproduces(s, row.log); } catch {}
		if (ok) scenarios.push(s); else skip('not replayable');
	}
	const extra = path.join(OUT, 'extra.jsonl');
	if (fs.existsSync(extra)) {
		for (const line of fs.readFileSync(extra, 'utf8').split('\n').filter(Boolean)) scenarios.push(JSON.parse(line));
	}
	const pass = [];
	const gaps = [];
	for (const s of scenarios) {
		const expected = flat(runShowdown(s.input_log));
		const got = flat(await runEngine(s.input_log));
		(JSON.stringify(expected) === JSON.stringify(got) ? pass : gaps).push({ ...s, expected });
	}
	// PS_SUITE_REPORT=<file>: each gap's first differing line, to group gaps by cause.
	if (process.env.PS_SUITE_REPORT) {
		const first = (a, b, kind) => {
			for (let i = 0; i < Math.max(a.length, b.length); i++) {
				if (a[i] !== b[i]) return { kind, i, ps: a[i] ?? null, vgc: b[i] ?? null, before: a.slice(Math.max(0, i - 4), i) };
			}
			return null;
		};
		const rows = [];
		for (const s of gaps) {
			const got = flat(await runEngine(s.input_log));
			const diff = first(s.expected.log, got.log, 'log') || first(s.expected.requests.p1, got.requests.p1, 'p1') ||
				first(s.expected.requests.p2, got.requests.p2, 'p2') || { kind: 'end', ps: JSON.stringify(s.expected.end), vgc: JSON.stringify(got.end) };
			rows.push({ game: s.game, format: s.format, input_log: s.input_log, ...diff });
		}
		fs.writeFileSync(process.env.PS_SUITE_REPORT, rows.map(x => JSON.stringify(x)).join('\n') + '\n');
	}
	fs.writeFileSync(path.join(OUT, 'scenarios.jsonl'), pass.map(x => JSON.stringify(x)).join('\n') + '\n');
	fs.writeFileSync(path.join(OUT, 'known-gaps.jsonl'), gaps.map(x => JSON.stringify({ game: x.game, format: x.format })).join('\n') + '\n');
	console.log(`${pass.length} scenarios in the gate, ${gaps.length} known gaps`);
	console.log(`${rows.length} battles captured; not in the gate:`);
	for (const [why, { count, for: names }] of Object.entries(skipped)) {
		console.log(`  ${count} ${why}`);
		const top = Object.entries(names).sort((a, b) => b[1] - a[1]);
		if (top.length) console.log(`    ${top.map(([name, n]) => `${name} ${n}`).join(', ')}`);
	}
	if (skipped[OUTSIDE]) console.log('  Standard gen 9 moves outside Reg M-C are checked by tools/protocol/ps-moves.js instead.');
})();
