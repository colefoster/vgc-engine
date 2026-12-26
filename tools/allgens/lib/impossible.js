// impossible.json: abilities that a row's legal() names, because a forme that only exists in battle has them and
// Showdown allows the forme by name, but that no legal team can ever have in play. A row needs no scenario for these, as
// long as proof() finds nothing wrong. It asks Showdown's own code at the pin, in three parts:
//   sets     the row's validator refuses the ability on every species and forme there is, or puts another in its place,
//            and never lets through a set of a forme that has it
//   code     every place in sim/, and in the data and rules the row uses, that gives a Pokemon an ability or a forme. One
//            that names it outright is looked up. The others are in impossible.json, each with why it can't be one of
//            these; a place that is not there, or an entry that no longer fits, is a fault. The formes that have these
//            abilities come only from terastallize(), and no Pokemon of the row can Terastallize
//   games    legal teams of the species that would turn into them, with everything that copies, swaps or passes on an
//            ability, whose players also ask to Terastallize: no Pokemon ever has the ability or the forme
// What it does not cover: a battle that didn't start from teams the validator let through, code that writes to a Pokemon
// in a way WRITES doesn't match (the games would have to show it), and any other Showdown or format than the row's.
'use strict';
const fs = require('fs');
const path = require('path');
const { legal } = require('./coverage.js');
const { loadPool, witnessSet } = require('./pool.js');
const { BattleStream, PS_DIR, Teams } = require('./ps.js');
const { Rng } = require('./rng.js');
const { loadRow } = require('./rows.js');
const { prepare, randomTeam } = require('./team.js');
const { wanted } = require('./want.js');

const { names: LIST, writes: KNOWN } = require('../impossible.json');
const SIM = path.join(PS_DIR, 'dist/sim');
const GAMES = 300;

/** The species and formes, legal or not, that have one of the abilities. */
const holders = (dex, ids) => dex.species.all().filter(s => Object.values(s.abilities).some(a => ids.has(dex.abilities.get(a).id)));

/** What a player could send in for a species: its witness when it is in the pool, or else its own item, move and Tera type. */
function plainSet(row, pool, s, entry) {
	if (entry) {
		const [m, t, a] = entry.moves[0];
		return witnessSet(row, s.name, entry.templates[t], entry.abilityNames[a], [...new Set([...entry.must || [], pool.moves[m]])], (entry.items || [''])[0]);
	}
	const base = pool.species.find(e => e.name === [s.battleOnly || s.changesFrom || s.baseSpecies].flat()[0]);
	const moves = s.requiredMove ? [s.requiredMove] : base ? [pool.moves[base.moves[0][0]]] : ['Tackle'];
	return { ...witnessSet(row, s.name, {}, Object.values(s.abilities)[0], moves, (s.requiredItems || [''])[0]), ...(s.requiredTeraType ? { teraType: s.requiredTeraType } : {}) };
}

/** The validator, asked about every species and forme with each of the abilities. */
function sets(row, ids, formes) {
	const { dex, validator } = row;
	const pool = loadPool(row);
	const wrong = [];
	const known = new Map(pool.species.map(e => [e.name, e]));
	const formeNames = new Set(formes.map(s => s.name));
	let asked = 0;
	for (const rule of ['obtainableabilities', 'obtainableformes']) if (!row.rules.has(rule)) wrong.push(`the row doesn't have the rule ${rule}`);
	// The validator looks at the ability alone, whatever the rest of the set, so one set a species will do.
	const ask = (set, what) => {
		asked++;
		const said = validator.validateSet(set, {});
		if (!said && ids.has(dex.abilities.get(set.ability).id)) wrong.push(`the validator lets ${what} have ${set.ability}`);
		if (!said && formeNames.has(dex.species.get(set.species).name)) wrong.push(`the validator lets ${what} start as ${set.species}`);
		return said;
	};
	const all = dex.species.all();
	for (const s of [...all, ...all.flatMap(x => (x.cosmeticFormes || []).map(n => dex.species.get(n)))]) {
		const entry = known.get(s.name);
		if (entry && ask(plainSet(row, pool, s, entry), s.name)) wrong.push(`the pool's own set of ${s.name} is refused`);
		for (const id of ids) {
			const { name } = dex.abilities.get(id);
			const said = ask({ ...plainSet(row, pool, s, entry), ability: name }, s.name);
			// For a legal set the ability has to be the reason, not something else about the set.
			if (entry && said && !said.some(x => x.endsWith(`can't have ${name}.`))) wrong.push(`${s.name} with ${name} is refused for something else: ${said[0]}`);
		}
	}
	for (const s of formes) if (!s.battleOnly) wrong.push(`${s.name} is not a forme that only exists in battle`);
	return { wrong, asked };
}

