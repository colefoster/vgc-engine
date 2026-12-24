// Fixed games of gens 3-8 for rare branches of abilities, statuses, weathers and other conditions: see rare-games.cjs.
//   node tools/event-core/gate-rare.cjs scripts review-a --engine '.cache/allgens/engine/dev-darwin/vgc sim'
'use strict';
const { rows } = require('../allgens/rows.json');
const format = (gen, doubles) => rows.find(r => r.id === `gen${gen}${doubles ? 'doubles' : 'singles'}`).format;
const BULK = { hp: 252, atk: 0, def: 128, spa: 0, spd: 128, spe: 0 };
const FAST = { hp: 0, atk: 252, def: 0, spa: 4, spd: 0, spe: 252 };
const mon = (species, ability, moves, o = {}) => ({
	name: species, species, item: o.item || '', ability, moves, evs: o.evs || BULK, nature: o.nature || 'Serious', level: o.level || 100,
	gender: o.gender || '', ivs: { hp: 31, atk: 31, def: 31, spa: 31, spd: 31, spe: 31, ...o.ivs }, ...o.set,
});
const cases = [];
/** `gen` is a number, or 'N doubles'. */
const game = (gen, name, p1, p2, turns, want, o = {}) => {
	const [g, d] = `${gen}`.split(' ');
	cases.push({ name: `gen${g}${d || ''} ${name}`, format: format(+g, d), teams: [p1, p2], turns, want, illegal: true, seeds: 200, ...o });
};
const times = (n, pair) => Array(n).fill(pair);
const start = d => (d ? ['team 1234', 'team 1234'] : ['team 123456', 'team 123456']);

// Transform names a copied Hidden Power after its type (sim/pokemon.ts:1331), and these two look moves up by that name.
for (const g of [4, 5, 6, 7]) {
	const ditto = [mon('Ditto', 'Limber', ['Transform'], { evs: FAST, item: g > 4 ? 'Choice Scarf' : '' })];
	const hp = { ivs: { spa: 30, spd: 30 }, evs: { hp: 252, atk: 0, def: 0, spa: 0, spd: 0, spe: 0 } };
	const foe = (sp, ab) => [mon('Shuckle', 'Sturdy', ['Hidden Power', 'Rest'], hp), mon(sp, ab, ['Splash', 'Rest'])];
	game(g, 'Forewarn on a copied Hidden Power', ditto, foe('Jynx', 'Forewarn'), [start(), ['move transform', 'move rest'], ['move rest', 'switch 2'], ['move rest', 'move rest']], ['|-transform|', 'ability: Forewarn|Hidden Power']);
	game(g, 'Anticipation on a copied Hidden Power', ditto, foe('Toxicroak', 'Anticipation'), [start(), ['move transform', 'move rest'], ['move rest', 'switch 2'], ['move rest', 'move rest']], ['|-transform|']);
}

// Serene Grace doubles the chance of `self` (data/abilities.ts:4130).
for (const g of [6, 7, 8]) {
	for (const [n, seeds] of [[1, 0], [2, 40], [3, 90]]) {
		game(g, `Diamond Storm with Serene Grace ${n}`, [mon('Diancie', 'Serene Grace', ['Diamond Storm'])], [mon('Shuckle', 'Sturdy', ['Rest'])], [start(), ...times(5, ['move 1', 'move 1'])], ['Diamond Storm', '-boost|p1a: Diancie|def'], { from: seeds });
	}
}

// A snatched move does not lock a Choice item (data/conditions.ts:327).
for (const g of [5, 6, 7]) {
	game(`${g} doubles`, 'a snatched move and a new Choice Scarf',
		[mon('Weavile', 'Pressure', ['Snatch', 'Swords Dance', 'Ice Shard'], { evs: FAST }), mon('Blissey', 'Natural Cure', ['Seismic Toss'])],
		[mon('Alakazam', 'Synchronize', ['Trick', 'Recover'], { evs: FAST, item: 'Choice Scarf' }), mon('Shuckle', 'Sturdy', ['Swords Dance', 'Rest'])],
		[start(1), ['move snatch, move 1 1', 'move trick 1, move swordsdance'], ['move iceshard 2, move 1 1', 'move recover, move rest'], ['move swordsdance, move 1 1', 'move recover, move rest']],
		['move: Trick', '|move|p1a: Weavile|Swords Dance|p1a: Weavile|[from] Snatch']);
}

