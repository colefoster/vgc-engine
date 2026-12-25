// Plays one random game on Showdown and returns the writes that made it, Showdown's messages and what was exercised.
'use strict';
const { BattleStream, Teams } = require('./ps.js');
const { randomTeam } = require('./team.js');
const { Rng } = require('./rng.js');

// Games of the 'mechanics' part: how often a side does each thing when it can. Moves and targets are uniform otherwise.
// Games of the 'uniform' part don't use these.
const RATES = { switch: 0.12, ally: 0.12, mega: 0.5, ultra: 0.5, zmove: 0.25, dynamax: 0.2, terastallize: 0.2 };
const FOE = new Set(['normal', 'any', 'adjacentFoe']);

function targetText(target, slot, sides, rng) {
	const { mine, foes } = sides;
	const allyUp = mine[slot ^ 1];
	if (FOE.has(target)) {
		if (allyUp && target !== 'adjacentFoe' && rng.chance(RATES.ally)) return ` -${(slot ^ 1) + 1}`;
		const up = [1, 2].filter(n => foes[n - 1]);
		// Now and then a fainted foe's slot, which Showdown retargets.
		return ` ${up.length && !rng.chance(0.05) ? rng.pick(up) : 1 + rng.int(2)}`;
	}
	if (target === 'adjacentAlly') return ` -${(slot ^ 1) + 1}`;
	if (target === 'adjacentAllyOrSelf') return ` -${(allyUp && rng.chance(0.5) ? slot ^ 1 : slot) + 1}`;
	return '';
}

/** Every target Showdown accepts for the move, as text. */
function targetTexts(target, slot) {
	const ally = ` -${(slot ^ 1) + 1}`;
	if (target === 'adjacentFoe') return [' 1', ' 2'];
	if (FOE.has(target)) return [' 1', ' 2', ally];
	if (target === 'adjacentAlly') return [ally];
	if (target === 'adjacentAllyOrSelf') return [ally, ` -${slot + 1}`];
	return [''];
}

/** Everything a slot can legally do, for games of the 'uniform' part. */
function actions(active, slot, doubles, bench, used, byName) {
	const out = active.trapped ? [] : bench.map(n => ({ n }));
	const add = (m, n, event, kind) => {
		const name = byName && event !== ' zmove' && active.moves[n - 1] === m && m.id ? m.id : n;
		const target = m.target || (name === n ? '' : 'adjacentFoe');
		for (const t of doubles ? targetTexts(target, slot) : ['']) out.push({ text: `move ${name}${t}${event}`, kind });
	};
	const moves = (list, event, kind) => list.forEach((m, i) => { if (!m.disabled) add(m, i + 1, event, kind); });
	const max = active.maxMoves && active.maxMoves.maxMoves;
	moves(max && !active.canDynamax ? max : active.moves, '');
	for (const [can, event, kind] of [
		['canUltraBurst', ' ultra', 'ultra'], ['canMegaEvo', ' mega', 'mega'], ['canMegaEvoX', ' megax', 'mega'], ['canMegaEvoY', ' megay', 'mega'],
		['canDynamax', ' dynamax', 'dynamax'], ['canTerastallize', ' terastallize', 'terastallize'],
	]) if (active[can] && !used[kind]) moves(event === ' dynamax' && max ? max : active.moves, event, kind);
	// A Z-Move can be chosen while its base move is disabled (sim/side.ts chooseMove).
	if (Array.isArray(active.canZMove) && !used.zmove) active.canZMove.forEach((m, i) => { if (m) add(m, i + 1, ' zmove', 'zmove'); });
	return out;
}

