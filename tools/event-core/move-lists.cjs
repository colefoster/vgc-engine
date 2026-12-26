// The moves that King's Rock and Razor Fang work on in gens 2-4, from Showdown's data: writes crates/vgc-engine-event/tests/move-lists.txt.
//   node tools/event-core/move-lists.cjs
//
// Each list is one long condition, so a wrong entry shows only in a game where a holder uses that move and the 10% comes up.
// tests/move_lists.rs compares the lists themselves.
'use strict';
const fs = require('fs');
const path = require('path');
const { Dex } = require(path.join(process.env.PS_DIR || path.join(__dirname, '../../../ps-pin'), 'dist/sim'));
const out = [];
for (const [gen, item, fn] of [[2, 'kingsrock', 'kingsrock_modify_move_g2'], [3, 'kingsrock', 'kingsrock_modify_move_g3'], [4, 'kingsrock', 'kingsrock_modify_move_g4'], [4, 'razorfang', 'kingsrock_modify_move_g4']]) {
	const dex = Dex.mod(`gen${gen}`);
	const names = [...String(dex.items.get(item).onModifyMove).matchAll(/["'](\w+)["']/g)].map(m => m[1]).filter(id => dex.moves.get(id).exists);
	if (names.length < 50) throw new Error(`gen ${gen} ${item}: only ${names.length} moves`);
	out.push(`${fn} gen${gen}:${item} ${[...new Set(names)].sort().join(' ')}\n`);
}
fs.writeFileSync(path.join(__dirname, '../../crates/vgc-engine-event/tests/move-lists.txt'), out.join(''));
console.log(out.map(l => `${l.split(' ')[1]} ${l.trim().split(' ').length - 2}`).join(', '));
process.exit();
