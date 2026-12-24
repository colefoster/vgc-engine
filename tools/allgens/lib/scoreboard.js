// Writes docs/accuracy/ALL-GENS.md from the ledger. Never edit that file by hand.
'use strict';
const fs = require('fs');
const path = require('path');
const { ROWS, REPO } = require('./rows.js');
const { batches } = require('./ledger.js');
const { table } = require('./scenarios.js');

const NEED = 20000;
const ALLOWED = 12;
const FILE = path.join(REPO, 'docs/accuracy/ALL-GENS.md');

// Out of the games asked for, not those that got a result: a crash or a tool error on any side is a miss.
const percent = b => {
	const text = (100 * b.identical / b.count).toFixed(2);
	return `${text === '100.00' && b.identical < b.count ? '99.99' : text}%`;
};
const day = b => b.scored.slice(0, 10);
const list = c => (c ? ['species', 'moves', 'abilities', 'items'].filter(k => c[k]).map(k => `${c[k][0]}/${c[k][1]}`).join(', ') : '');
// All three: the games, on unread seeds, and every scenario on the same engine.
const enough = b => b.space === 'final' && b.status === 'scored' && b.count >= NEED && b.count - b.identical <= ALLOWED;
const covered = (b, t) => t.engine === b.engine && t.pass.length === t.all.length;
const passes = (b, t) => enough(b) && covered(b, t);
const cell = s => s.replace(/\|/g, '\\|');

function write() {
	const done = batches().filter(b => b.scored && !b.void && (b.space !== 'final' || b.count >= NEED));
	const newest = (row, space) => done.filter(b => b.row === row && b.space === space).sort((a, b) => (a.scored < b.scored ? 1 : -1))[0];
	const lines = [
		'# Accuracy in every generation', '',
		'Written by `node tools/allgens/allgens.js scoreboard` from `docs/accuracy/seeds.jsonl`. Do not edit by hand.', '',
		`Random legal games played on the pinned Pokemon Showdown and replayed on the engine. A game counts only if every log line, request, error and the end record match. Every game asked for is in the score: crashes, timeouts, refused games and failures of the tool or of Showdown itself count as misses. A row passes with at most ${ALLOWED} misses in ${NEED.toLocaleString('en-US')} games on seeds nobody has used; a \`dev\` score comes from a smaller batch whose misses may be read. Passing also needs a passing scenario for every legal move and ability, on the same engine commit: the Scenarios column, with details in \`SCENARIOS.md\`. A final batch that someone has read no longer counts.`, '',
		'Coverage is species, moves, abilities and items actually played in that batch, out of those legal.', '',
		'| Row | Score | Batch | Games | Showdown | Engine | Scenarios | Coverage | Top remaining causes | Date |',
		'|---|---:|---|---:|---|---|---:|---|---|---|',
	];
	for (const row of ROWS.filter(r => r.scoreboard !== false)) {
		const t = table(row.id);
		const scenarios = t.pass ? `${t.pass.length}/${t.all.length}${t.engine ? ` (\`${t.engine.slice(0, 8)}\`)` : ' (not run)'}` : `not recorded (${t.all.length})`;
		const final = newest(row.id, 'final');
		const dev = newest(row.id, 'dev');
		// A newer development batch says more about today's engine than an old final one.
		const b = final && (!dev || final.scored > dev.scored || enough(final)) ? final : dev;
		if (!b) {
			lines.push(`| ${row.label} | not run | | | | | ${scenarios} | | | |`);
			continue;
		}
		const causes = (dev && dev.causes) || [];
		lines.push(`| ${row.label} | ${percent(b)}${passes(b, t) ? ' **pass**' : enough(b) ? ' (scenarios missing)' : ''} | ${b.space}${b.status === 'read' ? ', read' : ''} | ${b.count} | \`${b.showdown.slice(0, 8)}\` | \`${b.engine.slice(0, 8)}${b.engine.endsWith('-dirty') ? '-dirty' : ''}\` | ${scenarios} | ${list(b.coverage)} | ${causes.slice(0, 3).map(([k, n]) => `${cell(k)}: ${n}`).join('; ')} | ${day(b)} |`);
	}
	lines.push('', '## Formats', '', 'The exact `formatid` of each row, with Showdown custom rules after `@@@`. `tools/allgens/README.md` says why each was chosen.', '', '| Row | Format |', '|---|---|');
	for (const row of ROWS.filter(r => r.scoreboard !== false)) lines.push(`| ${row.label} | \`${row.format}\` |`);
	fs.writeFileSync(FILE, `${lines.join('\n')}\n`);
	console.log(FILE);
}

module.exports = { enough, percent, ALLOWED, NEED, write };
