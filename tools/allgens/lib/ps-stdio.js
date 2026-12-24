// Showdown behind the engine's own interface (`simulate-battle`), for the self-check: what the comparer sees when an
// engine is exactly right, or wrong in a known way. ALLGENS_FAULT=line|request|truncate|inputlog|order|late|split|
// crash|hang|refuse breaks it.
'use strict';
const { BattleStream } = require('./ps.js');

const fault = process.env.ALLGENS_FAULT || '';
const stream = new BattleStream({ keepAlive: true });
let damage = 0;
let writes = 0;
let ended = false;
let broken = null;
let held = null;
if (fault === 'refuse') {
	console.error('error: Unidentified format');
	process.exit(1);
}
stream.push = m => {
	if (ended) return;
	if (fault === 'line' && m.startsWith('update\n')) {
		// One HP off in the third |-damage| line.
		m = m.replace(/\|-damage\|([^|]*)\|(\d+)\//g, (all, who, hp) => (++damage === 3 ? `|-damage|${who}|${+hp + 1}/` : all));
	}
	if (fault === 'request' && writes > 8 && m.includes('"pp":')) m = m.replace(/"pp":(\d+)/, (all, n) => `"pp":${+n + 1}`);
	if (fault === 'truncate' && m.startsWith('end\n')) return;
	// A choice written another way than Showdown writes it.
	if (fault === 'inputlog' && m.startsWith('end\n')) m = m.replace(/">p1 (move|switch) [^"]*"/, all => `${all.slice(0, -1)} +1"`);
	ended ||= m.startsWith('end\n');
	// p1's request after p2's, a request after the next write, one update as two: the same lines in all three.
	if ((fault === 'order' || fault === 'late') && !broken && writes > 8 && m.startsWith('sideupdate\np1\n|request|')) {
		broken = held = m;
		return;
	}
	if (fault === 'split' && writes > 8 && m.startsWith('update\n|\n')) m = m.replace(/\n(\|move\|)/, '\n\nupdate\n$1');
	out(m);
	if (fault === 'order' && held) {
		out(held);
		held = null;
	}
};
const out = m => process.stdout.write(`${m.replace(/\n$/, '')}\n\n`);
stream.pushError = e => {
	console.error(`${e.stack || e}`);
	process.exit(1);
};
let pending = '';
process.stdin.setEncoding('utf8');
process.stdin.on('data', d => {
	pending += d;
	const at = pending.lastIndexOf('\n');
	if (at < 0) return;
	const chunk = pending.slice(0, at);
	pending = pending.slice(at + 1);
	writes++;
	if (writes === 12 && fault === 'crash') {
		console.error("thread 'main' panicked at src/battle.rs:1:1:\nindex out of bounds");
		process.exit(101);
	}
	if (writes === 12 && fault === 'hang') for (;;);
	if (fault === 'late' && held && chunk.startsWith('>p')) {
		out(held);
		held = null;
	}
	if (!ended) stream.write(chunk);
});
process.stdin.on('end', () => process.exit(0));
