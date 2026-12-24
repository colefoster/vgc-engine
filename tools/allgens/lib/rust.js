// Whether two versions of the engine's source differ in more than words: comments, white space, tests and documents do not
// count. A final's retry needs a real change.
'use strict';

const TOKEN = /\s+|\/\/[^\n]*|(?:b|c)?r(#*)"[\s\S]*?"\1|(?:b|c)?"(?:\\[\s\S]|[^"\\])*"|b?'(?:\\(?:u\{[^}]*\}|x[0-9a-fA-F]{2}|.)|[^'\\])'|'\w+|\w+|[\s\S]/y;

/** A Rust file's tokens without comments and without what is under #[cfg(test)] or #[test]. */
function tokens(source) {
	const out = [];
	for (let at = 0; at < source.length;) {
		if (source.startsWith('/*', at)) {
			// Block comments nest.
			let depth = 0;
			do {
				if (source.startsWith('/*', at)) [depth, at] = [depth + 1, at + 2];
				else if (source.startsWith('*/', at)) [depth, at] = [depth - 1, at + 2];
				else at++;
			} while (depth && at < source.length);
			continue;
		}
		TOKEN.lastIndex = at;
		const [text] = TOKEN.exec(source);
		at += text.length;
		if (!/^(\s|\/\/)/.test(text)) out.push(text);
	}
	const kept = [];
	for (let i = 0; i < out.length; i++) {
		const attribute = ['#[cfg(test)]', '#[test]'].find(a => out.slice(i, i + a.match(/\w+|./g).length).join('') === a);
		if (!attribute) {
			kept.push(out[i]);
			continue;
		}
		// The item it is on: up to its `;`, or to the end of its block.
		for (let depth = 0; i < out.length; i++) {
			if ('([{'.includes(out[i])) depth++;
			else if (')]}'.includes(out[i]) && --depth === 0 && out[i] === '}') break;
			else if (out[i] === ';' && depth === 0) break;
		}
	}
	return kept;
}

/** Whether a changed file under crates/ is part of the engine at all. */
const counts = file => /^crates\/[^/]+\/(src\/|build\.rs$)/.test(file) && !/(^|\/)(tests?|benches|examples)\//.test(file) && !/(_tests?|\/tests?)\.rs$/.test(file) && /\.(rs|json|txt|bin|csv)$/.test(file);

/** The files of `changed` that differ in more than words; read(file, 'a' or 'b') gives a side's text, '' when it has none. */
const realChanges = (changed, read) => changed.filter(f => counts(f) && (f.endsWith('.rs') ? tokens(read(f, 'a')).join('\0') !== tokens(read(f, 'b')).join('\0') : read(f, 'a') !== read(f, 'b')));

module.exports = { realChanges, tokens };
