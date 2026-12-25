// Finds the groups of names in the engine's Rust: `A | B | C`, `x == A || x == B`, `[A, B]`, by constant or by string.
'use strict';
const fs = require('fs');
const path = require('path');

const NAME = /(?:\b[A-Za-z_]+::)?\b[A-Za-z_]+::_?([A-Z][A-Z0-9]{2,})\b|"([a-z][a-z0-9]{2,})"/g;
// What may stand between two names of one group, once comments are gone.
const GLUE = /^\)?\s*(?:[|,]|(?:\|\||&&)\s*[\w.()*& ]{1,60}[=!]=)\s*(?:Some\(\s*)?$/;

/** The file without comments, at the same length, so offsets and lines still hold. */
const bare = text => text.replace(/\/\/[^\n]*/g, c => ' '.repeat(c.length));

/** Every function, const and static, as { name, from, to }: each runs to the start of the next. */
function items(code) {
	const starts = [...code.matchAll(/^[ \t]*(?:pub(?:\([a-z]+\))? )?(?:const fn |fn |const |static )([A-Za-z_]\w*)/gm)];
	return starts.map((m, i) => ({ name: m[1], from: m.index, to: starts[i + 1]?.index ?? code.length }));
}

/** The groups of `file` inside `fn`: [{ line, names }]. A single name counts as a group of one. */
function groups(root, file, fn) {
	const code = bare(fs.readFileSync(path.join(root, file), 'utf8'));
	const out = [];
	for (const item of items(code).filter(i => i.name === fn)) {
		const body = code.slice(item.from, item.to);
		let last = null;
		for (const m of body.matchAll(NAME)) {
			const name = (m[1] || m[2]).toLowerCase();
			if (last && GLUE.test(body.slice(last.end, m.index))) last.names.push(name);
			else out.push(last = { line: code.slice(0, item.from + m.index).split('\n').length, names: [name] });
			last.end = m.index + m[0].length;
		}
	}
	return out.map(({ line, names }) => ({ line, names }));
}

/** The rows of a table in the generated dex (`data_tables.rs`): Map slug -> row text. */
function table(text, name) {
	const from = text.search(new RegExp(`^pub (?:const|static) ${name}: `, 'm'));
	if (from < 0) throw new Error(`no table ${name} in the generated dex`);
	const rows = text.slice(from, text.indexOf('\n];', from)).split('\n').slice(1);
	return new Map(rows.map(r => [r.match(/slug: "([a-z0-9]+)"/)?.[1], r]).filter(r => r[0]));
}

module.exports = { groups, table };