// A forme has the handlers of its base species (sim/dex-species.ts:528): Arceus without its Plate comes back in as Arceus.
for (const d of ['', ' doubles']) {
	const two = l => (d ? [l[0], mon('Blissey', 'Natural Cure', ['Soft-Boiled']), ...l.slice(1)] : l);
	const c = (x, y) => (d ? [`${x[0]}, move 1`, `${y}, move 1`] : [x[0], y]);
	game(`4${d}`, 'Arceus without its Plate', two([mon('Arceus-Steel', 'Multitype', ['Fling', 'Recover'], { item: 'Iron Plate' }), mon('Snorlax', 'Immunity', ['Rest'])]), two([mon('Skarmory', 'Keen Eye', ['Roost', 'Sand Attack']), mon('Umbreon', 'Synchronize', ['Rest'])]),
		[start(d), c([`move fling${d && ' 1'}`], 'move roost'), c(['move recover'], 'move roost'), c([`switch ${d ? 3 : 2}`], 'move roost'), c([`switch ${d ? 3 : 2}`], 'move roost'), c(['move recover'], `move sandattack${d && ' 1'}`)], ['|-formechange|p1a: Arceus|Arceus|']);
}
game(8, 'Zacian that starts Crowned', [mon('Zacian-Crowned', 'Intrepid Sword', ['Behemoth Blade', 'Iron Head'], { item: 'Rusted Sword' })], [mon('Zacian', 'Intrepid Sword', ['Iron Head', 'Play Rough'], { item: 'Rusted Sword' })], [start(), ['move 1', 'move 1'], ['move 2', 'move 2']], ['Intrepid Sword']);
game(7, 'Silvally and Arceus keep the type of their item', [mon('Silvally-Fire', 'RKS System', ['Multi-Attack', 'Rest'], { item: 'Fire Memory' }), mon('Arceus-Water', 'Multitype', ['Judgment', 'Rest'], { item: 'Splash Plate' })], [mon('Blissey', 'Natural Cure', ['Soak', 'Knock Off']), mon('Ditto', 'Imposter', ['Transform'])],
	[start(), ['move 1', 'move soak'], ['move 1', 'move knockoff'], ['switch 2', 'switch 2'], ['move 1', 'move 1'], ['move 1', 'switch 2'], ['move 1', 'move soak']], ['Imposter']);

// Natural Cure hides which of two healed (data/abilities.ts:2812); Flower Veil and Synchronize.
for (const g of [5, 6, 7, 8]) {
	game(`${g} doubles`, 'Natural Cure, two switch out', [mon('Starmie', 'Natural Cure', ['Recover']), mon('Starmie', 'Illuminate', ['Recover']), mon('Snorlax', 'Immunity', ['Rest']), mon('Chansey', 'Natural Cure', ['Soft-Boiled'])],
		[mon('Jolteon', 'Volt Absorb', ['Thunder Wave', 'Protect'], { evs: FAST }), mon('Raichu', 'Static', ['Thunder Wave', 'Protect'], { evs: FAST }), mon('Snorlax', 'Immunity', ['Rest']), mon('Chansey', 'Natural Cure', ['Soft-Boiled'])],
		[start(1), ['move 1, move 1', 'move thunderwave 1, move thunderwave 2'], ['switch 3, switch 4', 'move protect, move protect'], ['switch 3, switch 4', 'move thunderwave 1, move thunderwave 2'], ['switch 3, move 1', 'move protect, move protect']], ['cured by Natural Cure']);
}
for (const g of [6, 7]) {
	game(`${g} doubles`, 'Flower Veil, Synchronize and Yawn', [mon('Florges', 'Flower Veil', ['Moonlight', 'Protect']), mon('Tangela', 'Regenerator', ['Protect', 'Toxic']), mon('Snorlax', 'Immunity', ['Rest']), mon('Chansey', 'Natural Cure', ['Soft-Boiled'])],
		[mon('Umbreon', 'Synchronize', ['Yawn', 'Toxic', 'Baby-Doll Eyes', 'Snarl']), mon('Slowbro', 'Own Tempo', ['Scald', 'Thunder Wave', 'Yawn', 'Slack Off']), mon('Snorlax', 'Immunity', ['Rest']), mon('Chansey', 'Natural Cure', ['Soft-Boiled'])],
		[start(1), ['move 1, move toxic 1', 'move yawn 2, move thunderwave 2'], ['move 1, move toxic 2', 'move babydolleyes 2, move scald 2'], ['move 1, move protect', 'move snarl, move scald 2'], ['move 1, move toxic 2', 'move snarl, move scald 2']], ['ability: Flower Veil', 'ability: Synchronize']);
}

