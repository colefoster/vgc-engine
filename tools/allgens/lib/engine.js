// Runs one game on an engine: any program that speaks `pokemon-showdown simulate-battle` on stdin and stdout.
'use strict';
const { spawn } = require('child_process');

// An engine that needs longer than this for one write, or for the whole game, has timed out, and that is a mismatch.
const WRITE_LIMIT_MS = 20_000;
const GAME_LIMIT_MS = 180_000;
const MESSAGE_BREAK = /\n\n(?=(?:update|sideupdate|end|requesteddata)\n)/;

// Each message is followed by a blank line; any other line break in it is its own.
const splitMessages = text => text.replace(/\n\n$/, '').split(MESSAGE_BREAK).filter(Boolean);

/**
 * Feeds the engine one write per read of its stdin, as Showdown's stream gets them. Writes merged into one read lose the
 * requests between them, so each write carries a read-only question. Its answer comes before the write's own log and
 * requests, which Showdown sends when the read is done, so a second question, alone in its read, marks where those end.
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
		let asked = 0;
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
			asked = 1;
			child.stdin.write(`${writes[sent++]}\n${at ? '>requestteam p1' : '>requestlog'}\n`);
			const left = Math.min(writeLimit, gameLimit - (Date.now() - started));
			timer = setTimeout(() => failed('timeout', `no answer to write ${at} (${writes[at].slice(0, 80)}) in ${Math.max(left, 0)} ms`), Math.max(left, 0));
		};

		child.stdout.setEncoding('utf8');
		child.stderr.setEncoding('utf8');
		child.stderr.on('data', d => { if (stderr.length < 1e5) stderr += d; });
		child.stdout.on('data', d => {
			if (done) return;
			buffer += d;
			const over = /(?:^|\n\n)end\n[^\n]*\n\n$/.test(buffer);
			if (!over) {
				const answers = [...buffer.matchAll(/(?:^|\n\n)requesteddata\n/g)];
				if (!answers.length) return;
				if (asked === 1) {
					asked = 2;
					child.stdin.write(at ? '>requestteam p1\n' : '>requestlog\n');
					return;
				}
				// Both answers are in, and the second is complete: it closes with the first blank line after it starts.
				if (answers.length < 2 || buffer.indexOf('\n\n', answers[1].index + 2) !== buffer.length - 2) return;
			}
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
