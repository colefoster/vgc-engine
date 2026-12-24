// Plays one input log on Showdown (in process) and on `vgc sim`, for ps-suite.js and ps-moves.js.
// Needs PS_DIST=<ps>/dist/sim and VGC_BIN=<vgc>.
'use strict';
const path = require('path');
const { spawn } = require('child_process');

const PS_DIST = process.env.PS_DIST;
if (!PS_DIST) throw new Error('set PS_DIST');
const { BattleStream } = require(path.join(PS_DIST, 'index.js'));
const VGC = process.env.VGC_BIN;
if (!VGC) throw new Error('set VGC_BIN');

const MESSAGE_BREAK = /\n\n(?=(?:update|sideupdate|end|requesteddata)\n)/;
const norm = s => s.replace(/\|t:\|\d+/g, '|t:|');

function runShowdown(log) {
	const stream = new BattleStream();
	const messages = [];
	stream.push = m => messages.push(m);
	for (const line of log) stream.write(line);
	return messages.map(m => norm(m).replace(/\n+$/, ''));
}

function runEngine(log) {
	return new Promise(resolve => {
		const child = spawn(VGC, ['sim']);
		let out = '';
		let barriers = 0;
		let scanned = 0;
		let wake = null;
		child.stdout.setEncoding('utf8');
		child.stdout.on('data', d => {
			out += d;
			for (;;) {
				const at = out.indexOf('requesteddata\n', scanned);
				if (at < 0) break;
				if (at === 0 || out.startsWith('\n\n', at - 2)) barriers++;
				scanned = at + 1;
			}
			if (wake) wake();
		});
		child.stdin.on('error', () => {});
		child.on('close', () => {
			if (wake) wake();
			resolve(out.split(MESSAGE_BREAK).map(m => norm(m).replace(/\n+$/, '')).filter(m => m && !m.startsWith('requesteddata')));
		});
		(async () => {
			for (let i = 0; i < log.length; i++) {
				child.stdin.write(`${log[i]}\n${i ? '>requestteam p1' : ''}\n`);
				const started = Date.now();
				while (i && barriers < i && child.exitCode === null && !out.includes('\nend\n') && Date.now() - started < 3000) {
					await new Promise(r => {
						wake = r;
						setTimeout(r, 20);
					});
				}
			}
			child.stdin.end();
		})();
	});
}

// The same battle facts on both sides, without message boundaries: all writes to `vgc sim` wait
// for a reply, but a chunk can still group lines differently.
function flat(messages) {
	const log = [];
	const requests = { p1: [], p2: [] };
	let end = null;
	for (const m of messages) {
		const [kind, ...rest] = m.split('\n');
		if (kind === 'update') {
			log.push(...rest.filter(l => l && l !== '|' && !l.startsWith('|debug|')));
		} else if (kind === 'sideupdate') {
			if (rest[1] && rest[1].startsWith('|request|')) requests[rest[0]].push(rest[1]);
		} else if (kind === 'end') {
			end = JSON.parse(rest.join('\n'));
			delete end.inputLog;
		}
	}
	return { log, requests, end };
}

module.exports = { flat, runEngine, runShowdown };
