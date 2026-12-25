// Which games came out differently, or not at all, in a final's second pass.
'use strict';
const fs = require('fs');
const path = require('path');
const { seal } = require('./seal.js');

/**
 * Which games of a final Showdown did not play the same the second time, for coverage. They count nothing. The numbers go to
 * unrepeated.json and into the ledger; what each pass said of them is sealed like the results. This listens to batch.js's
 * workers, whose own code is part of every score.
 */
function watchPasses(dir) {
	const passes = [new Map(), new Map()];
	return {
		watch: (worker, at) => worker.on('message', ({ rec }) => { if (rec) passes[at === dir ? 0 : 1].set(rec.n, { sha: rec.sha, turns: rec.turns, writes: rec.writes, crash: rec.showdownCrash, tool: rec.toolError }); }),
		write(salt) {
			const [first, second] = passes;
			const other = [...second].filter(([n, r]) => !r.sha || r.sha !== first.get(n)?.sha).map(([n, r]) => ({ n, first: first.get(n), second: r })).sort((a, b) => a.n - b.n);
			fs.writeFileSync(path.join(dir, 'unrepeated.json'), JSON.stringify(other.map(x => x.n)));
			fs.writeFileSync(path.join(dir, 'unrepeated.sealed'), seal(JSON.stringify(other), salt));
		},
	};
}

module.exports = { watchPasses };
