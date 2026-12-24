#!/usr/bin/env node
// Writes the event core's data from a built Showdown: for each generation the resolved moves,
// abilities, items, conditions, species, type chart and formats, and for every effect its event
// handlers as [callback, source hash | constant, order, priority, subOrder]. Showdown's own Dex
// resolves the mod inheritance, so a handler two generations share has one hash.
//   PS_DIST=<ps>/dist/sim node tools/event-core/gen-data.cjs [gens, default 4]
//   ... --sources <gen> <out.txt> [ids.json]   the handlers' source text, for porting
//   ... --count                                unique handler hashes per generation, all gens
// Output: crates/vgc-engine-event/data/gen<N>.json, crates/vgc-engine-event/src/ids.rs
'use strict';
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');
if (!process.env.PS_DIST) throw new Error('set PS_DIST');
const { Dex, Battle, Teams } = require(path.join(process.env.PS_DIST, 'index.js'));
const OUT = path.join(__dirname, '../../crates/vgc-engine-event');
const ALL = [1, 2, 3, 4, 5, 6, 7, 8, 9];
const dexOf = g => Dex.mod(`gen${g}`);

const hashes = new Map(); // hash -> { src, users }
const norm = fn => fn.toString().replace(/^\s+/gm, '');
function hash(fn, user) {
	const src = norm(fn);
	const h = crypto.createHash('sha256').update(src).digest('hex').slice(0, 8);
	const e = hashes.get(h) || { src, users: new Set() };
	if (e.src !== src) throw new Error(`hash collision ${h}`);
	e.users.add(user);
	hashes.set(h, e);
	return h;
}
const isAttr = k => /(SubOrder|Order|Priority)$/.test(k) && !/(Modify|Fractional)Priority$/.test(k);
const SKIP = new Set(['onBegin', 'onValidateRule', 'onValidateTeam', 'onChangeSet', 'onValidateSet', 'onChooseTeam', 'onPlate', 'onMemory', 'onDrive']);

// [callback, "hash" | constant | null, order, priority, subOrder]; null: only ordering (a duration needs it)
function handlers(e, user) {
	const cbs = new Map();
	for (const k of Object.keys(e)) {
		if (SKIP.has(k) || e[k] === undefined) continue;
		if (/^on[A-Z]/.test(k) && !isAttr(k)) cbs.set(k, e[k]);
		else if (/Callback$/.test(k) && typeof e[k] === 'function') cbs.set(k, e[k]);
	}
	for (const k of Object.keys(e)) {
		if (!/^on[A-Z]/.test(k) || !isAttr(k)) continue;
		const base = k.replace(/(SubOrder|Order|Priority)$/, '');
		if (!cbs.has(base)) cbs.set(base, null);
	}
	const out = [];
	for (const [k, v] of cbs) {
		const f = typeof v === 'function' ? hash(v, `${user}.${k}`) : v === null ? null : { c: v };
		const row = [k, f, e[`${k}Order`] || 0, e[`${k}Priority`] || 0, e[`${k}SubOrder`] || 0];
		while (row.length > 2 && !row[row.length - 1]) row.pop();
		out.push(row);
	}
	return out;
}
const put = (o, k, v) => { if (v !== undefined && v !== null && v !== false && v !== 0 && v !== '' && !(Array.isArray(v) && !v.length)) o[k] = v; };
const COMMON = ['duration', 'counterMax', 'noCopy', 'affectsFainted'];

