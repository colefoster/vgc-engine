#!/usr/bin/env node
// Compares the engine's hand-written lists, and the flags of its generated dex, with the pinned Showdown, for Gen 9 and for
// each Champions mod. Exits 1 when a name that is legal in one of them is missing or extra, or when a list has moved.
//
//   node tools/lists/check.js [--tables FILE] [--json] [--all]
//
// --tables is the `data_tables.rs` a build wrote (target/release/build/vgc-engine-data-*/out); without it only the lists are
// compared. --all also names the differences no format of these mods can reach.
'use strict';
const fs = require('fs');
const path = require('path');
const { Dex } = require('../allgens/lib/ps.js');
const { groups, table } = require('./source.js');
const LISTS = require('./lists.js');

const SRC = path.resolve(__dirname, '../../crates/vgc-engine-core/src');
const MODS = ['gen9', 'champions', 'championsregmb'];
// Z-Moves and Max Moves are in no table of the engine's core.
const known = x => x.exists && !['CAP', 'Custom', 'LGPE'].includes(x.isNonstandard) && !x.isZ && !x.isMax;
// Metronome also calls what nobody can have (data/moves.ts metronome onHit).
const legal = x => !x.isNonstandard || (x.isNonstandard === 'Unobtainable' && !!x.flags?.metronome);

/** What Showdown says for one kind in one mod: Map id -> { x, legal }. Abilities are legal when a legal species has them. */
function names(dex, kind) {
	if (kind !== 'abilities') return new Map(dex[kind].all().filter(known).map(x => [x.id, { x, legal: legal(x) }]));
	const used = new Set(dex.species.all().filter(legal).flatMap(s => Object.values(s.abilities).map(a => dex.abilities.get(a).id)));
	return new Map(dex.abilities.all().filter(known).map(x => [x.id, { x, legal: used.has(x.id) }]));
}

function diff(mod, { kind, is, allow = () => false, okay = () => false, only = () => true }, mine) {
	const dex = Dex.mod(mod);
	const out = { mod, missing: [], extra: [], unreachable: [] };
	if (!only(dex)) return out;
	for (const [id, { x, legal: can }] of names(dex, kind)) {
		const want = !!is(x, dex);
		if (want === mine(id) || (want ? okay : allow)(x)) continue;
		if (!can) out.unreachable.push(`${want ? '-' : '+'}${id}`);
		else (want ? out.missing : out.extra).push(id);
	}
	return out;
}

function lists(src = SRC) {
	return LISTS.flatMap(l => {
		const found = groups(src, l.file, l.fn).filter(g => g.names.length > 1 && g.names.includes(l.has) && !g.names.includes(l.without));
		if (!found.length) return [{ ...l, at: `${l.file} ${l.fn}`, error: 'the list is not there any more: update tools/lists/lists.js' }];
		return found.map(g => ({ ...l, at: `${l.file}:${g.line}`, mods: MODS.map(m => diff(m, l, id => g.names.includes(id))) }));
	});
}

// The generated dex: column -> Showdown's flag.
const FLAGS = {
	makes_contact: 'contact', is_punch: 'punch', is_bite: 'bite', is_slicing: 'slicing', is_pulse: 'pulse', is_bullet: 'bullet', is_dance: 'dance', is_wind: 'wind',
	is_powder: 'powder', is_sound: 'sound', is_heal: 'heal', is_reflectable: 'reflectable', blocked_by_protect: 'protect', cannot_use_twice: 'cantusetwice',
};
const TABLES = { gen9: 'MOVES', champions: 'MOVES_CHAMPIONS', championsregmb: 'MOVES_CHAMPIONS_MB' };

function tables(file) {
	const text = fs.readFileSync(file, 'utf8');
	const out = Object.entries(FLAGS).map(([column, name]) => ({ kind: 'moves', title: `flags.${name}`, at: `dex table ${column}`, mods: MODS.map(m => {
		const rows = table(text, TABLES[m]);
		// A move the table lacks can't be played at all; that is another matter than its flags.
		return diff(m, { kind: 'moves', is: x => rows.has(x.id) && x.flags[name] }, id => rows.get(id)?.includes(`${column}: true`) ?? false);
	}) }));
	const rows = table(text, 'ITEMS');
	out.push({ kind: 'items', title: 'isBerry', at: 'dex table is_berry', mods: MODS.map(m => diff(m, { kind: 'items', is: x => rows.has(x.id) && x.isBerry }, id => rows.get(id)?.includes('is_berry: true') ?? false)) });
	return out;
}

const bad = r => !!r.error || r.mods.some(m => m.missing.length || m.extra.length);

function main(argv) {
	const at = argv.indexOf('--tables');
	const all = argv.includes('--all');
	const results = [...lists(), ...(at < 0 ? [] : tables(argv[at + 1]))];
	const wrong = results.filter(bad);
	if (argv.includes('--json')) console.log(JSON.stringify(results));
	else {
		for (const r of all ? results : wrong) {
			if (r.error) console.log(`${r.at}: ${r.title}: ${r.error}`);
			for (const m of r.mods || []) {
				const parts = [m.missing.length && `missing ${m.missing.join(', ')}`, m.extra.length && `extra ${m.extra.join(', ')}`,
					all && m.unreachable.length && `not legal: ${m.unreachable.join(', ')}`].filter(Boolean);
				if (parts.length) console.log(`${r.at}: ${r.title}, ${m.mod}: ${parts.join('; ')}`);
			}
		}
		console.log(`${results.length - wrong.length} of ${results.length} lists match Showdown${at < 0 ? ' (the generated dex was not compared: no --tables)' : ''}`);
	}
	return wrong.length ? 1 : 0;
}

module.exports = { lists, tables, bad };
if (require.main === module) process.exitCode = main(process.argv.slice(2));
