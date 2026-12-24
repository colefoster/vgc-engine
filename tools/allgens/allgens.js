#!/usr/bin/env node
// The all-generations check: random legal games played on the pinned Showdown and replayed on the engine.
// See tools/allgens/README.md. `node tools/allgens/allgens.js help` lists the commands.
'use strict';
const { execFileSync, spawnSync } = require('child_process');
const { createHash } = require('crypto');
const fs = require('fs');
const os = require('os');
const path = require('path');
const zlib = require('zlib');
const { PIN, PS_DIR } = require('./lib/ps.js');
const { ROWS, REPO, loadRow } = require('./lib/rows.js');
const { CACHE, file: poolFile, loadPool } = require('./lib/pool.js');
const { runGames } = require('./lib/batch.js');
const ledger = require('./lib/ledger.js');
const { summarize, summarizeHandlers } = require('./lib/coverage.js');
const { prepare } = require('./lib/team.js');
const { gameOptions, wanted } = require('./lib/want.js');

const HELP = `node tools/allgens/allgens.js <command>

  build [--src DIR] [--where mac|unraid]     build the engine of a checkout into .cache/allgens/engine/<commit>-<os>
  engines                                    the engines built so far
  pool [ROWS]                                build the legal pools and print their sizes
  batch ROWS --count N [--space dev|final] [--engine DIR] [--where mac|unraid] [--jobs N] [--from N] [--handlers]
                                             take a fresh seed range in the ledger, play it and score it
  probe ROWS --count N [--from N] [--want LIST] [--plain] [--engine DIR] [--jobs N] [--handlers]
                                             games for finding bugs, never a score and not in the ledger. --want leans on
                                             mechanics: move:surf,ability:drizzle,item:sitrusberry or any handler name;
                                             --plain leaves out shiny Pokemon and cosmetic formes
  handlers BATCH [--called] [--match TEXT]   Showdown effect handlers a --handlers batch never ran (or ran to no effect)
  triage BATCH [--limit N]                   misses by first difference, biggest group first (marks the batch read)
  show BATCH GAME [--full]                   one miss, both sides (marks the batch read)
  replay KEY --engine DIR                    play one game again, e.g. 'gen9singles|dev|17'
  inputs FILE --engine DIR                   compare saved games: input logs as ps-fuzz.cjs writes them (no ledger)
  coverage BATCH [--all]                     what the batch exercised and never did
  clean [--to MB] [--all]                    shrink .cache/allgens (batch and probe keep it under 300 MB by themselves)
  scoreboard                                 rewrite docs/accuracy/ALL-GENS.md from the ledger
  scenarios mine [ROWS] [--budget N] [--jobs N]  find and record scenarios for every move, ability and handler
  scenarios gate [ROWS] [--engine DIR] [--update]  run them on an engine (lib/gate.js does it without Showdown)
  scenarios report                           rewrite docs/accuracy/SCENARIOS.md
  scenario ROW TARGET --engine DIR           one scenario next to Showdown, e.g. gen9singles ability:trace
  formats                                    rewrite tools/allgens/formats.json: how a battle starts in every row
  selfcheck [ROWS] [--games N]               prove the comparer: Showdown against itself, and six planted faults

ROWS is a comma-separated list of row ids, or 'all' (the scoreboard rows). An engine is a folder made by build.`;

const argv = process.argv.slice(2);
const flag = (name, fallback) => {
	const at = argv.indexOf(`--${name}`);
	if (at < 0) return fallback;
	const value = argv[at + 1];
	argv.splice(at, 2);
	return value;
};
const has = name => {
	const at = argv.indexOf(`--${name}`);
	if (at >= 0) argv.splice(at, 1);
	return at >= 0;
};
const rowList = text => (!text || text === 'all' ? ROWS.filter(r => r.scoreboard !== false).map(r => r.id) : text.split(',')).map(id => {
	loadRow(id);
	return id;
});
const batchDir = id => path.join(CACHE, 'batches', id);
const readJson = f => JSON.parse(fs.readFileSync(f, 'utf8'));
const ENGINES = path.join(CACHE, 'engine');
const UNRAID = path.join(os.homedir(), 'Dev/headquarters/bin/unraid-run');
const git = (dir, ...a) => execFileSync('git', ['-C', dir, ...a], { encoding: 'utf8' }).trim();

