//! Opt-in Pokémon Showdown battle-protocol log.
//!
//! The log stores exactly what PS keeps in `battle.log` (sim/battle.ts:3083
//! `addSplit`, :3091 `add`): one string per line, with a private/public pair
//! written as three entries — `|split|pN`, the secret line (exact HP, seen by
//! side N and the omniscient channel), the public line (percentage HP, seen
//! by everyone else; empty = hidden). [`ProtocolLog::view`] renders a channel
//! the way PS `extractChannelMessages` (sim/battle.ts:35) does.
//!
//! Logging is off unless a battle is built with [`ProtocolOptions`]. The
//! battle holds the log behind a [`ProtoSlot`]; every emission site checks
//! [`ProtoSlot::on`] before formatting anything, so the hot loop pays one
//! branch per site and allocates nothing when it is off. Clones of a battle
//! (solver / search) drop the log, and serde skips it, so snapshots are
//! unchanged.

use std::fmt;

/// How lines are rendered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ProtocolMode {
    /// Byte-exact PS protocol lines (the conformance target).
    #[default]
    Ps,
    /// The same events, minus purely cosmetic lines: `|t:|` timestamps,
    /// blank `|` separators, `|j|`, `|gametype|`, `|player|`, `|gen|`,
    /// `|tier|`, `|rule|`, `|uhtml|` / `|uhtmlchange|` and `|-hint|`.
    Compact,
}

impl ProtocolMode {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "ps" => Some(Self::Ps),
            "compact" => Some(Self::Compact),
            _ => None,
        }
    }
}

/// Which channel to render (PS `extractChannelMessages` channel ids).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProtocolView {
    /// Channel -1: every secret line (exact HP for both sides).
    Omniscient,
    /// Channel 0: public lines only.
    Spectator,
    /// Channel 1: p1's secrets, p2's public lines.
    P1,
    /// Channel 2: p2's secrets, p1's public lines.
    P2,
}

impl ProtocolView {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "omniscient" | "-1" | "all" => Some(Self::Omniscient),
            "spectator" | "0" => Some(Self::Spectator),
            "p1" | "1" => Some(Self::P1),
            "p2" | "2" => Some(Self::P2),
            _ => None,
        }
    }
}

/// What a set only changes in how its Pokemon is shown (`pokemon.details`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Look {
    pub shiny: bool,
    /// A cosmetic forme: the species the engine plays it as and the name PS shows (`Flabébé-Orange`).
    pub cosmetic: Option<(u16, String)>,
    /// The moves, by bit, that were Behemoth Blade or Bash in the set itself, not an Iron Head
    /// renamed when the battle starts.
    pub behemoth: u8,
}

/// Construction-time settings for a logged battle.
#[derive(Debug, Clone)]
pub struct ProtocolOptions {
    pub mode: ProtocolMode,
    /// PS `side.name` (`|player|`, `|win|`). PS defaults: "Player 1/2".
    pub player_names: [String; 2],
    /// Per-side nicknames by team index; `None` = PS's default name, the
    /// base species (sim/pokemon.ts:328-332).
    pub nicknames: [Vec<Option<String>>; 2],
    /// Per-side [`Look`]s by team index; a missing one is plain.
    pub looks: [Vec<Look>; 2],
    /// Fixed `|t:|` value; `None` = wall-clock seconds (PS
    /// `Math.floor(Date.now() / 1000)`).
    pub timestamp: Option<u64>,
    /// The PS format id, for the preamble (`|tier|`, `|rule|`, team
    /// preview). `None` falls back to the battle's own format id.
    pub format_id: Option<String>,
}

impl Default for ProtocolOptions {
    fn default() -> Self {
        Self {
            mode: ProtocolMode::Ps,
            player_names: ["Player 1".to_string(), "Player 2".to_string()],
            nicknames: [Vec::new(), Vec::new()],
            looks: [Vec::new(), Vec::new()],
            timestamp: None,
            format_id: None,
        }
    }
}

impl ProtocolOptions {
    pub fn new(mode: ProtocolMode) -> Self {
        Self { mode, ..Self::default() }
    }
}

/// The preamble PS prints for a format: `|tier|` name, `|rule|` lines (in
/// rule-table order), and its team-preview rules.
#[derive(Debug, Clone, Copy)]
pub struct FormatPreamble {
    pub tier: &'static str,
    pub rules: &'static [&'static str],
    /// Team Preview (data/rulesets.ts:633): `|clearpoke|`, `|poke|`,
    /// `|teampreview|`.
    pub team_preview: bool,
    /// Open Team Sheets (data/rulesets.ts:1990-2000): the `otsrequest`
    /// uhtml at preview, cleared at start.
    pub open_team_sheets: bool,
    /// `pickedTeamSize` (`|teampreview|N`); 0 = whole team.
    pub picked_team_size: u8,
    /// A `debug` format reports exact HP to everyone (`reportExactHP =
    /// !!format.debug`, sim/battle.ts:227; sim/pokemon.ts:2064).
    pub exact_hp: bool,
    /// The `|raw|` text that lists custom rules, after the `|rule|` lines (sim/battle.ts:1993).
    pub custom_rules: Option<&'static str>,
}

const CHAMPIONS_RULES: &[&str] = &[
    "Species Clause: Limit one of each Pokemon",
    "Item Clause: Limit 1 of each item",
];

