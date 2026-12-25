// Compares the state of the random generator after every input of a game. Scores compare what both sides write, so a draw too
// many or too few near the end of a game, after which nothing random is written, goes unnoticed there. This is a check of
// its own: it opens no batch, changes no score, and its games have keys that nothing else uses.
'use strict';
const { fork, spawn } = require('child_process');
const path = require('path');
const readline = require('readline');
const { GAME_LIMIT_MS } = require('./engine.js');
const { gameOptions, playGame } = require('./play.js');
const { loadPool } = require('./pool.js');
const { BattleStream, DIST } = require('./ps.js');
const { loadRow } = require('./rows.js');
const { prepare } = require('./team.js');

/** Showdown's generator after each write; null before the battle exists. */
function showdownSeeds(writes) {
	const stream = new BattleStream({ keepAlive: true });
	stream.push = () => {};
	stream.pushError = e => { throw e; };
	return writes.map(w => {
		stream.write(w);
		return stream.battle ? stream.battle.prng.getSeed() : null;
	});
}

/**
 * Plays games on tools/allgens/seeds, one at a time, and resolves each to its answers, one a write. A game that takes too
 * long or ends the process gets `!` and why, and the next one a new process.
 */
function reader(command, limit = GAME_LIMIT_MS) {
	let child = null;
	let game = null;
	const settle = (how, value) => {
		const g = game;
		game = null;
		if (!g) return;
		clearTimeout(g.timer);
		g[how](value);
	};
	const start = () => {
		const c = spawn(command, { stdio: ['pipe', 'pipe', 'ignore'] });
		const over = why => {
			if (child !== c) return;
			child = null;
			c.kill('SIGKILL');
			if (game) settle('resolve', [...game.lines, ...Array(game.count - game.lines.length).fill(`!${why}`)]);
		};
		c.on('error', e => {
			if (child !== c) return;
			child = null;
			settle('reject', new Error(`${command}: ${e.message}`));
		}).on('close', (code, signal) => over(`it ended with ${signal || `exit ${code}`}`));
		c.stdin.on('error', () => {});
		readline.createInterface({ input: c.stdout }).on('line', line => {
			if (child === c && game && game.lines.push(line) === game.count) settle('resolve', game.lines);
		});
		return Object.assign(c, { over });
	};
	return {
		read: writes => new Promise((resolve, reject) => {
			child ||= start();
			const c = child;
			game = { count: writes.length, lines: [], resolve, reject, timer: setTimeout(() => c.over(`no answer in ${limit / 1000} s`), limit) };
			c.stdin.write(`${writes.join('\n')}\n\n`);
		}),
		end: () => child && child.stdin.end(),
	};
}

/** How many draws the engine is ahead of Showdown, or behind if negative; null when neither state leads to the other. */
function drawsAhead(showdown, engine) {
	const { PRNG } = require(path.join(DIST, 'prng.js'));
	const steps = (from, to) => {
		const p = new PRNG(from);
		for (let n = 1; n <= 200; n++) {
			p.random();
			if (p.getSeed() === to) return n;
		}
		return null;
	};
	const ahead = steps(showdown, engine);
	const behind = ahead === null ? steps(engine, showdown) : null;
	return ahead ?? (behind && -behind);
}

/**
 * The first write after which the generators differ: null, or { write, last, text, engine, ahead, inputs, stays }. `inputs` counts
 * the writes after which they differ, and `stays` says that they still do after the last one. When they do not, the engine
 * made the same draws at another moment.
 */
function firstDifference(writes, showdown, engine) {
	// The engine makes its battle when both players are there, Showdown at once.
	const other = writes.map((_, i) => engine[i][0] === '!' || engine[i] !== '~' && (engine[i] === '-' ? i >= 2 : engine[i] !== showdown[i]));
	const at = other.indexOf(true);
	return at < 0 ? null : { inputs: other.filter(Boolean).length, stays: other[other.length - 1], write: at, last: at === writes.length - 1, ahead: /^[!-]/.test(engine[at]) ? undefined : drawsAhead(showdown[at], engine[at]), text: writes[at].slice(0, 80), engine: engine[at][0] === '!' ? engine[at].slice(0, 200) : undefined };
}

/** Checks games of a row and part, `untold` being the inputs after which the engine cannot tell: { row, part, games, writes, untold, differ: [{ n, ...firstDifference }] }. */
function checkSeeds({ row, part, from, count, command, jobs }) {
	const total = { row, part, from, games: 0, writes: 0, untold: 0, differ: [] };
	let next = from;
	return new Promise((resolve, reject) => {
		let live = jobs;
		const workers = Array.from({ length: jobs }, () => fork(__filename, { stdio: ['ignore', 'inherit', 'inherit', 'ipc'] }));
		for (const w of workers) {
			w.on('message', m => {
				total.games += m.games;
				total.writes += m.writes;
				total.untold += m.untold;
				total.differ.push(...m.differ);
				const games = [];
				while (games.length < 10 && next < from + count) games.push(next++);
				if (games.length) w.send({ games });
				else w.disconnect();
			});
			w.on('exit', (code, signal) => {
				if (code || signal) {
					workers.forEach(x => x.kill());
					reject(new Error(`a worker ended with ${signal || `exit ${code}`}`));
				} else if (--live === 0) {
					if (total.games !== count) reject(new Error(`${total.games} of ${count} games were checked`));
					total.differ.sort((a, b) => a.n - b.n);
					resolve(total);
				}
			});
			w.send({ row, part, command });
		}
	});
}

const key = (row, part, n) => `${row}|seeds|${part}|${n}`;

module.exports = { checkSeeds, firstDifference, key, reader, showdownSeeds };

if (require.main === module) {
	let row;
	let pool;
	let part;
	let engine;
	process.on('message', async m => {
		const said = { games: 0, writes: 0, untold: 0, differ: [] };
		if (m.row) {
			row = loadRow(m.row);
			pool = prepare(row, loadPool(row));
			part = m.part;
			engine = reader(m.command);
		}
		for (const n of m.games || []) {
			const { writes } = playGame(row, pool, key(row.id, part, n), gameOptions(row, pool, { part }));
			const told = await engine.read(writes);
			const d = firstDifference(writes, showdownSeeds(writes), told);
			said.games++;
			said.writes += writes.length;
			said.untold += told.filter(s => s === '~').length;
			if (d) said.differ.push({ n, ...d, of: writes.length });
		}
		process.send(said);
	});
	process.on('disconnect', () => process.exit(0));
}
