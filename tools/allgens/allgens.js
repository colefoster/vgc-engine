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
const { checkDist, DIST_SHA, PIN, PS_DIR } = require('./lib/ps.js');
const { DOCS, ROWS, REPO, SETS, loadRow } = require('./lib/rows.js');
const { CACHE, file: poolFile, loadPool } = require('./lib/pool.js');
const { readResults, runFinal, runGames } = require('./lib/batch.js');
const { build, DEX, engineCommit, ENGINES, UNRAID } = require('./lib/build.js');
const { finalsOf, unfit } = require('./lib/finals.js');
const { check: checkImpossible, proof } = require('./lib/impossible.js');
const { check: checkListed, GAMES, prove } = require('./lib/listed.js');
const ledger = require('./lib/ledger.js');
const missed = require('./lib/missed.js');
const { summarize, summarizeHandlers } = require('./lib/coverage.js');
const { prepare } = require('./lib/team.js');
const { seal, unseal } = require('./lib/seal.js');
const { checkSeeds } = require('./lib/seeds.js');
const { watchPasses } = require('./lib/unrepeated.js');
const { toolVersion } = require('./lib/version.js');
const { gameOptions } = require('./lib/play.js');
const { wanted } = require('./lib/want.js');

const HELP = `node tools/allgens/allgens.js <command>

  build [--src DIR] [--where mac|unraid]     build the engine of a checkout into .cache/allgens/engine/<commit>-<os>
  engines                                    the engines built so far
  pool [ROWS]                                build the legal pools and print their sizes
  batch ROWS --count N [--space dev|final] [--part uniform|mechanics] [--engine NAME] [--where mac|unraid] [--jobs N]
        [--from N]                           take fresh seeds in the ledger, N games for each part, play and score them. After
                                             a final that did not pass, another first needs one of its missed games to
                                             match: this replays them, on the Mac, on the same engine commit
  finish BATCH [--where mac|unraid] [--jobs N]
                                             play a batch that broke or was cut off: the same games on the same engine
  reopen FINAL --why CAUSE --approved-by NAME
                                             after a final whose only misses don't come back: allow another
  dismiss BATCH --why TEXT --approved-by NAME
                                             a bad development batch on an abandoned branch no longer counts against a row
  tests [--src DIR] [--serial]               run CI's test and Python jobs for a commit on unraid and record the result
  probe ROWS --count N [--from N] [--part P] [--want LIST] [--plain] [--engine NAME] [--where mac|unraid]
        [--jobs N]                           games for finding bugs, never a score and not in the ledger. --want leans on
                                             mechanics: move:surf,ability:drizzle,item:sitrusberry or any handler name;
                                             --plain leaves out shiny Pokemon and cosmetic formes
  lines ROWS [--count N] [--from N] [--scenarios] [--gate FILE] [--jobs N] [--where mac|unraid]
                                             list the lines of Showdown that no batch and no scenario of a row ever ran, in
                                             docs/accuracy/blind/<row>.txt. Batches add to the counts by themselves; --count
                                             plays N more games a part on Showdown alone, --scenarios and --gate add
                                             recorded ones
  rare ROWS [--budget N] [--jobs N] [--where mac|unraid]
                                             aim games at those places, and keep each that reaches one as a scenario
  handlers BATCH [--called] [--match TEXT]   Showdown effect handlers a batch never ran (or ran to no effect)
  triage BATCH [--limit N]                   misses by first difference, biggest group first (marks the batch read)
  show BATCH GAME [--full]                   one miss, both sides (marks the batch read)
  replay BATCH GAME --engine DIR             play a game of a batch again, on any engine (marks the batch read)
                                             these three refuse a final that did not fail, unless --give-up-final: reading
                                             its games takes its pass away
  inputs FILE --engine DIR                   compare saved games: input logs as ps-fuzz.cjs writes them (no ledger)
  coverage BATCH [--all] [--publish]         what the batch exercised and never did; --publish writes the names to
                                             docs/accuracy/never/<row>.json, as scoring a batch does
  clean [--to MB] [--all [--unread]]         shrink .cache/allgens (batch and probe keep it under 300 MB by themselves). Misses of
                                             a development batch stay until two days after someone read it, unless --unread is given
  scoreboard                                 rewrite docs/accuracy/ALL-GENS.md from the ledger
  scenarios mine [SETS] [--only TARGETS | --scripted | --twins] [--budget N] [--jobs N] [--where mac|unraid]
                                             find and record scenarios for every move, ability and handler
  scenarios gate [SETS] [--engine DIR] [--match TEXT] [--update]
                                             run them on an engine (lib/gate.js does it without Showdown)
  scenarios report                           rewrite docs/accuracy/SCENARIOS.md
  repeat BATCH... [--where mac|unraid] [--jobs N]
                                             play the coverage pass of scored finals again and name the games that differ from
                                             the first pass; changes no score
  seeds ROWS --engine DIR [--count N] [--from N] [--jobs N] [--where mac|unraid]
                                             compare the random generators after every input, on games of their own; not a
                                             score. "seeds --build [--src DIR] [--where mac|unraid]" makes the engine for it
  impossible [ROW ABILITY...]                check that no legal team can have the names of impossible.json, or these
  listed [--games N] [--jobs N]              play every name of listed.json against a blank stand-in, and keep the counts
                                             in docs/accuracy/stand-ins.json. A name that makes a difference can't be listed
  scenario ROW TARGET --engine DIR           one scenario next to Showdown, e.g. gen9singles ability:trace
  formats                                    rewrite tools/allgens/formats.json: how a battle starts in every row
  selfcheck [ROWS] [--games N] [--only TEXT] prove the comparer: Showdown against itself, and planted faults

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
const git = (dir, ...a) => execFileSync('git', ['-C', dir, ...a], { encoding: 'utf8' }).trim();

// The self-check tries finals on a throwaway ledger while the tool is being changed.
const toolDirty = () => !(process.env.ALLGENS_LEDGER && process.env.ALLGENS_ANY_TOOL) && git(REPO, 'status', '--porcelain', '--', 'tools/allgens') !== '';

const named = engine => engine.commit + (engine.dirty ? '-dirty' : '');
/** For the line of a result. */
const on = engine => ` on engine ${named(engine).replace(/^(.{12})[0-9a-f]*/, '$1')}`;

/**
 * An engine by folder or name, else the build of exactly the engine commit of this checkout. Never another one: numbers
 * for an engine that nobody named get reported for the wrong commit. The programs of `seeds --build` are kept beside the
 * engines and are not engines. Prints the commit, unless `quiet`.
 */
function findEngine(name, where, { seeds = false, quiet = false } = {}) {
	const suffix = where === 'unraid' ? '-linux' : `-${process.platform}`;
	const has = d => fs.existsSync(path.join(d, 'engine.json'));
	const stop = why => {
		const all = (fs.existsSync(ENGINES) ? fs.readdirSync(ENGINES) : []).filter(d => d.endsWith(suffix) && /-seeds-/.test(d) === seeds && has(path.join(ENGINES, d))).sort();
		throw new Error(`${why}. ${all.length ? `There ${all.length === 1 ? 'is' : 'are'} ${all.join(', ')}` : `There is no ${seeds ? 'generator program' : 'engine'} for ${suffix.slice(1)}`}; name one with --engine, or \`${seeds ? 'seeds --build' : 'build'}\` it`);
	};
	let dir;
	if (name) {
		dir = [path.resolve(name), path.join(ENGINES, name)].find(has);
		if (!dir) stop(`no engine ${name}`);
	} else {
		const { commit, dirty } = engineCommit(REPO);
		if (dirty) stop('no --engine, and this checkout has changes to the engine that are not committed');
		dir = path.join(ENGINES, `${commit.slice(0, 12)}${seeds ? '-seeds' : ''}${suffix}`);
		if (!has(dir)) stop(`no --engine, and no build of this checkout's engine commit ${commit.slice(0, 12)}`);
	}
	const info = readJson(path.join(dir, 'engine.json'));
	if ((!!info.seeds || /-seeds-/.test(path.basename(dir))) !== seeds) throw new Error(`${dir} is ${seeds ? 'an engine, not a program of `seeds --build`' : 'a program of `seeds --build`, not an engine'}`);
	if (!info.from) throw new Error(`${dir} was built in a shared target folder, so its commit is not certain; build it again`);
	const sha = createHash('sha256').update(fs.readFileSync(path.join(dir, 'vgc'))).digest('hex');
	if (sha !== info.sha256) throw new Error(`${dir}/vgc is not the binary its engine.json describes`);
	if (!quiet) console.log(`engine ${named(info)} (${path.basename(dir)})`);
	return { dir, ...info };
}

