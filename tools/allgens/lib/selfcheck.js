// Proves the comparer. Showdown behind the engine's interface must match itself in every row, and each planted fault
// must be caught and named for what it is.
'use strict';
const fs = require('fs');
const os = require('os');
const path = require('path');
const { execFile, execFileSync, spawnSync } = require('child_process');
const { build } = require('./build.js');
const { runGames } = require('./batch.js');
const { compare } = require('./compare.js');
const { runEngine } = require('./engine.js');
const { file } = require('./ledger.js');
const { playGame } = require('./play.js');
const { loadPool } = require('./pool.js');
const { loadRow } = require('./rows.js');
const { enough, percent, since, verdict } = require('./scoreboard.js');
const { prepare } = require('./team.js');

const PS = [process.execPath, path.join(__dirname, 'ps-stdio.js')];
const FAULTS = {
	line: d => d.kind === 'log' && d.bucket.startsWith('log: |-damage| differs'),
	request: d => d.bucket.startsWith('request: ') && d.at && d.at.path.endsWith('.pp'),
	truncate: d => d.kind === 'end' && d.vgc === null,
	inputlog: d => d.kind === 'end' && d.at && d.at.path.startsWith('inputLog.'),
	order: d => d.kind === 'stream' && d.bucket.includes('order of messages'),
	late: d => d.kind === 'stream' && d.bucket.includes('after another write'),
	split: d => d.kind === 'stream' && d.bucket.includes('split'),
	crash: d => d.failure && d.failure.kind === 'crash',
	hang: d => d.failure && d.failure.kind === 'timeout',
	refuse: d => d.failure && d.failure.kind === 'refused',
};

