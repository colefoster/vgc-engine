// Runs a batch on N processes and writes <dir>/results.jsonl, summary.json, coverage.json and misses/.
'use strict';
const { fork } = require('child_process');
const fs = require('fs');
const path = require('path');
const { loadPool } = require('./pool.js');
const { loadRow } = require('./rows.js');
const { PIN } = require('./ps.js');

const add = (into, from) => {
	for (const [k, v] of Object.entries(from)) {
		if (typeof v === 'number') into[k] = (into[k] || 0) + v;
		else add(into[k] || (into[k] = {}), v);
	}
};

function runGames({ row, space, from, count, command, dir, jobs, options = {}, quiet }) {
	const pool = loadPool(loadRow(row)); // built once, before the workers want it
	fs.rmSync(dir, { recursive: true, force: true });
	fs.mkdirSync(path.join(dir, 'misses'), { recursive: true });
	const results = fs.createWriteStream(path.join(dir, 'results.jsonl'));
	const total = { games: 0, identical: 0, showdownCrashes: 0, toolErrors: 0, turns: 0, writes: 0, refused: 0, crash: 0, timeout: 0 };
	const buckets = {};
	const coverage = {};
	const started = Date.now();
	let next = from;
	let done = 0;
	return new Promise((resolve, reject) => {
		let live = jobs;
		for (let j = 0; j < jobs; j++) {
			const w = fork(path.join(__dirname, 'worker.js'), { stdio: ['ignore', 'inherit', 'inherit', 'ipc'] });
			w.on('message', m => {
				if (m.idle) {
					const games = [];
					while (games.length < 10 && next < from + count) games.push(next++);
					if (games.length) w.send({ games });
					else w.disconnect();
					return;
				}
				const { rec } = m;
				results.write(`${JSON.stringify(rec)}\n`);
				if (m.coverage) add(coverage, m.coverage);
				if (rec.toolError) total.toolErrors++;
				else if (rec.showdownCrash) total.showdownCrashes++;
				else {
					total.games++;
					total.turns += rec.turns;
					total.writes += rec.writes;
					if (rec.identical) total.identical++;
					else {
						buckets[rec.bucket] = (buckets[rec.bucket] || 0) + 1;
						if (rec.failure) total[rec.failure.kind]++;
					}
				}
				if (!quiet && ++done % 1000 === 0) console.error(`${row} ${done}/${count}, ${total.identical} identical, ${(done / (Date.now() - started) * 1000).toFixed(1)} games/s`);
			});
			w.on('error', reject);
			w.on('exit', code => {
				if (code) reject(new Error(`a worker exited with ${code}`));
				if (--live === 0) {
					const seconds = (Date.now() - started) / 1000;
					const summary = {
						row, space, from, count, ...total, seconds: +seconds.toFixed(1), jobs, gamesPerSecond: +(count / seconds).toFixed(1),
						showdown: PIN, pool: pool.sha, options, buckets: Object.fromEntries(Object.entries(buckets).sort((a, b) => b[1] - a[1])),
					};
					results.end(() => {
						fs.writeFileSync(path.join(dir, 'summary.json'), `${JSON.stringify(summary, null, 1)}\n`);
						fs.writeFileSync(path.join(dir, 'coverage.json'), `${JSON.stringify(coverage)}\n`);
						resolve(summary);
					});
				}
			});
			w.send({ rowId: row, space, command, dir, options });
		}
	});
}

module.exports = { runGames };
