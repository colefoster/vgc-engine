// Random legal teams. In games of the 'uniform' part, species, ability, moves and item are each uniform over what is legal
// for the Pokemon. The 'mechanics' part leans on items that go with the species, so that Megas, Z-Moves and signature
// items get played. Species are uniform over the pool in both; each set then draws one anchor move uniformly from
// that species' legal moves, the other moves, the ability, item, nature, EVs, IVs, level, gender, shininess and
// happiness, and is kept only if Showdown's validator accepts it. A refused draw is redrawn around the same anchor, ever
// closer to the anchor's witness (pool.js), so a move that only an event Pokemon can have is as likely as any other.
'use strict';
const { dvs, STATS, unownIvs, witnessSet } = require('./pool.js');

const HP_TYPES = ['Bug', 'Dark', 'Dragon', 'Electric', 'Fighting', 'Fire', 'Flying', 'Ghost', 'Grass', 'Ground', 'Ice', 'Poison', 'Psychic', 'Rock', 'Steel', 'Water'];
const NICKNAMES = ['Sparky', 'bob', 'X', '12345', "O'Malley", 'Mr. Fluff', 'a-b_c!', 'Sir Bites-a-Lot', 'The Last Straw', 'ÉCLAIR', 'Ñandú', 'ニャンコ', '달콤이', 'Blaze🔥', 'p2a: Fake', '100/100'];
const zero = () => Object.fromEntries(STATS.map(s => [s, 0]));

function randomEvs(row, rng) {
	const out = zero();
	if (row.champions) {
		for (let left = 66; left > 0 && !STATS.every(s => out[s] === 32);) {
			const s = rng.pick(STATS);
			const add = Math.min(left, 1 + rng.int(16), 32 - out[s]);
			out[s] += add;
			left -= add;
		}
		return out;
	}
	if (row.gen <= 2) {
		for (const s of STATS) out[s] = rng.chance(0.6) ? 252 : rng.int(256);
		out.spd = out.spa;
		return out;
	}
	const total = rng.chance(0.85) ? 510 : 1 + rng.int(510);
	for (let left = total; left > 0;) {
		const s = rng.pick(STATS);
		const add = Math.min(left, rng.chance(0.3) ? 252 : 1 + rng.int(128), 252 - out[s]);
		out[s] += add;
		left -= add;
	}
	return out;
}

function randomIvs(row, rng) {
	if (row.gen <= 2) {
		const dv = () => (rng.chance(0.6) ? 15 : rng.int(16));
		return dvs({ atk: dv(), def: dv(), spe: dv(), spc: dv() });
	}
	const out = Object.fromEntries(STATS.map(s => [s, 31]));
	if (row.champions) return out;
	const roll = rng.next();
	if (roll < 0.25) for (const s of STATS) out[s] = rng.int(32);
	else if (roll < 0.5) for (const s of rng.shuffle(STATS).slice(0, 1 + rng.int(2))) out[s] = rng.chance(0.5) ? 0 : rng.int(32);
	return out;
}

/** Items that do something for this species or these moves; drawn first now and then, so signature items get played. */
function relevantItems(row, pool, entry, moves) {
	const { dex } = row;
	const species = dex.species.get(entry.name);
	const types = new Set(moves.map(m => dex.moves.get(m)).filter(m => m.category !== 'Status' || m.zMove).map(m => m.type));
	const names = new Set([entry.name, species.baseSpecies]);
	return pool.itemData.filter(i =>
		(i.itemUser && i.itemUser.some(u => dex.species.get(u).baseSpecies === species.baseSpecies) && (!i.zMoveFrom || moves.includes(i.zMoveFrom))) ||
		(i.megaStone && Object.keys(i.megaStone).some(u => names.has(u))) ||
		(i.zMoveType && types.has(i.zMoveType) && i.zMove === true)).map(i => i.name);
}

/** The pool's lookups that JSON doesn't hold. */
function prepare(row, pool) {
	pool.itemData = pool.items.map(name => row.dex.items.get(name));
	pool.natures = row.dex.natures.all().map(n => n.name);
	pool.teraTypes = row.dex.types.all().filter(t => t.exists && !t.isNonstandard).map(t => t.name);
	pool.hpTypes = HP_TYPES;
	return pool;
}

