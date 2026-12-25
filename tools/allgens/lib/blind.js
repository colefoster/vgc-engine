// Lists, for a row, the lines of Showdown that none of its batches and scenarios ever ran, in the order to look at them.
// The counts come from lines.js. Works on Showdown as its files are: never load it in a process that has a Recorder.
'use strict';
const fs = require('fs');
const { SourceMap } = require('module');
const path = require('path');
const { legal } = require('./coverage.js');
const ledger = require('./ledger.js');
const { addLines, blind, countAt } = require('./lines.js');
const { loadPool } = require('./pool.js');
const { DIST_SHA, PS_DIR } = require('./ps.js');
const { Rng } = require('./rng.js');
const { DOCS, ROWS, loadRow } = require('./rows.js');
const { prepare, randomTeam } = require('./team.js');

const DIST = path.join(PS_DIR, 'dist');
const { Battle } = require(path.join(DIST, 'sim/index.js'));
const texts = new Map();
const text = file => {
	if (!texts.has(file)) texts.set(file, fs.existsSync(path.join(DIST, file)) ? fs.readFileSync(path.join(DIST, file), 'utf8') : '');
	return texts.get(file);
};

// What the rows' games ran, for all worktrees together: { dist, sources: { id: games }, files }.
const DIR = () => path.join(path.dirname(ledger.file()), 'lines');
const storeOf = row => path.join(DIR(), `${row}.json`);
const read = row => {
	const s = fs.existsSync(storeOf(row)) ? JSON.parse(fs.readFileSync(storeOf(row), 'utf8')) : null;
	return s && s.dist === DIST_SHA ? s : { dist: DIST_SHA, sources: {}, files: {} };
};
/** Adds what `games` games of a source ran. A source counts once: a batch's name, or a scenario file and its hash. */
function record(row, source, games, files) {
	ledger.locked(() => {
		const s = read(row);
		if (s.sources[source]) return;
		s.sources[source] = games;
		addLines(s.files, files);
		fs.mkdirSync(DIR(), { recursive: true });
		fs.writeFileSync(`${storeOf(row)}.new`, JSON.stringify(s));
		fs.renameSync(`${storeOf(row)}.new`, storeOf(row));
	});
}

/** Where `  id: {` starts and ends in a data file. */
function entry(file, id) {
	const t = text(file);
	const m = new RegExp(`^  "?${id}"?: \\{$`, 'm').exec(t);
	if (!m) return null;
	const end = t.indexOf('\n  }', m.index + m[0].length - 1);
	return [m.index, end < 0 ? t.length : end];
}

