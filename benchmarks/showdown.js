'use strict';
// node benchmarks/showdown.js CHECKOUT GAMES.json REPEAT, run by compare.py: replays input logs on Pokémon Showdown.
// Prints {commit, checksums, stream_seconds, battle_seconds} as JSON.

const crypto = require('crypto');
const fs = require('fs');
const path = require('path');
const { execFileSync } = require('child_process');

const [checkout, file, repeat] = process.argv.slice(2);
const sim = path.resolve(checkout, 'dist', 'sim');
if (!fs.existsSync(sim)) {
	console.error(`${sim} does not exist. In the checkout, run: npm install && node build`);
	process.exit(1);
}
const { BattleStream } = require(path.join(sim, 'battle-stream.js'));
const { Battle } = require(path.join(sim, 'battle.js'));
const games = JSON.parse(fs.readFileSync(file, 'utf8'));

/** The server's way: text in, messages out. */
async function stream(lines) {
	const s = new BattleStream();
	const messages = [];
	for (const line of lines) await s.write(line);
	void s.writeEnd(); // Without it, a game that did not end would wait here for ever.
	for await (const m of s) messages.push(m);
	return messages;
}

/** The library's way: the Battle object, with its messages thrown away. */
function battle(lines) {
	let b;
	for (const line of lines) {
		const [, type, rest] = /^>(\S+) (.*)$/.exec(line);
		if (type === 'start') {
			b = new Battle({ ...JSON.parse(rest), send() {} });
		} else if (type === 'player') {
			b.setPlayer(rest.slice(0, 2), JSON.parse(rest.slice(3)));
		} else {
			b.choose(type, rest);
		}
	}
}

function checksum(messages) {
	return crypto.createHash('sha256').update(messages.join('\n').replace(/\|t:\|\d+/g, '|t:|')).digest('hex');
}

async function timed(play) {
	const seconds = [];
	for (let i = 0; i < Number(repeat); i++) {
		const t0 = process.hrtime.bigint();
		for (const g of games) await play(g);
		seconds.push(Number(process.hrtime.bigint() - t0) / 1e9);
	}
	return seconds;
}

let done = false;
process.on('exit', code => {
	if (!done && !code) {
		console.error('showdown.js stopped early');
		process.exitCode = 1;
	}
});

(async () => {
	// This first pass also warms the JIT up, so it is not timed.
	const checksums = [];
	for (const g of games) checksums.push(checksum(await stream(g)));
	const stream_seconds = await timed(stream);
	for (const g of games) battle(g);
	const battle_seconds = await timed(battle);
	let commit = null;
	try {
		commit = execFileSync('git', ['-C', checkout, 'rev-parse', 'HEAD'], { encoding: 'utf8' }).trim();
	} catch {}
	done = true;
	console.log(JSON.stringify({ commit, checksums, stream_seconds, battle_seconds }));
})();
