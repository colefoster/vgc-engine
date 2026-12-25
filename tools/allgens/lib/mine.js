// Finds scenarios: for a row and a target, the shortest of a few random short battles in which Showdown really ran the
// target. Nothing here is written by hand, and the proof comes from handlers.js, not from reading the log.
//   move:x      the move was used and did not fail and, when Showdown has code for it, some of that code had an effect
//   ability:x   some of its code had an effect, or Showdown's core asked for it and it was there
//   rule:x      the clause stopped something
//   any handler name   that handler had an effect
'use strict';
const { legal } = require('./coverage.js');
const { segmentHash } = require('./compare.js');
const { forAlly, paths, Recorder, universe } = require('./handlers.js');
const { playGame } = require('./play.js');
const { loadPool } = require('./pool.js');
const { loadRow } = require('./rows.js');
const { prepare } = require('./team.js');
const { wanted } = require('./want.js');

/** What a row needs a scenario for: every legal move and ability, those only battle brings out included. */
function targets(row) {
	const { dex } = row;
	if (row.clauses) return row.clauses.map(id => `rule:${id}`);
	const all = legal(row.id);
	return [
		...[...all.moves, ...all.zMoves, ...all.maxMoves].map(m => `move:${dex.moves.get(m).id}`),
		...[...all.abilities, ...all.formeAbilities].map(a => `ability:${dex.abilities.get(a).id}`),
	];
}

// Clearing up after an effect proves little by itself.
const minor = h => /\.(onEnd|onSwitchOut)$/.test(h) && !/^ability:(naturalcure|regenerator|zerotohero)\./.test(h);

class Miner {
	constructor(rowId) {
		this.row = loadRow(rowId);
		this.pool = prepare(this.row, loadPool(this.row));
		this.recorder = new Recorder(this.row);
		this.dex = this.row.dex;
	}

	/**
	 * 3 the target had its effect; 2 a move worked, but its own code had none; 1 it was there and nothing came of it (a move
	 * that failed, an ability on an active Pokemon); 0 not even that.
	 */
	proof(target, game) {
		const { acted, called } = this.recorder;
		const dot = target.indexOf('.');
		if (dot > 0) return acted[target] ? 3 : 0;
		const own = Object.keys(acted).filter(h => h.startsWith(`${target}.`) && !h.endsWith('.(ally)') && !minor(h));
		const [kind, id] = target.split(':');
		if (kind !== 'move') return own.length ? 3 : game && kind === 'ability' && game.coverage.played.abilities[this.dex.abilities.get(id).name] ? 1 : 0;
		// Teleport up to gen 7: all it does is fail.
		if (acted[`${target}.onTry`] && this.recorder.refusals.has(`${target}.onTry`)) return 3;
		if (!acted[`${target}.(worked)`]) return called[`${target}.(used)`] ? 1 : 0;
		const code = paths(this.dex.data.Moves[target.slice(5)]);
		return !code.length || own.length > 1 ? 3 : 2;
	}

	/** Whether the game showed the target touching an ally: for a redirection, that it turned a move away. */
	ally(target) {
		const { acted } = this.recorder;
		const id = target.split('.')[0];
		const redirect = Object.keys(acted).some(h => h.startsWith(`${id}.`) && h.endsWith('RedirectTarget'));
		return /^move:(followme|ragepowder|spotlight)$/.test(id) ? redirect : !!acted[`${id}.(ally)`];
	}