/** A choice for the request, in the text a client sends. */
function choose(request, battle, side, rng, byName, options = {}) {
	const { uniform } = options;
	const rates = options.rates ? { ...RATES, ...options.rates } : RATES;
	// The moves a targeted game is about, picked nine times in ten.
	const focused = list => {
		if (!options.focus) return list;
		const some = list.filter(m => options.focus.has(toID(m.move)) || options.focus.has(m.id));
		return some.length && rng.chance(0.9) ? some : list;
	};
	const mons = request.side.pokemon;
	const fainted = p => p.condition.endsWith(' fnt');
	if (request.teamPreview) {
		const n = mons.length;
		let order = rng.shuffle([...Array(n).keys()].map(i => i + 1));
		if (options.lead) order = [1, ...order.filter(i => i !== 1)];
		return `team ${order.slice(0, request.maxChosenTeamSize || n).join('')}`;
	}
	const taken = new Set();
	const bench = reviving => mons.map((p, i) => i + 1).filter(n => !mons[n - 1].active && !taken.has(n) && fainted(mons[n - 1]) === !!reviving);
	const switchTo = n => {
		taken.add(n);
		return `switch ${n}`;
	};
	if (request.forceSwitch) {
		// With fewer Pokemon left than slots to fill, which slot gets one is the player's choice.
		const slots = request.forceSwitch.map((must, i) => (must ? i : -1)).filter(i => i >= 0);
		const parts = request.forceSwitch.map(() => 'pass');
		for (const i of rng.shuffle(slots)) {
			const options = bench(mons[i].reviving);
			if (options.length) parts[i] = switchTo(rng.pick(options));
		}
		return parts.join(', ');
	}
	const sides = { mine: side.active.map(p => p && !p.fainted), foes: side.foe.active.map(p => p && !p.fainted) };
	const used = {};
	return request.active.map((active, slot) => {
		if (fainted(mons[slot]) || mons[slot].commanding) return 'pass';
		const options = bench(false);
		if (uniform) {
			const all = actions(active, slot, request.active.length > 1, options, used, byName);
			if (!all.length) return 'move 1';
			const a = rng.pick(all);
			if (a.kind) used[a.kind] = true;
			return a.n ? switchTo(a.n) : a.text;
		}
		if (options.length && !active.trapped && rng.chance(rates.switch)) return switchTo(rng.pick(options));

		const once = (kind, can) => can && !used[kind] && rng.chance(rates[kind]) && (used[kind] = true);
		if (Array.isArray(active.canZMove) && !used.zmove) {
			const z = active.canZMove.map((m, i) => (m ? { ...m, n: i + 1 } : null)).filter(Boolean); // also while the base move is disabled
			if (z.length && once('zmove', true)) {
				const m = rng.pick(focused(z));
				return `move ${m.n}${request.active.length > 1 ? targetText(m.target, slot, sides, rng) : ''} zmove`;
			}
		}
		let event = '';
		let list = active.moves;
		if (once('ultra', active.canUltraBurst)) event = ' ultra';
		else if (once('mega', active.canMegaEvo)) event = ' mega';
		else if (once('mega', active.canMegaEvoX)) event = ' megax';
		else if (once('mega', active.canMegaEvoY)) event = ' megay';
		else if (once('dynamax', active.canDynamax)) event = ' dynamax';
		else if (once('terastallize', active.canTerastallize)) event = ' terastallize';
		if (active.maxMoves && (event === ' dynamax' || !active.canDynamax)) list = active.maxMoves.maxMoves;
		const usable = list.map((m, i) => ({ ...m, n: i + 1 })).filter(m => !m.disabled);
		if (!usable.length) return 'move 1';
		const m = rng.pick(focused(usable));
		const name = byName && list === active.moves && m.id ? m.id : m.n;
		// A locked move's request has no target. Showdown then refuses one after a slot number and wants one after a
		// move id, where it reads the missing target as 'normal' (sim/side.ts chooseMove).
		const target = m.target || (name === m.n ? '' : 'adjacentFoe');
		return `move ${name}${request.active.length > 1 ? targetText(target, slot, sides, rng) : ''}${event}`;
	}).join(', ');
}

const toID = text => `${text || ''}`.toLowerCase().replace(/[^a-z0-9]+/g, '');
const count = (table, key) => { if (key) table[key] = (table[key] || 0) + 1; };

/** What the game exercised: read from the battle at every decision, and from the log at the end. */
class Coverage {
	constructor() {
		this.team = { species: {}, moves: {}, abilities: {}, items: {} };
		this.played = { species: {}, moves: {}, abilities: {}, items: {}, mechanics: {} };
		this.shown = { abilities: {}, items: {} };
		this.seen = { species: new Set(), abilities: new Set(), items: new Set() };
	}
	teamSet(set, dex) {
		count(this.team.species, dex.species.get(set.species).name);
		for (const m of set.moves) count(this.team.moves, dex.moves.get(m).id === 'hiddenpower' ? 'Hidden Power' : dex.moves.get(m).name);
		if (set.ability !== 'No Ability') count(this.team.abilities, set.ability);
		count(this.team.items, set.item);
	}
	look(battle) {
		for (const p of battle.getAllActive()) {
			const id = `${p.side.id}${p.position}${p.set.species}`;
			// The forme it was built as, the one it is now (Terapagos-Terastal, a Mega) and the one a Transform shows.
			for (const s of new Set([battle.dex.species.get(p.set.species).name, p.baseSpecies.name, p.species.name])) this.seen.species.add(`${id}|${s}`);
			if (p.gigantamax && p.volatiles.dynamax) this.seen.species.add(`${id}|${p.species.name}-Gmax`);
			// What it came in with counts too: Trace, Tera Shift or a seed can be gone before the first decision.
			for (const a of new Set([p.set.ability, p.ability].map(x => battle.dex.abilities.get(x)))) if (a.exists && a.id !== 'noability') this.seen.abilities.add(`${id}|${a.name}`);
			for (const i of new Set([p.set.item, p.item].map(x => battle.dex.items.get(x)))) if (i.exists) this.seen.items.add(`${id}|${i.name}`);
		}
	}
	/** Moves and mechanics from the log. Species, abilities and items count once per Pokemon in play per game. */
	finish(log) {
		for (const kind of ['species', 'abilities', 'items']) for (const x of this.seen[kind]) count(this.played[kind], x.split('|')[1]);
		const mechanics = { '-mega': 'mega', '-primal': 'primal', '-burst': 'ultraburst', '-zpower': 'zmove', '-terastallize': 'tera', swap: 'swap' };
		for (const line of log) {
			const p = line.split('|');
			if (p[1] === 'move') count(this.played.moves, p[3]);
			else if (mechanics[p[1]]) count(this.played.mechanics, mechanics[p[1]]);
			else if (p[1] === '-start' && p[3] === 'Dynamax') count(this.played.mechanics, p[4] === 'Gmax' ? 'gigantamax' : 'dynamax');
			for (const part of p.slice(2)) {
				const m = /^(?:\[from\] |\[of\] )?(ability|item): (.+)$/.exec(part);
				if (m) count(this.shown[m[1] === 'ability' ? 'abilities' : 'items'], m[2]);
			}
			if (p[1] === '-item' || p[1] === '-enditem') count(this.shown.items, p[3]);
			if (p[1] === '-ability') count(this.shown.abilities, p[3]);
		}
	}
	toJSON() { return { team: this.team, played: this.played, shown: this.shown }; }
}

