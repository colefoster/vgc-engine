// listed.json: moves and abilities that have no effect to show in a row. For these a scenario counts in which the ability
// was on an active Pokemon, or the move was used (p = 1). Each name has its reason, and check() proves it from Showdown's
// built code, and docs/accuracy/stand-ins.json has to have the games of twin.js in which it made no difference. Reading
// the code alone was wrong three times.
//   nothing  it has no handler, no flag, and no code outside its own entry names it, in sim/ or in the data tables of the
//            row's mod and those it builds on. `mentions` are the exceptions, each with why it does not matter.
//   fails    the row is a singles row and `code`, still in its own code, keeps it from doing anything there. Not where the move does something as a Z-Move or Max Move.
//   event    a singles row, and its only handlers are for `event`, which sim/ runs in one place, behind `code`: with more
//            than one active Pokemon a side.
'use strict';
const { execFile } = require('child_process');
const { createHash } = require('crypto');
const fs = require('fs');
const path = require('path');
const { promisify } = require('util');
const { legal } = require('./coverage.js');
const { isConstant, isEmpty, isHandler, paths } = require('./handlers.js');
const { PIN, PS_DIR } = require('./ps.js');
const { DOCS, loadRow, ROWS } = require('./rows.js');

const LIST = require('../listed.json');
const DIST = path.join(PS_DIR, 'dist');
const TABLES = ['abilities', 'conditions', 'items', 'moves', 'rulesets', 'scripts'];

/** The names listed for a row that count there: those whose games against a stand-in are in order. */
const listed = (rowId, list = LIST, known = evidence()) => new Set(list.filter(l => l.rows.includes(rowId) && !unproven(rowId, l, known).length).map(l => l.name));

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

const EVIDENCE = path.join(DOCS, 'stand-ins.json');
const GAMES = 3000; // Battery and Power Spot, which do act in singles, differ in one or two of 1,000
const evidence = () => {
	const known = fs.existsSync(EVIDENCE) ? JSON.parse(fs.readFileSync(EVIDENCE, 'utf8')) : {};
	return known.showdown === PIN ? known.names : {};
};
/** How a name is played: in legal games, and an ability also in games that tie on purpose. */
const ways = l => (l.name.startsWith('ability') ? ['legal', 'ties'] : ['legal']);

let code;
/** What an entry's games in a row were made with: the code of twin.js and what it goes through, the row, and what the entry says. */
function stamp({ name, reason, code: line, event }, rowId) {
	if (!code) {
		const hash = createHash('sha256').update([paths, isConstant, isEmpty, isHandler].join('\n')); // what twin.js takes from handlers.js, and what that uses
		const seen = new Set(['handlers.js']);
		const visit = f => {
			if (seen.has(f)) return;
			seen.add(f);
			const text = fs.readFileSync(path.join(__dirname, f), 'utf8');
			hash.update(`${f}\0${text}`);
			for (const [, next] of text.matchAll(/require\('\.\/([\w-]+\.js)'\)/g)) visit(next);
		};
		visit('twin.js');
		code = hash.digest('hex');
	}
	return createHash('sha256').update(JSON.stringify([code, ROWS.find(r => r.id === rowId), name, reason, line, event])).digest('hex').slice(0, 12);
}

/** Why the games against a stand-in don't show that a listed name has no effect in a row: [] when they do. */
function unproven(rowId, l, known = evidence()) {
	const why = [];
	for (const how of ways(l)) {
		const { games = 0, used = 0, differ = 0, by } = known[`${rowId} ${l.name} ${how}`] || {};
		if (by && by !== stamp(l, rowId)) why.push(`its games against a stand-in (${how}) are from other code, another entry or another row: run \`listed\``);
		else if (!by || used < GAMES) why.push(`in play in ${used} games against a stand-in (${how}), not ${GAMES}: run \`listed\``);
		if (differ) why.push(`${differ} of ${games} games differ from those with a stand-in (${how})`);
	}
	return why;
}

/** What is wrong with the list: [] when every entry is proven. */
function check(list = LIST) {
	const wrong = [];
	const seen = new Set();
	const proof = evidence();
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
				// Trace, Role Play and Skill Swap ask for these, so the log differs whatever its own code does.
				const flags = Object.keys(data.flags || {}).filter(f => kind === 'ability' ? f !== 'breakable' : f.startsWith('fail') || ['noassist', 'nosleeptalk', 'nosketch'].includes(f));
				if (flags.length) say(`others ask for its flags: ${flags.join(', ')}`);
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
			if (list !== LIST) continue;
			unproven(rowId, l, proof).forEach(say);
		}
	}
	return wrong;
}

/** Plays every listed name against its stand-in, unless its games are there already. */
async function prove({ jobs = 6, games = GAMES } = {}) {
	const all = evidence();
	const names = {};
	const todo = [];
	for (const l of LIST) {
		for (const row of l.rows) {
			for (const how of ways(l)) {
				const key = `${row} ${l.name} ${how}`;
				if (all[key] && all[key].by === stamp(l, row) && all[key].used >= games) names[key] = all[key];
				else todo.push([key, row, l, { count: games, loose: how === 'ties', ...(l.name.startsWith('move') ? { code: l.code } : {}) }]);
			}
		}
	}
	const save = () => fs.writeFileSync(EVIDENCE, `${JSON.stringify({ showdown: PIN, names: Object.fromEntries(Object.entries(names).sort()) }, null, 1).replace(/\{\n\s+("games"[^}]*?)\n\s+\}/g, (_, x) => `{ ${x.replace(/\n\s+/g, ' ')} }`)}\n`);
	await Promise.all(Array.from({ length: jobs }, async () => {
		for (let t = todo.shift(); t; t = todo.shift()) {
			const [key, row, l, options] = t;
			const said = await promisify(execFile)(process.execPath, [path.join(__dirname, 'twin.js'), row, l.name, JSON.stringify(options)], { maxBuffer: 1 << 28 });
			const r = JSON.parse(said.stdout.trim().split('\n').at(-1));
			names[key] = { games: r.games, used: r.used, differ: r.differ, by: stamp(l, row) };
			if (r.differ) console.log(`${key}: ${r.differ} of ${r.games} games differ, so it can act`);
			save();
		}
	}));
	save();
}

module.exports = { check, GAMES, LIST, listed, prove, stamp };