	/** { target, proof, tries, scenario, acted }, or without a scenario { target, proof: 0, tries } */
	mine(target, budget) {
		const { row, pool, recorder, dex } = this;
		const base = target.split('.')[0];
		const [kind, id] = base.split(':');
		let names = [base];
		if (kind === 'rule') {
			// Two foes have to get the status, so everyone can cause it.
			const status = id === 'sleepclausemod' ? 'slp' : 'frz';
			names = pool.moves.map(m => dex.moves.get(m)).filter(m => m.status === status || (m.secondaries || []).some(s => s.status === status)).map(m => `move:${m.id}`);
		}
		const { want, focus } = wanted(row, pool, names);
		if (!want) return { target, proof: 0, tries: 0 };
		const move = kind === 'move' && dex.moves.get(id);
		const embody = id.startsWith('embodyaspect') || id === 'terashell' || id === 'teraformzero';
		const rates = {
			mega: kind === 'ability' ? 1 : 0.3, ultra: 1, zmove: move && !move.isZ ? 0 : 1, dynamax: move && !move.isMax ? 0 : move ? 1 : 0.2,
			terastallize: embody || id === 'terastarstorm' || id === 'terablast' ? 1 : 0.1, switch: kind === 'move' ? 0.05 : 0.2,
		};
		const least = Math.max(row.rules.minTeamSize || 1, row.rules.pickedTeamSize || 1, row.doubles ? 3 : 2);
		const more = Math.min(least + 1, row.rules.maxTeamSize || 6);
		// In doubles, what can touch an ally has to be seen doing it.
		const both = row.doubles && !target.includes('.') && forAlly(dex, target);
		if (both) rates.switch = 0.05;
		let best = null;
		let found = 0;
		let tries = 0;
		// A move whose own code never has an effect settles for having worked, after a fair try.
		const enough = () => best && (!both || best.ally) && (best.proof === 3 && found >= 3 || best.proof === 2 && tries >= Math.max(60, budget / 4));
		for (; tries < budget && !enough(); tries++) {
			// Later tries run longer and put the wanted thing on more Pokemon, for effects that need time or company.
			const hard = tries > 80;
			const turns = tries < 40 ? 4 : hard ? 15 : 8;
			recorder.take();
			const wantP = kind === 'rule' ? 0.9 : hard ? 0.3 : 0;
			const p1 = { want, focus, lead: true, wantP, size: hard ? more : least, rates, plain: true };
			const foe = kind === 'rule' || hard && tries % 2 ? { ...p1, lead: kind === 'rule' } : { size: hard ? more : least, plain: true };
			const game = playGame(row, pool, `${row.id}|scenario|${target}|${tries}`, {
				...p1, foe, recorder, stop: battle => battle.turn > turns || battle.turn > 0 && this.proof(target) === 3 && (!both || this.ally(target)),
			});
			if (game.crash) continue;
			const proof = this.proof(target, game);
			if (!proof) continue;
			const ally = both && this.ally(target);
			if (proof === 3 && (!both || ally)) found++;
			const better = !best ? 1 : proof - best.proof || ally - best.ally || best.writes.length - game.writes.length;
			if (better > 0) {
				best = { proof, ally, writes: game.writes, segments: game.segments, acted: Object.keys(recorder.acted) };
			}
		}
		if (!best) return { target, proof: 0, tries };
		const start = JSON.parse(best.writes[0].slice('>start '.length));
		const team = i => JSON.parse(best.writes[i].slice('>player p1 '.length)).team;
		return {
			target, proof: best.proof, tries, acted: best.acted, both, ally: best.ally,
			scenario: {
				t: target, r: row.id, p: best.proof, ...(best.ally ? { y: 1 } : {}), s: start.seed.replace('sodium,', ''), a: team(1), b: team(2),
				c: best.writes.slice(3).map(w => w.slice(1)).join('\n'), h: best.segments.map(segmentHash).join(''),
			},
		};
	}
}

/** Every handler of the row's moves, abilities and items. */
const handlersOf = row => (row.clauses ? [] : universe(row, legal(row.id)).filter(h => !h.endsWith(')')));

module.exports = { handlersOf, Miner, targets };

// As a worker process: mines the targets it is sent.
if (require.main === module) {
	let miner = null;
	process.on('message', ({ row, target, budget }) => {
		miner ||= new Miner(row);
		let result;
		try {
			result = miner.mine(target, budget);
		} catch (e) {
			result = { target, proof: 0, tries: 0, error: `${e.stack || e}`.slice(0, 600) };
		}
		process.send(result);
	});
	process.on('disconnect', () => process.exit(0));
}