const WRITES = /\.(ability|baseAbility|species|baseSpecies|canTerastallize|terastallized|canMegaEvo[XY]?|canUltraBurst)\s*=(?![=>])|\.(setAbility|formeChange|setSpecies|transformInto|terastallize)\(/;
const OUTRIGHT = /\.(setAbility|formeChange|setSpecies)\("([^"]*)"\s*[,)]/;

/** The code a battle of the row can go through: [where, line], from sim/ and from its dex, as the mods leave it. */
function code(row) {
	const out = [];
	const put = (where, text) => { for (const line of text.split('\n')) out.push([where, line.trim()]); };
	// Not what reads teams and data before a battle: sets() runs the validator itself, on what comes out of it.
	for (const f of fs.readdirSync(SIM).filter(x => x.endsWith('.js') && !/^(dex.*|teams|team-validator)\.js$/.test(x)).sort()) put(`sim/${f}`, fs.readFileSync(path.join(SIM, f), 'utf8'));
	const walk = (where, data, depth = 0) => {
		for (const [k, v] of Object.entries(data || {})) {
			if (typeof v === 'function') put(`${where}.${k}`, `${v}`);
			else if (v && typeof v === 'object' && depth < 6) walk(`${where}.${k}`, v, depth + 1);
		}
	};
	const { data } = row.dex;
	for (const t of ['Abilities', 'Conditions', 'Items', 'Moves', 'Scripts']) walk(t, data[t]);
	for (const rule of row.rules.keys()) if (data.Rulesets[rule]) walk(`Rulesets.${rule}`, data.Rulesets[rule]);
	walk('Format', row.psFormat);
	return out;
}

/** Every place that gives a Pokemon an ability or a forme, or lets it Terastallize. */
function places(row, ids, formes, list = KNOWN) {
	const { dex } = row;
	const wrong = [];
	const lines = code(row);
	const formeIds = new Set(formes.map(s => s.id));
	const used = new Set();
	const explained = (where, line) => {
		const i = list.findIndex(([w, text, why]) => w === where && text === line && why);
		if (i >= 0) used.add(i);
		return i >= 0;
	};
	// A comparison with a forme's name doesn't make one.
	const names = line => {
		const rest = line.replace(/[!=]== "[^"]*"|^case "[^"]*":/g, '');
		return [...ids].some(id => new RegExp(`\\b${id}\\b`).test(rest) || rest.includes(dex.abilities.get(id).name)) || formes.some(s => new RegExp(`\\b${s.id}\\b`).test(rest) || rest.includes(s.name));
	};
	let found = 0;
	for (const [where, line] of lines) {
		if (line.startsWith('//')) continue;
		if (WRITES.test(line)) {
			found++;
			const told = explained(where, line);
			const [, call, to] = OUTRIGHT.exec(line) || [];
			// One write on the line, to a name it gives itself.
			if (call && line.match(new RegExp(WRITES, 'g')).length === 1) {
				if (call === 'setAbility' ? !ids.has(dex.abilities.get(to).id) : !formeIds.has(dex.species.get(to).id)) continue;
			}
			if (!told) wrong.push(`${where} is not explained: ${line}`);
		} else if (names(line)) {
			// Their own handlers ask for the forme. Anything else that names one could make one.
			if (![...ids].some(id => where.startsWith(`Abilities.${id}.`)) && !explained(where, line)) wrong.push(`${where} names one: ${line}`);
		}
	}
	const here = new Set(lines.map(l => l[0]));
	list.forEach(([where, line], i) => {
		// Another row's rules can be missing here.
		if (!used.has(i) && !(where.startsWith('Rulesets.') && !here.has(where))) wrong.push(`${where} has no such line any more: ${line}`);
	});
	// Formes that items, other formes and events lead to are data, not code.
	for (const i of dex.items.all()) for (const to of [...Object.values(i.megaStone || {}), i.forcedForme]) if (to && formeIds.has(dex.species.get(to).id)) wrong.push(`${i.name} makes ${to}`);
	for (const s of dex.species.all()) {
		if ([s.battleOnly].flat().some(b => b && formeIds.has(dex.species.get(b).id))) wrong.push(`${s.name} goes back to ${s.battleOnly}`);
		if (formeIds.has(s.id) && (s.isMega || s.isPrimal)) wrong.push(`${s.name} is a Mega`);
	}
	for (const [where] of lines) if (/^(?!sim\/).*onModifySpecies$/.test(where)) wrong.push(`${where} can change a forme`);
	// The one way left: terastallize(). canTerastallize has to say no whatever it is asked.
	const can = `${(row.dex.data.Scripts.actions || {}).canTerastallize || ''}`.replace(/\s+/g, ' ');
	if (can !== 'canTerastallize(pokemon) { return null; }') wrong.push(`a Pokemon of the row can Terastallize: ${can || 'the mod has no canTerastallize of its own'}`);
	// A format's own goes over the mod's (sim/battle-actions.ts, the constructor).
	if (row.psFormat.actions && row.psFormat.actions.canTerastallize) wrong.push('the format has a canTerastallize of its own');
	return { wrong: [...new Set(wrong)], found };
}

