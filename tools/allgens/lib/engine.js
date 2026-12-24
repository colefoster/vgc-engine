// Runs one game on an engine: any program that speaks `pokemon-showdown simulate-battle` on stdin and stdout.
'use strict';
const { spawn } = require('child_process');

// An engine that needs longer than this for one write, or for the whole game, has timed out, and that is a mismatch.
const WRITE_LIMIT_MS = 20_000;
const GAME_LIMIT_MS = 180_000;
const MESSAGE_BREAK = /\n\n(?=(?:update|sideupdate|end|requesteddata)\n)/;
const BARRIER = '>requestteam p1';

const splitMessages = text => text.split(MESSAGE_BREAK).map(m => m.replace(/\n+$/, '')).filter(Boolean);

/**
 * Feeds the engine one write per read of its stdin, as Showdown's stream gets them. Writes merged into one read lose the
 * requests between them, so each write carries a read-only `>requestteam` and the next one waits for its answer.
 * Resolves to { segments, failure }: segments[i] holds the messages answering write i, and failure is null or
 * { kind: 'refused' | 'crash' | 'timeout', text, write }.
 */
function runEngine(writes, command, { writeLimit = WRITE_LIMIT_MS, gameLimit = GAME_LIMIT_MS, env } = {}) {
	return new Promise(resolve => {
		const child = spawn(command[0], command.slice(1), { stdio: ['pipe', 'pipe', 'pipe'], env: env ? { ...process.env, ...env } : process.env });
		const segments = [];
		let buffer = '';
		let stderr = '';
		let at = -1; // the write being answered
		let sent = 0;
		let ended = false;
		let done = false;
		let timer = null;
		const started = Date.now();

		const finish = failure => {
			if (done) return;
			done = true;
			clearTimeout(timer);
			child.kill('SIGKILL');
			resolve({ segments, failure });
		};
		const failed = (kind, text) => {
			flush();
			finish({ kind, text: text.trim().slice(0, 2000), write: Math.max(0, at) });
		};
		const take = messages => {
			const target = segments[Math.max(0, at)] || (segments[Math.max(0, at)] = []);
			for (const m of messages) {
				if (m.startsWith('requesteddata')) continue;
				if (m === 'end' || m.startsWith('end\n')) ended = true;
				target.push(m);
			}
		};
		const flush = () => {
			if (buffer) take(splitMessages(buffer));
			buffer = '';
		};
		const send = () => {
			clearTimeout(timer);
			if (sent >= writes.length) {
				child.stdin.end();
				timer = setTimeout(() => failed('timeout', `no exit ${writeLimit} ms after the last write`), writeLimit);
				return;
			}
			at = sent;
			segments[at] = [];
			// p1's team can't be asked for before p1 exists, so write 0 goes without a barrier.
			const barrier = sent > 0;
			child.stdin.write(`${writes[sent++]}\n${barrier ? `${BARRIER}\n` : ''}`);
			const left = Math.min(writeLimit, gameLimit - (Date.now() - started));
			timer = setTimeout(() => failed('timeout', `no answer to write ${at} (${writes[at].slice(0, 80)}) in ${Math.max(left, 0)} ms`), Math.max(left, 0));
			if (!barrier) setImmediate(send);
		};

		child.stdout.setEncoding('utf8');
		child.stderr.setEncoding('utf8');
		child.stderr.on('data', d => { if (stderr.length < 1e5) stderr += d; });
		child.stdout.on('data', d => {
			if (done) return;
			buffer += d;
			// An answer is complete once the barrier's reply and its closing blank line are in, or the game's end is.
			const reply = buffer.startsWith('requesteddata\n') ? 0 : buffer.indexOf('\n\nrequesteddata\n') + 2;
			const answered = reply !== 1 && buffer.startsWith('requesteddata\n', reply) && buffer.endsWith('\n\n');
			const over = /(?:^|\n\n)end\n[^\n]*\n\n$/.test(buffer);
			if (!answered && !over) return;
			flush();
			if (ended) {
				clearTimeout(timer);
				child.stdin.end();
				// Output after the end would be a difference, so read on until the engine exits.
				timer = setTimeout(() => failed('timeout', `no exit ${writeLimit} ms after the end`), writeLimit);
			} else {
				send();
			}
		});
		child.stdin.on('error', () => {});
		child.on('error', e => failed('crash', `could not run ${command[0]}: ${e.message}`));
		child.on('close', (code, signal) => {
			if (done) return;
			flush();
			if (!code && !signal) return finish(null);
			// Refusing a battle is an error exit before the first choice; a panic is a crash wherever it happens.
			const early = at <= 2 && !signal && !/panicked at/.test(stderr);
			failed(early ? 'refused' : 'crash', `${signal || `exit ${code}`}: ${stderr}`);
		});
		send();
	});
}

module.exports = { GAME_LIMIT_MS, runEngine, splitMessages, WRITE_LIMIT_MS };