function run(command, args, options) {
	const r = spawnSync(command, args, { stdio: 'inherit', ...options });
	if (r.error) throw r.error;
	return r.status ?? 1; // none when a signal ended it
}

/** Whether this runs under a lockf that someone put in front: waiting for the same lock again would never end. */
function underLock() {
	for (let pid = process.ppid; pid > 1;) {
		const [, parent, command] = spawnSync('ps', ['-o', 'ppid=,command=', '-p', `${pid}`], { encoding: 'utf8' }).stdout.match(/^\s*(\d+) (.*)/) || [];
		if (!parent) return false;
		if (/^(\S*\/)?lockf\b.*sp_heavy\.lock/.test(command)) return true;
		pid = +parent;
	}
	return false;
}

/** A long job on this Mac waits its turn: Cole's bot must be fine, and the lock keeps heavy jobs one at a time. */
function heavy(needed) {
	if (!needed || process.env.ALLGENS_LOCKED || process.platform !== 'darwin') return;
	const check = [path.join(os.homedir(), 'Dev/headquarters/bin/harvest'), path.join(os.homedir(), 'Dev/headquarters/operations/harvest/bin/harvest')].find(f => fs.existsSync(f));
	if (check && run(check, ['bot-check'], { stdio: ['ignore', 'ignore', 'inherit'] })) throw new Error('bot-check says no heavy jobs on this Mac now');
	if (underLock()) { // the lock is held already
		if (os.getPriority() < 10) os.setPriority(10); // as nice does
		return;
	}
	process.exit(run('lockf', ['/tmp/sp_heavy.lock', 'nice', process.execPath, ...process.argv.slice(1)], { env: { ...process.env, ALLGENS_LOCKED: '1' } }));
}

/**
 * Plays games that are scored: against an untouched Showdown, and then once more with the handler recorder for coverage. A
 * game that the recorder changes only lacks coverage; unrepeated.json has its number. Only a final has a salt.
 */
async function runScored(game, salt) {
	const seen = watchPasses(game.dir);
	const s = await runFinal({ ...game, onWorker: seen.watch }, salt);
	seen.write(salt);
	return s;
}

/** A batch's games can only be played again with what they were drawn and played with. */
function sameGames(b) {
	for (const [k, now] of [['showdown', PIN], ['dist', DIST_SHA], ['version', toolVersion()], ['pool', loadPool(loadRow(b.row)).sha]]) {
		if (b[k] !== now) throw new Error(`${b.batch} was opened with ${k} ${b[k]}, and it is ${now} now: its games would be others`);
	}
}

