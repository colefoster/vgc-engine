// Fixed games for `gate-rare.cjs scripts review-b`: rare branches of the moves from A to L in gens 3 to 8, found while reviewing them.
// The first pair of a game with Team Preview answers it. Teams may be illegal: the battle does not check them.
'use strict';
const FORMAT = {
	'3s': 'gen3draft@@@!Standard Draft,Standard AG,+Assist', '4s': 'gen4anythinggoes', '5s': 'gen5ubers@@@!Standard,!Sleep Clause Mod,Standard AG',
	'6s': 'gen6anythinggoes', '7s': 'gen7anythinggoes', '8s': 'gen8anythinggoes',
	'3d': 'gen3doublesou@@@!Sleep Clause Mod,!Species Clause,!Nickname Clause,!OHKO Clause,!Evasion Items Clause,!Evasion Moves Clause,+Uber,+Quick Claw,+Soul Dew,+Explosion,+Self-Destruct,+Swagger',
	'4d': 'gen4vgc2010@@@!Flat Rules,Standard AG,+Soul Dew', '5d': 'gen5vgc2013@@@!Flat Rules,Standard AG,+Chatot,+Dark Void,+Sky Drop,+Soul Dew',
	'6d': 'gen6battlespotdoubles@@@!Flat Rules,!Min Source Gen,Standard AG,+Soul Dew', '7d': 'gen7battlespotdoubles@@@!Flat Rules,!Min Source Gen,Standard AG,+Battle Bond',
	'8d': 'gen8doublesubers@@@!Species Clause,!Nickname Clause,!OHKO Clause,!Evasion Moves Clause',
};
const mon = (species, ability, moves, item = '', o = {}) => ({
	name: species, species, item, ability, moves: moves.split(',').map(s => s.trim()), nature: 'Hardy', level: 100, gender: 'M',
	evs: { hp: 0, atk: 0, def: 0, spa: 0, spd: 0, spe: 0, ...o.evs }, ivs: { hp: 31, atk: 31, def: 31, spa: 31, spd: 31, spe: 31, ...o.ivs }, ...o.set,
});
const cases = [];
const game = (row, name, p1, p2, turns, want, o = {}) => cases.push({
	name: `${row} ${name}`, format: FORMAT[row], teams: [p1, p2], turns: +row[0] > 4 ? [['default', 'default'], ...turns] : turns, want, illegal: true, seeds: 400, ...o,
});
const each = (rows, f) => rows.split(' ').forEach(f);
const times = (n, pair) => Array(n).fill(pair);
const slow = { ivs: { spe: 0 } }, fast = { evs: { spe: 252 } };

// Two bugs of the core.
each('4s 5s 6s 7s', r => game(r, 'Gastro Acid passed to Multitype', [mon('Smeargle', 'Own Tempo', 'Baton Pass,Splash,Aqua Ring'), mon('Arceus', 'Multitype', 'Splash')],
	[mon('Mew', 'Synchronize', 'Gastro Acid,Splash', '', fast)], [['move aquaring', 'move gastroacid'], ['move batonpass', 'move splash'], ['move splash', 'move gastroacid'], ['move splash', 'move splash']], ['|-endability|p1a: Smeargle', '|p1a: Arceus']));
each('5d 6d 7d 8d', r => game(r, 'Heal Block stops a called move', [mon('Smeargle', 'Own Tempo', 'Copycat,Splash', '', slow), mon('Snorlax', 'Immunity', 'Splash,Heal Block', '', slow)],
	[mon('Mew', 'Synchronize', 'Heal Block,Splash', '', fast), mon('Blissey', 'Natural Cure', 'Soft-Boiled,Splash', '', fast)],
	[['move splash, move splash', 'move healblock, move softboiled'], ['move copycat, move healblock', 'move splash, move softboiled'], ['move copycat, move healblock', 'move splash, move softboiled'], ...times(2, ['move copycat, move splash', 'move splash, move softboiled'])],
	[/Copycat\|p1a[^\n]*\n\|cant\|p1a: Smeargle\|move: Heal Block\|Soft-Boiled/, '|Heal Block|']));
each('5d 6d', r => game(r, 'Gravity stops a called move', [mon('Smeargle', 'Own Tempo', 'Assist,Gravity', '', slow), mon('Mew', 'Synchronize', 'Fly,Splash', '', slow)],
	[mon('Chansey', 'Natural Cure', 'Metronome,Tackle'), mon('Snorlax', 'Immunity', 'Swift,Splash')],
	[['move gravity, move splash', 'move tackle 1, move swift'], ...times(4, ['move assist, move splash', 'move tackle 1, move swift'])], ['|cant|p1a: Smeargle|move: Gravity|']));

