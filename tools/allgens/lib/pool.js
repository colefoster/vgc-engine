// The legal pool of a row: every species, with the moves and abilities Showdown's validator lets it have, and
// every legal item. Slow to build, so it is cached in .cache/allgens/.
//
// Some moves and abilities are legal only on an event Pokemon (a fixed nature, IVs, shininess, gender or ability).
// Each move and ability therefore carries a witness: the index of the template (the event's fixed parts) and, for a
// move, the ability it validated with. The team generator falls back to the witness, so nothing legal is unreachable.
'use strict';
const { createHash } = require('crypto');
const fs = require('fs');
const path = require('path');
const { PIN } = require('./ps.js');
const { REPO, ROWS } = require('./rows.js');

const DIR = process.env.ALLGENS_CACHE || path.join(REPO, '.cache/allgens');
const STATS = ['hp', 'atk', 'def', 'spa', 'spd', 'spe'];
const all = n => Object.fromEntries(STATS.map(s => [s, n]));

/** IVs for a gen 1-2 DV spread (0-15 each), with the HP DV the others give. */
function dvs({ atk, def, spe, spc }) {
	const hp = (atk % 2) * 8 + (def % 2) * 4 + (spe % 2) * 2 + (spc % 2);
	return { hp: hp * 2, atk: atk * 2, def: def * 2, spa: spc * 2, spd: spc * 2, spe: spe * 2 };
}

function baseEvs(row) {
	if (row.champions) return { ...all(0), hp: 32, atk: 32, def: 2 };
	if (row.gen <= 2) return all(252);
	return { ...all(0), hp: 252, atk: 252, def: 5 };
}

/** A plain set of the species with a template's fixed parts. */
function witnessSet(row, species, template, ability, moves, item = '') {
	const set = {
		name: row.dex.species.get(species).baseSpecies, species, item, ability, moves: [...moves],
		nature: row.gen <= 2 ? '' : 'Hardy', gender: '', level: row.level || 100, evs: baseEvs(row), ivs: row.gen <= 2 ? all(30) : all(31),
	};
	return Object.assign(set, structuredClone(template));
}

/** The fixed parts of every event of the species (also as the validator sees it) or anything it evolves from, plus a few generic ones. */
function templates(row, species, as) {
	const { dex } = row;
	const out = [{}];
	const add = t => {
		if (!out.some(x => JSON.stringify(x) === JSON.stringify(t))) out.push(t);
	};
	if (row.gen === 2) add({ shiny: true, ivs: dvs({ atk: 14, def: 10, spe: 10, spc: 10 }) });
	if (!species.gender && row.gen >= 3) for (const gender of ['M', 'F']) add({ gender });
	const chain = [];
	for (const one of as) for (let s = one; s && s.exists; s = s.prevo ? dex.species.get(s.prevo) : null) {
		chain.push(s);
		if (s.changesFrom || s.baseSpecies !== s.name) chain.push(dex.species.get(s.changesFrom || s.baseSpecies));
	}
	for (const s of chain) {
		const past = row.natdex && dex.currentMod !== `gen${row.gen}` ? dex.mod(`gen${row.gen}`).species.getLearnsetData(s.id).eventData || [] : [];
		for (const e of [...dex.species.getLearnsetData(s.id).eventData || [], ...past]) {
			if (e.generation > row.gen) continue;
			const t = {};
			if (e.shiny === true) t.shiny = true;
			if (e.gender) t.gender = e.gender;
			if (e.nature) t.nature = e.nature;
			if (e.ivs) t.ivs = { ...all(row.gen <= 2 ? 30 : 31), ...e.ivs };
			else if (row.gen === 2 && e.shiny === true) t.ivs = dvs({ atk: 14, def: 10, spe: 10, spc: 10 });
			if (e.pokeball) t.pokeball = e.pokeball;
			if ((row.gen === 3 || row.gen === 4) && e.level === 100) t.evs = { ...all(80), hp: 100 };
			add(t);
		}
	}
	return out;
}

