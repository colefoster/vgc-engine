// Builds the scenario files with mine.js, and the report of what has a passing scenario.
'use strict';
const { execFile, fork } = require('child_process');
const fs = require('fs');
const path = require('path');
const { promisify } = require('util');
const { draftOf, fileOf, gate, load, recorded, results, store } = require('./gate.js');
const { finalEngine } = require('./finals.js');
const { batches, PARTS } = require('./ledger.js');
const { CACHE } = require('./pool.js');
const { impossible } = require('./impossible.js');
const { LIST, listed } = require('./listed.js');
const { handlersOf, targets } = require('./mine.js');
const { unshown } = require('./unshown.js');
const { PIN } = require('./ps.js');
const { DOCS, ROWS, SETS, loadRow } = require('./rows.js');

const REPORT = path.join(DOCS, 'SCENARIOS.md');

/** The set a row takes its scenarios from. */
const setOf = id => Object.keys(SETS).find(k => SETS[k].mine.includes(id) || (SETS[k].also || []).includes(id));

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

/**
 * Mines a set: each target in the set's first row, and what that doesn't show in the next one. Then the handlers none of
 * those showed, the same way. With only, just those targets, put into the set as it is.
 */
async function mine(set, { budget = 600, jobs = 6, only } = {}) {
	const started = Date.now();
	const rows = SETS[set].mine.map(loadRow);
	const clauses = !!rows[0].clauses;
	const best = new Map();
	const acted = new Set();
	const search = async (lists, tries) => {
		for (const [i, row] of rows.entries()) {
			const list = lists[i].filter(t => (clauses || !best.has(t) || best.get(t).proof < 3) && !(t.includes('.') && acted.has(t)));
			for (const r of await mineAll(row.id, list, tries, jobs)) {
				// A clause is a target of its own in every generation that has it.
				const name = clauses ? `${r.target}@${row.id}` : r.target;
				const known = best.get(name);
				if (r.scenario) r.scenario.t = name;
				if (!known || r.proof > known.proof || r.proof === known.proof && r.ally && !known.ally) best.set(name, { ...r, tries: r.tries + (known ? known.tries : 0) });
				else known.tries += r.tries;
				for (const h of r.scenario ? r.acted : []) acted.add(h);
			}
		}
	};
	if (only) {
		const { header, scenarios } = load(set);
		await search(rows.map(r => [...targets(r), ...handlersOf(r)].filter(t => only.includes(t))), budget);
		const found = [...best].filter(([, r]) => r.scenario);
		for (const [t, r] of best) console.log(`${set} ${t}: proof ${r.proof} in ${r.tries} tries`);
		const now = new Set(found.map(([t]) => t));
		header.none = [...header.none.filter(([t]) => !best.has(t)), ...[...best].filter(([t, r]) => !t.includes('.') && r.proof < 2).map(([t, r]) => [t, r.proof, r.tries])].sort();
		header.alone = [...(header.alone || []).filter(t => !best.has(t)), ...[...best].filter(([, r]) => r.both && !r.ally).map(([t]) => t)].sort();
		header.unshown = header.unshown.filter(h => !acted.has(h));
		store(set, header, [...scenarios.filter(s => !now.has(s.t)), ...found.map(([, r]) => r.scenario)].sort((a, b) => (a.t < b.t ? -1 : 1)));
		return;
	}
	await search(rows.map(targets), budget);
	const own = [...best.values()];
	const n = p => own.filter(r => r.proof === p).length;
	const said = `${set}: ${own.length} moves and abilities: ${n(3)} proven, ${n(2)} worked only, ${n(1)} no effect seen, ${n(0)} none`;
	const handlers = rows.map(handlersOf);
	const wanted = new Set(handlers.flat().filter(h => !acted.has(h)));
	await search(handlers.map(l => l.filter(h => wanted.has(h))), Math.ceil(budget / 3));
	const all = [...best].sort((a, b) => (a[0] < b[0] ? -1 : 1));
	const alone = all.filter(([, r]) => r.both && !r.ally).map(([t]) => t);
	const none = all.filter(([t, r]) => !t.includes('.') && r.proof < 2).map(([t, r]) => [t, r.proof, r.tries]);
	// Those for rare lines are found another way, and stay.
	const before = recorded().includes(set) ? load(set) : { header: {}, scenarios: [] };
	const rare = before.header.showdown === PIN ? before.scenarios.filter(s => s.t.startsWith('line:')) : [];
	store(set, { set, formats: { ...(rare.length ? before.header.formats : {}), ...Object.fromEntries(rows.map(r => [r.id, r.format])) }, showdown: PIN, none, ...(alone.length ? { alone } : {}), unshown: [...wanted].filter(h => !acted.has(h)).sort() }, [...all.filter(([, r]) => r.scenario).map(([, r]) => r.scenario), ...rare]);
	script(set);
	await twins(set, { jobs });
	console.log(`${said}; ${wanted.size} more handlers wanted, ${[...wanted].filter(h => acted.has(h)).length} shown; ${((Date.now() - started) / 1000).toFixed(0)} s`);
}

