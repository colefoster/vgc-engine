// A final's causes and misses are kept sealed, so that nobody reads them by accident without spending its seeds: the tool
// marks the batch read before it opens them. The key comes from the salt in the ledger; this is a seal, not a secret.
'use strict';
const { createCipheriv, createDecipheriv, createHash, randomBytes } = require('crypto');

const key = salt => createHash('sha256').update(`allgens ${salt}`).digest();

function seal(data, salt) {
	const iv = randomBytes(12);
	const c = createCipheriv('aes-256-gcm', key(salt), iv);
	const body = Buffer.concat([c.update(data), c.final()]);
	return Buffer.concat([iv, c.getAuthTag(), body]);
}
function unseal(data, salt) {
	const d = createDecipheriv('aes-256-gcm', key(salt), data.subarray(0, 12));
	d.setAuthTag(data.subarray(12, 28));
	return Buffer.concat([d.update(data.subarray(28)), d.final()]);
}

module.exports = { seal, unseal };
