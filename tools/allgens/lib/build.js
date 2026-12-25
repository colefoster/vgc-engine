// Builds the engine of one commit, so that the binary can only come from that commit: the source is a fresh `git archive`
// in a folder of its own, with a target folder of its own. A shared target is not safe. Cargo goes by file times, and an
// older checkout looks unchanged to it.
'use strict';
const { execFileSync, spawn, spawnSync } = require('child_process');
const { createHash } = require('crypto');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { CACHE } = require('./pool.js');

const ENGINES = path.join(CACHE, 'engine');
// The self-check puts something else in its place.
const UNRAID = process.env.ALLGENS_UNRAID || path.join(os.homedir(), 'Dev/headquarters/bin/unraid-run');
const UNRAID_DEX = '/mnt/cache/share/vgc-parity/dex';
// What the engine's build reads from the repository, besides the dex folder.
const INPUTS = ['crates', 'data', 'Cargo.toml', 'Cargo.lock', '.cargo', 'rust-toolchain', 'rust-toolchain.toml'];
// The hash of those files that scores are made with, the same on the Mac and on unraid.
const DEX = '751189d6920f';
const DEX_FILES = ['abilities.json', 'items.json', 'learnsets.json', 'moves.json', 'pokedex.json', 'typechart.json'];

const git = (dir, ...a) => execFileSync('git', ['-C', dir, ...a], { encoding: 'utf8', maxBuffer: 1 << 28 });
const sha256 = data => createHash('sha256').update(data).digest('hex');
const dexDir = () => process.env.VGC_DEX_DIR || path.join(os.homedir(), 'Dev/localdex/data');
const dexText = hashes => sha256(DEX_FILES.map((f, i) => `${hashes[i]}  ${f}\n`).join('')).slice(0, 12);

/** The last commit that changed the engine, when HEAD has just what it had: a new tool commit is not a new engine. */
function engineCommit(src) {
	const top = git(src, 'rev-parse', '--show-toplevel').trim();
	const head = git(top, 'rev-parse', 'HEAD').trim();
	const last = git(top, 'log', '-1', '--format=%H', 'HEAD', '--', ...INPUTS).trim();
	const dirty = git(top, 'status', '--porcelain', '--', ...INPUTS) !== '';
	return { top, dirty, commit: last && !git(top, 'diff', '--name-only', last, head, '--', ...INPUTS) ? last : head };
}

/** Copies what is to be built into an empty folder: the commit, or for uncommitted changes the files as they are now. */
function exportSource(src, to) {
	const { top, commit, dirty } = engineCommit(src);
	fs.rmSync(to, { recursive: true, force: true });
	fs.mkdirSync(to, { recursive: true });
	if (!dirty) {
		execFileSync('tar', ['-x', '-C', to], { input: execFileSync('git', ['-C', top, 'archive', commit], { maxBuffer: 1 << 30 }) });
		return { commit, dirty, id: commit.slice(0, 12) };
	}
	const files = git(top, 'ls-files', '-z', '-co', '--exclude-standard').split('\0').filter(f => f && fs.existsSync(path.join(top, f)));
	const hash = createHash('sha256');
	for (const f of files) {
		const data = fs.readFileSync(path.join(top, f));
		if (INPUTS.some(i => f === i || f.startsWith(`${i}/`))) hash.update(`${f}\0${data.length}\0`).update(data);
		fs.mkdirSync(path.dirname(path.join(to, f)), { recursive: true });
		fs.writeFileSync(path.join(to, f), data);
	}
	return { commit, dirty, id: `${commit.slice(0, 12)}-dirty-${hash.digest('hex').slice(0, 8)}` };
}

/**
 * Builds a checkout's engine into <engines>/<id>-<os> and returns that folder. With `seeds` it is the program of
 * tools/allgens/seeds instead, linked to that checkout's crates, and the folder is <id>-seeds-<os>.
 */
