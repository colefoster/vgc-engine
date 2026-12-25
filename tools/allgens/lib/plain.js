// Development batches and probes are played with the handler recorder on, which wraps Showdown's code and so could change
// a game. Their misses are played once more on an untouched Showdown before anyone sees them. A game that comes out
// differently there is judged by that play, as a final's would be, and counted apart. Finals never need this.
'use strict';
const { createHash } = require('crypto');
const fs = require('fs');
const path = require('path');
const zlib = require('zlib');
const { readResults } = require('./batch.js');
const { compare, segmentHash } = require('./compare.js');
const { runEngine } = require('./engine.js');
const { gameOptions, playGame } = require('./play.js');
const { loadPool } = require('./pool.js');
const { loadRow } = require('./rows.js');
const { prepare } = require('./team.js');

const sha = game => createHash('sha256').update(JSON.stringify([game.writes, game.segments.map(segmentHash)])).digest('hex').slice(0, 16);

/**
 * Judges the misses in dir again and rewrites its results. summary.recorder = { games, identical }: how many games the
 * recorder had changed, and how many of them match without it. Has to run in a process that never had a recorder.
 */
async function withoutRecorder({ row: rowId, prefix, command, dir, options }, summary) {
	const row = loadRow(rowId);
	const pool = prepare(row, loadPool(row));
	const settings = gameOptions(row, pool, options);
	const recs = readResults(dir);
	const recorder = { games: 0, identical: 0 };
	for (const [i, rec] of recs.entries()) {
		// The tool's own errors stay misses, whatever a second try says.
		if (rec.identical !== false || rec.toolError) continue;
		const key = `${prefix}${rec.n}`;
		const game = playGame(row, pool, key, settings);
		if (sha(game) === rec.sha) continue;
		recorder.games++;
		const now = { n: rec.n, turns: game.turns, writes: game.writes.length, sha: sha(game), recorder: true, ...(game.rejected ? { rejected: game.errors } : {}) };
		const file = path.join(dir, 'misses', `${rec.n}.json.gz`);
		const saved = { key, writes: game.writes, showdown: game.segments };
		if (game.crash) {
			recs[i] = { ...now, identical: false, showdownCrash: game.crash.slice(0, 1500) };
			fs.writeFileSync(file, zlib.gzipSync(JSON.stringify({ ...saved, crash: game.crash })));
			continue;
		}
		const engine = await runEngine(game.writes, command);
		const diff = compare(game.segments, engine);
		recs[i] = { ...now, identical: !diff, ...diff };
		if (diff) fs.writeFileSync(file, zlib.gzipSync(JSON.stringify({ ...saved, diff, engine: engine.segments, failure: engine.failure })));
		else {
			recorder.identical++;
			fs.rmSync(file, { force: true });
		}
	}
	if (!recorder.games) return summary;
	const count = f => recs.filter(f).length;
	const buckets = {};
	for (const r of recs.filter(x => x.identical === false)) {
		const bucket = r.toolError ? 'the tool failed' : r.showdownCrash ? 'Showdown crashed' : r.bucket;
		buckets[bucket] = (buckets[bucket] || 0) + 1;
	}
	const failed = kind => count(r => r.identical === false && !r.toolError && !r.showdownCrash && r.failure?.kind === kind);
	Object.assign(summary, {
		recorder, identical: count(r => r.identical === true), showdownCrashes: count(r => !r.toolError && r.showdownCrash), refused: failed('refused'), crash: failed('crash'), timeout: failed('timeout'),
		buckets: Object.fromEntries(Object.entries(buckets).sort((a, b) => b[1] - a[1])),
	});
	fs.writeFileSync(path.join(dir, 'results.jsonl'), `${recs.map(r => JSON.stringify(r)).join('\n')}\n`);
	fs.writeFileSync(path.join(dir, 'summary.json'), `${JSON.stringify(summary, null, 1)}\n`);
	return summary;
}

module.exports = { withoutRecorder };
