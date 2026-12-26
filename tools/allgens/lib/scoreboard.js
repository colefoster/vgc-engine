// Writes docs/accuracy/ALL-GENS.md from the ledger. Never edit that file by hand.
'use strict';
const fs = require('fs');
const path = require('path');
const { abandoned, ALLOWED, finalEngine, finalsOf, misses, NEED, verdict } = require('./finals.js');
const { LIST: IMPOSSIBLE } = require('./impossible.js');
const { batches, PARTS, tests } = require('./ledger.js');
const { loadPool } = require('./pool.js');
const { DIST_SHA, PIN } = require('./ps.js');
const { DOCS, ROWS, loadRow } = require('./rows.js');
const { table } = require('./scenarios.js');
const { toolVersion } = require('./version.js');

const FILE = path.join(DOCS, 'ALL-GENS.md');

// Out of the games asked for, not those that got a result: a crash or a tool error on any side is a miss.
const percent = b => {
	const text = (100 * b.identical / b.count).toFixed(2);
	return `${text === '100.00' && b.identical < b.count ? '99.99' : text}%`;
};
const short = sha => `\`${sha.slice(0, 8)}${sha.endsWith('-dirty') ? '-dirty' : ''}\``;
const cell = s => s.replace(/\|/g, '\\|');
/** A row's newest development batch for each part, and all of its finals. */
const scores = (all, row) => PARTS.map(part => ({
	finals: finalsOf(all, row, part), dev: all.filter(b => b.row === row && b.part === part && b.space === 'dev' && b.scored && !b.void).sort((a, b) => (a.scored < b.scored ? -1 : 1)).at(-1),
}));

const ofLegal = c => (c ? ['species', 'moves', 'abilities', 'items'].filter(k => c[k]).map(k => `${c[k][0]}/${c[k][1]}`).join(', ') : '');
const special = b => {
	const c = b.coverage || {};
	const played = Object.entries(b.mechanics || {}).map(([k, n]) => `${k} ${n}`);
	const names = [['formes', 'formes'], ['zMoves', 'Z-Moves'], ['maxMoves', 'Max Moves']].filter(([k]) => c[k]).map(([k, label]) => `${label} ${c[k][0]}/${c[k][1]}`);
	return [...names, ...played].join(', ');
};

