// gen-data.cjs's --todo, --show and --stub: which Showdown handler sources have a Rust function, where the source is,
// and which file its port belongs in.
'use strict';
const fs = require('fs');
const path = require('path');

const CLAIMS = path.join(__dirname, '../../docs/all-gens/claims');
const lines = new Map();
const read = f => {
	if (!lines.has(f)) lines.set(f, fs.existsSync(f) ? fs.readFileSync(f, 'utf8').split('\n') : null);
	return lines.get(f);
};

/** Handlers with a function that still stops the game somewhere: hash -> where and what for. */
const partial = new Map();

/** Handler marks (`//= hash effect.callback`) in the crate's handler files. */
function ported(crate) {
	const out = new Map();
	partial.clear();
	const walk = d => {
		for (const e of fs.readdirSync(d, { withFileTypes: true })) {
			const f = path.join(d, e.name);
			if (e.isDirectory()) walk(f);
			else if (f.endsWith('.rs')) {
				let marks = [];
				let body = false;
				(read(f) || []).forEach((l, i) => {
					const m = /^\/\/= ([0-9a-f]{8})\b/.exec(l);
					if (m) {
						if (body) [marks, body] = [[], false];
						marks.push(m[1]);
						out.set(m[1], `${path.relative(crate, f)}:${i + 1}`);
						return;
					}
					if (/^(pub )?fn /.test(l)) body = true;
					if (l === '}') [marks, body] = [[], false];
					const stop = /\.stop\("not ported: ([^"]*)/.exec(l);
					if (stop) marks.forEach(h => partial.set(h, `${path.relative(crate, f)}:${i + 1}  ${stop[1]}`));
				});
			}
		}
	};
	walk(path.join(crate, 'src/handlers'));
	return out;
}

const TABLES = { move: ['moves'], ability: ['abilities'], item: ['items'], species: ['conditions'], rule: ['rulesets'], condition: ['conditions', 'moves', 'abilities', 'items'] };

/** The effect's block in a data file: [first line, last line], 0-based; for a condition inside another effect, that part. */
function block(file, id, inner) {
	const l = read(file);
	if (!l) return null;
	const from = l.findIndex(x => x.startsWith('\t') && (x.startsWith(`\t${id}: {`) || x.startsWith(`\t"${id}": {`) || x.startsWith(`\t'${id}': {`)));
	if (from < 0) return null;
	let to = l.findIndex((x, i) => i > from && x.startsWith('\t},'));
	if (to < 0) to = l.length;
	if (!inner) return [from, to];
	const c = l.findIndex((x, i) => i > from && i < to && x.startsWith('\t\tcondition: {'));
	if (c < 0) return null;
	return [c, l.findIndex((x, i) => i > c && x.startsWith('\t\t},'))];
}

/** Showdown's file and line of `user` (`kind:id.path.callback`) as generation g has it, and the table it was found in. */
function locate(ps, user, g) {
	const [, kind, id, rest] = /^([a-z]+):([^.]+)\.(.+)$/.exec(user);
	const steps = rest.split('.');
	const cb = steps.pop();
	const parts = steps.map(s => s.replace(/\[\d+\]$/, ''));
	let fallback = null;
	for (const mod of g === 10 ? [10, 9] : [1, 2, 3, 4, 5, 6, 7, 8, 9].filter(m => m >= g)) {
		for (const table of TABLES[kind]) {
			const rel = mod === 10 ? `data/mods/champions/${table}.ts` : mod === 9 ? `data/${table}.ts` : `data/mods/gen${mod}/${table}.ts`;
			const at = block(path.join(ps, rel), id, kind === 'condition' && table !== 'conditions');
			if (!at) continue;
			const l = read(path.join(ps, rel));
			fallback = fallback || { at: `${rel}:${at[0] + 1}`, table };
			let i = at[0];
			for (const p of parts) {
				const word = p === 'secondaries' ? /^\t+(secondary|secondaries): / : new RegExp(`^\\t+${p}: `);
				const n = l.findIndex((x, j) => j > i && j < at[1] && word.test(x));
				if (n >= 0) i = n;
			}
			const re = new RegExp(`^\\t+(async )?${cb}(\\(|:)`);
			const found = l.findIndex((x, j) => j > i && j < at[1] && re.test(x));
			if (found >= 0) return { at: `${rel}:${found + 1}`, table };
		}
	}
	return fallback || { at: '(set by code)', table: TABLES[kind][0] };
}