function findEngine(dir, where) {
	const suffix = where === 'unraid' ? '-linux' : `-${process.platform}`;
	if (!dir) {
		const all = fs.existsSync(ENGINES) ? fs.readdirSync(ENGINES).filter(d => d.endsWith(suffix)) : [];
		const newest = all.map(d => path.join(ENGINES, d)).sort((a, b) => fs.statSync(b).mtimeMs - fs.statSync(a).mtimeMs)[0];
		if (!newest) throw new Error(`no engine for ${suffix.slice(1)}; run build first`);
		dir = newest;
	} else if (!fs.existsSync(dir)) {
		dir = path.join(ENGINES, dir);
	}
	const info = readJson(path.join(dir, 'engine.json'));
	const sha = createHash('sha256').update(fs.readFileSync(path.join(dir, 'vgc'))).digest('hex');
	if (sha !== info.sha256) throw new Error(`${dir}/vgc is not the binary its engine.json describes`);
	return { dir, ...info };
}

function run(command, args, options) {
	const r = spawnSync(command, args, { stdio: 'inherit', ...options });
	if (r.error) throw r.error;
	return r.status;
}

const commands = {
	help: () => console.log(HELP),

	build() {
		const src = path.resolve(flag('src', REPO));
		const where = flag('where', 'unraid');
		const commit = git(src, 'rev-parse', 'HEAD');
		const dirty = git(src, 'status', '--porcelain', '--', 'crates', 'Cargo.toml', 'Cargo.lock') !== '';
		const name = `${commit.slice(0, 12)}${dirty ? '-dirty' : ''}-${where === 'unraid' ? 'linux' : process.platform}`;
		const out = path.join(ENGINES, name);
		let binary;
		if (where === 'unraid') {
			binary = path.join(src, 'vgc-linux');
			const status = run(UNRAID, [flag('name', 'ag-oracle-build'), src, '--cargo', '--cpus', '6', '--memory', '4', '--minutes', '60', '--wait', '60',
				'--mount', '/mnt/cache/share/vgc-parity/dex:/dex', '--env', 'VGC_DEX_DIR=/dex/package/data', '--get', 'vgc-linux', '--',
				'sh', '-c', 'cargo build --release -p vgc-engine-cli --bin vgc -j 6 && cp "${CARGO_TARGET_DIR:-target}/release/vgc" vgc-linux']);
			if (status) throw new Error(`unraid-run exited ${status}`);
		} else {
			const target = path.join(CACHE, 'target');
			const status = run('lockf', ['/tmp/sp_heavy.lock', 'nice', 'cargo', 'build', '--release', '-p', 'vgc-engine-cli', '--bin', 'vgc', '-j', '6'],
				{ cwd: src, env: { ...process.env, CARGO_TARGET_DIR: target } });
			if (status) throw new Error(`cargo exited ${status}`);
			binary = path.join(target, 'release/vgc');
		}
		fs.mkdirSync(out, { recursive: true });
		fs.copyFileSync(binary, path.join(out, 'vgc'));
		fs.chmodSync(path.join(out, 'vgc'), 0o755);
		if (where === 'unraid') fs.unlinkSync(binary);
		const sha256 = createHash('sha256').update(fs.readFileSync(path.join(out, 'vgc'))).digest('hex');
		fs.writeFileSync(path.join(out, 'engine.json'), `${JSON.stringify({ commit, dirty, sha256, src })}\n`);
		console.log(out);
	},

	engines() {
		for (const d of fs.existsSync(ENGINES) ? fs.readdirSync(ENGINES) : []) console.log(d);
	},

	pool() {
		for (const id of rowList(argv[1])) {
			const pool = loadPool(loadRow(id));
			const abilities = new Set(pool.species.flatMap(s => s.abilities.map(a => a[0])));
			console.log(`${id}: ${pool.species.length} species, ${pool.moves.length} moves, ${abilities.has('No Ability') ? 0 : abilities.size} abilities, ${pool.items.length} items, pool ${pool.sha}`);
		}
	},

	async batch() {
		const [space, where] = [flag('space', 'dev'), flag('where', 'mac')];
		const count = +flag('count', 200);
		const from = flag('from');
		const jobs = +flag('jobs', where === 'unraid' ? 4 : 6);
		const engine = findEngine(flag('engine'), where);
		const handlers = has('handlers');
		const rows = rowList(argv[1]);
		const toolDirty = git(REPO, 'status', '--porcelain', '--', 'tools/allgens') !== '';
		if (space === 'final') {
			if (engine.dirty) throw new Error('a final score needs an engine built from a clean commit');
			if (toolDirty) throw new Error('a final score needs tools/allgens committed');
			if (handlers) throw new Error('--handlers instruments Showdown; it is for development batches');
		}
		if (argv.length > 2) throw new Error(`batch does not take ${argv.slice(2).join(' ')}`);
		const opened = [];
		for (const row of rows) {
			opened.push(ledger.open({
				row, space, count, ...(from === undefined ? {} : { from: +from }), showdown: PIN, engine: engine.commit + (engine.dirty ? '-dirty' : ''),
				engineSha: engine.sha256.slice(0, 12), tool: git(REPO, 'rev-parse', '--short=12', 'HEAD') + (toolDirty ? '-dirty' : ''), pool: loadPool(loadRow(row)).sha,
				...(handlers ? { handlers: true } : {}),
			}));
		}
		if (where === 'unraid') runOnUnraid(opened, engine, jobs);
		else for (const b of opened) await runBatch(b, path.join(engine.dir, 'vgc'), jobs);
		for (const b of opened) score(b);
		commands.scoreboard();
		prune();
	},

	async probe() {
		const count = +flag('count', 500);
		const from = +flag('from', 0);
		const jobs = +flag('jobs', 6);
		const engine = findEngine(flag('engine'), 'mac');
		const want = flag('want');
		const options = { plain: has('plain'), handlers: has('handlers'), ...(want ? { want: want.split(',') } : {}) };
		for (const row of rowList(argv[1])) {
			if (want) {
				const { problems } = wanted(loadRow(row), prepare(loadRow(row), loadPool(loadRow(row))), options.want);
				if (problems.length) throw new Error(`${row} can't have ${problems.join(', ')}`);
			}
			const id = `${row}-probe-${from}`;
			const s = await runGames({ row, space: 'probe', from, count, command: [path.join(engine.dir, 'vgc'), 'sim'], dir: batchDir(id), jobs, options });
			console.log(`${id}: ${s.identical}/${s.games} identical (a probe, not a score)${s.toolErrors ? `, ${s.toolErrors} TOOL ERRORS` : ''}`);
		}
		prune();
	},

	handlers() {
		const id = argv[1];
		const [called, match] = [has('called'), flag('match')];
		const { handlers } = readJson(path.join(batchDir(id), 'coverage.json'));
		if (!handlers) throw new Error(`${id} was not played with --handlers`);
		const h = summarizeHandlers(id.split('-')[0], handlers);
		console.log(`${id}: ${h.total} handlers; ${h.called} ran, ${h.acted} with an effect; ${h.conditions} more of Showdown's own conditions ran`);
		const list = (called ? h.calledOnly : h.never).filter(x => !match || x.includes(match));
		console.log(`${called ? 'ran without a visible effect' : 'never ran'} (${list.length}):`);
		for (const x of list) console.log(`  ${x}`);
	},

	clean() {
		if (has('all')) fs.rmSync(CACHE, { recursive: true, force: true });
		else prune(+flag('to', 0) * 1e6);
		console.log(`.cache/allgens is ${(size(CACHE) / 1e6).toFixed(0)} MB`);
	},

	// Inside the unraid container: plays batches the ledger already opened. Not for use by hand.
	async 'run-opened'() {
		const [vgc, jobs] = [flag('vgc'), +flag('jobs')];
		for (const id of argv.slice(1)) {
			const b = ledger.batches().find(x => x.batch === id);
			if (!b || b.status !== 'open') throw new Error(`batch ${id} is ${b ? b.status : 'not in the ledger'}`);
			await runBatch(b, vgc, jobs);
		}
	},

	triage() {
		const id = argv[1];
		const limit = +flag('limit', 25);
		const rows = misses(id);
		const groups = new Map();
		for (const r of rows) {
			const g = groups.get(r.bucket) || { games: [], moves: {} };
			g.games.push(r);
			if (r.lastMove) g.moves[r.lastMove] = (g.moves[r.lastMove] || 0) + 1;
			groups.set(r.bucket, g);
		}
		console.log(`${id}: ${rows.length} misses in ${groups.size} groups`);
		for (const [bucket, g] of [...groups].sort((a, b) => b[1].games.length - a[1].games.length).slice(0, limit)) {
			// The shortest game is the easiest to look into.
			const e = g.games.reduce((a, b) => (a.writes <= b.writes ? a : b));
			const moves = Object.entries(g.moves).sort((a, b) => b[1] - a[1]).slice(0, 6).map(([m, n]) => `${m} ${n}`).join(', ');
			console.log(`\n${g.games.length} games  ${bucket}${moves ? `\n  last move before: ${moves}` : ''}\n  e.g. game ${e.n}, turn ${e.turn}${g.games.length > 1 ? ` (also ${g.games.filter(x => x !== e).slice(0, 5).map(x => x.n).join(', ')})` : ''}`);
			print(e);
		}
	},

	show() {
		const [, id, n] = argv;
		const full = has('full');
		const r = misses(id).find(x => x.n === +n);
		if (!r) throw new Error(`game ${n} of ${id} is not a miss`);
		console.log(`${r.bucket}, turn ${r.turn}`);
		print(r);
		const saved = path.join(batchDir(id), 'misses', `${n}.json.gz`);
		console.log(fs.existsSync(saved) ? `saved: ${saved} (key, diff, writes, showdown, engine)` : 'its text was not saved; use replay');
		if (full && fs.existsSync(saved)) {
			const g = JSON.parse(zlib.gunzipSync(fs.readFileSync(saved)));
			g.writes.slice(0, r.write + 1).forEach((w, i) => console.log(`${w}\n${g.showdown[i].filter(m => m.startsWith('update')).join('\n').split('\n').map(l => `    ${l}`).join('\n')}`));
		}
	},

	async replay() {
		const key = argv[1];
		const [rowId, space, n] = key.split('|');
		const engine = findEngine(flag('engine'), 'mac');
		const known = ledger.batches().find(b => b.row === rowId && b.space === space && b.from <= +n && +n < b.from + b.count);
		if (known) ledger.markRead(known.batch);
		const { playGame } = require('./lib/play.js');
		const row = loadRow(rowId);
		const pool = prepare(row, loadPool(row));
		// A probe's games depend on its options, so take them from the batch the game was in.
		const batches = path.join(CACHE, 'batches');
		const summaries = (fs.existsSync(batches) ? fs.readdirSync(batches) : []).filter(d => d.startsWith(`${rowId}-${space}-`))
			.map(d => path.join(batches, d, 'summary.json')).filter(f => fs.existsSync(f)).map(readJson);
		const { options = {} } = summaries.find(x => x.from <= +n && +n < x.from + x.count) || {};
		const game = playGame(row, pool, key, gameOptions(row, pool, options));
		await compareWrites(game.writes, engine, game.segments);
	},

	async inputs() {
		const engine = findEngine(flag('engine'), 'mac');
		const { runEngine } = require('./lib/engine.js');
		const { compare } = require('./lib/compare.js');
		const games = fs.readFileSync(argv[1], 'utf8').split('\n').filter(Boolean).map(JSON.parse);
		let same = 0;
		let next = 0;
		await Promise.all(Array.from({ length: 6 }, async () => {
			while (next < games.length) {
				const g = games[next++];
				const segments = showdownSegments(g.input_log);
				const diff = compare(segments, await runEngine(g.input_log.slice(0, segments.length), [path.join(engine.dir, 'vgc'), 'sim']));
				if (!diff) same++;
				else console.log(`game ${g.game}: ${diff.bucket}, turn ${diff.turn}`);
			}
		}));
		console.log(`${same}/${games.length} identical`);
	},

	coverage() {
		const id = argv[1];
		const every = has('all');
		for (const [kind, c] of Object.entries(summarize(id.split('-')[0], readJson(path.join(batchDir(id), 'coverage.json'))))) {
			console.log(`${kind}: ${c.played}/${c.legal} played${c.onTeams === undefined ? '' : `, ${c.onTeams} on teams`}`);
			if (c.never.length) console.log(`  never: ${(every ? c.never : c.never.slice(0, 40)).join(', ')}${!every && c.never.length > 40 ? ` and ${c.never.length - 40} more` : ''}`);
		}
	},

	async scenarios() {
		const { mine, report } = require('./lib/scenarios.js');
		const { recorded } = require('./lib/gate.js');
		const what = argv[1];
		const jobs = +flag('jobs', 6);
		if (what === 'mine') {
			const budget = +flag('budget', 600);
			const own = ROWS.filter(r => !r.scenariosFrom && (r.scoreboard !== false || r.clauses)).map(r => r.id);
			for (const id of argv[2] ? rowList(argv[2]) : own) await mine(id, { budget, jobs });
		} else if (what === 'gate') {
			const engine = findEngine(flag('engine'), 'mac');
			const status = run(process.execPath, [path.join(__dirname, 'lib/gate.js'), '--engine', path.join(engine.dir, 'vgc'), '--jobs', String(jobs),
				'--commit', engine.commit + (engine.dirty ? '-dirty' : ''), ...(has('update') ? ['--update'] : []), '--rows', argv[2] || recorded().join(',')]);
			if (status) process.exitCode = status;
		} else if (what === 'report') report();
		else throw new Error('scenarios mine, gate or report');
	},

	async scenario() {
		const { load, writes } = require('./lib/gate.js');
		const { source } = require('./lib/scenarios.js');
		const { header, scenarios } = load(source(argv[1]));
		const s = scenarios.find(x => x.t === argv[2]);
		if (!s) throw new Error(`${argv[1]} has no scenario for ${argv[2]}`);
		const engine = findEngine(flag('engine'), 'mac');
		await compareWrites(writes(header, s), engine);
	},

	formats() {
		const { Battle } = require(path.join(PS_DIR, 'dist/sim/index.js'));
		const { randomTeam } = require('./lib/team.js');
		const { Rng } = require('./lib/rng.js');
		const out = ROWS.map(({ id }) => {
			const row = loadRow(id);
			const pool = prepare(row, loadPool(row));
			const battle = new Battle({ formatid: row.format, seed: 'sodium,00000000000000000000000000000001' });
			for (const p of ['p1', 'p2']) battle.setPlayer(p, { name: p, team: randomTeam(row, pool, new Rng(p), {}) });
			const from = battle.log.findIndex(l => l.startsWith('|gen|'));
			const to = battle.log.findIndex((l, i) => i > from && !/^\|(gen|tier|rule|raw)\|/.test(l));
			const request = battle.sides[0].activeRequest;
			return {
				row: id, id: row.format, name: row.psFormat.name, gen: row.gen, mod: row.dex.currentMod, gameType: battle.gameType,
				teamPreview: !!request.teamPreview, pickedTeamSize: request.maxChosenTeamSize || 0, supportCancel: !!battle.supportCancel,
				openTeamSheets: battle.log.some(l => l.startsWith('|uhtml|otsrequest|')), preamble: battle.log.slice(from, to),
			};
		});
		fs.writeFileSync(path.join(__dirname, 'formats.json'), `${JSON.stringify(out, null, 1)}\n`);
		console.log(`${out.length} formats`);
	},

	scoreboard: () => require('./lib/scoreboard.js').write(),
	selfcheck: () => require('./lib/selfcheck.js').run(rowList(argv[1] && !argv[1].startsWith('--') ? argv[1] : 'all'), +flag('games', 5)),
};