/// PS config/formats.ts entries the engine knows (the named arms, then the
/// generated [`crate::ps_formats`] table). Unknown ids get a generic gen 9
/// custom-game preamble.
pub fn format_preamble(format_id: &str, doubles: bool) -> FormatPreamble {
    let id = format_id.to_ascii_lowercase();
    match id.as_str() {
        "gen9championsvgc2026regmc" | "regmc" => FormatPreamble {
            tier: "[Gen 9 Champions] VGC 2026 Reg M-C",
            rules: CHAMPIONS_RULES,
            team_preview: true,
            open_team_sheets: true,
            picked_team_size: 4,
            exact_hp: false,
            custom_rules: None,
        },
        "gen9championsvgc2026regmb" | "regmb" => FormatPreamble {
            tier: "[Gen 9 Champions] VGC 2026 Reg M-B",
            rules: CHAMPIONS_RULES,
            team_preview: true,
            open_team_sheets: true,
            picked_team_size: 4,
            exact_hp: false,
            custom_rules: None,
        },
        "regmd" => format_preamble("gen9championsvgc2026regmd", doubles),
        // "[Gen 9] (Doubles) Custom Game" (config/formats.ts:149-156,
        // :230-238): Team Preview with no picked size (`|teampreview`), and
        // a `debug` format's exact HP.
        "gen9doublescustomgame" | "gen9customgame" => FormatPreamble {
            tier: if doubles { "[Gen 9] Doubles Custom Game" } else { "[Gen 9] Custom Game" },
            rules: &[],
            team_preview: true,
            open_team_sheets: false,
            picked_team_size: 0,
            exact_hp: true,
            custom_rules: None,
        },
        // Every other gen 9 / Champions format PS knows (ps_formats.json).
        // As written: the custom rules after `@@@` are printed back.
        _ if crate::ps_formats::lookup(format_id).is_some() => {
            let f = crate::ps_formats::lookup(format_id).expect("checked");
            FormatPreamble {
                tier: f.name,
                rules: f.rules,
                team_preview: f.team_preview,
                open_team_sheets: f.open_team_sheets,
                picked_team_size: f.picked_team_size,
                exact_hp: f.debug,
                custom_rules: f.custom_rules,
            }
        }
        _ => FormatPreamble {
            tier: if doubles { "[Gen 9] Doubles Custom Game" } else { "[Gen 9] Custom Game" },
            rules: &[],
            team_preview: false,
            open_team_sheets: false,
            picked_team_size: 0,
            exact_hp: false,
            custom_rules: None,
        },
    }
}

/// The effect behind a boost, which picks its protocol lines (PS
/// `battle.boost`, sim/battle.ts:2048-2081).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum BoostFx {
    /// A move's own boost (`effectType === 'Move'`): a zero change prints.
    #[default]
    Move,
    /// A move secondary / self effect (`isSecondary` / `isSelf`): a zero
    /// change prints nothing.
    MoveSecondary,
    /// A move's `isSelf` boost of its target (Strength Sap): a zero change prints
    /// nothing, and Flower Veil and Mist still show their block.
    MoveSelf,
    /// `[from] item: X`.
    Item(u16),
    /// `-ability|X|boost` first (unless `isSecondary`), then the lines.
    Ability(u16),
    /// The ability already announced itself (`isSecondary`).
    AbilitySecondary(u16),
    /// `isSelf` ability boost (Competitive, Defiant): zero changes print.
    AbilitySelf(u16),
    /// No lines.
    Silent,
}

/// The source effect of a status infliction, which picks its `-status`
/// suffix (data/conditions.ts brn / par / slp ... onStart).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum StatusFx {
    /// A move or a condition: plain (slp prints `[from] move:` for moves).
    #[default]
    Plain,
    /// `[from] move: X` for sleep.
    Move(u16),
    /// `[from] ability: X|[of] <source side, slot>`.
    Ability(u16, u8, u8),
    /// `[from] item: Flame Orb` / `Toxic Orb`.
    Item(u16),
    /// Plain even for sleep: a secondary's onHit trySetStatus, whose
    /// effect is not the move (data/moves.ts direclaw).
    Bare,
}

/// The battle's handle on its log. `Clone` yields an empty slot: solver and
/// search clones never carry (or copy) the log.
#[derive(Default)]
pub struct ProtoSlot(pub(crate) Option<Box<ProtocolLog>>);

impl Clone for ProtoSlot {
    fn clone(&self) -> Self {
        Self(None)
    }
}

impl fmt::Debug for ProtoSlot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            None => f.write_str("ProtoSlot(off)"),
            Some(l) => write!(f, "ProtoSlot({} lines)", l.lines.len()),
        }
    }
}

impl ProtoSlot {
    /// True when the battle is logging and the log is still open (PS stops
    /// adding lines once the battle has ended).
    ///
    /// Without the `protocol` feature this is constant `false` (and
    /// `log` / `log_mut` constant `None`), so every protocol hook compiles
    /// out of the step loop.
    #[inline(always)]
    pub fn on(&self) -> bool {
        #[cfg(not(feature = "protocol"))]
        return false;
        #[cfg(feature = "protocol")]
        match &self.0 {
            Some(l) => !l.ended || l.past_end,
            None => false,
        }
    }
    #[inline]
    pub fn log(&self) -> Option<&ProtocolLog> {
        #[cfg(not(feature = "protocol"))]
        return None;
        #[cfg(feature = "protocol")]
        self.0.as_deref()
    }
    #[inline]
    pub fn log_mut(&mut self) -> Option<&mut ProtocolLog> {
        #[cfg(not(feature = "protocol"))]
        return None;
        #[cfg(feature = "protocol")]
        self.0.as_deref_mut()
    }
    pub(crate) fn add(&mut self, line: String) {
        if let Some(l) = self.0.as_deref_mut() {
            l.push(line);
        }
    }
}

