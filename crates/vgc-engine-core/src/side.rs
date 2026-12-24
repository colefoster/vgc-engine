//! One side of the battlefield.

use crate::format::Format;
use crate::pokemon::Pokemon;
use serde::{Deserialize, Serialize};

/// Identifies one of the two sides of the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum SideRef {
    P1 = 0,
    P2 = 1,
}

impl SideRef {
    pub const fn opposing(self) -> SideRef {
        match self {
            SideRef::P1 => SideRef::P2,
            SideRef::P2 => SideRef::P1,
        }
    }
}

/// Team (up to 6) + which slots are currently active + side-wide
/// conditions (Tailwind, screens, etc.).
///
/// `active[i] == 255` means "this active slot is empty" (every active mon
/// fainted with no replacement available — battle ends).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Side {
    pub team: Vec<Pokemon>,
    /// Indices into `team`. Length = `format.active_count()`.
    pub active: [u8; 2],
    pub format: Format,
    pub conditions: SideConditions,
    /// Team indices in PS `side.pokemon` order, which random switch-ins
    /// sample from. Starts in team order; every switch swaps the incoming
    /// and outgoing mons' places (PS sim/battle-actions.ts:131-133), so
    /// `ps_order[slot] == active[slot]`. Not game state: the canonical hash
    /// ignores it.
    #[serde(default = "identity_order")]
    pub ps_order: [u8; 6],
}

fn identity_order() -> [u8; 6] {
    [0, 1, 2, 3, 4, 5]
}