/**
 * Per row, which legal moves and abilities have a scenario, how good it is and whether it passes. pass holds only those
 * that had their effect (or, for a move with no visible one, worked), in a run on the scenarios as they are now, and
 * the names of listed.json, which have none to show and the games of stand-ins.json to prove it, with any scenario that has them in play. The self-check gives a file and a status of its own.
 * The run is the one on given.engine, or the newest when there is none on it. runs has all of them, oldest first, each with
 * the names that count here and failed. impossible has the names that Showdown allows and no legal team can have, which
 * are not in all.
 */
function table(rowId, given = {}) {
	const row = loadRow(rowId);
	const from = setOf(rowId);
	const never = row.clauses ? [] : impossible(rowId, given.places);
	const all = row.clauses ? targets(row).map(t => `${t}@${rowId}`) : targets(row).filter(t => !never.includes(t));
	if (!given.file && !recorded().includes(from)) return { from, all, missing: all, impossible: never };
	const file = given.file || load(from);
	const { header, scenarios } = file;
	if (header.showdown !== PIN) throw new Error(`the ${from} scenarios are from another Showdown: mine them again`);
	for (const id of Object.keys(header.formats)) if (!row.clauses && loadRow(id).dex.currentMod !== row.dex.currentMod) throw new Error(`${rowId} can't share the ${from} scenarios`);
	// What another row of the set showed by a Z-Move's effect says nothing about one that bans them. One for this row alone goes before.
	const usable = s => s.r === rowId || !(row.rules.has('zmoveclause') && /\[zeffect\]$/.test(s.w || ''));
	const by = new Map([...scenarios.filter(usable).map(s => [s.t, s]), ...(row.clauses ? [] : scenarios.filter(s => s.t.endsWith(`@${rowId}`)).map(s => [s.t.split('@')[0], s]))]);
	const nameOf = t => (by.has(t) ? by.get(t).t : t);
	const ran = results(from, file, given.status);
	const run = ran.filter(r => r.engine === given.engine).at(-1) || ran.at(-1);
	const passing = t => !!run && !run.failing.has(nameOf(t));
	const entered = new Set((given.list || LIST).filter(l => l.rows.includes(rowId)).map(l => l.name));
	const proven = listed(rowId, given.list, given.games);
	const at = p => all.filter(t => by.has(t) && by.get(t).p === p);
	// A mode is part of what a row is, so a scenario from the other one shows nothing about it.
	const wrongMode = scenarios.find(s => !row.clauses && loadRow(s.r).doubles !== row.doubles);
	if (wrongMode) throw new Error(`${from} has ${wrongMode.t} from ${wrongMode.r}, which says nothing about ${rowId}`);
	const extra = scenarios.filter(s => s.t.includes('.') && (!s.t.startsWith('line:') || s.r === rowId));
	// A listed name can have shown an effect in another row of the set, by means that this row bans.
	const only = t => entered.has(t) && (by.get(t).p === 1 || by.get(t).r !== rowId);
	const excused = all.filter(t => by.has(t) && only(t) && proven.has(t));
	const own = p => at(p).filter(t => !only(t));
	const shown = [...own(3), ...own(2), ...excused];
	return {
		from, all, impossible: never, shown, engine: run && run.engine, runs: ran.map(r => ({ engine: r.engine, fail: shown.filter(t => r.failing.has(nameOf(t))) })), missing: all.filter(t => !by.has(t)), pass: shown.filter(passing),
		proven: own(3), workedOnly: own(2), idle: all.filter(t => by.has(t) && !excused.includes(t) && (by.get(t).p === 1 || only(t))), listed: excused,
		listedPass: excused.filter(passing).length,
		alone: header.alone || [], handlers: extra.length, handlersPass: run ? extra.filter(s => !run.failing.has(s.t)).length : 0, handlersFail: run ? extra.map(s => s.t).filter(t => run.failing.has(t)) : [],
	};
}

/**
 * For what mining only saw doing nothing, or not at all, in a row: the shortest game that differs from the same one with a
 * stand-in (twin.js), and for the listed names one that has them in play.
 */