/** Checks of the machinery around the comparer. Each resolves to null, or to what went wrong. */
const MACHINERY = {
	'a killed worker fails the batch': async row => {
		let shot = false;
		const onWorker = w => w.on('message', m => {
			if (shot || m.idle) return;
			shot = true;
			w.kill('SIGKILL');
		});
		try {
			const s = await scratch(dir => runGames({ row, prefix: `${row}|selfcheck|`, from: 0, count: 40, command: PS, dir, jobs: 3, quiet: true, onWorker }));
			return `the batch went through with ${s.games} of 40 games`;
		} catch (e) {
			return /no score/.test(e.message) ? null : e.message;
		}
	},
	'a miss that can not be saved is still a miss': async row => {
		const s = await scratch(dir => runGames({
			row, prefix: `${row}|selfcheck|`, from: 0, count: 4, command: [process.execPath, '-e', 'process.exit(1)'], dir, jobs: 1, quiet: true,
			onWorker: (w, at) => fs.rmSync(path.join(at, 'misses'), { recursive: true }),
		}));
		return s.games === 4 && s.identical === 0 && s.refused === 4 && !s.toolErrors ? null : `${s.games} games, ${s.refused} refused, ${s.toolErrors} tool errors`;
	},
	'games without a result count against the score': () => {
		const b = { space: 'final', status: 'scored', count: 20000, games: 19610, identical: 19610, toolErrors: 0, showdownCrashes: 390 };
		return enough(b) || percent(b) !== '98.05%' ? `${percent(b)}${enough(b) ? ', pass' : ''}` : null;
	},
	'runs at the same time never share games, and a score is never replaced': () => scratch(async dir => {
		const ledger = JSON.stringify(path.join(__dirname, 'ledger.js'));
		const go = code => new Promise(resolve => {
			execFile(process.execPath, ['-e', `const l = require(${ledger}); ${code}`], { env: { ...process.env, ALLGENS_LEDGER: `${dir}.jsonl` } }, (e, out) => resolve(e ? null : out.trim()));
		});
		const any = await Promise.all(Array.from({ length: 12 }, () => go("console.log(l.open({ row: 'x', space: 'final', part: 'uniform', count: 10 }).from)")));
		if (any.includes(null) || new Set(any).size !== 12) return `12 runs got games ${any}`;
		const same = await Promise.all(Array.from({ length: 6 }, () => go("l.open({ row: 'x', space: 'final', part: 'uniform', from: 5000, count: 10 })")));
		if (same.filter(x => x !== null).length !== 1) return `${same.filter(x => x !== null).length} runs took the same games`;
		const scores = [await go("l.scored('x-final-uniform-5000', { identical: 1 })"), await go("l.scored('x-final-uniform-5000', { identical: 10 })"), await go("console.log(l.batches().find(b => b.from === 5000).identical)")];
		return scores[0] === null || scores[1] !== null || scores[2] !== '1' ? `a second score: ${scores}` : null;
	}),
	'a final has keys nobody can know before it is opened': () => scratch(dir => {
		const go = code => execFileSync(process.execPath, ['-e', `const l = require(${JSON.stringify(path.join(__dirname, 'ledger.js'))}); ${code}`], { env: { ...process.env, ALLGENS_LEDGER: `${dir}.jsonl` }, encoding: 'utf8' }).trim();
		const keys = [0, 1].map(() => go("console.log(l.prefix(l.open({ row: 'x', space: 'final', part: 'uniform', count: 10 })))"));
		if (!keys.every(k => /^x\|final\|uniform\|[0-9a-f]{16}\|$/.test(k)) || keys[0] === keys[1]) return keys.join(' ');
		const replay = spawnSync(process.execPath, [path.join(__dirname, '../allgens.js'), 'replay', 'gen9singles-final-uniform-999999999', '999999999'], { encoding: 'utf8' });
		return replay.status && /no batch/.test(replay.stderr) ? null : 'replay plays a final game nobody has taken';
	}),
	'recording handlers changes nothing Showdown writes': async row => {
		const run = handlers => scratch(async dir => {
			await runGames({ row, prefix: `${row}|selfcheck|`, from: 0, count: 20, command: PS, dir, jobs: 2, quiet: true, options: { part: 'mechanics', handlers, coverageOnly: true } });
			return fs.readFileSync(path.join(dir, 'results.jsonl'), 'utf8').split('\n').filter(Boolean).map(JSON.parse).map(r => `${r.n} ${r.sha}`).sort().join();
		});
		const [a, b] = [await run(false), await run(true)];
		return a === b && a.length > 300 ? null : 'the games differ';
	},
	'a row passes on both parts and every scenario, on one engine, and shows what came later': () => {
		const final = (engine, misses) => ({ space: 'final', status: 'scored', count: 20000, identical: 20000 - misses, engine, showdown: 'p', scored: '1' });
		const all = { engine: 'e', all: ['a', 'b'], pass: ['a', 'b'] };
		const good = { uniform: { final: final('e', 12) }, mechanics: { final: final('e', 0) } };
		if (!verdict(good, all)) return 'a passing row fails';
		const bad = {
			'one part has 13 misses': [{ ...good, mechanics: { final: final('e', 13) } }, all], 'one part is missing': [{ ...good, mechanics: {} }, all],
			'the parts are on two engines': [{ ...good, mechanics: { final: final('f', 0) } }, all], 'a scenario fails': [good, { ...all, pass: ['a'] }],
			'the scenarios ran on another engine': [good, { ...all, engine: 'f' }], 'it was read': [{ ...good, uniform: { final: { ...final('e', 0), status: 'read' } } }, all],
		};
		for (const [why, args] of Object.entries(bad)) if (verdict(...args)) return `a row passes although ${why}`;
		const later = since({ final: final('e', 0), dev: { count: 400, identical: 390, engine: 'f', scored: '2' } }, 'f');
		return later.length === 2 ? null : `later news is missing: ${later}`;
	},
	'every worktree has the same ledger': () => {
		const here = file();
		const common = execFileSync('git', ['-C', __dirname, 'rev-parse', '--path-format=absolute', '--git-common-dir'], { encoding: 'utf8' }).trim();
		return here.startsWith(common) ? null : here;
	},
	'the pool has the moves that getMovePool leaves out': () => {
		const has = (id, species, move) => {
			const pool = loadPool(loadRow(id));
			return pool.species.find(s => s.name === species).moves.some(m => pool.moves[m[0]] === move);
		};
		return has('gen7singles', 'Rockruff', 'Happy Hour') && has('gen9singles', 'Raichu-Alola', 'Volt Tackle') && has('champnddraft', 'Venusaur', 'Tackle') ? null : 'a legal move is missing';
	},
	'two commits build two engines, each its own': () => scratch(dir => {
		// A small crate with the engine's build, the older commit built last: its files look old to a shared target.
		const git = (...a) => execFileSync('git', ['-C', dir, '-c', 'user.name=x', '-c', 'user.email=x@example.com', '-c', 'commit.gpgsign=false', ...a], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }).trim();
		fs.mkdirSync(path.join(dir, 'crates/toy/src'), { recursive: true });
		fs.writeFileSync(path.join(dir, 'Cargo.toml'), '[workspace]\nmembers = ["crates/toy"]\nresolver = "2"\n');
		fs.writeFileSync(path.join(dir, 'crates/toy/Cargo.toml'), '[package]\nname = "toy"\nversion = "0.1.0"\nedition = "2021"\n');
		git('init', '-q');
		const commits = ['one', 'two'].map(word => {
			fs.writeFileSync(path.join(dir, 'crates/toy/src/main.rs'), `fn main() { println!("${word}"); }\n`);
			git('add', '-A');
			git('commit', '-qm', word);
			return git('rev-parse', 'HEAD');
		});
		for (const [i, word] of [[1, 'two'], [0, 'one']]) {
			git('checkout', '-q', commits[i]);
			const out = build({ src: dir, pkg: 'toy', bin: 'toy', engines: path.join(dir, '../engines'), scratch: path.join(dir, '../build') });
			const said = execFileSync(path.join(out, 'vgc'), { encoding: 'utf8' }).trim();
			const { commit, dirty } = JSON.parse(fs.readFileSync(path.join(out, 'engine.json'), 'utf8'));
			if (commit !== commits[i] || dirty) return `the engine is recorded as ${commit}${dirty ? ', dirty' : ''}`;
			if (said !== word) return `the engine recorded as commit '${word}' is '${said}'`;
		}
		return null;
	}),
};

