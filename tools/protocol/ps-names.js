#!/usr/bin/env node
// Dumps the dex names PS's `Teams.unpack` resolves packed names to
// (sim/teams.ts unpackName: `Dex.<table>.get(name).name`), plus each
// species' base species and ability slots ('0', '1', 'H', 'S'), and the
// aliases `get` follows.
// Output: crates/vgc-engine-core/src/ps_names.json.
//
// usage: PS_DIST=<pokemon-showdown>/dist/sim node tools/protocol/ps-names.js [out.json]
'use strict';
const path = require('path');
const fs = require('fs');
const PS = process.env.PS_DIST;
if (!PS) throw new Error('set PS_DIST to a built pokemon-showdown dist/sim');
const { Dex } = require(path.join(PS, 'index.js'));

const OUT = process.argv[2] || path.join(__dirname, '../../crates/vgc-engine-core/src/ps_names.json');
const sorted = obj => Object.fromEntries(Object.entries(obj).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)));

const species = {};
for (const s of Dex.species.all()) {
	const ab = {};
	for (const k of ['0', '1', 'H', 'S']) if (s.abilities[k]) ab[k] = s.abilities[k];
	species[s.id] = [s.name, s.baseSpecies, ab];
	// Cosmetic formes (Alcremie-Salted-Cream ...) are no entries of their own,
	// but Dex.species.get resolves them (sim/dex-species.ts).
	for (const c of s.cosmeticFormes || []) {
		const cs = Dex.species.get(c);
		if (cs.exists && !species[cs.id]) species[cs.id] = [cs.name, cs.baseSpecies, ab];
	}
}
const names = table => sorted(Object.fromEntries(table.all().map(x => [x.id, x.name])));
// An alias counts for a table when it leads to a name of it (sim/dex-*.ts get).
const { Aliases } = require(path.join(PS, '../data/aliases.js'));
const aliases = table => sorted(Object.fromEntries(Object.keys(Aliases).filter(a => {
	const x = table.get(a);
	return x.exists && x.id !== a;
}).map(a => [a, table.get(a).name])));
const out = {
	species: sorted(species),
	items: names(Dex.items),
	abilities: names(Dex.abilities),
	// By key: `hiddenpowerfire` and the like all have the id `hiddenpower`.
	moves: sorted(Object.fromEntries(Object.keys(Dex.data.Moves).map(k => [k, Dex.moves.get(k)]).map(([k, m]) => [k, [m.name, m.type]]))),
	natures: names(Dex.natures),
	speciesAliases: aliases(Dex.species),
	itemsAliases: aliases(Dex.items),
	abilitiesAliases: aliases(Dex.abilities),
	movesAliases: aliases(Dex.moves),
};
fs.writeFileSync(OUT, JSON.stringify(out) + '\n');
console.error(`${Object.keys(species).length} species, ${Object.keys(out.moves).length} moves -> ${OUT}`);
