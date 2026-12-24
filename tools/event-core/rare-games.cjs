// Fixed games for `gate-rare.cjs scripts`: two teams and a list of choices, one pair a turn. The recorder tries seeds until every
// `want` is in Showdown's output, so a case that stops reaching its branch is an error, not a silent pass.
'use strict';
const LITTLE = { hp: 4, atk: 0, def: 0, spa: 0, spd: 0, spe: 0 };
const BULK = { hp: 252, atk: 0, def: 252, spa: 0, spd: 4, spe: 0 };
const FULL = { hp: 252, atk: 252, def: 252, spa: 252, spd: 252, spe: 252 };
const mon = (species, moves, o = {}) => ({
	name: species, species, item: o.item || '', ability: o.ability || 'No Ability', moves, evs: o.evs || FULL, level: o.level || 100, gender: '',
	ivs: { hp: 30, atk: 30, def: 30, spa: 30, spd: 30, spe: 30, ...o.ivs },
});
const FORMAT = {
	1: 'gen1ubers@@@!Standard,Standard AG', 2: 'gen2ubers@@@!Standard,Standard AG', 3: 'gen3draft@@@!Standard Draft,Standard AG,+Assist', 4: 'gen4anythinggoes',
	5: 'gen5ubers@@@!Standard,!Sleep Clause Mod,Standard AG', 6: 'gen6anythinggoes', 7: 'gen7anythinggoes', 8: 'gen8anythinggoes',
};
const cases = [];
const game = (gen, name, p1, p2, turns, want, o = {}) => cases.push({ name: `gen${gen} ${name}`, format: FORMAT[gen], teams: [p1, p2], turns, want, ...o });
const times = (n, pair) => Array(n).fill(pair);

// Names of a copied move slot (sim/pokemon.ts:1331).
game(2, 'Disable on a copied Hidden Power', [mon('Ditto', ['Transform'], { item: 'Leftovers' })], [mon('Alakazam', ['Disable', 'Hidden Power', 'Recover'])],
	[['move 1', 'move recover'], ['move hiddenpower', 'move recover'], ...times(8, ['move hiddenpower', 'move disable'])], ['|Disable|Hidden Power Dark']);
game(2, 'Mystery Berry on a copied Hidden Power', [mon('Ditto', ['Transform'], { item: 'Mystery Berry' })], [mon('Blissey', ['Hidden Power', 'Soft-Boiled'])],
	[['move 1', 'move softboiled'], ...times(7, ['move hiddenpower', 'move softboiled'])], ['item: Mystery Berry|Hidden Power Dark']);

// How battles end (sim/battle.ts:1842).
game(1, 'endless, two Gengar out of PP', [mon('Gengar', ['Rest'])], [mon('Gengar', ['Rest'])], times(24, ['move 1', 'move 1']), ['This battle cannot progress']);
game(1, 'endless, two Ditto', [mon('Ditto', ['Transform'])], [mon('Ditto', ['Transform'])], times(3, ['move 1', 'move 1']), ['This battle cannot progress']);
game(1, 'turn limit', [mon('Tauros', ['Body Slam']), mon('Chansey', ['Soft-Boiled'])], [mon('Snorlax', ['Rest']), mon('Starmie', ['Recover'])],
	times(1003, ['switch 2', 'switch 2']), ['You have hit the turn limit!']);
game(2, 'turn limit', [mon('Snorlax', ['Rest'], { item: 'Leftovers' }), mon('Blissey', ['Soft-Boiled'])], [mon('Skarmory', ['Rest']), mon('Starmie', ['Recover'])],
	times(1003, ['switch 2', 'switch 2']), ['You have hit the turn limit!']);
game(1, 'Explosion takes both last Pokemon', [mon('Electrode', ['Explosion'])], [mon('Alakazam', ['Recover'], { evs: LITTLE })],
	times(3, ['move 1', 'move 1']), [/\|faint\|[^]*\|faint\|/, /\|(win|tie)/]);