/// Side-wide conditions with their remaining-turn counters.
///
/// Each field is `0` when the condition is not active; otherwise the
/// number of turns remaining (decremented at end of step). Future PRs
/// add reflect/lightscreen/auroraveil/spikes/stickyweb here.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SideConditions {
    /// A Revival Blessing's mon comes back after this residual: the side has it left
    /// (pokemonLeft, sim/battle.ts runAction 'revivalblessing') while `fainted` keeps it
    /// off the field. Off between steps.
    #[serde(skip)]
    pub(crate) revive_waits: bool,
    /// Tailwind: doubles speed of all mons on this side. PS duration 4
    /// (counted at end of step — so Tailwind used on turn N is active
    /// for turns N, N+1, N+2, N+3, gone end of N+3).
    pub tailwind_turns: u8,
    /// Reflect: halves physical damage taken by this side. PS duration 5
    /// (8 with Light Clay — deferred). Same end-of-step tick model as
    /// Tailwind: set to 5 on use; active for N..=N+4; expires end of N+4.
    pub reflect_turns: u8,
    /// Light Screen: halves special damage taken by this side. Same
    /// duration and bypass rules as Reflect (crit, infiltrator).
    pub light_screen_turns: u8,
    /// Aurora Veil: combined Reflect + Light Screen — halves both
    /// physical AND special damage. Requires Snow weather active at
    /// the moment of use; otherwise the move fails. Duration 5
    /// (8 with Light Clay — deferred). Same bypass rules.
    pub aurora_veil_turns: u8,
    /// Safeguard: for 5 turns, this side is protected from non-volatile
    /// status (brn/par/psn/tox/slp/frz) and confusion inflicted by an
    /// opponent. PS data/moves.ts:safeguard / its `condition` (duration
    /// 5) `onSetStatus` + `onTryAddVolatile`: a status whose source is
    /// not the target itself is vetoed (`target !== source`). Self-
    /// inflicted status (Rest, Flame/Toxic Orb) still applies. Synchronize
    /// and contact-ability statuses (Static/Effect Spore/Poison Point) are
    /// blocked. NOT extended by Light Clay (only screens are). Same
    /// end-of-step tick model as Reflect: set to 5 on use; active for
    /// N..=N+4; expires end of N+4. Infiltrator bypass deferred (parity
    /// with the screens, which also defer it).
    pub safeguard_turns: u8,
    /// Mist: for 5 turns, this side is protected from stat-stage
    /// REDUCTIONS caused by an opponent. PS data/moves.ts:mist `condition`
    /// (duration 5) `onTryBoost`: negative boosts from a source other than
    /// the target are deleted (`source && target !== source`). Self-drops
    /// (the holder's own moves) still apply; positive boosts always apply.
    /// Same tick model as Reflect. Infiltrator bypass deferred (parity
    /// with the screens).
    pub mist_turns: u8,
    /// Wide Guard: 1-turn side condition that blocks incoming spread
    /// moves (`target: allAdjacent` / `allAdjacentFoes`). PS
    /// data/moves.ts:wideguard sets `sideCondition: 'wideguard'`
    /// with `duration: 1`; set to true at use, cleared at end of
    /// turn. Stall-counter family.
    pub wide_guard_this_turn: bool,
    /// Quick Guard: 1-turn side condition that blocks incoming
    /// priority moves (priority > 0). PS data/moves.ts:quickguard,
    /// same shape as Wide Guard. Notably Quick Guard does NOT block
    /// Sucker Punch on its own user — gated check happens at
    /// per-target resolution.
    pub quick_guard_this_turn: bool,
    /// Mat Block: 1-turn side condition that blocks incoming DAMAGING
    /// moves aimed at this side. PS data/moves.ts:matblock
    /// `condition.onTryHit` lets self-targeted moves and Protect-
    /// bypassing moves through (it calls `checkMoveBypassesProtect`
    /// with `blockStatus = false`, so status moves pass), i.e. it is a
    /// whole-side Protect for damaging hits. Unlike Protect it does NOT
    /// roll or bump the stall counter; the move's own `onTry` restricts
    /// it to the user's first turn out (`activeMoveActions > 1` fails).
    pub mat_block_this_turn: bool,
    /// Crafty Shield: 1-turn side condition that blocks incoming STATUS
    /// moves aimed at this side. PS data/moves.ts:craftyshield
    /// `condition.onTryHit` returns (does not block) when the move is
    /// `target: 'self'` / `'all'` or `category !== 'Status'`. No
    /// first-turn restriction and no stall counter — `onTry` is just
    /// `!!this.queue.willAct()`.
    pub crafty_shield_this_turn: bool,
    /// Round chain marker — set when any mon on this side resolves a
    /// Round move this turn. PS data/moves.ts:round `onBasePower` reads
    /// `this.queue.willMove(ally) && ally.willMove === round` to detect
    /// allies already-queued-with-round; in our linear resolver we
    /// instead set this flag on the FIRST use of Round and double BP
    /// on every subsequent same-turn Round. PS also reorders subsequent
    /// Rounds to fire immediately after the first — deferred.
    pub round_used_this_turn: bool,
    /// Stealth Rock hazard on this side. PS data/moves.ts:stealthrock
    /// sets a `foeSide` `sideCondition: 'stealthrock'`. Damages each
    /// non-immune switch-in for `maxhp * 2^typeMod / 8`, where typeMod
    /// is the clamped Rock-vs-defender type effectiveness exponent
    /// (-6..6). Cleared by Defog / Rapid Spin / Tidy Up / Court Change
    /// / Mortal Spin in later PRs.
    pub stealth_rock: bool,
    /// Toxic Spikes hazard layer count on this side (0 = none, 1, 2).
    /// PS data/moves.ts:toxicspikes sets a `foeSide` `sideCondition`
    /// whose `effectState.layers` caps at 2. On switch-in a grounded
    /// non-immune mon is poisoned (1 layer) or badly poisoned (2
    /// layers); a grounded Poison-type absorbs and clears every layer;
    /// Steel-types and Heavy-Duty Boots holders are unaffected.
    /// Cleared by Defog / Rapid Spin / Tidy Up / Court Change /
    /// Mortal Spin in later PRs.
    pub toxic_spikes_layers: u8,
    /// Spikes hazard layer count on this side (0 = none, 1, 2, 3).
    /// PS data/moves.ts:spikes sets a `foeSide` `sideCondition` whose
    /// `effectState.layers` caps at 3 (onSideRestart returns false once
    /// 3 layers are down). On switch-in a grounded non-immune mon takes
    /// `damageAmounts[layers] * maxhp / 24` with `damageAmounts =
    /// [0, 3, 4, 6]` → 1/8 (1 layer), 1/6 (2), 1/4 (3). Airborne mons,
    /// Heavy-Duty Boots holders, and Magic Guard holders take nothing.
    /// Cleared by Defog / Rapid Spin / Tidy Up / Court Change /
    /// Mortal Spin in later PRs.
    pub spikes_layers: u8,
    /// Sticky Web hazard on this side (single layer, no stacking).
    /// PS data/moves.ts:stickyweb sets a `foeSide` `sideCondition`.
    /// On switch-in a grounded non-immune mon takes -1 Speed, with the
    /// Sticky Web setter's side (foe.active[0]) as the boost SOURCE — so
    /// Mirror Armor reflects the drop back at the setter, Contrary
    /// inverts it, and Clear Body / White Smoke block it (all handled by
    /// `apply_boosts`). Airborne mons and Heavy-Duty Boots holders are
    /// immune. Cleared by Defog / Rapid Spin / Tidy Up / Court Change /
    /// Mortal Spin in later PRs.
    pub sticky_web: bool,
    /// Order the hazards went up, for sim/battle.ts's effectOrder sort on
    /// switch-in: [Stealth Rock, Spikes, Toxic Spikes, Sticky Web], 0 = absent
    /// or unknown.
    #[serde(default)]
    pub hazard_order: [u8; 4],
    /// The combined Pledges' 4-turn side conditions (data/moves.ts firepledge,
    /// grasspledge, waterpledge `condition`): the sea of fire chips non-Fire types,
    /// the swamp quarters Speed, the rainbow doubles secondary chances.
    #[serde(default)]
    pub fire_pledge_turns: u8,
    #[serde(default)]
    pub grass_pledge_turns: u8,
    #[serde(default)]
    pub water_pledge_turns: u8,
    /// Order the residual side conditions went up: PS's sideConditions key
    /// order, in which fieldEvent collects their handlers (a tie between the
    /// two sides' Light Screens sorts on it). [Reflect, Light Screen,
    /// Safeguard, Mist, Tailwind, Aurora Veil], 0 = never set or unknown.
    #[cfg(feature = "ps-rng")]
    #[serde(default)]
    pub res_order: [u8; 6],
    /// `res_order` for [Water, Fire, Grass Pledge], in the same count.
    #[cfg(feature = "ps-rng")]
    #[serde(default)]
    pub pledge_order: [u8; 3],
    /// True once this side has used Terastallize this battle. Gen-9
    /// rule: at most one mon per side may Terastallize per battle.
    /// PS `side.terastallized` mirror. Not on a `SideConditions` tick.
    pub tera_used: bool,
    /// True once this side has Mega-Evolved a Pokémon this battle. Gen-6/7
    /// rule: at most one Mega Evolution per side per battle. Parallel to
    /// `tera_used`. PS `side.megaEvo` / `pokemon.canMegaEvo` gate. Not on a
    /// `SideConditions` tick.
    pub mega_used: bool,
    /// Faints already undone by Revival Blessing. PS `side.totalFainted`
    /// counts every faint (sim/battle.ts:2554) and a revive never lowers
    /// it, so `total_fainted` adds these back to the currently-fainted count.
    #[serde(default)]
    pub revived_faints: u8,
    /// Team indices (bit per index) whose faint has had PS faintMessages'
    /// `runEvent('Faint')` (Receiver / Power of Alchemy), so a later
    /// switch-in beside the fainted mon doesn't fire it again. A switch-in
    /// clears its own bit.
    #[serde(default)]
    pub faint_handled: u8,
}

