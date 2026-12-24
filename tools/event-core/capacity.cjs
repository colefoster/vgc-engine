#!/usr/bin/env node
// The most that ever sat in each of the event core's fixed buffers, over random games on Showdown.
//   node tools/event-core/capacity.cjs [--games 300] [--rows gen8doubles,...] [--jobs 8] [--plain]
// Plays tools/allgens games on Showdown alone. Compare with the limits in crates/vgc-engine-event/src/state.rs.
'use strict';
const path = require('path');
const { fork } = require('child_process');
const LIB = path.join(__dirname, '../allgens/lib');
process.env.PS_DIR = process.env.PS_DIR || path.join(__dirname, '../../../ps-pin');
const arg = process.argv.slice(2);
const val = (k, d) => (arg.includes(k) ? arg[arg.indexOf(k) + 1] : d);
const GAMES = +val('--games', 300);
const JOBS = +val('--jobs', 8);
const ROWS = val('--rows', [1, 2, 3, 4, 5, 6, 7, 8].flatMap(g => [`gen${g}singles`, ...(g > 2 ? [`gen${g}doubles`] : [])]).join(',')).split(',');
/** What the core allows. */
const LIMITS = {
	'volatiles on one Pokemon': 16, 'active Pokemon with volatiles, both sides': 6, 'conditions on one side': 16, 'conditions on one slot': 5,
	'field conditions': 9, 'action queue': 16, 'handlers of one event': 48, 'handlers of one field event': 96, 'moves in use at once': 8,
	'live secondaries of one move': 3, 'choices of one side': 6, 'attackers of one Pokemon': 12,
};

if (!process.send) {
	require(`${LIB}/pool.js`);
	const max = {};
	let live = JOBS;
	let crashes = 0;
	for (const row of ROWS) require(`${LIB}/pool.js`).loadPool(require(`${LIB}/rows.js`).loadRow(row));
	for (let k = 0; k < JOBS; k++) {
		const c = fork(__filename, arg, { env: { ...process.env, WORKER: k } });
		c.on('message', m => {
			crashes += m.crashes;
			for (const [name, [n, at]] of Object.entries(m.max)) if (!max[name] || n > max[name][0]) max[name] = [n, at];
		});
		c.on('exit', code => {
			if (code) process.exitCode = 1;
			if (--live) return;
			console.log(`${GAMES} games in each of ${ROWS.length} rows, ${crashes} Showdown crashes`);
			for (const [name, limit] of Object.entries(LIMITS)) {
				const [n, at] = max[name] || [0, '-'];
				console.log(`${name.padEnd(44)} most ${String(n).padStart(3)}  limit ${String(limit).padStart(3)}  ${n > limit ? 'TOO SMALL' : ''}  ${at}`);
			}
		});
	}
} else {
	const { playGame } = require(`${LIB}/play.js`);
	const { loadPool } = require(`${LIB}/pool.js`);
	const { loadRow } = require(`${LIB}/rows.js`);
	const { prepare } = require(`${LIB}/team.js`);
	const { gameOptions } = require(`${LIB}/want.js`);
	const max = {};
	let key = '';
	const see = (name, n, what = '') => { if (!max[name] || n > max[name][0]) max[name] = [n, `${key} ${what}`]; };
	const keys = o => Object.keys(o).join(' ');
	const recorder = {
		watch(battle) {
			const look = () => {
				let mons = 0;
				for (const p of battle.getAllPokemon()) {
					const n = Object.keys(p.volatiles).length;
					if (n) mons++;
					see('volatiles on one Pokemon', n, keys(p.volatiles));
					// One entry a source with a damage number and one without: see Battle::got_attacked.
					see('attackers of one Pokemon', new Set(p.attackedBy.map(a => `${a.source} ${typeof a.damageValue}`)).size);
				}
				see('active Pokemon with volatiles, both sides', mons);
				for (const s of battle.sides) {
					see('conditions on one side', Object.keys(s.sideConditions).length, keys(s.sideConditions));
					for (const c of s.slotConditions) see('conditions on one slot', Object.keys(c).length, keys(c));
					see('choices of one side', s.choice.actions.length);
				}
				see('field conditions', Object.keys(battle.field.pseudoWeather).length, keys(battle.field.pseudoWeather));
				see('action queue', battle.queue.list.length);
			};
			const { runEvent, singleEvent, findEventHandlers, fieldEvent } = battle;
			battle.runEvent = function (...a) { look(); return runEvent.apply(this, a); };
			battle.singleEvent = function (...a) { look(); return singleEvent.apply(this, a); };
			battle.findEventHandlers = function (target, event, source) {
				const l = findEventHandlers.call(this, target, event, source);
				// Several targets are one event in Showdown and one event a target here.
				if (!Array.isArray(target)) see('handlers of one event', l.length, event);
				return l;
			};
			// fieldEvent collects its handlers itself; it sorts them exactly once.
			battle.fieldEvent = function (event, targets) {
				const { speedSort } = this;
				this.speedSort = function (l, f) {
					if (l.length && l[0] && l[0].effect) see('handlers of one field event', l.length, event);
					delete this.speedSort;
					return speedSort.call(this, l, f);
				};
				try { return fieldEvent.call(this, event, targets); } finally { delete this.speedSort; }
			};
			let depth = 0;
			for (const name of ['runMove', 'useMove']) {
				const f = battle.actions[name];
				battle.actions[name] = function (...a) {
					see('moves in use at once', ++depth, `${a[0].id || a[0]}`);
					try { return f.apply(this, a); } finally { depth--; }
				};
			}
			for (const m of battle.dex.moves.all()) see('live secondaries of one move', m.secondaries ? m.secondaries.length : 0, m.id);
		},
	};
	let crashes = 0;
	for (const id of ROWS) {
		const row = loadRow(id);
		const pool = prepare(row, loadPool(row));
		const options = { ...gameOptions(row, pool, {}), recorder };
		for (let n = +process.env.WORKER; n < GAMES; n += JOBS) {
			key = `${id}|capacity|${n}`;
			if (playGame(row, pool, key, options).crash) crashes++;
		}
	}
	process.send({ max, crashes }, () => process.exit(0));
}