/// The log itself.
#[derive(Debug, Clone)]
pub struct ProtocolLog {
    pub mode: ProtocolMode,
    pub(crate) lines: Vec<String>,
    /// PS `lastMoveLine` (sim/battle.ts:3117): the `|move|` line
    /// `attrLastMove` / `retargetLastMove` edit.
    pub(crate) last_move_line: Option<usize>,
    /// Set by `|win|` / `|tie|`: PS adds nothing after `battle.end`.
    pub(crate) ended: bool,
    /// A handler PS still runs after the win (`add` has no ended check) is
    /// printing: `push` keeps its lines.
    pub(crate) past_end: bool,
    /// `[side][team index]` PS `pokemon.name`.
    pub(crate) names: [Vec<String>; 2],
    /// `[side][team index]` species shown in `details` (PS
    /// `pokemon.details`, changed only by a permanent forme change).
    pub(crate) details_species: [Vec<u16>; 2],
    /// How each set looks, by team index.
    pub(crate) looks: [Vec<Look>; 2],
    pub(crate) player_names: [String; 2],
    pub(crate) timestamp: Option<u64>,
    /// PS `faintQueue`: mons whose HP hit 0, in order, awaiting `|faint|`.
    pub(crate) faint_queue: Vec<(u8, u8)>,
    /// Window key when each `faint_queue` entry was queued: a spread move's
    /// targets faint in target order, not the engine's processing order.
    pub(crate) faint_keys: Vec<u32>,
    /// Bit `side * 8 + team index`: `|faint|` already printed.
    pub(crate) fainted_logged: u16,
    /// Champions HP display (sim/pokemon.ts:2067-2074).
    pub(crate) champions_hp: bool,
    /// Open Team Sheets: clear the `otsrequest` box at start.
    pub(crate) ots: bool,
    /// The next `do_switch`'s line tag and suffix (`drag`, `|[from] U-turn`).
    pub(crate) switch_ctx: Option<(&'static str, String)>,
    /// `[side][slot]` the move each active last printed a `|move|` for.
    pub(crate) last_move: [[u16; 2]; 2],
    /// A defrost move thawed its user: print the cure after `|move|`.
    pub(crate) defrost_pending: bool,
    /// Struggle's `-activate` already printed, ahead of Stance Change's forme change.
    pub(crate) struggle_announced: bool,
    /// The next `apply_boosts` call's effect.
    pub(crate) boost_fx: BoostFx,
    /// The next status infliction's effect.
    pub(crate) status_fx: StatusFx,
    /// The slot whose Aroma Veil came first in the last TryAddVolatile sort; 255 none.
    pub(crate) aroma_first: u8,
    /// The move being executed (PS `activeMove`), `u16::MAX` between actions.
    pub(crate) active_move: u16,
    /// A `|move|` line not yet written: the BeforeMove-style checks the
    /// engine runs after the move's announcement point can still cancel
    /// it (`cant` lines precede `|move|` in PS).
    pub(crate) pending_move: Option<String>,
    /// An open reorder window (a spread move's hit steps).
    pub(crate) window: Option<Box<Window>>,
    /// The crit flag of the hit being resolved (multi-hit re-rolls).
    pub(crate) hit_crit: bool,
    /// `-hitcount` to print after the hit loop: (side, slot, hits).
    pub(crate) hitcount: Option<(u8, u8, u8)>,
    /// An OHKO move's target went down: `-ohko` follows the hit loop's
    /// resolveFaints (and its `|win|`, when the user went down too).
    pub(crate) ohko_pending: bool,
    /// The queued faint whose ability a Neutralizing Gas's End is starting.
    pub(crate) start_at_zero: Option<(u8, u8)>,
    /// A status move's hit loop landed: its closing Update is still to come.
    pub(crate) status_loop: bool,
    /// A future move whose user is down ended the battle: its hit loop's resolveFaints
    /// checked the win ahead of its Update (sim/battle-actions.ts hitStepMoveHitLoop).
    pub(crate) future_win_first: bool,
    /// The last lines end Attract on these mons (`side << 4 | slot`; 255: none), two of them
    /// at one Speed: the Update's shuffle, drawn next, may turn them round.
    pub(crate) attract_tie: Option<[u8; 4]>,
    /// `[side*8 + team index]` bits: a formeRegression applied before the
    /// mon's `|faint|` printed (a residual faint): its `detailschange` is
    /// still owed.
    pub(crate) faint_regressed: u16,
    /// The ability a downed mon had, by seat, when its faint is printed after `forme_regression`
    /// gave it its own back (u16::MAX: its own).
    pub(crate) faint_ability: [u16; 4],
    /// The fallen count, by seat, that the last faint's gas End gave a mon still in the faint
    /// queue (u8::MAX: none).
    pub(crate) faint_fallen: [u8; 4],
    /// The hit loop's end (faintMessages, `-hitcount`) already printed.
    pub(crate) loop_ended: bool,
    /// Lines printed right before a mon's `|faint|` (Destiny Bond).
    pub(crate) faint_prefix: Vec<(u8, u8, String)>,
    /// A faint another's onFaint causes: (holder, the mon it takes down, line).
    pub(crate) faint_chain: Vec<((u8, u8), (u8, u8), String)>,
    /// The mons whose `|faint|` is still to print in the running faintMessages.
    pub(crate) faint_rest: Vec<(u8, u8)>,
    /// Neutralizing Gases whose End printed with the last faint, ahead of the sweep that runs it.
    pub(crate) gas_end_printed: u8,
    /// Team index of the user of the future move landing now.
    pub(crate) future_src: u8,
    /// Magic Room's setter, named again at its end.
    pub(crate) magic_room_source: String,
    /// That source as (side, team index), when this log saw the move.
    pub(crate) magic_room_holder: Option<(u8, u8)>,
    /// The status move being resolved: (user side, user slot, target).
    pub(crate) status_ctx: Option<(u8, u8, Option<(u8, u8)>)>,
    /// Lines written since the current `|move|` was announced.
    pub(crate) since_move: u32,
    /// Scratch HP for a residual handler.
    pub(crate) res_hp_before: u16,
    /// `[side][team index]` the partial-trapping move holding the mon.
    pub(crate) trap_move: [[u16; 6]; 2],
    /// The mon whose move is running (side, slot).
    pub(crate) cur_user: Option<(u8, u8)>,
    /// The side of the last `|faint|` (checkWin's tie rule).
    pub(crate) last_faint: Option<u8>,
    /// Active slots (side*2+slot bits) whose Emergency Exit `-activate`
    /// printed during the current action.
    pub(crate) ee_announced: u8,
    /// The running move's `|move|` target (side, slot).
    pub(crate) move_target: Option<(u8, u8)>,
    /// The last of the move's targets in Showdown's order, once they are known.
    pub(crate) last_target: Option<(u8, u8)>,
    /// The last residual handler ended by duration: fieldEvent `continue`s
    /// past its faintMessages (sim/battle.ts:515-521).
    /// The residual's modelled handler order (protocol_residual.rs).
    pub(crate) res_plan: Option<Box<ResPlan>>,
    /// Faints the residual left for after `|upkeep|`.
    pub(crate) res_hold_faints: bool,
    /// A replaying harness's recorded residual tie shuffles.
    pub(crate) oracle_shuffles: Vec<(u32, u8, u32, u32, u32)>,
    /// The last `|turn|` number printed.
    pub(crate) cur_turn: u32,
    /// The turn a turn-count clause ended the battle on, whose `|turn|` never came; else 0.
    pub(crate) clause_turn: u32,
    /// Zero to Hero's `heroMessageDisplayed` per (side, team index) bit.
    pub(crate) hero_shown: u16,
    /// Wish's wisher (team index) per [side][slot], for `[wisher]`.
    pub(crate) wishers: [[u8; 2]; 2],
    /// While set, lines are held for that (side, slot): a switch-in's
    /// hazard lines wait for its runSwitch (after the batch's `|switch|`s).
    pub(crate) hold_for: Option<(u8, u8)>,
    pub(crate) held: Vec<(u8, u8, WinEntry)>,
    /// Unnerve holders already announced ahead of a switch-in batch.
    pub(crate) pre_announced: u8,
    /// Air Balloons already announced for a switch-in batch, ahead of their
    /// holders' late (`onSwitchInPriority` < 0) abilities.
    pub(crate) balloon_announced: u8,
    /// The fainted mon (side, team index) whose Faint event is running.
    pub(crate) faint_event_of: Option<(u8, u8)>,
    /// PS `side.pokemon` order (position -> team index); switches swap.
    pub(crate) pos: [[u8; 6]; 2],
    /// `pickedTeamSize` (team preview's `maxChosenTeamSize`), 0 = none.
    pub(crate) picked_team_size: u8,
    /// Shared HP lines carry exact HP (a `debug` format).
    pub(crate) exact_hp: bool,
    /// A keyed replay's random target for a `randomNormal` move (Struggle)
    /// chosen without one: the `|move|` line's pick, which the hit uses too.
    pub(crate) random_pick: Option<(crate::side::SideRef, u8)>,
    /// `ps-rng`: runMove's getTarget pick for the action now running (the
    /// `|move|` line's target when getTarget falls to getRandomTarget, e.g.
    /// a spread move's).
    pub(crate) ps_target_pick: Option<(crate::side::SideRef, u8)>,
    /// Points where PS stops for input: `sendUpdates` flushes the log so far
    /// as an `update`, then each side's `|request|` (sim/battle.ts:3267-3274).
    pub(crate) sync: Vec<SyncPoint>,
    /// Raw-line indices where PS's input handling split the preamble into
    /// separate `update`s: after `>start` (`|t:|`, `|gametype|`) and after
    /// `>player p1` (one `sendUpdates` per input line,
    /// sim/battle-stream.ts:58-67).
    pub(crate) cuts: Vec<usize>,
    /// PS `>reseed` sent at a stop the session replays through (team
    /// preview, a mid-turn switch request): `(sync index, rng)`. When the
    /// battle reaches that stop, `p_sync_cold` swaps in the new RNG, so
    /// draws before the stop keep the old stream and draws after it use the
    /// new one, as in PS (sim/battle.ts:371-374 at 4d52ec0f).
    pub(crate) reseeds: Vec<(usize, crate::Rng)>,
}

thread_local! {
    /// Reseeds for the log the next `p_init` on this thread creates: the
    /// PS session rebuilds the battle when team preview ends, and a reseed
    /// sent at preview must reach that rebuilt battle's preview stop.
    static BUILD_RESEEDS: std::cell::RefCell<Vec<(usize, crate::Rng)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Run `f` (a battle build) with `reseeds` handed to the protocol log it
/// creates; reseeds the build never takes are dropped.
pub(crate) fn build_with_reseeds<R>(reseeds: Vec<(usize, crate::Rng)>, f: impl FnOnce() -> R) -> R {
    // Dropped on a panic in `f` too: a caller that catches it (Python does)
    // must not have the next battle on this thread start on these.
    struct Clear;
    impl Drop for Clear {
        fn drop(&mut self) {
            BUILD_RESEEDS.with(|r| r.borrow_mut().clear());
        }
    }
    let _clear = Clear;
    BUILD_RESEEDS.with(|r| *r.borrow_mut() = reseeds);
    f()
}

/// The reseeds [`build_with_reseeds`] set for this build (once).
pub(crate) fn take_build_reseeds() -> Vec<(usize, crate::Rng)> {
    BUILD_RESEEDS.with(|r| std::mem::take(&mut *r.borrow_mut()))
}

/// One input stop: PS's update/request boundary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncPoint {
    /// Raw-line index the update before the requests ends at.
    pub line: usize,
    pub kind: SyncKind,
    /// Each side's request JSON (`|request|` payload), PS-serialized.
    pub requests: [String; 2],
    /// The same requests, structured.
    pub info: Box<[crate::ps_request::SideReq; 2]>,
}

/// Why the battle stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncKind {
    TeamPreview,
    /// The turn's move request.
    Move,
    /// A switch request in the middle of a turn (U-turn, Eject Button,
    /// Revival Blessing, ...): `[side][slot]` switch flags.
    MidTurn([[bool; 2]; 2]),
    /// The end-of-turn switch request (faint replacements, residual
    /// Emergency Exit).
    Replace([[bool; 2]; 2]),
}