game(2, 'Explosion takes both last Pokemon', [mon('Electrode', ['Explosion'])], [mon('Alakazam', ['Recover'])], times(3, ['move 1', 'move 1']), [/\|faint\|[^]*\|faint\|/, /\|(win|tie)/]);
game(2, 'Perish Song takes both last Pokemon', [mon('Misdreavus', ['Perish Song'])], [mon('Snorlax', ['Rest'])], times(6, ['move 1', 'move 1']), ['perish0', /\|(win|tie)/]);
game(2, 'Destiny Bond takes both last Pokemon', [mon('Misdreavus', ['Destiny Bond', 'Psywave'])], [mon('Houndoom', ['Crunch', 'Rest'])],
	times(8, ['move 1', 'move 1']), ['move: Destiny Bond', /\|(win|tie)/]);

// Gen 1's Counter reads what each game has seen (data/mods/gen1/moves.ts, counter.damageCallback).
const sleeper = [mon('Chansey', ['Counter', 'Rest']), mon('Tauros', ['Body Slam'])];
game(1, 'Counter against a sleeper whose first move is Counter', [mon('Snorlax', ['Body Slam', 'Reflect', 'Counter'])], sleeper,
	[['move bodyslam', 'move rest'], ['move reflect', 'move rest'], ['move reflect', 'switch 2'], ['move reflect', 'move bodyslam'], ['move reflect', 'switch 2'],
		['move counter', 'move 1'], ['move counter', 'move 1']], ['if Counter is used against a target that switched in and spent the turn sleeping']);
const slow = [mon('Slowbro', ['Thunder Wave', 'Body Slam', 'Counter'])];
game(1, 'Counter, a counterable move never announced', slow, [mon('Snorlax', ['Reflect', 'Body Slam'])],
	[['move thunderwave', 'move reflect'], ['move bodyslam', 'move reflect'], ['move counter', 'move bodyslam']],
	['Counter uses the last announced move', /Counter\|p2a[^]*\|-fail\|p1a/]);
game(1, 'Counter, a move without power never announced', slow, [mon('Snorlax', ['Reflect', 'Body Slam'])],
	[['move thunderwave', 'move bodyslam'], ['move bodyslam', 'move bodyslam'], ['move counter', 'move reflect']],
	['Counter uses the last announced move', /Counter\|p2a[^]*?\|-damage\|p2a/]);
game(1, 'Counter, selected Counter and then a sleeper', [mon('Snorlax', ['Body Slam', 'Reflect', 'Counter'])],
	[mon('Chansey', ['Body Slam', 'Rest']), mon('Machamp', ['Counter', 'Body Slam'])],
	[['move bodyslam', 'move bodyslam'], ['move bodyslam', 'move rest'], ['move reflect', 'switch 2'], ['move bodyslam', 'move counter'], ['move bodyslam', 'switch 2'], ['move counter', 'move 1'], ['move counter', 'move 1']],
	[/Machamp\|Counter/, /Snorlax\|Counter\|p2a: Chansey[^]*?\|-damage\|p2a: Chansey/]);
game(1, 'Counter against Counter', [mon('Snorlax', ['Body Slam', 'Counter'])], [mon('Chansey', ['Counter', 'Body Slam'])],
	[['move bodyslam', 'move counter'], ['move counter', 'move counter'], ['move counter', 'move bodyslam']], [/Counter\|p2a[^\n]*\n[^]*\|-fail\|p1a/]);

// Gen 1's moves that no one chose (data/mods/gen1/scripts.ts, runMove).
game(1, 'thawed before any move was chosen', [mon('Articuno', ['Ice Beam']), mon('Moltres', ['Fire Blast', 'Agility'])], [mon('Slowbro', ['Rest']), mon('Snorlax', ['Body Slam', 'Rest'])],
	[['move icebeam', 'switch 2'], ['switch 2', 'switch 2'], ['move agility', 'switch 2'], ['move fireblast', 'move 1'], ['move fireblast', 'move 1']],
	['thawed from freeze and no move has been selected yet', /Fissure\|p1a[^\n]*\n(\|(split|-crit|-superE|-resisted)[^\n]*\n)*[^\n]*\|-damage\|p1a/]);
