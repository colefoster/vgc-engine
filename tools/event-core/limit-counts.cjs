#!/usr/bin/env node
// How many conditions exist in each generation and how many handlers one event can have: the counts behind the event core's
// fixed buffers. Reads Showdown's data only.
//   PS_DIR=../ps-pin node tools/event-core/limit-counts.cjs [3,4,5,6,7,8,natdex] [--kinds]
'use strict';
const path = require('path');
const PS = path.resolve(process.env.PS_DIR || path.join(__dirname, '../../../ps-pin'));
const { Dex } = require(`${PS}/dist/sim`);
const GENS = (process.argv.slice(2).find(a => !a.startsWith('--')) || '3,4,5,6,7,8,natdex').split(',');
/** Added by sim/ itself or through a variable. */
const EXTRA = { volatile: g => (g === '8' ? ['dynamax'] : []), side: () => [], slot: g => (g === '7' || g === 'natdex' ? ['healreplacement'] : []), pseudo: () => [] };
const HOW = {
	volatile: /(?:addVolatile\(\s*|volatileStatus\s*[:=]\s*)["'](\w+)/g, side: /(?:addSideCondition\(\s*|sideCondition\s*[:=]\s*)["'](\w+)/g,
	slot: /(?:addSlotCondition\([^,]+,\s*|slotCondition\s*[:=]\s*)["'](\w+)/g, pseudo: /(?:addPseudoWeather\(\s*|pseudoWeather\s*[:=]\s*)["'](\w+)/g,
};
const FIELD = { volatile: 'volatileStatus', side: 'sideCondition', slot: 'slotCondition', pseudo: 'pseudoWeather' };
/** The charging moves' own volatiles: a Pokemon has at most one, next to `twoturnmove`. */
const CHARGING = ['bounce', 'dig', 'dive', 'fly', 'freezeshock', 'geomancy', 'iceburn', 'meteorbeam', 'phantomforce', 'razorwind', 'shadowforce', 'skullbash', 'skyattack', 'skydrop', 'solarbeam', 'solarblade'];
/** Volatiles an ability holds: the next ability ends them. */
const ABILITY = ['flashfire', 'truant', 'unburden', 'zenmode', 'protosynthesis', 'quarkdrive'];
/** Gone before the action that made them is over. */
const PASSING = ['fling', 'sparklingaria', 'substitutebroken', 'leppaberry'];

const source = (x, d = 0) => {
	if (typeof x === 'function') return `${x}\n`;
	return x && typeof x === 'object' && d < 6 ? Object.entries(x).map(([k, v]) => (k === 'dex' ? '' : source(v, d + 1))).join('') : '';
};
for (const g of GENS) {
	const natdex = g === 'natdex';
	const d = Dex.mod(natdex ? 'gen9' : `gen${g}`);
	const legal = x => x.exists && (natdex ? x.isNonstandard !== 'CAP' && x.isNonstandard !== 'Custom' && x.isNonstandard !== 'LGPE' : x.gen <= +g && (!x.isNonstandard || g === '8' && x.isNonstandard === 'Gmax'));
	const moves = d.moves.all().filter(legal);
	const abilities = d.abilities.all().filter(legal);
	const items = d.items.all().filter(legal);
	const kinds = {};
	for (const type of Object.keys(HOW)) {
		const found = new Set(EXTRA[type](g));
		const scan = e => {
			for (const m of source(e).matchAll(HOW[type])) found.add(m[1]);
			for (const h of [e, e.self, ...(e.secondaries || []), ...(e.secondaries || []).map(s => s.self)]) if (h && h[FIELD[type]]) found.add(h[FIELD[type]].toLowerCase());
		};
		[...moves, ...abilities, ...items].forEach(scan);
		// What the conditions themselves start.
		for (const m of [...found].map(id => source(d.conditions.get(id))).join('').matchAll(HOW[type])) found.add(m[1]);
		kinds[type] = [...found].sort().map(id => d.conditions.get(id));
	}
	const timed = c => c.duration || c.durationCallback;
	const longest = c => (c.durationCallback ? 'varies' : c.duration);
	const vol = kinds.volatile.filter(c => !CHARGING.includes(c.id));
	const charging = CHARGING.map(id => d.conditions.get(id));
	const lasting = vol.filter(c => !timed(c));
	const oneAtOnce = [ABILITY, ['foresight', 'miracleeye']];
	let most = lasting.filter(c => !PASSING.includes(c.id)).length;
	for (const l of oneAtOnce) most -= Math.max(0, lasting.filter(c => l.includes(c.id)).length - 1);

	// Handlers of one event: everything that could be there is, on every active Pokemon.
	const status = ['brn', 'par', 'slp', 'frz', 'psn', 'tox'].map(id => d.conditions.get(id));
	const all = (l, k) => l.filter(x => x[k] !== undefined).length;
	const one = (l, k) => +(all(l, k) > 0);
	const mon = k => all(vol, k) + one(charging, k) + one(abilities, k) + one(items, k) + one(status, k) + all(kinds.slot, k);
	const own = natdex ? { allies: 0, foes: 1 } : { allies: 1, foes: 2 };
	const active = 2 * own.allies + own.foes + (natdex ? 1 : 0);
	const names = new Set();
	for (const x of [...vol, ...charging, ...kinds.side, ...kinds.slot, ...kinds.pseudo, ...abilities, ...items, ...status]) {
		for (const k in x) if (/^on[A-Z]/.test(k) && !/(Order|Priority)$/.test(k)) names.add(k.replace(/^on(Ally|Foe|Any|Source)?/, ''));
	}
	// Start, End, Restart and the like belong to one effect; Residual and SwitchIn are field events.
	for (const e of ['Start', 'End', 'Restart', 'Copy', 'Residual', 'FieldResidual', 'SideResidual', 'FieldStart', 'FieldEnd', 'FieldRestart', 'SideStart', 'SideEnd', 'SideRestart']) names.delete(e);
	const perTarget = e => mon(`on${e}`) + (own.allies + 1) * mon(`onAlly${e}`) + active * mon(`onAny${e}`) + own.foes * mon(`onFoe${e}`) + mon(`onSource${e}`) +
		all(kinds.side, `on${e}`) + all(kinds.side, `onAlly${e}`) + all(kinds.side, `onFoe${e}`) + 2 * all(kinds.side, `onAny${e}`) + all(kinds.side, `onSource${e}`) +
		all(kinds.pseudo, `on${e}`) + all(kinds.pseudo, `onAny${e}`) + 2;
	const spread = natdex ? 1 : 3;
	const count = [...names].map(e => [perTarget(e) * (['TryHit', 'Invulnerability', 'DamagingHit', 'AfterMoveSecondary'].includes(e) ? spread : 1), e]).sort((a, b) => b[0] - a[0]);
	// Residual: what counts down or acts. The volatiles are bounded by their pool.
	const acts = (l, ...k) => l.filter(x => timed(x) || k.some(y => x[y])).length;
	const rest = 4 * active + 2 * acts(kinds.side, 'onSideResidual') + active * all(kinds.side, 'onResidual') + active * acts(kinds.slot, 'onResidual') +
		acts(kinds.pseudo, 'onFieldResidual') + active * all(kinds.pseudo, 'onResidual') + 2 * (1 + active);

	// Which moves that call a move can call another one that does.
	const callers = ['metronome', 'sleeptalk', 'assist', 'copycat', 'mefirst', 'mirrormove', 'naturepower'].map(id => d.moves.get(id)).filter(legal);
	const refuses = { metronome: m => !m.flags.metronome, sleeptalk: m => m.flags.nosleeptalk, assist: m => m.flags.noassist, copycat: m => m.flags.failcopycat, mefirst: m => m.category === 'Status', mirrormove: m => !m.flags.mirror, naturepower: () => true };
	const next = c => callers.filter(m => m !== c && !refuses[c.id](m));
	const depth = c => 1 + Math.max(0, ...next(c).map(depth));

	console.log(`${natdex ? 'National Dex' : `Gen ${g}`}: ${kinds.side.length} kinds on a side, ${kinds.slot.length} on a slot, ${kinds.pseudo.length} on the field`);
	console.log(`  volatiles: ${vol.length} kinds and the charging moves', ${lasting.length} of them lasting; at most ${most} lasting ones on one Pokemon`);
	console.log(`  handlers of one event: ${count.slice(0, 4).map(([n, e]) => `${e} ${n}`).join(', ')}; of a residual: the volatiles and ${rest}`);
	console.log(`  moves calling moves: at most ${Math.max(...callers.map(depth))} in a row`);
	if (process.argv.includes('--kinds')) {
		for (const [name, l] of [['on a side', kinds.side], ['on a slot', kinds.slot], ['on the field', kinds.pseudo], ['lasting volatiles', lasting], ['timed volatiles', vol.filter(timed)]]) {
			console.log(`  ${name}: ${l.map(c => c.id + (timed(c) ? ` ${longest(c)}` : '')).join(', ')}`);
		}
	}
}
process.exit(0);
