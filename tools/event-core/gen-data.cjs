#!/usr/bin/env node
// Writes the event core's data from a built Showdown: for each generation the resolved moves,
// abilities, items, conditions, species, type chart and formats, and for every effect its event
// handlers as [callback, source hash | constant, order, priority, subOrder]. Showdown's own Dex
// resolves the mod inheritance, so a handler two generations share has one hash.
//   node tools/event-core/gen-data.cjs                 all data and ids (Showdown: PS_DIST, or ../ps-pin/dist/sim)
//   ... --todo [--gen N] [--kind move|ability|item|condition|species|rule] [--match TEXT] [--free] [--all] [--tsv]
//                                                      handlers without a Rust function, most generations first
//   ... --show HASH|EFFECT...                          source, users, generations and Showdown line of handlers
//   ... --stub HASH|EFFECT...                          the same as a Rust skeleton, with the file it belongs in
//   ... --count                                        unique handler hashes per generation
//   ... --sources GEN OUT.txt                          every handler's source text of one generation
// Output: crates/vgc-engine-event/data/gen9.json whole, gen8.json to gen1.json as changes to the next newer one
// (as Showdown's own mods are), and crates/vgc-engine-event/src/ids.rs.
'use strict';
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');
const PS_DIST = process.env.PS_DIST || path.join(__dirname, '../../../ps-pin/dist/sim');
const { Dex, Battle, Teams } = require(path.join(PS_DIST, 'index.js'));
const ROWS = require('../allgens/rows.json').rows;
const OUT = path.join(__dirname, '../../crates/vgc-engine-event');
// 'champions' is data/mods/champions, a mod of gen 9.
const ALL = [1, 2, 3, 4, 5, 6, 7, 8, 9, 'champions'];
const dexOf = g => Dex.mod(g === 'champions' ? g : `gen${g}`);
// The Champions formats this core plays; the current engine plays the others.
const CHAMPIONS = ['gen9championsnationaldex', 'gen9championsnatdexdraft'];