game(1, 'trapped, then a sleeper comes in', [mon('Dragonite', ['Wrap', 'Body Slam'])], [mon('Snorlax', ['Rest', 'Body Slam']), mon('Chansey', ['Body Slam', 'Rest'])],
	[['move bodyslam', 'move rest'], ['move wrap', 'switch 2'], ...times(2, ['move wrap', 'move 1']), ['move wrap', 'switch 2'], ...times(3, ['move bodyslam', 'move 1'])],
	['switches to a Pok\u00e9mon that is asleep'], { seeds: 1500 });
game(1, 'Haze wakes a Thrash user', [mon('Nidoking', ['Thrash', 'Body Slam'])], [mon('Vileplume', ['Sleep Powder', 'Rest']), mon('Golbat', ['Haze', 'Wing Attack'])],
	[['move thrash', 'move sleeppowder'], ['move thrash', 'switch 2'], ...times(3, ['move thrash', 'move haze'])], ['will become soft-locked'], { seeds: 1500 });
game(1, 'Haze wakes a Bide user', [mon('Chansey', ['Bide', 'Rest'])], [mon('Vileplume', ['Sleep Powder', 'Rest']), mon('Golbat', ['Haze', 'Wing Attack'])],
	[['move bide', 'move sleeppowder'], ['move bide', 'switch 2'], ['move bide', 'move haze'], ['move bide', 'move haze'], ['move bide', 'move haze']], ['the move execution will never resolve'], { seeds: 1500 });
game(1, 'a trapping move with no PP left', [mon('Moltres', ['Fire Spin'])], [mon('Slowbro', ['Rest', 'Reflect']), mon('Chansey', ['Soft-Boiled', 'Reflect'])],
	Array.from({ length: 150 }, (_, i) => ['move 1', i % 3 ? 'move 1' : `switch ${2}`]), ['the move will underflow to have 63 PP'], { seeds: 1500 });

// Gen 1's recovery moves fail 255 HP below the maximum (three Seismic Tosses of level 85).
for (const [who, move, spare] of [['Alakazam', 'Recover', 'Reflect'], ['Snorlax', 'Rest', 'Reflect'], ['Chansey', 'Soft-Boiled', 'Reflect']]) {
	game(1, `${move} at 255 HP below the maximum`, [mon('Machamp', ['Seismic Toss', 'Focus Energy'], { level: 85 })], [mon(who, [move, spare])],
		[...times(3, ['move seismictoss', 'move reflect']), ['move focusenergy', 'move 1'], ['move seismictoss', 'move 1']], ['is divisible by 256, unless']);
}

// Stats at their limits (gen 1 boostBy, getDamage).
game(1, 'a defense of 1024 and more', [mon('Mewtwo', ['Barrier', 'Reflect', 'Rest'], { ivs: { def: 8, hp: 22 } })], [mon('Tauros', ['Body Slam', 'Tackle'])],
	[['move barrier', 'move bodyslam'], ['move reflect', 'move bodyslam'], ['move rest', 'move bodyslam'], ['move rest', 'move bodyslam']],
	['avoids division by zero', 'will roll over']);
game(1, 'a stat at 999', [mon('Mewtwo', ['Amnesia', 'Rest'])], [mon('Vaporeon', ['Growl', 'Acid Armor', 'Sand Attack'])], [...times(4, ['move amnesia', 'move acidarmor']), ...times(3, ['move rest', 'move sandattack'])],
	['boosting a stat at 999 will apply a -1 drop']);
game(1, 'a stat at 1', [mon('Persian', ['Growl', 'Screech'])], [mon('Magikarp', ['Splash'], { level: 5, evs: LITTLE, ivs: { hp: 0, atk: 0, def: 0, spa: 0, spd: 0, spe: 0 } })],
	times(8, ['move 1', 'move 1']), ['dropping a stat at 1 will apply a +1 boost']);
game(1, 'Psywave at level 1', [mon('Mewtwo', ['Psywave'], { level: 1 })], [mon('Chansey', ['Soft-Boiled'])], times(3, ['move 1', 'move 1']), ['uses Psywave, the game softlocks'], { illegal: true });

