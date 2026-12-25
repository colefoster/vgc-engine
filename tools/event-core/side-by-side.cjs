// For reviewing: every handler of a Rust file under its Showdown source, with the generations that use it.
//   node tools/event-core/side-by-side.cjs crates/vgc-engine-event/src/handlers/moves/a.rs [--gens 3-8]
'use strict';
const { execFileSync } = require('child_process');
const fs = require('fs');
const path = require('path');
const [file] = process.argv.slice(2);
const at = process.argv.indexOf('--gens');
const [lo, hi] = (at < 0 ? '3-8' : process.argv[at + 1]).split('-').map(Number);
const rust = fs.readFileSync(file, 'utf8').split('\n');
const hashes = [...new Set(rust.map(l => /^\/\/= ([0-9a-f]{8})\b/.exec(l)).filter(Boolean).map(m => m[1]))];
const shown = hashes.length ? execFileSync(process.execPath, [path.join(__dirname, 'gen-data.cjs'), '--show', ...hashes], { encoding: 'utf8', maxBuffer: 1 << 28 }) : '';
const js = new Map();
for (const part of shown.split(/^(?=\/\/ [0-9a-f]{8}  )/m)) {
	const m = /^\/\/ ([0-9a-f]{8})  /.exec(part);
	if (m) js.set(m[1], part.trimEnd());
}
const used = part => {
	const m = /^\/\/ gens? ([\d, -]+?)  /m.exec(part);
	return !m || m[1].split(',').some(r => { const [a, b = a] = r.trim().split('-').map(Number); return a <= hi && b >= lo; });
};
let skip = false;
rust.forEach((l, i) => {
	const m = /^\/\/= ([0-9a-f]{8})\b/.exec(l);
	if (m) {
		const part = js.get(m[1]) || `// ${m[1]}: not found`;
		skip = !used(part);
		if (!skip) console.log(`\n==== Showdown\n${part}\n==== Rust, line ${i + 1}`);
	}
	if (!skip) console.log(l);
});
