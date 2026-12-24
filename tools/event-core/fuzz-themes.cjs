#!/usr/bin/env node
// Random games between teams made of one theme's moves, abilities and items, legal or not, so that rare branches meet each other.
// For finding bugs, never a score: Showdown plays a game, the same writes go to `vgc sim`, and every answer is compared.
//
//   node tools/event-core/fuzz-themes.cjs FILE [--only TEXT] [--games 40] [--from 0] [--jobs 6] [--vgc target/debug/vgc]
//   node tools/event-core/fuzz-themes.cjs FILE --show 'NAME|N'       the first difference, with the log before it
//
// FILE exports a list of { name, rows, species, moves, abilities, items, level, size, rates }: names, or a list of names split by commas.
'use strict';
const path = require('path');
const LIB = path.join(__dirname, '../allgens/lib');
process.env.PS_DIR = process.env.PS_DIR || path.join(__dirname, '../../../ps-pin');
const teams = require(`${LIB}/team.js`);
let theme = null;
const list = x => (typeof x === 'string' ? x.split(',').map(s => s.trim()).filter(Boolean) : x || []);
/** Six sets of the theme; what the generation lacks is left out. */
teams.randomTeam = (row, pool, rng) => {
	const { dex } = row;
	const has = (kind, l) => list(l).map(x => dex[kind].get(x)).filter(x => x.exists && x.gen <= row.gen && x.isNonstandard !== 'Future').map(x => x.name);
	const [species, moves, abilities, items] = [has('species', theme.species), has('moves', theme.moves), has('abilities', theme.abilities), has('items', theme.items)];
	// Showdown crashes on a side of one in doubles, which its validator refuses.
	const n = Math.max(theme.size || 4, row.rules.minTeamSize || 1);
	return Array.from({ length: n }, () => {
		const s = dex.species.get(rng.pick(species));
		const own = Object.entries(s.abilities).filter(([k]) => k !== 'H' || row.gen > 4).map(x => x[1]);
		const pick = rng.shuffle([...moves]).slice(0, 4);
		if (s.requiredMove && !pick.includes(s.requiredMove)) pick[0] = s.requiredMove;
		return {
			name: s.baseSpecies, species: s.name, ability: abilities.length && rng.chance(0.5) ? rng.pick(abilities) : rng.pick(own), moves: pick,
			item: s.requiredItem || (items.length && rng.chance(0.75) ? rng.pick(items) : ''), nature: rng.pick(['Hardy', 'Adamant', 'Modest', 'Jolly', 'Relaxed']),
			level: theme.level || rng.pick([50, 100]), gender: s.gender || rng.pick(['M', 'F']),
			evs: { hp: rng.chance(0.5) ? 252 : 0, atk: 0, def: rng.int(64) * 4, spa: 0, spd: rng.int(64) * 4, spe: rng.int(64) * 4 },
			ivs: { hp: 31, atk: 31, def: 31, spa: 31, spd: 31, spe: rng.pick([0, 31]) }, ...(s.canGigantamax && rng.chance(0.8) ? { gigantamax: true } : {}),
		};
	});
};
const { playGame } = require(`${LIB}/play.js`);
const { loadRow } = require(`${LIB}/rows.js`);
const { runEngine } = require(`${LIB}/engine.js`);

const arg = process.argv.slice(2);
const val = (k, d) => (arg.includes(k) ? arg[arg.indexOf(k) + 1] : d);
const themes = require(path.resolve(arg[0]));
const command = [path.resolve(val('--vgc', path.join(__dirname, '../../target/debug/vgc'))), 'sim'];
const lines = segments => segments.flatMap((s, i) => (s || []).flatMap(m => m.split('\n').map(l => {
	if (l.startsWith('|t:|')) l = '|t:|';
	if (l.startsWith('{') && l.includes('"inputLog"')) l = 'end';
	return `${i} ${l}`;
})));
/** Game n of `THEME@ROW` on Showdown. */
function play(name, n) {
	const [t, id] = name.split('@');
	theme = themes.find(x => x.name === t);
	return playGame(loadRow(id), null, `theme|${name}|${n}`, { rates: { switch: 0.12, dynamax: 0.35, ...theme.rates } });
}
async function one(name, n) {
	const key = `theme|${name}|${n}`;
	let g;
	try { g = play(name, n); } catch (e) { return { key, skip: e.message.split('\n')[0] }; }
	if (g.crash) return { key, skip: `Showdown: ${g.crash.split('\n')[0]}` };
	const r = await runEngine(g.writes, command);
	const [a, b] = [lines(g.segments), lines(r.segments)];
	let i = 0;
	while (i < a.length && a[i] === b[i]) i++;
	if (i === a.length && i === b.length && !r.failure) return { key, ok: true };
	return { key, i, a, b, failure: r.failure, writes: g.writes };
}
const plain = s => (s === undefined ? '(nothing)' : s.replace(/^\d+ /, '').replace(/^\{.*/, 'request').replace(/p[12][ab]?: [^|]*/g, 'X').replace(/\d+\/\d+[a-z ]*/g, 'HP').slice(0, 110));
module.exports = { play };
if (require.main === module) (async () => {
	if (arg.includes('--show')) {
		const at = val('--show').lastIndexOf('|');
		const r = await one(val('--show').slice(0, at), +val('--show').slice(at + 1));
		if (r.ok || r.skip) return console.log(r);
		const ctx = +val('--before', 40);
		const keep = l => !/^\d+ (\{|\|request|update|sideupdate|p\d$|\|split|$)/.test(l);
		console.log(r.a.slice(0, r.i).filter(keep).slice(-ctx).join('\n'));
		console.log('=== Showdown\n' + r.a.slice(r.i, r.i + 8).map(l => l.slice(0, 1500)).join('\n') + '\n=== engine\n' + r.b.slice(r.i, r.i + 8).map(l => l.slice(0, 1500)).join('\n'));
		if (r.failure) console.log(r.failure);
		console.log(r.writes.filter(w => w.startsWith('>player')).join('\n'));
		return;
	}
	const jobs = [];
	for (const t of themes) for (const row of list(t.rows)) if (!arg.includes('--only') || `${t.name}@${row}`.includes(val('--only'))) for (let n = 0; n < +val('--games', 40); n++) jobs.push([`${t.name}@${row}`, n + +val('--from', 0)]);
	const res = [];
	await Promise.all(Array.from({ length: +val('--jobs', 6) }, async () => {
		while (jobs.length) res.push(await one(...jobs.shift()));
	}));
	const bad = res.filter(r => !r.ok && !r.skip);
	const by = new Map();
	for (const r of bad) {
		const sig = r.failure ? `${r.failure.kind}: ${r.failure.text.split('\n').slice(0, 2).join(' ').slice(0, 160)}` : `${plain(r.a[r.i])}  <>  ${plain(r.b[r.i])}`;
		by.set(sig, [...(by.get(sig) || []), r.key.slice(6)]);
	}
	const skipped = new Map();
	for (const r of res.filter(x => x.skip)) skipped.set(r.skip.slice(0, 120), (skipped.get(r.skip.slice(0, 120)) || 0) + 1);
	console.log(`${res.filter(r => r.ok).length} of ${res.length} games alike, ${bad.length} differ`);
	for (const [s, k] of skipped) console.log(`  not played ${k}: ${s}`);
	for (const [s, k] of [...by].sort((x, y) => y[1].length - x[1].length)) console.log(`${String(k.length).padStart(4)}  ${s}   [${k.slice(0, 3).join('  ')}]`);
})();