// Rage builds from moves that miss or fail.
game(1, 'Disable and Explosion against Rage', [mon('Electrode', ['Tackle', 'Explosion']), mon('Alakazam', ['Disable', 'Recover'])], [mon('Tauros', ['Rage'])],
	[['switch 2', 'move 1'], ...times(3, ['move disable', 'move 1']), ['switch 2', 'move 1'], ['move explosion', 'move 1']], ['using Disable causes the target to build Rage', 'using Explosion causes the target to build Rage'], { seeds: 1500 });

// Spite rolls more PP than is left (gen 2: the roll is printed, not what was taken).
game(2, 'Spite with less PP left than it rolls', [mon('Gengar', ['Spite'])], [mon('Umbreon', ['Moonlight'])], times(6, ['move 1', 'move 1']), ['move: Spite|moonlight', /\|move\|p2a: Umbreon\|Struggle/]);
// 255/256 and 100% effects, and drops from the first turn on (gen 2 moveHit, tryMoveHit).
game(2, 'a certain effect that fails once in 256', [mon('Dragonite', ['Icy Wind', 'Rest'])], [mon('Blissey', ['Soft-Boiled'])],
	times(24, ['move 1', 'move 1']), ['will not trigger in 1/256 uses'], { seeds: 3000 });
game(2, 'a one-hit move against a higher level', [mon('Rhydon', ['Horn Drill'], { level: 60 })], [mon('Snorlax', ['Rest'], { level: 61 })], times(3, ['move 1', 'move 1']), ['|-immune|p2a: Snorlax|[ohko]']);
game(2, 'Beat Up with a paralyzed Pokemon left out', ['Houndoom', 'Murkrow', 'Sneasel', 'Umbreon', 'Tyranitar'].map((s, i) => mon(s, i ? ['Rest', 'Protect'] : ['Beat Up', 'Pursuit'], { level: 100 - 7 * i })),
	[mon('Blissey', ['Thunder Wave', 'Soft-Boiled'])], [['switch 2', 'move thunderwave'], ['switch 2', 'move softboiled'], ...times(4, ['move beatup', 'move softboiled'])], ['move: Beat Up', '|-status|p1a: Murkrow|par']);
game(2, 'Berserk Gene and Belly Drum at the cap', [mon('Snorlax', ['Belly Drum', 'Rest', 'Body Slam'], { item: 'Berserk Gene' })], [mon('Skarmory', ['Rest'])],
	[['move bellydrum', 'move 1'], ['move bellydrum', 'move 1'], ['move bellydrum', 'move 1'], ['move bodyslam', 'move 1']], ['item: Berserk Gene', '|confusion']);
game(2, 'Belly Drum with too little HP', [mon('Snorlax', ['Belly Drum', 'Amnesia'])], [mon('Zapdos', ['Drill Peck'])], [...times(3, ['move amnesia', 'move 1']), ...times(3, ['move bellydrum', 'move 1'])],
	['Belly Drum boosts by 2 when it fails']);
game(2, 'Reflect rolls a defense over', [mon('Steelix', ['Curse', 'Rest', 'Roar']), mon('Mew', ['Reflect', 'Soft-Boiled'])].reverse(), [mon('Snorlax', ['Body Slam', 'Rest'])],
	[['move reflect', 'move 2'], ['switch 2', 'move 2'], ['move curse', 'move 1'], ['move curse', 'move 1'], ['move curse', 'move 1'], ['move rest', 'move 1']], ['a stat will roll over to a small number']);
game(2, 'Pursuit on a switch, and Encore into Pursuit', [mon('Houndoom', ['Pursuit', 'Rest'])], [mon('Clefable', ['Encore', 'Body Slam']), mon('Snorlax', ['Rest'])],
	[['move pursuit', 'move encore'], ['move pursuit', 'switch 2'], ['move pursuit', 'switch 2'], ['move pursuit', 'move 1'], ['move pursuit', 'switch 2']], ['move: Pursuit', '|Encore'], { seeds: 1500 });
game(2, 'Heal Bell and Baton Pass keep the Toxic counter', [mon('Celebi', ['Heal Bell', 'Baton Pass']), mon('Blissey', ['Soft-Boiled'])], [mon('Weezing', ['Toxic', 'Poison Gas'])],
	[['move healbell', 'move toxic'], ['move healbell', 'move toxic'], ['move healbell', 'move poisongas'], ['move healbell', 'move toxic'], ['move healbell', 'move poisongas'], ['move batonpass', 'move poisongas'], ...times(4, ['move softboiled', 'move poisongas'])],
	["Toxic's counter is retained through Baton Pass", /Blissey\|[^\n]*psn/], { seeds: 1500 });
