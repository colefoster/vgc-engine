// Which lines of Showdown a row's games ran, from V8's own block coverage of its build. Development only.
//
// A file's counts are a step function over its text, [[offset, count], ...]: V8 cuts a function into blocks differently in
// each process, but the counts of two processes can always be added. They are summed over every batch and scenario of a
// row in .git/allgens/lines/, which all worktrees share. `allgens.js lines` lists what stayed at zero.
//
// Only live code is listed: the functions a row's battles really use (the handlers of its legal moves, abilities and items
// and of the conditions and rules it has, and the simulator's methods as its mod left them).
'use strict';
const { Session } = require('inspector');
const fs = require('fs');
const path = require('path');

let session = null;
const post = (method, params) => {
	let result;
	session.post(method, params, (e, r) => {
		if (e) throw new Error(e.message);
		result = r;
	});
	return result;
};

/** Has to run before Showdown is loaded. */
function start() {
	session = new Session();
	session.connect();
	post('Profiler.enable');
	post('Profiler.startPreciseCoverage', { callCount: true, detailed: true });
}

const wanted = f => /^(sim\/(battle|battle-actions|battle-queue|field|pokemon|side)|data\/(mods\/\w+\/)?(abilities|conditions|items|moves|rulesets|scripts))\.js$/.test(f);

/** The counts since the last call: { file: [[offset, count], ...] }. The last step of a file is [its length, 0]. */
function take() {
	const out = {};
	for (const { url, functions } of post('Profiler.takePreciseCoverage').result) {
		const file = url.split('/dist/')[1];
		if (!file || !wanted(file)) continue;
		// Blocks are nested: the innermost one has the count.
		const ranges = functions.flatMap(f => f.ranges).sort((a, b) => a.startOffset - b.startOffset || b.endOffset - a.endOffset);
		const steps = [];
		const open = [];
		const at = (offset, count) => {
			if (steps.length && steps.at(-1)[0] === offset) steps.at(-1)[1] = count;
			else steps.push([offset, count]);
		};
		const close = until => {
			while (open.length && open.at(-1).endOffset <= until) {
				const { endOffset } = open.pop();
				at(endOffset, open.length ? open.at(-1).count : 0);
			}
		};
		for (const r of ranges) {
			close(r.startOffset);
			open.push(r);
			at(r.startOffset, r.count);
		}
		close(Infinity);
		out[file] = tidy(steps);
	}
	return out;
}
const tidy = steps => steps.filter((s, i) => !i || s[1] !== steps[i - 1][1]);

function addSteps(a, b) {
	if (!a) return b;
	const out = [];
	let [i, j, x, y] = [0, 0, 0, 0];
	while (i < a.length || j < b.length) {
		const at = Math.min(i < a.length ? a[i][0] : Infinity, j < b.length ? b[j][0] : Infinity);
		if (i < a.length && a[i][0] === at) x = a[i++][1];
		if (j < b.length && b[j][0] === at) y = b[j++][1];
		out.push([at, x + y]);
	}
	return tidy(out);
}
/** Adds the counts of `from` to `into`. */
function addLines(into, from) {
	for (const [file, steps] of Object.entries(from)) into[file] = addSteps(into[file], steps);
	return into;
}

/** The parts of [from, to) that were never run. */
function blind(steps, from, to) {
	const out = [];
	for (let i = 0; i < steps.length; i++) {
		const [s, e] = [Math.max(steps[i][0], from), Math.min(i + 1 < steps.length ? steps[i + 1][0] : Infinity, to)];
		if (s < e && steps[i][1] === 0) out.push([s, e]);
	}
	return out;
}
const countAt = (steps, offset) => {
	let n = 0;
	for (const [at, count] of steps) {
		if (at > offset) break;
		n = count;
	}
	return n;
};

module.exports = { addLines, blind, countAt, start, take };
