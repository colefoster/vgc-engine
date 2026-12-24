//! `data/mods/gen2/scripts.ts`.
//!
//! Not ported yet: `getStat`, `boostBy`, `runMove`, `tryMoveHit`, `moveHit`, `getDamage`.
//! Until then gen 2 runs on gen 3's table, and its games differ where these matter.

use super::Scripts;

pub const SCRIPTS: Scripts = Scripts { ..super::gen3::SCRIPTS };
