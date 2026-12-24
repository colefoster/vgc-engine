#!/usr/bin/env node
// Random legal Reg M-C teams played by Showdown's random player, written as input logs that
// mimikyu's ps_bot/scripts/arena/sim_check.mjs can replay on Showdown and the engine.
//   PS_DIST=<ps>/dist/sim node tools/protocol/ps-fuzz.cjs <games> <seed> <out.inputs.jsonl>
// FUZZ_FORMAT=gen9vgc2025regi (or another non-Champions gen 9 format) fuzzes Tera instead: random
// EVs and Tera types, and each side Terastallizes a move with chance FUZZ_TERA (default 0.3).
// FUZZ_POOL=champions keeps that format's sets to species legal in Reg M-C (plus the FUZZ_ADD list,
// default Terapagos and Ogerpon) and moves, abilities and items that exist in Champions (plus the
// FUZZ_ADD_MOVES list, default Tera Blast, Tera Starstorm and Ivy Cudgel), so the differences come
// from Tera rather than from mechanics Champions never uses.
// Sets are chosen uniformly over legal species, moves, abilities and items, not by usage, so
// rare mechanics come up far more often than on the ladder.
// FUZZ_NEW_VS=<format> (e.g. gen9championsvgc2026regmc) weights the pool toward what FUZZ_FORMAT adds
// over that format: each team slot is one of the added species with probability FUZZ_NEW_P (default
// 0.5), each non-stone item is an added item with that probability, and each move slot is one of the
// species' added moves (moves no species of the older format can learn) with that probability.
// FUZZ_LEADS=Dondozo,Tatsugiri:Commander puts those species (with that ability) first in every team, so
// they lead; the rest of the team and all sets stay random.
// FUZZ_MOVES, FUZZ_ABILITIES and FUZZ_ITEMS (comma-separated names) make chosen mechanics meet often:
// with probability FUZZ_BIAS_P (default 0.6) a team slot is a species that has one of them, and an
// ability, item or move slot is one from the list when the species can have it.
// FUZZ_TIE=1 gives each game one base Speed: every Pokemon shares it, with no Speed training and a
// nature that leaves Speed alone, so nearly every order is a tie.
// FUZZ_SWITCH=0.2 is the chance a player switches when it could move (default 0), and FUZZ_STATUS=0.6
// the chance it picks among its status moves only; both make games longer.
// FUZZ_ANY=1 (custom game formats) draws every ability and move from the whole format instead of the
// species' own.
'use strict';
const fs = require('fs');
const path = require('path');

const PS_DIST = process.env.PS_DIST;
if (!PS_DIST) throw new Error('set PS_DIST');
const { Dex, TeamValidator, Teams, PRNG } = require(path.join(PS_DIST, 'index.js'));
const BattleStreams = require(path.join(PS_DIST, 'battle-stream.js'));
const { RandomPlayerAI } = require(path.join(PS_DIST, 'tools/random-player-ai.js'));

const FORMAT = process.env.FUZZ_FORMAT || 'gen9championsvgc2026regmc';
const dex = Dex.forFormat(Dex.formats.get(FORMAT));
const validator = new TeamValidator(FORMAT);
const NATURES = dex.natures.all().map(n => n.name);
const CHAMPIONS = dex.currentMod.startsWith('champions');
const TERA = parseFloat(process.env.FUZZ_TERA || '0.3');
const TERA_TYPES = dex.types.all().filter(t => t.exists && !t.isNonstandard).map(t => t.name);
const CP = !CHAMPIONS && process.env.FUZZ_POOL === 'champions';
const cpDex = CP ? Dex.forFormat(Dex.formats.get('gen9championsvgc2026regmc')) : null;
const cpValidator = CP ? new TeamValidator('gen9championsvgc2026regmc') : null;
const cpAdd = new Set((process.env.FUZZ_ADD ?? 'Terapagos,Ogerpon').split(',').filter(Boolean));
const cpAddMoves = new Set((process.env.FUZZ_ADD_MOVES ?? 'Tera Blast,Tera Starstorm,Ivy Cudgel').split(',').filter(Boolean));
const inChampions = (table, name) => {
	if (table === 'moves' && cpAddMoves.has(name)) return true;
	const x = cpDex[table].get(name);
	return x.exists && !x.isNonstandard;
};

