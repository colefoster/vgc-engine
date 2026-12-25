// Records which of Showdown's effect handlers run. Development only: it wraps every function in the row's data tables
// (`onModifyMove`, `basePowerCallback`, a move's condition and so on) in this process; Showdown's files stay as they are.
//
// A handler is named `<kind>:<id>.<path>`, e.g. `ability:intimidate.onStart` or `move:protect.condition.onTryHit`.
//   called  it ran
//   acted   it also did something: returned a value, changed a modifier, wrote to the log or changed the battle
// Showdown's core does some effects itself, by asking for the ability, item or move by name. Those get a pseudo-handler:
// `ability:levitate.(asked)` and `item:x.(asked)` when hasAbility or hasItem said yes, and `move:x.(worked)` when the move
// was used and did something. Multitype and RKS System work through a condition of the species (`arceus`, `silvally`); they
// get `(typed)` when the type they gave made a difference to the move being used.
//
// In doubles an effect that can touch an ally also gets `(ally)` once it does: an ability or move whose code changed the
// holder's or user's ally or was run for it, a redirection that chose another target, and a spread move that hit all it can.
'use strict';

const TABLES = { Abilities: ['ability', 'abilities', 'abilityCache'], Items: ['item', 'items', 'itemCache'], Moves: ['move', 'moves', 'moveCache'], Conditions: ['condition', 'conditions', 'conditionCache'] };
const TYPED = { 'condition:arceus.onType': 'multitype', 'condition:silvally.onType': 'rkssystem' };
const originals = new WeakMap(); // wrapper -> the function Showdown wrote

const isHandler = (v, key) => typeof v === 'function' && key !== 'constructor' && key !== 'init';
// An event answered with a constant instead of a function: Battle Armor's `onCriticalHit: false`, Stall's priority.
// Not a berry's `onEat: false`: Showdown asks `if (item.onEat)`, and a wrapper in its place would say yes.
const isConstant = (v, key) => /^on[A-Z]/.test(key) && key !== 'onEat' && ['boolean', 'number'].includes(typeof v) && (key === 'onFractionalPriority' || !/(Order|Priority)$/.test(key));
const isPlain = v => v && typeof v === 'object' && !Array.isArray(v) && Object.getPrototypeOf(v) === Object.prototype;

