// What a row allows against what a batch put on teams and exercised.
//   on a team  a set had it
//   exercised  a species or forme: it was on the field at some decision; a move: it has a |move| line; an ability or item:
//              some of its code had an effect (handlers.js), or the log named it. Being on the field is not enough.
'use strict';
const { universe } = require('./handlers.js');
const { loadPool } = require('./pool.js');
const { loadRow } = require('./rows.js');

/** The names a row allows, by kind, with the formes and moves that only exist in battle. */
function legal(rowId) {
	const row = loadRow(rowId);
	const pool = loadPool(row);
	const { dex, gen } = row;
	const names = new Set(pool.species.map(s => s.name));
	const itemSet = new Set(pool.items);
	const moveSet = new Set(pool.moves);
	const abilitySet = new Set(pool.species.flatMap(s => s.abilities.map(a => a[0])));
	const formes = dex.species.all().filter(s => {
		if (!s.exists || names.has(s.name)) return false;
		if (s.name.endsWith('-Gmax')) return gen === 8 && names.has(s.baseSpecies) && !s.gmaxUnreleased || gen === 8 && names.has(s.changesFrom);
		if (!row.allows(s)) return false;
		if (!(s.battleOnly || s.isMega || s.isPrimal)) return false;
		const from = [s.battleOnly || s.changesFrom || s.baseSpecies].flat();
		return from.some(n => names.has(n)) && (!s.requiredItems || s.requiredItems.some(i => itemSet.has(i))) &&
			(!s.requiredMove || moveSet.has(s.requiredMove)) && (!s.requiredAbility || abilitySet.has(s.requiredAbility));
	}).map(s => s.name);
	const zMoves = gen === 7 ? dex.moves.all().filter(m => m.isZ && itemSet.has(dex.items.get(m.isZ).name)).map(m => m.name) : [];
	const gmax = new Set(formes.filter(f => f.endsWith('-Gmax')).map(f => dex.species.get(f).baseSpecies));
	const maxMoves = gen === 8 ? dex.moves.all().filter(m => m.isMax && (m.isMax === true ? !m.isNonstandard : [...gmax].some(b => b === m.isMax || dex.species.get(m.isMax).baseSpecies === b))).map(m => m.name) : [];
	const formeAbilities = gen <= 2 ? [] : [...new Set(formes.flatMap(f => Object.values(dex.species.get(f).abilities)))].filter(a => a && !abilitySet.has(a));
	return {
		species: [...names], moves: pool.moves, abilities: gen <= 2 ? [] : [...abilitySet], items: pool.items,
		formes, formeAbilities, zMoves, maxMoves,
	};
}

/** { kinds: { kind: { legal, onTeams, exercised, never: [names] } }, mechanics: { mega: games' count, ... } } */
function summarize(rowId, coverage) {
	const all = legal(rowId);
	const { dex } = loadRow(rowId);
	const { team = {}, played = {}, shown = {}, handlers } = coverage;
	const acted = new Set(Object.keys((handlers && handlers.acted) || {}).map(h => h.split('.')[0]));
	const named = (kind, api) => n => (shown[kind] || {})[n] > 0 || acted.has(`${kind === 'items' ? 'item' : 'ability'}:${dex[api].get(n).id}`);
	const tests = {
		species: n => (played.species || {})[n] > 0, moves: n => (played.moves || {})[n] > 0,
		abilities: named('abilities', 'abilities'), items: named('items', 'items'),
	};
	const like = { formes: 'species', formeAbilities: 'abilities', zMoves: 'moves', maxMoves: 'moves' };
	const kinds = {};
	for (const [kind, names] of Object.entries(all)) {
		if (!names.length) continue;
		const test = tests[like[kind] || kind];
		kinds[kind] = {
			legal: names.length, ...(like[kind] ? {} : { onTeams: names.filter(n => (team[kind] || {})[n] > 0).length }),
			exercised: names.filter(test).length, never: names.filter(n => !test(n)),
		};
	}
	return { kinds, mechanics: played.mechanics || {} };
}

/** Handler coverage of a batch: { total, called, acted, never, calledOnly } over the row's legal effects. */
function summarizeHandlers(rowId, { called, acted }) {
	const all = universe(loadRow(rowId), legal(rowId));
	return {
		total: all.length, called: all.filter(h => called[h]).length, acted: all.filter(h => acted[h]).length,
		never: all.filter(h => !called[h]), calledOnly: all.filter(h => called[h] && !acted[h]),
		// Statuses, weather and other conditions with their own table entry, which no legal list names.
		conditions: Object.keys(called).filter(h => h.startsWith('condition:')).length,
	};
}

module.exports = { legal, summarize, summarizeHandlers };
