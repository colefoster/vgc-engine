// The seeds ledger: an append-only list of events, one JSON object a line.
//   open    a seed range was taken, before any game was played
//   scored  the batch ran; score and coverage. Until someone reads its misses it is unseen
//   void    the development batch no longer counts; why says it. A final can't be voided (finals.js has the rules)
//   failed  the batch broke before it had a score; `finish` can still give it one
//   tests   the full test suite ran on an engine commit
//   read    someone opened its misses (triage or show), so it is a development batch from then on
//
// There is one live file for every worktree, in the repository's common git folder, and a lock around each change, so two
// runs can't take the same games. docs/accuracy/seeds.jsonl is a copy of it for the record. A clone without a live file
// starts from that copy; lines that only the copy has (from another clone) are taken in.
'use strict';
const { execFileSync } = require('child_process');
const { randomBytes } = require('crypto');
const fs = require('fs');
const path = require('path');
const { inUse, mayOpen, state } = require('./finals.js');
const { count, usable } = require('./missed.js');
const { REPO } = require('./rows.js');

const COPY = path.join(REPO, 'docs/accuracy/seeds.jsonl');
const SPACES = ['dev', 'final'];
const PARTS = ['uniform', 'mechanics'];

let live = process.env.ALLGENS_LEDGER;
function file() {
	live ||= path.join(execFileSync('git', ['-C', REPO, 'rev-parse', '--path-format=absolute', '--git-common-dir'], { encoding: 'utf8' }).trim(), 'allgens/seeds.jsonl');
	return live;
}
const read = f => (fs.existsSync(f) ? fs.readFileSync(f, 'utf8').split('\n').filter(Boolean) : []);
const alive = pid => {
	try {
		process.kill(pid, 0);
		return true;
	} catch (e) {
		return e.code === 'EPERM';
	}
};

/** Runs change(append) alone. What it appends is on disk before the lock goes. */
function locked(change) {
	const lock = `${file()}.lock`;
	fs.mkdirSync(path.dirname(lock), { recursive: true });
	for (const start = Date.now(); ;) {
		try {
			fs.writeFileSync(lock, String(process.pid), { flag: 'wx' });
			break;
		} catch (e) {
			if (e.code !== 'EEXIST') throw e;
			if (Date.now() - start > 30_000) {
				const pid = +fs.readFileSync(lock, 'utf8');
				throw new Error(`the ledger is locked by process ${pid}${pid && alive(pid) ? '' : ', which is gone: delete the file'} (${lock})`);
			}
			Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 20 + Math.random() * 30);
		}
	}
	try {
		const own = !process.env.ALLGENS_LEDGER;
		if (own) {
			const have = new Set(read(file()));
			const more = read(COPY).filter(l => !have.has(l));
			if (more.length) fs.appendFileSync(file(), `${more.join('\n')}\n`);
		}
		const result = change(event => fs.appendFileSync(file(), `${JSON.stringify({ ...event, at: new Date().toISOString() })}\n`));
		if (own) fs.copyFileSync(file(), COPY);
		return result;
	} finally {
		fs.unlinkSync(lock);
	}
}

const overlap = (a, b) => a.row === b.row && a.space === b.space && a.part === b.part && a.from < b.from + b.count && b.from < a.from + a.count;

/** Every event of the ledger. */
function events() {
	const lines = read(file());
	if (!process.env.ALLGENS_LEDGER) for (const l of read(COPY)) if (!lines.includes(l)) lines.push(l);
	return lines.map(JSON.parse);
}

/** Every batch, in the order it was opened, with its events merged. Throws when the events contradict each other. */
function batches() {
	const out = new Map();
	for (const { event, at, ...rest } of events()) {
		if (!rest.batch) continue;
		const b = out.get(rest.batch) || { status: 'open' };
		if (event === 'open') {
			const clash = [...out.values()].find(x => overlap(x, rest));
			if (clash) throw new Error(`the ledger has two batches on the same games: ${clash.batch} (${clash.opened}) and ${rest.batch} (${at})`);
			b.opened = at;
		}
		if (event === 'scored') {
			if (b.scored) throw new Error(`the ledger has two scores for ${rest.batch}`);
			Object.assign(b, { status: b.status === 'read' ? 'read' : 'scored', scored: at });
		}
		if (event === 'void') Object.assign(b, { void: b.space !== 'final', voidedAt: at });
		if (event === 'read') Object.assign(b, { status: 'read', read: at });
		out.set(rest.batch, Object.assign(b, rest));
	}
	return [...out.values()];
}