function evs(prng) {
	if (CHAMPIONS) return statPoints(prng);
	const out = { hp: 0, atk: 0, def: 0, spa: 0, spd: 0, spe: 0 };
	const keys = Object.keys(out);
	let left = 508;
	while (left > 0 && !keys.every(x => out[x] === 252)) {
		const k = prng.sample(keys);
		const add = Math.min(left, 4 * prng.random(1, 33), 252 - out[k]);
		out[k] += add;
		left -= add;
	}
	return out;
}

// The stock random player only Terastallizes alongside a Mega / Dynamax roll, so add Tera here.
class TeraPlayerAI extends RandomPlayerAI {
	receiveRequest(request) {
		this.request = request;
		super.receiveRequest(request);
	}
	chooseMove(active, moves) {
		if (STATUS_P > 0 && this.prng.random() < STATUS_P) {
			const status = moves.filter(m => dex.moves.get(m.move.move).category === 'Status');
			if (status.length) moves = status;
		}
		return super.chooseMove(active, moves);
	}
	choose(choice) {
		const active = this.request && !this.request.wait && !this.request.forceSwitch && this.request.active;
		if (active && TERA > 0) {
			const parts = choice.split(', ');
			const slots = parts.map((c, i) => i).filter(i => active[i] && active[i].canTerastallize && /^move /.test(parts[i]) &&
				!/ (mega|zmove|dynamax|terastallize)$/.test(parts[i]));
			if (slots.length && this.prng.random() < TERA) parts[this.prng.sample(slots)] += ' terastallize';
			choice = parts.join(', ');
		}
		super.choose(choice);
	}
}

function statPoints(prng) {
	const evs = { hp: 0, atk: 0, def: 0, spa: 0, spd: 0, spe: 0 };
	const keys = Object.keys(evs);
	let left = 66;
	while (left > 0) {
		const k = prng.sample(keys);
		const add = Math.min(left, prng.random(1, 17), 32 - evs[k]);
		evs[k] += add;
		left -= add;
		if (keys.every(x => evs[x] === 32)) break;
	}
	return evs;
}

const list = name => (process.env[name] || '').split(',').map(x => x.trim()).filter(Boolean);
const WANT = { moves: new Set(list('FUZZ_MOVES')), abilities: new Set(list('FUZZ_ABILITIES')), items: new Set(list('FUZZ_ITEMS')) };
const WANTED = WANT.moves.size + WANT.abilities.size;
const BIAS_P = parseFloat(process.env.FUZZ_BIAS_P || '0.6');
const TIE = process.env.FUZZ_TIE === '1';
const SWITCH_P = parseFloat(process.env.FUZZ_SWITCH || '0');
const STATUS_P = parseFloat(process.env.FUZZ_STATUS || '0');
const ANY = process.env.FUZZ_ANY === '1';
// A misspelled or missing name would silently test nothing.
function checkWanted(pool) {
	for (const kind of ['moves', 'abilities']) {
		const have = new Set(pool.flatMap(s => s[kind]));
		const missing = [...WANT[kind]].filter(x => !have.has(x));
		if (missing.length) throw new Error(`no ${kind} in ${FORMAT}: ${missing.join(', ')}`);
	}
	const missing = [...WANT.items].filter(x => !ITEMS.some(i => i.name === x));
	if (missing.length) throw new Error(`no items in ${FORMAT}: ${missing.join(', ')}`);
}

// Species that validate alone, with the moves each one can legally carry.
function legalPool() {
	const pool = [];
	for (const s of dex.species.all()) {
		if (!s.exists || s.isNonstandard || s.battleOnly || s.requiredItem || s.forme === 'Mega') continue;
		const base = { species: s.name, name: s.name, level: 50, nature: 'Serious', item: '', evs: { hp: 32, atk: 32, def: 2, spa: 0, spd: 0, spe: 0 }, ivs: { hp: 31, atk: 31, def: 31, spa: 31, spd: 31, spe: 31 } };
		const abilities = Object.values(s.abilities).filter(a => !validator.validateSet({ ...base, ability: a, moves: ['protect'] }, {}))
			.filter(a => !CP || inChampions('abilities', a));
		if (!abilities.length) continue;
		if (CP && !cpAdd.has(s.name) && cpValidator.validateSet({ ...base, ability: abilities[0], moves: ['protect'] }, {})) continue;
		const moves = [...dex.species.getMovePool(s.id)].map(m => dex.moves.get(m)).filter(m => m.exists && !m.isNonstandard)
			.filter(m => !CP || inChampions('moves', m.name))
			.filter(m => !validator.validateSet({ ...base, ability: abilities[0], moves: [m.id] }, {})).map(m => m.name);
		if (moves.length) pool.push({ name: s.name, abilities, moves });
	}
	if (ANY) {
		const all = table => dex[table].all().filter(x => x.exists && !x.isNonstandard).map(x => x.name);
		const [abilities, moves] = [all('abilities'), all('moves').filter(m => m !== 'Struggle')];
		for (const s of pool) Object.assign(s, { abilities, moves });
	}
	return pool;
}

