// Loaded before the scorer by ported.cjs: in this process, and only here, nobody can Dynamax.
'use strict';
const { Side } = require(require('../allgens/lib/ps.js').DIST + '/side.js');
Side.prototype.canDynamaxNow = () => false;