/** Takes games [from, from + count) of a row's seed space. A range that was ever taken is refused, whatever became of it. */
function open({ row, space, part, from, count, ...rest }) {
	if (!SPACES.includes(space)) throw new Error(`space is dev or final, not ${space}`);
	if (!PARTS.includes(part)) throw new Error(`part is uniform or mechanics, not ${part}`);
	if (!(Number.isInteger(count) && count > 0)) throw new Error('count must be a positive whole number');
	return locked(append => {
		const all = batches();
		const no = space === 'final' && mayOpen(all, { row, part, count, ...rest });
		if (no) throw new Error(`${row} ${part}: ${no}`);
		const taken = all.filter(b => b.row === row && b.space === space && b.part === part).sort((a, b) => a.from - b.from);
		// The first gap that fits.
		let next = 0;
		for (const b of taken) if (b.from < next + count && next < b.from + b.count) next = b.from + b.count;
		const start = from ?? next;
		const wanted = { row, space, part, from: start, count };
		const clash = taken.find(b => overlap(b, wanted));
		if (clash) throw new Error(`${row} ${space} ${part} games ${start}..${start + count - 1} were already used by batch ${clash.batch} (${clash.status}); the next free game is ${next}`);
		// A final's games can't be known, or played, before its range is taken: their keys have a salt drawn here.
		const salt = space === 'final' ? { salt: randomBytes(8).toString('hex') } : {};
		const batch = { batch: `${row}-${space}-${part}-${start}`, ...wanted, ...salt, ...rest };
		append({ event: 'open', ...batch });
		return batch;
	});
}

/** Records a batch's score, once. */
function scored(batch, result) {
	locked(append => {
		const b = batches().find(x => x.batch === batch);
		if (!b) throw new Error(`batch ${batch} was never opened`);
		if (b.scored) throw new Error(`batch ${batch} already has a score, and a score is never replaced`);
		append({ event: 'scored', batch, ...result });
	});
}
/** Marks a batch as read by someone. A final loses its pass by that, so one that did not fail has to be given up in words. */
function markRead(batch, giveUp = false) {
	const b = batches().find(x => x.batch === batch);
	if (b && b.space === 'final' && !giveUp && !['read', 'failed'].includes(state(b))) {
		throw new Error(`${batch} is a final that ${state(b)}. Reading its games spends them, and it will not count as passed again; --give-up-final does it anyway`);
	}
	if (b && b.status !== 'read') locked(append => append({ event: 'read', batch }));
	return b;
}
function voided(batch, why) {
	locked(append => {
		const b = batches().find(x => x.batch === batch);
		if (!b || b.space === 'final') throw new Error(b ? `${batch} is a final, and a final is never voided` : `no batch ${batch}`);
		append({ event: 'void', batch, why });
	});
}
/** What someone decided about a batch: { why, by }, kept in the ledger and shown on the scoreboard. */
function decided(event, batch, { why, by }, check, more = () => ({})) {
	if (!why || !by) throw new Error(`${event} needs --why and --approved-by`);
	locked(append => {
		const b = batches().find(x => x.batch === batch);
		const no = b ? check(b) : `no batch ${batch}`;
		if (no) throw new Error(no);
		append({ event, batch, [event]: { why, by, at: new Date().toISOString(), ...more(b) } });
	});
}
/** Lets another final follow one that only had misses no game can show a fix for. */
const reopen = (batch, words) => decided('reopened', batch, words, b => (b.space !== 'final' || !b.scored || state(b) === 'passed' ? `${batch} is not a final that was scored and did not pass`
	: usable(file(), b).length ? `${batch} missed games that can be replayed: one of them has to match` : null), b => ({ games: count(file(), b) }));
/** Records which of a final's missed games match on the engine that missed them, so that they can't show a fix. */
const gone = (batch, games) => locked(append => append({ event: 'gone', batch, gone: [...new Set([...(batches().find(b => b.batch === batch).gone || []), ...games])] }));
/** Leaves a bad development batch on an abandoned branch out of a row's verdict. */
const dismiss = (batch, words) => decided('dismissed', batch, words, b => (b.space !== 'dev' || !b.scored ? `${batch} is not a development batch with a score`
	: inUse(batches(), b) ? `the engine of ${batch} is part of main or of the row's newest engine: its branch is not abandoned` : null));
const failed = (batch, why) => locked(append => append({ event: 'failed', batch, failed: `${why}`.slice(0, 300) }));
/** The newest result of the full test suite, by engine commit. */
const tests = () => Object.fromEntries(events().filter(e => e.event === 'tests').map(e => [e.engine, e]));
const tested = result => locked(append => append({ event: 'tests', ...result }));

/** The keys of a batch's games start with this; the game's number follows. */
const prefix = b => [b.row, b.space, b.part, ...(b.salt ? [b.salt] : []), ''].join('|');

module.exports = { batches, dismiss, failed, file, gone, locked, markRead, open, PARTS, prefix, reopen, scored, tested, tests, voided };
