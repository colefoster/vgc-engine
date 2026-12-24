#!/usr/bin/env node
// Recorded games for the rare branches of gens 1 and 2, which random games reach too seldom to guard.
//
//   node tools/event-core/gate-rare.cjs mine 1 --count 1500     random games that lean on odd mechanics; keeps a small set that
//                                                               together runs every block of data/mods/gen1 any of them ran
//   node tools/event-core/gate-rare.cjs scripts [NAME]          the fixed games of rare-games.cjs, or of rare-games-NAME.cjs
//        [--only TEXT] [--debug]                                games whose name has TEXT, written nowhere; Showdown's log
//        [--engine 'vgc sim']                                   also plays them on an engine and prints what differs
//   node tools/event-core/gate-rare.cjs uncovered 1             blocks of data/mods/gen1 that no recorded game runs
//
// `mine` writes tests/gate/rare1.txt and `scripts` writes tests/gate/scripted.txt or scripted-NAME.txt. `cargo test --test gate` replays both, and
// `gate.cjs --show KEY` prints Showdown's side. Only Showdown decides what is recorded; no engine is asked.
'use strict';
const fs = require('fs');
const path = require('path');
const inspector = require('inspector');
const LIB = path.join(__dirname, '../allgens/lib');
process.env.PS_DIR = process.env.PS_DIR || path.join(__dirname, '../../../ps-pin');
process.env.PS_DIST = path.join(process.env.PS_DIR, 'dist/sim');
const DIR = path.join(__dirname, '../../crates/vgc-engine-event/tests/gate');
const teams = require(`${LIB}/team.js`);
let adjust = null;
const randomTeam = teams.randomTeam;
teams.randomTeam = (row, pool, rng, options) => {
	const team = randomTeam(row, pool, rng, options);
	if (adjust) adjust(team, rng);
	return team;
};
const { gameOptions, playGame } = require(`${LIB}/play.js`);
const { loadPool } = require(`${LIB}/pool.js`);
const { loadRow } = require(`${LIB}/rows.js`);
const { BattleStream, Teams, TeamValidator } = require(process.env.PS_DIST);

const text = messages => messages.join('\n\n').replace(/^\|t:\|\d+$/gm, '|t:|').replace(/\n+$/, '');
function fnv(s) {
	let h = 0x811c9dc5;
	for (const b of Buffer.from(s)) h = Math.imul(h ^ b, 0x01000193);
	return (h >>> 0).toString(16).padStart(8, '0');
}
const record = (key, writes, segments) => `# ${key} ${writes.length}/${writes.length}\n${writes.map((w, i) => `${fnv(text(segments[i]))} ${JSON.stringify(w)}\n`).join('')}`;

// Block coverage of data/mods/genN: which characters of its files ran.
const session = new inspector.Session();
const post = (m, p) => {
	let out;
	session.post(m, p, (e, r) => { if (e) throw new Error(e.message); out = r; });
	return out;
};
const sources = new Map();
function startCoverage() {
	session.connect();
	post('Profiler.enable');
	post('Profiler.startPreciseCoverage', { callCount: true, detailed: true });
}
/** What ran since the last call, by file. */
function takeCoverage(gen) {
	const out = new Map();
	for (const r of post('Profiler.takePreciseCoverage').result) {
		const m = /\/data\/mods\/gen(\d)\/(\w+)\.js$/.exec(r.url);
		if (!m || +m[1] !== gen) continue;
		if (!sources.has(m[2])) sources.set(m[2], fs.readFileSync(r.url.replace('file://', ''), 'utf8'));
		const ran = new Uint8Array(sources.get(m[2]).length);
		const ranges = r.functions.flatMap(f => f.ranges).sort((a, b) => a.startOffset - b.startOffset || b.endOffset - a.endOffset);
		for (const x of ranges) ran.fill(x.count ? 1 : 0, x.startOffset, x.endOffset);
		out.set(m[2], ran);
	}
	return out;
}
const merge = (all, one) => {
	let fresh = 0;
	for (const [f, ran] of one) {
		if (!all.has(f)) all.set(f, new Uint8Array(ran.length));
		const a = all.get(f);
		for (let i = 0; i < ran.length; i++) if (ran[i] && !a[i]) { a[i] = 1; fresh++; }
	}
	return fresh;
};
function report(all) {
	for (const [f, ran] of all) {
		const src = sources.get(f);
		for (let i = 0; i < src.length;) {
			let j = i + 1;
			if (!ran[i]) {
				while (j < src.length && !ran[j]) j++;
				const t = src.slice(i, j).trim();
				// Not code: a gap between two functions, or the bundler's head.
				if (/\w{3}/.test(t) && !/^[,}]|^"use strict/.test(t)) console.log(`${f}.js:${src.slice(0, i).split('\n').length}  ${t.split('\n').slice(0, 4).map(l => l.trim()).join(' ').slice(0, 220)}`);
			}
			i = j;
		}
	}
}

