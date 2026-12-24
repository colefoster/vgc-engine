// Proves the comparer. Showdown behind the engine's interface must match itself in every row, and each planted fault
// must be caught and named for what it is.
'use strict';
const path = require('path');
const { compare } = require('./compare.js');
const { runEngine } = require('./engine.js');
const { playGame } = require('./play.js');
const { loadPool } = require('./pool.js');
const { loadRow } = require('./rows.js');
const { prepare } = require('./team.js');

const PS = [process.execPath, path.join(__dirname, 'ps-stdio.js')];
const FAULTS = {
	line: d => d.kind === 'log' && d.bucket.startsWith('log: |-damage| differs'),
	request: d => d.bucket.startsWith('request: ') && d.at && d.at.path.endsWith('.pp'),
	truncate: d => d.kind === 'end' && d.vgc === null,
	inputlog: d => d.kind === 'end' && d.at && d.at.path.startsWith('inputLog.'),
	crash: d => d.failure && d.failure.kind === 'crash',
	hang: d => d.failure && d.failure.kind === 'timeout',
	refuse: d => d.failure && d.failure.kind === 'refused',
};

async function run(rows, games) {
	let bad = 0;
	const say = (ok, text) => {
		if (!ok) bad++;
		console.log(`${ok ? 'ok  ' : 'FAIL'}  ${text}`);
	};
	for (const id of rows) {
		const row = loadRow(id);
		const pool = prepare(row, loadPool(row));
		const plays = Array.from({ length: games }, (_, i) => playGame(row, pool, `${id}|selfcheck|${i}`));
		const again = playGame(row, pool, `${id}|selfcheck|0`);
		const same = again.writes.join('\n') === plays[0].writes.join('\n');
		const diffs = (await Promise.all(plays.map(async g => (g.crash ? null : compare(g.segments, await runEngine(g.writes, PS)))))).filter(Boolean);
		say(!diffs.length && same, `${id}: Showdown against itself, ${games - diffs.length}/${games} identical${same ? '' : '; the same key gave two different games'}`);
		for (const d of diffs) console.log(`        ${d.bucket}\n        ${d.ps}\n        ${d.vgc}\n        ${d.failure ? d.failure.text : ''}`);
	}
	const id = rows[0];
	const row = loadRow(id);
	const pool = prepare(row, loadPool(row));
	let game;
	for (let i = 0; !game || game.segments.flat().join('\n').split('|-damage|').length < 8; i++) game = playGame(row, pool, `${id}|selfcheck|${i}`);
	for (const [fault, caught] of Object.entries(FAULTS)) {
		const answer = await runEngine(game.writes, PS, { env: { ALLGENS_FAULT: fault }, writeLimit: 3000 });
		const d = compare(game.segments, answer);
		say(d && caught(d), `planted fault '${fault}': ${d ? d.bucket : 'not caught'}`);
	}
	if (bad) throw new Error(`${bad} checks failed`);
}

module.exports = { run };