async function twins(set, { budget = 1500, jobs = 6 } = {}) {
	const todo = [...SETS[set].mine, ...(SETS[set].also || [])].filter(r => !loadRow(r).doubles).flatMap(r => {
		const t = table(r);
		return [...t.idle, ...t.missing].map(name => [r, name, LIST.find(l => l.name === name && l.rows.includes(r))]).filter(([, name, entry]) => !entry || t.missing.includes(name));
	});
	const found = [];
	await Promise.all(Array.from({ length: jobs }, async () => {
		for (let x = todo.shift(); x; x = todo.shift()) {
			const [row, name, entry] = x;
			let out = 'null';
			try {
				out = (await promisify(execFile)(process.execPath, [path.join(__dirname, 'twin.js'), row, name, JSON.stringify({ record: true, count: entry ? 100 : budget, enough: 8, ...(entry && name.startsWith('move') ? { code: entry.code } : {}) })], { maxBuffer: 1 << 28 })).stdout;
			} catch (e) {
				console.error(`${row} ${name}: ${`${e.stderr || e}`.split('\n').find(l => /Error/.test(l))}`);
			}
			const s = JSON.parse(out.trim().split('\n').at(-1));
			console.log(`${row} ${name}: ${s ? `proof ${s.p}` : 'nothing'}${entry ? ', listed' : ''}`);
			if (s) found.push(s);
		}
	}));
	const now = load(set);
	for (const s of found.sort((a, b) => b.p - a.p)) {
		now.header.formats[s.r] = loadRow(s.r).format;
		const old = now.scenarios.findIndex(x => x.t === s.t);
		// Another row of the set may need its own beside it.
		if (old >= 0 && (now.scenarios[old].p === 3 || s.p === 1)) {
			if (table(s.r).missing.includes(s.t)) now.scenarios.push({ ...s, t: `${s.t}@${s.r}` });
		} else {
			if (old >= 0) now.scenarios.splice(old, 1);
			now.scenarios.push(s);
			if (s.p === 3) now.header.none = now.header.none.filter(([t]) => t !== s.t);
		}
	}
	store(set, now.header, now.scenarios.sort((a, b) => (a.t < b.t ? -1 : 1)));
}

/**
 * Mining plays with the handler recorder on, which wraps Showdown's code. So `make` records into drafts, and a draft only
 * becomes the set when every scenario in it comes out the same on an untouched Showdown. A rejected one goes to the cache.
 * `all`: every set has to have a draft, or nothing was recorded.
 */
async function drafted(sets, jobs, make, { all = false } = {}) {
	const drop = () => sets.forEach(set => fs.rmSync(draftOf(set), { force: true }));
	const wrong = [];
	drop();
	process.env.ALLGENS_DRAFT = '1';
	try {
		const made = await make();
		for (const set of sets) {
			if (!fs.existsSync(draftOf(set))) {
				if (all) wrong.push(`${set}: nothing was recorded`);
				continue;
			}
			const { ran, failing } = await gate(load(set), [process.execPath, path.join(__dirname, 'ps-stdio.js')], jobs);
			const names = Object.keys(failing);
			if (names.length || !ran) {
				const kept = path.join(CACHE, 'rejected', path.basename(fileOf(set)));
				fs.mkdirSync(path.dirname(kept), { recursive: true });
				fs.renameSync(draftOf(set), kept);
				wrong.push(`${set}: ${names.length} of ${ran} scenarios are not what Showdown does by itself: ${names.slice(0, 20).join(', ')}; the set is as it was, the new one is ${kept}`);
				continue;
			}
			fs.renameSync(draftOf(set), fileOf(set));
			console.log(`${set}: all ${ran} scenarios are the same on Showdown without the recorder`);
		}
		if (wrong.length) throw new Error(wrong.join('\n'));
		return made;
	} finally {
		delete process.env.ALLGENS_DRAFT;
		drop();
	}
}

/** Records the hand-written scenarios of a set into its file, in place of what it has for the same targets. */
function script(set) {
	const { CASES, record } = require('./scripted.js');
	const made = (CASES[set] || []).map(record);
	if (!made.length) return;
	const { header, scenarios } = load(set);
	const now = new Set(made.map(s => s.t));
	header.none = header.none.filter(([t]) => !now.has(t));
	store(set, header, [...scenarios.filter(s => !now.has(s.t)), ...made].sort((a, b) => (a.t < b.t ? -1 : 1)));
	for (const s of made) console.log(`${set} ${s.t}: ${s.c.split('\n').length} choices, ends with ${s.w}`);
}