const words = s => s.trim().split(/\s+/);
const toID = s => `${s}`.toLowerCase().replace(/[^a-z0-9]+/g, '');
const FOCUS = {
	1: words(`transform mimic metronome mirrormove substitute counter bide wrap bind clamp firespin hyperbeam thrash petaldance haze
		disable rage rest explosion selfdestruct superfang psywave confuseray supersonic thunderwave toxic leechseed jumpkick
		highjumpkick dig fly skyattack solarbeam razorwind skullbash conversion reflect lightscreen focusenergy sleeppowder spore
		dreameater nightshade sonicboom horndrill fissure guillotine recover softboiled swift absorb mist amnesia swordsdance agility
		doubleteam bodyslam psybeam stomp twineedle blizzard fireblast growl sandattack takedown`),
	2: words(`batonpass encore disable substitute counter mirrorcoat destinybond perishsong spite painsplit lockon mindreader sleeptalk
		snore rest sketch mimic transform metronome mirrormove bide rollout furycutter protect detect endure futuresight pursuit roar
		whirlwind thief curse nightmare attract swagger safeguard mist haze meanlook wrap whirlpool thrash outrage petaldance triattack
		present magnitude beatup triplekick psychup bellydrum conversion conversion2 solarbeam raindance sunnyday sandstorm explosion
		reversal return hiddenpower leechseed toxic spikes rapidspin healbell moonlight morningsun synthesis dreameater superfang psywave
		horndrill foresight minimize earthquake gust twister fly dig skullbash hyperbeam reflect lightscreen spore thunderwave confuseray
		dynamicpunch sacredfire flamewheel teleport twineedle gigadrain highjumpkick jumpkick stomp falseswipe willowisp blizzard`),
};
const ITEMS = words(`berserkgene kingsrock focusband quickclaw mysteryberry miracleberry berry goldberry berryjuice lightball metalpowder
	thickclub stick luckypunch leftovers brightpowder scopelens`);
/** Options for game n: team sizes, the odd moves (and in gen 2 items), hardly a switch, and now and then low levels. */
function lean(gen, pool, n) {
	const own = new Map(FOCUS[gen].map(id => [id, pool.species.filter(e => e.moves.some(m => toID(pool.moves[m[0]]) === id))]).filter(x => x[1].length));
	const list = [...own];
	const items = pool.items.filter(i => ITEMS.includes(toID(i)));
	const themes = ['mixed', 'low', 'few'];
	const theme = themes[n % 3];
	const some = new Set(theme === 'few' ? list.map(x => x[0]).filter((_, i) => i % 7 === Math.floor(n / 3) % 7) : own.keys());
	adjust = (team, rng) => {
		for (const set of team) {
			if (items.length && rng.chance(0.4)) set.item = rng.pick(items);
			if (theme !== 'low') continue;
			set.level = rng.chance(0.5) ? 1 + rng.int(8) : 1 + rng.int(100);
			if (rng.chance(0.4)) set.evs = { hp: 0, atk: 0, def: 0, spa: 0, spd: 0, spe: 0 };
		}
	};
	return {
		size: [1, 2, 2, 3, 3, 4, 6][n % 7], wantP: 0.95, focus: some, rates: { switch: 0.08 },
		want: rng => {
			const [id, from] = rng.pick(list.filter(x => some.has(x[0])));
			const entry = rng.pick(from);
			return { entry, force: { move: pool.moves[entry.moves.find(m => toID(pool.moves[m[0]]) === id)[0]] } };
		},
	};
}

function mine(gen, count, from) {
	const row = loadRow(`gen${gen}singles`);
	const pool = teams.prepare(row, loadPool(row));
	startCoverage();
	let kept = [];
	const all = new Map();
	takeCoverage(gen);
	let crashed = 0;
	for (let n = from; n < from + count; n++) {
		const key = `rare${gen}|${n}`;
		const g = playGame(row, pool, key, n % 10 ? lean(gen, pool, n) : gameOptions(row, pool, { part: 'mechanics' }));
		const ran = takeCoverage(gen);
		if (g.crash) { crashed++; continue; }
		if (g.writes.length > 260) continue;
		if (merge(all, ran)) kept.push({ key, g, ran });
	}
	// Longest first, drop what the others run too.
	for (const x of [...kept].sort((a, b) => b.g.writes.length - a.g.writes.length)) {
		const rest = new Map();
		for (const y of kept) if (y !== x) merge(rest, y.ran);
		if (!merge(rest, x.ran)) kept = kept.filter(y => y !== x);
	}
	fs.writeFileSync(path.join(DIR, `rare${gen}.txt`), kept.map(x => record(x.key, x.g.writes, x.g.segments)).join(''));
	console.log(`rare${gen}: ${kept.length} games, ${kept.reduce((s, x) => s + x.g.writes.length, 0)} writes; Showdown crashed in ${crashed} of ${count}`);
	report(all);
}