// Weather and Utility Umbrella, Ice Face under Cloud Nine, a strong weather handed on (data/abilities.ts:923-960).
game(8, 'Ice Face while Cloud Nine comes and goes', [mon('Eiscue', 'Ice Face', ['Tackle', 'Hail', 'Protect'])], [mon('Golduck', 'Cloud Nine', ['Tackle', 'Protect']), mon('Snorlax', 'Immunity', ['Tackle', 'Protect'])],
	[start(), ['move hail', 'move tackle'], ['move protect', 'switch 2'], ['move tackle', 'move tackle'], ['move protect', 'switch 2'], ['move tackle', 'move tackle'], ['move hail', 'switch 2'], ['move tackle', 'move protect']], ['ability: Ice Face', 'Cloud Nine']);
game('8 doubles', 'Utility Umbrella in sun and rain', [mon('Ludicolo', 'Rain Dish', ['Surf', 'Rain Dance', 'Protect'], { item: 'Utility Umbrella' }), mon('Heliolisk', 'Dry Skin', ['Weather Ball', 'Sunny Day', 'Protect'], { item: 'Utility Umbrella' })],
	[mon('Charizard', 'Solar Power', ['Heat Wave', 'Weather Ball'], { item: 'Utility Umbrella' }), mon('Venusaur', 'Chlorophyll', ['Growth', 'Weather Ball', 'Synthesis'])],
	[start(1), ['move raindance, move protect', 'move heatwave, move growth'], ['move surf, move sunnyday', 'move weatherball 1, move weatherball 2'], ['move surf, move weatherball 1', 'move heatwave, move synthesis'], ['move protect, move weatherball 2', 'move weatherball 2, move weatherball 1']], ['SunnyDay', 'RainDance']);
for (const g of [6, 7]) {
	game(`${g} doubles`, 'a strong weather handed to the other holder', [mon('Groudon', 'Drought', ['Protect', 'Rest'], { item: 'Red Orb' }), mon('Groudon', 'Desolate Land', ['Protect', 'Rest'], { set: { name: 'Other' } }), mon('Snorlax', 'Immunity', ['Rest', 'Protect']), mon('Chansey', 'Natural Cure', ['Soft-Boiled', 'Protect'])],
		[mon('Rayquaza', 'Air Lock', ['Water Pulse', 'Rain Dance', 'Protect']), mon('Kyogre', 'Drizzle', ['Water Spout', 'Origin Pulse', 'Rain Dance']), mon('Snorlax', 'Immunity', ['Rest', 'Protect']), mon('Chansey', 'Natural Cure', ['Soft-Boiled', 'Protect'])],
		[start(1), ['move protect, move protect', 'move protect, move raindance'], ['switch 3, move protect', 'switch 3, move waterspout'], ['move protect, switch 3', 'move rest, move raindance'], ['move protect, move protect', 'switch 3, move originpulse']], ['DesolateLand', 'Air Lock']);
}

// Moody at both ends, Trace with nobody to copy, Berserk and a Berry, Mirror Armor, Rattled, Defiant against several drops.
for (const g of [5, 7, 8]) game(g, 'Moody for a long time', [mon('Glalie', 'Moody', ['Protect', 'Rest'])], [mon('Blissey', 'Natural Cure', ['Soft-Boiled'])], [start(), ...times(24, ['move rest', 'move 1'])], ['|-boost|p1a: Glalie|']);
for (const g of [4, 5, 6, 8]) game(`${g} doubles`, 'Trace waits for an ability it can copy', [mon('Porygon2', 'Trace', ['Recover', 'Tri Attack']), mon('Blissey', 'Natural Cure', ['Soft-Boiled'])],
	[mon('Arceus', 'Multitype', ['Recover']), mon('Porygon2', 'Trace', ['Recover']), mon('Snorlax', 'Thick Fat', ['Rest']), mon('Gyarados', 'Intimidate', ['Splash'])], [start(1), ['move recover, move 1', 'move 1, switch 3'], ['move triattack 1, move 1', 'switch 4, move 1'], ['move recover, move 1', 'move 1, move 1']], [/ability: Trace/]);
