// The generator's own random numbers (sfc32 seeded by SHA-256), so a game depends on nothing but its key.
'use strict';
const { createHash } = require('crypto');

class Rng {
	constructor(key) {
		const h = createHash('sha256').update(key).digest();
		[this.a, this.b, this.c, this.d] = [0, 4, 8, 12].map(i => h.readUInt32LE(i));
		this.hex = h.subarray(16).toString('hex');
	}
	next() {
		const t = (((this.a + this.b) | 0) + this.d) | 0;
		this.d = (this.d + 1) | 0;
		this.a = this.b ^ (this.b >>> 9);
		this.b = (this.c + (this.c << 3)) | 0;
		this.c = (this.c << 21) | (this.c >>> 11);
		this.c = (this.c + t) | 0;
		return (t >>> 0) / 4294967296;
	}
	/** An integer in [0, n). */
	int(n) { return Math.floor(this.next() * n); }
	chance(p) { return this.next() < p; }
	pick(list) { return list[this.int(list.length)]; }
	shuffle(list) {
		const out = [...list];
		for (let i = out.length - 1; i > 0; i--) {
			const j = this.int(i + 1);
			[out[i], out[j]] = [out[j], out[i]];
		}
		return out;
	}
}
module.exports = { Rng };
