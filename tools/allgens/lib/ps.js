// The pinned Showdown. PS_DIR is a built checkout (or a copy of its dist/ and node_modules).
'use strict';
const { execFileSync } = require('child_process');
const { createHash } = require('crypto');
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

// What the pin builds to. A checkout can be at the right commit with an old or edited build.
const DIST_SHA = 'bb82fc4aad16';
let hashed;
/** A hash of the built files the simulator can load, and of its one runtime dependency. */
function distSha() {
	if (hashed) return hashed;
	const hash = createHash('sha256');
	const visit = (dir, name) => {
		for (const e of fs.readdirSync(dir, { withFileTypes: true }).sort((a, b) => (a.name < b.name ? -1 : 1))) {
			if (e.isDirectory()) visit(path.join(dir, e.name), `${name}/${e.name}`);
			else if (!e.name.endsWith('.map')) hash.update(`${name}/${e.name}\0`).update(createHash('sha256').update(fs.readFileSync(path.join(dir, e.name))).digest());
		}
	};
	for (const d of ['config', 'data', 'lib', 'sim']) visit(path.join(PS_DIR, 'dist', d), d);
	visit(path.dirname(require.resolve('ts-chacha20/package.json', { paths: [DIST] })), 'ts-chacha20');
	return hashed = hash.digest('hex').slice(0, 12);
}
function checkDist() {
	if (distSha() !== DIST_SHA) throw new Error(`Showdown's build at ${PS_DIR}/dist is ${distSha()}, not ${DIST_SHA}: build the pin again`);
}

const { BattleStream, Dex, TeamValidator, Teams } = require(path.join(DIST, 'index.js'));

module.exports = { checkDist, distSha, DIST_SHA, PIN, PS_DIR, DIST, BattleStream, Dex, TeamValidator, Teams };