const ITEMS = dex.items.all().filter(i => i.exists && !i.isNonstandard && (!CP || inChampions('items', i.name)));

const NEW_VS = process.env.FUZZ_NEW_VS ? Dex.formats.getRuleTable(Dex.formats.get(process.env.FUZZ_NEW_VS)) : null;
const NEW_P = parseFloat(process.env.FUZZ_NEW_P || '0.5');
const isNewSpecies = s => NEW_VS && NEW_VS.isBannedSpecies(dex.species.get(s.name));
const NEW_ITEMS = NEW_VS ? ITEMS.filter(i => !i.megaStone && NEW_VS.isBanned('item:' + i.id)) : [];
function newMoves(pool) {
	if (!NEW_VS) return new Set();
	const old = new Set();
	for (const s of pool) if (!isNewSpecies(s)) s.moves.forEach(m => old.add(m));
	return new Set(pool.flatMap(s => s.moves).filter(m => !old.has(m)));
}

const LEADS = (process.env.FUZZ_LEADS || '').split(',').filter(Boolean).map(x => x.split(':'));
// A bad list would otherwise loop forever: every team would be rejected.
function checkLeads(pool) {
	const nums = LEADS.map(([name, ability]) => {
		const s = pool.find(x => x.name === name);
		if (!s) throw new Error(`FUZZ_LEADS: ${name} is not in ${FORMAT}`);
		if (ability && !s.abilities.includes(ability)) throw new Error(`FUZZ_LEADS: ${name} has ${s.abilities.join(', ')}`);
		return dex.species.get(name).num;
	});
	if (new Set(nums).size < nums.length) throw new Error('FUZZ_LEADS: one of each species');
}

function randomTeam(pool, prng, focus) {
	const biased = (all, want) => {
		const some = want.size ? all.filter(x => want.has(x)) : [];
		return some.length && prng.random() < BIAS_P ? prng.sample(some) : prng.sample(all);
	};
	// The wanted mechanic is drawn first, so one that few species have still comes up.
	const wantedSpecies = () => {
		const want = prng.sample([...WANT.moves, ...WANT.abilities]);
		const some = pool.filter(s => s.moves.includes(want) || s.abilities.includes(want));
		return prng.sample(some.length ? some : pool);
	};
	for (;;) {
		const used = new Set();
		const items = new Set();
		const team = [];
		while (team.length < 6) {
			const lead = LEADS[team.length];
			const s = lead ? pool.find(x => x.name === lead[0]) : focus && focus.species.length && prng.random() < NEW_P ? prng.sample(focus.species) :
				WANTED && prng.random() < BIAS_P ? wantedSpecies() : prng.sample(pool);
			const dexNum = dex.species.get(s.name).num;
			if (used.has(dexNum)) continue;
			used.add(dexNum);
			const moves = [];
			const fresh = focus ? s.moves.filter(m => focus.moves.has(m)) : [];
			while (moves.length < Math.min(4, s.moves.length)) {
				const left = fresh.filter(m => !moves.includes(m));
				const m = left.length && prng.random() < NEW_P ? prng.sample(left) : biased(s.moves, WANT.moves);
				if (!moves.includes(m)) moves.push(m);
			}
			const stones = ITEMS.filter(i => i.megaStone && Object.keys(i.megaStone).includes(s.name) && !items.has(i.name));
			const newItems = focus ? NEW_ITEMS.filter(i => !items.has(i.name)) : [];
			const held = stones.length && prng.random(2) ? prng.sample(stones) :
				newItems.length && prng.random() < NEW_P ? prng.sample(newItems) :
				dex.items.get(biased(ITEMS.filter(i => !items.has(i.name) && !i.megaStone).map(i => i.name), WANT.items));
			items.add(held.name);
			const set = { name: s.name, species: s.name, item: held.name, ability: (lead && lead[1]) || biased(s.abilities, WANT.abilities), moves, nature: prng.sample(NATURES), evs: evs(prng), ivs: { hp: 31, atk: 31, def: 31, spa: 31, spd: 31, spe: 31 }, level: 50, gender: '' };
			if (TIE) {
				set.nature = prng.sample(NATURES.filter(n => ![dex.natures.get(n).plus, dex.natures.get(n).minus].includes('spe')));
				set.evs.spe = 0;
			}
			if (!CHAMPIONS) {
				const species = dex.species.get(s.name);
				set.teraType = species.requiredTeraType || prng.sample(TERA_TYPES);
			}
			team.push(set);
		}
		if (!validator.validateTeam(team)) return team;
	}
}

