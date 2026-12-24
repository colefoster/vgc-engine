// Compares what two simulators wrote for the same writes: every message, in order, after the same write. The first
// difference is named by its log line, request, error or end record where it is in one.
// |t:| timestamps are the only value normalized.
'use strict';
const { createHash } = require('crypto');

// A message as it goes over the wire: Showdown closes one that has no line break at its end.
const message = raw => norm(raw).replace(/\n$/, '');
const norm = text => text.replace(/^\|t:\|\d+$/gm, '|t:|');

/**
 * segments[i] holds the messages answering write i. Returns the log, each side's requests, the errors and the end record
 * as lists of [text, write], so the first difference can be found in game order.
 */
function digest(segments) {
	const out = { log: [], p1: [], p2: [], errors: [], end: [], other: [] };
	segments.forEach((messages, write) => {
		for (const raw of messages || []) {
			const m = norm(raw).replace(/\n+$/, '');
			const nl = m.indexOf('\n');
			const kind = nl < 0 ? m : m.slice(0, nl);
			const body = nl < 0 ? '' : m.slice(nl + 1);
			if (kind === 'update') {
				for (const line of body.split('\n')) out.log.push([line, write]);
			} else if (kind === 'sideupdate') {
				const [seat, ...lines] = body.split('\n');
				for (const line of lines) {
					const list = line.startsWith('|request|') && (seat === 'p1' || seat === 'p2') ? out[seat] : out.errors;
					list.push([list === out.errors ? `${seat} ${line}` : line, write]);
				}
			} else if (kind === 'end') {
				out.end.push([body, write]); // with the input log, which each simulator writes in its own words
			} else {
				out.other.push([m, write]);
			}
		}
	});
	return out;
}

/** The first path at which two JSON texts differ, with both values. Key order counts. */
function jsonDifference(a, b) {
	const show = v => (v === undefined ? '(missing)' : JSON.stringify(v));
	const walk = (x, y, at) => {
		if (JSON.stringify(x) === JSON.stringify(y)) return null;
		if (!x || !y || typeof x !== 'object' || typeof y !== 'object' || Array.isArray(x) !== Array.isArray(y)) return { path: at, showdown: show(x), engine: show(y) };
		for (const k of new Set([...Object.keys(x), ...Object.keys(y)])) {
			const d = walk(x[k], y[k], at ? `${at}.${k}` : k);
			if (d) return d;
		}
		return { path: at, showdown: `keys ${Object.keys(x)}`, engine: `keys ${Object.keys(y)}` };
	};
	try {
		return walk(JSON.parse(a), JSON.parse(b), '');
	} catch {
		return null;
	}
}

const tag = line => (line === null ? '(nothing)' : line.startsWith('|') ? `|${line.split('|')[1]}|` : line.slice(0, 20));
function effect(line) {
	if (!line || !line.startsWith('|')) return '';
	const p = line.split('|');
	if (p[1] === 'move') return p[3] || '';
	if (p[1] === 'cant') return p[3] || '';
	const from = p.find(x => x.startsWith('[from]'));
	if (from) return from.slice(7);
	return /^-(start|end|activate|fieldstart|fieldend|sidestart|sideend|ability|item|enditem|status|curestatus|weather|singleturn|singlemove|boost|unboost)$/.test(p[1]) ?
		(p[1].startsWith('-field') || p[1] === '-weather' ? p[2] : p[3]) || '' : '';
}
const noNumbers = s => s.replace(/\d+/g, '#');