// What copies, swaps, passes on or replaces an ability or a forme.
const COPY = ['trace', 'receiver', 'powerofalchemy', 'imposter', 'mummy', 'lingeringaroma', 'wanderingspirit', 'neutralizinggas'].map(x => `ability:${x}`)
	.concat(['skillswap', 'roleplay', 'entrainment', 'doodle', 'worryseed', 'simplebeam', 'gastroacid', 'coreenforcer', 'transform'].map(x => `move:${x}`));

/** Legal teams of the species behind the formes and of what copies abilities. Every state between two choices is looked at. */
function games(row, ids, formes, count) {
	const { dex } = row;
	const pool = prepare(row, loadPool(row));
	const wrong = new Set();
	const seen = { games: 0, looks: 0, refused: 0, ignored: 0, played: {} };
	const from = new Set(formes.map(s => s.baseSpecies));
	const own = pool.species.filter(e => from.has(dex.species.get(e.name).baseSpecies));
	const all = legal(row.id);
	const copy = wanted(row, pool, COPY.filter(c => (c.startsWith('move') ? all.moves : all.abilities).includes(dex[c.startsWith('move') ? 'moves' : 'abilities'].get(c.split(':')[1]).name)));
	const formeNames = new Set(formes.map(s => s.name));
	for (let g = 0; g < count && !wrong.size; g++, seen.games++) {
		const rng = new Rng(`${row.id}|impossible|${g}`);
		const team = () => randomTeam(row, pool, rng, { lead: true, wantP: 0.8, plain: true, want: r => (own.length && r.chance(0.5) ? { entry: r.pick(own), force: {} } : copy.want(r)) });
		const stream = new BattleStream({ keepAlive: true });
		let messages = [];
		stream.push = m => messages.push(m);
		const write = line => {
			messages = [];
			stream.write(line);
			return messages.find(m => m.includes('\n|error|'));
		};
		write(`>start ${JSON.stringify({ formatid: row.format, seed: `sodium,${rng.hex}` })}`);
		for (const p of ['p1', 'p2']) write(`>player ${p} ${JSON.stringify({ name: p, team: Teams.pack(team()) })}`);
		const { battle } = stream;
		const look = () => {
			seen.looks++;
			for (const p of battle.getAllPokemon()) {
				for (const a of [p.ability, p.baseAbility]) if (ids.has(a)) wrong.add(`${p.name} has ${a} in game ${g}`);
				for (const s of [p.species, p.baseSpecies]) if (formeNames.has(s.name)) wrong.add(`${p.name} is ${s.name} in game ${g}`);
				if (p.terastallized || p.canTerastallize) wrong.add(`${p.name} can Terastallize in game ${g}`);
				if (p.isActive) seen.played[p.species.name] = (seen.played[p.species.name] || 0) + 1;
			}
		};
		look();
		while (!battle.ended && battle.turn <= 30) {
			for (const side of battle.sides) {
				if (battle.ended || side.isChoiceDone() || !side.requestState || side.activeRequest.wait) continue;
				if (side.requestState === 'move') {
					// Refused, and the choice is still to be made. One with a locked move or only Struggle left gets that whatever is asked.
					const [p] = side.active;
					const set = p.getLockedMove() || p.getSemiLockedMove() || p.getMoves().every(m => m.disabled);
					if (write(`>${side.id} move 1 terastallize`)) seen.refused++;
					else if (set) seen.ignored++;
					else wrong.add(`Showdown took "terastallize" in game ${g}`);
				}
				for (let tries = 0; !side.isChoiceDone() && !battle.ended && tries < 9; tries++) {
					const active = side.requestState === 'move' && side.activeRequest.active[0];
					const usable = active ? active.moves.map((m, i) => i + 1).filter(i => !active.moves[i - 1].disabled) : [];
					const focus = usable.filter(i => copy.focus.has(active.moves[i - 1].id));
					const text = tries > 6 ? 'default' : active && !rng.chance(0.2) ? `move ${rng.pick(focus.length && rng.chance(0.6) ? focus : usable.length ? usable : [1])}` : `switch ${2 + rng.int(5)}`;
					write(`>${side.id} ${side.requestState === 'teampreview' ? 'default' : text}`);
				}
				look();
			}
		}
		// What came and went between two choices would have left a message.
		const told = battle.log.find(l => l.startsWith('|-terastallize|') || [...formeNames, ...[...ids].map(id => dex.abilities.get(id).name)].some(n => l.includes(n)));
		if (told) wrong.add(`game ${g} has ${told}`);
		battle.destroy();
	}
	return { wrong: [...wrong], seen };
}

