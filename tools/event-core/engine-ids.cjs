#!/usr/bin/env node
// Ids that Showdown's engine code names itself ('blunderpolicy' in hitStepAccuracy): no handler, so --todo can't see them.
// Lists those of gens 1-8 and Champions that the event core never names; exits 1 if there are any not explained below.
//   node tools/event-core/engine-ids.cjs [--all]        --all also lists the explained ones
//   node tools/event-core/engine-ids.cjs --write        writes every id to crates/vgc-engine-event/tests/engine-ids.txt,
//                                                       which `cargo test` checks without Showdown
'use strict';
const fs = require('fs');
const path = require('path');
const ROOT = path.join(__dirname, '../..');
const PS = process.env.PS_DIR || path.join(ROOT, '../ps-pin');
const { Dex } = require(path.join(PS, 'dist/sim'));

/** Looked at by hand: why the core does without them. */
const FINE = {
	detect: 'isProtected(), which only a gen 9 random-battle mod calls',
	parentalbond: 'ActiveMove.parental_bond',
};
const read = d => fs.readdirSync(d, { withFileTypes: true }).flatMap(e => (e.isDirectory() ? read(path.join(d, e.name)) : e.name.endsWith('.rs') && e.name !== 'ids.rs' ? [fs.readFileSync(path.join(d, e.name), 'utf8')] : []));
const rust = read(path.join(ROOT, 'crates/vgc-engine-event/src')).join('\n');
const named = new Set([...rust.matchAll(/\b(?:mv|it|ab|cn|ru)::([A-Z0-9_]+)\b/g)].map(m => m[1].toLowerCase().replace(/^_/, '')));
const words = new Set([...rust.matchAll(/"([^"\n]*)"/g)].map(m => m[1].toLowerCase().replace(/[^a-z0-9]/g, '')));

const SIM = ['battle', 'battle-actions', 'battle-queue', 'field', 'pokemon', 'side'].map(f => `sim/${f}.ts`);
const files = [...SIM, ...[1, 2, 3, 4].map(g => `data/mods/gen${g}/scripts.ts`), 'data/mods/champions/scripts.ts'];
const gens = [...[1, 2, 3, 4, 5, 6, 7, 8].map(g => Dex.mod(`gen${g}`)), Dex.mod('champions')];
const all = new Map(); // id -> [kind, places]
for (const f of files) {
	fs.readFileSync(path.join(PS, f), 'utf8').split('\n').forEach((l, i) => {
		const code = l.replace(/^\s*(\/\/|\*).*/, '').replace(/\s\/\/ .*/, '');
		for (const [, a, b] of code.matchAll(/'([a-z0-9]+)'|volatiles\.([a-z]+)/g)) {
			const id = a || b;
			const mine = /gen(\d)/.exec(f);
			const kind = ['moves', 'items', 'abilities', 'conditions'].find(k => gens.some(d => (!mine || d.gen <= +mine[1]) && Object.prototype.hasOwnProperty.call(d.data[k === 'moves' ? 'Moves' : k === 'items' ? 'Items' : k === 'abilities' ? 'Abilities' : 'Conditions'], id) && !['Future', 'CAP', 'LGPE'].includes(d[k].get(id).isNonstandard) && (d[k].get(id).gen || 0) <= d.gen));
			if (kind) all.set(id, [...(all.get(id) || [kind]), `${f}:${i + 1}`]);
		}
	});
}
if (process.argv.includes('--write')) {
	const l = [...all].filter(([id]) => !FINE[id]).sort(([a], [b]) => (a < b ? -1 : 1)).map(([id, [kind, at]]) => `${id} ${kind} ${at}`);
	fs.writeFileSync(path.join(ROOT, 'crates/vgc-engine-event/tests/engine-ids.txt'), `# Ids Showdown's engine code names, their kind and first place. Written by tools/event-core/engine-ids.cjs --write.\n${l.join('\n')}\n`);
}
const missing = [...all].filter(([id]) => !named.has(id) && !words.has(id));
let bad = 0;
for (const [id, [kind, ...at]] of missing) {
	if (!FINE[id]) bad++;
	if (!FINE[id] || process.argv.includes('--all')) console.log(`${id} (${kind}) ${at.join(' ')}${FINE[id] ? `  fine: ${FINE[id]}` : ''}`);
}
console.log(`${bad} ids of Showdown's engine code are not in the event core`);
process.exit(bad ? 1 : 0);