function build({ src, where = 'mac', seeds = false, pkg = seeds ? 'allgens-seeds' : 'vgc-engine-cli', bin = seeds ? 'allgens-seeds' : 'vgc', engines = ENGINES, scratch = path.join(CACHE, 'build') }) {
	const work = path.join(scratch, String(process.pid));
	try {
		const source = path.join(work, 'src');
		const { commit, dirty, id } = exportSource(src, source);
		const out = path.join(engines, `${id}${seeds ? '-seeds' : ''}-${where === 'unraid' ? 'linux' : process.platform}`);
		const at = 'tools/allgens/seeds';
		if (seeds) {
			fs.rmSync(path.join(source, at), { recursive: true, force: true });
			fs.cpSync(path.join(__dirname, '../seeds'), path.join(source, at), { recursive: true });
			// The same versions of everything as the engine.
			fs.copyFileSync(path.join(source, 'Cargo.lock'), path.join(source, at, 'Cargo.lock'));
		}
		const manifest = seeds ? ['--manifest-path', `${at}/Cargo.toml`] : [];
		let binary;
		let dex;
		const run = (command, args, options) => {
			const r = spawnSync(command, args, { stdio: 'inherit', ...options });
			if (r.error) throw r.error;
			if (r.status !== 0) throw new Error(`${path.basename(command)} ended with ${r.signal || `exit ${r.status}`}`);
		};
		if (where === 'unraid') {
			// unraid-run takes 41 characters, and a build of uncommitted files has a longer id.
			const name = `ag-oracle-build-${id.replace(/^(.{8}).{4}-dirty-/, '$1-')}-${process.pid.toString(36)}`;
			binary = path.join(source, 'built');
			run(UNRAID, [name, source, '--cargo', '--cpus', '4', '--memory', '4', '--minutes', '60', '--wait', '60',
				'--mount', `${UNRAID_DEX}:/dex`, '--env', 'VGC_DEX_DIR=/dex/package/data', '--get', 'built', '--get', 'dex-hashes', '--', 'sh', '-c',
				`cargo build --release ${manifest.join(' ')} -p ${pkg} --bin ${bin} -j 4 && cp "\${CARGO_TARGET_DIR:-${seeds ? `${at}/target` : 'target'}}/release/${bin}" built && cd /dex/package/data && sha256sum ${DEX_FILES.join(' ')} > /w/dex-hashes`]);
			dex = dexText(fs.readFileSync(path.join(source, 'dex-hashes'), 'utf8').trim().split('\n').map(l => l.split(' ')[0]));
			run(UNRAID, ['--clean', name, '--apply']);
		} else {
			const target = path.join(work, 'target');
			run('nice', ['cargo', 'build', '--release', '--quiet', ...manifest, '-p', pkg, '--bin', bin, '-j', '6'], { cwd: source, env: { ...process.env, CARGO_TARGET_DIR: target } });
			binary = path.join(target, 'release', bin);
			dex = pkg === 'vgc-engine-cli' || seeds ? dexText(DEX_FILES.map(f => sha256(fs.readFileSync(path.join(dexDir(), f))))) : null;
		}
		fs.mkdirSync(out, { recursive: true });
		fs.copyFileSync(binary, path.join(out, 'vgc'));
		fs.chmodSync(path.join(out, 'vgc'), 0o755);
		const info = { ...(seeds ? { seeds: true } : {}), commit, dirty, sha256: sha256(fs.readFileSync(path.join(out, 'vgc'))), dex, from: dirty ? 'working files' : 'git archive', built: new Date().toISOString() };
		fs.writeFileSync(path.join(out, 'engine.json'), `${JSON.stringify(info)}\n`);
		return out;
	} finally {
		fs.rmSync(work, { recursive: true, force: true });
	}
}

// CI's test job (.github/workflows/ci.yml), and its job for the Python wheel below. The speed guard compares two commits,
// and is not a test of one.
// The solver's slow single-threaded tests run apart, next to the rest, with the features that the other crates turn on
// for it when the workspace is tested as one.
const SOLVER = 'cargo test -p vgc-solver --features vgc-engine-core/ps-rng,vgc-engine-core/chance,vgc-engine-replay/ps-rng';
const SUITE = [
	'cargo test --workspace --exclude vgc-engine-py --exclude vgc-solver', SOLVER,
	...['ps_suite', 'ps_moves', 'save_load'].map(t => `cargo test -p vgc-engine-conformance --features ps-rng --test ${t}`),
];

// CI's python job, for both of its versions.
const PYTHONS = ['3.9', '3.13'];
const wheel = version => `python ${version}: wheel and pytest`;
const WHEEL = [
	'curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal', '. "$HOME/.cargo/env"',
	'python -m pip install --quiet "maturin>=1.7,<2.0" pytest numpy',
	'maturin build --release -m crates/vgc-engine-py/Cargo.toml --features ps-rng -i python -o dist',
	'python -m pip install --quiet --no-index --find-links dist vgc-engine',
	'python -m pytest crates/vgc-engine-py/tests -q',
].join(' && ');
// What a commit's record has to have before its suite counts.
const COMMANDS = [...SUITE, ...PYTHONS.map(wheel)];
const complete = record => !!record && record.ok && COMMANDS.every(c => (record.results || []).some(r => r.command === c && r.status === 0 && r.passed > 0 && r.failed === 0));

