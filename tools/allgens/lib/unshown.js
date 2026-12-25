// The effect handlers of a set's rows that none of its scenarios shows: found by replaying them all on Showdown, because
// a set changes in more ways than by mining it whole. The answers are kept in docs/accuracy/unshown.json by the hash of the
// set, the Showdown commit and the code that finds them.
'use strict';
const { spawnSync } = require('child_process');
const { createHash } = require('crypto');
const fs = require('fs');
const path = require('path');
const { load, writes } = require('./gate.js');
const { PIN } = require('./ps.js');
const { DOCS, loadRow, SETS } = require('./rows.js');

const FILE = path.join(DOCS, 'unshown.json');

function unshown(set) {
	const known = fs.existsSync(FILE) ? JSON.parse(fs.readFileSync(FILE, 'utf8')) : {};
	const { scenarios, sha: file } = load(set);
	const code = ['handlers.js', 'mine.js', 'unshown.js'].map(f => fs.readFileSync(path.join(__dirname, f), 'utf8'));
	const sha = createHash('sha256').update(JSON.stringify([file, PIN, ...code])).digest('hex').slice(0, 12);
	if (known[set]?.by !== sha) {
		const [wanted, shown] = [new Set(), new Set()];
		// Rows of one mod share Showdown's data, and only one recorder can watch it, so each has a process of its own.
		for (const row of new Set([...SETS[set].mine, ...scenarios.map(s => s.r)])) {
			const r = spawnSync(process.execPath, [__filename, set, row], { encoding: 'utf8', maxBuffer: 1 << 26, stdio: ['ignore', 'pipe', 'inherit'] });
			if (r.status !== 0) throw new Error(`the scenarios of ${set} could not be replayed`);
			const said = JSON.parse(r.stdout.split('\n').findLast(l => l.startsWith('{')));
			for (const h of SETS[set].mine.includes(row) ? said.all : []) wanted.add(h);
			for (const h of said.shown) shown.add(h);
		}
		known[set] = { by: sha, handlers: [...wanted].filter(h => !shown.has(h)).sort() };
		fs.writeFileSync(FILE, `${JSON.stringify(Object.fromEntries(Object.entries(known).sort()), null, 1)}\n`);
	}
	return known[set].handlers;
}

module.exports = { unshown };

if (require.main === module) {
	const { Recorder } = require('./handlers.js');
	const { BattleStream } = require('./ps.js');
	const { handlersOf } = require('./mine.js');
	const [set, id] = process.argv.slice(2);
	const { header, scenarios } = load(set);
	const all = handlersOf(loadRow(id));
	const recorder = new Recorder(loadRow(id));
	const shown = new Set();
	for (const s of scenarios.filter(x => x.r === id)) {
		recorder.take();
		const stream = new BattleStream({ keepAlive: true });
		let over = false;
		stream.push = m => { over ||= m.startsWith('end\n'); };
		for (const [i, w] of writes(header, s).entries()) {
			if (over) break;
			if (i === 3) recorder.watch(stream.battle);
			stream.write(w);
		}
		for (const h of Object.keys(recorder.acted)) shown.add(h);
	}
	console.log(JSON.stringify({ all, shown: [...shown] }));
}