/**
 * One game. key names it: `<row>|<space>|<part>|<n>`, with the batch's salt before the number in a final. Returns { writes, segments, coverage, turns, crash, ... }; segments[i] holds the messages
 * answering write i.
 * options.uniform plays the 'uniform' part: teams and choices uniform over what is legal. options.stop, asked after every round of choices, ends the game early (scenarios). options.foe holds p2's options when
 * they differ. options.recorder, a handlers.js Recorder, watches the battle. options.plain (check batches only) leaves out shiny Pokemon and cosmetic formes. crash is Showdown's own exception; its writes are kept so the game can be looked at.
 */
function playGame(row, pool, key, options = {}) {
	const rng = new Rng(key);
	const teams = [randomTeam(row, pool, rng, options), randomTeam(row, pool, rng, options.foe || options)];
	const coverage = new Coverage();
	const writes = [];
	const segments = [];
	let messages = [];
	const stream = new BattleStream({ keepAlive: true });
	let crash = null;
	let rejected = 0;
	stream.push = m => messages.push(m);
	stream.pushError = e => { crash = e; };
	const write = line => {
		writes.push(line);
		segments.push(messages = []);
		stream.write(line);
		return messages.some(m => m.startsWith('sideupdate') && m.includes('\n|error|'));
	};
	const seed = `sodium,${rng.hex}`;
	write(`>start ${JSON.stringify({ formatid: row.format, seed })}`);
	for (const [i, team] of teams.entries()) {
		for (const set of team) coverage.teamSet(set, row.dex);
		write(`>player p${i + 1} ${JSON.stringify({ name: `Player ${i + 1}`, team: Teams.pack(team) })}`);
	}
	const { battle } = stream;
	if (options.recorder && battle) options.recorder.watch(battle);
	const byName = rng.chance(0.3);
	const errors = {};
	while (battle && !battle.ended && !crash && !(options.stop && options.stop(battle))) {
		coverage.look(battle);
		const waiting = battle.sides.filter(s => s.requestState && !s.isChoiceDone() && s.activeRequest && !s.activeRequest.wait);
		if (!waiting.length) throw new Error(`${key}: nobody can move but the battle goes on`);
		for (const side of rng.chance(0.5) ? waiting : [...waiting].reverse()) {
			for (let tries = 0; !battle.ended && !crash; tries++) {
				const text = tries >= 6 ? 'default' : choose(side.activeRequest, battle, side, rng, byName && tries < 3, side.id === 'p1' ? options : options.foe || options);
				if (!write(`>${side.id} ${text}`)) break;
				rejected++;
				const last = messages.findLast(m => m.includes('\n|error|'));
				count(errors, last.split('|error|')[1].split('\n')[0].replace(/:.*/, ''));
				if (tries > 8) throw new Error(`${key}: Showdown refuses every choice: ${last}`);
			}
		}
	}
	const log = segments.flat().filter(m => m.startsWith('update\n')).flatMap(m => m.split('\n').slice(1));
	coverage.finish(log);
	const result = { key, writes, segments, coverage, turns: battle ? battle.turn : 0, crash: crash && `${crash.stack || crash}`, rejected, errors };
	if (battle) battle.destroy();
	return result;
}

/** A batch's options as playGame takes them. */
function gameOptions(row, pool, { plain, want, part }) {
	return { plain, uniform: part === 'uniform', ...(want ? { ...require('./want.js').wanted(row, pool, want), wantP: 0.6 } : {}) };
}

module.exports = { Coverage, gameOptions, playGame, RATES };