for (const g of [7, 8]) game(g, 'Berserk and a Sitrus Berry', [mon('Drampa', 'Berserk', ['Protect', 'Dragon Pulse'], { item: 'Sitrus Berry' })], [mon('Cinccino', 'Skill Link', ['Bullet Seed', 'Tail Slap'], { evs: FAST })], [start(), ...times(4, ['move dragonpulse', 'move tailslap'])], ['|-enditem|p1a: Drampa|Sitrus Berry|[eat]', '|-boost|p1a: Drampa|spa|1']);
game('8 doubles', 'Mirror Armor, Defiant and White Herb', [mon('Corviknight', 'Mirror Armor', ['Roost', 'Defog']), mon('Bisharp', 'Defiant', ['Protect', 'Iron Head'], { item: 'White Herb' })], [mon('Incineroar', 'Intimidate', ['Snarl', 'Parting Shot']), mon('Cinccino', 'Technician', ['Tickle', 'Protect']), mon('Gyarados', 'Intimidate', ['Splash']), mon('Whimsicott', 'Prankster', ['Tickle', 'Memento'])],
	[start(1), ['move roost, move ironhead 1', 'move snarl, move tickle 1'], ['move roost, move ironhead 2', 'move partingshot 1, move tickle 2'], ['move roost, move protect', 'move 1, move tickle 1']], ['Mirror Armor']);
// Statuses: gen 3's skipped sleep turns, gen 5's sleep counter on switching in, thawing by a move, Toxic's counter.
game(3, 'Sleep Talk turns do not count after a switch', [mon('Snorlax', 'Immunity', ['Rest', 'Sleep Talk', 'Body Slam']), mon('Blissey', 'Natural Cure', ['Soft-Boiled'])], [mon('Parasect', 'Effect Spore', ['Spore', 'Growth'])],
	[start(), ['move bodyslam', 'move spore'], ['move sleeptalk', 'move growth'], ['switch 2', 'move growth'], ['switch 2', 'move growth'], ...times(7, ['move bodyslam', 'move growth'])], ['Sleep Talk']);
game(5, 'sleep starts over on switching in', [mon('Snorlax', 'Thick Fat', ['Body Slam']), mon('Blissey', 'Serene Grace', ['Soft-Boiled'])], [mon('Parasect', 'Effect Spore', ['Spore', 'Growth'])],
	[start(), ['move bodyslam', 'move spore'], ['move bodyslam', 'move growth'], ['switch 2', 'move growth'], ['switch 2', 'move growth'], ...times(6, ['move bodyslam', 'move growth'])], ['|cant|p1a: Snorlax|slp']);
for (const g of [3, 5, 7, 8]) game(g, 'Flame Wheel and Scald thaw', [mon('Quilava', 'Blaze', ['Flame Wheel', 'Swift'])], [mon('Lapras', 'Shell Armor', ['Ice Beam', 'Rest'])], [start(), ...times(4, ['move swift', 'move icebeam']), ...times(4, ['move flamewheel', 'move icebeam'])], ['[from] move: Flame Wheel'], { seeds: 2000 });