/** The functions a row's battles use: [{ file, from, to, name, kind }]. */
function live(row) {
	const { dex } = row;
	const mods = [];
	for (let d = dex; ; d = d.mod(d.parentMod)) {
		mods.push(d.currentMod === 'base' || d.currentMod === 'gen9' ? 'data' : `data/mods/${d.currentMod}`);
		if (!d.parentMod) break;
	}
	const out = new Map();
	const add = (fn, name, kind, places) => {
		const source = `${fn}`;
		for (const { file, from = 0, to = Infinity } of places) {
			const at = text(file).indexOf(source, from);
			if (at < 0 || at + source.length > to) continue;
			out.set(`${file}:${at}`, { file, from: at, to: at + source.length, name, kind });
			return;
		}
	};
	const walk = (data, name, kind, places, depth = 0) => {
		for (const [k, v] of Object.entries(data || {})) {
			if (typeof v === 'function') add(v, `${name}.${k}`, kind, places);
			else if (v && typeof v === 'object' && depth < 5 && k !== 'effect') walk(v, `${name}.${k}`, kind, places, depth + 1);
		}
	};
	const all = legal(row.id);
	const id = x => x.toLowerCase().replace(/[^a-z0-9]+/g, '');
	const tables = {
		Moves: ['move', 'moves', [...all.moves, ...all.zMoves, ...all.maxMoves].map(id)],
		Abilities: ['ability', 'abilities', [...all.abilities, ...all.formeAbilities].map(id)],
		Items: ['item', 'items', all.items.map(id)],
		Conditions: ['condition', 'conditions', Object.keys(dex.data.Conditions)],
		Rulesets: ['rule', 'rulesets', [...row.rules.keys()]],
	};
	for (const [table, [kind, name, ids]] of Object.entries(tables)) {
		for (const i of new Set(ids)) {
			if (!dex.data[table][i]) continue;
			const places = mods.map(m => `${m}/${name}.js`).map(file => ({ file, at: entry(file, i) })).filter(p => p.at).map(p => ({ file: p.file, from: p.at[0], to: p.at[1] }));
			const { onValidateSet, onValidateTeam, onValidateRule, onChangeSet, ...data } = dex.data[table][i];
			walk(data, `${kind} ${i}`, kind, places);
		}
	}
	// The simulator's own objects, as the mod's scripts left them in a battle of this format.
	const battle = new Battle({ formatid: row.format, seed: 'sodium,00000000000000000000000000000001' });
	const pool = prepare(row, loadPool(row));
	for (const p of ['p1', 'p2']) battle.setPlayer(p, { name: p, team: randomTeam(row, pool, new Rng(p), {}) });
	const scripts = mods.map(m => ({ file: `${m}/scripts.js` }));
	const parts = { battle: [battle, 'battle'], actions: [battle.actions, 'battle-actions'], queue: [battle.queue, 'battle-queue'], field: [battle.field, 'field'], side: [battle.sides[0], 'side'], pokemon: [battle.sides[0].pokemon[0], 'pokemon'] };
	const skip = /^(constructor|toJSON|toString|destroy|restart|debug|debugError|getDebugLog|undoChoice|join|sendUpdates|setPlayer|getTeam|forceWin|win|lose|tiebreak|makeChoices|undo)$/;
	for (const [part, [object, file]] of Object.entries(parts)) {
		const names = new Set();
		for (let o = object; o && o !== Object.prototype; o = Object.getPrototypeOf(o)) for (const n of Object.getOwnPropertyNames(o)) names.add(n);
		for (const n of names) {
			const getter = Object.getOwnPropertyDescriptor(object, n);
			if (skip.test(n) || getter && getter.get) continue;
			if (typeof object[n] === 'function') add(object[n], `${part}.${n}`, 'sim', [...scripts, { file: `sim/${file}.js` }]);
		}
	}
	return [...out.values()];
}

