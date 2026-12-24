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

/** Plays games prefix + from ... of a row. options.part is how they are drawn; see want.js for the rest. */
function runGames({ row, prefix, from, count, command, dir, jobs, options = {}, quiet, onWorker }) {
	const pool = loadPool(loadRow(row)); // built once, before the workers want it
	fs.rmSync(dir, { recursive: true, force: true });
	fs.mkdirSync(path.join(dir, 'misses'), { recursive: true });
	const results = fs.createWriteStream(path.join(dir, 'results.jsonl'));
	const total = { games: 0, identical: 0, showdownCrashes: 0, toolErrors: 0, turns: 0, writes: 0, refused: 0, crash: 0, timeout: 0 };
	const buckets = {};
	const coverage = {};
	const started = Date.now();
	const reported = new Set();
	let next = from;
	let done = 0;
	return new Promise((resolve, reject) => {
		let live = jobs;
		const workers = [];
		const fail = e => {
			for (const w of workers) w.kill();
			reject(e);
		};
		for (let j = 0; j < jobs; j++) {
			const w = fork(path.join(__dirname, 'worker.js'), { stdio: ['ignore', 'inherit', 'inherit', 'ipc'] });
			workers.push(w);
			if (onWorker) onWorker(w, dir);
			w.on('message', m => {
				if (m.idle) {
					const games = [];
					while (games.length < 10 && next < from + count) games.push(next++);
					if (games.length) w.send({ games });
					else w.disconnect();
					return;
				}
				const { rec } = m;
				if (reported.has(rec.n) || !(rec.n >= from && rec.n < from + count)) return fail(new Error(`game ${rec.n} was reported twice or never asked for`));
				reported.add(rec.n);
				results.write(`${JSON.stringify(rec)}\n`);
				if (m.coverage) add(coverage, m.coverage);
				// Every game asked for counts. What isn't shown to be identical is a miss, whoever is to blame.
				total.games++;
				total.turns += rec.turns || 0;
				total.writes += rec.writes || 0;
				if (rec.identical === true) total.identical++;
				else if (rec.identical === false) {
					if (rec.toolError) total.toolErrors++;
					else if (rec.showdownCrash) total.showdownCrashes++;
					else if (rec.failure) total[rec.failure.kind]++;
					const bucket = rec.toolError ? 'the tool failed' : rec.showdownCrash ? 'Showdown crashed' : rec.bucket;
					buckets[bucket] = (buckets[bucket] || 0) + 1;
				}
				if (!quiet && ++done % 1000 === 0) console.error(`${row} ${done}/${count}, ${total.identical} identical, ${(done / (Date.now() - started) * 1000).toFixed(1)} games/s`);
			});
			w.on('error', fail);
			w.on('exit', (code, signal) => {
				// A worker that dies takes its games with it, whatever killed it.
				if (code || signal) fail(new Error(`a worker ended with ${signal || `exit ${code}`}; the batch has no score`));
				if (--live === 0) {
					if (reported.size !== count) return fail(new Error(`${reported.size} of ${count} games were reported; the batch has no score`));
					const seconds = (Date.now() - started) / 1000;
					const summary = {
						row, prefix, from, count, ...total, seconds: +seconds.toFixed(1), jobs, gamesPerSecond: +(count / seconds).toFixed(1),
						showdown: PIN, pool: pool.sha, options, buckets: Object.fromEntries(Object.entries(buckets).sort((a, b) => b[1] - a[1])),
					};
					results.end(() => {
						fs.writeFileSync(path.join(dir, 'summary.json'), `${JSON.stringify(summary, null, 1)}\n`);
						fs.writeFileSync(path.join(dir, 'coverage.json'), `${JSON.stringify(coverage)}\n`);
						resolve(summary);
					});
				}
			});
			w.send({ rowId: row, prefix, command, dir, options });
		}
	});
}

module.exports = { runGames };