async function play(p1, p2, seed, aiSeeds) {
	const stream = new BattleStreams.BattleStream();
	const streams = BattleStreams.getPlayerStreams(stream);
	new TeraPlayerAI(streams.p1, { seed: aiSeeds[0], mega: 0.5, move: 1 - SWITCH_P }).start();
	new TeraPlayerAI(streams.p2, { seed: aiSeeds[1], mega: 0.5, move: 1 - SWITCH_P }).start();
	streams.omniscient.write(`>start ${JSON.stringify({ formatid: FORMAT, seed })}\n>player p1 ${JSON.stringify({ name: 'p1', team: Teams.pack(p1) })}\n>player p2 ${JSON.stringify({ name: 'p2', team: Teams.pack(p2) })}`);
	// The stream drops its battle when the game ends, so keep a reference from the first chunk.
	let battle = null;
	for await (const chunk of streams.omniscient) {
		void chunk;
		battle = battle || stream.battle;
	}
	return battle ? battle.inputLog.map(fixLockedChoice) : null;
}

// Since Showdown e5d26285a the input log keeps a locked move's choice as sent (`move recharge`,
// `move solarbeam` on the charge's second turn), with no target. Replayed, that text names a
// targeted move and fails `needs a target`, so the game would go off-script. Showdown ignores the
// target of a locked move (sim/side.ts chooseMove), so give such a choice a foe location.
const CHOOSABLE = new Set(['normal', 'any', 'adjacentFoe']);
const DOUBLES = Dex.formats.get(FORMAT).gameType === 'doubles';
function fixLockedChoice(line) {
	const m = /^(>p[12] )(.*)$/.exec(line);
	if (!m || !DOUBLES) return line;
	const parts = m[2].split(', ').map(part => {
		const p = /^move ([a-z0-9]+)((?: (?:mega|terastallize|zmove|dynamax))?)$/.exec(part);
		if (!p) return part;
		const move = dex.moves.get(p[1]);
		const target = move.exists ? move.target : 'normal';
		return CHOOSABLE.has(target) ? `move ${p[1]} 1${p[2]}` : part;
	});
	return m[1] + parts.join(', ');
}

(async () => {
	const [games, seed, out] = [parseInt(process.argv[2], 10), parseInt(process.argv[3], 10), process.argv[4]];
	const prng = new PRNG([seed, seed + 1, seed + 2, seed + 3]);
	const pool = legalPool();
	checkLeads(pool);
	checkWanted(pool);
	const focus = NEW_VS ? { species: pool.filter(isNewSpecies), moves: newMoves(pool) } : null;
	if (focus) console.log(`new: ${focus.species.map(s => s.name).join(', ')}; moves ${[...focus.moves].join(', ')}; items ${NEW_ITEMS.map(i => i.name).join(', ')}`);
	const bySpeed = new Map();
	for (const s of pool) {
		const spe = dex.species.get(s.name).baseStats.spe;
		bySpeed.set(spe, [...(bySpeed.get(spe) || []), s]);
	}
	const ties = [...bySpeed.values()].filter(group => new Set(group.map(s => dex.species.get(s.name).num)).size >= 8);
	const seen = { moves: new Set(), abilities: new Set(), items: new Set() };
	const file = fs.createWriteStream(out);
	for (let game = 0; game < games; game++) {
		const teamPool = TIE ? prng.sample(ties) : pool;
		const [p1, p2] = [randomTeam(teamPool, prng, focus), randomTeam(teamPool, prng, focus)];
		for (const set of [...p1, ...p2]) {
			set.moves.forEach(m => seen.moves.add(m));
			seen.abilities.add(set.ability);
			seen.items.add(set.item);
		}
		const draw = () => prng.random(65536);
		const input_log = await play(p1, p2, [draw(), draw(), draw(), draw()].join(','), [[draw(), draw(), draw(), draw()], [draw(), draw(), draw(), draw()]]);
		if (input_log) file.write(JSON.stringify({ game, input_log }) + '\n');
	}
	file.end();
	console.log(`${games} games, ${pool.length} species, ${seen.moves.size} moves, ${seen.abilities.size} abilities, ${seen.items.size} items`);
})();
