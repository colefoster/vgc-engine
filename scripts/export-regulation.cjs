// Usage: node scripts/export-regulation.cjs /absolute/path/to/pokemon-showdown FORMAT_ID REVISION OUT
//   e.g. node scripts/export-regulation.cjs ~/ps gen9championsvgc2026regmd <full sha> data/mods/regmd.json
// Species, items, moves and learnsets of a Champions regulation from PS's Dex for that format:
// the format's mod, minus the species and items its ruleset bans.
const fs = require('node:fs');
const [ps, formatId, revision, outPath] = process.argv.slice(2);
if (!ps || !formatId || !/^[0-9a-f]{40}$/.test(revision || '') || !outPath) {
	throw new Error('usage: export-regulation.cjs PS_DIR FORMAT_ID FULL_REVISION OUT');
}
const {Dex} = require(ps);
const format = Dex.formats.get(formatId);
if (!format.exists) throw new Error(`no format ${formatId}`);
const d = Dex.forFormat(format);
const rules = Dex.formats.getRuleTable(format);
const species = d.species.all().filter(s => !s.isNonstandard && !s.battleOnly && !s.isMega && !rules.isBannedSpecies(s));
const learnsets = {};
for (const mon of species) {
	const moves = new Set();
	let s = mon;
	while (s?.exists) {
		for (const id of Object.keys(d.species.getLearnsetData(s.id).learnset || {})) if (!d.moves.get(id).isNonstandard) moves.add(id);
		s = s.prevo ? d.species.get(s.prevo) : null;
	}
	learnsets[mon.id] = [...moves].sort();
}
const out = {
	source: 'smogon/pokemon-showdown', revision, format: format.id,
	species: species.map(s => s.id).sort(),
	items: d.items.all().filter(i => !i.isNonstandard && !rules.isBanned(`item:${i.id}`)).map(i => i.id).sort(),
	moves: d.moves.all().filter(m => !m.isNonstandard).map(m => m.id).sort(),
	learnsets,
};
fs.writeFileSync(outPath, JSON.stringify(out, null, 2) + '\n');
console.log(formatId, 'species', out.species.length, 'items', out.items.length, 'moves', out.moves.length);
