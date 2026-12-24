// Builds the scenario files with mine.js, and the report of what has a passing scenario.
'use strict';
const { fork } = require('child_process');
const fs = require('fs');
const path = require('path');
const zlib = require('zlib');
const { DIR, load, recorded, status } = require('./gate.js');
const { paths, universe } = require('./handlers.js');
const { legal } = require('./coverage.js');
const { PIN } = require('./ps.js');
const { ROWS, REPO, loadRow } = require('./rows.js');
const { targets } = require('./mine.js');

const REPORT = path.join(REPO, 'docs/accuracy/SCENARIOS.md');

/** Rows that share a mod and a game type share scenarios; rows.json names the row that has them. */
const source = id => ROWS.find(r => r.id === id).scenariosFrom || id;

function mineAll(row, list, budget, jobs) {
	const results = [];
	let next = 0;
	return new Promise((resolve, reject) => {
		let live = jobs;
		for (let j = 0; j < jobs; j++) {
			const w = fork(path.join(__dirname, 'mine.js'), { stdio: ['ignore', 'inherit', 'inherit', 'ipc'] });
			const more = () => (next < list.length ? w.send({ row, target: list[next++], budget }) : w.disconnect());
			w.on('message', r => {
				if (r.error) console.error(`${row} ${r.target}: ${r.error}`);
				results.push(r);
				more();
			});
			w.on('error', reject);
			w.on('exit', code => {
				if (code) reject(new Error(`a miner exited with ${code}`));
				if (--live === 0) resolve(results);
			});
			more();
		}
	});
}

async function mine(rowId, { budget = 600, jobs = 6, handlers = true } = {}) {
	const started = Date.now();
	const row = loadRow(rowId);
	const first = await mineAll(rowId, targets(row), budget, jobs);
	const acted = new Set(first.flatMap(r => r.acted || []));
	let extra = [];
	if (handlers && !row.clauses) {
		// A handler that a scenario of something else already showed needs none of its own.
		const wanted = universe(row, legal(rowId)).filter(h => !acted.has(h) && !h.endsWith(')'));
		extra = await mineAll(rowId, wanted, Math.ceil(budget / 3), jobs);
	}
	const order = r => r.target;
	const found = [...first, ...extra].filter(r => r.scenario);
	for (const r of extra) for (const h of r.acted || []) acted.add(h);
	const lines = [
		{ row: rowId, format: row.format, showdown: PIN, none: first.filter(r => !r.scenario).map(order).sort(), unshown: extra.filter(r => !r.scenario && !acted.has(r.target)).map(order).sort() },
		...found.sort((a, b) => (order(a) < order(b) ? -1 : 1)).map(r => r.scenario),
	];
	fs.mkdirSync(DIR, { recursive: true });
	fs.writeFileSync(path.join(DIR, `${rowId}.jsonl.gz`), zlib.gzipSync(`${lines.map(l => JSON.stringify(l)).join('\n')}\n`, { level: 9 }));
	const n = p => first.filter(r => r.proof === p).length;
	console.log(`${rowId}: ${first.length} moves and abilities: ${n(3)} proven, ${n(2)} worked only, ${n(1)} no effect seen, ${n(0)} none; ${extra.length} more handlers wanted, ${extra.filter(r => r.scenario).length} shown; ${((Date.now() - started) / 1000).toFixed(0)} s`);
}

