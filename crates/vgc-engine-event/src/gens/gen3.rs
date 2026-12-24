//! `data/mods/gen3/scripts.ts`.
//!
//! Not ported yet: `checkFainted`, `getActionSpeed` (Quick Claw, `Battle::quick_claw_roll`), `modifyDamage`, `useMoveInner`, `tryMoveHit`.
//! Until then gen 3 runs on gen 4's functions, and its games differ where these matter.

use super::Scripts;

pub const SCRIPTS: Scripts = Scripts { ..super::gen4::SCRIPTS };