/** Showdown's answers to the writes, up to the end of the game. */
function showdownSegments(writes) {
	const { BattleStream } = require('./lib/ps.js');
	const stream = new BattleStream({ keepAlive: true });
	const segments = [];
	stream.push = m => segments.at(-1).push(m);
	for (const line of writes) {
		segments.push([]);
		stream.write(line);
		// Some logs go on after the end, and then only say that the game is over.
		if (segments.at(-1).some(m => m.startsWith('end\n'))) break;
	}
	return segments;
}

/** Plays the writes on both, leaves the text in .cache/allgens/replay and prints the first difference. */
async function compareWrites(writes, engine, segments = showdownSegments(writes)) {
	const { runEngine } = require('./lib/engine.js');
	const { compare } = require('./lib/compare.js');
	const answer = await runEngine(writes.slice(0, segments.length), [path.join(engine.dir, 'vgc'), 'sim']);
	const diff = compare(segments, answer);
	const out = path.join(CACHE, 'replay');
	fs.mkdirSync(out, { recursive: true });
	fs.writeFileSync(path.join(out, 'game.in'), `${writes.join('\n')}\n`);
	fs.writeFileSync(path.join(out, 'game.ps'), segments.flat().join('\n\n'));
	fs.writeFileSync(path.join(out, 'game.vgc'), answer.segments.flat().join('\n\n'));
	console.log(diff ? `${diff.bucket}, turn ${diff.turn}` : 'identical');
	if (diff) print(diff);
	console.log(`${out}/game.{in,ps,vgc}`);
}

