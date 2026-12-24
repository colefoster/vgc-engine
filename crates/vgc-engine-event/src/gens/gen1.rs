//! `data/mods/gen1/scripts.ts`.
//!
//! Not ported yet: `deductPP`, `getStat`, `modifyStat`, `boostBy`, `clearBoosts`, `runMove`, `useMove`, `useMoveInner`,
//! `tryMoveHit`, `moveHit`, `getDamage`, `boost`. Until then gen 1 runs on gen 2's table, and its games differ where these matter.
//! State for them: `Pokemon::modified` (`modifiedStats`), `Side::last_selected_move` and `last_selected_slot`, `Battle::last_damage`.

use super::Scripts;

pub const SCRIPTS: Scripts = Scripts { ..super::gen2::SCRIPTS };