async function scratch(use) {
	const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'allgens-'));
	try {
		return await use(path.join(dir, 'x'));
	} finally {
		fs.rmSync(dir, { recursive: true, force: true });
	}
}

async function run(rows, games) {
	let bad = 0;
	const say = (ok, text) => {
		if (!ok) bad++;
		console.log(`${ok ? 'ok  ' : 'FAIL'}  ${text}`);
	};
	for (const id of rows) {
		const row = loadRow(id);
		const pool = prepare(row, loadPool(row));
		const plays = Array.from({ length: games }, (_, i) => playGame(row, pool, `${id}|selfcheck|${i}`));
		const again = playGame(row, pool, `${id}|selfcheck|0`);
		const same = again.writes.join('\n') === plays[0].writes.join('\n');
		const diffs = (await Promise.all(plays.map(async g => (g.crash ? null : compare(g.segments, await runEngine(g.writes, PS)))))).filter(Boolean);
		say(!diffs.length && same, `${id}: Showdown against itself, ${games - diffs.length}/${games} identical${same ? '' : '; the same key gave two different games'}`);
		for (const d of diffs) console.log(`        ${d.bucket}\n        ${d.ps}\n        ${d.vgc}\n        ${d.failure ? d.failure.text : ''}`);
	}
	const id = rows[0];
	const row = loadRow(id);
	const pool = prepare(row, loadPool(row));
	let game;
	for (let i = 0; !game || game.segments.flat().join('\n').split('|-damage|').length < 8; i++) game = playGame(row, pool, `${id}|selfcheck|${i}`);
	for (const [fault, caught] of Object.entries(FAULTS)) {
		const answer = await runEngine(game.writes, PS, { env: { ALLGENS_FAULT: fault }, writeLimit: 3000 });
		const d = compare(game.segments, answer);
		say(d && caught(d), `planted fault '${fault}': ${d ? d.bucket : 'not caught'}`);
	}
	for (const [name, check] of Object.entries(MACHINERY)) {
		const wrong = await check(id);
		say(!wrong, `${name}${wrong ? `: ${wrong}` : ''}`);
	}
	if (bad) throw new Error(`${bad} checks failed`);
}

module.exports = { run };
