// The pinned Showdown. PS_DIR is a built checkout (or a copy of its dist/ and node_modules).
'use strict';
const { execFileSync } = require('child_process');
const fs = require('fs');
const path = require('path');

const PIN = 'fffbaec21d70695badea6bdf6b6c2d2747c56954';
const PS_DIR = process.env.PS_DIR || path.resolve(__dirname, '../../../../ps-pin');
const DIST = path.join(PS_DIR, 'dist/sim');
if (!fs.existsSync(path.join(DIST, 'index.js'))) throw new Error(`no built Showdown at ${PS_DIR}; set PS_DIR`);

/** The commit of PS_DIR: its git HEAD, or the COMMIT file in a copy made by `allgens.js stage`. */
function commit() {
	const file = path.join(PS_DIR, 'COMMIT');
	if (fs.existsSync(file)) return fs.readFileSync(file, 'utf8').trim();
	return execFileSync('git', ['-C', PS_DIR, 'rev-parse', 'HEAD'], { encoding: 'utf8' }).trim();
}
if (commit() !== PIN) throw new Error(`Showdown at ${PS_DIR} is ${commit()}, not the pin ${PIN}`);

const { BattleStream, Dex, TeamValidator, Teams } = require(path.join(DIST, 'index.js'));

module.exports = { PIN, PS_DIR, DIST, BattleStream, Dex, TeamValidator, Teams };