impl SideConditions {
    /// The side's onModifySpe conditions, for `order::effective_speed`.
    #[inline(always)]
    pub fn speed_mods(&self) -> crate::order::SideSpeed {
        crate::order::SideSpeed((self.tailwind_turns > 0) as u8 | ((self.grass_pledge_turns > 0) as u8) << 1)
    }

    /// A residual side condition (index as in `res_order`) started: its
    /// handler is collected after the ones already up.
    #[inline]
    pub(crate) fn note_res_cond(&mut self, _cond: usize) {
        #[cfg(feature = "ps-rng")]
        {
            let next = self.res_order.iter().chain(&self.pledge_order).copied().max().unwrap_or(0).saturating_add(1);
            match _cond {
                0..=5 => self.res_order[_cond] = next,
                _ => self.pledge_order[_cond - 6] = next,
            }
        }
    }

    /// A hazard went up: it runs after the ones already down.
    pub(crate) fn note_hazard(&mut self, hazard: usize) {
        if self.hazard_order[hazard] == 0 {
            self.hazard_order[hazard] = self.hazard_order.iter().copied().max().unwrap_or(0) + 1;
        }
    }
}

impl Side {
    pub fn new(team: Vec<Pokemon>, format: Format) -> Self {
        let mut active = [255u8; 2];
        let n = format.active_count();
        for (i, slot) in active.iter_mut().take(n).enumerate() {
            *slot = i as u8;
        }
        Self { team, active, format, conditions: SideConditions::default(), ps_order: identity_order() }
    }