/** Puts the scenarios that rare.js found into a row's set: { sha, added }. */
function addRare(rowId, found) {
	const set = setOf(rowId);
	const { header, scenarios } = load(set);
	header.formats[rowId] = loadRow(rowId).format;
	const known = new Set(scenarios.map(s => s.t));
	// The rows of a set share its file, so a place can be there for the other game type.
	const added = found.map(s => (known.has(s.t) ? { ...s, t: `${s.t}@${rowId}` } : s)).filter(s => !known.has(s.t));
	store(set, header, [...scenarios, ...added].sort((a, b) => (a.t < b.t ? -1 : 1)));
	return added;
}

function report() {
	const lines = [
		'# Scenarios: every legal move and ability', '',
		'Written by `node tools/allgens/allgens.js scenarios report`. Do not edit by hand.', '',
		'A scenario is a short random battle recorded from Showdown, kept because Showdown was seen to run the move or ability in it. `tools/allgens/lib/mine.js` finds them, `tools/allgens/lib/gate.js` runs them. Rows of the same game type on the same mod share a set. A row with a final is shown as run on the engine of its final, the others as run last.', '',
		'- **Proven:** the move worked and its own code had an effect, or the ability\'s code did.',
		'- **Worked only:** the move worked, but none of its own code had an effect that could be seen.',
		'- **No effect seen:** the move was only seen to fail, or the ability was on an active Pokemon and nothing came of it. These never count as passing.',
		'- **Listed:** the same, but `tools/allgens/listed.json` has the name for this row, with the proof from Showdown\'s code and from games against a blank stand-in (`stand-ins.json`) that it has no effect to show there. These count when the game matches: the ability was on an active Pokemon, or the move was used.',
		'- **Not needed:** Showdown allows the name, but no legal team can have it. `tools/allgens/impossible.json` has these with the reason, and `tools/allgens/lib/impossible.js` checks it on Showdown each time this is written. They are not in the numbers.',
		'- **Handlers:** extra scenarios for effect handlers of moves, abilities and items that none of the others showed, and for lines of Showdown that no batch ran (`blind/`). A row does not need them to pass; those never shown are listed below.', '',
		'| Row | Moves and abilities | Pass | Proven | Worked only | No effect seen | Listed | None | Handler scenarios passing | Handlers never shown | Set |', '|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|',
	];
	const details = [];
	const told = new Set();
	const all = batches();
	for (const r of ROWS.filter(x => x.scoreboard !== false || x.clauses)) {
		const t = table(r.id, { engine: finalEngine(all, r.id, PARTS[0]) });
		if (!t.shown) {
			lines.push(`| ${r.label} | ${t.all.length} | 0 | | | | | ${t.missing.length} | | | not recorded |`);
			continue;
		}
		lines.push(`| ${r.label} | ${t.all.length} | ${t.pass.length} | ${t.proven.length} | ${t.workedOnly.length} | ${t.idle.length} | ${t.listed.length} | ${t.missing.length} | ${t.handlersPass}/${t.handlers} | ${unshown(t.from).length} | \`${t.from}\` |`);
		const say = (name, list, max = 1000) => { if (list.length) details.push(`- ${name} (${list.length}): ${list.slice(0, max).map(x => x.replace(/^(move|ability):/, '')).join(', ')}${list.length > max ? `, and ${list.length - max} more` : ''}`); };
		const failing = t.shown.filter(x => !t.pass.includes(x));
		details.push('', `### ${r.label}`, '');
		if (!t.engine) details.push('- Not run on an engine since the scenarios were recorded.');
		else if (failing.length === t.shown.length) details.push(`- Failing: all ${failing.length}`);
		else say('Failing', failing, 200);
		say('Handler scenarios failing', t.handlersFail, 200);
		say('No scenario', t.missing);
		say('Not needed, as Showdown allows the name and no legal team can have it', t.impossible);
		say('Worked only', t.workedOnly);
		say('No effect seen', t.idle);
		say('Listed', t.listed);
		say('Code that mentions allies or a spread move, never seen touching one', t.alone);
		if (!told.has(t.from)) say(`Handlers never shown in \`${t.from}\``, unshown(t.from));
		told.add(t.from);
	}
	fs.mkdirSync(DOCS, { recursive: true });
	fs.writeFileSync(REPORT, `${[...lines, '', '## By row', ...details].join('\n')}\n`);
	console.log(REPORT);
}

module.exports = { addRare, drafted, mine, report, script, setOf, table, twins };
