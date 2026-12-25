// Whether a move or ability can change anything in a row, by test: the same game is played twice on Showdown, once with it
// and once with a blank stand-in. Any difference in what Showdown sends, the name aside, means that it can act: by its own
// code, by a flag that others ask for (Trace, Role Play), or by joining the shuffle of a speed tie. Never for scoring.
//   an ability's stand-in is another ability, with no code and no flags
//   a move's has the same type, target and flags, and fails at the same point; the flags that keep other moves from
//   calling or copying it are left out
'use strict';
const { segmentHash } = require('./compare.js');
const { legal } = require('./coverage.js');
const { loadPool } = require('./pool.js');
const { BattleStream, Teams } = require('./ps.js');
const { Rng } = require('./rng.js');
const { loadRow } = require('./rows.js');
const { prepare, randomTeam } = require('./team.js');
const { wanted } = require('./want.js');

const BLANK = { id: 'zzblank', name: 'Zzblank' };
// What copies, moves, takes or ignores abilities, and what calls, copies, returns or takes moves; Future Sight's user can
// be on the bench when it lands.
const HELP = ['trace', 'moldbreaker', 'teravolt', 'neutralizinggas', 'magicbounce', 'mummy', 'wanderingspirit', 'imposter', 'prankster', 'dancer', 'opportunist'].map(x => `ability:${x}`)
	.concat(['skillswap', 'roleplay', 'worryseed', 'simplebeam', 'entrainment', 'gastroacid', 'coreenforcer', 'doodle', 'transform', 'magiccoat', 'snatch', 'copycat', 'mimic',
		'metronome', 'assist', 'sleeptalk', 'encore', 'mefirst', 'mirrormove', 'instruct', 'protect', 'substitute', 'futuresight', 'doomdesire', 'batonpass', 'uturn', 'fling', 'knockoff', 'willowisp', 'explosion'].map(x => `move:${x}`));
const CALLED = ['noassist', 'failcopycat', 'failmefirst', 'nosleeptalk', 'failmimic', 'failencore', 'failinstruct', 'nosketch'];
const CODE = ['condition', 'volatileStatus', 'sideCondition', 'boosts', 'self', 'secondary', 'secondaries', 'flags'];

/** Plays writes as they are, or with the stand-in for `target`. `code` is the line that makes a move fail. */
class Twin {
	constructor(rowId, target, code) {
		this.row = loadRow(rowId);
		[this.kind, this.id] = target.split(':');
		const { dex } = this.row;
		const table = this.kind === 'move' ? 'moves' : 'abilities';
		this.effect = dex[table].get(this.id);
		this.data = dex.data[this.kind === 'move' ? 'Moves' : 'Abilities'];
		this.forget = () => {
			dex[table][this.kind === 'move' ? 'moveCache' : 'abilityCache'].clear();
			dex[table].allCache = null;
		};
		if (this.kind === 'ability') {
			this.data[BLANK.id] = { name: BLANK.name, num: this.data[this.id].num, gen: this.data[this.id].gen, rating: 0, flags: {} };
			this.forget();
			return;
		}
		this.own = this.data[this.id];
		this.blank = Object.fromEntries(Object.entries(this.own).filter(([k, v]) => typeof v !== 'function' && !CODE.includes(k)));
		this.blank.flags = Object.fromEntries(Object.entries(this.own.flags || {}).filter(([k]) => !CALLED.includes(k)));
		for (const [k, v] of Object.entries(this.own)) if (code && typeof v === 'function' && `${v}`.includes(code)) this.blank[k] = () => false;
	}

	/** Showdown's answers to each write, with the name put back. */
	play(writes, blank) {
		const move = this.kind === 'move';
		if (move) {
			this.data[this.id] = blank ? this.blank : this.own;
			this.forget();
		}
		const segments = [];
		const stream = new BattleStream({ keepAlive: true });
		let crash = null;
		// The end repeats the teams as they were sent, in which only the name is different.
		stream.push = m => segments.at(-1).push(m.startsWith('end\n') ? 'end' : !move && blank ? m.replaceAll(BLANK.name, this.effect.name).replaceAll(BLANK.id, this.id) : m);
		stream.pushError = e => { crash = `${e}`; };
		for (const w of writes) {
			segments.push([]);
			stream.write(!move && blank && w.startsWith('>player ') ? this.swap(w) : w);
			if (crash) segments.at(-1).push(crash);
		}
		if (move && blank) {
			this.data[this.id] = this.own;
			this.forget();
		}
		return segments;
	}

	swap(write) {
		const [, head, json] = /^(>player p\d )(.*)$/s.exec(write);
		const player = JSON.parse(json);
		const team = Teams.unpack(player.team);
		for (const set of team) if (this.row.dex.abilities.get(set.ability).id === this.id) set.ability = BLANK.name;
		return head + JSON.stringify({ ...player, team: Teams.pack(team) });
	}

	/** The first write whose answer differs, or -1. */
	differs(writes) {
		const [a, b] = [false, true].map(blank => this.play(writes, blank).map(segmentHash));
		return a.findIndex((h, i) => h !== b[i]);
	}
}