const LIMIT = 300e6;
const size = f => {
	const s = fs.lstatSync(f, { throwIfNoEntry: false });
	return !s ? 0 : s.isDirectory() ? fs.readdirSync(f).reduce((n, x) => n + size(path.join(f, x)), 0) : s.size;
};

/** Deletes what can be made again, cheapest loss first, until the cache fits: saved misses, old batches, old engines, builds. */
function prune(limit = LIMIT * 0.9) {
	const oldest = (dir, keep) => (fs.existsSync(dir) ? fs.readdirSync(dir).map(x => path.join(dir, x)) : [])
		.sort((a, b) => fs.statSync(a).mtimeMs - fs.statSync(b).mtimeMs).slice(0, keep ? -keep : undefined);
	const batches = path.join(CACHE, 'batches');
	const victims = () => [
		...oldest(batches, limit ? 6 : 0).map(d => path.join(d, 'misses')), path.join(CACHE, 'stage'), ...oldest(batches, limit ? 6 : 0),
		...oldest(ENGINES, 4), path.join(CACHE, 'target'), ...oldest(batches, 0),
	];
	let total = size(CACHE);
	for (const f of total > limit ? victims() : []) {
		if (total <= limit) break;
		total -= size(f);
		fs.rmSync(f, { recursive: true, force: true });
	}
}

