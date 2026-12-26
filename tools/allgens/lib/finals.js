// The rules for final scores, so that nobody passes by trying again. ledger.js asks mayOpen before it opens a final, and the
// scoreboard asks verdict.
//
//   - A final is one part of one row on one engine commit, NEED games, and there is one of them. It is never voided.
//   - One that failed or was read stays an attempt that didn't pass. The next needs a newer engine commit that changes the
//     engine's code, on which a game that the last one missed now matches (`batch` replays the saved games and names it), and
//     first a development batch of NEED games on that commit with at most ALLOWED misses. When all it missed were timeouts
//     and errors that don't come back, no game can show a fix, and someone has to approve the next one by name (`reopen`).
//   - One that never finished has to be finished (`finish`) before there is another. Its games are fixed by its salt, so it
//     can only come out one way.
//   - A final that passed can be played again on the same engine once the tool, the pool or Showdown has changed. Every final
//     on that engine then has to pass.
'use strict';
const { spawnSync } = require('child_process');
const { complete } = require('./build.js');
const { REPO } = require('./rows.js');
const { realChanges } = require('./rust.js');

// A throwaway ledger may ask for fewer games, to test the way there.
const NEED = (process.env.ALLGENS_LEDGER && +process.env.ALLGENS_NEED) || 20000;
const ALLOWED = 12;
const MADE_WITH = ['showdown', 'dist', 'version', 'pool'];

const misses = b => b.count - b.identical;
/** A batch is in line with the bar, whatever its size. */
const inLine = b => misses(b) * NEED <= ALLOWED * b.count;
const same = (a, b) => MADE_WITH.every(k => a[k] && a[k] === b[k]);

const git = (...a) => spawnSync('git', ['-C', REPO, ...a], { encoding: 'utf8', maxBuffer: 1 << 28 }); // battle.rs has megabytes
const clean = sha => `${sha}`.replace('-dirty', '');
const repo = {
	/** b has everything a has. */
	contains: (b, a) => clean(a) === clean(b) || git('merge-base', '--is-ancestor', clean(a), clean(b)).status === 0,
	/** Whether the engine's code differs between two commits. */
	changed: (a, b) => {
		const r = git('diff', '--name-status', '--no-renames', clean(a), clean(b), '--', 'crates');
		if (r.status !== 0) return false;
		const how = new Map(r.stdout.split('\n').filter(Boolean).map(l => l.split('\t').reverse()));
		return realChanges([...how.keys()], (file, side) => {
			if (how.get(file) === (side === 'a' ? 'A' : 'D')) return '';
			const text = git('show', `${clean(side === 'a' ? a : b)}:${file}`);
			if (text.status !== 0) throw new Error(`git show ${file}: ${text.error || text.stderr}`);
			return text.stdout;
		}).length > 0;
	},
};

/** passed, failed, read or unfinished. */
function state(b) {
	if (b.status === 'read') return 'read';
	if (!b.scored) return 'unfinished';
	return b.count === NEED && misses(b) <= ALLOWED ? 'passed' : 'failed';
}

/** Every final ever opened for a part of a row, oldest first, with its attempt number. */
const finalsOf = (all, row, part) => all.filter(b => b.space === 'final' && b.row === row && b.part === part)
	.sort((a, b) => (a.opened < b.opened ? -1 : 1)).map((b, i) => ({ ...b, attempt: i + 1, state: state(b) }));

/** null, or why no final can be played on this engine with this tool. Opening one and finishing one both ask. */
function unfit({ engine, dex, toolDirty }) {
	if (engine.seeds) return 'that is the program of `seeds --build`, not an engine';
	if (engine.dirty) return 'a final score needs an engine built from a clean commit';
	if (engine.dex !== dex) return `the engine was built from other dex data (${engine.dex}, not ${dex})`;
	return toolDirty ? 'a final score needs tools/allgens committed' : null;
}

/** null, or why this final can't be opened. b has row, part, count, engine and what it is made with. */
function mayOpen(all, b, git = repo) {
	if (b.count !== NEED) return `a final has ${NEED} games`;
	const before = finalsOf(all, b.row, b.part);
	const here = before.filter(x => x.engine === b.engine);
	const stuck = here.find(x => x.state !== 'passed');
	if (stuck) return `${stuck.batch}, on this engine commit, is ${stuck.state}, and the first final counts`;
	if (here.some(x => same(x, b))) return `${here[0].batch} already passed on this engine commit`;
	const last = before.at(-1);
	if (!last || last.state === 'passed') return null;
	if (!last.scored) return `${last.batch} is unfinished: \`finish\` it first, with the tool and the engine it was opened with`;
	if (!git.contains(b.engine, last.engine) || !git.changed(last.engine, b.engine)) return `${last.batch} is ${last.state}: the next final needs a newer engine commit that changes the engine's code, not only comments or tests`;
	const { fixes } = b;
	const missed = last.missed || [];
	const fixed = fixes && fixes.batch === last.batch && missed.includes(fixes.game);
	if (misses(last) > 0 && !fixed && !last.reopened) {
		return missed.length ? `${last.batch} is ${last.state}, and none of the games it missed is shown to be fixed by this engine (\`reopen\` is for when none can be replayed)`
			: `${last.batch} is ${last.state} by misses that did not come back or can't be replayed: another needs its cause and an approver, with \`reopen\``;
	}
	const ready = all.some(x => x.space === 'dev' && !x.void && x.row === b.row && x.part === b.part && x.engine === b.engine && same(x, b) &&
		x.opened > last.opened && x.scored && x.count >= NEED && misses(x) <= ALLOWED);
	return ready ? null : `${last.batch} is ${last.state}: the next final first needs a development batch of ${NEED} games on this engine commit with at most ${ALLOWED} misses`;
}