// `onEat() {}` and the like: there to be found, with nothing in it that could have an effect.
const isEmpty = fn => /^[^{]*\{\s*(?:\/\/[^\n]*\s*)*\}$/.test(`${originals.get(fn) || fn}`);

/** Every handler path in one effect's data, without the empty functions. */
function paths(data, at = '', depth = 0) {
	const out = [];
	for (const [k, v] of Object.entries(data || {})) {
		if (isHandler(v, k) ? !isEmpty(v) : isConstant(v, k)) out.push(at + k);
		else if (isHandler(v, k)) continue;
		else if (Array.isArray(v) && k === 'secondaries') v.forEach(x => out.push(...paths(x, `${at}${k}.`, depth + 1)));
		else if (isPlain(v) && depth < 4) out.push(...paths(v, `${at}${k}.`, depth + 1));
	}
	return [...new Set(out)];
}

class Recorder {
	constructor(row) {
		this.dex = row.dex;
		this.rules = row.rules;
		this.called = {};
		this.acted = {};
		this.battle = null;
		this.doubles = row.doubles;
		this.refusals = new Set(); // events an effect always answers with false
		this.install();
	}

	/** What a handler can change, cheap enough to read around every call. */
	state() {
		const b = this.battle;
		if (!b) return '';
		const parts = [Object.values(b.effectState || {}).filter(v => typeof v !== 'object' && typeof v !== 'function').join(), b.log.length, b.event ? b.event.modifier : 1, b.queue ? b.queue.list.length : 0, b.field.weather, b.field.terrain, Object.keys(b.field.pseudoWeather).join()];
		for (const side of b.sides) {
			if (!side) continue;
			parts.push(Object.keys(side.sideConditions).join(), side.slotConditions.map(s => Object.keys(s).join()).join('/'));
			for (const p of side.active) {
				if (!p) continue;
				parts.push(p.hp, p.status, p.ability, p.item, p.types.join(), p.species.id, Object.values(p.boosts).join(), Object.keys(p.volatiles).join(),
					p.trapped, p.maybeTrapped, p.switchFlag, p.forceSwitchFlag, p.statusState.time, p.addedType, p.hurtThisTurn, p.moveSlots.map(m => `${m.pp}${m.disabled}`).join());
			}
		}
		const m = b.activeMove;
		if (m) parts.push(m.id, m.type, m.basePower, m.accuracy, m.category, m.target, m.infiltrates, m.ignoreAbility, m.willCrit, m.critRatio, m.priority, m.pranksterBoosted, m.multihit, m.secondaries && m.secondaries.length, m.self && 1, m.drain, m.forceSwitch, m.allies && m.allies.length, m.breaksProtect, m.ignoreDefensive, m.ignoreImmunity, m.spreadHit, m.overrideOffensiveStat);
		return parts.join('|');
	}

	/** What a handler could change about the partner of the Pokemon it belongs to. */
	partner(holder) {
		const p = holder && holder.side && holder.side.active.find(x => x && x !== holder && !x.fainted);
		return p ? { p, state: [p.hp, p.status, p.ability, p.item, Object.values(p.boosts).join(), Object.keys(p.volatiles).join()].join('|') } : null;
	}

	/** Whether being of this type, and not Normal, changes the move being used: its same-type bonus or how well it hits. */
	typeMatters(pokemon, type) {
		const { activeMove: move, activePokemon: user } = this.battle || {};
		if (!move || type === 'Normal' || move.category === 'Status') return false;
		if (user === pokemon) return [type, 'Normal'].includes(move.type);
		const hit = t => (this.dex.getImmunity(move.type, t) ? this.dex.getEffectiveness(move.type, t) : 'immune');
		return hit(type) !== hit('Normal');
	}

	wrap(fn, name) {
		const original = originals.get(fn) || fn;
		const rec = this;
		// It did something because of an ally. A move also asks for its allies when it then fails or only helps its user.
		const asksAllies = /^ability:/.test(name) && /\b(adjacentAllies|allies)\(/.test(`${original}`);
		const wrapper = function (...args) {
			rec.called[name] = (rec.called[name] || 0) + 1;
			const before = rec.state();
			// Whose ability it is, who used the move, or who set up what the move left behind.
			const holder = !rec.doubles ? null : /^ability:/.test(name) ? (this?.effectState?.target) || args[0]
				: /^move:\w+\.condition\./.test(name) ? this?.effectState?.source : /^move:/.test(name) ? this?.activePokemon : null;
			const ally = rec.partner(holder);
			const passed = args.map(a => (a && typeof a === 'object' && a.effectType === 'Move' ? moveText(a) : isPlain(a) ? JSON.stringify(a) : null));
			const result = original.apply(this, args);
			if (result !== undefined || rec.state() !== before || args.some((a, i) => passed[i] !== null && passed[i] !== (a.effectType === 'Move' ? moveText(a) : JSON.stringify(a)))) {
				rec.acted[name] = (rec.acted[name] || 0) + 1;
				if (ally && (asksAllies || /RedirectTarget$/.test(name) || args.includes(ally.p) || rec.partner(holder)?.state !== ally.state)) rec.hit(`${name.split('.')[0]}.(ally)`);
			}
			if (TYPED[name] && args[1].ability === TYPED[name] && rec.typeMatters(args[1], result[0])) rec.hit(`ability:${TYPED[name]}.(typed)`);
			return result;
		};
		originals.set(wrapper, original);
		return wrapper;
	}

	wrapData(data, name, depth = 0) {
		const out = { ...data };
		for (const [k, v] of Object.entries(out)) {
			if (isHandler(v, k)) out[k] = this.wrap(v, `${name}${k}`);
			else if (isConstant(v, k)) {
				if (v === false) this.refusals.add(`${name}${k}`);
				out[k] = this.wrap(() => v, `${name}${k}`);
			}
			else if (Array.isArray(v) && k === 'secondaries') out[k] = v.map(x => this.wrapData(x, `${name}${k}.`, depth + 1));
			else if (isPlain(v) && depth < 4) out[k] = this.wrapData(v, `${name}${k}.`, depth + 1);
		}
		return out;
	}

	install() {
		this.installRules();
		for (const [table, [kind, api, cache]] of Object.entries(TABLES)) {
			const data = this.dex.data[table];
			for (const id of Object.keys(data)) data[id] = this.wrapData(data[id], `${kind}:${id}.`);
			if (!(this.dex[api][cache] instanceof Map)) throw new Error(`Showdown's dex.${api} has no ${cache}`);
			this.dex[api][cache].clear();
			if ('allCache' in this.dex[api]) this.dex[api].allCache = null;
		}
	}

	/** The clause mods with a battle effect. Their data is shared by every format, so only the row's own are wrapped. */
	installRules() {
		for (const id of ['sleepclausemod', 'freezeclausemod']) {
			if (!this.rules.has(id)) continue;
			this.dex.data.Rulesets[id] = this.wrapData(this.dex.data.Rulesets[id], `rule:${id}.`);
			this.dex.formats.rulesetCache.delete(id);
		}
	}

	hit(name) {
		this.called[name] = (this.called[name] || 0) + 1;
		this.acted[name] = (this.acted[name] || 0) + 1;
	}

	/** Watches a battle that has both its players. */
	watch(battle) {
		this.battle = battle;
		const rec = this;
		const { useMove } = battle.actions;
		battle.actions.useMove = function (move, pokemon, ...rest) {
			const at = battle.log.length;
			const user = `${pokemon}`; // it has no position any more once it fainted
			const result = useMove.call(this, move, pokemon, ...rest);
			// The log has the name it was used by: a Z-Move or Max Move, not the move it is based on.
			const line = battle.log.slice(at).find(l => l.startsWith('|move|') && l.split('|')[2] === user);
			const { id } = battle.dex.moves.get(line ? line.split('|')[3] : move);
			rec.hit(`move:${id}.(used)`);
			// Some moves that work still return false or null (Future Sight in the older generations, Nature Power), as a
			// blocked or failed one does. The log tells them apart: something happened, and nothing says that it failed.
			const lines = battle.log.slice(line ? battle.log.indexOf(line, at) + 1 : at);
			const failed = lines.some(l => /^\|(-fail|-immune|-miss|-notarget|-activate|-block|cant)\|/.test(l));
			const worked = result || lines.includes('|-nothing') || !failed && lines.some(l => /^\|(-|move\|)/.test(l));
			if (worked) rec.hit(`move:${id}.(worked)`);
			if (worked && rec.doubles && line) {
				const own = user.slice(0, 3);
				const touched = new Set([line.split('|')[4], ...lines.filter(l => /^\|-\w+\|/.test(l)).map(l => l.split('|')[2])].map(x => `${x}`.slice(0, 3)).filter(x => /^p\d[ab]$/.test(x) && x !== own));
				const ally = [...touched].some(x => x[1] === own[1]);
				const foes = [...touched].filter(x => x[1] !== own[1]).length;
				const { target } = battle.dex.moves.get(id);
				if (target === 'allAdjacent' ? ally && foes : target === 'allAdjacentFoes' ? foes > 1 : ally) rec.hit(`move:${id}.(ally)`);
			}
			return result;
		};
		for (const pokemon of battle.getAllPokemon()) {
			const { hasAbility, hasItem } = pokemon;
			pokemon.hasAbility = function (a) {
				const yes = hasAbility.call(this, a);
				if (yes) rec.hit(`ability:${this.ability}.(asked)`);
				return yes;
			};
			pokemon.hasItem = function (i) {
				const yes = hasItem.call(this, i);
				if (yes) rec.hit(`item:${this.item}.(asked)`);
				return yes;
			};
		}
	}

	/** The counts so far, and starts again. */
	take() {
		const { called, acted } = this;
		[this.called, this.acted, this.battle] = [{}, {}, null];
		return { called, acted };
	}
}

const moveText = m => JSON.stringify(m, (k, v) => (typeof v === 'function' ? 'f' : v && typeof v === 'object' && k && (v.battle || v.side) ? '' : v));

/** Whether a doubles row has to show a move or ability touching an ally, or a spread move hitting its whole range. */
function forAlly(dex, target) {
	const [kind, id] = target.split(':');
	const data = dex.data[kind === 'move' ? 'Moves' : 'Abilities'][id];
	if (!data || /^(rule|item)$/.test(kind)) return false;
	if (kind === 'move' && /^(allAdjacent|allAdjacentFoes|allies|allyTeam|adjacentAlly|adjacentAllyOrSelf)$/.test(data.target)) return true;
	let found = false;
	const visit = (d, depth = 0) => {
		for (const [k, v] of Object.entries(d)) {
			if (typeof v === 'function') found ||= !isEmpty(v) && (/^on(Ally|(Any|Foe)RedirectTarget)/.test(k) || /adjacentAllies\(|\ballies\(|isAlly\(|alliesAndSelf\(/.test(`${originals.get(v) || v}`));
			else if (isPlain(v) && depth < 4) visit(v, depth + 1);
		}
	};
	visit(data);
	return found;
}

/** Every handler of the effects a row allows, plus Showdown's conditions that belong to no move, ability or item. */
function universe(row, legal) {
	const { dex } = row;
	const out = [];
	const add = (kind, id, data) => out.push(...paths(data).map(p => `${kind}:${id}.${p}`));
	for (const a of [...legal.abilities, ...legal.formeAbilities]) add('ability', dex.abilities.get(a).id, dex.data.Abilities[dex.abilities.get(a).id]);
	for (const i of legal.items) add('item', dex.items.get(i).id, dex.data.Items[dex.items.get(i).id]);
	for (const name of [...legal.moves, ...legal.zMoves, ...legal.maxMoves]) {
		const { id } = dex.moves.get(name);
		add('move', id, dex.data.Moves[id]);
		out.push(`move:${id}.(worked)`);
	}
	return [...new Set(out)];
}

module.exports = { forAlly, isConstant, isEmpty, isHandler, paths, Recorder, universe };