const letter = id => (/^[a-z]/.test(id) ? id[0] : 'num');
/** The Rust file a handler belongs in: by what it is written on in Showdown, never by generation. */
function home(user, table) {
	const [, kind, id] = /^([a-z]+):([^.]+)\./.exec(user);
	if (kind === 'rule') return 'src/handlers/rules.rs';
	if (table !== 'conditions') return `src/handlers/${table}/${letter(id)}.rs`;
	if (['brn', 'par', 'slp', 'frz', 'psn', 'tox'].includes(id)) return 'src/handlers/conditions/status.rs';
	if (['raindance', 'primordialsea', 'sunnyday', 'desolateland', 'sandstorm', 'hail', 'snowscape', 'snow', 'deltastream'].includes(id)) return 'src/handlers/conditions/weather.rs';
	if (['arceus', 'silvally', 'dynamax', 'commanded', 'commanding'].includes(id)) return 'src/handlers/conditions/forms.rs';
	return 'src/handlers/conditions/volatiles.rs';
}

/** Claims: one file per person in docs/all-gens/claims, one pattern a line (`move:a*`, `ability:*`, a hash). */
function claims() {
	const out = [];
	for (const f of fs.existsSync(CLAIMS) ? fs.readdirSync(CLAIMS).filter(x => x.endsWith('.txt')) : []) {
		for (const l of fs.readFileSync(path.join(CLAIMS, f), 'utf8').split('\n')) {
			const p = l.replace(/#.*/, '').trim();
			if (p) out.push([new RegExp(`^${p.replace(/[.+?^${}()|[\]\\]/g, '\\$&').replace(/\*/g, '.*')}$`), f.slice(0, -4)]);
		}
	}
	return out;
}

/** Helpers that act differently by generation, from the table in docs/all-gens/gen-branches.md: [name, note]. */
function helpers() {
	const doc = fs.readFileSync(path.join(CLAIMS, '../gen-branches.md'), 'utf8');
	const table = doc.slice(doc.indexOf('| helper | differs'), doc.indexOf('### The hashes'));
	return table.split('\n').map(l => /^\| `(\w+)` \| ([^|]+) \| ([^|]+) \|/.exec(l)).filter(Boolean).map(m => [m[1], `${m[1]} differs between gens ${m[2]}: ${m[3]}`]);
}
/** A line for each helper the source calls whose behaviour the hash does not cover. */
const warnings = (src, gens) => (gens.length < 2 ? [] : helpers().filter(([h]) => new RegExp(`\\.${h}\\(`).test(src)).map(([, note]) => note));

const snake = s => s.replace(/([a-z0-9])([A-Z])/g, '$1_$2').toLowerCase();
/** `<effect>_<event>`, with `_gN` when a later generation has another version. */
function fnName(user, gens, taken) {
	const [, , id, rest] = /^([a-z]+):([^.]+)\.(.+)$/.exec(user);
	const cb = rest.split('.').pop().replace(/^on/, '').replace(/Callback$/, '');
	const last = Math.max(...gens);
	const part = rest.includes('.') ? `${rest.split('.')[0].replace(/\[\d+\]/, '').replace('secondaries', 'sec')}_` : '';
	return `${/^[0-9]/.test(id) ? 'm' : ''}${id}_${snake(part)}${snake(cb)}${taken || last < 8 ? `_g${last}` : ''}`;
}

function run(hashes, { has, val, arg, PS, CRATE }) {
	const done = ported(CRATE);
	const owned = claims();
	const rows = [...hashes].map(([hash, e]) => {
		const users = [...e.users];
		const gens = [...e.gens].sort((a, b) => a - b);
		return { hash, users, gens, src: e.src, done: done.get(hash), get loc() { return locate(PS, users[0], gens[gens.length - 1]); } };
	});
	const effects = r => r.users.map(u => u.replace(/\.[^.]*$/, ''));
	const owner = r => (owned.find(([re]) => re.test(r.hash) || effects(r).some(u => re.test(u.replace(/\..*/, '')))) || [])[1] || '';
	const names = r => (r.users.length > 3 ? `${r.users.slice(0, 3).join(' ')} +${r.users.length - 3}` : r.users.join(' '));
	const range = g => (g.length > 1 && g[g.length - 1] - g[0] === g.length - 1 ? `${g[0]}-${g[g.length - 1]}` : g.join(','));

	if (has('--todo')) {
		const [gen, kind, match] = [+val('--gen') || 0, val('--kind'), val('--match')];
		// Commander is a Gen 9 ability: `commanded` and `commanding` can't come up earlier.
		const late = r => r.users.every(u => /^condition:command(ed|ing)\./.test(u));
		// What counts: gens 1-8, or with --champions what National Dex games have.
		const mine = has('--champions') ? g => g === 10 : g => g < 9;
		const list = rows.filter(r => !late(r) && (has('--all') || !r.done) && r.gens.some(mine) && (!gen || r.gens.includes(gen)) &&
			(!kind || r.users.some(u => u.startsWith(`${kind}:`))) && (!match || r.users.some(u => u.includes(match))) && (!has('--free') || !owner(r)));
		// Gen 9 only shares; it is not counted.
		const n = r => r.gens.filter(mine).length;
		list.sort((a, b) => n(b) - n(a) || (a.users[0] < b.users[0] ? -1 : 1));
		for (const r of rows.filter(x => partial.has(x.hash) && x.gens.some(mine) && (!gen || x.gens.includes(gen)))) console.log(`PARTIAL ${r.hash}  ${names(r)}  ${partial.get(r.hash)}`);
		for (const r of list) {
			const row = [r.hash, n(r), range(r.gens.filter(mine)), names(r), r.loc.at, home(r.users[0], r.loc.table).replace('src/handlers/', ''), r.done ? 'ported' : owner(r)];
			console.log(has('--tsv') ? row.join('\t') : `${row[0]}  ${row[1]} gens ${`(${row[2]})`.padEnd(6)}  ${row[3].padEnd(56)} ${row[4].padEnd(36)} ${row[5]}${row[6] ? `  [${row[6]}]` : ''}`);
		}
		console.error(`${list.length} handlers`);
		return;
	}
	const want = arg.slice(arg.indexOf(has('--show') ? '--show' : '--stub') + 1).filter(x => !x.startsWith('--'));
	const picked = rows.filter(r => want.some(w => r.hash === w || r.users.some(u => u === w || u.startsWith(`${w}.`))));
	if (!picked.length) throw new Error(`no handler ${want.join(', ')}`);
	const used = new Set();
	for (const r of picked.sort((a, b) => Math.max(...b.gens) - Math.max(...a.gens))) {
		const { at, table } = r.loc;
		if (has('--show')) {
			console.log(`// ${r.hash}  ${r.users.join(' ')}\n// gens ${range(r.gens)}  ${at}  ${r.done ? `ported: ${r.done}` : `to port in ${home(r.users[0], table)}`}\n${warnings(r.src, r.gens).map(w => `// note: ${w}\n`).join('')}${r.src}\n`);
			continue;
		}
		if (r.done) continue;
		let name = fnName(r.users[0], r.gens, false);
		if (used.has(name)) name = fnName(r.users[0], r.gens, true);
		used.add(name);
		console.log(`// ---- ${home(r.users[0], table)}  (${at}, gens ${range(r.gens)})\n${r.src.split('\n').map(l => `// ${l}`).join('\n')}\n${warnings(r.src, r.gens).map(w => `// note: ${w}\n`).join('')}//= ${r.hash} ${r.users[0]}${r.users.length > 1 ? ` +${r.users.length - 1}` : ''}\npub fn ${name}(b: &mut Battle, a: &Args) -> Val {\n    Val::U\n}\n`);
	}
}

module.exports = { run, home, locate, fnName };