/** Whether a batch's engine is part of main or of the row's newest engine. */
const inUse = (all, bad, git = repo) => git.contains('main', bad.engine) || git.contains(all.filter(b => b.row === bad.row).reduce((a, b) => (b.opened > a.opened ? b : a)).engine, bad.engine);
/** Whether a bad batch was dismissed because its branch is abandoned. That ends when an engine with its changes is used again. */
const abandoned = (all, bad, git = repo) => !!bad.dismissed && !inUse(all, bad, git) && !all.some(b => b.batch !== bad.batch && b.opened > bad.dismissed.at && git.contains(b.engine, bad.engine));

/**
 * { state: 'yes' | 'no' | 'regressed', why } for a row. scenarios is scenarios.js's table, tests the suite's results by
 * commit, and current what a score would be made with today.
 */
function verdict({ all, row, parts, scenarios, tests, current }, git = repo) {
	const why = [];
	const finals = parts.map(part => finalsOf(all, row, part));
	const last = finals.map(f => f.at(-1));
	parts.forEach((part, i) => {
		if (!last[i]) why.push(`no ${part} final`);
		else if (last[i].state !== 'passed') why.push(`${part} final ${last[i].state === 'unfinished' ? 'running, or cut off' : last[i].state}`);
		else if (!same(last[i], current)) why.push(`${part} final made with another tool, pool or Showdown`);
	});
	const engine = last[0] && last[0].engine;
	if (last.every(Boolean)) {
		if (last.some(b => b.engine !== engine)) why.push('finals on two engine commits');
		else if (finals.flat().some(b => b.engine === engine && b.state !== 'passed' && !last.includes(b))) why.push('another final on this engine did not pass');
	}
	const total = scenarios.all.length;
	const good = (scenarios.pass || []).length;
	if (!total || good !== total) why.push(`scenarios ${good}/${total}`);
	// Without a final there is no engine to compare with, and the row does not pass anyway.
	else if (engine && scenarios.engine !== engine) why.push('scenarios ran on another engine');
	if (engine && !tests[engine]) why.push('test suite not run on this engine');
	else if (engine && !tests[engine].ok) why.push('test suite fails');
	else if (engine && !complete(tests[engine])) why.push('test suite ran without all of its jobs');
	if (why.length) return { state: 'no', why };
	// A newer engine can't hide that it broke something. A failure on an engine that has all of this one stays until a later
	// run passes on a clean engine that has all of the failing one; a run on this engine, an older one or another branch
	// clears nothing. The newest run may not fail either, whatever its engine, unless this engine has all of that one. A
	// failing record from an abandoned branch goes by a commit that says why.
	const runs = scenarios.runs || [];
	const cleared = (r, i) => runs.slice(i + 1).some(x => !x.fail.length && !/-dirty$/.test(x.engine) && git.contains(x.engine, r.engine));
	runs.forEach((r, i) => {
		if (r.engine === engine || !r.fail.length) return;
		if (git.contains(r.engine, engine) ? cleared(r, i) : i < runs.length - 1 || git.contains(engine, r.engine)) return;
		why.push(`${r.fail.length} scenarios fail on ${r.engine.slice(0, 8)}: ${r.fail.slice(0, 5).join(', ')}${r.fail.length > 5 ? ' ...' : ''}`);
	});
	// Below the bar later, on an engine that has all of this one. Only a full clean batch after it, by today's tool on a
	// committed engine that has the bad one's changes, makes up for it. Voiding the bad batch does not help, and a voided
	// good one doesn't either.
	const later = all.filter(b => b.space === 'dev' && b.row === row && b.scored && git.contains(b.engine, engine));
	for (const f of last) {
		const mine = later.filter(b => b.part === f.part && b.scored > f.scored);
		const clears = (b, bad) => !b.void && !/-dirty$/.test(b.engine) && same(b, current) && b.scored > bad.scored && b.count >= NEED && inLine(b) && git.contains(b.engine, bad.engine);
		for (const bad of mine) if (!inLine(bad) && !abandoned(all, bad, git) && !mine.some(b => clears(b, bad))) why.push(`${bad.batch}: ${misses(bad)} misses in ${bad.count}`);
	}
	return { state: why.length ? 'regressed' : 'yes', why };
}

/** The engine that a row's scenarios have to pass on: that of its newest final. */
const finalEngine = (all, row, part) => (finalsOf(all, row, part).at(-1) || {}).engine;

module.exports = { abandoned, ALLOWED, finalEngine, finalsOf, inLine, inUse, mayOpen, misses, NEED, state, unfit, verdict };
