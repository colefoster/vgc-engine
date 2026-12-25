// listed.json: moves and abilities that have no effect to show in a row. For these a scenario counts in which the ability
// was on an active Pokemon, or the move was used (p = 1). Each name has its reason, and check() proves it from Showdown's
// built code:
//   nothing  it has no handler, no flag, and no code outside its own entry names it, in sim/ or in the data tables of the
//            row's mod and those it builds on. `mentions` are the exceptions, each with why it does not matter.
//   fails    the row is a singles row and `code`, still in its own code, keeps it from doing anything there. Not where the move does something as a Z-Move or Max Move.
//   event    a singles row, and its only handlers are for `event`, which sim/ runs in one place, behind `code`: with more
//            than one active Pokemon a side.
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

/** Where an ability is named without the entry saying why that does not matter. */
const unexplained = (dex, effect, l) => mentions(dex, 'abilities', effect).filter(([file, line]) => !(l.mentions || []).some(([f, text, why]) => f === file && line.includes(text) && why))
	.map(([file, line]) => `${file} names it: ${line.slice(0, 100)}`);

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
				unexplained(row.dex, effect, l).forEach(say);
			} else if (l.reason === 'fails') {
				const rules = row.dex.formats.getRuleTable(row.dex.formats.get(row.format));
				if (kind === 'move' && row.gen === 8 && !rules.has('dynamaxclause')) say('a Dynamax Pokemon uses it as a Max Move');
				if (kind === 'move' && data.zMove && !rules.has('zmoveclause') && row.dex.items.all().some(i => i.zMove && row.allows(i))) say(`its Z-Move does something: ${JSON.stringify(data.zMove)}`);
				if (row.doubles) say('not a singles row');
				// Future Sight's user can be on the bench when it lands, and then the active Pokemon is an ally of the attacker.
				const ofAttacker = paths(data).filter(p => /onAlly(BasePower|Modify(Atk|SpA|Damage|CritRatio|Move|Type|STAB)|SourceModifyDamage)$/.test(p));
				if (ofAttacker.length) say(`it acts for an attacker on the bench: ${ofAttacker.join(', ')}`);
				const code = [];
				const visit = (d, depth = 0) => Object.values(d).forEach(v => (typeof v === 'function' ? code.push(`${v}`) : v && typeof v === 'object' && depth < 4 && visit(v, depth + 1)));
				visit(data);
				if (l.code === 'target: adjacentAlly' ? data.target !== 'adjacentAlly' : !l.code || !code.some(c => c.includes(l.code))) say(`its code does not have ${l.code}`);
			} else if (l.reason === 'event') {
				// Its handlers are all for one event, which the simulator only runs where `code` allows it.
				if (row.doubles) say('not a singles row');
				const own = paths(data).filter(p => !p.endsWith(`${l.event}`));
				if (kind !== 'ability' || own.length || !paths(data).length) say(`it has more than ${l.event}: ${own.join(', ')}`);
				if (Object.keys(data.flags || {}).some(f => f !== 'breakable')) say(`it has flags: ${Object.keys(data.flags).join(', ')}`);
				const runs = fs.readdirSync(path.join(DIST, 'sim')).filter(f => f.endsWith('.js')).flatMap(f => linesOf(`sim/${f}`).flatMap((line, i, all) => (new RegExp(`\\w*[eE]vent\\((\\[?)["']${l.event}["']`).test(line) ? [all[i - 1].trim()] : [])));
				if (!runs.length || runs.some(line => line !== l.code) || !/activePerHalf > 1/.test(l.code)) say(`${l.event} runs after: ${runs.join(' / ')}`);
				unexplained(row.dex, effect, l).forEach(say);
			} else say(`no such reason: ${l.reason}`);
		}
	}
	return wrong;
}

module.exports = { check, LIST, listed };