// One Pokemon passes its item on while another cannot take it; thieves on both sides (data/abilities.ts, Symbiosis, Magician, Pickpocket).
for (const g of [6, 7, 8]) {
	const two = (a, b) => [a, b, mon('Snorlax', 'Immunity', ['Rest']), mon('Chansey', 'Natural Cure', ['Soft-Boiled'])];
	game(`${g} doubles`, 'Symbiosis passes an item on', two(mon('Florges', 'Symbiosis', ['Moonlight', 'Fling'], { item: 'Leftovers' }), mon('Snorlax', 'Gluttony', ['Fling', 'Body Slam'], { item: 'Sitrus Berry' })),
		two(mon('Weavile', 'Pickpocket', ['Night Slash', 'Fake Out'], { evs: FAST }), mon('Delphox', 'Magician', ['Psychic', 'Flamethrower', 'Protect'], { evs: FAST })),
		[start(1), ['move moonlight, move fling 1', 'move fakeout 1, move protect'], ['move fling 1, move bodyslam 1', 'move nightslash 2, move psychic 2'], ['move moonlight, move bodyslam 1', 'move nightslash 1, move flamethrower 2'], ['move moonlight, move bodyslam 1', 'move nightslash 2, move flamethrower 2']], ['ability: Symbiosis']);
}
// Transform and the abilities that watch a forme or a type.
for (const g of [7, 8]) {
	game(g, 'Transform into a changed forme', [mon('Ditto', 'Imposter', ['Transform'], { item: 'Choice Scarf', evs: FAST }), mon('Mimikyu', 'Disguise', ['Shadow Sneak', 'Rest'])], [mon('Mimikyu', 'Disguise', ['Shadow Claw', 'Swords Dance']), mon('Greninja', 'Protean', ['Water Shuriken', 'Ice Beam', 'Rest'])],
		[start(), ['move 1', 'move swordsdance'], ['move 1', 'switch 2'], ['switch 2', 'move icebeam'], ['switch 2', 'switch 2'], ['move 1', 'move shadowclaw']], ['Disguise', 'ability: Protean']);
}
game('8 doubles', 'Mimicry after Transform, and terrains that end', [mon('Ditto', 'Imposter', ['Transform'], { evs: FAST }), mon('Pincurchin', 'Electric Surge', ['Rest', 'Discharge'])], [mon('Stunfisk-Galar', 'Mimicry', ['Rest', 'Steel Roller']), mon('Tapu Lele', 'Psychic Surge', ['Psyshock', 'Rest'])],
	[start(1), ['move 1, move discharge', 'move steelroller 2, move rest'], ['move 1, move rest', 'move rest, move psyshock 2'], ...times(5, ['move 1, move rest', 'move rest, move rest'])], ['ability: Mimicry']);
// Future Sight after its user left, with the abilities and the item it asks for (data/conditions.ts:400).
for (const g of [4, 5, 6, 7, 8]) {
	game(g, 'Future Sight from a holder of Life Orb', [mon('Espeon', 'Synchronize', ['Future Sight', 'Rest'], { item: 'Life Orb' }), mon('Snorlax', 'Immunity', ['Rest'])], [mon('Blissey', 'Natural Cure', ['Substitute', 'Soft-Boiled']), mon('Umbreon', 'Synchronize', ['Rest'])],
		[start(), ['move futuresight', 'move substitute'], ['move rest', 'move softboiled'], ['move rest', 'move softboiled'], ['move futuresight', 'move softboiled'], ['switch 2', 'switch 2'], ['move rest', 'switch 2'], ['move rest', 'move softboiled'], ['switch 2', 'move softboiled']], ['Future Sight']);
}
// Truant through switches and recharging, in each generation's version.
for (const g of [3, 4, 5, 6, 8]) {
	game(g, 'Truant, Hyper Beam and Skill Swap', [mon('Slaking', 'Truant', ['Hyper Beam', 'Slack Off', 'Body Slam']), mon('Snorlax', 'Immunity', ['Rest'])], [mon('Gardevoir', 'Trace', ['Skill Swap', 'Calm Mind']), mon('Registeel', 'Clear Body', ['Rest', 'Amnesia'])],
		[start(), ['move bodyslam', 'move calmmind'], ['move bodyslam', 'move skillswap'], ['move slackoff', 'move calmmind'], ['switch 2', 'switch 2'], ['switch 2', 'move amnesia'], ['move hyperbeam', 'move amnesia'], ['default', 'move amnesia'], ['move bodyslam', 'move amnesia'], ['move bodyslam', 'move amnesia']], ['ability: Truant']);
}
// Gorging, spitting back and a Substitute; a Dynamaxed holder of a Choice item; G-Max Centiferno's trap once its user left.
game(8, 'Gulp Missile against a Substitute', [mon('Cramorant', 'Gulp Missile', ['Surf', 'Dive', 'Substitute', 'Roost'])], [mon('Electrode', 'Static', ['Thunderbolt', 'Substitute', 'Tackle', 'Thunder Wave'])], [start(), ['move surf', 'move tackle'], ['move surf', 'move substitute'], ['move dive', 'move tackle'], ['default', 'move tackle'], ['move substitute', 'move tackle'], ['move surf', 'move tackle'], ['move roost', 'move thunderbolt']], ['ability: Gulp Missile']);
game(8, 'Choice lock and Torment under Dynamax', [mon('Centiskorch', 'Flash Fire', ['Fire Lash', 'Leech Life', 'Crunch', 'Lunge'], { item: 'Choice Band', set: { gigantamax: true } }), mon('Snorlax', 'Immunity', ['Rest'])], [mon('Blissey', 'Natural Cure', ['Protect', 'Soft-Boiled', 'Seismic Toss']), mon('Umbreon', 'Synchronize', ['Torment', 'Rest'])],
	[start(), ['move firelash', 'move protect'], ['move firelash dynamax', 'move softboiled'], ['move leechlife', 'move softboiled'], ['move firelash', 'move softboiled'], ['move firelash', 'move softboiled'], ['switch 2', 'move softboiled'], ['move rest', 'move softboiled']], ['Dynamax', 'G-Max Centiferno']);