function build(row) {
	const { dex, validator, gen } = row;
	const problems = (set) => validator.validateSet(set, {});
	const allMoves = dex.moves.all().filter(m => row.allows(m) && !m.isZ && !m.isMax && (m.id !== 'hiddenpower' || m.name === 'Hidden Power') && m.id !== 'struggle');
	const moveNames = [];
	const moveIndex = new Map();
	const idx = name => {
		if (!moveIndex.has(name)) moveIndex.set(name, moveNames.push(name) - 1);
		return moveIndex.get(name);
	};
	// National Dex has a learnset check of its own (sim/team-validator.ts validateMoves).
	const canLearn = (row.rules.checkCanLearn && row.rules.checkCanLearn[0]) || validator.checkCanLearn;
	const species = [];
	const rejected = [];
	for (const s of dex.species.all()) {
		if (!row.allows(s) || s.battleOnly || s.isMega || s.isPrimal || s.name.endsWith('-Gmax')) continue;
		const abilities = gen <= 2 ? ['No Ability'] : [...new Set(Object.values(s.abilities))];
		const items = s.requiredItems || [''];
		const as = [...new Set([s, ...abilities.map(a => validator.getValidationSpecies(witnessSet(row, s.name, {}, a, [])).outOfBattleSpecies)])];
		const temps = templates(row, s, as);
		if (s.id.startsWith('unown') && gen === 2) temps.splice(0, temps.length, { ivs: unownIvs(s.forme || 'A') });
		// The validator's own learnset check picks what to try, for each species it checks the set as: Rockruff with Own Tempo
		// counts as Dusk Rockruff. Showdown's list, getMovePool, leaves out some legal moves (Alolan Raichu's Volt Tackle).
		const forms = as.map(x => [x, dex.species.getMovePool(x.id, row.natdex)]);
		const plain = witnessSet(row, s.name, {}, abilities[0], []);
		const candidates = allMoves.filter(m => forms.some(([x, learn]) => learn.has(m.id) || learn.has('sketch') || !canLearn.call(validator, m, x, validator.allSources(x), plain)));
		if (s.requiredMove) candidates.sort((a, b) => (b.name === s.requiredMove) - (a.name === s.requiredMove));
		const must = s.requiredMove ? [s.requiredMove] : [];
		const legalMoves = [];
		const why = new Map();
		for (const m of candidates) {
			let found = null;
			for (let t = 0; t < temps.length && !found; t++) {
				for (let a = 0; a < abilities.length && !found; a++) {
					const moves = must.includes(m.name) ? must : [...must, m.name];
					const bad = problems(witnessSet(row, s.name, temps[t], abilities[a], moves, items[0]));
					if (!bad) found = [idx(m.name), t, a];
					else if (!t && !a) why.set(m.name, bad[0]);
				}
			}
			if (found) legalMoves.push(found);
		}
		if (!legalMoves.length) {
			rejected.push([s.name, [...why.values()][0] || 'learns no legal move']);
			continue;
		}
		const legalAbilities = [];
		for (let a = 0; a < abilities.length; a++) {
			let hit = legalMoves.find(m => m[2] === a);
			for (let t = 0; t < temps.length && !hit; t++) {
				for (const m of legalMoves) {
					const moves = [...new Set([...must, moveNames[m[0]]])];
					if (!problems(witnessSet(row, s.name, temps[t], abilities[a], moves, items[0]))) { hit = [m[0], t, a]; break; }
				}
			}
			if (hit) legalAbilities.push([abilities[a], hit[0], hit[1]]);
		}
		// Templates nothing needs are dropped; indices are remapped.
		const used = [...new Set([0, ...legalMoves.map(m => m[1]), ...legalAbilities.map(a => a[2])])].sort((a, b) => a - b);
		const cosmetic = (s.cosmeticFormes || []).filter(name =>
			!problems(witnessSet(row, name, temps[legalMoves[0][1]], abilities[legalMoves[0][2]], [...new Set([...must, moveNames[legalMoves[0][0]]])], items[0])));
		species.push({
			name: s.name, num: s.num, abilityNames: abilities,
			...(s.requiredItems ? { items } : {}), ...(must.length ? { must } : {}), ...(cosmetic.length ? { cosmetic } : {}),
			...(s.canGigantamax && gen === 8 ? { gmax: true } : {}),
			templates: used.map(t => temps[t]),
			moves: legalMoves.map(([m, t, a]) => [m, used.indexOf(t), a]),
			abilities: legalAbilities.map(([a, m, t]) => [a, m, used.indexOf(t)]),
		});
	}
	const items = gen === 1 ? [] : legalItems(row, species, moveNames);
	return { made: made(row), row: row.id, format: row.format, showdown: PIN, moves: moveNames, items, species, rejected };
}

