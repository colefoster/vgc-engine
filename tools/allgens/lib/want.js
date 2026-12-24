// Turns the name of a mechanic into ways to put it on a team: `move:surf`, `ability:drizzle`, `item:sitrusberry`, or a
// handler of one (`ability:drizzle.onStart`). For development batches and scenarios only.
'use strict';
const { legal } = require('./coverage.js');

/** want(rng) -> { entry, force } for one of the names, or null when none of them can be on a team in this row. */
function wanted(row, pool, names) {
	const { dex } = row;
	const all = legal(row.id);
	const bySpecies = new Map(pool.species.map(s => [s.name, s]));
	const withMove = move => pool.species.filter(s => s.moves.some(m => pool.moves[m[0]] === move));
	const focus = new Set();
	const makers = [];
	const problems = [];
	for (const full of names) {
		const [, kind, id] = /^(\w+):([^.]+)/.exec(full) || [];
		if (kind === 'move') {
			const move = dex.moves.get(id);
			focus.add(move.id);
			if (pool.moves.includes(move.name)) {
				const holders = withMove(move.name);
				makers.push(rng => ({ entry: rng.pick(holders), force: { move: move.name } }));
				continue;
			}
			if (all.zMoves.includes(move.name)) {
				const item = dex.items.get(move.isZ);
				const bases = pool.moves.filter(m => (item.zMoveFrom ? m === item.zMoveFrom : dex.moves.get(m).type === item.zMoveType && dex.moves.get(m).category !== 'Status'));
				// Ultra Necrozma is only reached in battle, so its users are the formes it comes from.
				const users = item.itemUser && item.itemUser.flatMap(u => [u, dex.species.get(u).battleOnly || []].flat());
				const holders = users ? pool.species.filter(s => users.includes(s.name)) : pool.species;
				const pairs = holders.map(entry => [entry, bases.filter(b => entry.moves.some(m => pool.moves[m[0]] === b))]).filter(p => p[1].length);
				if (pairs.length) {
					makers.push(rng => {
						const [entry, moves] = rng.pick(pairs);
						return { entry, force: { move: rng.pick(moves), item: item.name } };
					});
					continue;
				}
			}
			if (all.maxMoves.includes(move.name)) {
				const giga = typeof move.isMax === 'string';
				const right = m => (move.id === 'maxguard' ? dex.moves.get(m).category === 'Status' : dex.moves.get(m).category !== 'Status' && dex.moves.get(m).type === move.type);
				const pairs = pool.species.filter(s => !giga || s.gmax && dex.species.get(s.name).canGigantamax === move.name)
					.map(entry => [entry, entry.moves.map(m => pool.moves[m[0]]).filter(right)]).filter(p => p[1].length);
				if (pairs.length) {
					makers.push(rng => {
						const [entry, moves] = rng.pick(pairs);
						return { entry, force: { move: rng.pick(moves), gmax: giga } };
					});
					continue;
				}
			}
		} else if (kind === 'ability') {
			const { name } = dex.abilities.get(id);
			const holders = pool.species.filter(s => s.abilities.some(a => a[0] === name)).map(entry => ({ entry, force: { ability: name } }));
			// A Mega's or another battle forme's ability: its base, with what brings the forme out.
			for (const f of all.formes.map(x => dex.species.get(x))) {
				if (!Object.values(f.abilities).includes(name)) continue;
				for (const base of [f.battleOnly || f.changesFrom || f.baseSpecies].flat()) {
					const entry = bySpecies.get(base) || pool.species.find(s => s.name === f.baseSpecies);
					if (!entry) continue;
					const item = !entry.items && f.requiredItems && f.requiredItems.find(i => pool.items.includes(i));
					holders.push({ entry, force: { ...(item ? { item } : {}), ...(f.requiredMove ? { move: f.requiredMove } : {}), ...(f.requiredAbility ? { ability: f.requiredAbility } : {}) } });
				}
			}
			if (holders.length) {
				makers.push(rng => rng.pick(holders));
				continue;
			}
		} else if (kind === 'item') {
			const item = dex.items.get(id);
			if (pool.items.includes(item.name)) {
				const users = pool.species.filter(s => s.items ? s.items.includes(item.name) : (item.itemUser || Object.keys(item.megaStone || {})).includes(s.name));
				const free = pool.species.filter(s => !s.items);
				makers.push(rng => ({ entry: rng.pick(users.length ? users : free), force: { item: item.name } }));
				continue;
			}
		}
		problems.push(full);
	}
	return { want: makers.length ? rng => rng.pick(makers)(rng) : null, focus, problems };
}

/** A batch's options as playGame takes them. */
function gameOptions(row, pool, { plain, want, part }) {
	return { plain, uniform: part === 'uniform', ...(want ? { ...wanted(row, pool, want), wantP: 0.6 } : {}) };
}

module.exports = { gameOptions, wanted };