// Intimidate against a Substitute, and one that comes in by U-turn (data/mods/gen4/abilities.ts).
for (const g of [3, 4, 5, 6, 8]) game(`${g} doubles`, 'Intimidate, a Substitute and Clear Body', [mon('Gyarados', 'Intimidate', ['Dragon Dance', 'Waterfall'], { evs: FAST }), mon('Blissey', 'Natural Cure', ['Soft-Boiled']), mon('Salamence', 'Intimidate', ['Protect']), mon('Chansey', 'Natural Cure', ['Soft-Boiled'])],
	[mon('Metagross', 'Clear Body', ['Substitute', 'Rest']), mon('Snorlax', 'Thick Fat', ['Substitute', 'Rest']), mon('Milotic', 'Marvel Scale', ['Recover']), mon('Umbreon', 'Synchronize', ['Rest'])],
	[start(1), ['move dragondance, move 1', 'move substitute, move substitute'], ['switch 3, move 1', 'move rest, move rest'], ['switch 3, switch 4', 'switch 3, move rest'], ['switch 3, move 1', 'move 1, move rest']], ['|Intimidate|boost']);

// A called move that Heal Block, Gravity or Throat Chop stops draws a target in doubles all the same (sim/battle-actions.ts:503).
for (const g of [4, 5, 6, 7]) {
	const rest = [mon('Snorlax', 'Immunity', ['Rest']), mon('Chansey', 'Natural Cure', ['Soft-Boiled'])];
	game(`${g} doubles`, 'Heal Block stops a snatched move', [mon('Weavile', 'Pressure', ['Snatch', 'Ice Shard'], { evs: FAST }), mon('Skarmory', 'Keen Eye', ['Air Cutter', 'Roost']), ...rest], [mon('Gallade', 'Steadfast', ['Heal Block', 'Psycho Cut']), mon('Blissey', 'Natural Cure', ['Soft-Boiled', 'Seismic Toss']), ...rest],
		[start(1), ['move iceshard 2, move aircutter', 'move healblock, move seismictoss 1'], ['move snatch, move aircutter', 'move psychocut 2, move softboiled'], ['move iceshard 1, move aircutter', 'move psychocut 1, move seismictoss 2']], ['Heal Block|Soft-Boiled']);
	game(`${g} doubles`, 'Gravity stops a called move', [mon('Clefable', 'Magic Guard', ['Gravity', 'Copycat', 'Pound']), mon('Skarmory', 'Keen Eye', ['High Jump Kick', 'Air Cutter', 'Sleep Talk']), ...rest], [mon('Gallade', 'Steadfast', ['Hypnosis', 'Psycho Cut']), mon('Blissey', 'Natural Cure', ['Soft-Boiled', 'Seismic Toss']), ...rest],
		[start(1), ['move gravity, move aircutter', 'move hypnosis 2, move softboiled'], ['move pound 1, move sleeptalk', 'move psychocut 1, move seismictoss 2'], ['move pound 1, move sleeptalk', 'move psychocut 1, move seismictoss 2'], ['move pound 1, move sleeptalk', 'move psychocut 1, move seismictoss 2']], ['|move: Gravity|High Jump Kick']);
}