/// One chunk of a player stream (PS `getPlayerStreams`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamChunk {
    /// An `update` block, with `|split|` resolved for the channel.
    Update(String),
    /// A `sideupdate` line (`|request|...`, `|error|...`).
    Side(String),
}

impl StreamChunk {
    /// The chunk as PS's player stream delivers it.
    pub fn text(&self) -> &str {
        match self {
            StreamChunk::Update(s) | StreamChunk::Side(s) => s,
        }
    }
}

/// One buffered entry of a reorder window.
#[derive(Debug, Clone)]
pub(crate) enum WinEntry {
    Line(String),
    Split(u8, String, String),
}

/// A drain `-heal` written inside a reorder window. PS heals in step order
/// (a Substitute's hit and its drain run in TryPrimaryHit, ahead of every
/// other target's damage), so when the window reorders the heals each line's
/// HP is recomputed in that order on close.
#[derive(Debug, Clone)]
pub(crate) struct DrainLine {
    pub(crate) key: u32,
    pub(crate) side: u8,
    /// HP the heal adds before the max-HP cap.
    pub(crate) heal: u16,
    /// The user's HP before this heal, in engine order.
    pub(crate) hp_before: u16,
    pub(crate) maxhp: u16,
    pub(crate) status: &'static str,
    pub(crate) champions: bool,
    /// `|-heal|<ident>|` and the `|[from] drain|[of] ...` tail.
    pub(crate) head: String,
    pub(crate) tail: String,
    /// The secret line written in engine order (`None`: full HP, no line).
    pub(crate) written: Option<String>,
    /// Liquid Ooze: `heal` is taken off instead (a `-damage` line).
    pub(crate) ooze: bool,
}

