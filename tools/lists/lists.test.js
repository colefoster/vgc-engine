// Run: PS_DIR=<built Showdown pin> node --test tools/lists/lists.test.js
// Every hand-written list of the core names what the pinned Showdown does. With DEX_TABLES=<data_tables.rs> also the dex's flags.
'use strict';
const assert = require('node:assert/strict');
const test = require('node:test');
const { bad, lists, tables } = require('./check.js');

const results = [...lists(), ...(process.env.DEX_TABLES ? tables(process.env.DEX_TABLES) : [])];
for (const r of results) {
	test(`${r.at}: ${r.title}`, () => {
		assert.equal(r.error, undefined);
		if (bad(r)) assert.fail(r.mods.map(m => `${m.mod}: missing [${m.missing}], extra [${m.extra}]`).join('; '));
	});
}
