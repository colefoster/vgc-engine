// Random Gen 4 games: played in Showdown, then the same input sent to `vgc sim`; everything both print is
// compared (log, requests, errors, end record) except `|t:|` times and the end record's input log.
//
//   node tools/event-core/fuzz.cjs --vgc target/debug/vgc --seed 1000000 --games 200 [--jobs 6] [--format gen4ubers]
//        [--out DIR] [--quiet]
//
// Showdown: PS_DIST, or ../ps-pin/dist/sim. `--quiet` prints the score only and keeps no game.
'use strict';
const path = require('path');
const fs = require('fs');
const { fork, spawn } = require('child_process');
const arg = (k, d) => { const i = process.argv.indexOf('--' + k); return i < 0 ? d : process.argv[i + 1]; };
const DIST = process.env.PS_DIST || require('path').join(__dirname, '../../../ps-pin/dist/sim');
const VGC = path.resolve(arg('vgc', 'target/debug/vgc'));
const SWITCH = 0.1;

async function play(seed, FORMAT = arg('format', 'gen4ubers')) {
	const { BattleStream, getPlayerStreams, Dex, PRNG } = require(DIST);
	const { RandomPlayerAI } = require(DIST + '/tools/random-player-ai');
	const pool = require('./pool.cjs');
	const gen = +FORMAT[3];
	const dex = Dex.forFormat(FORMAT);
	const rng = new PRNG(`sodium,${seed.toString(16).padStart(32, '0')}`);
	const pick = l => l[rng.random(l.length)];
	const team = () => {
		const sp = pool.SPECIES.slice();
		rng.shuffle(sp);
		return sp.slice(0, 6).map(s => {
			const d = dex.species.get(s);
			const moves = pool.MOVES.slice();
			rng.shuffle(moves);
			const abilities = Object.entries(d.abilities).filter(([k]) => k !== 'H' || gen > 4).map(x => x[1]);
			const evs = { hp: 0, atk: 0, def: 0, spa: 0, spd: 0, spe: 0 };
			for (let left = 127; left > 0; left--) {
				const k = pick(Object.keys(evs));
				if (evs[k] < 252) evs[k] += 4;
			}
			return { name: d.name, species: d.name, item: pick(pool.ITEMS), ability: pick(abilities), moves: moves.slice(0, 4), nature: pick(dex.natures.all()).name,
				evs, ivs: { hp: 31, atk: 31, def: 31, spa: 31, spd: 31, spe: 31 }, level: 100, gender: d.gender || pick(['M', 'F']) };
		});
	};
	// Showdown's own stream, with every chunk it writes kept.
	const bs = new BattleStream();
	const out = [];
	const input = [];
	const segments = [];
	const push = bs.push.bind(bs);
	bs.push = c => { out.push(c); segments[segments.length - 1].push(c); push(c); };
	const write = bs.write.bind(bs);
	bs.write = c => { input.push(c); segments.push([]); return write(c); };
	const streams = getPlayerStreams(bs);
	const n = () => rng.random(0x100000000).toString(16).padStart(8, '0');
	const ai = ['p1', 'p2'].map(p => new RandomPlayerAI(streams[p], { move: 1 - SWITCH, seed: `sodium,${n()}${n()}${n()}${n()}` }));
	ai.forEach(a => { a.receiveError = () => {}; void a.start(); });
	const eat = (async () => { for await (const _ of streams.omniscient); })();
	const bseed = `sodium,${n()}${n()}${n()}${n()}`;
	void streams.omniscient.write(`>start ${JSON.stringify({ formatid: FORMAT, seed: bseed })}\n>player p1 ${JSON.stringify({ name: 'Alpha', team: team() })}\n>player p2 ${JSON.stringify({ name: 'Beta', team: team() })}`);
	await eat;
	return { input: input.map(c => c.endsWith('\n') ? c : c + '\n'), out, segments };
}

function ours(input) {
	return new Promise(resolve => {
		const p = spawn(VGC, ['sim', '--protocol', 'ps'], { stdio: ['pipe', 'pipe', 'pipe'] });
		// A message may hold a blank line (the public half of a private `|split|`), so only a header ends one.
		let out = '', err = '';
		const t = setTimeout(() => { err += '\nTIMEOUT'; p.kill('SIGKILL'); }, 60000);
		p.stdout.on('data', d => { out += d; });
		p.stderr.on('data', d => { err += d; });
		p.stdin.on('error', () => {});
		p.on('close', code => { clearTimeout(t); resolve({ out: out.replace(/\n\n$/, '').split(/\n\n(?=(?:update|sideupdate|end|requesteddata)\n)/).filter(Boolean), err, code }); });
		// Chunk by chunk, as Showdown got them: `>requestteam`'s answer marks the end of each.
		let i = 0;
		let seen = 0;
		const next = () => { if (i < input.length) p.stdin.write(input[i++]); else p.stdin.end(); };
		const marker = '>requestteam p1\n';
		input = input.map(c => c + marker);
		p.stdout.on('data', () => {
			const k = (out.match(/^requesteddata$/gm) || []).length;
			while (seen < k) { seen++; next(); }
			if (/^end$/m.test(out)) p.stdin.end();
		});
		next();
	});
}

