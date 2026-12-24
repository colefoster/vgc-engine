// Aims games at the lines of Showdown that no batch and no scenario of a row ran (blind.js), and keeps each game that
// reaches one as a scenario, `line:<file>:<line>`. For a place in a move's, ability's or item's code the game has that thing
// in play; for one in the simulator it is a random game that uses every mechanic a lot. Which places a game reached comes
// from V8's counts, so a scenario is only kept for lines it really ran.
'use strict';
const { fork } = require('child_process');

/** Resolves to the scenarios found: [{ t, l: every place it was the first to reach, r, p, s, a, b, c, h }]. */
function mineRare(rowId, spots, { budget = 60, jobs = 4 }) {
	const left = new Map(spots.map(s => [s.where, s]));
	// One job for each effect that has places left, and a share of random games for the rest.
	const wants = [...new Set(spots.map(s => /^(move|ability|item) (\w+)/.exec(s.name)).filter(Boolean).map(m => `${m[1]}:${m[2]}`))];
	const list = [...wants.map(want => ({ want })), ...Array.from({ length: Math.ceil(wants.length / 4) + 8 }, (_, i) => ({ want: null, tag: i }))];
	const found = [];
	let games = 0;
	return new Promise((resolve, reject) => {
		let live = jobs;
		for (let j = 0; j < jobs; j++) {
			const w = fork(__filename, { stdio: ['ignore', 'inherit', 'inherit', 'ipc'] });
			const more = () => (list.length && left.size ? w.send({ rowId, budget, spots: [...left.values()], ...list.shift() }) : w.disconnect());
			w.on('message', m => {
				if (m.error) console.error(`${rowId} ${m.error}`);
				games += m.games;
				for (const { hits, scenario } of m.found) {
					const fresh = hits.filter(h => left.delete(h));
					if (fresh.length) found.push({ t: `line:${fresh[0]}`, ...(fresh.length > 1 ? { l: fresh.slice(1) } : {}), ...scenario });
				}
				more();
			});
			w.on('error', reject);
			w.on('exit', code => {
				if (code) reject(new Error(`a miner exited with ${code}`));
				if (--live === 0) resolve({ found, games, left: left.size });
			});
			more();
		}
	});
}

module.exports = { mineRare };

if (require.main === module) {
	const lines = require('./lines.js');
	lines.start();
	const { segmentHash } = require('./compare.js');
	const { playGame } = require('./play.js');
	const { loadPool } = require('./pool.js');
	const { loadRow } = require('./rows.js');
	const { prepare } = require('./team.js');
	const { wanted } = require('./want.js');
	let row;
	let pool;
	const mine = ({ rowId, budget, spots, want, tag }) => {
		row ||= loadRow(rowId);
		pool ||= prepare(row, loadPool(row));
		const aim = want ? wanted(row, pool, [want]) : {};
		const least = Math.max(row.rules.minTeamSize || 1, row.rules.pickedTeamSize || 1, row.doubles ? 3 : 2);
		const more = Math.min(least + 1, row.rules.maxTeamSize || 6);
		let left = spots;
		const found = [];
		let games = 0;
		// With something in play, go on only as long as it has places left.
		const mineToo = s => !want || s.name.startsWith(want.replace(':', ' '));
		if (want && !aim.want) return { games, found };
		for (let i = 0; i < budget && left.some(mineToo); i++) {
			const rates = { mega: 0.6, ultra: 1, zmove: 0.5, dynamax: 0.5, terastallize: 0.4, switch: i % 3 ? 0.1 : 0.3 };
			const p1 = { ...(want ? { want: aim.want, focus: aim.focus, lead: true, wantP: i % 2 ? 0.4 : 0 } : {}), size: i % 2 ? more : least, rates, plain: i % 4 > 0 };
			const foe = want && i % 4 === 3 ? p1 : { size: p1.size, rates, plain: p1.plain };
			const turns = want ? 6 + i % 20 : 25;
			lines.take();
			const game = playGame(row, pool, `${rowId}|rare|${want || tag}|${i}`, { ...p1, foe, stop: battle => battle.turn > turns });
			const ran = lines.take();
			games++;
			if (game.crash) continue;
			const hits = left.filter(s => ran[s.file] && lines.countAt(ran[s.file], s.at) > 0).map(s => s.where);
			if (!hits.length) continue;
			left = left.filter(s => !hits.includes(s.where));
			const team = n => JSON.parse(game.writes[n].slice('>player p1 '.length)).team;
			found.push({ hits, scenario: {
				r: rowId, p: 3, s: JSON.parse(game.writes[0].slice('>start '.length)).seed.replace('sodium,', ''), a: team(1), b: team(2),
				c: game.writes.slice(3).map(w => w.slice(1)).join('\n'), h: game.segments.map(segmentHash).join(''),
			} });
		}
		return { games, found };
	};
	process.on('message', m => {
		try {
			process.send(mine(m));
		} catch (e) {
			process.send({ games: 0, found: [], error: `${m.want}: ${`${e.stack || e}`.slice(0, 400)}` });
		}
	});
	process.on('disconnect', () => process.exit(0));
}
