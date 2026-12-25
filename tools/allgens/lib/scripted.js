// Scenarios written by hand, for what random games can't get to: teams, a plan for each player and the line that Showdown's
// log has to have. `scenarios mine SET --scripted` plays them on Showdown and records them like mined ones; mining a set does it too.
'use strict';
const { segmentHash } = require('./compare.js');
const { BattleStream, Teams } = require('./ps.js');
const { loadRow } = require('./rows.js');

const ALL = { hp: 252, atk: 252, def: 252, spa: 252, spd: 252, spe: 252 };
const LEVEL = { hp: 31, atk: 31, def: 31, spa: 31, spd: 31, spe: 31 };
const mon = (species, ability, item, moves, more = {}) => ({ name: species, species, ability, item, moves, nature: 'Serious', evs: { ...ALL }, ivs: { ...LEVEL }, level: 100, gender: '', ...more });

/** The first of these moves that can still be used. */
const first = (side, ...ids) => {
	const known = side.active[0].moveSlots;
	return `move ${ids.find(id => known.some(m => m.id === id && m.pp > 0 && !m.disabled)) || 1}`;
};

const EVS = { hp: 252, atk: 0, def: 252, spa: 0, spd: 4, spe: 0 };
// Champions formats want points in some stat, and a draft six Pokemon.
const POINTS = { hp: 32, atk: 0, def: 0, spa: 0, spd: 0, spe: 0 };
const BENCH = [['Snorlax', 'Thick Fat'], ['Blastoise', 'Torrent'], ['Pikachu', 'Static'], ['Gengar', 'Cursed Body'], ['Machamp', 'Guts']].map(([s, a]) => mon(s, a, '', ['Protect'], { evs: POINTS }));
// As Z-Moves these do something in singles too, before they fail. The foe's Growl is there for those that undo it.
const zCase = (id, move, crystal, species, ability, effect) => ({
	row: 'champnddraft', target: `move:${id}`, line: `|-${effect.replace('@', `p1a: ${species}`)}|[zeffect]`, turns: 2,
	teams: [[mon(species, ability, crystal, [move, 'Rest'], { evs: POINTS }), ...BENCH.filter(b => b.species !== species)], [mon('Persian', 'Limber', '', ['Growl'], { evs: POINTS }), ...BENCH]],
	choose: (battle, side) => (side.id === 'p2' ? 'move 1' : battle.turn === 1 ? 'move 2' : 'move 1 zmove'),
});
const CASES = {
	// Up to gen 4 Pickup only matters to the Endless Battle Clause (sim/battle.ts, maybeTriggerEndlessBattleClause). After turn
	// 100 it ends a battle in which every active Pokemon is stale, one of them because of a foe, and a team that began with a
	// restorative berry and Pickup loses it. Slowbro eats a berry it was given; Linoone's ability was swapped by its foe.
	// In doubles the partners first go down with Memento, since a side with a Pokemon that is not stale is safe.
	...Object.fromEntries(['gen3', 'gen4', 'gen3-doubles', 'gen4-doubles'].map(set => {
		const doubles = set.endsWith('doubles');
		const partner = doubles ? [mon('Weezing', 'Levitate', '', ['Memento'], { evs: EVS })] : [];
		const plan = (battle, side) => {
			const foe = side.foe.active[0];
			if (side.id === 'p1') return battle.turn === 1 ? 'move trick' : foe.staleness ? first(side, 'growl', 'tailwhip') : first(side, 'cut');
			return foe.volatileStaleness ? first(side, 'amnesia', 'safeguard', 'growl') : first(side, 'skillswap');
		};
		return [set, [{
			row: `${set.slice(0, 4)}${doubles ? 'doubles' : 'singles'}`, target: 'ability:pickup',
			line: "|-message|Player 1's team started with the rudimentary means to perform restorative berry-cycling and thus loses.",
			teams: [
				[mon('Linoone', 'Pickup', 'Oran Berry', ['Growl', 'Tail Whip', 'Cut', 'Trick'], { evs: EVS }), ...partner],
				[mon('Slowbro', 'Oblivious', '', ['Skill Swap', 'Growl', 'Amnesia', 'Safeguard'], { evs: EVS }), ...partner],
			],
			choose: (battle, side) => {
				const own = plan(battle, side);
				return doubles ? `${own}${/trick|cut|skillswap/.test(own) ? ' 1' : ''}, ${side.active[1].fainted ? 'pass' : 'move memento 2'}` : own;
			},
		}]];
	})),
	// In singles Flower Veil only helps a holder that was made a Grass type.
	'champions-natdex': [
		zCase('helpinghand', 'Helping Hand', 'Normalium Z', 'Venusaur', 'Overgrow', 'clearnegativeboost|@'),
		zCase('followme', 'Follow Me', 'Normalium Z', 'Clefable', 'Cute Charm', 'clearnegativeboost|@'),
		zCase('ragepowder', 'Rage Powder', 'Buginium Z', 'Butterfree', 'Compound Eyes', 'clearnegativeboost|@'),
		zCase('holdhands', 'Hold Hands', 'Normalium Z', 'Raichu', 'Static', 'boost|@|spe|1'),
		zCase('aromaticmist', 'Aromatic Mist', 'Fairium Z', 'Aromatisse', 'Healer', 'boost|@|spd|2'),
		zCase('afteryou', 'After You', 'Normalium Z', 'Clefable', 'Cute Charm', 'boost|@|spe|1'),
		zCase('spotlight', 'Spotlight', 'Normalium Z', 'Lanturn', 'Volt Absorb', 'boost|@|spd|1'),
	{
		row: 'champnddraft', target: 'ability:flowerveil', line: '|-block|p1a: Florges|ability: Flower Veil|[of] p1a: Florges', turns: 2,
		teams: [[mon('Florges', 'Flower Veil', '', ['Calm Mind'], { evs: POINTS }), ...BENCH], [mon('Trevenant', 'Natural Cure', '', ["Forest's Curse", 'Will-O-Wisp'], { evs: POINTS }), ...BENCH]],
		choose: (battle, side) => (side.id === 'p2' && battle.turn === 2 ? 'move willowisp' : 'move 1'),
	}],
};

