#!/usr/bin/env node
// Dumps Showdown's battle rules, so the engine can work out the rule table of a format with custom rules
// (`gen9ou@@@!Species Clause`, crates/vgc-engine-core/src/ps_custom_rules.rs):
//   rules    per mod, id -> { name, value, excludes, ruleset, line, play }
//   formats  id -> { mod, gameType, ruleset, begin }, for the formats in ps_formats.json that Showdown still has
//   tags     the tags a ban or unban may name
// `line` is what the rule writes at battle start, with `{value}` for its value. `play` says what else it does in a
// battle; a rule without it only concerns the team validator. Rules the first mod already gives are left out of the others.
//
// usage: PS_DIST=<pokemon-showdown>/dist/sim node tools/protocol/ps-rules.js
'use strict';
const fs = require('fs');
const path = require('path');
const PS = process.env.PS_DIST;
if (!PS) throw new Error('set PS_DIST to a built pokemon-showdown dist/sim');
const { Dex } = require(path.join(PS, 'index.js'));
const { Tags } = require(path.join(PS, '../data/tags.js'));

const CORE = path.join(__dirname, '../../crates/vgc-engine-core/src');
const MODS = ['gen9', 'gen9predlc', 'champions', 'championsregmb'];

// Rule ids that the battle itself asks for.
const asked = new Set();
for (const dir of [PS, path.join(PS, '../data'), path.join(PS, '../data/mods/champions')]) {
	for (const f of fs.readdirSync(dir)) {
		if (!f.endsWith('.js') || /^(team-validator|dex-formats|rulesets|tags)\.js$/.test(f)) continue;
		for (const m of fs.readFileSync(path.join(dir, f), 'utf8').matchAll(/ruleTable\.has\(["'`]([a-z0-9]+)["'`]\)/g)) asked.add(m[1]);
	}
}

function atStart(rule) {
	const lines = [];
	const play = [];
	const self = new Proxy({}, {
		get: (_, key) => {
			if (key === 'add') return (...args) => lines.push(`|${args.join('|')}`);
			if (key === 'ruleTable') return { valueRules: { get: () => '{value}' }, has: id => (play.push(`asks ${id}`), false) };
			if (key === 'gen') return 9;
			if (key === 'getAllPokemon') return () => (play.push('changes Pokemon'), []);
			play.push(`uses ${String(key)}`);
			return undefined;
		},
		set: (_, key, value) => (play.push(`sets ${String(key)} ${value}`), true),
	});
	try {
		rule.onBegin?.call(self);
	} catch {
		play.push('onBegin');
	}
	return { lines, play };
}

for (const mod of MODS) {
	const dex = Dex.mod(mod);
	for (const id of Object.keys(dex.data.Rulesets)) {
		for (const what of atStart(dex.formats.get(id)).play) if (what.startsWith('asks ')) asked.add(what.slice(5));
	}
}
const rules = {};
for (const mod of MODS) {
	const dex = Dex.mod(mod);
	rules[mod] = {};
	for (const id of Object.keys(dex.data.Rulesets).sort()) {
		const rule = dex.formats.get(id);
		if (rule.effectType !== 'Rule' && rule.effectType !== 'ValidatorRule') continue;
		const { lines, play } = atStart(rule);
		for (const key of Object.keys(rule)) {
			if (key.startsWith('on') && typeof rule[key] === 'function' && !/^on(Begin|Validate|ChangeSet)/.test(key)) play.push(key);
		}
		if (asked.has(id)) play.push('the battle asks for it');
		const entry = {
			name: rule.name,
			...(rule.hasValue ? { value: rule.hasValue === true ? 'text' : rule.hasValue } : {}),
			...(rule.mutuallyExclusiveWith ? { excludes: rule.mutuallyExclusiveWith } : {}),
			...(rule.ruleset.length ? { ruleset: rule.ruleset } : {}),
			...(lines.length ? { line: lines.join('\n') } : {}),
			...(play.length ? { play } : {}),
		};
		if (mod === MODS[0] || JSON.stringify(rules[MODS[0]][id]) !== JSON.stringify(entry)) rules[mod][id] = entry;
	}
}
const formats = {};
for (const { id } of JSON.parse(fs.readFileSync(path.join(CORE, 'ps_formats.json'), 'utf8'))) {
	const f = Dex.formats.get(id);
	if (f.exists) formats[id] = { mod: f.mod, gameType: f.gameType, ruleset: f.ruleset, ...(f.onBegin ? { begin: true } : {}) };
}
const out = path.join(CORE, 'ps_rules.json');
fs.writeFileSync(out, `${JSON.stringify({ rules, formats, tags: Object.keys(Tags).sort() }, null, '\t')}\n`);
console.error(`${Object.keys(rules.gen9).length} rules, ${Object.keys(formats).length} formats -> ${out}`);