/** DVs that give an Unown letter in gen 2 (sim/team-validator.ts, validateForme). */
function unownIvs(letter) {
	const want = letter === '!' || letter === '?' ? 0 : letter.charCodeAt(0) - 65;
	for (let n = 255; n >= 0; n--) {
		if (Math.floor(n / 10) !== want) continue;
		const two = shift => ((n >> shift) & 3) << 1 | 1;
		return dvs({ atk: two(6), def: two(4), spe: two(2), spc: two(0) });
	}
	throw new Error(`Unown ${letter}`);
}

/** Items some legal set can hold: tried on a plain species, then on the item's own species. */
function legalItems(row, species, moveNames) {
	const { dex, validator } = row;
	const byName = new Map(species.map(s => [s.name, s]));
	const ok = (entry, item) => {
		const [m, t, a] = entry.moves[0];
		return !validator.validateSet(witnessSet(row, entry.name, entry.templates[t], entry.abilityNames[a], [...new Set([...(entry.must || []), moveNames[m]])], item), {});
	};
	const plain = species.filter(s => !s.items && !s.must).slice(0, 3);
	return dex.items.all().filter(row.allows).filter(i => {
		if (plain.some(s => ok(s, i.name))) return true;
		const own = [...(i.itemUser || []), ...Object.keys(i.megaStone || {}), ...species.filter(s => s.items && s.items.includes(i.name)).map(s => s.name)];
		return own.some(name => byName.has(name) && ok(byName.get(name), i.name));
	}).map(i => i.name);
}

/** What a pool depends on: the pin, this file, rows.js and the row. */
const made = row => {
	const hash = createHash('sha256').update(PIN).update(JSON.stringify(ROWS.find(r => r.id === row.id)));
	for (const f of ['pool.js', 'rows.js']) hash.update(fs.readFileSync(path.join(__dirname, f)));
	return hash.digest('hex').slice(0, 12);
};
const file = row => path.join(DIR, `pool-${row.id}-${made(row)}.json`);

function loadPool(row) {
	const f = file(row);
	if (!fs.existsSync(f)) {
		const pool = build(row);
		fs.mkdirSync(DIR, { recursive: true });
		fs.writeFileSync(`${f}.${process.pid}`, JSON.stringify(pool));
		fs.renameSync(`${f}.${process.pid}`, f);
		const old = new RegExp(`^pool-${row.id}-(?!${made(row)})[-\\w]+\\.json$`);
		// A process with another version of the tool may be using its own right now, so only what is a day old goes.
		for (const x of fs.readdirSync(DIR)) {
			const stat = old.test(x) && fs.statSync(path.join(DIR, x), { throwIfNoEntry: false });
			if (stat && Date.now() - stat.mtimeMs > 86400e3) fs.rmSync(path.join(DIR, x), { force: true });
		}
	}
	const text = fs.readFileSync(f, 'utf8');
	const pool = JSON.parse(text);
	if (pool.made !== made(row)) throw new Error(`${f} was built for something else; delete it`);
	// Of what is in the pool, so that it only changes when a game could.
	pool.sha = createHash('sha256').update(JSON.stringify({ ...pool, made: '' })).digest('hex').slice(0, 12);
	return pool;
}

module.exports = { build, dvs, file, loadPool, STATS, unownIvs, witnessSet, CACHE: DIR };