function print(r) {
	const clip = s => (s === null || s === undefined ? '(nothing)' : s.length > 400 ? `${s.slice(0, 400)}…` : s);
	for (const line of r.context || []) console.log(`      ${clip(line)}`);
	if (r.at) console.log(`    at ${r.at.path}\n    showdown  ${clip(r.at.showdown)}\n    engine    ${clip(r.at.engine)}`);
	else console.log(`    showdown  ${clip(r.ps)}\n    engine    ${clip(r.vgc)}`);
	if (r.failure) console.log(`    ${r.failure.kind} at write ${r.failure.write}: ${clip(r.failure.text)}`);
}

function misses(id) {
	const f = path.join(batchDir(id || ''), 'results.jsonl');
	if (!id || !fs.existsSync(f)) throw new Error(`no batch ${id} here; batches: ${ledger.batches().map(b => b.batch).join(', ')}`);
	ledger.markRead(id);
	return fs.readFileSync(f, 'utf8').split('\n').filter(Boolean).map(JSON.parse).filter(r => r.identical === false);
}

async function runBatch(b, vgc, jobs) {
	const s = await runGames({ row: b.row, space: b.space, from: b.from, count: b.count, command: [vgc, 'sim'], dir: batchDir(b.batch), jobs, options: { handlers: b.handlers } });
	if (s.pool !== b.pool) throw new Error(`the pool changed since ${b.batch} was opened`);
}

