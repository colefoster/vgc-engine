// listed.json: moves and abilities that have no effect to show in a row. For these a scenario counts in which the ability
// was on an active Pokemon, or the move was used (p = 1). Each name has its reason, and check() proves it from Showdown's
// built code:
//   nothing  it has no handler, no flag, and no code outside its own entry names it, in sim/ or in the data tables of the
//            row's mod and those it builds on. `mentions` are the exceptions, each with why it does not matter.
//   fails    the row is a singles row and `code`, still in its own code, keeps it from doing anything there. Not where the move does something as a Z-Move or Max Move.
'use strict';
const fs = require('fs');
const path = require('path');
const { legal } = require('./coverage.js');
const { paths } = require('./handlers.js');
const { PS_DIR } = require('./ps.js');
const { loadRow } = require('./rows.js');

const LIST = require('../listed.json');
const DIST = path.join(PS_DIR, 'dist');
const TABLES = ['abilities', 'conditions', 'items', 'moves', 'rulesets', 'scripts'];

/** The names listed for a row. */
const listed = (rowId, list = LIST) => new Set(list.filter(l => l.rows.includes(rowId)).map(l => l.name));

const lines = new Map();
const linesOf = file => {
	if (!lines.has(file)) lines.set(file, fs.existsSync(path.join(DIST, file)) ? fs.readFileSync(path.join(DIST, file), 'utf8').split('\n') : []);
	return lines.get(file);
};

/** Lines outside its own entry, and outside lists of names it is legal in, that have a move's or ability's id or name. */
function mentions(dex, table, { id, name }) {
	const files = fs.readdirSync(path.join(DIST, 'sim')).filter(f => f.endsWith('.js')).map(f => `sim/${f}`);
	for (let d = dex; ; d = d.mod(d.parentMod)) {
		files.push(...TABLES.map(t => `${d.parentMod ? `data/mods/${d.currentMod}` : 'data'}/${t}.js`));
		if (!d.parentMod) break;
	}
	const word = new RegExp(`\\b(${id}|${name})\\b`);
	const out = [];
	for (const file of files) {
		let inside = false;
		for (const line of linesOf(file)) {
			if (file.endsWith(`/${table}.js`) && new RegExp(`^  "?${id}"?: \\{`).test(line)) inside = !/\},?$/.test(line);
			else if (inside) inside = !/^ {2}\}/.test(line);
			else if (word.test(line)) out.push([file, line.trim()]);
		}
	}
	return out;
}

/** What is wrong with the list: [] when every entry is proven. */
function check(list = LIST) {
	const wrong = [];
	const seen = new Set();
	for (const l of list) {
		for (const rowId of l.rows) {
			const say = why => wrong.push(`${l.name} in ${rowId}: ${why}`);
			if (seen.has(`${l.name} ${rowId}`)) say('listed twice');
			seen.add(`${l.name} ${rowId}`);
			const row = loadRow(rowId);
			const [kind, id] = l.name.split(':');
			const [table, api] = kind === 'move' ? ['Moves', 'moves'] : ['Abilities', 'abilities'];
			const effect = row.dex[api].get(id);
			const all = legal(rowId);
			if (![...all.moves, ...all.abilities].some(n => n === effect.name)) say('not legal there');
			const data = row.dex.data[table][id];
			if (!l.why) say('no reason');
			if (l.reason === 'nothing') {
				if (kind !== 'ability') say('only an ability can have nothing at all');
				const own = paths(data);
				if (own.length) say(`it has ${own.join(', ')}`);
				if (Object.keys(data.flags || {}).length) say(`it has flags: ${Object.keys(data.flags).join(', ')}`);
				for (const [file, line] of mentions(row.dex, 'abilities', effect)) {
					if (!(l.mentions || []).some(([f, text, why]) => f === file && line.includes(text) && why)) say(`${file} names it: ${line.slice(0, 100)}`);
				}
			} else if (l.reason === 'fails') {
				const rules = row.dex.formats.getRuleTable(row.dex.formats.get(row.format));
				if (kind === 'move' && row.gen === 8 && !rules.has('dynamaxclause')) say('a Dynamax Pokemon uses it as a Max Move');
				if (kind === 'move' && data.zMove && !rules.has('zmoveclause') && row.dex.items.all().some(i => i.zMove && row.allows(i))) say(`its Z-Move does something: ${JSON.stringify(data.zMove)}`);
				if (row.doubles) say('not a singles row');
				const code = [];
				const visit = (d, depth = 0) => Object.values(d).forEach(v => (typeof v === 'function' ? code.push(`${v}`) : v && typeof v === 'object' && depth < 4 && visit(v, depth + 1)));
				visit(data);
				if (l.code === 'target: adjacentAlly' ? data.target !== 'adjacentAlly' : !l.code || !code.some(c => c.includes(l.code))) say(`its code does not have ${l.code}`);
			} else say(`no such reason: ${l.reason}`);
		}
	}
	return wrong;
}

module.exports = { check, LIST, listed };
