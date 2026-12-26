#!/usr/bin/env node
// Short games in which every move or ability of a generation goes through the same few rare situations.
//
//   node tools/event-core/families.cjs OUT FAMILY ROW [N/M]     games for mutants/runner.rs: see mutants.cjs
//
// failed: a move goes well or fails in each way there is (into Protect, a Substitute, a foe it already hit, a foe of each immunity), and what
//   reads the result comes next: Stomping Tantrum (gens 7-8), and the Metronome item, whose count starts again after a failure.
// switch: what a move or ability leaves on its user, its target and both sides once one of them has switched, by choice, by Roar and by Baton Pass,
//   and come back.
// called: another move or ability uses it (Copycat, Sleep Talk, Snatch, Magic Coat, Instruct, Dancer), or an item takes its user or target
//   out in the middle (Red Card, Eject Button, Eject Pack).
// Only Showdown decides the answers.
'use strict';
const fs = require('fs');
const { answered } = require('./mutants.cjs');
const { loadRow } = require('../allgens/lib/rows.js');
const { BattleStream, Dex, Teams } = require('../allgens/lib/ps.js');

const [out, family, rowId, part = '0/1'] = process.argv.slice(2);
const row = loadRow(rowId);
const gen = +rowId[3];
const doubles = rowId.endsWith('doubles');
const dex = Dex.forGen(gen);
const legal = x => x.exists && x.gen <= gen && !x.isZ && !x.isMax && !['CAP', 'Custom', 'LGPE', 'Future'].includes(x.isNonstandard) && x.isNonstandard !== 'Past';
const has = id => legal(dex.moves.get(id));
const moves = dex.moves.all().filter(m => legal(m) && m.id !== 'struggle').map(m => m.name);
const abilities = dex.abilities.all().filter(a => legal(a) && a.id !== 'noability').map(a => a.name);
const mon = (species, ability, set, o = {}) => ({
	name: species, species, item: o.item || '', ability, moves: set.filter(has), nature: 'Serious', level: 100, gender: '',
	evs: { hp: 252, atk: 0, def: 0, spa: 0, spd: 0, spe: o.fast ? 252 : 0 }, ivs: { hp: 31, atk: 31, def: 31, spa: 31, spd: 31, spe: o.fast ? 31 : 0 },
});
const wall = (o = {}) => mon('Blissey', 'Natural Cure', o.set || ['Protect', 'Substitute', 'Soft-Boiled', 'Tackle'], o);
const mew = (set, o) => mon('Mew', o && o.ability || 'Synchronize', set, o);
const list = [];
/** Turns are [p1's first, p2's first] choices by move name; their partners in doubles use their second move. */
const add = (name, p1, p2, turns, o = {}) => list.push({ name, p1, p2, turns, ...o });
const tantrum = gen >= 7 ? 'Stomping Tantrum' : 'Tackle';

