// The scorer's `probe` on what is ported: teams hold only moves, abilities and items whose every handler has a Rust
// function in this worktree, so a game gets past turn 1 while most of a generation is missing. For finding bugs, never
// a score: it writes to a cache of its own (.cache/ported) and no ledger.
//
//   node tools/event-core/ported.cjs gen5singles --count 300 --want ability:drizzle,move:surf [--build]
//   node tools/event-core/ported.cjs triage|show|handlers|replay ...       as in tools/allgens/README.md
//   node tools/event-core/ported.cjs list gen5singles                      what is still left out
//
// --no-mechanics leaves out Mega Stones, Primal Orbs and Z-Crystals, and tells Showdown that nobody can Dynamax.
// A wanted effect that is not ported is an error.
'use strict';
const { execFileSync, spawnSync } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = path.join(__dirname, '../..');
const CRATE = path.join(ROOT, 'crates/vgc-engine-event');
const MAIN = process.env.ALLGENS_CACHE || path.join(ROOT, '.cache/allgens');
const CACHE = path.join(ROOT, '.cache/ported');
const argv = process.argv.slice(2);
const has = f => { const i = argv.indexOf(f); if (i >= 0) argv.splice(i, 1); return i >= 0; };
const mechanics = !has('--no-mechanics');
const env = { ...process.env, ALLGENS_CACHE: CACHE };
if (!mechanics) env.NODE_OPTIONS = `${process.env.NODE_OPTIONS || ''} --require ${path.join(__dirname, 'no-dynamax.cjs')}`;
const allgens = args => {
	const r = spawnSync(process.execPath, [path.join(ROOT, 'tools/allgens/allgens.js'), ...args], { stdio: 'inherit', env });
	process.exitCode = r.status || 0;
};

/** The effects of generation g, from the crate's data (gen 9 whole, the others as changes to the next newer one). */
function data(g) {
	const d = JSON.parse(fs.readFileSync(path.join(CRATE, 'data/gen9.json')));
	for (let n = 8; n >= g; n--) {
		const x = JSON.parse(fs.readFileSync(path.join(CRATE, `data/gen${n}.json`)));
		for (const t of ['moves', 'abilities', 'items', 'conditions']) {
			for (const [id, v] of Object.entries(x[t] || {})) {
				if (v === null) { delete d[t][id]; continue; }
				const o = d[t][id] = { ...d[t][id] };
				for (const [k, y] of Object.entries(v)) if (y === null) delete o[k]; else o[k] = y;
			}
		}
	}
	return d;
}
function marks() {
	const out = new Set();
	const walk = p => {
		for (const e of fs.readdirSync(p, { withFileTypes: true })) {
			const f = path.join(p, e.name);
			if (e.isDirectory()) walk(f);
			else for (const m of fs.readFileSync(f, 'utf8').matchAll(/^\/\/= ([0-9a-f]{8})\b/gm)) out.add(m[1]);
		}
	};
	walk(path.join(CRATE, 'src/handlers'));
	return out;
}
/** missing(kind, id) -> the first handler without a function that the effect, or a condition it names, needs. */
function checker(g) {
	const [d, done] = [data(g), marks()];
	const own = e => {
		for (const [cb, h] of e.h || []) if (typeof h === 'string' && !done.has(h)) return `${cb} ${h}`;
		if (e.fling && typeof e.fling[3] === 'string' && !done.has(e.fling[3])) return `fling ${e.fling[3]}`;
		for (const k of ['volatileStatus', 'sideCondition', 'slotCondition', 'pseudoWeather', 'terrain', 'weather', 'status']) {
			const c = e[k] && d.conditions[`${e[k]}`.toLowerCase().replace(/[^a-z0-9]/g, '')];
			const m = c && own({ h: c.h });
			if (m) return `${e[k]} ${m}`;
		}
		for (const x of [e.self, e.selfBoost, ...(e.sec || [])]) { const m = x && own(x); if (m) return m; }
		return null;
	};
	return (kind, id) => {
		const e = d[kind][id];
		if (!e) return id === 'noability' ? null : 'no data';
		if (kind === 'items' && !mechanics && (e.megaStone || e.isPrimalOrb || e.zMove)) return 'mechanic';
		return own(e) || (d.conditions[id] && own({ h: d.conditions[id].h })) || null;
	};
}
const toID = s => s.toLowerCase().replace(/[^a-z0-9]/g, '');

