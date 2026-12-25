// Scenarios written by hand, for what random games can't get to: teams, a plan for each player and the line that Showdown's
// log has to have. `scenarios mine SET --scripted` plays them on Showdown and records them like mined ones; mining a set does it too.
'use strict';
const { segmentHash } = require('./compare.js');
const { BattleStream, Teams } = require('./ps.js');
const { Twin } = require('./twin.js');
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
// As Z-Moves these do something in singles too, before they fail. The foe's Growl is there for those that undo it. `made` is
// how the row's teams are filled up.
const zCase = (row, made, id, move, crystal, species, ability, effect) => ({
	row, target: `move:${id}`, line: `|-${effect.replace('@', `p1a: ${species}`)}|[zeffect]`, turns: 3,
	teams: [made([species, ability, crystal, [move, 'Rest']]), made(['Espeon', 'Magic Bounce', '', ['Growl', 'Protect']])],
	// The plain move first, into Magic Bounce, then the Z-Move, then the plain one into Protect.
	choose: (battle, side) => (side.id === 'p1' && battle.turn === 2 ? 'move 1 zmove' : side.id === 'p2' && battle.turn === 3 ? 'move protect' : 'move 1'),
});
const Z_MOVES = [
	['helpinghand', 'Helping Hand', 'Normalium Z', 'Venusaur', 'Overgrow', 'clearnegativeboost|@'], ['followme', 'Follow Me', 'Normalium Z', 'Clefable', 'Cute Charm', 'clearnegativeboost|@'],
	['ragepowder', 'Rage Powder', 'Buginium Z', 'Butterfree', 'Compound Eyes', 'clearnegativeboost|@'], ['holdhands', 'Hold Hands', 'Normalium Z', 'Raichu', 'Static', 'boost|@|spe|1'],
	['aromaticmist', 'Aromatic Mist', 'Fairium Z', 'Aromatisse', 'Healer', 'boost|@|spd|2'], ['afteryou', 'After You', 'Normalium Z', 'Clefable', 'Cute Charm', 'boost|@|spe|1'],
	['spotlight', 'Spotlight', 'Normalium Z', 'Lanturn', 'Volt Absorb', 'boost|@|spd|1'],
];
const draft = own => [mon(...own, { evs: POINTS }), ...BENCH.filter(b => b.species !== own[0])];
const alone = own => [mon(...own, { evs: EVS })];
// Any status move of a Dynamax Pokemon is Max Guard, and stops the foe's Scratch.
const guardCase = (id, move, species, ability) => ({
	row: 'gen8singles', target: `move:${id}`, line: `|-activate|p1a: ${species}|move: Max Guard`, turns: 2,
	teams: [alone([species, ability, '', [move]]), alone(['Persian', 'Limber', '', ['Scratch']])],
	choose: (battle, side) => (side.id === 'p1' && battle.turn === 2 ? 'move 1 dynamax' : 'move 1'),
});
// Plus and Minus have nothing to do in gen 5 singles, but at one Speed with a Thick Fat foe the two draw for their order,
// and that moves every random number after it.
const tieCase = (ability, species, foe) => ({
	row: 'gen5singles', target: `ability:${ability.toLowerCase()}`, line: '|turn|3', turns: 2, differs: true,
	teams: [alone([species, ability, '', ['Thunderbolt']]), alone([foe, 'Thick Fat', '', ['Rest']])],
	choose: () => 'move 1',
});
// In singles Flower Veil only helps a holder that was made a Grass type.
const veilCase = (row, made, species) => ({
	row, target: 'ability:flowerveil', line: `|-block|p1a: ${species}|ability: Flower Veil|[of] p1a: ${species}`, turns: 2,
	teams: [made([species, 'Flower Veil', '', ['Calm Mind']]), made(['Trevenant', 'Natural Cure', '', ["Forest's Curse", 'Will-O-Wisp']])],
	choose: (battle, side) => (side.id === 'p2' && battle.turn === 2 ? 'move willowisp' : 'move 1'),
});
// Future Sight lands while its user is on the bench, so the Pokemon that came in is an ally of the attacker and its Battery or
// Power Spot counts. `hp` is what the foe has left; without the ability it is more.
const benchCase = (row, made, ability, species, move, hp) => ({
	row, target: `ability:${ability.toLowerCase().replace(' ', '')}`, line: `|-damage|p2a: Snorlax|${hp}`, turns: 3,
	teams: [made(['Alakazam', 'Inner Focus', '', ['Future Sight']], [species, ability, '', [move]]), made(['Snorlax', 'Thick Fat', '', ['Amnesia']])],
	choose: (battle, side) => (side.id === 'p1' && battle.turn === 2 ? 'switch 2' : 'move 1'),
});
const pair = (...own) => own.map(o => mon(...o, { evs: EVS }));
const draftPair = (...own) => [...own.map(o => mon(...o, { evs: POINTS })), ...BENCH.filter(b => !own.some(o => o[0] === b.species)), mon('Lanturn', 'Volt Absorb', '', ['Rest'], { evs: POINTS })].slice(0, 6);
// By random play these are too rare in singles: a one-hit KO move against Sturdy, and a frozen Pokemon that gets Magma Armor.
const RARE = {
	gen3: [{
		row: 'gen3singles', target: 'ability:magmaarmor', line: '|-activate|p1a: Gardevoir|ability: Magma Armor', until: true,
		teams: [
			[mon('Gardevoir', 'Trace', '', ['Calm Mind'], { evs: EVS }), mon('Snorlax', 'Thick Fat', '', ['Amnesia'], { evs: EVS })],
			[mon('Castform', 'Forecast', '', ['Powder Snow'], { evs: EVS }), mon('Camerupt', 'Magma Armor', '', ['Amnesia'], { evs: EVS })],
		],
		// Once Gardevoir is frozen, Camerupt comes in, and Gardevoir goes out and in again to copy its ability.
		choose: (battle, side) => {
			const [own, foe] = [side.active[0], side.foe.active[0]];
			if (side.requestState === 'switch') return 'switch 2';
			const frozen = battle.sides[0].pokemon.some(p => p.species.id === 'gardevoir' && p.status === 'frz');
			if (side.id === 'p1') return foe.species.id === 'camerupt' && frozen ? 'switch 2' : 'move 1';
			return (own.species.id === 'castform') === frozen ? 'switch 2' : 'move 1';
		},
	}],
	gen4: [{
		row: 'gen4singles', target: 'ability:sturdy', line: '|-immune|p2a: Golem|[from] ability: Sturdy', turns: 5,
		teams: [alone(['Dugtrio', 'Sand Veil', '', ['Fissure']]), alone(['Golem', 'Sturdy', '', ['Defense Curl']])], choose: () => 'move 1',
	}],
};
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
		return [set, [...(RARE[set] || []), {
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
	gen5: [tieCase('Plus', 'Klang', 'Hariyama'), tieCase('Minus', 'Electrike', 'Walrein'), {
		row: 'gen5singles', target: 'move:swallow', line: '|-end|p1a: Mawile|Stockpile', turns: 6,
		teams: [alone(['Mawile', 'Hyper Cutter', '', ['Stockpile', 'Swallow']]), alone(['Persian', 'Limber', '', ['Scratch']])],
		choose: (battle, side) => (side.id === 'p1' && side.active[0].volatiles.stockpile && side.active[0].hp < side.active[0].maxhp ? 'move swallow' : 'move 1'),
	}],
	gen7: [...Z_MOVES.map(z => zCase('gen7singles', alone, ...(z[0] === 'helpinghand' ? [...z.slice(0, 3), 'Gardevoir', 'Synchronize', z[5]] : z))), veilCase('gen7singles', alone, 'Florges'), benchCase('gen7singles', pair, 'Battery', 'Charjabug', 'Bug Bite', '405/524')],
	gen8: [
		guardCase('coaching', 'Coaching', 'Poliwrath', 'Water Absorb'), guardCase('helpinghand', 'Helping Hand', 'Venusaur', 'Overgrow'), guardCase('holdhands', 'Hold Hands', 'Raichu', 'Static'),
		guardCase('followme', 'Follow Me', 'Clefable', 'Magic Guard'), guardCase('ragepowder', 'Rage Powder', 'Butterfree', 'Compound Eyes'), guardCase('afteryou', 'After You', 'Clefable', 'Magic Guard'),
		guardCase('aromaticmist', 'Aromatic Mist', 'Aromatisse', 'Healer'), veilCase('gen8singles', alone, 'Comfey'), benchCase('gen8singles', pair, 'Power Spot', 'Stonjourner', 'Rock Slide', '348/524'),
	],
	champions: [veilCase('champou', draft, 'Florges')],
	'champions-natdex': [...Z_MOVES.map(z => zCase('champnddraft', draft, ...z)), veilCase('champnddraft', draft, 'Florges'), benchCase('champnddraft', draftPair, 'Battery', 'Charjabug', 'Bug Bite', '120/267'), benchCase('champnddraft', draftPair, 'Power Spot', 'Stonjourner', 'Rock Slide', '56/267')],
};

/** Plays a case on Showdown: the scenario, or an error when the line never comes. */
function record({ row: rowId, target, teams, line, choose, until, differs, seed = '0'.repeat(31) + '1', turns = 200 }) {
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
	while (!battle.ended && battle.turn <= turns && !(until && battle.log.includes(line))) {
		const before = writes.length;
		for (const side of battle.sides) {
			if (battle.ended || side.isChoiceDone() || side.requestState === '') continue;
			write(`>${side.id} ${side.requestState === 'teampreview' ? 'team 1' : choose(battle, side)}`);
			if (side.choice.error) throw new Error(`${target}, turn ${battle.turn}: ${side.choice.error}`);
		}
		if (writes.length === before) throw new Error(`${target}: nobody can choose in turn ${battle.turn}`);
	}
	if (!battle.log.includes(line)) throw new Error(`${rowId} ${target}: Showdown never wrote ${line} (it ended in turn ${battle.turn}: ${battle.log.slice(-3).join(' ')})`);
	// A move has to have been used as itself too, not only as a Z-Move or Max Move.
	const [kind, id] = target.split(':');
	if (kind === 'move' && !battle.log.some(l => l.startsWith('|move|') && row.dex.moves.get(l.split('|')[3]).id === id && !l.includes('[zeffect]'))) throw new Error(`${rowId} ${target}: the plain move was never used`);
	if (differs && new Twin(rowId, target).differs(writes) < 0) throw new Error(`${rowId} ${target}: the game is the same with a stand-in`);
	return { t: target, r: rowId, p: 3, w: line, s: seed, a: packed[0], b: packed[1], c: writes.slice(3).map(w => w.slice(1)).join('\n'), h: segments.map(segmentHash).join('') };
}
module.exports = { CASES, mon, record };