    #[inline(always)]
    pub fn active_mon(&self, slot: usize) -> Option<&Pokemon> {
        let idx = *self.active.get(slot)?;
        self.team.get(idx as usize)
    }

    pub fn active_mon_mut(&mut self, slot: usize) -> Option<&mut Pokemon> {
        let idx = *self.active.get(slot)?;
        self.team.get_mut(idx as usize)
    }

    /// Whether any mon in an active slot, fainted or not, satisfies `f`.
    #[inline(always)]
    pub(crate) fn any_active(&self, f: impl Fn(&Pokemon) -> bool) -> bool {
        self.active.iter().any(|&i| self.team.get(i as usize).is_some_and(&f))
    }

    /// True if every Pokémon on the team has fainted.
    pub fn is_defeated(&self) -> bool {
        // A living active mon is the usual answer, and cheaper to find than
        // a walk over the whole team; the result is the same.
        if self.active.iter().any(|&i| self.team.get(i as usize).is_some_and(|m| m.is_alive())) {
            return false;
        }
        !self.conditions.revive_waits && self.team.iter().all(|m| !m.is_alive())
    }

    /// Cumulative count of this side's Pokémon that have fainted so far
    /// in this battle. Derived from `team` rather than maintained as
    /// a counter — keeps the multiple faint-marking call sites
    /// (move damage, end-of-turn residuals, contact recoil, etc.)
    /// trivially correct. Mirrors PS `side.totalFainted`; consumed by
    /// Last Respects (`BP = 50 + 50 * totalFainted`).
    pub fn total_fainted(&self) -> u8 {
        let now = self.team.iter().filter(|m| m.fainted).count().min(u8::MAX as usize) as u8;
        now.saturating_add(self.conditions.revived_faints)
    }

    /// Record a switch into `slot` in the PS order: the incoming mon takes
    /// the slot's place and the outgoing one takes the incoming mon's.
    pub(crate) fn note_ps_switch(&mut self, slot: usize, team_index: u8) {
        if let Some(i) = self.ps_order.iter().position(|&x| x == team_index) {
            self.ps_order.swap(i, slot);
        }
    }

    /// Team indices a random switch-in (Whirlwind, Dragon Tail, Red Card)
    /// draws from, in PS's order: PS sim/battle.ts:1575 `possibleSwitches`,
    /// the unfainted mons after the active slots in `side.pokemon`.
    pub fn random_switch_candidates(&self) -> impl Iterator<Item = u8> + '_ {
        let n = self.format.active_count();
        let len = self.team.len().min(self.ps_order.len());
        self.ps_order[n.min(len)..len]
            .iter()
            .copied()
            .filter(move |&i| self.team[i as usize].is_alive())
    }

    /// Indices of bench Pokémon that could be switched in.
    pub fn switch_candidates(&self, active_slot: usize) -> impl Iterator<Item = u8> + '_ {
        // Every mon in an active slot is out, this slot's own included.
        let own = self.active[active_slot];
        let other = if self.format.active_count() > 1 { self.active[1 - active_slot] } else { own };
        self.team.iter().zip(0u8..).filter_map(move |(mon, idx)| {
            ((idx != own) & (idx != other) & mon.is_alive()).then_some(idx)
        })
    }
}