// Branches read as right, and delicate.
const pads = 'Protective Pads';
each('6s 7s 8s', r => game(r, "a rampage's last turn into King's Shield", [mon('Dragonite', 'Inner Focus', 'Outrage,Splash')], [mon('Aegislash', 'Stance Change', "King's Shield,Splash", '', { evs: { hp: 252, def: 252 } }), mon('Steelix', 'Sturdy', 'Splash')],
	[['move outrage', 'switch 2'], ['move outrage', 'move splash'], ['move outrage', 'switch 2'], ['move splash', 'move kingsshield']], []));
each('7s 8s', r => {
	game(r, 'a rampage into Baneful Bunker', [mon('Snorlax', 'Own Tempo', 'Outrage,Splash')], [mon('Toxapex', 'Merciless', 'Baneful Bunker,Splash', '', { evs: { hp: 252, def: 252 } })],
		[['move outrage', 'move splash'], ['move outrage', 'move banefulbunker'], ['move 1', 'move splash'], ['move 1', 'move splash']], ['|-activate|p2a: Toxapex|move: Protect', '|-status|p1a: Snorlax|psn']);
	game(r, 'Protective Pads into Baneful Bunker', [mon('Snorlax', 'Immunity', 'Tackle', pads)], [mon('Toxapex', 'Merciless', 'Baneful Bunker,Splash')], times(3, ['move 1', 'move banefulbunker']), ['|-activate|p2a: Toxapex|move: Protect']);
});
each('8d', r => {
	const gmax = o => ({ set: { gigantamax: true, dynamaxLevel: 10 }, ...o });
	game(r, 'G-Max Chi Strike four times', [mon('Machamp', 'Guts', 'Close Combat,Splash', '', gmax(fast)), mon('Blissey', 'Natural Cure', 'Copycat,Soft-Boiled,Psych Up')],
		[mon('Steelix', 'Sturdy', 'Splash,Protect', '', { evs: { hp: 252, def: 252 } }), mon('Aggron', 'Sturdy', 'Splash,Protect'), mon('Chansey', 'Natural Cure', 'Splash,Tackle', 'Eviolite'), mon('Snorlax', 'Immunity', 'Tackle,Splash')],
		[['move closecombat 1 dynamax, move softboiled', 'move splash, move splash'], ...times(2, ['move 1 1, move softboiled', 'move splash, move splash']), ...times(2, ['move closecombat 1, move psychup -1', 'move splash, move splash'])],
		[/(G-Max Chi Strike[^]*){6}/]);
	game(r, 'G-Max Foam Burst', [mon('Kingler', 'Shell Armor', 'Surf,Splash', '', gmax(fast)), mon('Blissey', 'Natural Cure', 'Splash')], [mon('Snorlax', 'Contrary', 'Splash'), mon('Chansey', 'Clear Body', 'Splash')],
		[['move surf 1 dynamax, move splash', 'move splash, move splash'], ['move 1 2, move splash', 'move splash, move splash']], ['G-Max Foam Burst', '|-boost|p2a: Snorlax|spe|2', 'ability: Clear Body']);
	game(r, 'G-Max Snooze on a Substitute', [mon('Grimmsnarl', 'Frisk', 'Dark Pulse,Splash', '', gmax()), mon('Mew', 'Synchronize', 'Will-O-Wisp,Splash')],
		[mon('Blissey', 'Natural Cure', 'Substitute,Splash', '', { evs: { hp: 252, spd: 252, spe: 252 } }), mon('Chansey', 'Natural Cure', 'Substitute,Splash', 'Eviolite', { evs: { hp: 252, spd: 252, spe: 252 } })],
		[['move splash, move willowisp 1', 'move splash, move splash'], ['move darkpulse 1 dynamax, move splash', 'move substitute, move substitute'], ['move 1 2, move splash', 'move splash, move splash'], ['move 1 1, move splash', 'move splash, move splash']], ['G-Max Snooze', '|p2b: Chansey|move: Yawn'], { seeds: 2000 });
});
each('3s 4s 5s 6s 7s 8s', r => {
	game(r, 'High Jump Kick at Shedinja', [mon('Hitmonlee', 'Limber', 'High Jump Kick,Foresight,Splash')], [mon('Shedinja', 'Wonder Guard', 'Protect,Splash')],
		[['move highjumpkick', 'move splash'], ['move foresight', 'move splash'], ['move highjumpkick', 'move protect'], ['move highjumpkick', 'move splash']], ['|High Jump Kick|p2a: Shedinja']);
	game(r, 'Ice Ball called in sleep, then Struggle', [mon('Smeargle', 'Own Tempo', 'Sleep Talk,Ice Ball', '', { evs: { hp: 252 } })], [mon('Snorlax', 'Thick Fat', 'Spore,Splash,Disable', '', fast)],
		[['move iceball', 'move spore'], ...times(3, ['move sleeptalk', 'move splash']), ...times(6, ['move iceball', 'move splash']), ...times(3, ['move iceball', 'move disable'])], [/Ice Ball\|p2a: Snorlax\|\[from\] [^]*Ice Ball\|p2a[^]*Ice Ball\|p2a/]);
});
each('4s 5s 6s 7s 8s', r => game(r, 'Metal Burst at someone who left', [mon('Aggron', 'Sturdy', 'Metal Burst,Splash', '', { evs: { hp: 252, def: 252 } })], [mon('Jirachi', 'Serene Grace', 'Doom Desire,U-turn,Splash', '', fast), mon('Snorlax', 'Immunity', 'Tackle,Splash', '', slow)],
	[['move splash', 'move doomdesire'], ['move splash', 'switch 2'], ['move splash', 'move splash'], ['move metalburst', 'move splash'], ['move splash', 'switch 2'], ['move metalburst', 'move uturn'], ['move metalburst', 'move tackle']], [/Doom Desire[^]*Metal Burst/]));