/** Plays a script. A refused choice is followed by the default one, as a player would have to do. */
function play(c, seed) {
	const stream = new BattleStream({ keepAlive: true });
	const [writes, segments] = [[], []];
	let messages = [];
	stream.push = m => messages.push(m);
	const write = l => { writes.push(l); segments.push(messages = []); stream.write(l); };
	write(`>start ${JSON.stringify({ formatid: c.format, seed })}`);
	c.teams.forEach((t, i) => write(`>player p${i + 1} ${JSON.stringify({ name: `Player ${i + 1}`, team: Teams.pack(t) })}`));
	for (const pair of c.turns) {
		if (stream.battle.ended) break;
		pair.forEach((choice, i) => {
			const side = stream.battle.sides[i];
			if (!side.activeRequest || side.activeRequest.wait || side.isChoiceDone() || stream.battle.ended) return;
			write(`>p${i + 1} ${side.requestState === 'switch' ? 'default' : choice}`);
			if (messages.some(m => m.includes('|error|')) && !side.isChoiceDone()) write(`>p${i + 1} default`);
		});
		// Forced switches between turns.
		for (let k = 0; k < 4 && !stream.battle.ended && stream.battle.requestState === 'switch'; k++) {
			stream.battle.sides.forEach((s, i) => { if (s.requestState === 'switch' && !s.isChoiceDone()) write(`>p${i + 1} default`); });
		}
	}
	return { writes, segments, all: segments.flat().join('\n') };
}
async function scripts(name, engine) {
	const only = process.argv.indexOf('--only');
	const own = name && !name.startsWith('--') ? `-${name}` : '';
	const cases = require(`./rare-games${own}.cjs`).filter(c => only < 0 || c.name.includes(process.argv[only + 1]));
	const out = [];
	let failed = 0;
	for (const c of cases) {
		for (const t of c.teams) {
			const p = new TeamValidator(c.format).validateTeam(JSON.parse(JSON.stringify(t)));
			if (p && !c.illegal) { console.log(`${c.name}: ${p.join('; ')}`); failed++; }
		}
		let g = null;
		let missing = [];
		for (let n = c.from || 0; n < (c.from || 0) + (c.seeds || 400) && !g; n++) {
			const x = play(c, `sodium,${n.toString(16).padStart(32, '0')}`);
			missing = c.want.filter(w => !(w instanceof RegExp ? w.test(x.all) : x.all.includes(w)));
			if (!missing.length) g = x;
			else if (n === (c.from || 0) && process.argv.includes('--debug')) console.log(x.all.split('\n').filter(l => l.startsWith('|') && !/^\|(request|t:|split|player|teamsize|gen|tier|rule|gametype|sentchoice)/.test(l)).join('\n'));
		}
		if (!g) { console.log(`${c.name}: never saw ${missing.join(' / ')}`); failed++; continue; }
		out.push(record(`scripted${own}|${c.name}`, g.writes, g.segments));
		if (engine) failed += await differs(c, g, engine);
	}
	if (only < 0) fs.writeFileSync(path.join(DIR, `scripted${own}.txt`), out.join(''));
	console.log(`scripted: ${out.length} of ${cases.length} games`);
	process.exitCode = failed ? 1 : 0;
}
/** Plays a recorded game on an engine: 1, and the first lines that differ, if it does not answer as Showdown did. */
async function differs(c, g, engine) {
	const { segments, failure } = await require(`${LIB}/engine.js`).runEngine(g.writes, engine);
	for (let i = 0; i < g.writes.length; i++) {
		const [a, b] = [g.segments[i], segments[i] || []].map(s => text(s).split('\n'));
		const at = a.findIndex((l, k) => l !== b[k]);
		if (at < 0 && a.length === b.length) continue;
		const k = at < 0 ? a.length : at;
		console.log(`${c.name}: write ${i} ${g.writes[i].slice(0, 60)}\n  Showdown: ${a.slice(Math.max(0, k - 2), k + 3).join('\n            ')}\n  engine:   ${b.slice(Math.max(0, k - 2), k + 3).join('\n            ')}`);
		if (failure) console.log(`  ${failure.kind}: ${failure.text}`);
		return 1;
	}
	return 0;
}
function uncovered(gen) {
	startCoverage();
	const all = new Map();
	for (const f of fs.readdirSync(DIR)) {
		let s = null;
		for (const l of fs.readFileSync(path.join(DIR, f), 'utf8').split('\n')) {
			if (l.startsWith('# ')) s = null;
			else if (l) {
				const w = JSON.parse(l.slice(9));
				if (w.startsWith('>start')) s = w.includes(`"gen${gen}`) && Object.assign(new BattleStream({ keepAlive: true }), { push() {} });
				if (s) s.write(w);
			}
		}
		merge(all, takeCoverage(gen));
	}
	report(all);
}

const arg = process.argv.slice(2);
const val = (k, d) => +(arg.includes(k) ? arg[arg.indexOf(k) + 1] : d);
if (arg[0] === 'mine') mine(+arg[1], val('--count', 1500), val('--from', 0));
else if (arg[0] === 'scripts') {
	const e = arg.indexOf('--engine');
	return scripts(arg[1] && !arg[1].startsWith('--') ? arg[1] : '', e < 0 ? null : words(arg[e + 1])).then(() => process.exit());
} else if (arg[0] === 'uncovered') uncovered(+arg[1]);
else throw new Error('mine GEN, scripts [NAME], or uncovered GEN');
process.exit();
