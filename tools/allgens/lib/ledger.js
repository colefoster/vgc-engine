// docs/accuracy/seeds.jsonl: an append-only list of events. A batch's state is what its events add up to.
//   open    a seed range was taken, before any game was played
//   scored  the batch ran; score and coverage. Until someone reads its misses it is unseen
//   read    someone opened its misses (triage or show), so it is a development batch from then on
'use strict';
const fs = require('fs');
const path = require('path');
const { REPO } = require('./rows.js');

const FILE = process.env.ALLGENS_LEDGER || path.join(REPO, 'docs/accuracy/seeds.jsonl');
const SPACES = ['dev', 'final'];

const events = () => (fs.existsSync(FILE) ? fs.readFileSync(FILE, 'utf8').split('\n').filter(Boolean).map(JSON.parse) : []);
const append = event => fs.appendFileSync(FILE, `${JSON.stringify({ ...event, at: new Date().toISOString() })}\n`);

/** Every batch, in the order it was opened, with its events merged. */
function batches() {
	const out = new Map();
	for (const { event, at, ...rest } of events()) {
		const b = out.get(rest.batch) || { status: 'open' };
		Object.assign(b, rest);
		if (event === 'open') b.opened = at;
		if (event === 'scored') Object.assign(b, { status: b.status === 'read' ? 'read' : 'scored', scored: at });
		if (event === 'read') Object.assign(b, { status: 'read', read: at });
		out.set(rest.batch, b);
	}
	return [...out.values()];
}

/** Takes games [from, from + count) of a row's seed space. A range that was ever taken is refused, whatever became of it. */
function open({ row, space, from, count, ...rest }) {
	if (!SPACES.includes(space)) throw new Error(`space is dev or final, not ${space}`);
	if (!(count > 0)) throw new Error('count must be positive');
	const taken = batches().filter(b => b.row === row && b.space === space);
	const next = Math.max(0, ...taken.map(b => b.from + b.count));
	const start = from ?? next;
	const clash = taken.find(b => start < b.from + b.count && b.from < start + count);
	if (clash) throw new Error(`${row} ${space} games ${start}..${start + count - 1} were already used by batch ${clash.batch} (${clash.status}); the next free game is ${next}`);
	const batch = `${row}-${space}-${start}`;
	append({ event: 'open', batch, row, space, from: start, count, ...rest });
	return { batch, row, space, from: start, count, ...rest };
}

const scored = (batch, result) => append({ event: 'scored', batch, ...result });
function markRead(batch) {
	const b = batches().find(x => x.batch === batch);
	if (b && b.status !== 'read') append({ event: 'read', batch });
	return b;
}

module.exports = { batches, FILE, markRead, open, scored };