function filter(row) {
	// The scorer's own loader names the file, so that a changed scorer can't pick up an unfiltered pool.
	process.env.ALLGENS_CACHE = MAIN;
	const { file: poolFile, loadPool } = require('../allgens/lib/pool.js');
	const r = require('../allgens/lib/rows.js').loadRow(row);
	const { sha, ...pool } = loadPool(r);
	const file = path.basename(poolFile(r));
	const missing = checker(+/^gen(\d)/.exec(row)[1]);
	const left = { moves: [], abilities: [], items: [] };
	const ok = {};
	for (const [k, l] of [['moves', pool.moves], ['items', pool.items], ['abilities', [...new Set(pool.species.flatMap(s => s.abilities.map(a => a[0])))]]]) {
		ok[k] = new Set(l.filter(n => { const m = missing(k, toID(n)); if (m) left[k].push(`${n} (${m})`); return !m; }));
	}
	pool.items = pool.items.filter(i => ok.items.has(i));
	for (const s of pool.species) {
		s.moves = s.moves.filter(m => ok.moves.has(pool.moves[m[0]]) && ok.abilities.has(s.abilityNames[m[2]]));
		s.abilities = s.abilities.filter(a => ok.abilities.has(a[0])).map(a => (ok.moves.has(pool.moves[a[1]]) || !s.moves.length ? a : [a[0], s.moves[0][0], s.moves[0][1]]));
	}
	pool.species = pool.species.filter(s => s.moves.length && s.abilities.length && (s.must || []).every(m => ok.moves.has(m)) && (!s.items || (s.items = s.items.filter(i => ok.items.has(i))).length));
	const used = new Set(pool.species.flatMap(s => s.moves.map(m => m[0])));
	const at = new Map();
	pool.moves = pool.moves.filter((m, i) => used.has(i) && at.set(i, at.size));
	for (const s of pool.species) {
		s.moves = s.moves.map(([m, ...r]) => [at.get(m), ...r]);
		s.abilities = s.abilities.map(([a, m, t]) => [a, at.get(m), t]);
	}
	return { file, pool, left };
}

module.exports = { filter };
const cmd = argv[0] || 'help';
if (require.main !== module) {
	// gate.cjs wants the pool only.
} else if (cmd === 'list') {
	const { pool, left } = filter(argv[1]);
	console.log(`${argv[1]}: ${pool.species.length} species, ${pool.moves.length} moves, ${pool.items.length} items playable`);
	for (const [k, l] of Object.entries(left)) console.log(`${k} left out (${l.length}): ${l.join(', ')}`);
} else if (/^gen\d/.test(cmd)) {
	fs.mkdirSync(path.join(CACHE, 'engine'), { recursive: true });
	if (has('--build')) execFileSync('sh', [path.join(__dirname, 'dev-engine.sh')], { stdio: 'inherit' });
	fs.rmSync(path.join(CACHE, 'engine/dev-darwin'), { recursive: true, force: true });
	fs.cpSync(path.join(MAIN, 'engine/dev-darwin'), path.join(CACHE, 'engine/dev-darwin'), { recursive: true });
	for (const row of cmd.split(',')) {
		const { file, pool } = filter(row);
		if (!pool.species.length) throw new Error(`${row}: nothing is playable yet`);
		fs.writeFileSync(path.join(CACHE, file), JSON.stringify(pool));
		console.log(`${row}: ${pool.species.length} species, ${pool.moves.length} moves, ${pool.items.length} items playable`);
	}
	allgens(['probe', ...argv, '--engine', 'dev-darwin']);
} else {
	allgens(argv);
}