/// A reorder window: the engine resolves a spread move target by target,
/// PS step by step across all targets (sim/battle-actions.ts
/// trySpreadMoveHit / spreadMoveHit). Lines are tagged with the current
/// (hit, step, target rank) key and written in key order on close.
#[derive(Debug, Clone, Default)]
pub(crate) struct Window {
    pub(crate) entries: Vec<(u32, WinEntry)>,
    pub(crate) key: u32,
    /// Bit `rank`: the target reached the damage step (PS `hitTargets`).
    pub(crate) hit_ranks: u8,
    /// `p1a`-style slot of each target rank, for `[spread]`.
    pub(crate) rank_slots: [[u8; 3]; 4],
    pub(crate) n_ranks: u8,
    /// The hit number of the lines that follow (255 = after the loop).
    pub(crate) hit: u8,
    /// The drain heals written in this window, in engine order.
    pub(crate) drains: Vec<DrainLine>,
}

/// A residual handler PS collects (see protocol_residual.rs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResId {
    Weather,
    Terrain,
    /// A pseudo-weather by onFieldResidualSubOrder.
    Pseudo(u8),
    /// (side, onSideResidualSubOrder).
    Side(u8, u8),
    /// (side, slot, order, subOrder).
    Mon(u8, u8, u8, u8),
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ResEntry {
    /// (order, priority, speed, subOrder).
    pub(crate) k: (i64, i64, i64, i64),
    pub(crate) id: ResId,
    /// Runs faintMessages after it: not ended by duration, holder not fainted.
    pub(crate) flushes: bool,
}

/// The residual's handlers in PS's sorted order.
#[derive(Debug, Clone)]
pub(crate) struct ResPlan {
    pub(crate) entries: Vec<ResEntry>,
    /// Rank of each active in the weather's eachEvent('Weather').
    pub(crate) each_rank: [[u8; 2]; 2],
}

/// Step tags for [`Window`] keys, in PS's order.
pub(crate) mod step {
    pub const PRE: u8 = 0;
    pub const INVULN: u8 = 1;
    pub const TRYHIT: u8 = 2;
    pub const TYPE_IMMUNE: u8 = 3;
    pub const TRY_IMMUNE: u8 = 4;
    pub const ACCURACY: u8 = 5;
    pub const BREAK_PROTECT: u8 = 6;
    // TryPrimaryHit: a Substitute takes its hit before getSpreadDamage (data/moves.ts substitute).
    pub const SUB_HIT: u8 = 7;
    pub const CALC: u8 = 8;
    pub const DAMAGE: u8 = 10;
    pub const EFFECTS: u8 = 11;
    pub const SELF_DROP: u8 = 12;
    pub const SECONDARY: u8 = 13;
    pub const DAMAGING_HIT: u8 = 14;
    pub const AFTER_HIT: u8 = 15;
    pub const UPDATE: u8 = 16;
    // After the hit loop (`hit` = 255): faintMessages, `-hitcount`,
    // recoil, the move's AfterMoveSecondary (Eject Button, Red Card).
    pub const LOOP_FAINT: u8 = 20;
    pub const AFTER_FAINT: u8 = 21;
    pub const HITCOUNT: u8 = 22;
    pub const RECOIL: u8 = 23;
    pub const AFTER_SECONDARY: u8 = 24;
    pub const EMERGENCY_EXIT: u8 = 25;
    pub const SELF_BOOST: u8 = 26;
}

impl ProtocolLog {
    pub(crate) fn new(opts: &ProtocolOptions) -> Self {
        Self {
            mode: opts.mode,
            lines: Vec::with_capacity(256),
            last_move_line: None,
            ended: false,
            names: [Vec::new(), Vec::new()],
            details_species: [Vec::new(), Vec::new()],
            looks: [Vec::new(), Vec::new()],
            player_names: opts.player_names.clone(),
            timestamp: opts.timestamp,
            faint_queue: Vec::new(),
            faint_keys: Vec::new(),
            fainted_logged: 0,
            champions_hp: false,
            ots: false,
            switch_ctx: None,
            last_move: [[u16::MAX; 2]; 2],
            defrost_pending: false,
            struggle_announced: false,
            boost_fx: BoostFx::Move,
            status_fx: StatusFx::Plain,
            aroma_first: 255,
            active_move: u16::MAX,
            pending_move: None,
            window: None,
            hit_crit: false,
            hitcount: None,
            ohko_pending: false,
            start_at_zero: None,
            status_loop: false,
            future_win_first: false,
            attract_tie: None,
            faint_regressed: 0,
            faint_ability: [u16::MAX; 4],
            faint_fallen: [u8::MAX; 4],
            loop_ended: false,
            faint_prefix: Vec::new(),
            faint_chain: Vec::new(),
            faint_rest: Vec::new(),
            gas_end_printed: 0,
            future_src: 0,
            magic_room_source: String::new(),
            magic_room_holder: None,
            status_ctx: None,
            since_move: 0,
            res_hp_before: 0,
            trap_move: [[u16::MAX; 6]; 2],
            cur_user: None,
            last_faint: None,
            ee_announced: 0,
            past_end: false,
            move_target: None,
            last_target: None,
            res_plan: None,
            res_hold_faints: false,
            oracle_shuffles: Vec::new(),
            cur_turn: 0,
            clause_turn: 0,
            hero_shown: 0,
            wishers: [[255; 2]; 2],
            hold_for: None,
            held: Vec::new(),
            pre_announced: 0,
            balloon_announced: 0,
            faint_event_of: None,
            pos: [[0, 1, 2, 3, 4, 5]; 2],
            picked_team_size: 0,
            random_pick: None,
            ps_target_pick: None,
            exact_hp: false,
            sync: Vec::new(),
            cuts: Vec::new(),
            reseeds: Vec::new(),
        }
    }