// `this.gen >= 8 &&` or `if (this.battle.gen < 5) {` right before a block that a generation can't get to.
const GEN = /^\(*(?:this\.|this\.battle\.|battle\.|this\.dex\.|dex\.|pokemon\.battle\.)gen\s*(===|!==|<=|>=|<|>)\s*(\d+)\)*$/;
const holds = (gen, op, n) => ({ '===': gen === n, '!==': gen !== n, '<=': gen <= n, '>=': gen >= n, '<': gen < n, '>': gen > n })[op];
/** Where the bracket that closes at `i` opened. */
function opening(t, i) {
	const [close, open] = t[i] === ')' ? [')', '('] : ['}', '{'];
	let depth = 0;
	for (; i >= 0; i--) {
		if (t[i] === close) depth++;
		else if (t[i] === open && --depth === 0) return i;
	}
	return -1;
}
/** What `c && d && e` has to be true for, without what is in brackets. */
const parts = expression => {
	let depth = 0;
	const flat = [...expression].map(c => {
		if ('([{'.includes(c)) return depth++ ? ' ' : '(';
		if (')]}'.includes(c)) return --depth ? ' ' : ')';
		return depth > 0 ? '_' : c;
	}).join('');
	return /\|\||\?/.test(flat) ? null : flat.split('&&').map(x => x.trim());
};
/** The condition right before a block, or before the rest of the condition that `at` is in; '' when there is none. */
function guard(t, from, at) {
	const before = t.slice(from, at).trimEnd().replace(/\{$/, '').trimEnd();
	if (before.endsWith(')')) {
		const i = opening(before, before.length - 1);
		return i >= 0 && /\bif $/.test(before.slice(0, i)) ? before.slice(i + 1, -1) : '';
	}
	return /(&&|\?)$/.test(before) ? before.slice(before.lastIndexOf('(') + 1) : '';
}
/** Whether a place is about moves, abilities or items that a row does not have, going by the names in it. */
function foreign(row, t, from, at, code) {
	const has = foreign[row.id] ||= (() => {
		const all = legal(row.id);
		return new Set([...all.moves, ...all.zMoves, ...all.maxMoves, ...all.abilities, ...all.formeAbilities, ...all.items].map(x => x.toLowerCase().replace(/[^a-z0-9]+/g, '')));
	})();
	const { dex } = row;
	const absent = names => names.length > 0 && names.every(n => {
		const id = n.toLowerCase().replace(/[^a-z0-9]+/g, '');
		return !has.has(id) && !dex.data.Conditions[id] && (dex.data.Moves[id] || dex.data.Abilities[id] || dex.data.Items[id]);
	});
	const g = guard(t, from, at);
	const quoted = x => [...x.matchAll(/"([a-z0-9]+)"/g)].map(m => m[1]);
	if (!g.includes('!') && !g.includes('||') && absent(quoted(g))) return true;
	return absent([...code.matchAll(/(?:ability|item|move): ([A-Z][\w' -]*)/g)].map(m => m[1]));
}
/** Whether what stands around `at` keeps this generation out. */
function shut(t, from, at, gen) {
	const is = (c, yes) => {
		const m = GEN.exec(c);
		return !!m && holds(gen, m[1], +m[2]) === yes;
	};
	const never = e => (parts(e) || []).some(c => is(c, false));
	const always = e => (parts(e) || ['']).every(c => is(c, true));
	const next = /^&&\s*([^&|()?:{};]+)/.exec(t.slice(at));
	if (next && is(next[1].trim(), false)) return true;
	const before = t.slice(from, at).trimEnd().replace(/\{$/, '').trimEnd();
	const condition = end => {
		const i = opening(before, end);
		return i >= 0 && /\bif $/.test(before.slice(0, i)) ? before.slice(i + 1, end) : null;
	};
	if (before.endsWith(')')) {
		const c = condition(before.length - 1);
		if (c !== null) return never(c);
	}
	if (/\}\s*else$/.test(before)) {
		const i = opening(before, before.lastIndexOf('}'));
		const end = before.slice(0, i).trimEnd().length - 1;
		const c = i > 0 && before[end] === ')' ? condition(end) : null;
		return c !== null && always(c);
	}
	// In the middle of a condition: what comes before it, back to the bracket it is in.
	let i = before.length - 1;
	for (; i >= 0 && !'({;,=?:'.includes(before[i]); i--) if (')}'.includes(before[i])) i = opening(before, i);
	const left = before.slice(i + 1).replace(/^=+\s*/, '');
	// A comparison has a `=` of its own.
	const j = /[=!<>]$/.test(before.slice(0, i + 1)) || before[i] === '=' ? Math.max(before.lastIndexOf('(', i), before.lastIndexOf(';', i), before.lastIndexOf('{', i)) : i;
	const whole = j === i ? left : before.slice(j + 1);
	if (/^&&/.test(t.slice(at)) || /&&$/.test(whole)) return never(whole.replace(/&&$/, ''));
	if (/^\|\|/.test(t.slice(at))) return is(whole.trim(), true);
	if (/^\?/.test(t.slice(at))) return never(whole);
	return false;
}

const maps = new Map();
/** [line, column] in the TypeScript file. */
function tsAt(file, offset) {
	const t = text(file);
	if (!maps.has(file)) {
		const starts = [0];
		for (let i = t.indexOf('\n'); i >= 0; i = t.indexOf('\n', i + 1)) starts.push(i + 1);
		maps.set(file, { map: new SourceMap(JSON.parse(fs.readFileSync(path.join(DIST, `${file}.map`), 'utf8'))), starts });
	}
	const { map, starts } = maps.get(file);
	let [lo, hi] = [0, starts.length - 1];
	while (lo < hi) {
		const mid = (lo + hi + 1) >> 1;
		if (starts[mid] <= offset) lo = mid;
		else hi = mid - 1;
	}
	const e = map.findEntry(lo, offset - starts[lo]);
	return [e.originalLine + 1, e.originalColumn + 1];
}

/**
 * The row's blind spots: { games, functions, spots: [{ rank, where, name, calls, code }], shut }. Ranks:
 *   1  rows of the same game type did run it, so it can happen, and it only has to be made to
 *   2  code of a legal move, ability or item, or in a condition or rule that did run
 *   3  the simulator's own code and conditions that no row of this game type ever ran, and errors: rare, or never possible; and
 *      what names only things that the row does not have
 */
function spots(rowId) {
	const row = loadRow(rowId);
	const own = read(rowId);
	const others = ROWS.filter(r => r.id !== rowId && r.scoreboard !== false && loadRow(r.id).doubles === row.doubles).map(r => ({ gen: loadRow(r.id).gen, files: read(r.id).files }));
	const list = [];
	let closed = 0;
	const functions = live(row);
	for (const f of functions) {
		const steps = own.files[f.file];
		if (!steps) continue;
		const t = text(f.file);
		for (let [s, e] of blind(steps, f.from, f.to)) {
			while (s < e && /[\s{};)]/.test(t[s])) s++;
			while (s < e && /[\s{}]/.test(t[e - 1])) e--;
			const code = t.slice(s, e);
			// Nothing in it, or a word that only gets on V8's list because it ends a block.
			if (!/[a-z]/i.test(code) || /^(break|else|return);?$/.test(code)) continue;
			const whole = s <= f.from + 1;
			if (whole && /^[^{]*\{\s*(\/\/[^\n]*\s*)*$/.test(code)) continue;
			if (shut(t, f.from, s, row.gen)) {
				closed++;
				continue;
			}
			const ran = o => o.files[f.file] && !blind(o.files[f.file], s, e).some(([a, b]) => a === s && b === e);
			// Another generation has things this one doesn't, so what ran there may be out of reach here.
			const elsewhere = [others.some(o => o.gen === row.gen && ran(o)), others.some(ran)];
			const [line, column] = tsAt(f.file, s);
			list.push({
				at: s, where: `${f.file.replace(/\.js$/, '.ts')}:${line}:${column}`,
				rank: /^(throw |this\.debug\([^;]*\);?$|return this\.emitChoiceError)/.test(code) || foreign(row, t, f.from, s, code) ? 4 : elsewhere[0] ? 1 : f.kind !== 'sim' && !(whole && f.kind === 'condition') ? 2 : elsewhere[1] ? 3 : 4, file: f.file, line, last: tsAt(f.file, e - 1)[0], name: f.name, whole,
				calls: countAt(steps, f.from), code: code.replace(/\s+/g, ' ').slice(0, 110),
			});
		}
	}
	list.sort((a, b) => a.rank - b.rank || b.calls - a.calls || (a.name < b.name ? -1 : 1));
	// Mined scenarios may have been counted more than once, after each change of their file.
	return { games: Object.entries(own.sources).reduce((n, [id, k]) => n + (/-lines-(scenarios|rare)-/.test(id) ? 0 : k), 0), sources: own.sources, functions: functions.length, spots: list, shut: closed };
}

/** docs/accuracy/blind/<row>.txt */
function write(rowId) {
	const { games, functions, spots: list, shut: closed } = spots(rowId);
	const dir = path.join(DOCS, 'blind');
	fs.mkdirSync(dir, { recursive: true });
	const n = r => list.filter(s => s.rank === r).length;
	const lines = [
		`${ROWS.find(r => r.id === rowId).label}: Showdown code that none of ${games} games and none of the scenarios ran. Written by \`allgens.js lines ${rowId}\`.`,
		`${functions} functions are in use; ${list.length} places in them never ran, and ${closed} more are for other generations.`,
		'calls = how often the function around it ran. "whole" = the function itself never ran.',
	];
	const heads = { 1: 'Ran in other rows of this generation and game type, so it can happen', 2: 'Moves, abilities, items and conditions: no row of this generation and game type has run it', 3: 'The simulator: ran in other generations, some of it for things this one does not have', 4: 'The simulator, other conditions and errors: no row of this game type has run it' };
	for (const r of [1, 2, 3, 4]) {
		lines.push('', `${r}. ${heads[r]} (${n(r)})`);
		for (const s of list.filter(x => x.rank === r)) lines.push(`${s.file.replace(/\.js$/, '.ts')}:${s.line}${s.last > s.line ? `-${s.last}` : ''}  ${s.name}  ${s.whole ? 'whole' : `calls ${s.calls}`}  ${s.code}`);
	}
	fs.writeFileSync(path.join(dir, `${rowId}.txt`), `${lines.join('\n')}\n`);
	return { row: rowId, games, functions, places: list.length, ranks: [n(1), n(2), n(3), n(4)], closed };
}

module.exports = { live, read, record, shut, spots, text, write };
