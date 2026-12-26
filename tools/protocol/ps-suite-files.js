// The gate's files: scenarios.jsonl.br (brotli, most of the suite) and recent.jsonl (plain, games added since it was last packed).
// A packed file changes as a whole, so a new game goes to recent.jsonl; `node tools/protocol/ps-suite-files.js pack` folds them in.
'use strict';
const fs = require('fs');
const path = require('path');
const zlib = require('zlib');

const OUT = path.join(__dirname, 'ps-suite');
const PACKED = path.join(OUT, 'scenarios.jsonl.br');
const RECENT = path.join(OUT, 'recent.jsonl');
const lines = text => text.split('\n').filter(Boolean);

function readSuite() {
	const packed = fs.existsSync(PACKED) ? lines(zlib.brotliDecompressSync(fs.readFileSync(PACKED)).toString()) : [];
	const recent = fs.existsSync(RECENT) ? lines(fs.readFileSync(RECENT, 'utf8')) : [];
	return packed.concat(recent).map(l => JSON.parse(l));
}

function writeSuite(scenarios) {
	const text = Buffer.from(scenarios.map(s => `${JSON.stringify(s)}\n`).join(''));
	const { BROTLI_PARAM_QUALITY, BROTLI_PARAM_LGWIN, BROTLI_PARAM_SIZE_HINT } = zlib.constants;
	fs.writeFileSync(PACKED, zlib.brotliCompressSync(text, { params: { [BROTLI_PARAM_QUALITY]: 11, [BROTLI_PARAM_LGWIN]: 24, [BROTLI_PARAM_SIZE_HINT]: text.length } }));
	fs.writeFileSync(RECENT, '');
}

function addRecent(scenarios) {
	fs.appendFileSync(RECENT, scenarios.map(s => `${JSON.stringify(s)}\n`).join(''));
	// Git needs gigabytes of memory to push many versions of a big file, and GitHub refuses one over 100 MB.
	const mb = fs.statSync(RECENT).size / 1e6;
	if (mb > 10) console.warn(`recent.jsonl has ${mb.toFixed(0)} MB: run \`node tools/protocol/ps-suite-files.js pack\` before you commit`);
}

module.exports = { readSuite, writeSuite, addRecent };

if (require.main === module) {
	const cmd = process.argv[2];
	if (cmd === 'pack') writeSuite(readSuite());
	else if (cmd === 'cat') for (const s of readSuite()) fs.writeSync(1, `${JSON.stringify(s)}\n`);
	else {
		console.error('node tools/protocol/ps-suite-files.js pack | cat');
		process.exit(1);
	}
	if (cmd === 'pack') console.log(`${readSuite().length} scenarios, ${fs.statSync(PACKED).size} bytes`);
}