const hashes = new Map(); // hash -> { src, users, gens }
let now = 0; // the generation being read
const norm = fn => fn.toString().replace(/^\s+/gm, '');
function hash(fn, user) {
	const src = norm(fn);
	const h = crypto.createHash('sha256').update(src).digest('hex').slice(0, 8);
	const e = hashes.get(h) || { src, users: new Set(), gens: new Set() };
	if (e.src !== src) throw new Error(`hash collision ${h}`);
	e.users.add(user);
	e.gens.add(now);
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
	// Their order shows in the log, and the reader sorts keys.
	if (o.boosts) o.boosts = Object.entries(o.boosts).flat();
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
		'stealsBoosts', 'critModifier', 'spreadModifier', 'forceSTAB', 'isZ', 'isMax', 'realMove', 'baseMoveType', 'multihitType', 'isNonstandard', 'callsMove', 'noDamageVariance', 'zMove', 'maxMove']) put(o, k, m[k]);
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
/** Conditions of the generation: Showdown's own, those of its moves, abilities and items, and those one of them names. */
function conditionIds(dex, d) {
	const ids = new Set(Object.keys(dex.data.Conditions));
	for (const [t, o] of [['Moves', d.moves], ['Abilities', d.abilities], ['Items', d.items]]) {
		for (const id in dex.data[t]) if (dex.data[t][id].condition && id in o) ids.add(id);
	}
	const names = e => {
		for (const k of ['volatileStatus', 'sideCondition', 'slotCondition', 'pseudoWeather', 'terrain', 'weather']) if (e[k]) ids.add(dex.conditions.get(e[k]).id);
		for (const x of [e.self, e.selfBoost, ...(e.sec || [])]) if (x) names(x);
	};
	Object.values(d.moves).forEach(names);
	for (const x of ['recoil', 'drain', 'strugglerecoil', 'confused', 'trapped', 'fnt', 'skillswap', 'mustrecharge', 'nopp', 'mindblown', 'steelbeam', 'zpower']) ids.add(x);
	return [...ids];
}
function gen(mod) {
	now = mod === 'champions' ? 10 : mod;
	const dex = dexOf(mod);
	const g = dex.gen;
	const d = { gen: g, types: [], moves: {}, abilities: {}, items: {}, conditions: {}, species: {}, rules: {}, formats: [] };
	for (const t of dex.types.all()) d.types.push([t.name, Object.fromEntries(Object.entries(t.damageTaken).filter(([, v]) => v)), t.HPivs]);
	for (const key in dex.data.Moves) {
		// 'hiddenpowerfire' and the like are the client's names for Hidden Power, with its id.
		const m = dex.moves.get(key);
		if (m.id === key && m.gen <= g && m.exists) d.moves[key] = move(m);
	}
	for (const a of dex.abilities.all()) if (a.gen <= g && g >= 3) d.abilities[a.id] = effect(a, `ability:${a.id}`, ['suppressWeather']);
	for (const i of dex.items.all()) {
		if (i.gen > g || g < 2) continue;
		const o = d.items[i.id] = effect(i, `item:${i.id}`, ['isBerry', 'isGem', 'isChoice', 'isPokeball', 'ignoreKlutz', 'onPlate', 'onMemory', 'onDrive', 'boosts', 'megaStone', 'zMove', 'zMoveType', 'zMoveFrom', 'itemUser', 'forcedForme', 'isPrimalOrb', 'isNonstandard']);
		if (o.boosts) o.boosts = Object.entries(o.boosts).flat();
		if (i.fling) o.fling = [i.fling.basePower, i.fling.status || 0, i.fling.volatileStatus || 0, i.fling.effect ? hash(i.fling.effect, `item:${i.id}.fling.effect`) : 0];
		if (i.naturalGift) o.ng = [i.naturalGift.basePower, i.naturalGift.type];
	}
	for (const id of conditionIds(dex, d)) {
		const c = dex.conditions.getByID(id);
		const o = d.conditions[id] = effect(c, `condition:${id}`);
		if (c.effectType !== 'Condition') o.et = c.effectType;
	}
	for (const s of dex.species.all()) {
		if (s.gen > g || !s.exists || (s.isNonstandard && !['Past', 'Unobtainable', 'Gigantamax'].includes(s.isNonstandard))) continue;
		const o = d.species[s.id] = { n: s.name, num: s.num, t: s.types, b: Object.values(s.baseStats), w: s.weighthg };
		put(o, 'g', s.gender);
		if (s.baseSpecies !== s.name) o.bs = s.baseSpecies;
		if (g >= 3) o.a = s.abilities;
		put(o, 'uh', s.unreleasedHidden);
		put(o, 'nfe', s.nfe);
		put(o, 'mhp', s.maxHP);
		for (const k of ['forme', 'baseForme', 'otherFormes', 'requiredItem', 'requiredItems', 'requiredMove', 'requiredAbility', 'isMega', 'isPrimal', 'battleOnly', 'changesFrom', 'cannotDynamax', 'canGigantamax']) put(o, k, s[k]);
		if (s.battleOnly && !Array.isArray(s.battleOnly)) o.battleOnly = [s.battleOnly];
		// Only the name differs from the base species.
		for (const c of s.cosmeticFormes || []) {
			const x = dex.species.get(c);
			if (x.gen <= g && x.exists) d.species[x.id] = { n: x.name, co: s.id };
		}
	}
	d.formats = mod === 'champions' ? formats(g, d, mod) : formats(g, d);
	return d;
}