// Handlers that random games seldom call.
for (const [mv, z] of [['Parting Shot', 'Darkinium Z'], ['Memento', 'Darkinium Z']]) {
	game(7, `Z-${mv} heals the next one in`, [mon('Silvally', 'Intimidate', [mv, 'Protect'], { item: z, evs: FAST }), mon('Snorlax', 'Thick Fat', ['Body Slam']), mon('Blissey', 'Natural Cure', ['Soft-Boiled'])], [mon('Machamp', 'No Guard', ['Dynamic Punch', 'Bulk Up'])],
		[start(), ['switch 2', 'move dynamicpunch'], ['switch 2', 'move bulkup'], ['move 1 zmove', 'move bulkup'], ['switch 2', 'default'], ['default', 'move bulkup']], ['[zeffect]']);
}
for (const g of [7, 8]) {
	for (const mv of ['Rollout', 'Ice Ball']) {
		game(g, `${mv} into a Disguise`, [mon('Mimikyu', 'Disguise', ['Recover', 'Swords Dance'])], [mon('Miltank', 'Thick Fat', [mv, 'Defense Curl'])], [start(), ['move 2', 'move defensecurl'], ...times(5, ['move 1', 'move 1'])], ['ability: Disguise']);
	}
}
for (const g of [5, 6, 7, 8]) {
	game(g, 'Unnerve, a Berry and Unburden', [mon('Hitmonlee', 'Unburden', ['Roost', 'Swords Dance'], { item: 'Sitrus Berry', level: 60 }), mon('Snorlax', 'Suction Cups', ['Rest', 'Curse'], { item: 'Chesto Berry' })], [mon('Mewtwo', 'Unnerve', ['Psychic', 'Seismic Toss']), mon('Skarmory', 'Keen Eye', ['Roar', 'Toxic', 'Thief'])],
		[start(), ['move swordsdance', 'move seismictoss'], ['move swordsdance', 'switch 2'], ['move swordsdance', 'move toxic'], ['switch 2', 'move roar'], ['move curse', 'move roar'], ['move curse', 'move toxic'], ['move rest', 'switch 2'], ['move rest', 'switch 2'], ['move curse', 'move thief']], ['ability: Suction Cups', 'Sitrus Berry|[eat]']);
	game(g, 'Heavy Metal, Light Metal and Steadfast', [mon('Aggron', 'Heavy Metal', ['Heavy Slam', 'Low Kick', 'Rock Slide']), mon('Lucario', 'Steadfast', ['Low Kick', 'Grass Knot'])], [mon('Metagross', 'Light Metal', ['Grass Knot', 'Heavy Slam', 'Iron Head'], { evs: { hp: 252, atk: 0, def: 0, spa: 0, spd: 0, spe: 252 } })],
		[start(), ['move heavyslam', 'move grassknot'], ['move lowkick', 'move heavyslam'], ['switch 2', 'move grassknot'], ...times(4, ['move grassknot', 'move ironhead'])], ['|-boost|p1a: Lucario|spe|1']);
}
game(8, 'Ripen and Cheek Pouch', [mon('Appletun', 'Ripen', ['Stuff Cheeks', 'Recycle'], { item: 'Liechi Berry' }), mon('Greedent', 'Cheek Pouch', ['Belly Drum', 'Bug Bite', 'Recycle'], { item: 'Sitrus Berry' })], [mon('Tyranitar', 'Unnerve', ['Rock Slide', 'Taunt']), mon('Snorlax', 'Ripen', ['Fling', 'Rest', 'Body Slam'], { item: 'Occa Berry' })],
	[start(), ['move stuffcheeks', 'move rockslide'], ['move stuffcheeks', 'switch 2'], ['move recycle', 'move bodyslam'], ['move stuffcheeks', 'move bodyslam'], ['switch 2', 'move rest'], ['move bellydrum', 'move rest'], ['move bugbite', 'move rest'], ['move recycle', 'move fling']], ['ability: Ripen', 'ability: Cheek Pouch']);
game(8, 'As One and a Berry', [mon('Calyrex-Ice', 'As One (Glastrier)', ['Glacial Lance', 'Trick Room'])], [mon('Blissey', 'Natural Cure', ['Seismic Toss', 'Soft-Boiled'], { item: 'Oran Berry' }), mon('Snorlax', 'Thick Fat', ['Rest'], { level: 30, item: 'Sitrus Berry' })], [start(), ['move glaciallance', 'move seismictoss'], ['move glaciallance', 'switch 2'], ['move trickroom', 'default'], ['move glaciallance', 'move seismictoss']], ['As One', 'Chilling Neigh']);
game(6, 'Sweet Veil until Worry Seed', [mon('Slurpuff', 'Sweet Veil', ['Rest', 'Tackle'])], [mon('Parasect', 'Effect Spore', ['Spore', 'Worry Seed'])], [start(), ['move tackle', 'move spore'], ['move tackle', 'move spore'], ['move rest', 'move worryseed'], ['move tackle', 'move spore']], ['ability: Sweet Veil']);

module.exports = cases;
