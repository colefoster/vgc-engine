// What a score was made with, besides the engine: a hash of the code that draws, plays and compares games. Two scores can
// only stand together when it is the same. Code that a final doesn't go through is left out: the handler recorder, coverage,
// the counting of Showdown's lines and biased teams.
'use strict';
const { createHash } = require('crypto');
const fs = require('fs');
const path = require('path');

const ROOTS = ['batch.js', 'worker.js'];
const APART = ['handlers.js', 'coverage.js', 'lines.js', 'want.js'];

function files() {
	const seen = new Set();
	const visit = f => {
		if (seen.has(f) || APART.includes(f)) return;
		seen.add(f);
		for (const [, next] of fs.readFileSync(path.join(__dirname, f), 'utf8').matchAll(/require\('\.\/([\w-]+\.js)'\)/g)) visit(next);
	};
	ROOTS.forEach(visit);
	return [...seen].sort();
}

let known;
function toolVersion() {
	if (!known) {
		const hash = createHash('sha256');
		for (const f of files()) hash.update(`${f}\0`).update(fs.readFileSync(path.join(__dirname, f)));
		known = hash.digest('hex').slice(0, 12);
	}
	return known;
}

module.exports = { files, toolVersion };