/** What stands against the abilities being impossible in a row: { wrong: [] when nothing does, and what was looked at }. */
function proof(rowId, ids, { count = GAMES, list } = {}) {
	const row = loadRow(rowId);
	const all = new Set(ids);
	const wrong = [...all].filter(id => !row.dex.abilities.get(id).exists).map(id => `there is no ${id}`);
	const formes = holders(row.dex, all);
	const [a, b] = [sets(row, all, formes), places(row, all, formes, list)];
	const c = a.wrong.length || b.wrong.length ? { wrong: [], seen: {} } : games(row, all, formes, count);
	return { wrong: [...wrong, ...a.wrong, ...b.wrong, ...c.wrong], formes: formes.map(s => s.name), asked: a.asked, places: b.found, ...c.seen };
}

/** The games alone. */
const watch = (rowId, ids, count = 20) => {
	const row = loadRow(rowId);
	return games(row, new Set(ids), holders(row.dex, new Set(ids)), count);
};

const proven = new Map();
/** The names, as targets() gives them, that a row does not need: those of impossible.json, while the proof holds for all of them. The self-check gives a list of places of its own. */
function impossible(rowId, list) {
	const ask = () => {
		const names = LIST.filter(l => l.rows.includes(rowId)).map(l => l.name);
		return names.length && !proof(rowId, names.map(n => n.split(':')[1]), { list }).wrong.length ? names : [];
	};
	if (list) return ask();
	if (!proven.has(rowId)) proven.set(rowId, ask());
	return proven.get(rowId);
}

/** What is wrong with impossible.json: [] when every name is one that its rows would need, and is proven. */
function check(given = {}) {
	const wrong = [];
	for (const id of new Set(LIST.flatMap(l => l.rows))) {
		const mine = LIST.filter(l => l.rows.includes(id));
		const { dex } = loadRow(id);
		const asked = new Set(legal(id).formeAbilities.map(a => `ability:${dex.abilities.get(a).id}`));
		for (const l of mine) {
			if (!asked.has(l.name)) wrong.push(`${l.name} in ${id}: the row doesn't ask for it, or a Pokemon can start with it`);
			if (!l.why) wrong.push(`${l.name}: no reason`);
		}
		const p = proof(id, mine.map(l => l.name.split(':')[1]), given);
		wrong.push(...p.wrong.map(w => `${id}: ${w}`));
	}
	return wrong;
}

module.exports = { check, impossible, LIST, proof, watch };