const SPECIES = ['Mew', 'Pikachu', 'Starmie', 'Snorlax', 'Gengar', 'Tauros'];
function formats(g, d, mod = `gen${g}`) {
	const out = [];
	if (mod === 'gen9') return out; // the current engine plays those
	const rows = mod === 'champions' ? CHAMPIONS : ROWS.filter(r => r.format.startsWith(`gen${g}`)).map(r => r.format);
	const all = mod === 'champions' ? [] : Dex.formats.all().filter(f => !rows.includes(f.id));
	for (const [id, f] of [...rows.map(r => [r, Dex.formats.get(r, true)]), ...all.map(f => [f.id, f])]) {
		if (f.effectType !== 'Format' || f.mod !== mod ) continue;
		if (!['singles', 'doubles'].includes(f.gameType || 'singles')) continue;
		const dex = Dex.forFormat(f);
		const team = Teams.pack(SPECIES.map(n => ({ name: '', species: n, item: '', ability: Object.values(dex.species.get(n).abilities)[0], moves: ['tackle'], nature: 'Hardy', gender: '', evs: {}, ivs: {}, level: 100 })));
		let b;
		try {
			b = new Battle({ formatid: id, seed: '1,2,3,4' });
			b.setPlayer('p1', { name: 'A', team });
			b.setPlayer('p2', { name: 'B', team });
		} catch { continue; }
		const at = b.log.findIndex(l => l.startsWith('|tier|'));
		const pre = [];
		let raw;
		let clean = true;
		for (let i = at + 1; i < b.log.length; i++) {
			const l = b.log[i];
			if (l === '|clearpoke' || l === '|start' || l === '|' || l.startsWith('|teampreview')) break;
			if (l.startsWith('|rule|')) pre.push(l.slice(6)); else if (l.startsWith('|raw|') && /custom rules?:/.test(l) && !raw) raw = l.slice(5); else { clean = false; break; }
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
		const o = { id, n: f.name, rule: pre, rules };
		put(o, 'raw', raw);
		if (Object.keys(f).some(k => /^on[A-Z]/.test(k) && typeof f[k] === 'function' && !SKIP.has(k))) o.own = 1;
		if (f.gameType === 'doubles') o.dbl = 1;
		const tp = b.log.find(l => l.startsWith('|teampreview'));
		if (tp) o.tp = 1;
		put(o, 'pick', rt.pickedTeamSize);
		put(o, 'debug', f.debug && 1);
		put(o, 'cancel', b.supportCancel && 1);
		put(o, 'pct', b.reportPercentages && 1);
		put(o, 'ebc', rt.has('endlessbattleclause') && 1);
		put(o, 'noab', [...rt.keys()].filter(k => k.startsWith('-ability:')).map(k => k.slice(9)).filter(k => k !== 'noability'));
		put(o, 'hack', (rt.has('+hackmons') || !rt.has('obtainableabilities')) && 1);
		put(o, 'illv', rt.has('illusionlevelmod') && 1);
		put(o, 'nodmax', rt.has('dynamaxclause') && 1);
		put(o, 'nomray', rt.has('megarayquazaclause') && 1);
		put(o, 'lvl', rt.has('levelclausemod') && 1);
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
	// Names with no data: gen 1's pseudo-moves (sim/side.ts:1149), the effect of a failing gen 2 Belly Drum, and the
	// volatiles that charging moves (twoturnmove.onStart) and PP berries add by name.
	for (const x of ['fight', 'cannotmove', 'nomove']) u.mv.add(x);
	for (const x of ['bellydrum2', 'leppaberry', 'razorwind', 'skullbash', 'skyattack', 'solarbeam', 'solarblade', 'freezeshock', 'iceburn', 'geomancy', 'meteorbeam', 'electroshot']) u.cn.add(x);
	const nm = s => (/^[0-9]/.test(s) ? '_' : '') + s.replace(/[^A-Za-z0-9]/g, '_').toUpperCase();
	let o = '//! Generated by tools/event-core/gen-data.cjs --ids: one id space over all generations. Do not edit.\n#![allow(dead_code)]\n\n';
	for (const k of ['mv', 'ab', 'it', 'cn', 'sp', 'ru']) {
		const l = [...u[k]].sort();
		o += `pub mod ${k} {\n    pub const NONE: u16 = 0;\n` + l.map((id, i) => `    pub const ${nm(id)}: u16 = ${i + 1};\n`).join('') +
			`    pub static NAMES: [&str; ${l.length + 1}] = [\n        "", ${l.map(x => `"${x}"`).join(', ')}\n    ];\n}\n\n`;
	}
	// Events: the callback name without `on` and its prefix; data callbacks keep their name.
	const evs = new Set(['Start', 'End', 'Residual', 'SwitchIn', 'Update', 'Type', 'NegateImmunity', 'EmergencyExit']);
	// `SideConditionStart` is an event of its own (sim/side.ts:434), not ConditionStart for a side.
	const PRE = /^on(Ally|Foe|Source|Any|Side(?!ConditionStart)|Field)(?=[A-Z])/;
	for (const c of cb) evs.add(c.startsWith('on') ? c.replace(PRE, 'on').slice(2) : c);
	const src = ['battle', 'battle-actions', 'pokemon', 'side', 'field', 'battle-queue'].map(f => fs.readFileSync(path.join(PS_DIST, f + '.js'), 'utf8')).join('\n');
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

/** What turns `newer` into `d`: whole tables' entries field by field; null removes. */
function delta(newer, d) {
	const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
	const out = {};
	for (const t of Object.keys(d)) {
		if (typeof d[t] !== 'object' || Array.isArray(d[t])) {
			if (!same(d[t], newer[t])) out[t] = d[t];
			continue;
		}
		const o = out[t] = {};
		for (const id of Object.keys(newer[t])) if (!(id in d[t])) o[id] = null;
		for (const id of Object.keys(d[t])) {
			const [a, b] = [newer[t][id], d[t][id]];
			if (same(a, b)) continue;
			if (!a) { o[id] = b; continue; }
			const x = {};
			for (const k of Object.keys(a)) if (!(k in b)) x[k] = null;
			for (const k of Object.keys(b)) if (!same(a[k], b[k])) x[k] = b[k];
			if (Object.keys(x).length) o[id] = x;
		}
	}
	return out;
}
function write() {
	ids();
	let newer = null;
	let total = 0;
	fs.mkdirSync(path.join(OUT, 'data'), { recursive: true });
	// Gen 9 whole; the others as changes to the newer one, Champions to gen 9.
	const [whole, ...older] = ALL.slice(0, 9).reverse();
	const nine = gen(whole);
	for (const g of [whole, 'champions', ...older]) {
		const d = g === whole ? nine : gen(g);
		if (g === 8) newer = nine;
		// One effect per line: small diffs.
		const tbl = t => '{\n' + Object.entries(t).map(([k, v]) => `${JSON.stringify(k)}:${JSON.stringify(v)}`).join(',\n') + '\n}';
		const s = '{\n' + Object.entries(newer ? delta(newer, d) : d).map(([k, v]) => `${JSON.stringify(k)}:${v && typeof v === 'object' && !Array.isArray(v) ? tbl(v) : Array.isArray(v) ? '[\n' + v.map(x => JSON.stringify(x)).join(',\n') + '\n]' : JSON.stringify(v)}`).join(',\n') + '\n}\n';
		JSON.parse(s);
		fs.writeFileSync(path.join(OUT, g === 'champions' ? 'data/champions.json' : `data/gen${g}.json`), s);
		total += s.length;
		console.error(`${g}: ${(s.length / 1024).toFixed(0)} KB`);
		newer = d;
	}
	console.error(`${(total / 1024).toFixed(0)} KB in all`);
}

const arg = process.argv.slice(2);
const has = f => arg.includes(f);
const val = f => (has(f) ? arg[arg.indexOf(f) + 1] : undefined);
if (has('--sources')) {
	gen(+arg[1]);
	fs.writeFileSync(arg[2], [...hashes].map(([h, e]) => `// ${h}  ${[...e.users].join(' ')}\n${e.src}\n\n`).join(''));
} else if (has('--count')) {
	const all = new Set();
	const rows = [];
	for (const g of ALL.slice().reverse()) {
		hashes.clear();
		gen(g);
		const mine = [...hashes.keys()];
		rows.push({ gen: g, unique: mine.length, newVsLater: mine.filter(h => !all.has(h)).length });
		mine.forEach(h => all.add(h));
	}
	console.table(rows);
	console.log('unique over all gens', all.size);
} else if (has('--todo') || has('--show') || has('--stub')) {
	ALL.slice().reverse().forEach(gen);
	require('./handlers.cjs').run(hashes, { has, val, arg, PS: path.join(PS_DIST, '../..'), CRATE: OUT });
} else {
	write();
}
