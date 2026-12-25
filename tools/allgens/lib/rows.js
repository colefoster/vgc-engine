'use strict';
const path = require('path');
const { Dex, TeamValidator } = require('./ps.js');

const { rows: ROWS, scenarioSets: SETS } = require('../rows.json');

/** A row with its Showdown format, dex, rule table and validator. */
function loadRow(id) {
	const row = ROWS.find(r => r.id === id);
	if (!row) throw new Error(`no row ${id}; rows: ${ROWS.map(r => r.id).join(', ')}`);
	if (Dex.formats.validate(row.format) !== row.format) throw new Error(`${id}: Showdown normalizes the format to ${Dex.formats.validate(row.format)}`);
	const format = Dex.formats.get(row.format, true);
	const dex = Dex.forFormat(format);
	const rules = dex.formats.getRuleTable(format);
	const speciesClause = rules.has('speciesclause');
	return {
		...row, psFormat: format, dex, rules, gen: dex.gen, speciesClause,
		champions: dex.currentMod.startsWith('champions'),
		// National Dex allows what later games left out; the validator says which of it.
		natdex: rules.has('natdexmod'),
		allows: x => x.exists && (!x.isNonstandard || (rules.has('natdexmod') && !['CAP', 'Custom', 'Future'].includes(x.isNonstandard))),
		itemClause: rules.has('itemclause'),
		doubles: format.gameType === 'doubles',
		// A format that sets every level to 50 gets sets at 50, as players send them.
		level: rules.adjustLevel || rules.adjustLevelDown || null,
		validator: new TeamValidator(format),
	};
}

const REPO = path.resolve(__dirname, '../../..');
// What a throwaway ledger leads to is written next to it, not over the real documents.
const DOCS = process.env.ALLGENS_LEDGER ? path.join(path.dirname(path.resolve(process.env.ALLGENS_LEDGER)), 'docs') : path.join(REPO, 'docs/accuracy');

module.exports = { DOCS, ROWS, SETS, loadRow, ALLGENS: path.resolve(__dirname, '..'), REPO };
