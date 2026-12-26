// Proves the comparer. Showdown behind the engine's interface must match itself in every row, and each planted fault
// must be caught and named for what it is.
'use strict';
const fs = require('fs');
const os = require('os');
const path = require('path');
const zlib = require('zlib');
const { execFile, execFileSync, spawnSync } = require('child_process');
const { createHash } = require('crypto');
const { build, COMMANDS, DEX } = require('./build.js');
const { readResults, runFinal, runGames } = require('./batch.js');
const { compare } = require('./compare.js');
const { runEngine } = require('./engine.js');
const { draftOf, fileOf, load, store } = require('./gate.js');
const { file } = require('./ledger.js');
const missedGames = require('./missed.js');
const { gameOptions, playGame } = require('./play.js');
const { CACHE, loadPool } = require('./pool.js');
const { seal } = require('./seal.js');
const { SETS, loadRow } = require('./rows.js');
const { realChanges } = require('./rust.js');
const { mayOpen, NEED, state, unfit, verdict } = require('./finals.js');
const { live, shut } = require('./blind.js');
const { addLines, blind, countAt } = require('./lines.js');
const { check: proveImpossible, LIST: IMPOSSIBLE, proof, watch } = require('./impossible.js');
const { check: proveListed, GAMES, stamp } = require('./listed.js');
const { targets } = require('./mine.js');
const { test: standIn } = require('./twin.js');
const { DIST_SHA, PIN, PS_DIR } = require('./ps.js');
const { drafted, table } = require('./scenarios.js');
const { percent } = require('./scoreboard.js');
const { checkSeeds, reader } = require('./seeds.js');
const { prepare } = require('./team.js');
const { watchPasses } = require('./unrepeated.js');
const { toolVersion } = require('./version.js');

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
/** The games of stand-ins.json as they have to be for a list to count. */
const inOrder = list => Object.fromEntries(list.flatMap(l => l.rows.flatMap(row => ['legal', 'ties'].map(how => [`${row} ${l.name} ${how}`, { games: GAMES, used: GAMES, differ: 0, by: stamp(l, row) }]))));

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
		const b = { space: 'final', status: 'scored', scored: '1', count: 20000, games: 19610, identical: 19610, toolErrors: 0, showdownCrashes: 390 };
		return state(b) !== 'failed' || percent(b) !== '98.05%' ? `${percent(b)}, ${state(b)}` : null;
	},
	'runs at the same time never share games, and a score is never replaced': () => scratch(async dir => {
		const go = code => new Promise(resolve => {
			execFile(process.execPath, ['-e', `const l = require(${JSON.stringify(path.join(__dirname, 'ledger.js'))}); ${code}`], { env: { ...process.env, ALLGENS_LEDGER: `${dir}.jsonl` } }, (e, out) => resolve(e ? null : out.trim()));
		});
		const any = await Promise.all(Array.from({ length: 12 }, () => go("console.log(l.open({ row: 'x', space: 'dev', part: 'uniform', count: 10 }).from)")));
		if (any.includes(null) || new Set(any).size !== 12) return `12 runs got games ${any}`;
		const same = await Promise.all(Array.from({ length: 6 }, () => go("l.open({ row: 'x', space: 'dev', part: 'uniform', from: 5000, count: 10 })")));
		if (same.filter(x => x !== null).length !== 1) return `${same.filter(x => x !== null).length} runs took the same games`;
		const scores = [await go("l.scored('x-dev-uniform-5000', { identical: 1 })"), await go("l.scored('x-dev-uniform-5000', { identical: 10 })"), await go("console.log(l.batches().find(b => b.from === 5000).identical)")];
		return scores[0] === null || scores[1] !== null || scores[2] !== '1' ? `a second score: ${scores}` : null;
	}),
	'a final has keys nobody can know before it is opened': () => scratch(dir => {
		const go = part => execFileSync(process.execPath, ['-e', `const l = require(${JSON.stringify(path.join(__dirname, 'ledger.js'))}); console.log(l.prefix(l.open({ row: 'x', space: 'final', part: '${part}', count: 10, engine: 'e' })))`],
			{ env: { ...process.env, ALLGENS_LEDGER: `${dir}.jsonl`, ALLGENS_NEED: '10' }, encoding: 'utf8' }).trim();
		const keys = ['uniform', 'mechanics'].map(go);
		if (!keys.every(k => /^x\|final\|\w+\|[0-9a-f]{16}\|$/.test(k)) || keys[0].slice(-17) === keys[1].slice(-17)) return keys.join(' ');
		const replay = spawnSync(process.execPath, [path.join(__dirname, '../allgens.js'), 'replay', 'gen9singles-final-uniform-999999999', '999999999'], { encoding: 'utf8' });
		return replay.status && /no batch/.test(replay.stderr) ? null : `replay plays a final game nobody has taken: ${replay.stderr}`;
	}),
	'a failed final can not be voided, repeated or hidden': () => scratch(dir => {
		const env = { ...process.env, ALLGENS_LEDGER: `${dir}.jsonl`, ALLGENS_NEED: '100' };
		const go = code => {
			const r = spawnSync(process.execPath, ['-e', `const l = require(${JSON.stringify(path.join(__dirname, 'ledger.js'))}); ${code}`], { env, encoding: 'utf8' });
			return r.status ? /Error: (.*)/.exec(r.stderr)[1] : '';
		};
		// Commits of this repository: b changed the engine after a, and `still` only a comment in it after b.
		const [b, a, still] = ['f37d33fb', 'f37d33fb~1', 'b7d9c679'].map(x => execFileSync('git', ['-C', __dirname, 'rev-parse', x], { encoding: 'utf8' }).trim());
		const open = (space, engine, count = 100, game = 7) => `const b = l.open({ row: 'x', space: '${space}', part: 'uniform', count: ${count}, engine: '${engine}', showdown: 'p', dist: 'd', version: 'v', pool: 'o', fixes: ${game === null ? null : `{ batch: 'x-final-uniform-0', game: ${game} }`} });`;
		const play = (space, engine, identical) => go(`${open(space, engine)} l.scored(b.batch, { games: 100, identical: ${identical}, missed: [3, 7] })`);
		const steps = [
			['a final of another size', () => go(open('final', a, 50)), /has 100 games/], ['the first final', () => play('final', a, 80), /^$/],
			['voiding it', () => go("l.voided('x-final-uniform-0', 'no')"), /never voided/], ['a second on the same engine', () => play('final', a, 100), /first final counts/],
			['one on a newer engine on which no missed game matches', () => go(open('final', b, 100, null)), /none of the games it missed/], ['one that names a game that was no miss', () => go(open('final', b, 100, 4)), /none of the games it missed/],
			['one on a newer engine without a development batch', () => play('final', b, 100), /development batch/],
			['a development batch with 13 misses', () => play('dev', b, 87), /^$/], ['a final after that', () => play('final', b, 100), /development batch/],
			['a clean development batch', () => play('dev', b, 88), /^$/], ['a final after that', () => go(open('final', b)), /^$/],
			['another while it is unfinished', () => play('final', b, 100), /unfinished/],
			['its score', () => go("l.scored('x-final-uniform-100', { games: 100, identical: 50, missed: [107] })"), /^$/],
			['a clean development batch on a commit that only changes a comment', () => play('dev', still, 100), /^$/], ['a final on it', () => play('final', still, 100), /changes the engine's code/],
		];
		for (const [name, step, right] of steps) {
			const said = step();
			if (!right.test(said)) return `${name}: ${said || 'allowed'}`;
		}
		fs.appendFileSync(`${dir}.jsonl`, `${JSON.stringify({ event: 'void', batch: 'x-final-uniform-0', why: 'by hand' })}\n`);
		const seen = execFileSync(process.execPath, ['-e', `const f = require(${JSON.stringify(path.join(__dirname, 'finals.js'))}), l = require(${JSON.stringify(path.join(__dirname, 'ledger.js'))}); console.log(f.finalsOf(l.batches(), 'x', 'uniform').map(b => b.attempt + b.state).join())`], { env, encoding: 'utf8' }).trim();
		return seen === '1failed,2failed' ? null : `the finals listed are ${seen}`;
	}),
	'a tool error in a final is one miss, and its causes stay sealed': row => scratch(async dir => {
		const salt = '00112233';
		const passes = watchPasses(dir);
		const s = await runFinal({ onWorker: passes.watch, row, prefix: `${row}|selfcheck|`, from: 0, count: 6, command: [process.execPath, '-e', 'process.exit(1)'], dir, jobs: 2, quiet: true, options: { part: 'mechanics', breakAt: 3 } }, salt);
		if (s.games !== 6 || s.toolErrors !== 1 || s.refused !== 5 || s.coverageErrors !== 1) return `${s.games} games, ${s.toolErrors} tool errors, ${s.refused} refused, ${s.coverageErrors} without coverage`;
		passes.write(salt);
		if (fs.readFileSync(path.join(dir, 'unrepeated.json'), 'utf8') !== '[3]') return 'the game without coverage was not recorded';
		const text = fs.readdirSync(dir, { recursive: true, withFileTypes: true }).filter(e => e.isFile()).map(e => {
			const data = fs.readFileSync(path.join(e.parentPath, e.name));
			return data[0] === 0x1f && data[1] === 0x8b ? zlib.gunzipSync(data).toString() : data.toString('latin1');
		}).join('\n');
		if (/refused: exit|"bucket"|\|request\||planted/.test(text)) return 'its causes are there to read';
		return readResults(dir, salt).filter(r => /refused/.test(r.bucket)).length === 5 ? null : 'the seal does not open';
	}),
	'scenarios only count when they had an effect, in a run on this file': () => {
		const { all } = table('gen1singles', { file: { header: { showdown: PIN, formats: {} }, scenarios: [], sha: 'x' }, status: {} });
		const scenarios = all.map((t, i) => ({ t, r: 'gen1singles', p: i ? 3 : 1 }));
		const count = (list, st, names = []) => {
			const t = table('gen1singles', { list: names, games: inOrder(names), file: { header: { showdown: PIN, formats: {} }, scenarios: list, sha: 'x' }, status: { gen1: { engine: 'e', file: 'x', ran: list.length, failing: '', ...st } } });
			return t.engine ? t.pass.length : 0;
		};
		const cases = [[all.length - 1, count(scenarios), 'one without an effect'], [0, count(scenarios, { file: 'y' }), 'another file'], [0, count(scenarios, { ran: 0 }), 'none ran'], [0, count([]), 'no scenarios'], [0, count(scenarios, { engine: null }), 'no engine commit'],
			[all.length, count(scenarios, {}, [{ name: all[0], rows: ['gen1singles'] }]), 'one without an effect, listed'], [all.length - 1, count(scenarios, {}, [{ name: all[0], rows: ['gen2singles'] }]), 'one listed for another row'],
			[all.length - 1, count(scenarios, { failing: all[0] }, [{ name: all[0], rows: ['gen1singles'] }]), 'one listed that fails']];
		const wrong = cases.find(([right, got]) => right !== got);
		if (wrong) return `${wrong[1]} count, not ${wrong[0]}: ${wrong[2]}`;
		const none = spawnSync(process.execPath, [path.join(__dirname, 'gate.js'), '--engine', process.execPath, '--sets', 'gen1', '--match', 'move:nosuchmove'], { encoding: 'utf8' });
		return none.status && /no scenario ran/.test(none.stderr) ? null : 'the gate passes without running anything';
	},
	'a game that ran out of time still misses, wherever that was, and a crash only at the same write': () => {
		const at = (kind, write) => ({ failure: { kind, text: '', write } });
		const said = [missedGames.still(at('timeout', 3), at('timeout', 9), {}), missedGames.still(at('crash', 3), at('crash', 9), {}), missedGames.still(at('crash', 3), at('crash', 3), {}), missedGames.still(at('timeout', 3), at('crash', 3), {})].join();
		return said === 'misses,unsure,misses,unsure' ? null : said;
	},
	'a coverage pass played again is compared with the first, and only its own result is': () => throwaway(({ env, dir, open }) => {
		const b = open({ row: 'gen1singles', part: 'uniform', engine: 'e'.repeat(40) });
		const lib = f => JSON.stringify(path.join(__dirname, f));
		const first = path.join(dir, 'repeat', b.batch);
		const made = execFileSync(process.execPath, ['-e', `const l = require(${lib('ledger.js')}); const b = l.batches()[0];
			require(${lib('batch.js')}).runGames({ row: b.row, prefix: l.prefix(b), from: b.from, count: b.count, command: null, dir: ${JSON.stringify(first)}, jobs: 2, quiet: true, options: { part: b.part, coverageOnly: true, seal: b.salt } }).then(() => { l.scored(b.batch, { games: b.count, identical: b.count }); console.log(b.count); })`], { env, encoding: 'utf8' }).trim();
		const stub = path.join(dir, 'unraid-run');
		fs.writeFileSync(stub, '#!/bin/sh\nexit 1\n', { mode: 0o755 });
		const again = (...more) => {
			const r = spawnSync(process.execPath, [path.join(__dirname, '../allgens.js'), 'repeat', b.batch, '--jobs', '2', ...more], { env: { ...env, ALLGENS_LOCKED: '1', ALLGENS_UNRAID: stub }, encoding: 'utf8' });
			return `${r.status} ${r.stdout}${r.stderr}`;
		};
		const fine = again();
		if (!fine.startsWith(`0 ${b.batch}: 0 of ${made} games differ`)) return fine.slice(-400);
		// The folder of that run is still there when the next one fails.
		const lost = again('--where', 'unraid');
		if (!/^1 [^]*did not come back/.test(lost)) return `after a run that failed: ${lost.slice(-400)}`;
		const text = fs.readFileSync(env.ALLGENS_LEDGER, 'utf8');
		fs.writeFileSync(env.ALLGENS_LEDGER, text.replace(/"pool":"\w+"/, '"pool":"x"'));
		return /was opened with pool x/.test(again()) ? null : 'it was played with another pool';
	}),
	'probes and development batches are scored without the recorder, which only adds the coverage': () => throwaway(({ env, dir, engine }) => {
		engine('here');
		for (const args of [['probe', 'gen1singles', '--part', 'mechanics'], ['batch', 'gen1singles', '--part', 'mechanics']]) {
			const r = spawnSync(process.execPath, [path.join(__dirname, '../allgens.js'), ...args, '--count', '6', '--jobs', '2', '--engine', path.join(dir, 'engine-here')], { env, encoding: 'utf8' });
			const at = fs.readdirSync(path.join(dir, 'cache/batches')).filter(d => d.includes(args[0] === 'probe' ? '-probe-' : '-dev-')).map(d => path.join(dir, 'cache/batches', d))[0];
			if (r.status || !at) return `${args[0]}: ${r.stdout}${r.stderr}`.slice(-400);
			const [s, c] = ['summary.json', 'coverage.json'].map(f => JSON.parse(fs.readFileSync(path.join(at, f), 'utf8')));
			if (s.options.handlers || s.options.lines || s.identical !== 6) return `${args[0]}: ${JSON.stringify(s.options)}, ${s.identical} identical`;
			if (s.coverageErrors !== 0 || !Object.keys(c.handlers || {}).length) return `${args[0]}: no handlers in its coverage`;
			if (fs.readFileSync(path.join(at, 'unrepeated.json'), 'utf8') !== '[]') return `${args[0]}: games did not repeat`;
		}
		return null;
	}),
	'the comparison of random generators finds one draw too many, and an engine that gives up': async () => {
		const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'allgens-seeds-'));
		try {
			// Showdown itself in the engine's place: as it is, with one more draw after the last input, and refusing input 5.
			const fake = kind => {
				const file = path.join(dir, kind);
				fs.writeFileSync(file, `#!${process.execPath}
const { PRNG } = require(${JSON.stringify(path.join(PS_DIR, 'dist/sim/prng'))});
const { showdownSeeds } = require(${JSON.stringify(path.join(__dirname, 'seeds.js'))});
let game = [];
require('readline').createInterface({ input: process.stdin }).on('line', l => {
	if (l) return void game.push(l);
	const said = showdownSeeds(game);
	game = [];
	if ('${kind}' === 'late') { const p = new PRNG(said[said.length - 1]); p.random(); said[said.length - 1] = p.getSeed(); }
	if ('${kind}' === 'refuses') said.fill('!', 5);
	console.log(said.join('\\n'));
});
`, { mode: 0o755 });
				return checkSeeds({ row: 'gen1singles', part: 'mechanics', from: 0, count: 4, command: file, jobs: 2 });
			};
			const [same, late, refuses] = [await fake('same'), await fake('late'), await fake('refuses')];
			if (same.differ.length) return `Showdown differs from itself: ${JSON.stringify(same.differ[0])}`;
			if (late.differ.length !== 4 || !late.differ.every(d => d.last && d.ahead === 1)) return `a late draw: ${JSON.stringify(late.differ)}`;
			if (refuses.differ.length !== 4 || !refuses.differ.every(d => d.write === 5)) return `a refusal: ${JSON.stringify(refuses.differ)}`;
			return null;
		} finally {
			fs.rmSync(dir, { recursive: true, force: true });
		}
	},
	'the generator program is never taken for an engine': () => throwaway(({ env, dir, engine }) => {
		const engines = path.join(dir, 'cache/engine');
		fs.mkdirSync(engines);
		for (const [name, info] of [['a', {}], ['a-seeds', { seeds: true }]]) {
			engine(name, info);
			fs.renameSync(path.join(dir, `engine-${name}`), path.join(engines, `${name}-${process.platform}`));
		}
		const probe = (...more) => spawnSync(process.execPath, [path.join(__dirname, '../allgens.js'), 'probe', 'gen1singles', '--part', 'mechanics', '--count', '2', '--jobs', '1', ...more], { env, encoding: 'utf8' });
		const found = probe('--engine', `a-${process.platform}`);
		if (found.status) return `by name: ${found.stderr.slice(-300)}`;
		const named = probe('--engine', `a-seeds-${process.platform}`);
		if (!named.status || !named.stderr.includes('not an engine')) return `named: ${named.status} ${named.stderr.slice(-300)}`;
		return unfit({ engine: { seeds: true, dex: DEX }, dex: DEX }) ? null : 'a final could be played on it';
	}),
	'an engine is taken by name or by the exact commit of the checkout, never another one': () => throwaway(({ env, dir }) => {
		// A small checkout of its own, with this tool in it, so that the engine code there can be changed and committed.
		const [repo, engines] = [path.join(dir, 'repo'), path.join(dir, 'cache/engine')];
		const git = (...a) => execFileSync('git', ['-C', repo, '-c', 'user.name=x', '-c', 'user.email=x', ...a], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
		fs.mkdirSync(path.join(repo, 'crates'), { recursive: true });
		fs.mkdirSync(path.join(repo, 'docs/accuracy'), { recursive: true });
		fs.cpSync(path.join(__dirname, '..'), path.join(repo, 'tools/allgens'), { recursive: true });
		git('init', '-q');
		const commit = text => {
			fs.writeFileSync(path.join(repo, 'crates/x.rs'), text);
			git('add', 'crates', 'tools');
			git('commit', '-qm', text);
			return git('rev-parse', 'HEAD');
		};
		const put = (sha, seeds = false) => {
			const at = path.join(engines, `${sha.slice(0, 12)}${seeds ? '-seeds' : ''}-${process.platform}`);
			fs.mkdirSync(at, { recursive: true });
			fs.writeFileSync(path.join(at, 'vgc'), `#!/bin/sh\nexec '${PS[0]}' '${PS[1]}'\n`, { mode: 0o755 });
			fs.writeFileSync(path.join(at, 'engine.json'), JSON.stringify({ ...(seeds ? { seeds: true } : {}), commit: sha, dirty: false, dex: DEX, from: 'git archive', sha256: createHash('sha256').update(fs.readFileSync(path.join(at, 'vgc'))).digest('hex') }));
			return path.basename(at);
		};
		const go = (...args) => {
			const r = spawnSync(process.execPath, [path.join(repo, 'tools/allgens/allgens.js'), ...args], { env: { ...env, PS_DIR }, encoding: 'utf8' });
			return { ok: r.status === 0, out: r.stdout, err: r.stderr, first: r.stdout.split('\n')[0] };
		};
		const small = ['--count', '2', '--jobs', '1'];
		const all = {
			probe: ['probe', 'gen1singles', '--part', 'mechanics', ...small], batch: ['batch', 'gen1singles', '--part', 'mechanics', ...small],
			final: ['batch', 'gen1singles', '--space', 'final', '--part', 'mechanics', '--count', '40', '--jobs', '1'], gate: ['scenarios', 'gate', 'clauses', '--jobs', '2'], seeds: ['seeds', 'gen1singles', ...small],
		};
		const old = commit('one');
		const other = put(old);
		const otherSeeds = put(old, true);
		const now = commit('two');
		for (const [name, args] of Object.entries(all)) {
			const r = go(...args);
			if (r.ok || !r.err.includes(now.slice(0, 12)) || !r.err.includes(name === 'seeds' ? otherSeeds : other)) return `${name} without a build of the commit: ${r.ok ? 'it played' : r.err.slice(-300)}`;
			const wrong = go(...args, '--engine', 'nosuch');
			if (wrong.ok || !wrong.err.includes('no engine nosuch')) return `${name} with a wrong name: ${wrong.err.slice(-300)}`;
		}
		if (fs.existsSync(env.ALLGENS_LEDGER)) return 'a batch was opened';
		put(now);
		for (const [args, sha] of [[all.probe, now], [all.batch, now], [all.gate, now], [[...all.batch, '--engine', other], old]]) {
			const r = go(...args);
			if (!r.first.startsWith(`engine ${sha}`)) return `${args[0]}: its first line is ${r.first} ${r.err.slice(-300)}`;
			if (!r.out.split('\n').some(l => /identical|%\)| pass /.test(l) && l.includes(`on engine ${sha.slice(0, 12)}`))) return `${args[0]}: a result without the engine: ${r.out.slice(-300)}`;
		}
		fs.writeFileSync(path.join(repo, 'crates/x.rs'), 'three');
		const dirty = go(...all.probe);
		return !dirty.ok && /not committed/.test(dirty.err) ? null : `uncommitted changes: ${dirty.err.slice(-300)}`;
	}),
	'a Linux build of uncommitted files has a name that unraid-run takes, and a failed build fails': () => throwaway(({ env, dir }) => {
		const [repo, fake] = [path.join(dir, 'repo'), path.join(dir, 'unraid-run')];
		const git = (...a) => execFileSync('git', ['-C', repo, '-c', 'user.name=x', '-c', 'user.email=x', ...a], { stdio: 'ignore' });
		fs.mkdirSync(path.join(repo, 'crates'), { recursive: true });
		git('init', '-q');
		fs.writeFileSync(path.join(repo, 'crates/x.rs'), 'one');
		git('add', '.');
		git('commit', '-qm', 'one');
		fs.writeFileSync(path.join(repo, 'crates/x.rs'), 'two');
		const go = exit => {
			// The rule is NAME in unraid-run. A build that works gives back a binary and the hashes of the dex files.
			fs.writeFileSync(fake, `#!${process.execPath}
const [name, src] = process.argv.slice(2);
if (name === '--clean') process.exit(0);
if (!/^[a-z0-9][a-z0-9-]{0,40}$/.test(name)) { console.error('bad name ' + name); process.exit(2); }
if (${exit}) process.exit(${exit});
require('fs').writeFileSync(src + '/built', 'x');
require('fs').writeFileSync(src + '/dex-hashes', 'a b\\n'.repeat(20));
`, { mode: 0o755 });
			return spawnSync(process.execPath, [path.join(__dirname, '../allgens.js'), 'build', '--src', repo, '--where', 'unraid'], { env: { ...env, ALLGENS_UNRAID: fake }, encoding: 'utf8' });
		};
		const broke = go(101);
		if (broke.status === 0 || fs.existsSync(path.join(dir, 'cache/engine'))) return `a failed build: exit ${broke.status}`;
		const good = go(0);
		return good.status || !/-dirty-[0-9a-f]{8}-linux/.test(good.stdout) ? `exit ${good.status}: ${good.stderr.slice(-300)}` : null;
	}),
	'the generator check goes on after a game that hangs or ends the program': async () => {
		const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'allgens-seeds-'));
		try {
			const file = path.join(dir, 'x');
			fs.writeFileSync(file, `#!${process.execPath}
let n = 0;
require('readline').createInterface({ input: process.stdin }).on('line', l => {
	if (l === 'die') process.exit(3);
	if (l && l !== 'hang') n++;
	if (!l) { console.log(Array(n).fill('ok').join('\\n')); n = 0; }
	if (l === 'hang') while (true);
});
`, { mode: 0o755 });
			const r = reader(file, 1500);
			const said = [];
			for (const g of [['a', 'b'], ['a', 'hang'], ['a'], ['a', 'die'], ['a', 'b']]) said.push((await r.read(g)).join());
			r.end();
			const want = ['ok,ok', '!no answer in 1.5 s,!no answer in 1.5 s', 'ok', '!it ended with exit 3,!it ended with exit 3', 'ok,ok'];
			return said.join(';') === want.join(';') ? null : said.join(';');
		} finally {
			fs.rmSync(dir, { recursive: true, force: true });
		}
	},
	'scenarios that plain Showdown does not repeat never get into a set': async () => {
		const set = 'clauses';
		const before = fs.readFileSync(fileOf(set));
		const fails = async (make, options) => {
			try {
				await drafted([set], 4, make, options);
			} catch (e) {
				return e.message;
			}
			return null;
		};
		const wrong = await fails(() => {
			const { header, scenarios } = load(set);
			scenarios[0].h = `${scenarios[0].h[0] === '0' ? '1' : '0'}${scenarios[0].h.slice(1)}`;
			store(set, header, scenarios);
		});
		fs.rmSync(path.join(CACHE, 'rejected', path.basename(fileOf(set))), { force: true });
		const none = await fails(() => {}, { all: true });
		const right = await fails(() => {
			const { header, scenarios } = load(set);
			store(set, header, scenarios);
		}, { all: true });
		if (!wrong || !wrong.includes('1 of')) return `a wrong scenario: ${wrong}`;
		if (!none || !none.includes('nothing was recorded')) return `no draft: ${none}`;
		if (right) return `the same set again: ${right}`;
		if (fs.existsSync(draftOf(set))) return 'a draft was left behind';
		return fs.readFileSync(fileOf(set)).equals(before) ? null : 'the set changed';
	},
	'an unraid mine that broke off changes no set': async () => {
		const set = 'clauses';
		const before = fs.readFileSync(fileOf(set));
		const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'allgens-'));
		try {
			const mine = (exit, brings) => {
				const fake = path.join(dir, 'unraid-run');
				fs.writeFileSync(fake, `#!${process.execPath}
const [name, stage, ...rest] = process.argv.slice(2);
if (name === '--clean') process.exit(0);
if (${brings}) for (const [i, a] of rest.entries()) if (a === '--get') require('fs').copyFileSync(${JSON.stringify(fileOf(set))}, stage + '/' + rest[i + 1]);
process.exit(${exit});
`, { mode: 0o755 });
				const r = spawnSync(process.execPath, [path.join(__dirname, '../allgens.js'), 'scenarios', 'mine', set, '--where', 'unraid', '--jobs', '4'], { env: { ...process.env, ALLGENS_UNRAID: fake }, encoding: 'utf8' });
				return { status: r.status, said: `${r.stdout}${r.stderr}`, same: fs.readFileSync(fileOf(set)).equals(before) && !fs.existsSync(draftOf(set)) };
			};
			const [cut, empty, good] = [mine(3, true), mine(0, false), mine(0, true)];
			if (!cut.status || !cut.said.includes('are not taken') || !cut.same) return `exit 3: ${cut.status} ${cut.said.slice(-300)}`;
			if (!empty.status || !empty.said.includes('nothing was recorded') || !empty.same) return `nothing back: ${empty.status} ${empty.said.slice(-300)}`;
			return good.status || !good.same ? `a good one: ${good.status} ${good.said.slice(-300)}` : null;
		} finally {
			fs.rmSync(dir, { recursive: true, force: true });
		}
	},
	'the scoreboard and SCENARIOS.md show a failing scenario that no row needs': () => {
		const file = load('gen9');
		const extra = file.scenarios.find(s => s.t.startsWith('line:') && s.r === 'gen9singles').t;
		const run = failing => table('gen9singles', { file, status: { gen9: { engine: 'e'.repeat(40), file: file.sha, ran: file.scenarios.length, failing } } });
		const [bad, good] = [run(extra), run('')];
		if (good.handlersFail.length || good.handlersPass !== good.handlers) return 'a clean run shows a failure';
		return bad.handlersFail.join() === extra && bad.handlersPass === good.handlers - 1 && bad.pass.length === good.pass.length ? null : `${bad.handlersFail.join()} ${bad.handlersPass}/${bad.handlers}`;
	},
	'pruning never takes the misses of a development batch nobody has read': () => throwaway(({ env, dir, open }) => {
		const at = (id, ...more) => path.join(dir, 'cache/batches', id, ...more);
		const batch = (row, space, missed = true) => {
			const b = open({ row, part: 'uniform', space, batch: `${row}-${space}-uniform-0`, engine: 'e'.repeat(40) });
			fs.mkdirSync(at(b.batch, 'misses'), { recursive: true });
			fs.writeFileSync(at(b.batch, 'summary.json'), '{}');
			fs.writeFileSync(at(b.batch, 'results.jsonl'), '');
			if (missed) fs.writeFileSync(at(b.batch, 'misses', '1.json.gz'), 'x'.repeat(1000));
			return b.batch;
		};
		const [fresh, half, seen, none, final] = [batch('gen1singles', 'dev'), batch('gen5singles', 'dev'), batch('gen2singles', 'dev'), batch('gen3singles', 'dev', false), batch('gen4singles', 'final')];
		const [voided, sealed, copied] = [batch('gen6singles', 'dev'), batch('gen7singles', 'final'), batch('gen8singles', 'final')];
		for (const id of [sealed, copied]) fs.writeFileSync(at(id, 'results.sealed'), id);
		const kept = id => path.join(dir, 'finals-results', id);
		fs.mkdirSync(kept(copied), { recursive: true });
		fs.copyFileSync(at(copied, 'results.sealed'), path.join(kept(copied), 'results.sealed'));
		fs.appendFileSync(env.ALLGENS_LEDGER, `${JSON.stringify({ event: 'void', batch: voided, why: 'x', at: new Date().toISOString() })}\n`);
		const go = (...args) => spawnSync(process.execPath, [path.join(__dirname, '../allgens.js'), ...args], { env, encoding: 'utf8' });
		const reads = [[seen, 3], [half, 1]].map(([batch, days]) => `${JSON.stringify({ event: 'read', batch, at: new Date(Date.now() - days * 86_400_000).toISOString() })}\n`);
		fs.appendFileSync(env.ALLGENS_LEDGER, reads.join(''));
		const cut = go('clean', '--to', '0');
		if (cut.status) return cut.stderr.slice(-300);
		if (!fs.existsSync(at(fresh, 'misses', '1.json.gz')) || !fs.existsSync(at(fresh, 'summary.json'))) return 'the unread one is gone';
		if (!fs.existsSync(at(half, 'misses', '1.json.gz'))) return 'the one somebody is reading is gone';
		if (!fs.existsSync(at(sealed, 'results.sealed'))) return 'a final without a copy is gone';
		if (/more than its/.test(cut.stderr) || !cut.stderr.includes(sealed) || !cut.stderr.includes(fresh)) return `it does not say what it kept: ${cut.stderr}`;
		for (const id of [seen, none, final, voided, copied]) if (fs.existsSync(at(id))) return `${id} is still there`;
		const all = go('clean', '--all');
		if (!all.status || !fs.existsSync(at(fresh, 'misses', '1.json.gz'))) return '--all took the unread one';
		const early = go('clean', '--all', '--unread');
		if (!early.status || !fs.existsSync(at(sealed, 'results.sealed'))) return '--all --unread took a final without a copy';
		fs.cpSync(at(sealed), kept(sealed), { recursive: true });
		// What is kept does not count: 2 MB of it, and a newer batch that fits the limit by itself.
		fs.writeFileSync(at(fresh, 'misses', '2.json.gz'), 'x'.repeat(2e6));
		const newer = batch('gen9singles', 'dev', false);
		const roomy = go('clean', '--to', '1');
		if (!fs.existsSync(at(newer)) || !fs.existsSync(at(fresh, 'misses', '2.json.gz'))) return 'kept misses pushed out a newer batch';
		if (!/2 MB, more than its 1, because it keeps misses/.test(roomy.stderr)) return `no warning: ${roomy.stderr}`;
		const gone = go('clean', '--all', '--unread');
		return gone.status || fs.existsSync(at(fresh)) ? `--all --unread left it: ${gone.stderr.slice(-300)}` : null;
	}),
	'the recorder does not make a berry count as eaten': () => {
		// Flung at a Pokemon with Belch, a berry without an effect leaves Belch disabled.
		const code = `const { BattleStream, Teams } = require(${JSON.stringify(path.join(__dirname, 'ps.js'))});
			if (process.argv[1]) new (require(${JSON.stringify(path.join(__dirname, 'handlers.js'))}).Recorder)(require(${JSON.stringify(path.join(__dirname, 'rows.js'))}).loadRow('gen8singles'));
			const mon = (species, item, moves) => Teams.pack([{ name: species, species, ability: 'No Ability', item, moves, nature: 'Serious', evs: { hp: 252 }, ivs: {}, level: 100 }]);
			const stream = new BattleStream({ keepAlive: true });
			stream.push = () => {};
			for (const w of ['>start {"formatid":"gen8customgame","seed":"1,2,3,4"}', '>player p1 ' + JSON.stringify({ name: 'a', team: mon('Croagunk', 'Belue Berry', ['fling']) }), '>player p2 ' + JSON.stringify({ name: 'b', team: mon('Snorlax', '', ['belch', 'splash']) }), '>p1 team 1', '>p2 team 1', '>p1 move 1', '>p2 move 2']) stream.write(w);
			console.log(stream.battle.turn, stream.battle.log.some(l => l.includes('Belue Berry')), stream.battle.sides[1].activeRequest.active[0].moves[0].disabled);`;
		const [plain, recorded] = ['', '1'].map(x => execFileSync(process.execPath, ['-e', code, x], { encoding: 'utf8' }).trim());
		return plain === '2 true true' && recorded === plain ? null : `plain: ${plain}, recorded: ${recorded}`;
	},
	'a stand-in shows an effect, however the move or ability has it': () => {
		// In code, in a condition of its own, and in plain data.
		const same = ['move:wish', 'move:trickroom', 'move:gravity', 'move:raindance', 'move:recover', 'move:uturn', 'move:stealthrock', 'ability:intimidate', 'ability:healer'].filter(x => !standIn('gen8singles', x, { count: 100, enough: 1 }).differ);
		return same.length ? `nothing differs without ${same.join(', ')}` : null;
	},
	'a listed name only counts with its games against a stand-in': () => {
		const l = { name: 'ability:runaway', reason: 'nothing', rows: ['gen3singles'] };
		const file = { header: { showdown: PIN, formats: {} }, scenarios: [{ t: l.name, r: 'gen3singles', p: 1 }], sha: 'x' };
		const count = (change, entry = l) => table('gen3singles', { file, status: {}, list: [entry], games: Object.fromEntries(Object.entries(inOrder([l])).map(([k, g]) => [k, k.endsWith('ties') ? { ...g, ...change } : g])) }).listed.length;
		if (!count({})) return 'it does not count with them';
		const wrong = Object.entries({ 'too few': count({ used: GAMES - 1 }), 'one that differs': count({ differ: 1 }), 'other code': count({ by: 'x' }), 'no word of the code': count({ by: undefined }), 'another entry': count({}, { ...l, reason: 'fails', code: 'x' }) }).find(([, n]) => n);
		if (wrong) return `it counts with ${wrong[0]}`;
		// Nor does it count by what another row of its set showed.
		const elsewhere = { list: [{ name: 'move:afteryou', rows: ['champnd'] }], games: {}, status: {}, file: { header: { showdown: PIN, formats: {} }, scenarios: [{ t: 'move:afteryou', r: 'champnddraft', p: 3 }], sha: 'x' } };
		const t = table('champnd', elsewhere);
		if (t.shown.length || t.idle.length !== 1) return `without its games it counts by another row's scenario: ${t.shown.length}`;
		return stamp(l, 'gen3singles') === stamp(l, 'gen4singles') ? 'the row makes no difference to its proof' : null;
	},
	'every listed name is proven to have no effect in its rows, and others are not taken': () => {
		const wrong = proveListed();
		if (wrong.length) return wrong[0];
		const entry = (name, reason, rows, more) => ({ name, reason, rows, why: 'x', ...more });
		const bad = [entry('ability:pickup', 'nothing', ['gen3singles']), entry('ability:levitate', 'nothing', ['gen4singles']), entry('ability:stench', 'nothing', ['gen5singles']), entry('ability:runaway', 'nothing', ['gen2singles']),
			entry('move:followme', 'fails', ['gen9doubles'], { code: 'return this.activePerHalf > 1;' }), entry('move:followme', 'fails', ['champnddraft'], { code: 'return this.activePerHalf > 1;' }), entry('move:followme', 'fails', ['gen8singles'], { code: 'return this.activePerHalf > 1;' }), entry('ability:lightningrod', 'event', ['gen5singles'], { event: 'RedirectTarget', code: 'if (this.battle.activePerHalf > 1 && !move.tracksTarget) {' }), entry('ability:lightningrod', 'event', ['gen4doubles'], { event: 'RedirectTarget', code: 'if (this.battle.activePerHalf > 1 && !move.tracksTarget) {' }), entry('ability:sturdy', 'event', ['gen4singles'], { event: 'TryHit', code: 'x' }), entry('ability:battery', 'fails', ['gen7singles'], { code: 'attacker !== this.effectState.target' }), entry('ability:powerspot', 'fails', ['gen8singles'], { code: 'attacker !== this.effectState.target' }), entry('move:followme', 'fails', ['gen7singles'], { code: 'return this.activePerHalf > 1;' }), entry('move:tackle', 'fails', ['champnd'], { code: 'target: adjacentAlly' }), entry('ability:flowerveil', 'fails', ['champnd'], { code: 'adjacentAllies' })];
		const taken = bad.find(l => !proveListed([l]).length);
		return taken ? `${taken.name} was taken for ${taken.rows}` : null;
	},
	'no legal team can have the names a row does not need, and others are not taken': () => {
		const wrong = proveImpossible();
		if (wrong.length) return wrong[0];
		const five = [...new Set(IMPOSSIBLE.map(l => l.name.split(':')[1]))];
		const known = require('../impossible.json').writes;
		const bad = [
			['an ability to start with', proof('champnd', ['waterabsorb']), /^the validator lets/],
			['one a forme gets in battle', proof('champnd', ['terashell']), /Terapagos-Terastal/],
			['one of a Mega', proof('champnddraft', ['deltastream']), /is a Mega/],
			['a row that can Terastallize', proof('gen9singles', five), /can Terastallize/],
			['a place left out', proof('champnd', five, { list: known.slice(1) }), /is not explained/],
			['a place that is not there', proof('champnd', five, { list: [...known, ['sim/battle.js', 'x', 'x']] }), /no such line/],
			['a place without a reason', proof('champnd', five, { list: known.map((k, i) => (i ? k : [k[0], k[1], ''])) }), /is not explained/],
			['what games of a row that can Terastallize show', watch('gen9singles', five), / has (embodyaspect|teraformzero)/],
		];
		const taken = bad.find(([, p, why]) => !p.wrong.some(w => why.test(w)));
		if (taken) return `${taken[0]} is taken: ${taken[1].wrong[0]}`;
		// One place less, and the proof exempts nothing.
		const empty = { header: { showdown: PIN, formats: {} }, scenarios: [], sha: 'x' };
		const without = table('champnd', { file: empty, status: {}, places: known.slice(1) });
		if (without.impossible.length || without.all.length !== targets(loadRow('champnd')).length) return `a proof that fails still exempts ${without.impossible}`;
		// They are out of what the row needs, and nothing else is.
		for (const row of ['champnd', 'champnddraft', 'gen9singles']) {
			const t = table(row, { file: empty, status: {} });
			const mine = IMPOSSIBLE.filter(l => l.rows.includes(row)).map(l => l.name);
			if ([...t.all, ...mine].sort().join() !== targets(loadRow(row)).sort().join() || t.impossible.join() !== mine.join()) return `${row} needs ${t.all.length}, without ${t.impossible}`;
		}
		return null;
	},
	'finishing a final asks what opening one does, and only takes that batch\'s own result': () => {
		// Through the real commands, with a final opened on this engine commit.
		const attempt = ({ info = {}, unraid = 'exit 1', leftover }) => throwaway(({ env, dir, open, engine }) => {
			engine('linux', info);
			const b = open({ row: 'gen1singles', part: 'uniform', engine: 'e'.repeat(40) });
			const result = prefix => JSON.stringify({ prefix, from: 0, count: 40, games: 40, identical: 40, buckets: {} });
			const at = path.join(dir, 'cache/batches', b.batch);
			if (leftover) {
				fs.mkdirSync(at, { recursive: true });
				fs.writeFileSync(path.join(at, 'summary.json'), result(leftover === 'own' ? `gen1singles|final|uniform|${b.salt}|` : 'gen1singles|final|uniform|rehearsal|'));
				fs.writeFileSync(path.join(at, 'coverage.json'), '{}');
			}
			const stub = path.join(dir, 'unraid-run');
			fs.writeFileSync(stub, `#!/bin/sh\n[ "$1" = --clean ] && exit 0\n${unraid.replaceAll('RESULT', `mkdir -p "$2/.cache/allgens/batches/${b.batch}" && printf '%s' '${result('gen1singles|final|uniform|rehearsal|')}' > "$2/.cache/allgens/batches/${b.batch}/summary.json"`)}\n`, { mode: 0o755 });
			const r = spawnSync(process.execPath, [path.join(__dirname, '../allgens.js'), 'finish', b.batch, '--where', 'unraid', '--engine', path.join(dir, 'engine-linux')], { env: { ...env, ALLGENS_UNRAID: stub }, encoding: 'utf8' });
			const events = fs.readFileSync(env.ALLGENS_LEDGER, 'utf8').split('\n').filter(Boolean).map(JSON.parse).map(e => e.event);
			return { said: `${r.stdout}${r.stderr}`, events };
		});
		const dirty = attempt({ info: { dirty: true } });
		if (dirty.events.length > 1 || !/is for engine/.test(dirty.said)) return `a dirty engine: ${dirty.said.slice(0, 200)}`;
		const dex = attempt({ info: { dex: 'other' } });
		if (dex.events.length > 1 || !/other dex data/.test(dex.said)) return `other dex data: ${dex.said.slice(0, 200)}`;
		for (const [what, how] of Object.entries({ 'a leftover result with another salt': { leftover: 'rehearsal' }, 'a leftover result of its own': { leftover: 'own' }, 'the result of other games that came back': { unraid: 'RESULT' } })) {
			const { events, said } = attempt(how);
			if (events.includes('scored') || !events.includes('failed')) return `${what} was scored: ${events} ${said.slice(0, 300)}`;
		}
		return null;
	},
	'another final needs a saved missed game of the last one to match on the new engine': () => {
		const [b, a] = ['f37d33fb', 'f37d33fb~1'].map(x => execFileSync('git', ['-C', __dirname, 'rev-parse', x], { encoding: 'utf8' }).trim());
		const row = loadRow('gen1singles');
		const pool = prepare(row, loadPool(row));
		// Everything else is there: a newer engine with other code, and a clean development batch on it.
		const again = ({ missed = [3, 5], change = x => x, how = ['mac'], before, damage, old = '#!/bin/sh\nexit 1\n', failure = { kind: 'refused', text: 'exit 1: ', write: 0 }, hashes = true } = {}) => throwaway(({ env, open, score, engine, dir }) => {
			const first = open({ row: 'gen1singles', part: 'uniform', engine: a });
			const kept = {};
			for (const n of missed) {
				// Not the game that the tool would draw for this number today.
				const { writes, segments } = playGame(row, pool, `older tool|${n}`, gameOptions(row, pool, { part: 'uniform' }));
				const data = seal(zlib.gzipSync(JSON.stringify({ writes, showdown: change(segments, n), failure })), first.salt);
				const at = missedGames.at(env.ALLGENS_LEDGER, first.batch, n);
				fs.mkdirSync(path.dirname(at), { recursive: true });
				fs.writeFileSync(at, data);
				kept[n] = missedGames.sha(data);
				if (damage) damage(at, n, first.salt);
			}
			score(first, -20, { missed, ...(hashes ? { kept } : {}) });
			if (old) {
				fs.mkdirSync(path.join(env.ALLGENS_CACHE, 'engine'));
				fs.renameSync(path.dirname(engine('old', { commit: a }, old === 'fine' ? undefined : old)), path.join(env.ALLGENS_CACHE, 'engine', `${a.slice(0, 12)}-${process.platform}`));
			}
			const run = (...args) => spawnSync(process.execPath, [path.join(__dirname, '../allgens.js'), ...args], { env, encoding: 'utf8' });
			const words = before ? run(...before(first.batch)) : null;
			score(open({ row: 'gen1singles', part: 'uniform', engine: b, space: 'dev', batch: 'dev', salt: undefined }), 0);
			const vgc = engine('x', { commit: b });
			const r = run('batch', 'gen1singles', '--space', 'final', '--part', 'uniform', '--count', '40', '--from', '40', '--jobs', '2', '--where', how[0], '--engine', path.dirname(vgc));
			const finals = fs.readFileSync(env.ALLGENS_LEDGER, 'utf8').split('\n').filter(Boolean).map(JSON.parse).filter(e => e.event === 'open' && e.space === 'final');
			return { said: `${words ? `${words.stdout}${words.stderr}` : ''}${r.stdout}${r.stderr}`, second: finals[1], board: fs.existsSync(path.join(dir, 'docs/ALL-GENS.md')) ? fs.readFileSync(path.join(dir, 'docs/ALL-GENS.md'), 'utf8') : '' };
		});
		// The saved games still differ on the new engine, whatever a game drawn today does.
		const differ = segments => segments.map((s, i) => (i === 3 ? [...s, 'something else'] : s));
		const none = again({ change: differ });
		if (none.second || !/none of the games it missed/.test(none.said)) return `without a fix: ${none.said.slice(-400)}`;
		const one = again({ change: (x, n) => (n === 3 ? differ(x) : x) });
		if (!(one.second && one.second.fixes && one.second.fixes.game === 5)) return `with game 5 fixed: ${one.said.slice(-400)}`;
		// The first finals were scored before the ledger had hashes: their copies count, and an honest retry is no case for reopening.
		const early = again({ hashes: false });
		if (!(early.second && early.second.fixes.game === 3)) return `after a final without hashes: ${early.said.slice(-400)}`;
		if (again({ hashes: false, change: differ, before: id => ['reopen', id, '--why', 'x', '--approved-by', 'y'] }).second) return 'a final without hashes was reopened';
		if (again({ hashes: false, damage: at => fs.writeFileSync(at, 'x') }).second) return 'a broken copy without a hash showed a fix';
		// The engine that failed has to miss the game as it did then, not break down on this machine.
		for (const [what, how] of Object.entries({ 'gave wrong text': { failure: null }, 'timed out': { failure: { kind: 'timeout', text: 'no answer', write: 0 } }, 'broke down later': { failure: { kind: 'refused', text: 'exit 1: ', write: 2 } }, 'could not even start now': { old: '#!/nowhere/sh\n', failure: { kind: 'crash', text: 'exit 101: ', write: 0 } }, 'never started': { old: '#!/nowhere/sh\n', failure: { kind: 'crash', text: 'could not run vgc: x', write: 0 } } })) {
			const broke = again(how);
			if (broke.second || !/broke down in another way/.test(broke.said)) return `the engine that failed ${what}: ${broke.said.slice(-400)}`;
		}
		const elsewhere = again({ how: ['unraid'] });
		if (elsewhere.second || !/no build of f37d33fb\w+ for this machine/.test(elsewhere.said)) return `without a build for this machine: ${elsewhere.said.slice(-400)}`;
		// Copies that were lost or edited are passed over, and only count against reopening while one is left.
		const lose = (at, n) => (n === 3 ? fs.rmSync(at) : null);
		const lost = again({ damage: lose });
		if (!(lost.second && lost.second.fixes.game === 5)) return `with game 3 lost: ${lost.said.slice(-400)}`;
		const edit = (at, n, salt) => fs.writeFileSync(at, seal(zlib.gzipSync(JSON.stringify({ writes: [], showdown: [] })), salt));
		const edited = again({ damage: edit });
		if (edited.second) return 'edited copies showed a fix';
		const old = again({ old: null });
		if (old.second || !new RegExp(`no build of ${a.slice(0, 12)}`).test(old.said)) return `without the engine that failed: ${old.said.slice(-400)}`;
		// The engine that failed matches now: nothing was fixed.
		const itself = again({ old: 'fine' });
		if (itself.second) return `after misses that went away by themselves: ${itself.said.slice(-400)}`;
		// Only misses that did not come back: someone has to approve it.
		const flukes = again({ missed: [] });
		if (flukes.second || !/an approver/.test(flukes.said)) return `after flukes: ${flukes.said.slice(-400)}`;
		const reopen = id => ['reopen', id, '--why', 'the disk was full', '--approved-by', 'the coordinator'];
		if (!/one of them has to match/.test(again({ change: differ, before: reopen }).said)) return 'a final with misses that can be replayed was reopened';
		if (!/--approved-by/.test(again({ missed: [], before: id => reopen(id).slice(0, 4) }).said)) return 'it was reopened by nobody';
		const spoilt = again({ damage: (at, n, salt) => (n === 3 ? fs.rmSync(at) : edit(at, n, salt)), before: reopen });
		if (!spoilt.second) return 'it was not reopened when every copy was lost';
		if (!/\(20 missed, 0 kept, 1 lost, 1 altered, 0 gone, 18 never kept\)/.test(spoilt.board)) return 'the scoreboard does not say what became of the missed games';
		const approved = again({ missed: [], before: reopen });
		if (!approved.second) return `approved: ${approved.said.slice(-400)}`;
		return /failed; another was approved by the coordinator: the disk was full \(20 missed, 0 kept, 0 lost, 0 altered, 0 gone, 20 never kept\)/.test(approved.board) ? null : 'the approval is not on the scoreboard';
	},
	'a command under someone\'s lockf asks bot-check, and does not wait for the same lock': () => (process.platform !== 'darwin' ? null : throwaway(({ env, dir }) => {
		// Another lock file with the same name, so that this never waits for the machine's own; a second lockf leaves a mark.
		fs.writeFileSync(path.join(dir, 'lockf'), `#!/bin/sh\ntouch '${dir}/second'\n`, { mode: 0o755 });
		const bot = path.join(dir, 'Dev/headquarters/bin/harvest');
		fs.mkdirSync(path.dirname(bot), { recursive: true });
		const under = says => {
			fs.writeFileSync(bot, `#!/bin/sh\nexit ${says}\n`, { mode: 0o755 });
			return spawnSync('/usr/bin/lockf', [path.join(dir, 'sp_heavy.lock'), process.execPath, path.join(__dirname, '../allgens.js'), 'build', '--where', 'mac', '--src', dir], { env: { ...env, HOME: dir, ALLGENS_LOCKED: '', PATH: `${dir}:${env.PATH}` }, encoding: 'utf8' }).stderr;
		};
		const fine = under(0);
		if (fs.existsSync(path.join(dir, 'second'))) return 'it asked for the lock again';
		if (!/not a git repository/.test(fine)) return `it did not get to the build: ${fine.slice(-300)}`;
		return /bot-check says no/.test(under(1)) ? null : 'it went on although bot-check said no';
	})),
	'a final that was cut off has to be finished, also when it was read': () => {
		const made = { row: 'x', part: 'u', space: 'final', count: NEED, showdown: 'p', dist: 'd', version: 'v', pool: 'o' };
		const git = { contains: () => true, changed: () => true };
		const clean = { ...made, batch: 'dev', space: 'dev', engine: 'f', opened: '2', scored: '3', identical: NEED };
		for (const status of ['open', 'read']) if (!/finish/.test(mayOpen([{ ...made, batch: 'one', engine: 'e', opened: '1', status }, clean], { ...made, engine: 'f' }, git))) return `after one with status ${status} another was opened`;
		return null;
	},
	'a game the tool fails on does not stop the others from being played again': async () => {
		const back = await missedGames.again([1, 2, 3, 4], n => {
			if (n === 2) throw new Error('planted');
			return n > 2;
		});
		return back.join() === '3,4' ? null : `back: ${back}`;
	},
	'the score of a final stands when its missed games can not be kept': () => throwaway(({ env, dir, open, engine }) => {
		const b = open({ row: 'gen1singles', part: 'uniform', count: 2, engine: 'e'.repeat(40) });
		fs.writeFileSync(path.join(dir, 'finals'), 'in the way');
		const run = () => {
			const r = spawnSync(process.execPath, [path.join(__dirname, '../allgens.js'), 'finish', b.batch, '--jobs', '1', '--engine', path.dirname(vgc)], { env, encoding: 'utf8' });
			return [r.stderr, fs.readFileSync(env.ALLGENS_LEDGER, 'utf8').split('\n').filter(Boolean).map(JSON.parse).find(x => x.event === 'scored')];
		};
		const vgc = engine('x', {}, '#!/bin/sh\nexit 1\n');
		const [said, e] = run();
		return e && e.identical === 0 && !e.missed.length ? null : `no score: ${said.slice(-300)}`;
	}),
	'a timeout in a final counts as missed only when it comes back': () => {
		// The first engine that starts hangs. The one after the 4 games is the second try, and hangs or not.
		const play = twice => throwaway(({ env, dir, open, engine }) => {
			const b = open({ row: 'gen1singles', part: 'uniform', count: 4, engine: 'e'.repeat(40) });
			fs.mkdirSync(path.join(dir, 'runs'));
			const vgc = engine('x', {}, `#!/bin/sh\nmktemp '${dir}/runs/XXXXXX' > /dev/null\nn=$(ls '${dir}/runs' | wc -l)\nif [ $n -eq 1 ]${twice ? ' || [ $n -gt 4 ]' : ''}; then exec sleep 60; fi\nexec '${PS[0]}' '${PS[1]}'\n`);
			spawnSync(process.execPath, [path.join(__dirname, '../allgens.js'), 'finish', b.batch, '--jobs', '1', '--engine', path.dirname(vgc)], { env, encoding: 'utf8' });
			const e = fs.readFileSync(env.ALLGENS_LEDGER, 'utf8').split('\n').filter(Boolean).map(JSON.parse).find(x => x.event === 'scored');
			return e && { timeouts: e.timeout, missed: e.missed, kept: fs.existsSync(path.join(dir, 'finals', b.batch)) ? fs.readdirSync(path.join(dir, 'finals', b.batch)).length : 0 };
		});
		const [once, twice] = [play(false), play(true)].map(x => JSON.stringify(x));
		if (once !== '{"timeouts":1,"missed":[],"kept":0}') return `one that did not: ${once}`;
		return twice === '{"timeouts":1,"missed":[0],"kept":1}' ? null : `one that did: ${twice}`;
	},
	'an engine given as a folder is that folder\'s own binary': () => throwaway(({ env, dir, engine }) => {
		// Another vgc comes first on PATH, and leaves a mark when it runs.
		fs.mkdirSync(path.join(dir, 'bin'));
		fs.writeFileSync(path.join(dir, 'bin/vgc'), `#!/bin/sh\ntouch '${dir}/ran'\n`, { mode: 0o755 });
		const cwd = path.dirname(engine('own'));
		const more = { cwd, env: { ...env, PATH: `${dir}/bin:${env.PATH}` }, encoding: 'utf8' };
		const gate = spawnSync(process.execPath, [path.join(__dirname, 'gate.js'), '--sets', 'clauses', '--update', '--jobs', '2', '--engine', 'vgc'], more);
		const probe = spawnSync(process.execPath, [path.join(__dirname, '../allgens.js'), 'probe', 'gen1singles', '--count', '2', '--jobs', '1', '--engine', '.'], more);
		if (fs.existsSync(path.join(dir, 'ran'))) return 'the vgc on PATH ran';
		if (!/2\/2/.test(probe.stdout)) return `probe: ${`${probe.stdout}${probe.stderr}`.slice(-300)}`;
		return gate.status === 0 ? null : `gate: ${`${gate.stdout}${gate.stderr}`.slice(-300)}`;
	}),
	'only an engine that build made can be recorded, under its own commit': () => throwaway(({ env, dir, engine }) => {
		const results = path.join(dir, 'docs/scenarios.json');
		const gate = (...a) => spawnSync(process.execPath, [path.join(__dirname, 'gate.js'), '--sets', 'clauses', '--update', '--jobs', '2', ...a], { env, encoding: 'utf8' });
		const own = engine('own', { commit: 'c'.repeat(40) });
		const tries = { Showdown: gate('--engine', 'showdown'), 'Showdown under a given commit': gate('--engine', 'showdown', '--commit', 'abc'), 'a given commit': gate('--engine', own, '--commit', 'abc'), 'a binary without engine.json': gate('--engine', PS[0]) };
		fs.appendFileSync(engine('changed'), '\n');
		tries['a binary changed after its build'] = gate('--engine', path.join(dir, 'engine-changed/vgc'));
		for (const [what, r] of Object.entries(tries)) if (r.status === 0 || fs.existsSync(results)) return `${what} was recorded`;
		const r = gate('--engine', own);
		return r.status === 0 && JSON.parse(fs.readFileSync(results)).clauses.at(-1).engine === 'c'.repeat(40) ? null : `a built engine was not recorded: ${r.stderr}`;
	}),
	'each engine keeps its own record of the scenarios': () => throwaway(({ env, dir, engine }) => {
		const results = path.join(dir, 'docs/scenarios.json');
		const [a, b] = ['a'.repeat(40), 'b'.repeat(40)];
		const { sha, scenarios } = load('clauses');
		// One from before there was a record for each engine, with a scenario that failed.
		fs.mkdirSync(path.dirname(results), { recursive: true });
		fs.writeFileSync(results, JSON.stringify({ clauses: { engine: a, file: sha, ran: scenarios.length, date: '2026-01-01', failing: scenarios[0].t } }));
		const gate = commit => spawnSync(process.execPath, [path.join(__dirname, 'gate.js'), '--sets', 'clauses', '--update', '--jobs', '2', '--engine', engine(`of-${commit[0]}`, { commit })], { env, encoding: 'utf8' });
		const now = () => JSON.parse(fs.readFileSync(results)).clauses.map(r => `${r.engine[0]}${r.failing ? '!' : ''}`).join(' ');
		const seen = [b, a].map(c => { const r = gate(c); return r.status === 0 ? now() : r.stderr; });
		if (seen.join(', ') !== 'a! b, b a') return `the records were ${seen.join(', ')}`;
		const file = load('gen1');
		const st = (engine, date, failing) => ({ engine, file: file.sha, ran: file.scenarios.length, date, failing });
		const name = file.scenarios.find(s => s.t === 'move:surf').t;
		const status = { gen1: [st(b, '2026-01-02T01:00:00Z', name), st(a, '2026-01-02', ''), { ...st('c', '2026-01-03', name), file: 'x' }] };
		const [on, other] = [table('gen1singles', { status, engine: a }), table('gen1singles', { status, engine: 'd' })];
		if (on.engine !== a || on.pass.length !== on.all.length) return `on its own engine ${on.engine} ${on.pass.length}/${on.all.length}`;
		if (other.engine !== b || other.pass.length !== other.all.length - 1) return `without one on its engine ${other.engine} ${other.pass.length}`;
		return JSON.stringify(on.runs.map(r => [r.engine[0], r.fail])) === JSON.stringify([['a', []], ['b', [name]]]) ? null : JSON.stringify(on.runs);
	}),
	'only a change of the engine\'s code is a newer engine': () => {
		const code = 'fn a() -> &\'static str { "// no comment" } // one\n';
		const cases = [
			[false, code, `/* new /* nested */ */\n${code.replace('// one', '// two')}\n\n`], [true, code, code.replace('no comment', 'a comment')], [true, code, `${code}fn b() { let c = '"'; }`], [false, code, `${code}#[cfg(test)]\nmod tests { fn t() { a("}"); } }\n`],
			[true, `${code}#[cfg(test)]\nmod tests { fn t() {} }\nfn c() {}`, `${code}#[cfg(test)]\nmod tests { fn t() {} }\nfn c() { a(); }`], [true, 'let x = r#"a " // b"#;', 'let x = r#"a " // c"#;'],
		];
		const wrong = cases.find(([right, a, b]) => (realChanges(['crates/x/src/a.rs'], (_, side) => (side === 'a' ? a : b)).length > 0) !== right);
		if (wrong) return `wrong about ${wrong[2]}`;
		return realChanges(['crates/x/tests/a.rs', 'crates/x/README.md', 'docs/a.rs'], (_, side) => side).length ? 'a test or a document counts' : null;
	},
	'a final that passed is only read when told to give it up': () => throwaway(({ env, open, score }) => {
		const read = (b, ...a) => spawnSync(process.execPath, ['-e', `const l = require(${JSON.stringify(path.join(__dirname, 'ledger.js'))}); l.markRead(${JSON.stringify(b.batch)}, ${a[0] || false}); console.log(l.batches().find(x => x.batch === ${JSON.stringify(b.batch)}).status)`], { env, encoding: 'utf8' });
		const passed = open({ row: 'gen1singles', part: 'uniform', engine: 'e'.repeat(40) });
		if (read(passed).status === 0) return 'an unfinished final was read';
		score(passed, 2);
		for (const c of [['triage'], ['show', '0'], ['replay', '0']]) {
			const r = spawnSync(process.execPath, [path.join(__dirname, '../allgens.js'), c[0], passed.batch, ...c.slice(1)], { env, encoding: 'utf8' });
			if (r.status === 0 || fs.readFileSync(env.ALLGENS_LEDGER, 'utf8').includes('"read"')) return `${c[0]} read a final that passed`;
		}
		const failed = open({ row: 'gen2singles', part: 'uniform', engine: 'e'.repeat(40) });
		score(failed, -20);
		if (read(failed).stdout.trim() !== 'read') return 'a failed final can not be read';
		return read(passed, true).stdout.trim() === 'read' ? null : 'it can not be given up';
	}),
	'a voided or dismissed batch is on the scoreboard, with the reason': () => throwaway(({ env, dir, open, score }) => {
		const run = code => spawnSync(process.execPath, ['-e', code], { env, encoding: 'utf8' });
		const l = JSON.stringify(path.join(__dirname, 'ledger.js'));
		run(`const l = require(${l}); const b = l.open({ row: 'gen1singles', space: 'dev', part: 'uniform', count: 5, engine: 'abc' }); l.voided(b.batch, 'the seed file was wrong');`);
		score(open({ row: 'gen2singles', part: 'uniform', space: 'dev', batch: 'tried', salt: undefined, engine: 'a'.repeat(40) }), -20);
		const dismiss = (batch, why) => spawnSync(process.execPath, [path.join(__dirname, '../allgens.js'), 'dismiss', batch, '--why', why, '--approved-by', 'the coordinator'], { env, encoding: 'utf8' });
		if (!/is not abandoned/.test(dismiss('tried', 'x').stderr)) return 'a batch on the newest engine was dismissed';
		score(open({ row: 'gen2singles', part: 'uniform', space: 'dev', batch: 'merged', from: 40, salt: undefined, engine: execFileSync('git', ['-C', __dirname, 'rev-parse', 'main'], { encoding: 'utf8' }).trim() }), -20);
		score(open({ row: 'gen2singles', part: 'uniform', space: 'dev', batch: 'next', from: 80, salt: undefined, engine: 'b'.repeat(40) }), 0);
		if (!/is not abandoned/.test(dismiss('merged', 'x').stderr)) return 'a batch on main was dismissed';
		dismiss('tried', 'the branch was dropped');
		spawnSync(process.execPath, [path.join(__dirname, '../allgens.js'), 'scoreboard'], { env, encoding: 'utf8' });
		const board = fs.readFileSync(path.join(dir, 'docs/ALL-GENS.md'), 'utf8');
		if (!/gen1singles-dev-uniform-0 .*the seed file was wrong/.test(board)) return 'the voided one is not there';
		return /tried .*the coordinator \| the branch was dropped \| yes/.test(board) ? null : 'the dismissed one is not there';
	}),
	'a listed name counts as listed, whatever it showed in another row': () => {
		const list = [{ name: 'move:afteryou', rows: ['champnd'] }];
		const given = r => ({ list, games: inOrder(list), file: { header: { showdown: PIN, formats: {} }, scenarios: [{ t: 'move:afteryou', r, p: 3 }], sha: 'x' }, status: {} });
		const [there, own] = [table('champnd', given('champnddraft')), table('champnddraft', given('champnddraft'))];
		return there.listed.length === 1 && !there.proven.length && !own.listed.length && own.proven.length === 1 ? null : `champnd ${there.listed.length}, champnddraft ${own.proven.length}`;
	},
	'a doubles row takes no scenario from singles': () => {
		const { all } = table('gen9doubles', { file: { header: { showdown: PIN, formats: {} }, scenarios: [], sha: 'x' }, status: {} });
		try {
			table('gen9doubles', { file: { header: { showdown: PIN, formats: {} }, scenarios: [{ t: all[0], r: 'gen9singles', p: 3 }], sha: 'x' }, status: {} });
		} catch {
			const shared = Object.entries(SETS).find(([k, s]) => k !== 'clauses' && new Set([...s.mine, ...(s.also || [])].map(r => loadRow(r).doubles)).size > 1);
			return shared ? `${shared[0]} has rows of both` : null;
		}
		return 'it was taken';
	},
	'the lines that ran are those of the handlers that ran': row => scratch(async dir => {
		await runGames({ row, prefix: `${row}|selfcheck|`, from: 0, count: 6, command: null, dir, jobs: 2, quiet: true, options: { part: 'mechanics', handlers: true, lines: true, coverageOnly: true } });
		const files = JSON.parse(fs.readFileSync(path.join(dir, 'lines.json')));
		const { called } = JSON.parse(fs.readFileSync(path.join(dir, 'coverage.json'))).handlers;
		let seen = 0;
		for (const f of live(loadRow(row)).filter(x => /^(move|ability|item|condition) /.test(x.name))) {
			const recorded = !!called[f.name.replace(' ', ':')];
			const ran = countAt(files[f.file] || [], f.from) > 0;
			if (recorded && !ran) return `${f.name} was called, but its lines never ran`;
			if (recorded) seen++;
		}
		return seen > 20 ? null : `only ${seen} handlers to compare`;
	}),
	'counts of lines add up, and only code for another generation is left out': () => {
		const sum = addLines(addLines({}, { f: [[0, 1], [10, 0], [20, 1], [30, 0]] }), { f: [[0, 1], [5, 2], [12, 0], [15, 3], [30, 0]] });
		if (JSON.stringify(sum.f) !== '[[0,2],[5,3],[10,2],[12,0],[15,3],[20,4],[30,0]]' || JSON.stringify(blind(sum.f, 0, 30)) !== '[[12,15]]') return `wrong sum ${JSON.stringify(sum)}`;
		// The code at @, and whether generation 4 is kept from it.
		const cases = [['if (this.gen >= 5) {@x();}', true], ['if (this.gen >= 4) {@x();}', false], ['if (a && this.battle.gen === 1) {@x();}', true], ['if (a || this.gen === 1) {@x();}', false],
			['if (this.gen <= 6) {y();} else {@x();}', true], ['if (this.gen <= 6 && a) {y();} else {@x();}', false], ['if (this.gen === 1 && !b @&& (c || d)) {}', true], ['if (b @&& this.gen >= 5) {}', true], ['if (b @&& c) {}', false], ['if (f(this.gen >= 5)) {@x();}', false]];
		const wrong = cases.find(([t, right]) => shut(t.replace('@', ''), 0, t.indexOf('@'), 4) !== right);
		return wrong ? `wrong about ${wrong[0]}` : null;
	},
	'recording handlers changes nothing Showdown writes': async row => {
		const run = handlers => scratch(async dir => {
			await runGames({ row, prefix: `${row}|selfcheck|`, from: 0, count: 20, command: PS, dir, jobs: 2, quiet: true, options: { part: 'mechanics', handlers, coverageOnly: true } });
			return fs.readFileSync(path.join(dir, 'results.jsonl'), 'utf8').split('\n').filter(Boolean).map(JSON.parse).map(r => `${r.n} ${r.sha}`).sort().join();
		});
		const [a, b] = [await run(false), await run(true)];
		return a === b && a.length > 300 ? null : 'the games differ';
	},
	'a row passes only with everything on one engine and today\'s tool, and can regress': () => {
		const made = { showdown: 'p', dist: 'd', version: 'v', pool: 'o' };
		const batch = (part, more = {}) => ({ row: 'x', space: 'final', part, status: 'scored', count: NEED, identical: NEED - 12, engine: 'e', opened: '1', scored: '1', batch: 'b', ...made, ...more });
		const [u, m] = [batch('uniform'), batch('mechanics')];
		const scenarios = { engine: 'e', all: ['a', 'b'], pass: ['a', 'b'] };
		// Engines in order of their letters; s is a branch of its own.
		const git = { contains: (b, a) => (a === 's' ? b === 's' : b === 'main' ? a <= 'c' : b >= a), changed: () => true };
		const suite = { ok: true, results: COMMANDS.map(command => ({ command, status: 0, passed: 1, failed: 0 })) };
		const judge = (all, more = {}) => verdict({ all, row: 'x', parts: ['uniform', 'mechanics'], scenarios, tests: { e: suite }, current: made, ...more }, git).state;
		// Runs of the scenarios, oldest first, on the engines named; one with a capital letter is where a scenario failed.
		const runs = said => ({ scenarios: { ...scenarios, runs: said.split(' ').map(x => ({ engine: x.toLowerCase(), fail: x === x.toLowerCase() ? [] : ['a'] })) } });
		const dev = (identical, more = {}) => batch('uniform', { space: 'dev', count: 400, identical, engine: 'f', scored: '2', ...more });
		const cases = {
			yes: { 'everything is there': [[u, m]], 'a later development batch is clean': [[u, m, dev(400)]], 'a bad batch is on an older engine': [[u, m, dev(300, { engine: 'd' })]], 'a full clean batch followed the bad one': [[u, m, dev(390), dev(NEED, { count: NEED, scored: '3' })]], 'the bad one is on an abandoned branch': [[u, m, dev(390, { engine: 's', batch: 's', dismissed: { at: '5' } }), dev(400, { opened: '3' })]],
				'the scenarios passed on a later engine too': [[u, m], runs('e f')], 'they failed on an older engine before': [[u, m], runs('D e')], 'they failed on an older engine after that': [[u, m], runs('e D')], 'they failed on a later engine and pass on the next': [[u, m], runs('e F g')], 'they failed on an engine without all of the finals\' one, but not last': [[u, m], runs('e Main f')] },
			regressed: {
				'a scenario fails on a later engine': [[u, m], runs('e F')], 'it does, and they ran again on the engine that passed': [[u, m], runs('F e')], 'it does, and they passed on an older engine after that': [[u, m], runs('e F d')], 'it does, and they passed on an engine between the two': [[u, m], runs('e G f')],
				'it does, and they passed on one with uncommitted files': [[u, m], runs('e F g-dirty')], 'it does, and the pass on the next came first': [[u, m], runs('e g F')], 'two did, and only the first is cleared': [[u, m], runs('e F H g')],
				'the newest run, on another branch, fails': [[u, m], runs('e f S')], 'it is on an engine without all of the finals\' one': [[u, m], runs('e Main')], 'the next engine fails too': [[u, m], runs('e F G')],
				'the clean one is on the engine that passed': [[u, m, dev(390), dev(NEED, { count: NEED, scored: '3', engine: 'e' })]], 'the clean one is on another branch': [[u, m, dev(390, { engine: 's' }), dev(NEED, { count: NEED, scored: '3' })]],
				'a batch that was opened before the last bad one was scored after the clean one': [[u, m, dev(390, { scored: '4' }), dev(390), dev(NEED, { count: NEED, scored: '3' })]], 'the dismissed one is on the newest engine': [[u, m, dev(390, { engine: 's', batch: 's', opened: '3', dismissed: { at: '5' } })]], 'the dismissed one is on main': [[batch('uniform', { engine: 'b' }), batch('mechanics', { engine: 'b' }), dev(390, { engine: 'c', batch: 's', dismissed: { at: '5' } }), dev(400, { engine: 'b', opened: '3' })], { tests: { b: suite }, scenarios: { ...scenarios, engine: 'b' } }], 'the abandoned branch is in use again': [[u, m, dev(390, { engine: 's', batch: 's', dismissed: { at: '5' } }), dev(400, { engine: 's', opened: '6', scored: '7' })]],
				'a later development batch is bad': [[u, m, dev(390)]], 'the bad batch was voided': [[u, m, dev(390, { void: true })]], 'a voided clean batch followed the bad one': [[u, m, dev(390), dev(NEED, { count: NEED, scored: '3', void: true })]], 'a clean batch of uncommitted files followed the bad one': [[u, m, dev(390), dev(NEED, { count: NEED, scored: '3', engine: 'e-dirty' })]], 'a clean batch by another tool followed the bad one': [[u, m, dev(390), dev(NEED, { count: NEED, scored: '3', version: 'old' })]], 'a small clean batch followed the bad one': [[u, m, dev(390), dev(400, { scored: '3' })]] },
			no: {
				'one part has 13 misses': [[u, batch('mechanics', { identical: NEED - 13 })]], 'one part is missing': [[u]], 'the finals are on two engines': [[u, batch('mechanics', { engine: 'f' })]],
				'one was read': [[{ ...u, status: 'read' }, m]], 'one is unfinished': [[{ ...u, scored: undefined, status: 'open' }, m]], 'a failed one on this engine came first': [[batch('uniform', { identical: 0, opened: '0' }), u, m]],
				'the parts are from two tools': [[{ ...u, version: 'w' }, m]], 'the tool has changed': [[u, m], { current: { ...made, version: 'w' } }], 'the pool has changed': [[u, m], { current: { ...made, pool: 'w' } }],
				'Showdown was built differently': [[{ ...u, dist: 'w' }, { ...m, dist: 'w' }]], 'a scenario fails': [[u, m], { scenarios: { ...scenarios, pass: ['a'] } }], 'no scenario ran': [[u, m], { scenarios: { engine: 'e', all: [], pass: [] } }],
				'the scenarios ran on another engine': [[u, m], { scenarios: { ...scenarios, engine: 'f' } }], 'one fails on this engine and none on a later one': [[u, m], { scenarios: { ...runs('E f').scenarios, pass: ['a'] } }], 'the test suite did not run': [[u, m], { tests: {} }], 'the test suite fails': [[u, m], { tests: { e: { ...suite, ok: false } } }], 'the Python job did not run': [[u, m], { tests: { e: { ok: true, results: suite.results.slice(0, -2) } } }],
			},
		};
		const playing = verdict({ all: [u, { ...m, scored: undefined, status: 'open' }], row: 'x', parts: ['uniform', 'mechanics'], scenarios, tests: { e: suite }, current: made }, git).why.join('; ');
		if (playing !== 'mechanics final running, or cut off') return `while a final runs it says: ${playing}`;
		for (const [right, list] of Object.entries(cases)) for (const [when, args] of Object.entries(list)) if (judge(...args) !== right) return `${judge(...args)} instead of ${right} when ${when}`;
		return null;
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

/** A ledger, cache and documents of its own, with finals of 40 games, and what a test needs to fill them. */
function throwaway(use) {
	const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'allgens-'));
	try {
		const env = { ...process.env, ALLGENS_LEDGER: path.join(dir, 'seeds.jsonl'), ALLGENS_CACHE: path.join(dir, 'cache'), ALLGENS_NEED: '40', ALLGENS_LOCKED: '1', ALLGENS_ANY_TOOL: '1' };
		fs.mkdirSync(env.ALLGENS_CACHE);
		for (const f of fs.readdirSync(CACHE)) if (f.startsWith('pool-')) fs.symlinkSync(path.join(CACHE, f), path.join(env.ALLGENS_CACHE, f));
		const append = e => fs.appendFileSync(env.ALLGENS_LEDGER, `${JSON.stringify({ ...e, at: new Date().toISOString() })}\n`);
		return use({
			dir, env,
			engine: (name, info = {}, script = `#!/bin/sh\nexec '${PS[0]}' '${PS[1]}'\n`) => {
				const at = path.join(dir, `engine-${name}`);
				const vgc = path.join(at, 'vgc');
				fs.mkdirSync(at);
				fs.writeFileSync(vgc, script, { mode: 0o755 });
				fs.writeFileSync(path.join(at, 'engine.json'), JSON.stringify({ commit: 'e'.repeat(40), dirty: false, dex: DEX, from: 'git archive', sha256: createHash('sha256').update(fs.readFileSync(vgc)).digest('hex'), ...info }));
				return vgc;
			},
			open: b => {
				const batch = { batch: `${b.row}-final-${b.part}-0`, space: 'final', from: 0, count: 40, salt: '0123456789abcdef', showdown: PIN, dist: DIST_SHA, version: toolVersion(), pool: loadPool(loadRow(b.row)).sha, ...b };
				append({ event: 'open', ...batch });
				return batch;
			},
			score: (b, over, more = {}) => append({ event: 'scored', batch: b.batch, games: b.count, identical: b.count + Math.min(0, over), ...more }),
		});
	} finally {
		fs.rmSync(dir, { recursive: true, force: true });
	}
}

async function scratch(use) {
	const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'allgens-'));
	try {
		return await use(path.join(dir, 'x'));
	} finally {
		fs.rmSync(dir, { recursive: true, force: true });
	}
}

async function run(rows, games, only) {
	let bad = 0;
	const say = (ok, text) => {
		if (!ok) bad++;
		console.log(`${ok ? 'ok  ' : 'FAIL'}  ${text}`);
	};
	if (only) rows = rows.slice(0, 1);
	for (const id of only ? [] : rows) {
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
	for (const [fault, caught] of only ? [] : Object.entries(FAULTS)) {
		const answer = await runEngine(game.writes, PS, { env: { ALLGENS_FAULT: fault }, writeLimit: 3000 });
		const d = compare(game.segments, answer);
		say(d && caught(d), `planted fault '${fault}': ${d ? d.bucket : 'not caught'}`);
	}
	for (const [name, check] of Object.entries(MACHINERY)) {
		if (only && !name.includes(only)) continue;
		const wrong = await (async () => check(id))().catch(e => `it threw: ${e.message}`);
		say(!wrong, `${name}${wrong ? `: ${wrong}` : ''}`);
	}
	if (bad) throw new Error(`${bad} checks failed`);
}

module.exports = { run };