/** Runs the full test suite of a checkout's commit on unraid: { commit, results: [{ command, status, passed, failed, ignored }] }. */
async function testSuite(src, { serial } = {}) {
	const work = path.join(CACHE, 'build', `tests-${process.pid}`);
	try {
		const { commit, dirty } = exportSource(src, work);
		if (dirty) throw new Error('the test suite is recorded for a commit: commit crates/ and data/ first');
		const id = `${commit.slice(0, 12)}-${process.pid.toString(36)}`;
		fs.mkdirSync(path.join(work, 'suite'));
		const part = (name, commands, cpus, memory) => new Promise((resolve, reject) => {
			const files = commands.map(c => `suite/${SUITE.indexOf(c)}`);
			const script = commands.map((c, i) => `${c} --no-fail-fast > ${files[i]}.log 2>&1; echo $? > ${files[i]}.status`).join('; ');
			spawn(UNRAID, [name, work, '--cargo', '--cpus', `${cpus}`, '--memory', `${memory}`, '--minutes', '180', '--wait', '60', '--mount', `${UNRAID_DEX}:/dex`,
				'--env', 'VGC_DEX_DIR=/dex/package/data', '--env', `CARGO_BUILD_JOBS=${cpus}`, ...files.flatMap(f => ['--get', `${f}.log`, '--get', `${f}.status`]), '--', 'sh', '-c', script], { stdio: 'inherit' })
				.on('error', reject).on('close', (status, signal) => {
					if (status !== 0) return reject(new Error(`unraid-run ${name} ended with ${signal || `exit ${status}`}`));
					spawnSync(UNRAID, ['--clean', name, '--apply'], { stdio: 'inherit' });
					resolve();
				});
		});
		const rest = part(`ag-oracle-tests-${id}`, SUITE.filter(c => c !== SOLVER), 4, 4);
		if (serial) await rest; // when unraid has room for one container
		const parts = await Promise.allSettled([rest, part(`ag-oracle-solver-${id}`, [SOLVER], 2, 2)]);
		const broke = parts.find(p => p.status === 'rejected');
		if (broke) throw broke.reason;
		const results = SUITE.map((command, i) => {
			const text = fs.readFileSync(path.join(work, 'suite', `${i}.log`), 'utf8');
			const sum = [...text.matchAll(/^test result: .*?(\d+) passed; (\d+) failed; (\d+) ignored/gm)].reduce((t, m) => t.map((n, k) => n + +m[k + 1]), [0, 0, 0]);
			const status = +fs.readFileSync(path.join(work, 'suite', `${i}.status`), 'utf8') || (sum[0] ? 0 : 1);
			if (status) console.error(`${command}:\n${text.split('\n').filter(l => /^test .* FAILED|^error|panicked/.test(l)).slice(0, 40).join('\n')}`);
			return { command, status, passed: sum[0], failed: sum[1], ignored: sum[2] };
		});
		for (const version of PYTHONS) {
			const n = `ag-oracle-wheel-${version.replace('.', '')}-${commit.slice(0, 12)}-${process.pid.toString(36)}`;
			const file = `suite/wheel-${version}`;
			const p = spawnSync(UNRAID, [n, work, '--image', `python:${version}-bookworm`, '--cpus', '4', '--memory', '4', '--minutes', '120', '--wait', '60', '--mount', `${UNRAID_DEX}:/dex`,
				'--env', 'VGC_DEX_DIR=/dex/package/data', '--env', 'CARGO_BUILD_JOBS=4', '--get', `${file}.log`, '--get', `${file}.status`, '--', 'bash', '-c', `mkdir -p suite; (${WHEEL}) > ${file}.log 2>&1; echo $? > ${file}.status`], { stdio: 'inherit' });
			if (p.status !== 0) throw new Error(`unraid-run ended with ${p.signal || `exit ${p.status}`}`);
			const text = fs.readFileSync(path.join(work, `${file}.log`), 'utf8');
			const count = word => +((text.match(new RegExp(`(\\d+) ${word}`, 'g')) || []).at(-1) || '0').split(' ')[0];
			const status = +fs.readFileSync(path.join(work, `${file}.status`), 'utf8') || (count('passed') ? 0 : 1);
			if (status) console.error(`${wheel(version)}:\n${text.split('\n').slice(-40).join('\n')}`);
			results.push({ command: wheel(version), status, passed: count('passed'), failed: count('failed'), ignored: count('skipped') });
			spawnSync(UNRAID, ['--clean', n, '--apply'], { stdio: 'inherit' });
		}
		return { commit, results };
	} finally {
		fs.rmSync(work, { recursive: true, force: true });
	}
}

module.exports = { COMMANDS, complete, testSuite, build, DEX, engineCommit, ENGINES, UNRAID };
