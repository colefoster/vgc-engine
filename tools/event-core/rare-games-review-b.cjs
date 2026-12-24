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

module.exports = cases;