game(2, 'Mind Reader through Dig and Fly', [mon('Poliwrath', ['Mind Reader', 'Earthquake', 'Body Slam'])], [mon('Charizard', ['Fly', 'Rest']), mon('Sandslash', ['Dig', 'Rest'])],
	[['move mindreader', 'move 1'], ['move earthquake', 'move 1'], ['move mindreader', 'move 1'], ['move bodyslam', 'move 1'], ['move mindreader', 'switch 2'], ['move mindreader', 'move 1'], ['move bodyslam', 'move 1'], ['move earthquake', 'move 1']],
	['move: Mind Reader', '|Fly', '|Dig']);

// Boosts that pass 6 and stop (gen 1 boostBy), with the stat below and at its limit.
game(1, 'boosts past 6', [mon('Scyther', ['Swords Dance', 'Agility'], { level: 60 })], [mon('Clefable', ['Growl', 'Splash'].slice(0, 1))], [['move swordsdance', 'move growl'], ...times(5, ['move swordsdance', 'move growl'])], [/(-boost\|p1a: Scyther\|atk\|2[^]*){4}/]);
game(1, 'drops past -6', [mon('Omastar', ['Withdraw', 'Rest'])], [mon('Persian', ['Screech', 'Growl'])], [['move withdraw', 'move growl'], ...times(7, ['move rest', 'move screech'])], [/(-unboost\|p1a: Omastar\|def\|2[^]*){4}/]);
game(1, 'a boost past 6 at 999', [mon('Tauros', ['Leer', 'Body Slam']), mon('Kingler', ['Swords Dance', 'Rest'])].reverse(), [mon('Clefable', ['Growl'])], [['move swordsdance', 'move growl'], ...times(6, ['move swordsdance', 'move growl'])], ['boosting a stat at 999 will apply a -1 drop']);
game(1, 'a drop past -6 at 1', [mon('Persian', ['Screech', 'Growl']), mon('Rattata', ['Tail Whip'])].reverse(), [mon('Chansey', ['Growl'], { level: 9, evs: LITTLE, ivs: { hp: 0, atk: 0, def: 0, spa: 0, spd: 0, spe: 0 } })],
	[['move tailwhip', 'move 1'], ['switch 2', 'move 1'], ...times(6, ['move screech', 'move 1'])], ['dropping a stat at 1 will apply a +1 boost'], { illegal: true });
game(1, "Toxic's counter after Rest", [mon('Weezing', ['Toxic', 'Smog', 'Haze']), mon('Snorlax', ['Rest'])], [mon('Snorlax', ['Rest', 'Amnesia'])],
	[['move toxic', 'move amnesia'], ['move toxic', 'move amnesia'], ['move toxic', 'move rest'], ...times(3, ['move toxic', 'move amnesia']), ...times(8, ['move smog', 'move amnesia'])], ["Toxic's counter is retained after Rest"]);

