// The games a final missed, kept for the retry that has to show one of them fixed. They lie next to the ledger, sealed,
// because the cache is pruned and other worktrees may play that final. The ledger has each copy's hash.
'use strict';
const { createHash } = require('crypto');
const fs = require('fs');
const path = require('path');
const zlib = require('zlib');
const { unseal } = require('./seal.js');

const sha = data => createHash('sha256').update(data).digest('hex');
const at = (ledgerFile, id, n) => path.join(path.dirname(ledgerFile), 'finals', id, `${n}.json.gz.sealed`);

/** Copies the saved games `numbers` of a batch folder. Returns { missed, kept: { n: sha256 } } for those it could copy. */
function keep(ledgerFile, id, dir, numbers) {
	const kept = {};
	for (const n of numbers) {
		if (Object.keys(kept).length === 50) break;
		try {
			const data = fs.readFileSync(path.join(dir, 'misses', `${n}.json.gz.sealed`));
			fs.mkdirSync(path.dirname(at(ledgerFile, id, n)), { recursive: true });
			fs.writeFileSync(at(ledgerFile, id, n), data);
			kept[n] = sha(data);
		} catch (e) {
			console.error(`${id}: game ${n} was not kept: ${e.message}`);
		}
	}
	return { missed: Object.keys(kept).map(Number), kept };
}

/** { writes, showdown, failure } of a kept game, or { why: 'lost' | 'altered' }. */
function open(ledgerFile, b, n) {
	let data;
	try {
		data = fs.readFileSync(at(ledgerFile, b.batch, n));
	} catch {
		return { why: 'lost' };
	}
	try {
		// Finals scored before the ledger had hashes have none: the seal alone vouches for their copies.
		return !b.kept || sha(data) === b.kept[n] ? JSON.parse(zlib.gunzipSync(unseal(data, b.salt))) : { why: 'altered' };
	} catch {
		return { why: 'altered' };
	}
}
/** The kept game, or null when its copy is lost or is not the one that was kept. */
const read = (ledgerFile, b, n) => (g => (g.why ? null : g))(open(ledgerFile, b, n));

/** What became of the games that a final missed: how many were kept and can be replayed, are lost, altered, gone, or were never kept. */
function count(ledgerFile, b) {
	const all = { missed: b.count - b.identical, kept: 0, lost: 0, altered: 0, gone: 0, 'never kept': b.count - b.identical - (b.missed || []).length };
	for (const n of b.missed || []) all[(b.gone || []).includes(n) ? 'gone' : open(ledgerFile, b, n).why || 'kept']++;
	return all;
}

/** How an engine failed in a game: null, or refused, crash, timeout, or unstarted when it did not even run. */
const kind = failure => (!failure ? null : /^could not run /.test(failure.text) ? 'unstarted' : failure.kind);
/**
 * Whether the engine that missed a game still does: 'misses', 'gone' when it matches now, or 'unsure' when it broke down in
 * another way than it did then, or crashed at another write, which can be this machine's doing. Where the time ran out says
 * nothing: the limit is for the whole game.
 */
function still(saved, { failure }, diff) {
	if (!diff) return 'gone';
	if (!failure) return 'misses';
	const how = kind(failure);
	return how !== 'unstarted' && how === kind(saved.failure) && (how === 'timeout' || failure.write === saved.failure.write) ? 'misses' : 'unsure';
}

/** Plays doubtful games once more: play(n) says whether it missed again. Returns those that did, 10 at most. */
async function again(numbers, play) {
	const back = [];
	// An engine that hangs does so in many games; a few of them are enough.
	for (const n of numbers.slice(0, 200)) {
		if (back.length === 10) break;
		try {
			if (await play(n)) back.push(n);
		} catch (e) {
			// The tool fails on this game every time. There is nothing to replay, and the others go on.
			console.error(`game ${n} could not be played again: ${e.message}`);
		}
	}
	return back;
}

/** The games of a final that can still show a fix: readable, and not known to match on the engine that missed them. */
const usable = (ledgerFile, b) => (b.missed || []).filter(n => !(b.gone || []).includes(n) && read(ledgerFile, b, n));

module.exports = { again, at, count, keep, read, sha, still, usable };
