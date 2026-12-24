// Plays recorded inputs on Showdown alone, to see which of its lines they run: [{ dir, games: [[write, ...], ...] }] in,
// a lines.json in each dir out.
'use strict';
const { fork } = require('child_process');
const fs = require('fs');
const path = require('path');

/** The inputs in a gate file: `# name` and then `<hash> <a write as JSON>` lines. */
function readGate(file) {
	const games = [];
	for (const line of fs.readFileSync(file, 'utf8').split('\n')) {
		if (line.startsWith('# ')) games.push([]);
		else if (/^[0-9a-f]{8} "/.test(line)) games.at(-1).push(JSON.parse(line.slice(9)));
	}
	return games;
}

async function replay(sets, jobs) {
	const { addLines } = require('./lines.js');
	for (const { dir, games } of sets) {
		const files = {};
		let next = 0;
		await Promise.all(Array.from({ length: Math.min(jobs, games.length) }, () => new Promise((resolve, reject) => {
			const w = fork(__filename, { stdio: ['ignore', 'inherit', 'inherit', 'ipc'] });
			const more = () => w.send(next < games.length ? { games: games.slice(next, next += 10) } : { end: true });
			w.on('message', m => {
				if (!m.lines) return more();
				addLines(files, m.lines);
				w.disconnect();
			});
			w.on('error', reject);
			w.on('exit', code => (code ? reject(new Error(`a replay ended with exit ${code}`)) : resolve()));
			more();
		})));
		fs.rmSync(dir, { recursive: true, force: true });
		fs.mkdirSync(dir, { recursive: true });
		fs.writeFileSync(path.join(dir, 'lines.json'), JSON.stringify(files));
		fs.writeFileSync(path.join(dir, 'summary.json'), JSON.stringify({ games: games.length }));
	}
}

module.exports = { readGate, replay };

if (require.main === module) {
	const lines = require('./lines.js');
	lines.start();
	const { BattleStream } = require('./ps.js');
	process.on('message', ({ games, end }) => {
		if (end) return process.send({ lines: lines.take() });
		for (const writes of games) {
			const stream = new BattleStream({ keepAlive: true });
			let over = false;
			stream.push = m => { over ||= m.startsWith('end\n'); };
			for (const w of writes) if (!over) stream.write(w);
		}
		process.send({});
	});
	process.on('disconnect', () => process.exit(0));
}
