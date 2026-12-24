// A batch worker: plays the games it is handed on Showdown and the engine, compares them and reports each one.
'use strict';
const { createHash } = require('crypto');
const fs = require('fs');
const path = require('path');
const zlib = require('zlib');
const { compare, segmentHash } = require('./compare.js');
const { runEngine } = require('./engine.js');
const { playGame } = require('./play.js');
const { loadPool } = require('./pool.js');
const { loadRow } = require('./rows.js');
const { prepare } = require('./team.js');
const { Recorder } = require('./handlers.js');
const { gameOptions } = require('./want.js');

const clip = s => (typeof s === 'string' && s.length > 1200 ? `${s.slice(0, 1200)}…` : s);

process.once('message', async ({ rowId, prefix, command, dir, options }) => {
	const row = loadRow(rowId);
	const pool = prepare(row, loadPool(row));
	const recorder = options.handlers ? new Recorder(row) : null;
	const settings = { ...gameOptions(row, pool, options), recorder };
	process.on('message', async ({ games }) => {
		for (const n of games) {
			const key = `${prefix}${n}`;
			let rec = { n };
			let coverage = null;
			try {
				const game = playGame(row, pool, key, settings);
				coverage = game.coverage.toJSON();
				if (recorder) coverage.handlers = recorder.take();
				Object.assign(rec, { turns: game.turns, writes: game.writes.length, sha: createHash('sha256').update(JSON.stringify([game.writes, game.segments.map(segmentHash)])).digest('hex').slice(0, 16) });
				if (game.rejected) rec.rejected = game.errors;
				if (game.crash) {
					Object.assign(rec, { identical: false, showdownCrash: game.crash.slice(0, 1500) });
					save(dir, n, { key, writes: game.writes, showdown: game.segments, crash: game.crash });
				} else if (options.coverageOnly) {
					rec.identical = null;
				} else {
					const engine = await runEngine(game.writes, command);
					const diff = compare(game.segments, engine);
					rec.identical = !diff;
					if (diff) {
						Object.assign(rec, diff, { ps: clip(diff.ps), vgc: clip(diff.vgc), context: diff.context.map(clip) });
						save(dir, n, { key, diff, writes: game.writes, showdown: game.segments, engine: engine.segments, failure: engine.failure });
					}
				}
			} catch (e) {
				// The tool's own failure: a miss all the same.
				rec = { n, identical: false, toolError: `${e.stack || e}`.slice(0, 1500) };
			}
			process.send({ rec, coverage });
		}
		process.send({ idle: true });
	});
	process.send({ idle: true });
});
process.on('disconnect', () => process.exit(0));

/** Keeps a miss to look at. Failing to is no reason to lose the result; the game can be made again from its key. */
function save(dir, n, data) {
	const at = path.join(dir, 'misses');
	const limit = 1000;
	try {
		if (fs.readdirSync(at).length >= limit) return;
		fs.writeFileSync(path.join(at, `${n}.json.gz`), zlib.gzipSync(JSON.stringify(data)));
	} catch (e) {
		console.error(`game ${n} was not saved: ${e.message}`);
	}
}