game(2, 'boosts past 6', [mon('Scyther', ['Swords Dance', 'Agility'], { level: 60 })], [mon('Clefable', ['Growl', 'Metronome', 'Moonlight'])], [['move swordsdance', 'move growl'], ...times(5, ['move swordsdance', 'move moonlight'])], [/(-boost\|p1a: Scyther\|atk\|2[^]*){3}-boost\|p1a: Scyther\|atk\|1/]);
game(2, 'drops past -6', [mon('Omastar', ['Withdraw', 'Rest'])], [mon('Persian', ['Screech', 'Growl'])], [['move withdraw', 'move growl'], ...times(7, ['move rest', 'move screech'])], [/(-unboost\|p1a: Omastar\|def\|2[^]*){3}-unboost\|p1a: Omastar\|def\|1/]);
game(2, 'Flame Wheel thaws its user', [mon('Quilava', ['Flame Wheel'])], [mon('Lapras', ['Ice Beam', 'Rest'])], [['move 1', 'move icebeam'], ...times(6, ['move 1', 'move rest'])], [/-status\|p1a: Quilava\|frz[^]*-curestatus\|p1a: Quilava\|frz/], { seeds: 3000 });
game(2, 'Sleep Talk with nothing to call', [mon('Exeggutor', ['Sleep Talk', 'Solar Beam'])], [mon('Parasect', ['Spore', 'Growth'])], [['move solarbeam', 'move spore'], ...times(4, ['move sleeptalk', 'move spore'])], [/move\|p1a: Exeggutor\|Sleep Talk[^\n]*\n(\|[^\n]*\n)?\|-fail/]);
game(2, 'Conversion 2 after a typeless Curse', [mon('Porygon2', ['Conversion 2', 'Recover'])], [mon('Snorlax', ['Curse', 'Body Slam'])], [['move conversion2', 'move curse'], ['move conversion2', 'move curse'], ['move conversion2', 'move bodyslam'], ['move conversion2', 'move bodyslam']], [/Conversion 2\|p2a[^\n]*\n[^]*-fail/, 'typechange']);
game(2, 'a drop on a locked-on target in the air', [mon('Poliwrath', ['Mind Reader', 'Leer'])].map(m => ({ ...m, name: 'Smeargle', species: 'Smeargle', moves: ['Mind Reader', 'Leer', 'Rest'] })), [mon('Dragonite', ['Agility', 'Rest'])].map(m => ({ ...m, name: 'Charizard', species: 'Charizard', moves: ['Fly', 'Rest'] })),
	[['move mindreader', 'move rest'], ['move leer', 'move fly'], ['move mindreader', 'move fly'], ['move mindreader', 'move fly'], ['move leer', 'move fly'], ['move leer', 'move fly'], ['move leer', 'move fly']], [/Leer\|p2a: Charizard\n\|-fail\|p2a/]);
game(2, 'Pursuit at the same speed', [mon('Houndoom', ['Pursuit', 'Rest'])], [mon('Houndoom', ['Pursuit', 'Rest']), mon('Blissey', ['Soft-Boiled'])], [['move pursuit', 'switch 2'], ['move pursuit', 'switch 2'], ['move pursuit', 'switch 2']], ['move: Pursuit']);

game(1, 'Haze changes the move Counter looks at', [mon('Tauros', ['Body Slam']), mon('Chansey', ['Counter', 'Soft-Boiled']), mon('Starmie', ['Recover'])],
	[mon('Parasect', ['Spore', 'Growth']), mon('Weezing', ['Haze', 'Smog']), mon('Snorlax', ['Counter', 'Rest'])],
	[['move bodyslam', 'move growth'], ['switch 2', 'move growth'], ['move counter', 'move spore'], ['move 1', 'switch 2'], ['move 1', 'move haze'], ['switch 3', 'move smog'], ['switch 3', 'switch 3'], ['switch 3', 'move counter']],
	[/Weezing\|Haze[^]*Snorlax\|Counter[^]*?-damage\|p1a/], { seeds: 3000 });
game(2, 'a defense of exactly 1024', [mon('Mew', ['Reflect', 'Soft-Boiled']), mon('Shuckle', ['Rest', 'Toxic'], { ivs: { def: 16, hp: 0 }, evs: { ...FULL, def: 124 } })], [mon('Snorlax', ['Body Slam', 'Rest'])],
	[['move reflect', 'move rest'], ['switch 2', 'move bodyslam'], ['move toxic', 'move bodyslam']], ['a stat will roll over to a small number'], { illegal: true });
game(2, "Berserk Gene's 256 turns", [mon('Shuckle', ['Rest', 'Withdraw', 'Defense Curl'], { item: 'Berserk Gene' })], [mon('Blissey', ['Soft-Boiled']), mon('Chansey', ['Soft-Boiled'])],
	Array.from({ length: 700 }, (_, i) => [i % 12 === 11 ? 'move rest' : i % 2 ? 'move withdraw' : 'move defensecurl', 'switch 2']), ['|-end|p1a: Shuckle|confusion'], { seeds: 60 });