if (family === 'failed') {
	for (const m of moves) {
		const turns = [[m, 'Soft-Boiled'], [tantrum, 'Soft-Boiled'], [m, 'Soft-Boiled'], [tantrum, 'Protect'], [m, 'Protect'], [tantrum, 'Soft-Boiled'], [m, 'Substitute'], [tantrum, 'Substitute'], [m, 'Tackle'], [tantrum, 'Tackle']];
		add(`${m}`, [mew([m, tantrum]), wall()], [wall({ fast: true }), wall()], turns);
		if (gen >= 4 && dex.moves.get(m).category !== 'Status') add(`${m}, Metronome`, [mew([m, tantrum], { item: 'Metronome' }), wall()], [wall({ fast: true }), wall()], [[m, 'Soft-Boiled'], [m, 'Soft-Boiled'], [m, 'Protect'], [m, 'Soft-Boiled'], [m, 'Soft-Boiled'], [m, 'Substitute'], [m, 'Tackle'], [m, 'Tackle']]);
		if (gen >= 7) {
			add(`${m} into an immunity`, [mew([m, tantrum], { ability: 'Prankster' }), wall()], [mon('Sableye', 'Magic Bounce', ['Soft-Boiled', 'Recover', 'Protect', 'Tackle'], { fast: true }), wall()], [[m, 'Recover'], [tantrum, 'Recover'], [m, 'Recover'], [tantrum, 'Recover']]);
			add(`${m} stopped`, [mew([m, tantrum], {}), wall()], [mon('Gengar', 'Cursed Body', ['Taunt', 'Spore', 'Thunder Wave', 'Confuse Ray'], { fast: true }), wall()], [[m, 'Taunt'], [tantrum, 'Confuse Ray'], [m, 'Thunder Wave'], [tantrum, 'Taunt'], [m, 'Confuse Ray'], [tantrum, 'Thunder Wave']]);
		}
	}
} else if (family === 'switch') {
	const foe = ['Tackle', 'Roar', 'Soft-Boiled', 'Baton Pass'];
	for (const m of moves) {
		add(`${m}, its user leaves`, [mew([m, tantrum, 'Baton Pass']), wall()], [wall({ set: foe }), wall({ set: foe })], [[m, 'Tackle'], ['switch', 'Tackle'], ['switch', 'Tackle'], [tantrum, 'Tackle'], [m, 'Tackle'], ['Baton Pass', 'Tackle'], ['switch', 'Soft-Boiled'], [m, 'Tackle'], [tantrum, 'Roar'], ['switch', 'Tackle'], [m, 'Tackle'], [tantrum, 'Tackle']]);
		add(`${m}, its target leaves`, [mew([m, tantrum, 'Roar']), wall()], [mew(['Tackle', 'Baton Pass', 'Recover'], { fast: true }), wall({ set: foe })], [[m, 'Tackle'], [tantrum, 'switch'], [m, 'switch'], [tantrum, 'Tackle'], [m, 'Tackle'], [tantrum, 'Baton Pass'], ['Roar', 'Tackle'], [m, 'Recover'], ['Roar', 'Tackle'], [tantrum, 'Tackle']]);
	}
	for (const a of abilities) {
		const set = ['Skill Swap', 'Tackle', 'Role Play', 'Will-O-Wisp'];
		add(`${a} handed over`, [mew(set, { ability: a, item: 'Sitrus Berry' }), wall()], [mew(['Ember', 'Aqua Jet', 'Thunder Shock', 'Tackle'], { item: 'Leftovers' }), wall()], [['Skill Swap', 'Tackle'], ['Tackle', 'Ember'], ['switch', 'Tackle'], ['switch', 'switch'], ['Tackle', 'switch'], ['Skill Swap', 'Aqua Jet'], ['Tackle', 'Thunder Shock'], ['Role Play', 'switch'], ['Will-O-Wisp', 'Tackle'], ['switch', 'Tackle']]);
		add(`${a} copied`, [mon('Ditto', 'Limber', ['Transform']), wall()], [mew(['Tackle', 'Gastro Acid', 'Worry Seed', 'Ember'], { ability: a }), wall()], [['Transform', 'Tackle'], ['Tackle', 'Ember'], ['Ember', 'Gastro Acid'], ['Tackle', 'switch'], ['switch', 'switch'], ['switch', 'Tackle'], ['Transform', 'Worry Seed'], ['Tackle', 'Tackle']]);
	}
} else if (family === 'called') {
	for (const m of moves) {
		const plain = [[m, 'Tackle'], [tantrum, 'Tackle'], [m, 'Tackle']];
		if (gen >= 4) add(`${m} by Copycat`, [mew([m, tantrum], { fast: true }), wall()], [mew(['Copycat', 'Recover']), wall()], [[m, 'Copycat'], [tantrum, 'Recover'], [m, 'Copycat'], [tantrum, 'Copycat']]);
		add(`${m} by Sleep Talk`, [mew([m, 'Sleep Talk']), wall()], [mew(['Spore', 'Tackle'], { fast: true }), wall()], [['Sleep Talk', 'Spore'], ['Sleep Talk', 'Tackle'], ['Sleep Talk', 'Spore'], ['Sleep Talk', 'Tackle']]);
		add(`${m} by Encore`, [mew([m, tantrum]), wall()], [mew(['Encore', 'Disable', 'Tackle', 'Torment'], { fast: true }), wall()], [[m, 'Tackle'], [m, 'Encore'], [tantrum, 'Tackle'], [m, 'Disable'], [tantrum, 'Torment'], [m, 'Tackle']]);
		if (dex.moves.get(m).category === 'Status') {
			add(`${m} by Snatch and Magic Coat`, [mew([m, tantrum]), wall()], [mew(['Snatch', 'Magic Coat', 'Tackle'], { fast: true }), wall()], [[m, 'Snatch'], [m, 'Magic Coat'], [tantrum, 'Tackle'], [m, 'Tackle']]);
		} else if (gen >= 5) {
			for (const item of ['Red Card', 'Eject Button', ...(gen > 7 ? ['Eject Pack'] : [])]) add(`${m} at ${item}`, [mew([m, tantrum]), wall()], [wall({ item, set: ['Tackle', 'Soft-Boiled'] }), wall({ item, set: ['Tackle', 'Soft-Boiled'] })], plain);
		}
		if (gen > 7) add(`${m} with Eject Pack`, [mew([m, tantrum], { item: 'Eject Pack' }), wall()], [wall({ set: ['Tackle', 'Soft-Boiled'] }), wall()], plain);
		if (doubles && gen >= 7) add(`${m} by Instruct and Dancer`, [mew([m, tantrum], { fast: true }), mon('Oranguru', 'Telepathy', ['Instruct', 'Instruct'])], [mon('Oricorio', 'Dancer', ['Roost', 'Tackle']), wall()], plain, { ally: 'move 1 -1' });
	}
} else throw new Error('failed, switch or called');