/** Plays a case on Showdown: the scenario, or an error when the line never comes. */
function record({ row: rowId, target, teams, line, choose, seed = '0'.repeat(31) + '1', turns = 200 }) {
	const row = loadRow(rowId);
	for (const t of teams) {
		const problems = row.validator.validateTeam(structuredClone(t));
		if (problems) throw new Error(`${rowId} ${target}: ${problems.join('; ')}`);
	}
	const stream = new BattleStream({ keepAlive: true });
	const segments = [];
	stream.push = m => segments.at(-1).push(m);
	const writes = [];
	const write = w => {
		writes.push(w);
		segments.push([]);
		stream.write(w);
	};
	write(`>start ${JSON.stringify({ formatid: row.format, seed: `sodium,${seed}` })}`);
	const packed = teams.map(t => Teams.pack(t));
	packed.forEach((team, i) => write(`>player p${i + 1} ${JSON.stringify({ name: `Player ${i + 1}`, team })}`));
	const { battle } = stream;
	while (!battle.ended && battle.turn <= turns) {
		const before = writes.length;
		for (const side of battle.sides) {
			if (battle.ended || side.isChoiceDone() || side.requestState === '') continue;
			write(`>${side.id} ${side.requestState === 'teampreview' ? 'team 1' : choose(battle, side)}`);
			if (side.choice.error) throw new Error(`${target}, turn ${battle.turn}: ${side.choice.error}`);
		}
		if (writes.length === before) throw new Error(`${target}: nobody can choose in turn ${battle.turn}`);
	}
	if (!battle.log.includes(line)) throw new Error(`${rowId} ${target}: Showdown never wrote ${line} (it ended in turn ${battle.turn}: ${battle.log.slice(-3).join(' ')})`);
	return { t: target, r: rowId, p: 3, w: line, s: seed, a: packed[0], b: packed[1], c: writes.slice(3).map(w => w.slice(1)).join('\n'), h: segments.map(segmentHash).join('') };
}
module.exports = { CASES, mon, record };
