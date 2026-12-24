// What a row allows against what a batch put on teams and actually played.
//   on a team  a set had it
//   played     a species, ability or item: on an active Pokemon at some decision (once per Pokemon per game);
//              a move: a |move| line
//   shown      an ability or item the log named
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

/** { kind: { legal, onTeams, played, never: [names] } } */
function summarize(rowId, coverage) {
	const all = legal(rowId);
	const { team = {}, played = {} } = coverage;
	const table = { formes: ['species', false], formeAbilities: ['abilities', false], zMoves: ['moves', false], maxMoves: ['moves', false] };
	const out = {};
	for (const [kind, names] of Object.entries(all)) {
		if (!names.length) continue;
		const [key, teamed] = table[kind] || [kind, true];
		const has = (t, n) => (t[key] || {})[n] > 0;
		out[kind] = {
			legal: names.length,
			...(teamed ? { onTeams: names.filter(n => has(team, n)).length } : {}),
			played: names.filter(n => has(played, n)).length,
			never: names.filter(n => !has(played, n)),
		};
	}
	return out;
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