const id = s => s.toLowerCase().replace(/[^a-z0-9]/g, '');
const team = list => (doubles ? [list[0], mon('Clefable', gen > 3 ? 'Magic Guard' : 'Cute Charm', ['Splash', 'Follow Me']), ...list.slice(1), wall()] : list);
function play(c, n) {
	const s = new BattleStream({ keepAlive: true });
	let messages = [];
	s.push = m => messages.push(m);
	const writes = [];
	const write = l => { messages = []; writes.push(l); s.write(l); };
	write(`>start ${JSON.stringify({ formatid: row.format, seed: `sodium,${(n + 1).toString(16).padStart(32, '0')}` })}`);
	const mine = team(c.p1);
	if (c.ally) { mine.splice(1, 2, c.p1[1]); mine.push(wall()); }
	[mine, team(c.p2)].forEach((t, i) => write(`>player p${i + 1} ${JSON.stringify({ name: `Player ${i + 1}`, team: Teams.pack(t) })}`));
	const choose = (i, choice) => {
		const side = s.battle.sides[i];
		write(`>p${i + 1} ${choice}`);
		if (messages.some(m => m.includes('|error|')) && !side.isChoiceDone()) write(`>p${i + 1} default`);
	};
	const settle = () => {
		for (let k = 0; k < 6 && !s.battle.ended && s.battle.requestState !== 'move'; k++) {
			s.battle.sides.forEach((x, i) => { if (x.activeRequest && !x.activeRequest.wait && !x.isChoiceDone()) choose(i, 'default'); });
		}
	};
	settle();
	for (const turn of c.turns) {
		if (s.battle.ended) break;
		turn.forEach((want, i) => {
			const side = s.battle.sides[i];
			if (s.battle.ended || !side.activeRequest || side.activeRequest.wait || side.isChoiceDone()) return;
			let first = 'default';
			if (want === 'switch') {
				const to = side.pokemon.findIndex((p, k) => k >= side.active.length && !p.fainted);
				if (to >= 0) first = `switch ${to + 1}`;
			} else {
				const a = side.activeRequest.active?.[0];
				const slot = a?.moves.find(x => x.id === id(want) || x.id.startsWith(id(want)) && id(want) === 'hiddenpower' || x.id.startsWith('return') && id(want) === 'return' || x.id.startsWith('frustration') && id(want) === 'frustration');
				first = `move ${slot ? a.moves.indexOf(slot) + 1 : 1}`;
				if (doubles && slot && ['normal', 'any', 'adjacentFoe'].includes(slot.target)) first += ' 1';
			}
			if (!doubles) return choose(i, first);
			const one = side.active[0].fainted ? 'pass' : first;
			const two = !side.active[1] || side.active[1].fainted ? 'pass' : i === 0 && c.ally ? c.ally : 'move 1';
			choose(i, `${one}, ${two}`);
		});
		settle();
	}
	s.battle.destroy();
	return writes;
}
const [k, of] = part.split('/').map(Number);
const fd = fs.openSync(out, 'w');
let crashed = 0;
let played = 0;
list.forEach((c, n) => {
	if (n % of !== k) return;
	try {
		fs.writeSync(fd, answered(`${family}|${rowId}|${c.name}`, rowId, play(c, n)));
		played++;
	} catch (e) {
		crashed++;
		console.log(`${c.name}: Showdown: ${e.message}`);
	}
});
console.log(`${family} ${rowId}: ${played} games, Showdown crashed in ${crashed}`);
process.exit();