const commands = {
	help: () => console.log(HELP),

	build() {
		const [src, where] = [path.resolve(flag('src', REPO)), flag('where', 'unraid')];
		heavy(where === 'mac');
		console.log(build({ src, where }));
		prune();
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
		const part = flag('part');
		const jobs = +flag('jobs', where === 'unraid' ? 4 : 6);
		const engine = findEngine(flag('engine'), where);
		if (argv.length > 2) throw new Error(`batch does not take ${argv.slice(2).join(' ')}`);
		const rows = rowList(argv[1]);
		const parts = part ? [part] : ledger.PARTS;
		const no = space === 'final' && unfit({ engine, dex: DEX, toolDirty: toolDirty() });
		if (no) throw new Error(no);
		heavy(where === 'mac' && rows.length * parts.length * count > 2000);
		const fixed = {};
		if (space === 'final') for (const row of rows) for (const p of parts) fixed[`${row} ${p}`] = await fixedMiss(row, p, engine, where);
		const opened = rows.flatMap(row => parts.map(p => ledger.open({
			row, space, part: p, count, ...(from === undefined ? {} : { from: +from }), ...(fixed[`${row} ${p}`] ? { fixes: fixed[`${row} ${p}`] } : {}), showdown: PIN, dist: DIST_SHA, version: toolVersion(), engine: engine.commit + (engine.dirty ? '-dirty' : ''),
			engineSha: engine.sha256.slice(0, 12), tool: git(REPO, 'rev-parse', '--short=12', 'HEAD') + (toolDirty() ? '-dirty' : ''), pool: loadPool(loadRow(row)).sha,
		})));
		await playOpened(opened, engine, where, jobs);
	},

	async finish() {
		const where = flag('where', 'mac');
		const jobs = +flag('jobs', where === 'unraid' ? 4 : 6);
		const b = ledger.batches().find(x => x.batch === argv[1]);
		if (!b || b.scored) throw new Error(b ? `${b.batch} already has a score` : `no batch ${argv[1]}`);
		const engine = findEngine(flag('engine') || `${b.engine.slice(0, 12)}-${where === 'unraid' ? 'linux' : process.platform}`, where);
		if (engine.commit + (engine.dirty ? '-dirty' : '') !== b.engine) throw new Error(`${b.batch} is for engine ${b.engine}, not ${engine.commit}${engine.dirty ? ' with changes' : ''}`);
		const no = b.space === 'final' && unfit({ engine, dex: DEX, toolDirty: toolDirty() });
		if (no) throw new Error(no);
		sameGames(b);
		heavy(where === 'mac' && b.count > 2000);
		await playOpened([b], engine, where, jobs);
	},

	async probe() {
		const where = flag('where', 'mac');
		const inside = flag('vgc'); // in the unraid container
		const count = +flag('count', 500);
		const from = +flag('from', 0);
		const jobs = +flag('jobs', where === 'unraid' ? 4 : 6);
		const [want, part] = [flag('want'), flag('part', 'mechanics')];
		const plain = has('plain');
		const rows = rowList(argv[1]);
		const options = { part, plain, ...(want ? { want: want.split(',') } : {}) };
		for (const row of want ? rows : []) {
			const { problems } = wanted(loadRow(row), prepare(loadRow(row), loadPool(loadRow(row))), options.want);
			if (problems.length) throw new Error(`${row} can't have ${problems.join(', ')}`);
		}
		const ids = rows.map(row => `${row}-probe-${part}-${from}`);
		const engine = inside ? null : findEngine(flag('engine'), where);
		if (inside || where === 'mac') {
			const vgc = inside || path.join(engine.dir, 'vgc');
			heavy(rows.length * count > 2000);
			for (const [i, row] of rows.entries()) await runScored({ row, prefix: `${row}|probe|${part}|`, from, count, command: [vgc, 'sim'], dir: batchDir(ids[i]), jobs, options });
		} else {
			// What an earlier probe left must not be taken for this one's result.
			for (const id of ids) fs.rmSync(batchDir(id), { recursive: true, force: true });
			onUnraid({
				rows, engine, jobs, get: ids.map(id => `.cache/allgens/batches/${id}`),
				args: ['probe', rows.join(','), '--count', String(count), '--from', String(from), '--part', part, ...(plain ? ['--plain'] : []), ...(want ? ['--want', want] : [])],
			});
		}
		if (inside) return;
		for (const id of ids) {
			const s = readJson(path.join(batchDir(id), 'summary.json'));
			console.log(`${id}: ${s.identical}/${s.games} identical${on(engine)} (a probe, not a score)${withoutCoverage(s)}${s.toolErrors ? `, ${s.toolErrors} TOOL ERRORS` : ''}`);
		}
		prune();
	},

	/** What CI's test job runs, on a clean export of the commit. */
	reopen: () => ledger.reopen(argv[1], { why: flag('why'), by: flag('approved-by') }),
	dismiss: () => ledger.dismiss(argv[1], { why: flag('why'), by: flag('approved-by') }),
	async tests() {
		const { commit, results } = await require('./lib/build.js').testSuite(path.resolve(flag('src', REPO)), { serial: has('serial') });
		const ok = results.every(r => r.status === 0);
		ledger.tested({ engine: commit, ok, results });
		for (const r of results) console.log(`${r.status ? 'FAIL' : 'ok  '}  ${r.command}: ${r.passed} passed, ${r.failed} failed, ${r.ignored} ignored`);
		if (!ok) process.exitCode = 1;
	},

	handlers() {
		const id = argv[1];
		const [called, match] = [has('called'), flag('match')];
		const { handlers } = readJson(path.join(batchDir(id), 'coverage.json'));
		const h = summarizeHandlers(id.split('-')[0], handlers);
		console.log(`${id}: ${h.total} handlers; ${h.called} ran, ${h.acted} with an effect; ${h.conditions} more of Showdown's own conditions ran`);
		const list = (called ? h.calledOnly : h.never).filter(x => !match || x.includes(match));
		console.log(`${called ? 'ran without a visible effect' : 'never ran'} (${list.length}):`);
		for (const x of list) console.log(`  ${x}`);
	},

	async lines() {
		const [where, inside] = [flag('where', 'mac'), flag('vgc')];
		const jobs = +flag('jobs', where === 'unraid' ? 4 : 6);
		const count = +flag('count', 0);
		const from = +flag('from', 0);
		const [scenarios, gate] = [has('scenarios'), flag('gate')];
		const rows = rowList(argv[1]);
		const todo = rows.flatMap(row => [
			...(count ? ledger.PARTS.map(part => ({ row, part, id: `${row}-lines-${part}-${from}-${count}` })) : []),
			...(scenarios ? [{ row, id: `${row}-lines-scenarios-${require('./lib/gate.js').load(require('./lib/scenarios.js').setOf(row)).sha}` }] : []),
			...(gate ? [{ row, gate, id: `${row}-lines-${path.basename(gate)}-${createHash('sha256').update(fs.readFileSync(gate)).digest('hex').slice(0, 8)}` }] : []),
		]);
		if (where === 'unraid' && !inside && todo.length) {
			if (gate) throw new Error('--gate is for the Mac');
			onUnraid({
				rows, engine: null, jobs, get: todo.map(t => `.cache/allgens/batches/${t.id}`),
				args: ['lines', rows.join(','), '--count', String(count), '--from', String(from), ...(scenarios ? ['--scenarios'] : [])],
			});
		} else {
			if (!inside) heavy(rows.length * count > 1000);
			const { replay, readGate } = require('./lib/replays.js');
			for (const t of todo) {
				if (t.part) {
					await runGames({ row: t.row, prefix: `${t.row}|lines|${t.part}|`, from, count, command: null, dir: batchDir(t.id), jobs, options: { part: t.part, lines: true, coverageOnly: true } });
					continue;
				}
				const { load, writes } = require('./lib/gate.js');
				const row = loadRow(t.row);
				const set = !t.gate && load(require('./lib/scenarios.js').setOf(t.row));
				// A set can have both game types; only the row's own says something about it.
				const games = t.gate ? readGate(t.gate).filter(g => JSON.parse(g[0].slice('>start '.length)).formatid === row.format)
					: set.scenarios.filter(s => loadRow(s.r).doubles === row.doubles).map(s => writes(set.header, s));
				await replay([{ dir: batchDir(t.id), games }], jobs);
			}
		}
		if (inside) return;
		for (const t of todo) recordLines(t.row, t.id);
		const { write } = require('./lib/blind.js');
		for (const row of rows) {
			const r = write(row);
			console.log(`${row}: ${r.games} games and its scenarios; ${r.places} places never ran, in the ${r.functions} functions it uses: ${r.ranks[0]} that other rows of the generation ran, ${r.ranks[1]} in moves, abilities and items, ${r.ranks[2]} in the simulator that other generations ran, ${r.ranks[3]} that nothing ran`);
		}
	},

	/** Looks for games that reach the blind places of a row, and keeps them as scenarios. */
	async rare() {
		const [where, inside] = [flag('where', 'mac'), flag('vgc')];
		const jobs = +flag('jobs', where === 'unraid' ? 4 : 6);
		const budget = +flag('budget', 60);
		const rows = rowList(argv[1]);
		const { mineRare } = require('./lib/rare.js');
		const dir = row => batchDir(`${row}-rare`);
		const file = row => path.relative(REPO, path.join(dir(row), 'spots.json'));
		if (!inside) {
			const { spots } = require('./lib/blind.js');
			for (const row of rows) {
				fs.mkdirSync(dir(row), { recursive: true });
				fs.writeFileSync(path.join(dir(row), 'spots.json'), JSON.stringify(spots(row).spots.map(s => ({ where: s.where, file: s.file, at: s.at, name: s.name }))));
			}
		}
		if (where === 'unraid' && !inside) {
			onUnraid({ rows, engine: null, jobs, give: rows.map(file), get: rows.map(row => `.cache/allgens/batches/${row}-rare`), args: ['rare', rows.join(','), '--budget', String(budget)] });
		} else {
			heavy(!inside);
			for (const row of rows) {
				const spots = readJson(path.join(dir(row), 'spots.json'));
				const r = await mineRare(row, spots, { budget, jobs });
				fs.writeFileSync(path.join(dir(row), 'found.json'), JSON.stringify(r));
				console.log(`${row}: ${spots.length - r.left} of ${spots.length} blind places reached by ${r.found.length} of ${r.games} games`);
			}
		}
		if (inside) return;
		const { addRare, drafted, setOf } = require('./lib/scenarios.js');
		const { writes } = require('./lib/gate.js');
		const { replay } = require('./lib/replays.js');
		const news = await drafted([...new Set(rows.map(setOf))], jobs, () => rows.map(row => [row, addRare(row, readJson(path.join(dir(row), 'found.json')).found)]));
		for (const [row, added] of news) {
			const id = `${row}-lines-rare-${Date.now().toString(36)}`;
			await replay([{ dir: batchDir(id), games: added.map(s => writes({ formats: { [row]: loadRow(row).format } }, s)) }], Math.min(jobs, 4));
			recordLines(row, id);
			require('./lib/blind.js').write(row);
			console.log(`${row}: ${added.length} scenarios added`);
		}
	},

	clean() {
		const [all, too] = [has('all'), has('unread')];
		const [misses, finals] = all ? [too ? [] : unread(), uncopied()] : [[], []];
		if (misses.length || finals.length) throw new Error(`nothing deleted: ${held().why}. ${misses.length ? '--unread deletes unread misses too. ' : ''}${finals.length ? 'Copy the folders of the finals first' : ''}`.trim());
		if (all) fs.rmSync(CACHE, { recursive: true, force: true });
		else prune(+flag('to', 0) * 1e6);
		console.log(`.cache/allgens is ${(size(CACHE) / 1e6).toFixed(0)} MB`);
	},

	// Inside the unraid container: plays batches the ledger already opened. Not for use by hand.
	async 'run-opened'() {
		const [vgc, jobs] = [flag('vgc'), +flag('jobs')];
		for (const id of argv.slice(1)) await runBatch(ledger.batches().find(x => x.batch === id), vgc, jobs);
	},

	/** Compares the random generators after every input: lib/seeds.js. Not a score, and in no ledger. */
	async seeds() {
		const [where, inside] = [flag('where', 'mac'), flag('vgc')];
		if (has('build')) {
			const src = path.resolve(flag('src', REPO));
			heavy(where === 'mac');
			console.log(build({ src, where, seeds: true }));
			return;
		}
		const [count, from, jobs] = [+flag('count', 1000), +flag('from', 0), +flag('jobs', where === 'unraid' ? 4 : 6)];
		const rows = rowList(argv[1]);
		const todo = rows.flatMap(row => ledger.PARTS.map(part => ({ row, part, id: `${row}-seeds-${part}-${from}-${count}` })));
		const engine = inside ? null : findEngine(flag('engine'), where, { seeds: true });
		if (!inside) for (const t of todo) fs.rmSync(batchDir(t.id), { recursive: true, force: true });
		if (where === 'unraid' && !inside) {
			onUnraid({ rows, engine, jobs, get: todo.map(t => `.cache/allgens/batches/${t.id}`), args: ['seeds', rows.join(','), '--count', String(count), '--from', String(from)] });
		} else {
			heavy(!inside && todo.length * count > 2000);
			for (const t of todo) {
				const r = await checkSeeds({ ...t, from, count, command: inside || path.join(engine.dir, 'vgc'), jobs });
				fs.mkdirSync(batchDir(t.id), { recursive: true });
				fs.writeFileSync(path.join(batchDir(t.id), 'seeds.json'), JSON.stringify(r));
			}
		}
		if (inside) return;
		for (const t of todo) {
			const file = path.join(batchDir(t.id), 'seeds.json');
			if (!fs.existsSync(file)) throw new Error(`${t.id} did not come back`);
			const r = readJson(file);
			// The full list stays beside the ledger, by engine: the cache is emptied now and then.
			const kept = path.join(path.dirname(ledger.file()), 'generator', path.basename(engine.dir), `${t.id}.json`);
			fs.mkdirSync(path.dirname(kept), { recursive: true });
			fs.copyFileSync(file, kept);
			console.log(`${t.row} ${t.part}: the generator differs in ${r.differ.length} of ${r.games} games${on(engine)} (${r.writes} inputs${r.untold ? `, ${r.untold} of them not comparable` : ''})${r.differ.length ? `; ${r.differ.filter(d => d.stays).length} still differ at the end, ${r.differ.filter(d => d.last).length} of them only after the last input` : ''}`);
			for (const d of r.differ.slice(0, 20)) console.log(`  game ${d.n}: first after input ${d.write} of ${d.of}, at ${d.inputs} inputs${d.stays ? ', to the end' : ''}${d.ahead ? `, by ${Math.abs(d.ahead)} draws too ${d.ahead > 0 ? 'many' : 'few'}` : ''}, ${d.text}${d.engine ? `: ${d.engine}` : ''}`);
		}
	},

	/** Plays the coverage pass of scored finals again, and says which games differ from the first pass. Changes no score. */
	async repeat() {
		const [where, inside, jobs] = [flag('where', 'mac'), flag('vgc'), +flag('jobs', 4)];
		const ids = argv.slice(1);
		const finals = ids.map(id => ledger.batches().find(b => b.batch === id && b.space === 'final' && b.scored) || (() => { throw new Error(`${id} is no scored final`); })());
		if (!inside) {
			finals.forEach(sameGames);
			// What an earlier run left must not be taken for this one's result.
			for (const b of finals) fs.rmSync(batchDir(`${b.batch}-repeat`), { recursive: true, force: true });
		}
		if (where === 'unraid' && !inside) {
			onUnraid({ rows: finals.map(b => b.row), engine: null, jobs, get: ids.map(id => `.cache/allgens/batches/${id}-repeat`), args: ['repeat', ...ids] });
		} else {
			heavy(!inside);
			for (const b of finals) await runGames({ row: b.row, prefix: ledger.prefix(b), from: b.from, count: b.count, command: null, dir: batchDir(`${b.batch}-repeat`), jobs, options: { part: b.part, handlers: true, lines: true, coverageOnly: true, seal: b.salt } });
		}
		if (inside) return;
		for (const b of finals) {
			// The cache is pruned; a copy of the first pass may be kept next to the ledger.
			const first = [batchDir(b.batch), path.join(path.dirname(ledger.file()), 'repeat', b.batch)].find(d => fs.existsSync(path.join(d, 'results.sealed')));
			if (!first) throw new Error(`the results of ${b.batch} are not here any more`);
			const was = new Map(readResults(first, b.salt).map(x => [x.n, x]));
			const back = path.join(batchDir(`${b.batch}-repeat`), 'summary.json');
			const s = fs.existsSync(back) && readJson(back);
			if (!s || s.prefix !== ledger.prefix(b) || s.from !== b.from || s.games !== b.count) throw new Error(`${b.batch}: the second pass did not come back`);
			const other = readResults(path.dirname(back), b.salt).filter(x => !x.sha || x.sha !== was.get(x.n).sha);
			console.log(`${b.batch}: ${other.length} of ${b.count} games differ from the first pass`);
			for (const x of other) console.log(`  game ${x.n}: turns ${was.get(x.n).turns} and ${x.turns}, writes ${was.get(x.n).writes} and ${x.writes}${x.showdownCrash ? `, Showdown crashed: ${x.showdownCrash}` : ''}${x.toolError ? `, ${x.toolError}` : ''}`);
		}
	},

	triage() {
		const id = argv[1];
		const limit = +flag('limit', 25);
		const rows = misses(id, has('give-up-final'));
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
		const giveUp = has('give-up-final');
		const r = misses(id, giveUp).find(x => x.n === +n);
		if (!r) throw new Error(`game ${n} of ${id} is not a miss`);
		console.log(`${r.bucket}, turn ${r.turn}`);
		print(r);
		const { salt } = ledger.batches().find(b => b.batch === id) || {};
		const saved = path.join(batchDir(id), 'misses', `${n}.json.gz${salt ? '.sealed' : ''}`);
		console.log(fs.existsSync(saved) ? `saved: ${saved} (key, diff, writes, showdown, engine)` : 'its text was not saved; use replay');
		if (full && fs.existsSync(saved)) {
			const g = JSON.parse(zlib.gunzipSync(salt ? unseal(fs.readFileSync(saved), salt) : fs.readFileSync(saved)));
			g.writes.slice(0, r.write + 1).forEach((w, i) => console.log(`${w}\n${g.showdown[i].filter(m => m.startsWith('update')).join('\n').split('\n').map(l => `    ${l}`).join('\n')}`));
		}
	},

	async replay() {
		const wanted = flag('engine');
		const giveUp = has('give-up-final');
		const [, id, n] = argv;
		// Only games that were played: a final's must not be seen before its batch takes them.
		const known = ledger.markRead(id, giveUp);
		const saved = path.join(batchDir(id || ''), 'summary.json');
		if (!known && !(id && fs.existsSync(saved))) throw new Error(`no batch ${id}`);
		const b = known ? { ...known, prefix: ledger.prefix(known), options: { part: known.part } } : readJson(saved);
		if (!(+n >= b.from && +n < b.from + b.count)) throw new Error(`${id} has games ${b.from}..${b.from + b.count - 1}, not ${n}`);
		const engine = findEngine(wanted, 'mac');
		const { playGame } = require('./lib/play.js');
		const row = loadRow(b.row);
		const pool = prepare(row, loadPool(row));
		const game = playGame(row, pool, `${b.prefix}${n}`, gameOptions(row, pool, b.options));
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
		const publish = has('publish');
		const { kinds, mechanics } = summarize(id.split('-')[0], readJson(path.join(batchDir(id), 'coverage.json')));
		if (publish) writeNever(ledger.batches().find(b => b.batch === id), kinds);
		console.log(`mechanics used: ${Object.entries(mechanics).map(([k, n]) => `${k} ${n}`).join(', ') || 'none'}`);
		for (const [kind, c] of Object.entries(kinds)) {
			console.log(`${kind}: ${c.exercised}/${c.legal} exercised${c.onTeams === undefined ? '' : `, ${c.onTeams} on teams`}`);
			if (c.never.length) console.log(`  never: ${(every ? c.never : c.never.slice(0, 40)).join(', ')}${!every && c.never.length > 40 ? ` and ${c.never.length - 40} more` : ''}`);
		}
	},

	async scenarios() {
		const { drafted, mine, report, script, twins } = require('./lib/scenarios.js');
		const { draftOf, recorded } = require('./lib/gate.js');
		const what = argv[1];
		const jobs = +flag('jobs', 6);
		if (what === 'mine') {
			const [budget, where, inside, only] = [+flag('budget', 600), flag('where', 'mac'), flag('vgc'), flag('only')];
			const sets = argv[2] ? argv[2].split(',') : Object.keys(SETS);
			const unknown = sets.find(s => !SETS[s]);
			if (unknown) throw new Error(`no scenario set ${unknown}; sets: ${Object.keys(SETS).join(', ')}`);
			if (has('scripted')) {
				await drafted(sets, jobs, () => sets.forEach(script));
				return;
			}
			if (has('twins')) {
				heavy(true);
				for (const set of sets) await drafted([set], jobs, () => twins(set, { jobs }));
				return;
			}
			if (where === 'unraid' && !inside) {
				const mined = () => {
					const status = onUnraid({
						rows: sets.flatMap(s => SETS[s].mine), engine: null, jobs, args: ['scenarios', 'mine', sets.join(','), '--budget', String(budget), ...(only ? ['--only', only] : [])],
						get: sets.map(s => path.relative(REPO, draftOf(s))),
					});
					// What a run that broke off had written so far is not a set.
					if (status) throw new Error(`the mining on unraid ended with exit ${status}, so its scenarios are not taken`);
				};
				await drafted(sets, jobs, mined, { all: true });
				return;
			}
			heavy(!inside && !only);
			const record = set => mine(set, { budget, jobs, ...(only ? { only: only.split(',') } : {}) });
			if (inside) process.env.ALLGENS_DRAFT = '1'; // they go back as drafts
			for (const set of sets) await (inside ? record(set) : drafted([set], jobs, () => record(set), { all: true }));
		} else if (what === 'gate') {
			const engine = findEngine(flag('engine'), 'mac');
			const match = flag('match');
			const status = run(process.execPath, [path.join(__dirname, 'lib/gate.js'), '--engine', path.join(engine.dir, 'vgc'), '--jobs', String(jobs),
				...(has('update') ? ['--update'] : []), ...(match ? ['--match', match] : []), '--sets', argv[2] || recorded().join(',')]);
			if (status) process.exitCode = status;
		} else if (what === 'report') report();
		else throw new Error('scenarios mine, gate or report');
	},

	async listed() {
		heavy(true);
		await prove({ jobs: +flag('jobs', 6), games: +flag('games', GAMES) });
		const wrong = checkListed();
		console.log(wrong.length ? wrong.join('\n') : 'every listed name is proven');
		if (wrong.length) process.exitCode = 1;
	},

	async impossible() {
		const row = argv[1];
		if (row) {
			const ids = argv.slice(2).filter(a => !a.startsWith('--'));
			if (!ids.length) throw new Error('impossible ROW ABILITY...');
			const { wrong, played, ...looked } = proof(row, ids);
			console.log(JSON.stringify(looked));
			console.log(wrong.length ? wrong.join('\n') : `no legal team of ${row} can have ${ids.join(', ')}`);
			if (wrong.length) process.exitCode = 1;
			return;
		}
		const wrong = checkImpossible();
		console.log(wrong.length ? wrong.join('\n') : 'no legal team can have any name of impossible.json');
		if (wrong.length) process.exitCode = 1;
	},

	async scenario() {
		const { load, writes } = require('./lib/gate.js');
		const { setOf } = require('./lib/scenarios.js');
		const { header, scenarios } = load(setOf(argv[1]));
		const s = scenarios.find(x => x.t === argv[2] || x.t === `${argv[2]}@${argv[1]}`);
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
	selfcheck: () => require('./lib/selfcheck.js').run(rowList(argv[1] && !argv[1].startsWith('--') ? argv[1] : 'all'), +flag('games', 5), flag('only')),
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

/**
 * { batch, game }: a game that the last final of this part missed, that its engine still misses and that matches on this
 * engine, if there is one. It is the saved game, not one drawn again: another version of the tool or pool would draw another.
 */
async function fixedMiss(row, part, engine, where) {
	const last = finalsOf(ledger.batches(), row, part).at(-1);
	if (!last || !last.scored || last.state === 'passed' || last.reopened) return null;
	const games = missed.usable(ledger.file(), last);
	if (!games.length) return null;
	const build = commit => {
		const name = `${commit.slice(0, 12)}-${process.platform}`;
		if (!fs.existsSync(path.join(ENGINES, name, 'engine.json'))) throw new Error(`${last.batch} missed games that are replayed here first, and there is no build of ${commit.slice(0, 12)} for this machine: \`build\` it (${name})`);
		return findEngine(name, 'mac', { quiet: true });
	};
	const here = where === 'mac' ? engine : build(engine.commit);
	const before = build(last.engine);
	for (const [e, commit] of [[here, engine.commit], [before, last.engine]]) {
		const no = e.commit === commit ? unfit({ engine: e, dex: DEX, toolDirty: false }) : `it is a build of ${e.commit}`;
		if (no) throw new Error(`${e.dir}: ${no}`);
	}
	const { runEngine } = require('./lib/engine.js');
	const { compare } = require('./lib/compare.js');
	// Says nothing about the games: their causes stay sealed.
	const play = async (saved, e) => {
		const answer = await runEngine(saved.writes, [path.join(e.dir, 'vgc'), 'sim']);
		return missed.still(saved, answer, compare(saved.showdown, answer));
	};
	for (const game of games) {
		const saved = missed.read(ledger.file(), last, game);
		if (await play(saved, here) !== 'gone') continue;
		const then = await play(saved, before);
		if (then === 'misses') return { batch: last.batch, game };
		if (then === 'gone') ledger.gone(last.batch, [game]); // It went away by itself, so it says nothing about a fix.
		else console.error(`${last.batch}: the engine that failed broke down in another way than it did in the final, so this game shows no fix`);
	}
	return null;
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

/**
 * Folders of development batches with saved misses that nobody has read, by the ledger. A look at one game marks a batch
 * read, so the others stay for two days after it. Nobody needs those of a voided one.
 */
function unread() {
	return ledger.batches().filter(b => b.space === 'dev' && !b.void && !(Date.parse(b.read) < Date.now() - 2 * 86_400_000)).map(b => batchDir(b.batch))
		.filter(d => fs.existsSync(path.join(d, 'misses')) && fs.readdirSync(path.join(d, 'misses')).length);
}

/** Folders with a final's sealed results that have no copy in finals-results, next to the ledger. */
function uncopied() {
	const batches = path.join(CACHE, 'batches');
	const same = (a, b) => fs.existsSync(b) && fs.readFileSync(a).equals(fs.readFileSync(b));
	return (fs.existsSync(batches) ? fs.readdirSync(batches) : []).filter(d => {
		const f = path.join(batches, d, 'results.sealed');
		return fs.existsSync(f) && !same(f, path.join(path.dirname(ledger.file()), 'finals-results', d, 'results.sealed'));
	}).map(d => path.join(batches, d));
}

/** What prune never deletes: { dirs, why }, the reasons as text. */
function held() {
	const [misses, finals] = [unread(), uncopied()];
	const names = l => l.map(d => path.basename(d)).join(', ');
	return {
		dirs: [...new Set([...misses, ...finals])],
		why: [
			...(misses.length ? [`misses that nobody has read, or first read in the last two days (\`triage BATCH\` shows them): ${names(misses)}`] : []),
			...(finals.length ? [`finals whose folder has no copy in ${path.join(path.dirname(ledger.file()), 'finals-results')}: ${names(finals)}`] : []),
		].join('; '),
	};
}

/**
 * Deletes what can be made again, cheapest loss first, until the cache fits: saved misses, old batches, old engines, builds.
 * What `held` names stays and does not count against the limit, so that a pile of it does not push out newer work.
 */
function prune(limit = LIMIT * 0.9) {
	const { dirs, why } = held();
	const oldest = (dir, newest) => (fs.existsSync(dir) ? fs.readdirSync(dir).map(x => path.join(dir, x)) : [])
		.sort((a, b) => fs.statSync(a).mtimeMs - fs.statSync(b).mtimeMs).slice(0, newest ? -newest : undefined);
	const batches = path.join(CACHE, 'batches');
	const victims = () => [
		...oldest(batches, limit ? 6 : 0).map(d => path.join(d, 'misses')), ...oldest(batches, limit ? 6 : 0),
		...oldest(ENGINES, 4), ...oldest(batches, 0),
	];
	const stays = dirs.reduce((n, d) => n + size(d), 0);
	let total = size(CACHE) - stays;
	for (const f of total > limit ? victims() : []) {
		if (total <= limit) break;
		if (dirs.some(d => f === d || f === path.join(d, 'misses'))) continue;
		total -= size(f);
		fs.rmSync(f, { recursive: true, force: true });
	}
	if (dirs.length && total + stays > limit) console.error(`${limit ? `the cache has ${((total + stays) / 1e6).toFixed(0)} MB, more than its ${(limit / 1e6).toFixed(0)}, because it keeps` : 'kept:'} ${why}`);
}

function print(r) {
	const clip = s => (s === null || s === undefined ? '(nothing)' : s.length > 400 ? `${s.slice(0, 400)}…` : s);
	for (const line of r.context || []) console.log(`      ${clip(line)}`);
	if (r.at) console.log(`    at ${r.at.path}\n    showdown  ${clip(r.at.showdown)}\n    engine    ${clip(r.at.engine)}`);
	else console.log(`    showdown  ${clip(r.ps)}\n    engine    ${clip(r.vgc)}`);
	if (r.failure) console.log(`    ${r.failure.kind} at write ${r.failure.write}: ${clip(r.failure.text)}`);
}

function misses(id, giveUp) {
	const dir = batchDir(id || '');
	if (!id || !fs.existsSync(path.join(dir, 'summary.json'))) throw new Error(`no batch ${id} here; batches: ${ledger.batches().map(b => b.batch).join(', ')}`);
	const b = ledger.markRead(id, giveUp);
	return readResults(dir, b && b.salt).filter(r => r.identical === false);
}

async function runBatch(b, vgc, jobs) {
	if (!b.part) throw new Error(`${b.batch} is from before games had parts`);
	const game = { row: b.row, prefix: ledger.prefix(b), from: b.from, count: b.count, command: [vgc, 'sim'], dir: batchDir(b.batch), jobs, options: { part: b.part } };
	try {
		const s = await runScored(game, b.salt);
		if (b.space === 'final') await playAgain(b, vgc).catch(e => console.error(`${b.batch}: its timeouts could not be played again: ${e.message}`));
		if (s.pool !== b.pool) throw new Error(`the pool changed since ${b.batch} was opened`);
	} catch (e) {
		// One batch's trouble is no reason to leave the others without a score.
		fs.rmSync(batchDir(b.batch), { recursive: true, force: true });
		fs.mkdirSync(batchDir(b.batch), { recursive: true });
		fs.writeFileSync(path.join(batchDir(b.batch), 'broke.txt'), e.message);
	}
}

/** Plays batches the ledger has opened, and gives each its score or the reason it has none. */
async function playOpened(opened, engine, where, jobs) {
	// What an earlier batch of the same name left here must not be taken for this one's result.
	for (const b of opened) fs.rmSync(batchDir(b.batch), { recursive: true, force: true });
	if (where === 'unraid') {
		try {
			onUnraid({
				rows: opened.map(b => b.row), engine, jobs, get: opened.map(b => `.cache/allgens/batches/${b.batch}`), args: ['run-opened', ...opened.map(b => b.batch)],
			});
		} catch (e) {
			console.error(e.message); // the batches without a result are recorded as such below
		}
	} else for (const b of opened) await runBatch(b, path.join(engine.dir, 'vgc'), jobs);
	for (const b of opened) {
		const [summary, why] = ['summary.json', 'broke.txt'].map(f => path.join(batchDir(b.batch), f));
		const s = fs.existsSync(summary) && readJson(summary);
		if (s && s.prefix === ledger.prefix(b) && s.from === b.from && s.count === b.count && s.games === b.count) {
			score(b);
			continue;
		}
		const text = s ? 'what came back is the result of other games' : fs.existsSync(why) ? fs.readFileSync(why, 'utf8') : 'it did not come back';
		ledger.failed(b.batch, text);
		console.log(`${b.batch}: NO SCORE: ${text}. \`finish ${b.batch}\` plays the same games again`);
		process.exitCode = 1;
	}
	commands.scoreboard();
	prune();
}

/**
 * Keeps the games that a final missed, for a later one to show that one of them is fixed. Left out is what can't show a
 * fix: Showdown's own crashes, and timeouts and errors of this tool that did not come back (playAgain).
 */
function keepMissed(b) {
	try {
		const again = path.join(batchDir(b.batch), 'again.json');
		const back = fs.existsSync(again) ? readJson(again) : [];
		const sure = readResults(batchDir(b.batch), b.salt).filter(r => r.identical === false && !r.showdownCrash && (!passing(r) || back.includes(r.n)));
		return missed.keep(ledger.file(), b.batch, batchDir(b.batch), sure.map(r => r.n));
	} catch (e) {
		// The score stands whatever happens here.
		console.error(`${b.batch}: its missed games were not kept: ${e.message}`);
		return { missed: [], keepError: e.message };
	}
}
/** A miss that may go away by itself. */
const passing = r => !!r.toolError || !!(r.failure && r.failure.kind === 'timeout');

/** Plays a final's timeouts and tool errors once more, and writes the numbers of those that miss again to again.json. */
async function playAgain(b, vgc) {
	const doubtful = readResults(batchDir(b.batch), b.salt).filter(r => r.identical === false && passing(r));
	const { runEngine } = require('./lib/engine.js');
	const { compare } = require('./lib/compare.js');
	const { playGame } = require('./lib/play.js');
	const row = loadRow(b.row);
	const pool = prepare(row, loadPool(row));
	const back = await missed.again(doubtful.map(r => r.n), async n => {
		const key = `${ledger.prefix(b)}${n}`;
		const game = playGame(row, pool, key, gameOptions(row, pool, { part: b.part }));
		if (game.crash) return false;
		const engine = await runEngine(game.writes, [vgc, 'sim']);
		const diff = compare(game.segments, engine);
		if (!diff) return false;
		const text = zlib.gzipSync(JSON.stringify({ key, diff, writes: game.writes, showdown: game.segments, engine: engine.segments, failure: engine.failure }));
		fs.writeFileSync(path.join(batchDir(b.batch), 'misses', `${n}.json.gz.sealed`), seal(text, b.salt));
		return true;
	});
	fs.writeFileSync(path.join(batchDir(b.batch), 'again.json'), JSON.stringify(back));
}

function score(b) {
	const s = readJson(path.join(batchDir(b.batch), 'summary.json'));
	const { kinds, mechanics } = summarize(b.row, readJson(path.join(batchDir(b.batch), 'coverage.json')));
	const coverage = Object.fromEntries(Object.entries(kinds).map(([k, c]) => [k, [c.exercised, c.legal]]));
	const { games, identical, showdownCrashes, toolErrors, refused, crash, timeout, seconds, gamesPerSecond, jobs, turns, coverageErrors } = s;
	// A final batch's causes stay out of the ledger: reading them would make it a development batch.
	const other = path.join(batchDir(b.batch), 'unrepeated.json');
	const unrepeated = fs.existsSync(other) ? readJson(other).slice(0, 100) : undefined;
	const causes = b.space === 'final' ? undefined : Object.entries(s.buckets).slice(0, 5);
	ledger.scored(b.batch, { games, identical, ...(b.space === 'final' ? keepMissed(b) : {}), showdownCrashes, toolErrors, refused, crash, timeout, turns, seconds, gamesPerSecond, jobs, coverage, mechanics, causes, coverageErrors, unrepeated });
	writeNever(b, kinds);
	recordLines(b.row, b.batch);
	console.log(`${b.batch}: ${identical}/${games} (${(100 * identical / games).toFixed(2)}%)${on({ commit: b.engine })}, ${gamesPerSecond} games/s on ${jobs} jobs${refused ? `, ${refused} refused` : ''}${crash ? `, ${crash} engine crashes` : ''}${timeout ? `, ${timeout} timeouts` : ''}${showdownCrashes ? `, ${showdownCrashes} Showdown crashes` : ''}${toolErrors ? `, ${toolErrors} TOOL ERRORS` : ''}${withoutCoverage(s)}`);
}

const withoutCoverage = ({ coverageErrors: n }) => (n ? `; ${n} games came out differently with the recorder on, and only lack coverage` : '');

/** Adds what a batch ran of Showdown's lines to the row's counts, which every worktree shares. */
function recordLines(row, id) {
	const file = path.join(batchDir(id), 'lines.json');
	if (!fs.existsSync(file)) return;
	require('./lib/blind.js').record(row, id, readJson(path.join(batchDir(id), 'summary.json')).games, readJson(file));
	fs.rmSync(file);
}

/** docs/accuracy/never/<row>.json: what the newest batch of each part never exercised, by name. Only a final replaces a final's. */
function writeNever(b, kinds) {
	const dir = path.join(DOCS, 'never');
	const file = path.join(dir, `${b.row}.json`);
	const all = fs.existsSync(file) ? readJson(file) : {};
	if (b.space !== 'final' && /-final-/.test((all[b.part] || {}).batch)) return;
	all[b.part] = { batch: b.batch, games: b.count, ...Object.fromEntries(Object.entries(kinds).map(([k, c]) => [k, c.never.join(', ')])) };
	fs.mkdirSync(dir, { recursive: true });
	fs.writeFileSync(file, `${JSON.stringify(Object.fromEntries(ledger.PARTS.filter(p => all[p]).map(p => [p, all[p]])), null, 1)}\n`);
}

/**
 * Runs this tool in a container on unraid with `args`, and brings back `get`. It gets a copy of the tool, the pinned
 * Showdown, the rows' pools, the ledger and the engine. Every run has its own name, folder and stage, because several
 * worktrees share the machine; its folder there is removed once the results are here.
 */
// Measured with 4 jobs: batches hold up to 1.8 GB, runs on Showdown alone 0.9 GB.
function onUnraid({ rows, engine, jobs, args, get, give = [] }) {
	const name = `ag-oracle-${args[0]}-${Date.now().toString(36)}${process.pid.toString(36)}`;
	const stage = path.join(CACHE, 'stage', name);
	const sync = (from, to, ...more) => {
		fs.mkdirSync(path.dirname(path.join(stage, to)), { recursive: true });
		const status = run('rsync', ['-a', ...more, from, path.join(stage, to)]);
		if (status) throw new Error(`rsync ${from} exited ${status}`);
	};
	try {
		sync(`${REPO}/tools/allgens/`, 'tools/allgens/');
		if (fs.existsSync(ledger.file())) sync(ledger.file(), 'seeds.jsonl');
		for (const d of ['sim', 'lib', 'data', 'config']) sync(`${PS_DIR}/dist/${d}/`, `ps/dist/${d}/`, '--exclude=*.map');
		// unraid-run leaves node_modules out, so Showdown's one runtime dependency goes under another name, on NODE_PATH.
		sync(`${PS_DIR}/node_modules/ts-chacha20/`, 'ps/modules/ts-chacha20/');
		fs.writeFileSync(path.join(stage, 'ps/COMMIT'), `${PIN}\n`);
		for (const f of give) sync(path.join(REPO, f), f);
		if (engine) sync(path.join(engine.dir, 'vgc'), 'vgc');
		for (const row of new Set(rows)) {
			loadPool(loadRow(row));
			sync(poolFile(loadRow(row)), `.cache/allgens/${path.basename(poolFile(loadRow(row)))}`);
		}
		const status = run(UNRAID, [name, stage, '--image', 'node:22-bookworm', '--cpus', String(jobs), '--memory', ['run-opened', 'probe', 'repeat', 'seeds'].includes(args[0]) ? '3' : '2', '--minutes', '600', '--wait', '60',
			'--env', 'PS_DIR=/w/ps', '--env', 'ALLGENS_LEDGER=/w/seeds.jsonl', '--env', 'NODE_PATH=/w/ps/modules', ...(process.env.ALLGENS_NEED ? ['--env', `ALLGENS_NEED=${process.env.ALLGENS_NEED}`] : []),
			...get.flatMap(g => ['--get', g]), '--', 'node', 'tools/allgens/allgens.js', ...args, '--vgc', '/w/vgc', '--jobs', String(jobs)]);
		let back = 0;
		for (const g of get) {
			const [from, to] = [path.join(stage, g), g.startsWith('.cache/allgens/') ? path.join(CACHE, g.slice('.cache/allgens/'.length)) : path.join(REPO, g)];
			if (!fs.existsSync(from)) continue;
			fs.rmSync(to, { recursive: true, force: true });
			fs.mkdirSync(path.dirname(to), { recursive: true });
			fs.renameSync(from, to);
			back++;
		}
		if (back === get.length) run(UNRAID, ['--clean', name, '--apply']);
		else console.error(`${back} of ${get.length} results came back from ${name} (exit ${status}); its folder on unraid is still there`);
		return status;
	} finally {
		fs.rmSync(stage, { recursive: true, force: true });
	}
}

(async () => {
	const command = commands[argv[0] || 'help'];
	if (!command) throw new Error(`no command ${argv[0]}\n\n${HELP}`);
	checkDist();
	await command();
})().catch(e => {
	console.error(e.message);
	process.exitCode = 1;
});