function write() {
	const all = batches();
	const suite = tests();
	const rows = ROWS.filter(r => r.scoreboard !== false);
	const lines = [
		'# Accuracy in every generation', '',
		'Written by `node tools/allgens/allgens.js scoreboard` from the seeds ledger. Do not edit by hand.', '',
		'Random legal games played on the pinned Pokemon Showdown and replayed on the engine. A game counts only if every message matches, in order, with the input log. Every game asked for is in the score: crashes, timeouts, refused games and failures of the tool or of Showdown itself count as misses.', '',
		'A row has two scores, and passes only if both do:', '',
		'- **Uniform:** species, ability, moves and item are each uniform over what is legal for the Pokemon, and choices are uniform over everything Showdown accepts.',
		'- **Mechanics:** teams lean on items that go with the species, and players use Megas, Z-Moves, Dynamax and so on at set rates, because uniform games rarely get to them.', '',
		`Each needs a final: ${NEED.toLocaleString('en-US')} games on seeds nobody has used or read, with at most ${ALLOWED} misses. There is one final for each part and engine commit. After one that didn't pass, the next needs a newer engine commit and a development batch as large and as good. The row also needs, on the same engine commit and with today's tool, pool and Showdown:`, '',
		'- a passing scenario for every legal move and ability, in which it had its effect (`SCENARIOS.md`). Names proven to have none in the row, in `tools/allgens/listed.json`, need a matching game with them in play, and are counted apart as "listed". A name that Showdown allows but no legal team can have needs none, and is named under "Names no legal team can have"',
		'- the full test suite, with the Python wheel\'s', '',
		'**Other scenarios** are the extra ones, for effect handlers and for rare lines of Showdown\'s code, that pass on the engine named under Scenarios. A row does not need them to pass, so look here too when it says "yes"; `SCENARIOS.md` has the names of those that fail.', '',
		'A `dev` score comes from a smaller batch whose misses may be read, and never passes. A row that passed turns to `regressed` when a later development batch, on an engine that includes the one that passed, has too many misses, or when a scenario it needs fails on an engine that includes it, until one that includes the failing engine passes, or in the newest run of all.', '',
		'| Row | Uniform | Mechanics | Games | Showdown | Engine | Scenarios | Other scenarios | Passes | Date | What is missing |',
		'|---|---:|---:|---|---|---|---:|---:|---|---|---|',
	];
	const never = [];
	const finals = ['', '## Finals', '', 'Every final ever opened, whatever became of it.', '', '| Row | Part | Attempt | Engine | Opened | Result | Misses | Fixed before it |', '|---|---|---:|---|---|---|---:|---|'];
	const voids = all.filter(b => b.void).map(b => `| ${b.batch} | ${short(b.engine)} | ${b.scored ? `${misses(b)} of ${b.count}` : 'no score'} | ${b.voidedAt.slice(0, 10)} | ${cell(`${b.why}`)} |`);
	const causes = ['', '## Top causes', '', 'First differences in the newest development batches. The causes of a final are not listed: reading them would spend its seeds.', '', '| Row | Uniform | Mechanics |', '|---|---|---|'];
	const coverage = ['', '## Coverage', '', 'Out of what is legal in the row, how much the batch above exercised: species seen on the field, moves used, abilities and items whose code had an effect or that the log named. Then formes that exist only in battle, Z-Moves and Max Moves by name, and how often each mechanic was used.', '', '| Row | Part | Species, moves, abilities, items | Mechanics |', '|---|---|---|---|'];
	if (!all.some(b => b.space === 'final')) finals.splice(4, Infinity, 'None yet.');
	for (const row of rows) {
		const parts = scores(all, row.id);
		// The scenarios count on the engine of the finals. Without a final, the newest run is shown.
		const t = table(row.id, { engine: finalEngine(all, row.id, PARTS[0]) });
		const shown = parts.map(({ finals: f, dev }) => {
			const last = f.at(-1);
			// A newer development batch says more about today's engine than a final that didn't pass.
			return last && last.scored && (last.state === 'passed' || !dev || dev.scored < last.scored) ? last : dev;
		});
		const said = shown.map(b => (b ? `${percent(b)} ${b.space}` : 'not run'));
		const some = shown.filter(Boolean);
		const each = f => [...new Set(some.map(f))].join(', ');
		const current = { showdown: PIN, dist: DIST_SHA, version: toolVersion(), pool: loadPool(loadRow(row.id)).sha };
		const { state, why } = verdict({ all, row: row.id, parts: PARTS, scenarios: t, tests: suite, current });
		const scenarios = t.pass ? `${t.pass.length}/${t.all.length}${t.engine ? ` ${short(t.engine)}` : ' (not run)'}${t.listed.length ? `, ${t.listedPass} of them listed` : ''}${t.impossible.length ? `; ${t.impossible.length} names not needed` : ''}` : `none of ${t.all.length}`;
		const others = t.engine ? `${t.handlersPass}/${t.handlers}${t.handlersFail.length ? `, **${t.handlersFail.length} fail**` : ''}` : t.handlers ? `0/${t.handlers} (not run)` : '';
		for (const name of t.impossible) never.push(`| ${row.label} | \`${name.split(':')[1]}\` | Showdown allows the name, no legal team can have it | ${cell(IMPOSSIBLE.find(l => l.name === name).why)} |`);
		lines.push(`| ${row.label} | ${said.join(' | ')} | ${each(b => b.count)} | ${each(b => short(b.showdown))} | ${each(b => short(b.engine))} | ${scenarios} | ${others} | ${state === 'no' ? 'no' : `**${state}**`} | ${each(b => b.scored.slice(0, 10))} | ${why.join('; ')} |`);
		for (const b of parts.flatMap(p => p.finals)) finals.push(`| ${row.label} | ${b.part} | ${b.attempt} | ${short(b.engine)} | ${b.opened.slice(0, 10)} | ${b.state}${b.failed && !b.scored ? `: ${cell(b.failed)}` : ''}${b.reopened ? `; another was approved by ${cell(b.reopened.by)}: ${cell(b.reopened.why)} (${b.reopened.games ? Object.entries(b.reopened.games).map(([k, n]) => `${n} ${k}`).join(', ') : 'games not counted'})` : ''} | ${b.scored ? `${misses(b)} of ${b.count}` : ''} | ${b.fixes ? `game ${b.fixes.game} of ${b.fixes.batch}` : ''} |`);
		causes.push(`| ${row.label} | ${parts.map(p => ((p.dev || {}).causes || []).slice(0, 3).map(([k, n]) => `${cell(k)}: ${n}`).join('; ')).join(' | ')} |`);
		PARTS.forEach((p, i) => { if (shown[i]) coverage.push(`| ${row.label} | ${p} | ${ofLegal(shown[i].coverage)} | ${special(shown[i])} |`); });
	}
	const formats = ['', '## Formats', '', 'The exact `formatid` of each row, with Showdown custom rules after `@@@`. `tools/allgens/README.md` says why each was chosen.', '', '| Row | Format |', '|---|---|', ...rows.map(r => `| ${r.label} | \`${r.format}\` |`)];
	if (voids.length) finals.push('', '## Voided batches', '', 'Development batches that were voided. A bad one still counts against a row that passed.', '', '| Batch | Engine | Misses | Voided | Why |', '|---|---|---:|---|---|', ...voids);
	const dismissed = all.filter(b => b.dismissed).map(b => `| ${b.batch} | ${short(b.engine)} | ${misses(b)} of ${b.count} | ${b.dismissed.at.slice(0, 10)} | ${cell(b.dismissed.by)} | ${cell(b.dismissed.why)} | ${abandoned(all, b) ? 'yes' : 'no: its changes are in use again'} |`);
	if (dismissed.length) finals.push('', '## Dismissed batches', '', 'Bad development batches on branches that were given up. They do not count against a row, until an engine with their changes is used again.', '', '| Batch | Engine | Misses | Dismissed | By | Why | In force |', '|---|---|---:|---|---|---|---|', ...dismissed);
	fs.mkdirSync(DOCS, { recursive: true });
	if (never.length) lines.push('', '## Names no legal team can have', '', 'Showdown allows these names in the row, but no legal team can ever have them in play, so the row needs no scenario for them and they are not in its numbers. `tools/allgens/lib/impossible.js` checks that on the pinned Showdown each time this file is written: its validator refuses the ability on every species and forme, nothing in the code of a battle can hand it out, and it never turns up in aimed games. If the check fails, the names count as missing again.', '', '| Row | Name | | Why |', '|---|---|---|---|', ...never);
	fs.writeFileSync(FILE, `${[...lines, ...finals, ...causes, ...coverage, ...formats].join('\n')}\n`);
	console.log(FILE);
}

module.exports = { percent, write };