function hitEffect(m, user) {
	const o = {};
	for (const k of ['boosts', 'status', 'volatileStatus', 'sideCondition', 'slotCondition', 'pseudoWeather', 'terrain', 'weather', 'heal', 'chance', 'forceStatus']) put(o, k, m[k]);
	if (m.dustproof) o.dustproof = true;
	if (m.ability) o.ability = m.ability.id || m.ability;
	const h = handlers(m, user);
	put(o, 'h', h);
	if (m.self) o.self = hitEffect(m.self, `${user}.self`);
	return o;
}
function move(m) {
	const u = `move:${m.id}`;
	const o = { n: m.name, num: m.num, t: m.type, c: { Physical: 'P', Special: 'S', Status: 'N' }[m.category], bp: m.basePower, a: m.accuracy === true ? 0 : m.accuracy, pp: m.pp, tg: m.target };
	put(o, 'p', m.priority);
	if (m.critRatio !== 1) o.cr = m.critRatio;
	Object.assign(o, hitEffect(m, u));
	for (const k of ['noPPBoosts', 'willCrit', 'multihit', 'recoil', 'drain', 'selfdestruct', 'selfSwitch', 'forceSwitch', 'ohko', 'damage',
		'ignoreAbility', 'ignoreAccuracy', 'ignoreEvasion', 'ignoreDefensive', 'ignoreOffensive', 'ignoreNegativeOffensive', 'ignorePositiveDefensive',
		'breaksProtect', 'sleepUsable', 'struggleRecoil', 'mindBlownRecoil', 'chloroblastRecoil', 'hasSheerForceBoost', 'hasCrashDamage', 'overrideOffensivePokemon', 'overrideOffensiveStat',
		'overrideDefensivePokemon', 'overrideDefensiveStat', 'tracksTarget', 'smartTarget', 'stallingMove', 'thawsTarget', 'multiaccuracy',
		'stealsBoosts', 'critModifier', 'spreadModifier', 'forceSTAB', 'isZ', 'isMax', 'realMove', 'baseMoveType', 'multihitType', 'isNonstandard', 'callsMove']) put(o, k, m[k]);
	if (m.willCrit === false) o.willCrit = false;
	if (m.ignoreImmunity !== (m.category === 'Status')) o.ignoreImmunity = m.ignoreImmunity;
	put(o, 'fl', Object.keys(m.flags));
	if (m.selfBoost) o.selfBoost = hitEffect(m.selfBoost, `${u}.selfBoost`);
	if (m.secondaries) o.sec = m.secondaries.map((s, i) => hitEffect(s, `${u}.secondaries[${i}]`));
	return o;
}
function effect(e, user, extra = []) {
	const o = { n: e.name };
	if (e.fullname !== e.name) o.fn = e.fullname;
	if (e.num) o.num = e.num;
	for (const k of [...COMMON, ...extra]) put(o, k, e[k]);
	put(o, 'fl', e.flags && Object.keys(e.flags));
	put(o, 'h', handlers(e, user));
	return o;
}
function conditionIds(dex) {
	const ids = new Set(Object.keys(dex.data.Conditions));
	for (const t of ['Moves', 'Abilities', 'Items']) for (const id in dex.data[t]) if (dex.data[t][id].condition) ids.add(id);
	for (const x of ['recoil', 'drain', 'strugglerecoil', 'confused', 'trapped', 'fnt', 'skillswap', 'mustrecharge', 'nopp']) ids.add(x);
	return [...ids];
}
function gen(g) {
	const dex = dexOf(g);
	const d = { gen: g, types: [], moves: {}, abilities: {}, items: {}, conditions: {}, species: {}, rules: {}, formats: [] };
	for (const t of dex.types.all()) d.types.push([t.name, Object.fromEntries(Object.entries(t.damageTaken).filter(([, v]) => v)), t.HPivs]);
	for (const m of dex.moves.all()) if (m.gen <= g && m.exists) d.moves[m.id] = move(m);
	for (const a of dex.abilities.all()) if (a.gen <= g && g >= 3) d.abilities[a.id] = effect(a, `ability:${a.id}`, ['suppressWeather']);
	for (const i of dex.items.all()) {
		if (i.gen > g || g < 2) continue;
		const o = d.items[i.id] = effect(i, `item:${i.id}`, ['isBerry', 'isGem', 'isChoice', 'isPokeball', 'ignoreKlutz', 'onPlate', 'boosts', 'megaStone', 'zMove', 'isPrimalOrb', 'isNonstandard']);
		if (i.fling) o.fling = [i.fling.basePower, i.fling.status || 0, i.fling.volatileStatus || 0, i.fling.effect ? hash(i.fling.effect, `item:${i.id}.fling.effect`) : 0];
		if (i.naturalGift) o.ng = [i.naturalGift.basePower, i.naturalGift.type];
	}
	for (const id of conditionIds(dex)) {
		const c = dex.conditions.getByID(id);
		const o = d.conditions[id] = effect(c, `condition:${id}`);
		if (c.effectType !== 'Condition') o.et = c.effectType;
	}
	for (const s of dex.species.all()) {
		if (s.gen > g || !s.exists || (s.isNonstandard && !['Past', 'Unobtainable'].includes(s.isNonstandard))) continue;
		const o = d.species[s.id] = { n: s.name, num: s.num, t: s.types, b: Object.values(s.baseStats), w: s.weighthg };
		put(o, 'g', s.gender);
		if (s.baseSpecies !== s.name) o.bs = s.baseSpecies;
		if (g >= 3) o.a = s.abilities;
		put(o, 'uh', s.unreleasedHidden);
		put(o, 'nfe', s.nfe);
		put(o, 'mhp', s.maxHP);
	}
	d.formats = formats(g, d);
	return d;
}

