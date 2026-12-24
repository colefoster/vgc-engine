// Fixed games of gens 3-8 for branches of an effect's code that no random game and no other scenario ran: see rare-games.cjs.
//   node tools/event-core/gate-rare.cjs scripts corners --engine 'target/debug/vgc sim'
'use strict';
const { rows } = require('../allgens/rows.json');
const format = (gen, doubles) => rows.find(r => r.id === `gen${gen}${doubles ? 'doubles' : 'singles'}`).format;
const mon = (species, ability, moves, o = {}) => ({
	name: species, species, item: o.item || '', ability, moves, evs: { hp: 252, atk: 0, def: 4, spa: 0, spd: 0, spe: 0, ...o.evs }, nature: 'Serious', level: o.level || 100,
	gender: '', ivs: { hp: 31, atk: 31, def: 31, spa: 31, spd: 31, spe: 31, ...o.ivs }, ...o.set,
});
const cases = [];
/** `gen` is a number, or 'N doubles'. Gens 3 and 4 have no Team Preview, so no turn for it. */
const game = (gen, name, p1, p2, turns, want, o = {}) => {
	const [g, d] = `${gen}`.split(' ');
	cases.push({ name: `gen${g}${d || ''} ${name}`, format: format(+g, d), teams: [p1, p2], turns: [...(+g < 5 ? [] : [d ? ['team 1234', 'team 1234'] : ['team 123456', 'team 123456']]), ...turns], want, illegal: true, from: 0, seeds: o.seeds || 200 });
};
const times = (n, pair) => Array(n).fill(pair);
const FAST = { evs: { spe: 252 } };
const wall = (moves = ['Soft-Boiled'], o) => mon('Blissey', 'Natural Cure', moves, o);

// An item that will not go to the one who takes it goes back (data/moves.ts:19328, :3123, :1254; data/abilities.ts:3250, data/mods/gen6/abilities.ts symbiosis).
for (const g of [6, 7]) {
	const blastoise = (moves, ability = 'Torrent', o) => mon('Blastoise', ability, moves, o);
	for (const move of ['Thief', 'Covet']) game(g, `${move} of the user's own Mega Stone`, [blastoise([move, 'Rest'])], [mon('Snorlax', 'Immunity', ['Rest', 'Knock Off'], { item: 'Blastoisinite' })], times(4, ['move 1', 'move 1']), [`|${move}|`, '|-damage|p2a']);
	game(g, "Pickpocket of the holder's own Mega Stone", [blastoise(['Rest'], 'Pickpocket')], [mon('Snorlax', 'Immunity', ['Tackle'], { item: 'Blastoisinite' })], times(3, ['move 1', 'move 1']), ['|-damage|p1a']);
	game(g, "Bestow of the target's own Mega Stone", [blastoise(['Rest', 'Tackle'])], [mon('Snorlax', 'Immunity', ['Bestow', 'Tackle'], { item: 'Blastoisinite' })], [...times(2, ['move 2', 'move 1']), ['move 2', 'move 2']], ['|Bestow|', '|-fail|']);
	game(`${g} doubles`, "Symbiosis with the ally's own Mega Stone", [blastoise(['Rest'], 'Torrent', { item: 'Lum Berry' }), mon('Florges', 'Symbiosis', ['Protect', 'Moonblast'], { item: 'Blastoisinite' })], [mon('Mew', 'Synchronize', ['Toxic', 'Seismic Toss']), wall()], [['move 1, move 1', 'move 1 1, move 1'], ['move 1, move 2 1', 'move 1 1, move 1']], ['|-enditem|p1a: Blastoise|Lum Berry']);
}
for (const move of ['Trick', 'Switcheroo']) game(8, `${move} of a Rusted Sword to Zacian`, [mon('Snorlax', 'Immunity', [move, 'Tackle'], { item: 'Rusted Sword' })], [mon('Zacian', 'Intrepid Sword', ['Tackle'])], times(3, ['move 1', 'move 1']), [`|${move}|`, '|-fail|']);
for (const g of [3, 4, 5]) game(g, 'Trick on Mail', [mon('Alakazam', 'Synchronize', ['Trick', 'Knock Off', 'Thief'], { item: 'Leftovers' })], [mon('Snorlax', 'Immunity', ['Rest'], { item: 'Mail' })], [['move 1', 'move 1'], ['move 1', 'move 1'], ['move 2', 'move 1']], ['|Trick|', '|Knock Off|']);
for (const g of [3, 4]) game(g, 'Knock Off and Thief on Sticky Hold', [mon('Alakazam', 'Synchronize', ['Knock Off', 'Thief', 'Trick'])], [mon('Muk', 'Sticky Hold', ['Rest'], { item: 'Leftovers' })], [['move 1', 'move 1'], ['move 2', 'move 1'], ['move 3', 'move 1']], ['ability: Sticky Hold']);

