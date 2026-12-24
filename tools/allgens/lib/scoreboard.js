// Writes docs/accuracy/ALL-GENS.md from the ledger. Never edit that file by hand.
'use strict';
const fs = require('fs');
const path = require('path');
const { ROWS, REPO } = require('./rows.js');
const { batches } = require('./ledger.js');

const NEED = 20000;
const ALLOWED = 12;
const FILE = path.join(REPO, 'docs/accuracy/ALL-GENS.md');

const percent = b => `${(100 * b.identical / b.games).toFixed(2)}%`;
const day = b => b.scored.slice(0, 10);
const list = c => (c ? ['species', 'moves', 'abilities', 'items'].filter(k => c[k]).map(k => `${c[k][0]}/${c[k][1]}`).join(', ') : '');
const passes = b => b.space === 'final' && b.games >= NEED && b.games - b.identical <= ALLOWED && !b.toolErrors;
const cell = s => s.replace(/\|/g, '\\|');

function write() {
	const done = batches().filter(b => b.scored && !b.void && b.games && (b.space !== 'final' || b.games >= NEED));
	const newest = (row, space) => done.filter(b => b.row === row && b.space === space).sort((a, b) => (a.scored < b.scored ? 1 : -1))[0];
	const lines = [
		'# Accuracy in every generation', '',
		'Written by `node tools/allgens/allgens.js scoreboard` from `docs/accuracy/seeds.jsonl`. Do not edit by hand.', '',
		`Random legal games played on the pinned Pokemon Showdown and replayed on the engine. A game counts only if every log line, request, error and the end record match. Crashes, timeouts and refused games count as misses. A row passes with at most ${ALLOWED} misses in ${NEED.toLocaleString('en-US')} games on seeds nobody has used; a \`dev\` score comes from a smaller batch whose misses may be read. Passing also needs scenarios for every legal move and ability, which this table does not show yet.`, '',
		'Coverage is species, moves, abilities and items actually played in that batch, out of those legal.', '',
		'| Row | Score | Batch | Games | Showdown | Engine | Coverage | Top remaining causes | Date |',
		'|---|---:|---|---:|---|---|---|---|---|',
	];
	for (const row of ROWS.filter(r => r.scoreboard !== false)) {
		const final = newest(row.id, 'final');
		const dev = newest(row.id, 'dev');
		// A newer development batch says more about today's engine than an old final one.
		const b = final && (!dev || final.scored > dev.scored || passes(final)) ? final : dev;
		if (!b) {
			lines.push(`| ${row.label} | not run | | | | | | | |`);
			continue;
		}
		const causes = (dev && dev.causes) || [];
		lines.push(`| ${row.label} | ${percent(b)}${passes(b) ? ' **pass**' : ''} | ${b.space}${b.status === 'read' ? ', read' : ''} | ${b.games} | \`${b.showdown.slice(0, 8)}\` | \`${b.engine.slice(0, 8)}${b.engine.endsWith('-dirty') ? '-dirty' : ''}\` | ${list(b.coverage)} | ${causes.slice(0, 3).map(([k, n]) => `${cell(k)}: ${n}`).join('; ')} | ${day(b)} |`);
	}
	lines.push('', '## Formats', '', 'The exact `formatid` of each row, with Showdown custom rules after `@@@`. `tools/allgens/README.md` says why each was chosen.', '', '| Row | Format |', '|---|---|');
	for (const row of ROWS.filter(r => r.scoreboard !== false)) lines.push(`| ${row.label} | \`${row.format}\` |`);
	fs.writeFileSync(FILE, `${lines.join('\n')}\n`);
	console.log(FILE);
}

module.exports = { ALLOWED, NEED, write };