    /// Every input stop so far (see [`SyncPoint`]).
    pub fn sync_points(&self) -> &[SyncPoint] {
        &self.sync
    }

    /// Lines of `self.lines[from..to]` as `channel` sees them
    /// (PS `extractChannelMessages`, sim/battle.ts:35-59).
    fn channel_lines(&self, from: usize, to: usize, channel: i8, out: &mut Vec<String>) {
        let mut i = from;
        while i < to.min(self.lines.len()) {
            let l = &self.lines[i];
            if let Some(p) = l.strip_prefix("|split|p") {
                let player: i8 = p.parse().unwrap_or(0);
                let secret = self.lines.get(i + 1).map(String::as_str).unwrap_or("");
                let shared = self.lines.get(i + 2).map(String::as_str).unwrap_or("");
                let line = if channel == -1 || player == channel { secret } else { shared };
                if !line.is_empty() {
                    out.push(line.to_string());
                }
                i += 3;
                continue;
            }
            if !l.is_empty() {
                out.push(l.clone());
            }
            i += 1;
        }
        if self.mode == ProtocolMode::Compact {
            out.retain(|l| !is_cosmetic(l));
        }
    }

    /// The chunks PS's `getPlayerStreams` delivers on `view`'s stream for
    /// raw lines `[0, upto)` and the stops at or before `upto`: each
    /// `update` (sim/battle-stream.ts:438-442; an empty one too) and, on a
    /// player stream, that side's `|request|` right after the update that
    /// precedes it (sim/battle.ts:3267-3274). `None` renders the whole log,
    /// lines after the last stop included.
    pub fn stream(&self, view: ProtocolView, upto: Option<usize>) -> Vec<StreamChunk> {
        let channel: i8 = match view {
            ProtocolView::Omniscient => -1,
            ProtocolView::Spectator => 0,
            ProtocolView::P1 => 1,
            ProtocolView::P2 => 2,
        };
        let end = upto.unwrap_or(usize::MAX).min(self.lines.len());
        let mut stops: Vec<(usize, Option<&SyncPoint>)> = self.cuts.iter().map(|&c| (c, None)).collect();
        stops.extend(self.sync.iter().map(|s| (s.line, Some(s))));
        stops.sort_by_key(|(l, s)| (*l, s.is_some()));
        let mut out = Vec::new();
        let mut prev = 0usize;
        let update = |from: usize, to: usize, out: &mut Vec<StreamChunk>| {
            let mut v = Vec::new();
            self.channel_lines(from, to, channel, &mut v);
            out.push(StreamChunk::Update(v.join("\n")));
        };
        for (line, sp) in stops {
            if line > end {
                break;
            }
            // sendUpdates returns early when the log did not grow
            // (sim/battle.ts:3268): no update, and no requests either.
            if line <= prev {
                continue;
            }
            update(prev, line, &mut out);
            prev = line;
            if let (Some(sp), 1 | 2) = (sp, channel) {
                out.push(StreamChunk::Side(format!("|request|{}", sp.requests[(channel - 1) as usize])));
            }
        }
        if upto.is_none() && self.lines.len() > prev {
            update(prev, self.lines.len(), &mut out);
        }
        out
    }

    /// The raw line count (the position the next stop would sit at).
    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Record a stop at the current end of the log.
    pub(crate) fn add_sync(&mut self, kind: SyncKind, info: [crate::ps_request::SideReq; 2]) {
        self.flush_pending_move();
        let line = self.lines.len();
        // The request sends what is there: attrLastMove no longer shows
        // (sim/battle.ts makeRequest, sendUpdates).
        self.last_move_line = None;
        let requests = [info[0].to_json(), info[1].to_json()];
        self.sync.push(SyncPoint { line, kind, requests, info: Box::new(info) });
    }

    /// The raw PS `battle.log` (with `|split|` markers), as PS stores it.
    pub fn raw_lines(&self) -> &[String] {
        &self.lines
    }

    pub fn is_ended(&self) -> bool {
        self.ended
    }

