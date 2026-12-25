// Records stream_gens.json.gz for test_stream_gens.py: one short game per row, with everything Showdown answered.
//
//   PS_DIR=<the built Showdown that tools/allgens/lib/ps.js pins> node crates/vgc-engine-py/tests/fixtures/record_stream_gens.cjs
'use strict';
const fs = require('fs');
const path = require('path');
const zlib = require('zlib');
const LIB = path.join(__dirname, '../../../../tools/allgens/lib');
const { gameOptions, playGame } = require(`${LIB}/play.js`);
const { loadPool } = require(`${LIB}/pool.js`);
const { loadRow } = require(`${LIB}/rows.js`);
const { prepare } = require(`${LIB}/team.js`);

const ROWS = [...[1, 2, 3, 4, 5, 6, 7, 8].flatMap(g => [`gen${g}singles`, ...(g > 2 ? [`gen${g}doubles`] : [])]), 'champnd'];
const TRIES = 30;

const games = ROWS.map(name => {
	const row = loadRow(name);
	const pool = prepare(row, loadPool(row));
	const played = [];
	for (let n = 0; n < TRIES; n++) {
		const g = playGame(row, pool, `${name}|python|${n}`, gameOptions(row, pool, { part: 'mechanics' }));
		if (!g.crash && g.turns >= 6) played.push(g);
	}
	const g = played.reduce((a, b) => (b.writes.length < a.writes.length ? b : a));
	console.log(`${g.key}: ${g.turns} turns, ${g.writes.length} writes`);
	// The test's streams have timestamp=1.
	return { key: g.key, writes: g.writes, answers: g.segments.map(s => s.map(m => m.replace(/^\|t:\|\d+$/gm, '|t:|1'))) };
});
const file = path.join(__dirname, 'stream_gens.json.gz');
fs.writeFileSync(file, zlib.gzipSync(JSON.stringify(games), { level: 9 }));
console.log(`${fs.statSync(file).size} bytes`);