/** Per row: for every legal move and ability, whether a scenario exists, what it proves and whether it passes. */
function table(rowId) {
	const row = loadRow(rowId);
	const from = source(rowId);
	const all = targets(row);
	if (!recorded().includes(from)) return { from, all, missing: all };
	const other = loadRow(from);
	if (other.dex.currentMod !== row.dex.currentMod || other.doubles !== row.doubles) throw new Error(`${rowId} can't share ${from}'s scenarios`);
	const { header, scenarios } = load(from);
	if (header.showdown !== PIN) throw new Error(`${from}'s scenarios are from another Showdown: mine them again`);
	const by = new Map(scenarios.map(s => [s.t, s]));
	const st = status()[from];
	const fails = !st || st.failing === 'all' ? null : new Set(st.failing);
	const passing = t => fails && !fails.has(t);
	const hasCode = t => paths(row.dex.data[t.startsWith('move:') ? 'Moves' : 'Abilities'][t.split(':')[1]]).length > 0;
	const have = all.filter(t => by.has(t));
	return {
		from, all, have, engine: st && st.engine, missing: all.filter(t => !by.has(t)),
		pass: have.filter(passing), proven: have.filter(t => by.get(t).p === 3), workedOnly: have.filter(t => by.get(t).p === 2),
		idle: have.filter(t => by.get(t).p === 1 && hasCode(t)), noCode: have.filter(t => by.get(t).p === 1 && !hasCode(t)),
		handlers: scenarios.filter(s => s.t.includes('.')).length, handlersPass: scenarios.filter(s => s.t.includes('.') && passing(s.t)).length,
		unshown: header.unshown,
	};
}

function report() {
	const lines = [
		'# Scenarios: every legal move and ability', '',
		'Written by `node tools/allgens/allgens.js scenarios report`. Do not edit by hand.', '',
		'A scenario is a short random battle recorded from Showdown, kept because Showdown was seen to run the move or ability in it. `tools/allgens/lib/mine.js` finds them, `tools/allgens/lib/gate.js` runs them.', '',
		'- **Proven:** the move worked and its own code had an effect, or the ability\'s code did.',
		'- **Worked only:** the move worked, but none of its own code had an effect that could be seen.',
		'- **No effect seen:** the move was used and failed, or the ability was on an active Pokemon and nothing came of it. "No code" means that Showdown gives it no code of its own in that generation.',
		'- **Handlers:** extra scenarios for effect handlers of moves, abilities and items that none of the others showed.', '',
		'| Row | Moves and abilities | Pass | Proven | Worked only | No effect seen | of which no code | None | Handler scenarios passing | Scenarios from |', '|---|---:|---:|---:|---:|---:|---:|---:|---:|---|',
	];
	const details = [];
	for (const r of ROWS.filter(x => x.scoreboard !== false || x.clauses)) {
		const t = table(r.id);
		if (!t.have) {
			lines.push(`| ${r.label} | ${t.all.length} | 0 | | | | | ${t.missing.length} | | not recorded |`);
			continue;
		}
		lines.push(`| ${r.label} | ${t.all.length} | ${t.pass.length} | ${t.proven.length} | ${t.workedOnly.length} | ${t.idle.length + t.noCode.length} | ${t.noCode.length} | ${t.missing.length} | ${t.handlersPass}/${t.handlers} | \`${t.from}\` |`);
		const failing = t.have.filter(x => !t.pass.includes(x));
		const say = (name, list, max = 60) => { if (list.length) details.push(`- ${name} (${list.length}): ${list.slice(0, max).map(x => x.replace(/^(move|ability):/, '')).join(', ')}${list.length > max ? `, and ${list.length - max} more` : ''}`); };
		details.push('', `### ${r.label}`, '');
		say('No scenario', t.missing, 1000);
		say('Failing', failing.length === t.have.length ? [] : failing, 200);
		if (failing.length === t.have.length) details.push(`- Failing: all ${failing.length}`);
		say('Worked only', t.workedOnly, 1000);
		say('No effect seen, though Showdown has code', t.idle, 1000);
		say('No effect seen, no code', t.noCode, 1000);
		if (t.from === r.id) say('Handlers never shown', t.unshown, 1000);
	}
	fs.writeFileSync(REPORT, `${[...lines, '', '## By row', ...details].join('\n')}\n`);
	console.log(REPORT);
}

module.exports = { mine, report, source, table };