function score(b) {
	const s = readJson(path.join(batchDir(b.batch), 'summary.json'));
	const cov = summarize(b.row, readJson(path.join(batchDir(b.batch), 'coverage.json')));
	const coverage = Object.fromEntries(Object.entries(cov).map(([k, c]) => [k, [c.played, c.legal]]));
	const { games, identical, showdownCrashes, toolErrors, refused, crash, timeout, seconds, gamesPerSecond, jobs, turns } = s;
	// A final batch's causes stay out of the ledger: reading them would make it a development batch.
	const causes = b.space === 'final' ? undefined : Object.entries(s.buckets).slice(0, 5);
	ledger.scored(b.batch, { games, identical, showdownCrashes, toolErrors, refused, crash, timeout, turns, seconds, gamesPerSecond, jobs, coverage, causes });
	console.log(`${b.batch}: ${identical}/${games} (${(100 * identical / games).toFixed(2)}%), ${gamesPerSecond} games/s on ${jobs} jobs${refused ? `, ${refused} refused` : ''}${crash ? `, ${crash} engine crashes` : ''}${timeout ? `, ${timeout} timeouts` : ''}${showdownCrashes ? `, ${showdownCrashes} Showdown crashes` : ''}${toolErrors ? `, ${toolErrors} TOOL ERRORS` : ''}`);
}

