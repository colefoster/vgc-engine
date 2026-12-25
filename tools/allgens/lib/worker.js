// A batch worker: plays the games it is handed on Showdown and the engine, compares them and reports each one.
'use strict';
// Counting Showdown's lines has to start before Showdown is loaded. Never for a final's score.
const lines = process.env.ALLGENS_LINES ? require('./lines.js') : null;
if (lines) lines.start();
const { createHash } = require('crypto');
const fs = require('fs');
const path = require('path');
const zlib = require('zlib');
const { compare, segmentHash } = require('./compare.js');
const { runEngine } = require('./engine.js');
const { gameOptions, playGame } = require('./play.js');
const { loadPool } = require('./pool.js');
const { loadRow } = require('./rows.js');
const { seal } = require('./seal.js');
const { prepare } = require('./team.js');

const clip = s => (typeof s === 'string' && s.length > 1200 ? `${s.slice(0, 1200)}…` : s);

process.once('message', async ({ rowId, prefix, command, dir, options }) => {
	const row = loadRow(rowId);
	const pool = prepare(row, loadPool(row));
	const recorder = options.handlers ? new (require('./handlers.js').Recorder)(row) : null;
	const settings = { ...gameOptions(row, pool, options), recorder };
	process.on('message', async ({ games }) => {
		if (!games) return process.send({ lines: lines.take() });
		for (const n of games) {
			const key = `${prefix}${n}`;
			let rec = { n };
			let coverage = null;
			try {
				if (options.breakAt === n) throw new Error('planted'); // the self-check's tool error
				const game = playGame(row, pool, key, settings);
				coverage = game.coverage.toJSON();
				if (recorder) coverage.handlers = recorder.take();
				Object.assign(rec, { turns: game.turns, writes: game.writes.length, sha: createHash('sha256').update(JSON.stringify([game.writes, game.segments.map(segmentHash)])).digest('hex').slice(0, 16) });
				if (game.rejected) rec.rejected = game.errors;
				if (game.crash) {
					Object.assign(rec, { identical: false, showdownCrash: game.crash.slice(0, 1500) });
					save(dir, options.seal, n, { key, writes: game.writes, showdown: game.segments, crash: game.crash });
				} else if (options.coverageOnly) {
					rec.identical = null;
				} else {
					const engine = await runEngine(game.writes, command);
					const diff = compare(game.segments, engine);
					rec.identical = !diff;
					if (diff) {
						Object.assign(rec, diff, { ps: clip(diff.ps), vgc: clip(diff.vgc), context: diff.context.map(clip) });
						save(dir, options.seal, n, { key, diff, writes: game.writes, showdown: game.segments, engine: engine.segments, failure: engine.failure });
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
function save(dir, salt, n, data) {
	const at = path.join(dir, 'misses');
	const limit = 1000;
	try {
		if (fs.readdirSync(at).length >= limit) return;
		const text = zlib.gzipSync(JSON.stringify(data));
		fs.writeFileSync(path.join(at, `${n}.json.gz${salt ? '.sealed' : ''}`), salt ? seal(text, salt) : text);
	} catch (e) {
		console.error(`game ${n} was not saved: ${e.message}`);
	}
}