    /// The `|t:|` value.
    pub(crate) fn now(&self) -> u64 {
        self.timestamp.unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0)
        })
    }

    pub(crate) fn push(&mut self, line: String) {
        if self.ended && !self.past_end {
            return;
        }
        if let Some(t) = line.strip_prefix("|turn|") {
            self.cur_turn = t.parse().unwrap_or(self.cur_turn);
        }
        if let Some((s, sl)) = self.hold_for {
            self.held.push((s, sl, WinEntry::Line(line)));
            return;
        }
        self.flush_pending_move();
        self.since_move += 1;
        if let Some(w) = self.window.as_deref_mut() {
            w.entries.push((w.key, WinEntry::Line(line)));
            return;
        }
        self.lines.push(line);
    }

    /// A line PS adds after the battle ended (`|win|` printed).
    pub(crate) fn push_past_end(&mut self, line: String) {
        self.lines.push(line);
    }

    /// A line PS prints while choices commit, before the turn's `|` and
    /// `|t:|` (which the engine has already written when it rolls them).
    pub(crate) fn push_before_turn_start(&mut self, line: String) {
        let n = self.lines.len();
        if self.window.is_none() && self.pending_move.is_none() && n >= 2 && self.lines[n - 2] == "|" && self.lines[n - 1].starts_with("|t:|") {
            self.lines.insert(n - 2, line);
        } else {
            self.push(line);
        }
    }

    pub(crate) fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// [`Self::push_before_turn_start`] for the lines written since `from`.
    pub(crate) fn move_before_turn_start(&mut self, from: usize) {
        if self.window.is_none() && self.pending_move.is_none() && from >= 2 && self.lines.len() > from
            && self.lines[from - 2] == "|" && self.lines[from - 1].starts_with("|t:|")
        {
            self.lines[from - 2..].rotate_left(2);
        }
    }

    /// Release the lines held for (side, slot) (or all with `None`).
    pub(crate) fn release_held(&mut self, who: Option<(u8, u8)>) {
        if self.held.is_empty() {
            return;
        }
        let (mine, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut self.held).into_iter().partition(|(s, sl, _)| who.is_none_or(|w| w == (*s, *sl)));
        self.held = keep;
        for (_, _, e) in mine {
            match e {
                WinEntry::Line(l) => self.push(l),
                WinEntry::Split(side, a, b) => self.push_split(side, a, Some(b)),
            }
        }
    }

    /// Remove the last `n` plain lines if each starts with `prefix`
    /// (window-aware); `None` leaves the log unchanged.
    pub(crate) fn pop_tail_lines(&mut self, n: usize, prefix: &str) -> Option<Vec<String>> {
        if let Some(w) = self.window.as_deref_mut() {
            let len = w.entries.len();
            if len < n || !w.entries[len - n..].iter().all(|(_, e)| matches!(e, WinEntry::Line(l) if l.starts_with(prefix))) {
                return None;
            }
            return Some(w.entries.drain(len - n..).map(|(_, e)| match e { WinEntry::Line(l) => l, WinEntry::Split(_, s, _) => s }).collect());
        }
        let len = self.lines.len();
        if self.pending_move.is_some() || len < n || !self.lines[len - n..].iter().all(|l| l.starts_with(prefix)) {
            return None;
        }
        Some(self.lines.drain(len - n..).collect())
    }

    /// PS `addSplit(side, secret, shared)`: `shared = None` hides the line
    /// from everyone but `side` (and the omniscient channel).
    pub(crate) fn push_split(&mut self, side: u8, secret: String, shared: Option<String>) {
        if self.ended && !self.past_end {
            return;
        }
        if let Some((s, sl)) = self.hold_for {
            self.held.push((s, sl, WinEntry::Split(side, secret, shared.unwrap_or_default())));
            return;
        }
        self.flush_pending_move();
        self.since_move += 1;
        if let Some(w) = self.window.as_deref_mut() {
            w.entries.push((w.key, WinEntry::Split(side, secret, shared.unwrap_or_default())));
            return;
        }
        self.lines.push(format!("|split|p{}", side + 1));
        self.lines.push(secret);
        self.lines.push(shared.unwrap_or_default());
    }

    /// A drain `-heal` (`shared` = the public line; both absent for a
    /// full-HP user). Inside a window it is also kept for `window_close`.
    pub(crate) fn push_drain(&mut self, mut d: DrainLine, shared: Option<String>) {
        if self.ended && !self.past_end {
            return;
        }
        let windowed = self.hold_for.is_none() && self.window.is_some();
        if let (Some(secret), Some(shared)) = (d.written.clone(), shared) {
            self.push_split(d.side, secret, Some(shared));
        }
        if windowed {
            if let Some(w) = self.window.as_deref_mut() {
                d.key = w.key;
                w.drains.push(d);
            }
        }
    }

    pub(crate) fn push_move(&mut self, line: String) {
        if self.ended && !self.past_end {
            return;
        }
        self.flush_pending_move();
        self.last_move_line = Some(self.lines.len());
        self.lines.push(line);
    }

    /// Write a pending `|move|` line (see `pending_move`).
    pub(crate) fn flush_pending_move(&mut self) {
        if let Some(l) = self.pending_move.take() {
            self.last_move_line = Some(self.lines.len());
            self.lines.push(l);
        }
    }

    /// Open a reorder window (see [`Window`]).
    pub(crate) fn window_open(&mut self) {
        self.flush_pending_move();
        if self.window.is_none() {
            self.window = Some(Box::default());
        }
    }

    /// Close the window: its lines, stably sorted by key, join the log.
    pub(crate) fn window_close(&mut self) {
        let Some(mut w) = self.window.take() else { return };
        // Drain heals the sort moves past each other (a Substitute target
        // listed after a real hit): each line shows the user's HP after the
        // heals PS ran before it (sim/battle.ts heal caps at max HP and
        // prints nothing for a full-HP user).
        if w.drains.windows(2).any(|p| p[1].key < p[0].key) {
            let mut drains = std::mem::take(&mut w.drains);
            let mut hp = drains[0].hp_before;
            drains.sort_by_key(|d| d.key);
            let mut gone = Vec::new();
            for d in drains {
                let at = d.written.as_ref().and_then(|s| {
                    w.entries.iter().position(|(k, e)| *k == d.key && matches!(e, WinEntry::Split(_, a, _) if a == s))
                });
                let new = if d.ooze { hp.saturating_sub(d.heal) } else { (hp as u32 + d.heal as u32).min(d.maxhp as u32) as u16 };
                if new > hp || (d.ooze && at.is_some()) {
                    let (secret, shared) = health(new, d.maxhp, d.status, d.champions);
                    let shared = if self.exact_hp { secret.clone() } else { shared };
                    let e = WinEntry::Split(d.side, format!("{}{secret}{}", d.head, d.tail), format!("{}{shared}{}", d.head, d.tail));
                    match at {
                        Some(i) => w.entries[i].1 = e,
                        None => w.entries.push((d.key, e)),
                    }
                } else if let Some(i) = at {
                    gone.push(i);
                }
                hp = new;
            }
            gone.sort_unstable();
            for i in gone.into_iter().rev() {
                w.entries.remove(i);
            }
        }
        w.entries.sort_by_key(|(k, _)| *k);
        for (_, e) in w.entries {
            match e {
                WinEntry::Line(l) => self.lines.push(l),
                WinEntry::Split(side, a, b) => {
                    self.lines.push(format!("|split|p{}", side + 1));
                    self.lines.push(a);
                    self.lines.push(b);
                }
            }
        }
    }

    /// PS `attrLastMove` (sim/battle.ts:3122-3140).
    pub(crate) fn attr_last_move(&mut self, attr: &str) {
        self.flush_pending_move();
        let Some(i) = self.last_move_line else { return };
        if self.ended || i >= self.lines.len() {
            return;
        }
        if self.lines[i].starts_with("|-anim|") {
            if attr.split('|').any(|a| a == "[still]") {
                self.lines.remove(i);
                self.last_move_line = None;
                return;
            }
        } else if attr.split('|').any(|a| a == "[still]") {
            // "If no animation plays, the target should never be known".
            let mut parts: Vec<&str> = self.lines[i].split('|').collect();
            if parts.len() > 4 {
                parts[4] = "";
            }
            self.lines[i] = parts.join("|");
        }
        self.lines[i].push('|');
        self.lines[i].push_str(attr);
    }

    /// PS `retargetLastMove` (sim/battle.ts:3142-3147).
    pub(crate) fn retarget_last_move(&mut self, target: &str) {
        self.flush_pending_move();
        let Some(i) = self.last_move_line else { return };
        if self.ended || i >= self.lines.len() {
            return;
        }
        let mut parts: Vec<String> = self.lines[i].split('|').map(str::to_string).collect();
        if parts.len() > 4 {
            parts[4] = target.to_string();
        }
        self.lines[i] = parts.join("|");
    }

    /// Render one channel, PS `extractChannelMessages` (sim/battle.ts:35-59).
    /// `Compact` mode drops the cosmetic lines here.
    pub fn view(&self, view: ProtocolView) -> Vec<String> {
        let channel: i8 = match view {
            ProtocolView::Omniscient => -1,
            ProtocolView::Spectator => 0,
            ProtocolView::P1 => 1,
            ProtocolView::P2 => 2,
        };
        let mut out = Vec::with_capacity(self.lines.len());
        let mut i = 0;
        while i < self.lines.len() {
            let l = &self.lines[i];
            if let Some(p) = l.strip_prefix("|split|p") {
                let player: i8 = p.parse().unwrap_or(0);
                let secret = self.lines.get(i + 1).map(String::as_str).unwrap_or("");
                let shared = self.lines.get(i + 2).map(String::as_str).unwrap_or("");
                let line = if channel == -1 || player == channel { secret } else { shared };
                if !line.is_empty() {
                    out.push(line.to_string());
                }
                i += 3;
                continue;
            }
            // `.+` in PS's split regex: empty entries never make a line.
            if !l.is_empty() {
                out.push(l.clone());
            }
            i += 1;
        }
        if self.mode == ProtocolMode::Compact {
            out.retain(|l| !is_cosmetic(l));
        }
        out
    }
}