const SPECIES = ['Mew', 'Pikachu', 'Starmie', 'Snorlax', 'Gengar', 'Tauros'];
function formats(g, d) {
	const out = [];
	for (const f of Dex.formats.all()) {
		if (f.effectType !== 'Format' || f.mod !== `gen${g}` || f.team) continue;
		if (!['singles', 'doubles'].includes(f.gameType || 'singles')) continue;
		const dex = Dex.forFormat(f);
		const team = Teams.pack(SPECIES.map(n => ({ name: '', species: n, item: '', ability: Object.values(dex.species.get(n).abilities)[0], moves: ['tackle'], nature: 'Hardy', gender: '', evs: {}, ivs: {}, level: 100 })));
		let b;
		try {
			b = new Battle({ formatid: f.id, seed: '1,2,3,4' });
			b.setPlayer('p1', { name: 'A', team });
			b.setPlayer('p2', { name: 'B', team });
		} catch { continue; }
		const at = b.log.findIndex(l => l.startsWith('|tier|'));
		const pre = [];
		let clean = true;
		for (let i = at + 1; i < b.log.length; i++) {
			const l = b.log[i];
			if (l === '|clearpoke' || l === '|start' || l === '|' || l.startsWith('|teampreview')) break;
			if (l.startsWith('|rule|')) pre.push(l.slice(6)); else { clean = false; break; }
		}
		if (!clean) continue;
		const rt = b.ruleTable;
		const rules = [];
		for (const r of rt.keys()) {
			if ('+*-!'.includes(r[0])) continue;
			const s = dex.formats.get(r);
			if (Object.keys(s).some(k => k.startsWith('on') && !['onBegin', 'onTeamPreview', 'onBattleStart', 'onValidateRule', 'onValidateTeam', 'onChangeSet', 'onValidateSet'].includes(k))) {
				rules.push(r);
				d.rules[r] = d.rules[r] || Object.assign(effect(s, `rule:${r}`), { et: s.effectType });
			}
		}
		const o = { id: f.id, n: f.name, rule: pre, rules };
		if (Object.keys(f).some(k => /^on[A-Z]/.test(k) && typeof f[k] === 'function' && !SKIP.has(k))) o.own = 1;
		if (f.gameType === 'doubles') o.dbl = 1;
		const tp = b.log.find(l => l.startsWith('|teampreview'));
		if (tp) o.tp = 1;
		put(o, 'pick', rt.pickedTeamSize);
		put(o, 'debug', f.debug && 1);
		put(o, 'cancel', b.supportCancel && 1);
		put(o, 'pct', b.reportPercentages && 1);
		put(o, 'ebc', rt.has('endlessbattleclause') && 1);
		put(o, 'hack', (rt.has('+hackmons') || !rt.has('obtainableabilities')) && 1);
		out.push(o);
	}
	return out;
}