/** null if the two are identical, else the first difference in game order and the bucket it falls in. */
function compare(psSegments, engine) {
	const ps = digest(psSegments);
	const vgc = digest(engine.segments);
	let first = null;
	for (const kind of ['log', 'p1', 'p2', 'errors', 'end', 'other']) {
		const [a, b] = [ps[kind], vgc[kind]];
		let i = 0;
		while (i < a.length && i < b.length && a[i][0] === b[i][0]) i++;
		if (i === a.length && i === b.length) continue;
		const write = Math.min(a[i] ? a[i][1] : Infinity, b[i] ? b[i][1] : Infinity);
		if (!first || write < first.write) first = { kind, index: i, write, ps: a[i] ? a[i][0] : null, vgc: b[i] ? b[i][0] : null };
	}
	// The same lines can still come in another order, in other messages or after another write.
	for (let i = 0; !first && i < Math.max(psSegments.length, engine.segments.length); i++) {
		const [a, b] = [psSegments, engine.segments].map(s => (s[i] || []).map(message));
		const at = Array.from({ length: Math.max(a.length, b.length) }, (_, k) => k).find(k => a[k] !== b[k]);
		if (at === undefined) continue;
		const sorted = list => JSON.stringify([...list].sort());
		first = { kind: 'stream', how: sorted(a) === sorted(b) ? 'order of messages' : 'messages split or sent after another write', index: at, write: i, ps: a[at] ?? null, vgc: b[at] ?? null };
	}
	if (!first && !engine.failure) return null;
	const res = first ? { ...first } : { kind: 'exit', index: 0, write: engine.failure.write, ps: null, vgc: null };
	// Where in the game: the turn and the last move, from Showdown's log up to the difference.
	const upTo = res.kind === 'log' ? res.index : ps.log.findIndex(l => l[1] > res.write);
	const before = ps.log.slice(0, upTo < 0 ? ps.log.length : upTo).map(l => l[0]);
	const turnLine = before.findLast(l => l.startsWith('|turn|'));
	res.turn = turnLine ? +turnLine.split('|')[2] : 0;
	const move = before.findLast(l => l.startsWith('|move|'));
	res.lastMove = move ? move.split('|')[3] : null;
	res.context = before.slice(-6);
	res.logDiffers = ps.log.length !== vgc.log.length || ps.log.some((l, i) => l[0] !== vgc.log[i][0]);
	if (engine.failure) {
		res.failure = engine.failure;
		const text = engine.failure.text;
		const why = engine.failure.kind === 'timeout' ? '' : (/panicked at ([^\n]*)\n?([^\n]*)/.exec(text) || [, ...[text.split('\n')[0]]]).slice(1).join(' ');
		res.bucket = `${engine.failure.kind}: ${noNumbers(why).replace(/format: .*? \(/, 'format (').slice(0, 160)}`;
		return res;
	}
	if (res.kind === 'p1' || res.kind === 'p2' || res.kind === 'end') {
		const strip = s => (s && s.startsWith('|request|') ? s.slice(9) : s);
		const d = res.ps !== null && res.vgc !== null ? jsonDifference(strip(res.ps), strip(res.vgc)) : null;
		if (d) res.at = d;
		const kind = res.kind === 'end' ? 'end' : 'request';
		res.bucket = `${kind}: ${d ? d.path.replace(/\.\d+(?=\.|$)/g, '[]') : res.ps === null ? 'extra' : 'missing'}`;
		return res;
	}
	if (res.kind === 'stream') {
		const what = m => (m === null ? 'nothing' : m.split('\n').slice(0, m.startsWith('sideupdate') ? 2 : 1).join(' '));
		res.bucket = `stream: ${res.how} (${what(res.ps)} vs ${what(res.vgc)})`;
		return res;
	}
	const [a, b] = [tag(res.ps), tag(res.vgc)];
	const about = effect(res.ps) || effect(res.vgc);
	res.bucket = `${res.kind}: ${a === b ? `${a} differs` : `${a} vs ${b}`}${about ? ` (${noNumbers(about)})` : ''}`;
	return res;
}

/** A short hash of what one write was answered with, as compare() sees it: scenarios store these instead of the text. */
function segmentHash(messages) {
	return createHash('sha1').update(JSON.stringify(messages.map(message))).digest('hex').slice(0, 8);
}

module.exports = { compare, digest, segmentHash };