game(2, 'Swagger on an Attack of 999', [mon('Kingler', ['Swords Dance', 'Rest'])], [mon('Umbreon', ['Swagger', 'Moonlight'])],
	[...times(2, ['move swordsdance', 'move moonlight']), ...times(4, ['move rest', 'move swagger'])], [/([^\n]*Swagger\|p1a[^]*?-miss\|p2a[^]*?){4}/]);

game(1, 'Substitute at exactly a quarter faints its user', [mon('Alakazam', ['Substitute', 'Recover'], { ivs: { hp: 14, atk: 0, def: 30, spa: 30, spd: 30, spe: 30 }, evs: { ...FULL, hp: 232 } }), mon('Tauros', ['Body Slam'])], [mon('Tauros', ['Body Slam', 'Hyper Beam'])],
	times(5, ['move substitute', 'move bodyslam']), [/Alakazam\|Substitute\|p1a[^\n]*\n([^\n]*\n){1,8}\|-damage\|p1a: Alakazam\|0 fnt\n/], { illegal: true });
game(1, 'confusion ends a trapping lock', [mon('Dragonite', ['Wrap', 'Agility'])], [mon('Lapras', ['Confuse Ray', 'Mist'])], times(60, ['move wrap', 'move confuseray']),
	[/(Dragonite\|Wrap\|p2a: Lapras\n((?!\|turn\|)[^])*-damage\|p2a((?!\|turn\|)[^])*\|turn\|\d+\n((?!\|turn\|)[^])*-damage\|p1a: Dragonite\|[^\n]*confusion((?!\|turn\|)[^])*\|turn\|\d+\n((?!\|turn\|)[^])*Dragonite\|Wrap\|p2a: Lapras\n[^]*){2}/], { seeds: 3000 });
game(1, "Metronome's extra PP wraps on the slot under Transform", [mon('Mew', ['Transform', 'Pound']), mon('Chansey', ['Soft-Boiled'])], [mon('Clefable', ['Minimize', 'Metronome'])],
	[['move transform', 'move minimize'], ...times(5, ['move metronome', 'move minimize']), ['switch 2', 'move minimize'], ['switch 2', 'move minimize'], ['move transform', 'move minimize'], ...times(4, ['move metronome', 'move minimize']), ['switch 2', 'move minimize'], ['switch 2', 'move minimize'], ['move pound', 'move minimize']],
	[/"id":"pound","pp":0/], { seeds: 3000 });
game(2, 'Outrage behind Safeguard', [mon('Dragonite', ['Outrage', 'Safeguard'])], [mon('Blissey', ['Soft-Boiled'])], [['move safeguard', 'move 1'], ...times(5, ['move outrage', 'move 1'])], ['Safeguard', '|Outrage|']);
game(2, 'Conversion 2 after Hidden Power', [mon('Porygon2', ['Conversion 2', 'Recover'])], [mon('Skarmory', ['Hidden Power', 'Rest'], { ivs: { atk: 26 } })], times(6, ['move conversion2', 'move hiddenpower']), [/(Hidden Power[^]*typechange[^]*){4}/], { illegal: true });

game(1, 'Bide that stored 1 damage', [mon('Onix', ['Bide', 'Harden'])], [mon('Magikarp', ['Splash', 'Tackle'], { level: 15, evs: LITTLE })],
	[['move bide', 'move splash'], ['move bide', 'move tackle'], ['move bide', 'move tackle']], [/-damage\|p1a: Onix\|(\d+)[^]*-end\|p1a: Onix\|Bide\n((?!-fail)[^])*-damage\|p2a/]);

// Leppa Berry prints the name of the copied slot (data/items.ts:3392). Hidden Power Dark comes from IVs of 30, or 31 with the last bits set.
for (const gen of [3, 4, 5, 6, 7]) {
	game(gen, 'Leppa Berry on a copied Hidden Power', [mon('Ditto', ['Transform'], { item: 'Leppa Berry', ability: 'Limber', evs: BULK })], [mon('Blissey', ['Hidden Power', 'Soft-Boiled'], { ability: 'Natural Cure', evs: BULK })],
		[['move 1', 'move softboiled'], ...times(7, ['move hiddenpower', 'move softboiled'])], [/item: Leppa Berry\|Hidden Power [A-Z]/]);
}

module.exports = cases;