/** Random choices, with the wanted moves picked more often. Scored games are drawn by play.js, not by this. */
function choose(side, rng, focus) {
	const request = side.activeRequest;
	const mons = request.side.pokemon;
	if (request.teamPreview) return `team ${[...Array(request.maxChosenTeamSize || mons.length).keys()].map(i => i + 1).join('')}`;
	const taken = new Set();
	const bench = () => mons.map((p, i) => i + 1).filter(n => !mons[n - 1].active && !taken.has(n) && !mons[n - 1].condition.endsWith(' fnt'));
	const go = n => {
		taken.add(n);
		return `switch ${n}`;
	};
	if (request.forceSwitch) return request.forceSwitch.map(must => (must && bench().length ? go(rng.pick(bench())) : 'pass')).join(', ');
	let special = false;
	return request.active.map((active, slot) => {
		if (mons[slot].condition.endsWith(' fnt')) return 'pass';
		if (!active.trapped && bench().length && rng.chance(0.15)) return go(rng.pick(bench()));
		const usable = active.moves.map((m, i) => ({ ...m, n: i + 1 })).filter(m => !m.disabled);
		if (!usable.length) return 'move 1';
		const some = usable.filter(m => focus.has(m.id));
		const m = rng.pick(some.length && rng.chance(0.6) ? some : usable);
		const events = special ? [] : [active.canDynamax && 'dynamax', active.canMegaEvo && 'mega', active.canZMove && active.canZMove[m.n - 1] && 'zmove', active.canTerastallize && 'terastallize'].filter(Boolean);
		const event = events.length && rng.chance(0.15) ? ` ${rng.pick(events)}` : '';
		if (event) special = true;
		const target = request.active.length > 1 && ['normal', 'any', 'adjacentFoe'].includes(m.target) ? ` ${1 + rng.int(2)}` : '';
		return `move ${m.n}${target}${event}`;
	}).join(', ');
}

/**
 * Plays aimed games until `enough` of them differ: { games, differ, used, best }. used counts the games in which the move
 * was used or the ability was on an active Pokemon; best is the shortest that differs, up to there. Half of the games are
 * mirrors, for the speed ties.
 */
function test(rowId, target, { count = 400, code, enough = Infinity, turns = 8 } = {}) {
	const twin = new Twin(rowId, target, code);
	const { row } = twin;
	const { dex } = row;
	const pool = prepare(row, loadPool(row));
	const all = legal(rowId);
	const own = wanted(row, pool, [target]);
	const helps = HELP.filter(h => {
		const [kind, id] = h.split(':');
		return h !== target && (kind === 'move' ? all.moves : all.abilities).includes(dex[kind === 'move' ? 'moves' : 'abilities'].get(id).name);
	});
	const help = helps.length ? wanted(row, pool, helps) : null;
	const focus = new Set([...own.focus, ...(help ? help.focus : [])]);
	const least = Math.max(row.rules.minTeamSize || 1, row.rules.pickedTeamSize || 1, row.doubles ? 3 : 2);
	const result = { games: 0, differ: 0, used: 0, best: null };
	for (; result.games < count && result.differ < enough; result.games++) {
		const rng = new Rng(`${rowId}|twin|${target}|${result.games}`);
		const team = () => {
			let first = true;
			return randomTeam(row, pool, rng, {
				lead: true, wantP: 0.8, plain: true, size: Math.min(6, least + rng.int(2)),
				want: r => {
					const mine = first || r.chance(0.4) || !help;
					first = false;
					return (mine ? own : help).want(r);
				},
			});
		};
		const one = team();
		const teams = [one, rng.chance(0.5) ? structuredClone(one) : team()];
		const writes = [`>start ${JSON.stringify({ formatid: row.format, seed: `sodium,${rng.hex}` })}`, ...teams.map((t, i) => `>player p${i + 1} ${JSON.stringify({ name: `Player ${i + 1}`, team: Teams.pack(t) })}`)];
		const stream = new BattleStream({ keepAlive: true });
		stream.push = () => {};
		writes.forEach(w => stream.write(w));
		const write = w => {
			writes.push(w);
			stream.write(w);
		};
		const { battle } = stream;
		let used = false;
		while (!battle.ended && battle.turn <= turns) {
			used ||= twin.kind === 'ability' && battle.getAllActive().some(p => p.ability === twin.id);
			for (const side of battle.sides) {
				if (battle.ended || side.isChoiceDone() || !side.requestState || side.activeRequest.wait) continue;
				write(`>${side.id} ${choose(side, rng, focus)}`);
				if (side.choice.error && !side.isChoiceDone()) write(`>${side.id} default`);
			}
		}
		used ||= twin.kind === 'move' && battle.log.some(l => l.startsWith('|move|') && l.split('|')[3] === twin.effect.name);
		if (used) result.used++;
		const at = twin.differs(writes);
		if (at < 0) continue;
		result.differ++;
		const short = writes.slice(0, Math.max(at + 1, 3));
		if (!result.best || short.length < result.best.length) result.best = short;
	}
	return result;
}

module.exports = { test, Twin };

if (require.main === module) {
	const [rowId, target, options] = process.argv.slice(2);
	console.log(JSON.stringify(test(rowId, target, JSON.parse(options || '{}'))));
}
