#!/usr/bin/env node
// Adds scenarios to ps-suite/extra.jsonl and the gate (scenarios.jsonl) without a fresh capture of Showdown's own tests.
//
//   PS_DIST=<ps>/dist/sim VGC_BIN=<vgc> [VGC_OLD=<vgc before the fix>] node tools/protocol/ps-suite-add.js FILE.js
//
// FILE.js exports a list of { name, format, p1, p2, turns, seeds }:
//   p1, p2  'Species @ Item | Ability | move,move | L50 F shiny tera:Fire 252hp', the last part optional, one per Pokemon
//   turns   'p1 choice / p2 choice'; one side may be left empty. Everyone leads in order unless the first is a team choice
//   seeds   how many seeds to try (default 40); up to `keep` (default 1) are added
// With VGC_OLD only a seed on which that build differs is added. Every added seed must match on VGC_BIN.
'use strict';
const fs = require('fs');
const path = require('path');
const { Teams } = require(path.join(process.env.PS_DIST, 'index.js'));
const { flat, runEngine, runShowdown } = require('./ps-run.js');

const OUT = path.join(__dirname, 'ps-suite');
const EVS = ['hp', 'atk', 'def', 'spa', 'spd', 'spe'];

function set(text) {
	const [who, ability, moves, rest = ''] = text.split('|').map(s => s.trim());
	const [species, item = ''] = who.split('@').map(s => s.trim());
	const s = { name: '', species, item, ability, moves: moves.split(',').map(m => m.trim()), nature: '', evs: {}, ivs: {}, level: 50 };
	for (const word of rest.split(/\s+/).filter(Boolean)) {
		const ev = /^(\d+)(hp|atk|def|spa|spd|spe)$/.exec(word);
		if (ev) s.evs[ev[2]] = +ev[1];
		else if (/^L\d+$/.test(word)) s.level = +word.slice(1);
		else if (/^[MFN]$/.test(word)) s.gender = word;
		else if (word === 'shiny') s.shiny = true;
		else if (word.startsWith('tera:')) s.teraType = word.slice(5);
		else if (word.startsWith('name:')) s.name = word.slice(5);
		else throw new Error(`${word}? in ${text}`);
	}
	for (const k of EVS) s.evs[k] ??= 0;
	return s;
}

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const engine = async (bin, log) => {
	const { spawnSync } = require('child_process');
	if (bin === process.env.VGC_BIN) return flat(await runEngine(log));
	const code = `require(${JSON.stringify(path.join(__dirname, 'ps-run.js'))}).runEngine(${JSON.stringify(log)}).then(m => console.log(JSON.stringify(m)))`;
	return flat(JSON.parse(spawnSync(process.execPath, ['-e', code], { env: { ...process.env, VGC_BIN: bin }, maxBuffer: 1 << 28 }).stdout));
};

(async () => {
	const added = [];
	const known = new Set(fs.readFileSync(path.join(OUT, 'scenarios.jsonl'), 'utf8').split('\n').filter(Boolean).map(l => JSON.parse(l).game));
	for (const x of require(path.resolve(process.argv[2]))) {
		let kept = 0;
		let differed = 0;
		let shown;
		for (let seed = 1; seed <= (x.seeds || 40) && kept < (x.keep || 1); seed++) {
			const turns = x.turns.slice();
			const order = p => `team ${p.map((_, i) => i + 1).join(', ')}`;
			if (!turns[0].startsWith('team')) turns.unshift(`${order(x.p1)} / ${order(x.p2)}`);
			const log = [
				`>start ${JSON.stringify({ formatid: x.format, seed: [seed, 2, 3, 4] })}`,
				...['p1', 'p2'].map((p, i) => `>player ${p} ${JSON.stringify({ name: 'AB'[i], team: Teams.pack(x[p].map(set)) })}`),
				...turns.flatMap(t => t.split(' / ').map((c, i) => c.trim() && `>p${i + 1} ${c.trim()}`).filter(Boolean)),
			];
			const messages = runShowdown(log);
			const bad = messages.find(m => /\|error\|/.test(m));
			if (bad && !x.errors) throw new Error(`${x.name}: ${bad}`);
			const expected = flat(messages);
			shown ||= expected.log;
			if (process.env.VGC_OLD && same(expected, await engine(process.env.VGC_OLD, log))) continue;
			differed++;
			const got = await engine(process.env.VGC_BIN, log);
			if (!same(expected, got)) {
				const at = expected.log.findIndex((l, i) => l !== got.log[i]);
				console.log(`STILL DIFFERS ${x.name} s${seed}\n  ${expected.log.slice(Math.max(0, at - 3), at).join('\n  ')}\n  showdown ${expected.log[at]}\n  engine   ${got.log[at]}`);
				continue;
			}
			const game = `X ${x.name} s${seed}`;
			if (known.has(game)) { kept++; continue; }
			added.push({ game, format: x.format, input_log: log, expected });
			kept++;
		}
		console.log(`${kept ? 'added' : 'NOT ADDED'}  ${x.name} (${differed} seeds differed)`);
		if (!kept || process.env.SHOW) console.log(`    ${shown.slice(shown.indexOf('|start')).join('\n    ')}`);
	}
	fs.appendFileSync(path.join(OUT, 'scenarios.jsonl'), added.map(s => `${JSON.stringify(s)}\n`).join(''));
	fs.appendFileSync(path.join(OUT, 'extra.jsonl'), added.map(({ expected, ...s }) => `${JSON.stringify(s)}\n`).join(''));
})();
