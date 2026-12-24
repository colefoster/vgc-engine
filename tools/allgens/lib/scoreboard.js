// Writes docs/accuracy/ALL-GENS.md from the ledger. Never edit that file by hand.
'use strict';
const fs = require('fs');
const path = require('path');
const { engineCommit } = require('./build.js');
const { ROWS, REPO } = require('./rows.js');
const { batches, PARTS } = require('./ledger.js');
const { table } = require('./scenarios.js');

const NEED = 20000;
const ALLOWED = 12;
const FILE = path.join(REPO, 'docs/accuracy/ALL-GENS.md');

// Out of the games asked for, not those that got a result: a crash or a tool error on any side is a miss.
const percent = b => {
	const text = (100 * b.identical / b.count).toFixed(2);
	return `${text === '100.00' && b.identical < b.count ? '99.99' : text}%`;
};
const short = sha => `\`${sha.slice(0, 8)}${sha.endsWith('-dirty') ? '-dirty' : ''}\``;
const cell = s => s.replace(/\|/g, '\\|');
const inLine = b => (b.count - b.identical) / b.count <= ALLOWED / NEED;
/** One part's games are good enough: a final, on unread seeds, with few enough misses. */
const enough = b => b.space === 'final' && b.status === 'scored' && b.count >= NEED && b.count - b.identical <= ALLOWED;

/** A row passes with both parts and every scenario, all on one engine commit. */
function verdict({ uniform, mechanics }, scenarios) {
	const [u, m] = [uniform.final, mechanics.final];
	if (!u || !m || !enough(u) || !enough(m) || u.engine !== m.engine || u.showdown !== m.showdown) return false;
	return !!scenarios.pass && scenarios.engine === u.engine && scenarios.pass.length === scenarios.all.length;
}

/** What has happened since a part's final that its score doesn't show. */
function since({ final, dev }, now) {
	const out = [];
	if (final && dev && dev.scored > final.scored && !inLine(dev)) out.push(`later dev batch ${percent(dev)} on ${short(dev.engine)}`);
	if (final && now && final.engine !== now) out.push(`engine has changed since, now ${short(now)}`);
	return out;
}

/** The newest score of each part of a row, by space. */
function scores(all, row) {
	const done = all.filter(b => b.row === row && b.scored && !b.void && (b.space !== 'final' || b.count >= NEED));
	const newest = (part, space) => done.filter(b => b.part === part && b.space === space).sort((a, b) => (a.scored < b.scored ? 1 : -1))[0];
	return Object.fromEntries(PARTS.map(part => [part, { final: newest(part, 'final'), dev: newest(part, 'dev') }]));
}

const ofLegal = c => (c ? ['species', 'moves', 'abilities', 'items'].filter(k => c[k]).map(k => `${c[k][0]}/${c[k][1]}`).join(', ') : '');
const special = b => {
	const c = b.coverage || {};
	const played = Object.entries(b.mechanics || {}).map(([k, n]) => `${k} ${n}`);
	const names = [['formes', 'formes'], ['zMoves', 'Z-Moves'], ['maxMoves', 'Max Moves']].filter(([k]) => c[k]).map(([k, label]) => `${label} ${c[k][0]}/${c[k][1]}`);
	return [...names, ...played].join(', ');
};

function write() {
	const all = batches();
	const now = engineCommit(REPO).commit;
	const rows = ROWS.filter(r => r.scoreboard !== false);
	const lines = [
		'# Accuracy in every generation', '',
		'Written by `node tools/allgens/allgens.js scoreboard` from the seeds ledger. Do not edit by hand.', '',
		'Random legal games played on the pinned Pokemon Showdown and replayed on the engine. A game counts only if every message matches, in order, with the input log. Every game asked for is in the score: crashes, timeouts, refused games and failures of the tool or of Showdown itself count as misses.', '',
		'A row has two scores, and passes only if both do:', '',
		'- **Uniform:** species, ability, moves and item are each uniform over what is legal for the Pokemon, and choices are uniform over everything Showdown accepts.',
		'- **Mechanics:** teams lean on items that go with the species, and players use Megas, Z-Moves, Dynamax and so on at set rates, because uniform games rarely get to them.', '',
		`Each needs at most ${ALLOWED} misses in ${NEED.toLocaleString('en-US')} games on seeds nobody has used or read. The row also needs a passing scenario for every legal move and ability on the same engine commit; \`SCENARIOS.md\` has the details. A \`dev\` score comes from a smaller batch whose misses may be read, and never passes.`, '',
		'| Row | Uniform | Mechanics | Games | Showdown | Engine | Scenarios | Passes | Date | Notes |',
		'|---|---:|---:|---|---|---|---:|---|---|---|',
	];
	const causes = ['', '## Top causes', '', 'First differences in the newest development batches. The causes of a final are not listed: reading them would spend its seeds.', '', '| Row | Uniform | Mechanics |', '|---|---|---|'];
	const coverage = ['', '## Coverage', '', 'Out of what is legal in the row, how much the batch above exercised: species seen on the field, moves used, abilities and items whose code had an effect or that the log named. Then formes that exist only in battle, Z-Moves and Max Moves by name, and how often each mechanic was used.', '', '| Row | Part | Species, moves, abilities, items | Mechanics |', '|---|---|---|---|'];
	for (const row of rows) {
		const t = table(row.id);
		const parts = scores(all, row.id);
		const shown = PARTS.map(p => parts[p].final || parts[p].dev);
		const said = shown.map(b => (b ? `${percent(b)}${b.space === 'dev' ? ' dev' : b.status === 'read' ? ' final, read' : ' final'}` : 'not run'));
		const some = shown.filter(Boolean);
		const each = f => [...new Set(some.map(f))].join(', ');
		const notes = [...new Set(PARTS.flatMap(p => since(parts[p], now)))];
		const scenarios = t.pass ? `${t.pass.length}/${t.all.length}${t.engine ? ` ${short(t.engine)}` : ' (not run)'}` : `none of ${t.all.length}`;
		lines.push(`| ${row.label} | ${said.join(' | ')} | ${each(b => b.count)} | ${each(b => short(b.showdown))} | ${each(b => short(b.engine))} | ${scenarios} | ${verdict(parts, t) ? '**yes**' : 'no'} | ${each(b => b.scored.slice(0, 10))} | ${notes.join('; ')} |`);
		causes.push(`| ${row.label} | ${PARTS.map(p => ((parts[p].dev || {}).causes || []).slice(0, 3).map(([k, n]) => `${cell(k)}: ${n}`).join('; ')).join(' | ')} |`);
		PARTS.forEach((p, i) => { if (shown[i]) coverage.push(`| ${row.label} | ${p} | ${ofLegal(shown[i].coverage)} | ${special(shown[i])} |`); });
	}
	const formats = ['', '## Formats', '', 'The exact `formatid` of each row, with Showdown custom rules after `@@@`. `tools/allgens/README.md` says why each was chosen.', '', '| Row | Format |', '|---|---|', ...rows.map(r => `| ${r.label} | \`${r.format}\` |`)];
	fs.writeFileSync(FILE, `${[...lines, ...causes, ...coverage, ...formats].join('\n')}\n`);
	console.log(FILE);
}

module.exports = { ALLOWED, enough, NEED, percent, scores, since, verdict, write };