each('8s 8d', r => {
	const two = r === '8d', turn = (a, b) => (two ? [`${a}, move splash`, `${b}, move splash`] : [a, b]);
	const foe = mon('Snorlax', 'Immunity', 'Tackle,Splash', '', { evs: { hp: 252 } }), ally = mon('Blissey', 'Natural Cure', 'Splash');
	game(r, 'Endeavor at a Dynamaxed Pokemon', [mon('Smeargle', 'Own Tempo', 'Endeavor,Splash', '', { evs: { hp: 252, def: 252 } }), ally], [foe, ally],
		[turn('move splash', `move tackle${two ? ' 1' : ''} dynamax`), turn(`move endeavor${two ? ' 1' : ''}`, two ? 'move 1 1' : 'move 1'), turn(`move endeavor${two ? ' 1' : ''}`, two ? 'move 1 1' : 'move 1'), turn(`move endeavor${two ? ' 1' : ''}`, 'move splash')], ['|Endeavor|p2a: Snorlax']);
});
each('7d 8d', r => {
	for (const [move, foe] of [['Counter', 'Tackle'], ['Mirror Coat', 'Swift']]) {
		game(r, `Instruct with ${move}`, [mon('Wobbuffet', 'Telepathy', `${move},Splash`, '', { evs: { hp: 252 } }), mon('Oranguru', 'Telepathy', 'Instruct,Splash', '', slow)], [mon('Snorlax', 'Immunity', `${foe},Splash`, '', { evs: { hp: 252 } }), mon('Blissey', 'Natural Cure', 'Splash,Tackle')],
			times(3, [`move 1, move instruct -1`, `move 1${foe === 'Tackle' ? ' 1' : ''}, move splash`]), ['move: Instruct']);
	}
});
each('5d 6d 7d 8d', r => game(r, 'Leech Seed and Counter after Ally Switch', [mon('Mew', 'Synchronize', 'Ally Switch,Leech Seed,Splash', '', fast), mon('Wobbuffet', 'Telepathy', 'Counter,Splash')], [mon('Snorlax', 'Immunity', 'Tackle,Splash', '', { evs: { hp: 252 } }), mon('Blissey', 'Natural Cure', 'Splash,Ally Switch')],
	[['move leechseed 1, move splash', 'move splash, move splash'], ['move allyswitch, move counter', 'move tackle 2, move splash'], ['move counter, move allyswitch', 'move tackle 1, move allyswitch'], ['move splash, move splash', 'move splash, move splash']], ['|swap|', '[from] Leech Seed']));

each('7s 8s', r => {
	for (const move of ['Ice Ball', 'Rollout']) {
		game(r, `${move} into Disguise`, [mon('Miltank', 'Scrappy', `${move},Splash`, '', { ivs: { atk: 0 } })], [mon('Mimikyu', 'Disguise', 'Splash,Recover', '', { evs: { hp: 252, def: 252, spe: 252 } }), mon('Steelix', 'Sturdy', 'Splash')],
			[['move 1', 'move recover'], ['move 1', 'move recover'], ['move 1', 'switch 2'], ...times(5, ['move 1', 'move splash'])], [new RegExp(`(\\|${move}\\|p2a[^]*){6}`), '|-activate|p2a: Mimikyu|ability: Disguise']);
	}
});

each('7s 8s', r => game(r, 'Bide into Innards Out', [mon('Chansey', 'Natural Cure', 'Bide,Splash', '', { evs: { hp: 252 } })], [mon('Pyukumuku', 'Innards Out', 'Tackle,Splash', '', { ivs: { hp: 0 }, set: { level: 50 } }), mon('Snorlax', 'Immunity', 'Splash')],
	times(4, ['move bide', 'move tackle']), ['[from] ability: Innards Out']));

module.exports = cases;