function ids() {
	const u = { mv: new Set(), ab: new Set(), it: new Set(), cn: new Set(), sp: new Set(), ru: new Set() };
	const cb = new Set();
	const flags = { mf: new Set(), af: new Set() };
	for (const g of ALL.slice().reverse()) {
		const d = gen(g);
		const walk = e => { for (const [k] of e.h || []) cb.add(k); if (e.self) walk(e.self); if (e.selfBoost) walk(e.selfBoost); (e.sec || []).forEach(walk); };
		for (const [k, t] of [['mv', d.moves], ['ab', d.abilities], ['it', d.items], ['cn', d.conditions], ['sp', d.species], ['ru', d.rules]]) {
			for (const id in t) { u[k].add(id); walk(t[id]); }
		}
		for (const id in d.moves) (d.moves[id].fl || []).forEach(f => flags.mf.add(f));
		for (const id in d.abilities) (d.abilities[id].fl || []).forEach(f => flags.af.add(f));
	}
	const nm = s => (/^[0-9]/.test(s) ? '_' : '') + s.replace(/[^A-Za-z0-9]/g, '_').toUpperCase();
	let o = '//! Generated by tools/event-core/gen-data.cjs --ids: one id space over all generations. Do not edit.\n#![allow(dead_code)]\n\n';
	for (const k of ['mv', 'ab', 'it', 'cn', 'sp', 'ru']) {
		const l = [...u[k]].sort();
		o += `pub mod ${k} {\n    pub const NONE: u16 = 0;\n` + l.map((id, i) => `    pub const ${nm(id)}: u16 = ${i + 1};\n`).join('') +
			`    pub static NAMES: [&str; ${l.length + 1}] = [\n        "", ${l.map(x => `"${x}"`).join(', ')}\n    ];\n}\n\n`;
	}
	// Events: the callback name without `on` and its prefix; data callbacks keep their name.
	const evs = new Set(['Start', 'End', 'Residual', 'SwitchIn', 'Update', 'Type', 'NegateImmunity', 'EmergencyExit']);
	const PRE = /^on(Ally|Foe|Source|Any|Side|Field)(?=[A-Z])/;
	for (const c of cb) evs.add(c.startsWith('on') ? c.replace(PRE, 'on').slice(2) : c);
	const src = ['battle', 'battle-actions', 'pokemon', 'side', 'field', 'battle-queue'].map(f => fs.readFileSync(path.join(process.env.PS_DIST, f + '.js'), 'utf8')).join('\n');
	for (const m of src.matchAll(/(?:runEvent|singleEvent|eachEvent|priorityEvent|fieldEvent)\("([A-Za-z]+[0-9]?)"/g)) evs.add(m[1].replace(/^(Side|Field)/, ''));
	['ModifyAtk', 'ModifyDef', 'ModifySpA', 'ModifySpD', 'ModifySpe'].forEach(x => evs.add(x));
	const el = [...evs].sort();
	o += `/// Events (\`on\` and the Ally / Foe / Source / Any / Side / Field prefix removed) and data callbacks.\npub mod ev {\n` + el.map((e, i) => `    pub const ${nm(e.replace(/([a-z])([A-Z])/g, '$1_$2'))}: u8 = ${i};\n`).join('') +
		`    pub const COUNT: usize = ${el.length};\n    pub static NAMES: [&str; COUNT] = [${el.map(x => `"${x}"`).join(', ')}];\n}\n\n`;
	for (const [k, doc] of [['mf', 'Move flags'], ['af', 'Ability flags']]) {
		const l = [...flags[k]].sort();
		if (l.length > 64) throw new Error('too many flags');
		o += `/// ${doc}, as bits.\npub mod ${k} {\n` + l.map((f, i) => `    pub const ${nm(f)}: u64 = 1 << ${i};\n`).join('') + `    pub static NAMES: [&str; ${l.length}] = [${l.map(x => `"${x}"`).join(', ')}];\n}\n\n`;
	}
	fs.writeFileSync(path.join(OUT, 'src/ids.rs'), o);
	console.error(`events ${el.length}`, Object.fromEntries(Object.entries(u).map(([k, v]) => [k, v.size])));
}

const arg = process.argv.slice(2);
if (arg[0] === '--ids') {
	ids();
} else if (arg[0] === '--sources') {
	const d = gen(+arg[1]);
	const only = arg[3] && new Set(JSON.parse(fs.readFileSync(arg[3], 'utf8')));
	let o = '';
	for (const [h, e] of hashes) {
		const users = [...e.users].filter(u => !only || only.has(u.replace(/^[a-z]+:/, '').split('.')[0]));
		if (users.length) o += `// ${h}  ${users.join(' ')}\n${e.src}\n\n`;
	}
	fs.writeFileSync(arg[2], o);
	void d;
} else if (arg[0] === '--count') {
	const all = new Set();
	const rows = [];
	for (const g of ALL.slice().reverse()) {
		hashes.clear();
		const d = gen(g);
		const mine = [...hashes.keys()];
		rows.push({ gen: g, unique: mine.length, newVsLater: mine.filter(h => !all.has(h)).length, kb: Math.round(JSON.stringify(d).length / 1024) });
		mine.forEach(h => all.add(h));
	}
	console.table(rows);
	console.log('unique over all gens', all.size);
} else {
	for (const g of arg.length ? arg.map(Number) : [4]) {
		const d = gen(g);
		// One effect per line: small diffs, small file.
		const tbl = t => '{\n' + Object.entries(t).map(([k, v]) => `${JSON.stringify(k)}:${JSON.stringify(v)}`).join(',\n') + '\n}';
		const s = '{\n' + Object.entries(d).map(([k, v]) => `${JSON.stringify(k)}:${v && typeof v === 'object' && !Array.isArray(v) ? tbl(v) : Array.isArray(v) ? '[\n' + v.map(x => JSON.stringify(x)).join(',\n') + '\n]' : JSON.stringify(v)}`).join(',\n') + '\n}\n';
		JSON.parse(s);
		fs.mkdirSync(path.join(OUT, 'data'), { recursive: true });
		fs.writeFileSync(path.join(OUT, `data/gen${g}.json`), s);
		console.error(`gen${g}: ${hashes.size} handler hashes, ${(s.length / 1024).toFixed(0)} KB`);
	}
}