/** options.force ({ move, ability, item, gmax }) builds the set around those; null when no such set is legal. */
function randomSet(row, pool, rng, entry, itemsLeft, options = {}) {
	const { gen, dex, validator } = row;
	const force = options.force || {};
	const own = force.move ? entry.moves.filter(m => pool.moves[m[0]] === force.move) : entry.moves;
	const held = force.ability && entry.abilities.find(a => a[0] === force.ability);
	let anchor = rng.pick(own);
	// A signature Z-Move needs one species, move and item at once, so now and then the set is built around it.
	const signature = gen === 7 && !options.uniform && !options.force && rng.chance(0.25) ? pool.itemData.filter(i => i.zMoveFrom && i.itemUser &&
		i.itemUser.some(u => dex.species.get(u).baseSpecies === dex.species.get(entry.name).baseSpecies) && entry.moves.some(m => pool.moves[m[0]] === i.zMoveFrom)) : [];
	const crystal = signature.length ? rng.pick(signature) : null;
	if (crystal) anchor = entry.moves.find(m => pool.moves[m[0]] === crystal.zMoveFrom);
	const must = entry.must || [];
	for (let attempt = 0; attempt < 24; attempt++) {
		const strict = attempt >= 10; // the anchor's witness, with random extra moves
		const bare = attempt >= 20; // the witness alone, which validated when the pool was built
		if (strict && held && !force.move) anchor = [held[1], held[2], entry.abilityNames.indexOf(held[0])];
		const template = entry.templates[anchor[1]];
		const moves = [...new Set([...must, pool.moves[anchor[0]]])];
		const others = entry.moves.filter(m => m[1] === 0 || m[1] === anchor[1]).map(m => pool.moves[m[0]]).filter(m => !moves.includes(m));
		const size = bare ? 0 : Math.max(1, 4 - Math.floor(attempt / 5));
		while (moves.length < size && others.length) moves.push(...others.splice(rng.int(others.length), 1));
		const ability = held ? held[0] : strict ? entry.abilityNames[anchor[2]] : rng.pick(entry.abilities)[0];
		let item = '';
		if (entry.items) item = rng.pick(entry.items);
		else if (force.item) item = force.item;
		else if (crystal && !strict) item = crystal.name;
		else if (options.uniform) item = bare ? '' : pool.items[rng.int(pool.items.length + 1)] || ''; // one of them is no item
		else if (pool.items.length && !bare && !rng.chance(0.04)) {
			const made = rng.chance(0.4) ? relevantItems(row, pool, entry, moves) : [];
			item = rng.pick(made.length ? made : pool.items);
		}
		if (item && itemsLeft && itemsLeft.has(item)) {
			if (entry.items || force.item) return null;
			continue;
		}
		const set = witnessSet(row, entry.name, {}, ability, rng.shuffle(moves), item);
		if (!bare) {
			if (entry.cosmetic && !options.plain && rng.chance(0.5)) set.species = rng.pick(entry.cosmetic);
			if (gen >= 3) set.nature = rng.pick(pool.natures);
			set.evs = randomEvs(row, rng);
			if (!row.level) set.level = strict || rng.chance(0.75) ? 100 : rng.chance(0.4) ? 50 : 1 + rng.int(100);
			if (!row.level && set.level === 50 && Object.values(set.evs).reduce((a, b) => a + b) % 4 === 0) set.evs.hp += set.evs.hp ? -1 : 1;
			if (gen >= 6 || (gen >= 3 && rng.chance(0.5))) set.gender = rng.pick(['', 'M', 'F']);
			if (gen >= 3 && !options.plain && rng.chance(0.03)) set.shiny = true;
			if (!options.plain && !options.force && rng.chance(0.1)) set.name = rng.pick(NICKNAMES);
			if (gen >= 2 && gen <= 7 && rng.chance(0.2)) set.happiness = rng.int(256);
		}
		if (!strict) {
			set.ivs = randomIvs(row, rng);
			const hp = set.moves.indexOf('Hidden Power');
			if (hp >= 0 && gen >= 3 && rng.chance(0.7)) {
				const type = rng.pick(pool.hpTypes);
				set.moves[hp] = `Hidden Power ${type}`;
				set.ivs = { ...witnessSet(row, entry.name, {}, '', []).ivs, ...dex.types.get(type).HPivs };
			}
		}
		if (gen === 2) {
			if (entry.name === 'Unown' && !strict) {
				const letter = rng.int(26);
				set.species = letter ? `Unown-${String.fromCharCode(65 + letter)}` : 'Unown';
				set.ivs = unownIvs(String.fromCharCode(65 + letter));
			}
			const [a, d, s, c] = ['atk', 'def', 'spe', 'spa'].map(k => set.ivs[k] >> 1);
			if (d === 10 && s === 10 && c === 10 && a % 4 >= 2) set.shiny = true;
		}
		if (gen === 8) {
			if (entry.gmax && (force.gmax || rng.chance(options.uniform ? 0.5 : 0.6))) set.gigantamax = true;
			set.dynamaxLevel = rng.chance(0.7) ? 10 : rng.int(11);
		}
		if (gen === 9 && !row.champions) set.teraType = dex.species.get(entry.name).requiredTeraType || rng.pick(pool.teraTypes);
		if (attempt >= 5 || rng.chance(0.5)) Object.assign(set, structuredClone(template));
		if (!validator.validateSet(set, {})) return set;
	}
	if (options.force) return null;
	throw new Error(`${row.id}: ${entry.name} with ${pool.moves[anchor[0]]} is in the pool but no set with it is legal`);
}

/**
 * options.want (want.js) draws a wanted mechanic for a team slot with probability options.wantP; options.lead makes the
 * first slot one. options.size is the team size. None of them is for scoring.
 */
function randomTeam(row, pool, rng, options) {
	// One team in ten is smaller, where the format allows it.
	const least = Math.max(row.rules.minTeamSize || 1, row.rules.pickedTeamSize || 1);
	const size = options.size || (least < 6 && rng.chance(0.1) ? least + rng.int(6 - least) : 6);
	for (let tries = 0; tries < 200; tries++) {
		const team = [];
		const nums = new Set();
		const items = row.itemClause ? new Set() : null;
		for (let guard = 0; team.length < size && guard < 500; guard++) {
			const wanted = options.want && ((options.lead && !team.length) || rng.chance(options.wantP || 0)) ? options.want(rng) : null;
			const entry = wanted ? wanted.entry : rng.pick(pool.species);
			if (row.speciesClause && nums.has(entry.num)) continue;
			const set = randomSet(row, pool, rng, entry, items, wanted ? { ...options, force: wanted.force } : options);
			if (!set) continue; // its required item is taken, under Item Clause
			nums.add(entry.num);
			if (items && set.item) items.add(set.item);
			team.push(set);
		}
		if (!row.validator.validateTeam(team)) return team;
	}
	throw new Error(`${row.id}: 200 random teams in a row were not legal`);
}

module.exports = { prepare, randomSet, randomTeam };