for (const g of [3, 4]) game(g, 'Trick by a holder with Sticky Hold', [mon('Muk', 'Sticky Hold', ['Trick', 'Rest'], { item: 'Leftovers' })], [mon('Mew', 'Synchronize', ['Rest'], { item: 'Lum Berry' })], times(2, ['move 1', 'move 1']), ['|Trick|']);
for (const move of ['Trick', 'Switcheroo']) game(8, `${move} by Zacian with a Rusted Sword`, [mon('Zacian-Crowned', 'Intrepid Sword', [move, 'Tackle'], { item: 'Rusted Sword' })], [mon('Snorlax', 'Immunity', ['Tackle'], { item: 'Leftovers' })], times(2, ['move 1', 'move 1']), [`|${move}|`, '|-fail|']);

// Two-turn moves called with no foe standing choose a slot at random (data/conditions.ts:305).
for (const g of [5, 6, 7, 8]) for (const d of ['', ' doubles']) {
	const team = first => (d ? [first, mon('Electrode', 'Soundproof', ['Memento'], FAST), wall()] : [first, wall()]);
	const turn = d ? ['move 1, move 2', 'move 1, move 1'] : ['move 1', 'move 1'];
	const next = d ? ['move 1, move 2', 'default'] : ['move 1', 'default'];
	const one = mon('Snorlax', 'Immunity', ['Metronome', 'Rest'], { ivs: { spe: 0 } });
	game(`${g}${d}`, 'Metronome calls a two-turn move with every foe down', d ? [one, wall(['Tackle', 'Soft-Boiled']), wall()] : [one, wall()], team(mon('Electrode', 'Soundproof', ['Memento'], FAST)), [turn, next, next],
		[/\|faint\|p2a[^]*\|Metronome\|[^\n]*\n\|move\|p1a: Snorlax\|[^|]*\|[^\n]*\[still\][^\n]*\n\|-prepare\|/], { seeds: 3000 });
}
// A move that something stops only once another move has called it, and a Z-Move that gravity lets start.
for (const g of [7, 8]) game(g, 'Copycat calls a sound move under Throat Chop', [mon('Mew', 'Synchronize', ['Throat Chop', 'Hyper Voice'], FAST)], [mon('Snorlax', 'Immunity', ['Copycat', 'Tackle'])], [['move 1', 'move 2'], ['move 2', 'move 1'], ['move 1', 'move 1']], ['|cant|p2a: Snorlax|move: Throat Chop']);
for (const g of [5, 6, 7]) game(g, 'Copycat calls a healing move under Heal Block', [mon('Mew', 'Synchronize', ['Heal Block', 'Drain Punch', 'Recover'], FAST)], [mon('Snorlax', 'Immunity', ['Copycat', 'Rest'])], [['move 1', 'move 1'], ['move 2', 'move 1'], ['move 3', 'move 1']], ['|Copycat|']);
game(4, 'Copycat and Assist under Heal Block', [mon('Mew', 'Synchronize', ['Heal Block', 'Recover', 'Roost'], FAST)], [mon('Snorlax', 'Immunity', ['Copycat', 'Assist']), mon('Lugia', 'Pressure', ['Recover', 'Roost', 'Tackle'])], [['move 1', 'move 1'], ['move 2', 'move 1'], ...times(3, ['move 3', 'move 2'])], ['|Copycat|', '|Assist|']);
for (const [move, item, sp] of [['Splash', 'Normalium Z', 'Magikarp'], ['Magnet Rise', 'Electrium Z', 'Magnezone'], ['Telekinesis', 'Psychium Z', 'Mew']]) game(7, `Z-${move} under Gravity`, [mon(sp, 'Swift Swim', [move, 'Tackle'], { item })], [wall(['Gravity', 'Soft-Boiled'], FAST)], [['move 2', 'move 1'], ['move 1 zmove', 'move 2'], ['move 2', 'move 2']], ['|-zpower|', 'move: Gravity']);
game('7 doubles', 'Pollen Puff under Heal Block', [mon('Ribombee', 'Honey Gather', ['Pollen Puff', 'Tackle']), mon('Snorlax', 'Immunity', ['Tackle', 'Belly Drum'])], [mon('Mew', 'Synchronize', ['Heal Block', 'Rest'], FAST), wall()], [['move 2 1, move 2', 'move 2, move 1'], ['move 1 -2, move 1 1', 'move 1, move 1'], ['move 1 -2, move 1 1', 'move 2, move 1']], ['move: Heal Block']);
game('7 doubles', 'Pollen Puff to an ally under Heal Block', [mon('Ribombee', 'Honey Gather', ['Pollen Puff', 'Protect'], FAST), mon('Snorlax', 'Immunity', ['Tackle', 'Belly Drum'])], [mon('Mew', 'Synchronize', ['Heal Block', 'Rest']), wall()], [['move 2, move 2', 'move 1, move 1'], ['move 1 -2, move 1 1', 'move 2, move 1']], ['move: Heal Block']);
// Moves with nothing to call.
game(3, 'Sleep Talk with no move to call', [mon('Snorlax', 'Immunity', ['Splash', 'Sleep Talk', 'Focus Punch'].slice(1))], [mon('Mew', 'Synchronize', ['Tackle', 'Spore'], FAST)], [['move 2', 'move 2'], ...times(3, ['move 1', 'move 1'])], ['|Sleep Talk|']);
for (const g of [5, 6, 7]) game(g, 'Assist with no move to call', [mon('Snorlax', 'Immunity', ['Assist']), mon('Mew', 'Synchronize', ['Protect', 'Counter'])], [mon('Mew', 'Synchronize', ['Tackle'])], times(2, ['move 1', 'move 1']), ['|Assist|', '|-fail|']);
for (const g of [4, 5, 6, 7, 8]) {
	game(g, 'Last Resort as the only move', [mon('Snorlax', 'Immunity', ['Last Resort'])], [mon('Mew', 'Synchronize', ['Tackle'])], times(2, ['move 1', 'move 1']), ['|Last Resort|', '|-fail|']);
}
for (const g of [4, 5, 6, 7]) for (const move of ['Foresight', 'Odor Sleuth']) game(g, `${move} after Miracle Eye`, [mon('Mew', 'Synchronize', ['Miracle Eye', move, 'Tackle'])], [mon('Spiritomb', 'Pressure', ['Rest'])], [['move 1', 'move 1'], ['move 2', 'move 1'], ['move 3', 'move 1']], ['|-fail|']);
for (const g of [3, 4]) game(g, 'Disable on Struggle', [mon('Mew', 'Synchronize', ['Taunt', 'Disable'], FAST)], [mon('Snorlax', 'Immunity', ['Rest'])], [['move 1', 'move 1'], ['move 2', 'move 1'], ['move 2', 'move 1']], ['|Struggle|', '|-fail|']);
for (const g of [3, 4]) game(g, 'Disable on a Pokemon that has not moved', [mon('Mew', 'Synchronize', ['Disable'], FAST)], [mon('Snorlax', 'Immunity', ['Tackle'])], times(2, ['move 1', 'move 1']), ['|Disable|']);
game(3, 'Conversion 2 after Curse and Struggle', [mon('Porygon2', 'Trace', ['Conversion 2', 'Taunt'])], [mon('Snorlax', 'Immunity', ['Curse', 'Rest'])], [['move 1', 'move 1'], ['move 1', 'move 1'], ['move 2', 'move 1'], ['move 1', 'move 1'], ['move 1', 'move 1']], ['typechange', '|Struggle|']);
for (const second of [['Toxic', 'par'], ['Substitute', 'Substitute']]) game(3, `Will-O-Wisp on Flash Fire behind ${second[0]}`, [mon('Mew', 'Synchronize', ['Will-O-Wisp', 'Toxic', 'Ember'])], [mon('Rapidash', 'Flash Fire', ['Substitute', 'Conversion', 'Rest'], FAST), wall()], [['move 2', 'move 1'], ['move 2', 'move 3'], ['move 1', 'move 1'], ['move 3', 'move 1'], ['move 1', 'move 3']], ['|Will-O-Wisp|']);
game(3, 'Will-O-Wisp on a Flash Fire holder that is no Fire type', [mon('Mew', 'Synchronize', ['Will-O-Wisp', 'Toxic', 'Ember'])], [mon('Snorlax', 'Flash Fire', ['Substitute', 'Tackle'], FAST)], [['move 1', 'move 2'], ['move 1', 'move 1'], ['move 2', 'move 2'], ['move 2', 'move 2'], ['move 2', 'move 2'], ['move 1', 'move 2'], ['move 3', 'move 2']], ['|Will-O-Wisp|', 'Flash Fire']);
// Types that cannot change, and types that are gone.
for (const g of [4, 5, 6, 7, 8]) {
	const moves = ['Conversion', 'Conversion 2', 'Camouflage', 'Reflect Type'].filter((_, i) => (g > 7 ? i !== 2 : g > 4 || i < 3));
	game(g, 'Arceus and the moves that change a type', [mon('Arceus', 'Multitype', moves)], [mon('Mew', 'Synchronize', ['Tackle', 'Rest'], FAST)], moves.map((_, i) => [`move ${i + 1}`, 'move 1']), moves.slice(0, 2).map(m => `|${m}|`));
}
for (const g of [7, 8]) {
	game(g, 'Reflect Type on a Pokemon with no type', [mon('Mew', 'Synchronize', ['Reflect Type', 'Trick-or-Treat'])], [mon('Arcanine', 'Intimidate', ['Burn Up', 'Rest'], FAST)], [['move 1', 'move 1'], ['move 1', 'move 2'], ['move 2', 'move 2'], ['move 1', 'move 2']], ['|Burn Up|', '|-fail|', 'Trick-or-Treat']);
	game(g, 'Stockpile with Defense already at its top', [mon('Snorlax', 'Immunity', ['Iron Defense', 'Stockpile', 'Spit Up', 'Swallow'])], [wall(['Seismic Toss', 'Soft-Boiled'])], [...times(3, ['move 1', 'move 1']), ['move 2', 'move 1'], ['move 3', 'move 1'], ['move 2', 'move 1'], ['move 4', 'move 1']], ['In Gen 7, Stockpile']);
	game(g, 'Stockpile with Special Defense already at its top', [mon('Snorlax', 'Immunity', ['Amnesia', 'Stockpile', 'Spit Up', 'Swallow'])], [wall(['Seismic Toss', 'Soft-Boiled'])], [...times(3, ['move 1', 'move 1']), ['move 2', 'move 1'], ['move 3', 'move 1']], ['In Gen 7, Stockpile']);
}
for (const [sp, name] of [['Arcanine', 'no type'], ['Oricorio', 'only its second type'], ['Volcanion', 'Water']]) game(7, `Revelation Dance from a user with ${name}`, [mon(sp, 'Flash Fire', ['Burn Up', 'Revelation Dance'])], [wall()], [['move 1', 'move 1'], ['move 2', 'move 1'], ['move 2', 'move 1']], ['|Revelation Dance|']);
// Gen 4: U-turn through a Substitute, a berry against a crash, Magic Guard on Toxic Spikes, Chatter from others.
game('4 doubles', 'Intimidate after U-turn broke one Substitute', [mon('Scizor', 'Technician', ['U-turn', 'Rest'], { evs: { atk: 252 } }), wall(), mon('Gyarados', 'Intimidate', ['Tackle'])], [mon('Mew', 'Synchronize', ['Substitute', 'Rest'], FAST), wall(['Soft-Boiled'])], [['move 1 1, move 1', 'move 1, move 1'], ['move 1, move 1', 'move 1, move 1']], ['if U-turn breaks Substitute the incoming Intimidate does nothing']);
for (const move of ['Jump Kick', 'High Jump Kick']) game(4, `${move} misses a holder of a Chople Berry`, [mon('Mew', 'Synchronize', [move, 'Rest'])], [mon('Snorlax', 'Immunity', ['Double Team', 'Tackle'], { item: 'Chople Berry' })], [...times(4, ['move 1', 'move 1']), ['move 1', 'move 2']], ['|-miss|']);
game(4, 'Magic Guard on Toxic Spikes', [mon('Mew', 'Synchronize', ['Toxic Spikes', 'Rest']), wall()], [wall(['Soft-Boiled']), mon('Clefable', 'Magic Guard', ['Rest'])], [['move 1', 'move 1'], ['move 1', 'move 1'], ['move 2', 'switch 2'], ['move 2', 'move 1']], ['|switch|p2a: Clefable']);
for (const g of [4, 5]) game(g, 'Chatter from a Pokemon that is no Chatot', [mon('Smeargle', 'Own Tempo', ['Chatter'])], [wall()], times(6, ['move 1', 'move 1']), ['|Chatter|']);
for (const g of [4, 5, 6, 7]) game(g, 'Metronome item and Stomping Tantrum after moves that fail', [mon('Mew', 'Synchronize', ['Tackle', 'Splash'], { item: 'Metronome' })], [mon('Gengar', 'Levitate', ['Protect', 'Soft-Boiled']), wall()], [['move 1', 'move 1'], ['move 1', 'switch 2'], ['move 1', 'move 1'], ['move 1', 'move 1']], ['|Tackle|']);
// Shields.
for (const g of [5, 6, 7, 8]) game(g, 'Protect on the last turn of Outrage', [mon('Dragonite', 'Inner Focus', ['Outrage', 'Rest'])], [mon('Lugia', 'Pressure', ['Protect', 'Recover'], FAST)], [['move 1', 'move 2'], ['move 1', 'move 2'], ['move 1', 'move 1'], ['move 1', 'move 2'], ['move 1', 'move 1'], ['move 1', 'move 2']], [/\|Protect\|p2a[^\n]*\n\|-singleturn[^]*?\|Outrage\|/]);
for (const n of [1, 2]) game(8, `Max Guard on turn ${n + 1} of Outrage`, [mon('Dragonite', 'Inner Focus', ['Outrage', 'Rest'])], [mon('Lugia', 'Pressure', ['Protect', 'Aeroblast'], FAST)], [...times(n, ['move 1', 'move 2']), ['move 1', 'move 1 dynamax'], ['move 1', 'move 2'], ['move 1', 'move 2']], ['|Max Guard|', '|Outrage|']);
for (const [shield, user, ability] of [['Protect', 'Mew', 'Synchronize'], ['Spiky Shield', 'Chesnaught', 'Overgrow'], ["King's Shield", 'Aegislash', 'Stance Change'], ['Baneful Bunker', 'Toxapex', 'Regenerator'], ['Obstruct', 'Obstagoon', 'Guts'], ['Max Guard', 'Lugia', 'Pressure'], ['Harden', 'Shedinja', 'Wonder Guard']]) {
	for (const [a, b] of [[1, 2], [2, 1]]) game('8 doubles', `Dragon Darts at ${shield}, foe ${a}`, [mon('Dragapult', 'Clear Body', ['Dragon Darts', 'Rest']), wall()], a === 1 ? [mon(user, ability, [shield === 'Max Guard' ? 'Protect' : shield, 'Tackle'], FAST), wall()] : [wall(), mon(user, ability, [shield === 'Max Guard' ? 'Protect' : shield, 'Tackle'], FAST)],
		times(2, [`move 1 ${a}, move 1`, a === 1 ? `move 1${shield === 'Max Guard' ? ' dynamax' : ''}, move 1` : `move 1, move 1${shield === 'Max Guard' ? ' dynamax' : ''}`]).concat([[`move 1 ${b}, move 1`, 'move 1, move 1']]), ['|Dragon Darts|']);
}
for (const [shield, user, ability] of [['Baneful Bunker', 'Toxapex', 'Regenerator'], ['Spiky Shield', 'Chesnaught', 'Overgrow'], ["King's Shield", 'Aegislash', 'Stance Change']]) game(7, `a contact Z-Move into ${shield}`, [mon('Pikachu', 'Static', ['Volt Tackle', 'Rest'], { item: 'Pikanium Z' })], [mon(user, ability, [shield, 'Rest'], FAST), wall()], [['move 1 zmove', 'move 1'], ['move 2', 'move 1']], ['Catastropika']);
// Rollout into a Disguise counts a hit that does not make it stronger (data/moves.ts:15409).
for (const move of ['Rollout', 'Ice Ball']) game(7, `${move} into a Disguise, all five turns`, [mon('Shuckle', 'Sturdy', [move, 'Tackle'])], [mon('Mimikyu', 'Disguise', ['Rest', 'Splash'], { evs: { hp: 252, def: 252 } }), wall(), wall()], times(7, ['move 1', 'move 1']), [new RegExp(`(\\|${move}\\|[^]*?){6}`), 'ability: Disguise'], { seeds: 600 });
// Rare states of abilities and items.
for (const g of [5, 6, 7, 8]) {
	game(g, 'Moody with every stat at its top', [mon('Smeargle', 'Moody', ['Acupressure'], { item: 'Leftovers' })], [mon('Mew', 'Synchronize', ['Splash'])], times(60, ['move 1', 'move 1']), ['ability: Moody'].slice(1).concat('|-boost|'));
	game(g, 'Autotomize with Contrary at the bottom', [mon('Shuckle', 'Contrary', ['Autotomize'])], [wall()], times(5, ['move 1', 'move 1']), ['|-fail|']);
	game(g, 'Ally Switch in singles', [mon('Alakazam', 'Synchronize', ['Ally Switch']), wall()], [wall()], times(2, ['move 1', 'move 1']), ['|Ally Switch|', '|-fail|']);
	game(`${g} doubles`, 'Ally Switch beside a fainted ally', [mon('Alakazam', 'Synchronize', ['Ally Switch', 'Rest'], { ivs: { spe: 0 } }), mon('Electrode', 'Soundproof', ['Memento'], FAST)], [wall(), wall()], [['move 2, move 1 1', 'move 1, move 1'], ['move 1', 'move 1, move 1'], ['move 1', 'move 1, move 1']], ['|Ally Switch|', '|-fail|']);
	game(`${g} doubles`, 'the fire and rainbow of two Pledges run out', [mon('Mew', 'Synchronize', ['Fire Pledge', 'Rest']), mon('Celebi', 'Natural Cure', ['Water Pledge', 'Grass Pledge', 'Rest'])], [wall(), wall()], [['move 1 1, move 1 1', 'move 1, move 1'], ['move 1 1, move 2 1', 'move 1, move 1'], ...times(5, ['move 2, move 3', 'move 1, move 1'])], [/\|-sideend\|[^\n]*Water Pledge/, /\|-sideend\|[^\n]*Fire Pledge/]);
}
for (const g of [6, 7]) game(g, 'Telekinesis on a Gengar that Mega Evolves', [mon('Gengar', 'Levitate', ['Rest', 'Tackle'], { item: 'Gengarite' })], [mon('Mew', 'Synchronize', ['Telekinesis', 'Rest'])], [['move 1', 'move 1'], ['move 1 mega', 'move 2'], ['move 2', 'move 1']], ['|-mega|', '|Telekinesis|']);
for (const g of [7]) for (const n of [2, 3]) game(`${g} doubles`, `Trump Card by Instruct ${n}`, [mon('Persian', 'Limber', ['Trump Card', 'Rest'], FAST), mon('Oranguru', 'Telepathy', ['Instruct', 'Rest'])], [wall(), wall()], times(n + 1, ['move 1 1, move 1 -1', 'move 1, move 1']), ['|Trump Card|']);
game(7, 'Clangorous Soulblaze with Sheer Force', [mon('Kommo-o', 'Sheer Force', ['Clanging Scales', 'Rest'], { item: 'Kommonium Z' })], [wall()], [['move 1 zmove', 'move 1'], ['move 1', 'move 1']], ['Clangorous Soulblaze']);
game(7, 'a Z-Move of status with Aerilate', [mon('Snorlax', 'Aerilate', ['Tail Whip', 'Tackle'], { item: 'Normalium Z' })], [wall()], [['move 1 zmove', 'move 1'], ['move 2', 'move 1']], ['|-zpower|']);
for (const [ability, sp] of [['Defiant', 'Bisharp'], ['Competitive', 'Milotic']]) game(8, `${ability} on a Sticky Web that Court Change moved`, [mon('Cinderace', 'Blaze', ['Court Change', 'Rest']), mon(sp, ability, ['Rest'])], [mon('Galvantula', 'Unnerve', ['Sticky Web', 'Rest'], FAST), mon(sp, ability, ['Rest']), wall()], [['move 1', 'move 1'], ['move 2', 'switch 2'], ['switch 2', 'move 1']], ['Court Change Sticky Web counts']);
for (const ability of ['Mirror Armor']) game(8, `${ability} with Defense at the bottom`, [mon('Corviknight', ability, ['Shell Smash', 'Rest'])], [mon('Mew', 'Synchronize', ['Leer', 'Tickle', 'Rest'])], [...times(6, ['move 1', 'move 3']), ['move 2', 'move 1'], ['move 2', 'move 2']], ['|Leer|', 'Mirror Armor']);
game(8, 'Neutralizing Gas arrives on Slow Start', [mon('Regigigas', 'Slow Start', ['Tackle', 'Rest'])], [wall(), mon('Weezing-Galar', 'Neutralizing Gas', ['Rest']), wall()], [['move 1', 'move 1'], ['move 1', 'switch 2'], ['move 1', 'move 1'], ['move 1', 'switch 2'], ['move 1', 'move 1']], ['ability: Neutralizing Gas', 'ability: Slow Start']);
for (const [sp, ability] of [['Mimikyu', 'Disguise'], ['Aegislash', 'Stance Change'], ['Darmanitan-Galar', 'Zen Mode'], ['Snorlax', 'Gluttony']]) game('8 doubles', `Neutralizing Gas leaves ${ability}`, [mon(sp, ability, ['Tackle', 'Protect'], { item: 'Sitrus Berry' }), wall()], [mon('Weezing-Galar', 'Neutralizing Gas', ['Rest']), mon('Gyarados', 'Intimidate', ['Tackle']), wall()], [['move 1 1, move 1', 'move 1, move 1 1'], ['move 1 2, move 1', 'switch 3, move 1 1'], ['move 1 1, move 1', 'move 1, move 1 1']], ['|-end|p2a: Weezing|ability: Neutralizing Gas']);
game('8 doubles', 'two Eject Packs at one Intimidate', [mon('Snorlax', 'Immunity', ['Rest'], { item: 'Eject Pack' }), mon('Mew', 'Synchronize', ['Rest'], { item: 'Eject Pack' }), wall(), wall()], [wall(['Soft-Boiled']), wall(), mon('Gyarados', 'Intimidate', ['Tackle', 'Rest'])], [['move 1, move 1', 'switch 3, move 1'], ['move 1, move 1', 'move 1 1, move 1'], ['move 1, move 1', 'move 1 2, move 1']], ['Eject Pack']);
for (const [sp, ability] of [['Castform', 'Forecast'], ['Cherrim', 'Flower Gift']]) game(8, `${sp} brings a Utility Umbrella into Magic Room`, [wall(['Magic Room', 'Sunny Day', 'Rain Dance']), mon(sp, ability, ['Rest', 'Tackle'], { item: 'Utility Umbrella' })], [mon('Mew', 'Synchronize', ['Sunny Day', 'Rest', 'Magic Room'])], [['move 1', 'move 1'], ['switch 2', 'move 2'], ['move 2', 'move 3'], ['move 2', 'move 1'], ['move 2', 'move 3']], ['|switch|p1a: ' + sp, 'Magic Room']);
for (const d of ['', ' doubles']) for (const g of [6, 7]) game(`${g}${d}`, 'Eject Button in Magic Room and under Embargo', [mon('Snorlax', 'Immunity', ['Rest'], { item: 'Eject Button' }), wall(), wall()], [mon('Mew', 'Synchronize', ['Embargo', 'Tackle', 'Magic Room'], FAST), wall()], d ? [['move 1, move 1', 'move 1 1, move 1'], ['move 1, move 1', 'move 2 1, move 1']] : [['move 1', 'move 1'], ['move 1', 'move 2']], ['|Embargo|', '|Tackle|']);

module.exports = cases;