function lines(chunks) {
	const l = [];
	for (const c of chunks) {
		if (c.startsWith('requesteddata')) continue;
		if (c.startsWith('end\n')) {
			const e = JSON.parse(c.slice(4));
			delete e.inputLog;
			l.push('end ' + JSON.stringify(e));
			continue;
		}
		const side = c.startsWith('sideupdate');
		// Requests and errors sit in the stream where they were sent.
		for (const x of c.split('\n').slice(1)) l.push(x.startsWith('|t:|') ? '|t:|' : side && !/^p\d$/.test(x) ? 'side ' + x : x);
	}
	return l;
}

function signature(a, b) {
	const head = s => s === undefined ? '(end)' : s.startsWith('side |request|') ? 'request' : s.replace(/^end .*/, 'end').replace(/p[12][a]?: [^|]*/g, 'X').replace(/\d+\/\d+[a-z ]*/g, 'HP').slice(0, 90);
	return `PS ${head(a)}  <>  vgc ${head(b)}`;
}

async function one(seed) {
	let g;
	try { g = await play(seed); } catch (e) { return { seed, sig: 'PS crashed: ' + e.message }; }
	const v = await ours(g.input);
	const a = lines(g.out), b = lines(v.out);
	let i = 0;
	while (i < a.length && a[i] === b[i]) i++;
	const turns = a.filter(x => x.startsWith('|turn|')).length;
	if (i === a.length && i === b.length && !v.code) return { seed, ok: true, turns };
	const why = v.err.trim().split('\n').filter(Boolean)[0];
	return { seed, turns, sig: why && i >= b.length ? 'vgc: ' + (v.err.match(/(src\/[^\n]*):\n?([^\n]*)/) || [0, why, ''])[1].slice(0, 120) + ' ' + v.err.slice(0, 160).replace(/\s+/g, ' ') : signature(a[i], b[i]),
		at: i, a, b, input: g.input, err: v.err };
}

module.exports = { play };

if (require.main !== module) {
	// gate.cjs wants play() only.
} else if (process.argv[2] === 'child') {
	process.on('message', async s => { process.send(await one(s)); });
} else {
	(async () => {
		const seed = +arg('seed', 1000000), games = +arg('games', 100), jobs = +arg('jobs', 6);
		const quiet = process.argv.includes('--quiet');
		const out = arg('out', null);
		if (out) fs.mkdirSync(out, { recursive: true });
		let next = seed;
		const res = [];
		const t0 = Date.now();
		await Promise.all(Array.from({ length: jobs }, () => new Promise(done => {
			const c = fork(__filename, ['child', ...process.argv.slice(2)]);
			const give = () => { if (next < seed + games) c.send(next++); else { c.kill(); done(); } };
			c.on('message', r => { res.push(r); give(); });
			give();
		})));
		const ok = res.filter(r => r.ok).length;
		console.log(`${new Date().toTimeString().slice(0, 8)} seeds ${seed}-${seed + games - 1}: ${ok}/${games} identical (${(100 * ok / games).toFixed(1)}%), ${(res.reduce((n, r) => n + (r.turns || 0), 0) / games).toFixed(1)} turns a game, ${((Date.now() - t0) / 1000).toFixed(0)} s`);
		if (quiet) return;
		const by = {};
		for (const r of res.filter(r => !r.ok)) (by[r.sig] = by[r.sig] || []).push(r);
		for (const [s, l] of Object.entries(by).sort((x, y) => y[1].length - x[1].length)) {
			l.sort((x, y) => (x.at || 0) - (y.at || 0));
			console.log(`${String(l.length).padStart(4)}  ${s}   [${l.slice(0, 3).map(r => r.seed).join(' ')}]`);
			for (const r of out ? l : []) {
				if (!r.a) continue;
				fs.writeFileSync(`${out}/${r.seed}.txt`, [...r.a.slice(0, r.at), '=== PS', ...r.a.slice(r.at, r.at + 12), '=== vgc', ...r.b.slice(r.at, r.at + 12), r.err].join('\n'));
				fs.writeFileSync(`${out}/${r.seed}.in`, r.input.join(''));
			}
		}
	})();
}