/** Copies the tool, the pinned Showdown, the pools and the engine to a stage folder and plays the batches in one container. */
function runOnUnraid(opened, engine, jobs) {
	const stage = path.join(CACHE, 'stage');
	const sync = (from, to, ...more) => {
		fs.mkdirSync(path.dirname(path.join(stage, to)), { recursive: true });
		const status = run('rsync', ['-a', '--delete', ...more, from, path.join(stage, to)]);
		if (status) throw new Error(`rsync ${from} exited ${status}`);
	};
	sync(`${REPO}/tools/allgens/`, 'tools/allgens/');
	sync(ledger.FILE, 'docs/accuracy/seeds.jsonl');
	for (const d of ['sim', 'lib', 'data', 'config']) sync(`${PS_DIR}/dist/${d}/`, `ps/dist/${d}/`, '--exclude=*.map');
	// unraid-run leaves node_modules out, so Showdown's one runtime dependency goes under another name, on NODE_PATH.
	sync(`${PS_DIR}/node_modules/ts-chacha20/`, 'ps/modules/ts-chacha20/');
	fs.writeFileSync(path.join(stage, 'ps/COMMIT'), `${PIN}\n`);
	sync(path.join(engine.dir, 'vgc'), 'vgc');
	fs.rmSync(path.join(stage, '.cache'), { recursive: true, force: true });
	for (const b of opened) sync(poolFile(loadRow(b.row)), `.cache/allgens/${path.basename(poolFile(loadRow(b.row)))}`);
	const out = '.cache/allgens/batches';
	const status = run(UNRAID, [`ag-oracle-play`, stage, '--image', 'node:22-bookworm', '--cpus', String(jobs), '--memory', '4', '--minutes', '600', '--wait', '60',
		'--env', 'PS_DIR=/w/ps', '--env', 'NODE_PATH=/w/ps/modules', ...opened.flatMap(b => ['--get', `${out}/${b.batch}`]), '--',
		'node', 'tools/allgens/allgens.js', 'run-opened', '--vgc', '/w/vgc', '--jobs', String(jobs), ...opened.map(b => b.batch)]);
	for (const b of opened) {
		const from = path.join(stage, out, b.batch);
		if (!fs.existsSync(path.join(from, 'summary.json'))) continue;
		fs.rmSync(batchDir(b.batch), { recursive: true, force: true });
		fs.mkdirSync(path.dirname(batchDir(b.batch)), { recursive: true });
		fs.renameSync(from, batchDir(b.batch));
	}
	if (status) throw new Error(`unraid-run exited ${status}`);
}

(async () => {
	const command = commands[argv[0] || 'help'];
	if (!command) throw new Error(`no command ${argv[0]}\n\n${HELP}`);
	await command();
})().catch(e => {
	console.error(e.message);
	process.exitCode = 1;
});
