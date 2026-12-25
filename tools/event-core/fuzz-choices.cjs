#!/usr/bin/env node
// Bad and odd choices: recorded games with choices put in between that a client should not send, on Showdown and on an engine.
//   node tools/event-core/fuzz-choices.cjs --engine 'target/release/vgc sim' [--games 1000] [--from 0] [--rows gen3doubles,...]
//       [--keep FILE]      write the shortest game of each kind of difference as recorded games (tests/gate)
//
// Every message is compared, so also the words of each refusal and the requests sent again. A game ends early where Showdown itself crashes.
// Prints the first difference of each kind.
'use strict';
const fs = require('fs');
const path = require('path');
const { createHash } = require('crypto');
const LIB = path.join(__dirname, '../allgens/lib');
const { BattleStream } = require(`${LIB}/ps.js`);
const { runEngine } = require(`${LIB}/engine.js`);
const { load, writes: writesOf } = require(`${LIB}/gate.js`);

const arg = (k, d) => (process.argv.includes(k) ? process.argv[process.argv.indexOf(k) + 1] : d);
const engine = arg('--engine', 'target/release/vgc sim').split(' ');
const [count, from] = [+arg('--games', 1000), +arg('--from', 0)];
const only = arg('--rows', '').split(',').filter(Boolean);
/** Numbers in [0, n) that depend on the seed alone. */
function draws(seed) {
	let k = 0;
	return n => createHash('sha256').update(`${seed}|${k++}`).digest().readUInt32LE(0) % n;
}
const pick = (rnd, list) => list[rnd(list.length)];
/** What no client sends: pieces of choices, signs, big numbers and letters of several bytes, in any order. */
function junk(rnd) {
	const pieces = ['move', 'switch', 'team', 'pass', 'default', 'auto', 'shift', 'undo', 'testfight', 'mega', 'zmove', 'max', 'terastallize', ' ', ' ', ' ', '  ', '\t', '-', '+', '0', '1', '2', '6', '7', '99', '4294967297',
		'0x2', '1e3', '1.5', '[', ']', '[]', '"', '\\', '|', '>', 'é', 'ß', 'İ', '😀', '\u00a0', '\u2028', '𝟙', '٣', 'NaN', 'undefined', '__proto__', 'constructor', 'recharge', 'struggle', 'fight'];
	return Array.from({ length: 1 + rnd(7) }, () => pick(rnd, pieces)).join(rnd(2) ? '' : ' ');
}
function part(rnd, side) {
	if (!rnd(6)) return junk(rnd);
	const mon = side.pokemon.length ? pick(rnd, side.pokemon) : null;
	const move = mon ? pick(rnd, mon.moveSlots).move : 'Tackle';
	const n = () => pick(rnd, ['0', '1', '2', '3', '4', '5', '6', '7', '-1', '-2', '+1', '+2', '+3', '2x', 'x', '9']);
	const word = () => pick(rnd, ['', ' mega', ' zmove', ' ultra', ' dynamax', ' max', ' terastallize', ' mega mega', ' megax', ' zmove 1']);
	return pick(rnd, [
		() => `move ${n()}`, () => `move ${n()} ${n()}`, () => `move ${n()}${word()}`, () => `move ${1 + rnd(4)} ${pick(rnd, ['1', '2', '-1', '-2', '+1'])}${word()}`,
		() => `move ${move}`, () => `move ${move} ${n()}`, () => `move ${1 + rnd(4)}`, () => 'move',
		() => `switch ${n()}`, () => `switch ${3 + rnd(4)}`, () => `switch ${mon ? mon.name : 'Nobody'}`, () => 'switch', () => 'switch  4 ',
		() => 'pass', () => 'pass', () => 'skip', () => 'pass 1', () => 'shift', () => 'shift 1', () => 'testfight', () => 'testfight 1',
		() => 'default', () => 'auto', () => 'default 1', () => 'foo', () => 'foo bar', () => '', () => 'team', () => `team ${n()}${n()}`, () => 'undo',
	])();
}
function bad(rnd, side) {
	if (side.requestState === 'teampreview' && rnd(3)) {
		return pick(rnd, [
			'team', 'team ', 'team 1', 'team 21', 'team 1,2', 'team 2, 1', 'team 1, 1', 'team 11', 'team 7', 'team 0', 'team 1a', 'team a', 'team 1,a', 'team 1,', 'team ,', 'team -1,2', 'team +2,1', 'team 2x,1',
			'team [1,2]', 'team [2,1,3,4,5,6]', 'team [1,2,3,4,5,6,1]', 'team []', 'team [1', 'team  3', 'team 654321', 'team 1 2', 'team 1.5,2', 'team 1234567', 'team auto', ' team 2', 'team 12,', 'pass', 'default', 'team 1,2,3,4,5,6,7', 'team 3 ', 'team 10,1',
		]);
	}
	if (!rnd(12)) return 'undo';
	const n = pick(rnd, [1, 1, 2, 2, 2, 3]);
	return Array.from({ length: n }, () => part(rnd, side)).join(pick(rnd, [',', ', ', ', ', ' , ']));
}
function fnv(s) {
	let h = 0x811c9dc5;
	for (const b of Buffer.from(s)) h = Math.imul(h ^ b, 0x01000193);
	return (h >>> 0).toString(16).padStart(8, '0');
}
const text = messages => messages.join('\n\n').replace(/^\|t:\|\d+$/gm, '|t:|');
/** The writes of the game with bad ones between, and Showdown's answers. */
function play(writes, rnd) {
	const s = new BattleStream({ keepAlive: true });
	const [out, answers] = [[], []];
	let messages = [];
	s.push = m => messages.push(m);
	const write = w => {
		messages = [];
		try {
			s.write(w);
		} catch { return false; }
		out.push(w);
		answers.push(text(messages));
		return true;
	};
	for (const w of writes) {
		const side = /^>p[12] /.test(w) && s.battle?.sides[+w[2] - 1];
		if (side && !s.battle.ended && !rnd(3)) {
			for (let k = 1 + rnd(2); k; k--) if (!write(`>p${w[2]} ${bad(rnd, side)}`) || s.battle.ended) return { out, answers };
		}
		if (!write(w) || s.battle?.ended) break; // nothing is compared after the end
	}
	return { out, answers };
}
/** `b` is `a` without `n` or fewer of the letters in `letters`. */
function without(a, b, letters, n) {
	let i = 0;
	for (const c of a) {
		if (c === b[i]) i++;
		else if (!letters.includes(c) || --n < 0) return false;
	}
	return i === b.length;
}
const LAST_WORD = /(doesn't have a move matching )(\w*)$/;
/** Differences that stay (docs/all-gens/state-core.md), by name: they are counted, and are no failure. The rest of the answer must be the same. */
const KNOWN = [
	// JavaScript lowercases U+0130 to i and U+212A to k; the engine's to_id drops them. Nothing but the refusal's text comes of it.
	{ name: 'a letter that becomes ASCII in lower case', goesOn: true, is: (write, a, b) => {
		const [x, y] = [LAST_WORD.exec(a), LAST_WORD.exec(b)];
		const n = (write.match(/[\u0130\u212a]/g) || []).length;
		return n > 0 && x && y && a.slice(0, x.index) === b.slice(0, y.index) && x[2] !== y[2] && without(x[2], y[2], 'ik', n);
	} },
	// Showdown takes both teams, and its battle then has Pokemon twice.
	{ name: 'two teams in one choice', is: (write, a, b) => /,/.test(write) && /team/.test(write) && !a.includes('|error|') && b === `sideupdate\n${write.slice(1, 3)}\n|error|[Invalid choice] Can't choose for Team Preview: You already chose a team` },
];
(async () => {
	const games = [];
	for (const set of ['gen1', 'gen2', ...[3, 4, 5, 6, 7, 8].flatMap(g => [`gen${g}`, `gen${g}-doubles`]), 'champions-natdex']) {
		const { header, scenarios } = load(set);
		for (const x of scenarios) if (!only.length || only.includes(x.r)) games.push([`${x.r} ${x.t}`, writesOf(header, x)]);
	}
	const [kinds, known] = [new Map(), new Map()];
	let [same, writes] = [0, 0];
	const jobs = Array.from({ length: count }, (_, i) => from + i);
	const work = async () => {
		for (let n; (n = jobs.shift()) !== undefined;) {
			const rnd = draws(`choices|${n}`);
			const [name, w] = pick(rnd, games);
			const { out, answers } = play(w, rnd);
			writes += out.length;
			const { segments, failure } = await runEngine(out, engine);
			let ended = false;
			const at = answers.findIndex((a, i) => {
				const b = text(segments[i] || []);
				if (ended || a === b) return false;
				const k = KNOWN.find(d => d.is(out[i], a, b));
				if (!k) return true;
				known.set(k.name, (known.get(k.name) || 0) + 1);
				ended = !k.goesOn;
				return false;
			});
			if (at < 0) { same++; continue; }
			const [a, b] = [answers[at].split('\n'), text(segments[at] || []).split('\n')];
			let k = 0;
			while (a[k] === b[k]) k++;
			const kind = `${`${a[k]}`.replace(/\d+/g, 'N').replace(/(Your|for|to replace|:) .*/, '$1').slice(0, 90)} / ${`${b[k]}`.replace(/\d+/g, 'N').slice(0, 60)}`;
			const e = kinds.get(kind) || { n: 0, text: `game ${n}, ${name}, write ${at}: ${JSON.stringify(out[at])}\n    Showdown ${`${a[k]}`.slice(0, 260)}\n    engine   ${`${b[k]}`.slice(0, 260)}${failure ? `\n    ${failure.kind}: ${failure.text.slice(0, 200)}` : ''}` };
			e.n++;
			if (!e.keep || at < e.keep.at) e.keep = { at, name: `choices|${name}|${n}`, writes: out.slice(0, at + 1), answers: answers.slice(0, at + 1) };
			kinds.set(kind, e);
		}
	};
	await Promise.all(Array.from({ length: 4 }, work));
	for (const e of [...kinds.values()].sort((x, y) => y.n - x.n)) console.log(`${e.n}x ${e.text}`);
	if (arg('--keep')) {
		fs.writeFileSync(arg('--keep'), [...kinds.values()].map(({ keep: k }) => `# ${k.name} ${k.writes.length}/${k.writes.length}\n${k.writes.map((w, i) => `${fnv(k.answers[i].replace(/\n+$/, ''))} ${JSON.stringify(w)}\n`).join('')}`).join(''));
	}
	for (const [name, n] of known) console.log(`known difference, ${n}x: ${name}`);
	console.log(`${same} of ${count} games the same${known.size ? ' but for the known differences' : ''}, ${writes} writes`);
	process.exit(same === count ? 0 : 1);
})();