/// Lines `Compact` mode drops: no game information.
pub fn is_cosmetic(line: &str) -> bool {
    if line == "|" {
        return true;
    }
    let tag = line.split('|').nth(1).unwrap_or("");
    matches!(
        tag,
        "t:" | "j" | "J" | "gametype" | "player" | "gen" | "tier" | "rule" | "uhtml" | "uhtmlchange" | "-hint" | "rated"
    )
}

/// PS `Pokemon.getHealth` (sim/pokemon.ts:2060-2104), split into the
/// secret (exact) and shared (percentage) strings.
pub(crate) fn health(hp: u16, maxhp: u16, status: &str, champions: bool) -> (String, String) {
    if hp == 0 {
        return ("0 fnt".to_string(), "0 fnt".to_string());
    }
    let mut secret = format!("{hp}/{maxhp}");
    let (hp32, max32) = (hp as u32, maxhp.max(1) as u32);
    let mut shared = if champions {
        // Champions: floor, at least 1; 20 / 50 carry the colour band.
        let pct = (100 * hp32 / max32).max(1);
        let mut s = format!("{pct}/100");
        if pct == 20 {
            s.push(if hp32 * 5 > max32 { 'y' } else { 'r' });
        } else if pct == 50 {
            s.push(if hp32 * 2 > max32 { 'g' } else { 'y' });
        }
        s
    } else {
        // Gen 7+: ceil, 99 for a scratched full bar.
        let mut pct = (100 * hp32).div_ceil(max32);
        if pct == 100 && hp32 < max32 {
            pct = 99;
        }
        format!("{pct}/100")
    };
    if !status.is_empty() {
        secret.push(' ');
        secret.push_str(status);
        shared.push(' ');
        shared.push_str(status);
    }
    (secret, shared)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn champions_health_floors_with_colour_bands() {
        assert_eq!(health(141, 191, "", true).1, "73/100");
        assert_eq!(health(1, 300, "", true).1, "1/100");
        // 20%: yellow above a fifth, red at or below.
        assert_eq!(health(41, 200, "", true).1, "20/100y");
        assert_eq!(health(40, 200, "", true).1, "20/100r");
        assert_eq!(health(101, 200, "par", true), ("101/200 par".into(), "50/100g par".into()));
        assert_eq!(health(0, 200, "", true).0, "0 fnt");
    }

    #[test]
    fn standard_health_ceils_and_never_shows_full_when_scratched() {
        assert_eq!(health(141, 191, "", false).1, "74/100");
        assert_eq!(health(399, 400, "", false).1, "99/100");
    }

    #[test]
    fn views_follow_extract_channel_messages() {
        let mut l = ProtocolLog::new(&ProtocolOptions::default());
        l.push("|turn|1".into());
        l.push_split(0, "|-damage|p1a: A|50/100".into(), Some("|-damage|p1a: A|50/100".into()));
        l.push_split(1, "|-heal|p2a: B|9/10".into(), None);
        l.push(String::new());
        assert_eq!(l.view(ProtocolView::Spectator), vec!["|turn|1", "|-damage|p1a: A|50/100"]);
        assert_eq!(l.view(ProtocolView::P2), vec!["|turn|1", "|-damage|p1a: A|50/100", "|-heal|p2a: B|9/10"]);
        assert_eq!(l.view(ProtocolView::Omniscient).len(), 3);
    }

    #[test]
    fn attr_last_move_still_blanks_the_target() {
        let mut l = ProtocolLog::new(&ProtocolOptions::default());
        l.push_move("|move|p1b: Gallade|Protect|p1b: Gallade".into());
        l.attr_last_move("[still]");
        assert_eq!(l.lines[0], "|move|p1b: Gallade|Protect||[still]");
    }
}

#[cfg(test)]
mod build_reseed_tests {
    use super::*;

    #[test]
    fn a_build_that_panics_leaves_no_reseeds_behind() {
        let r = std::panic::catch_unwind(|| {
            build_with_reseeds(vec![(0, crate::Rng::new(5))], || panic!("a build that fails"));
        });
        assert!(r.is_err());
        assert!(take_build_reseeds().is_empty(), "the next build on this thread would start on the old reseed");
    }
}
