"""Type hints for vgc_engine. The reference with examples is docs/python.md; tests/test_stubs.py keeps
these signatures equal to the compiled module's."""

from collections.abc import Callable, Sequence
from typing import Any, Literal, TypedDict, Union, final

from typing_extensions import Buffer, TypeAlias

__version__: str
__commit__: str

# (kind, actor_slot, move_slot_or_team_index, target_side, target_slot); -1 where a field does not apply.
# kind: "move", "tera", "mega", "switch", "pass" or "recharge".
_Choice: TypeAlias = tuple[str, int, int, int, int]
_Joint: TypeAlias = list[_Choice]
_StepResult: TypeAlias = Literal["continue", "p1_win", "p2_win", "tie"]
_Side: TypeAlias = Literal[0, 1, "p1", "p2"]
_SideName: TypeAlias = Literal["p1", "p2"]
_View: TypeAlias = Literal[0, 1, "p1", "p2", "spectator", "omniscient"]
_Json: TypeAlias = Union[str, dict[str, Any]]

class _KoChance(TypedDict):
    kind: Literal["guaranteed", "chance", "none"]
    pct: int | None

class _MultiHit(TypedDict):
    hits: int
    chance: float
    label: str

class _Damage(TypedDict):
    rolls: list[int]
    min: int
    max: int
    defender_max_hp: int
    min_pct: float
    max_pct: float
    ko: _KoChance
    survived_by: Literal["focus_sash", "sturdy"] | None
    multi_hit: _MultiHit

class _DamageWithCrit(_Damage):
    crit: _Damage | None

@final
class Battle:
    """One battle. Build it with a static method; there is no constructor."""

    @staticmethod
    def from_teams(
        p1_team_json: str,
        p2_team_json: str,
        format: str = "doubles",
        seed: int = 0,
        move_pp_json: str | None = None,
        tera_allowed: bool = True,
        decision_phases: bool = False,
        ps_seed: str | None = None,
        champions: bool | None = None,
        protocol: Literal["ps", "compact"] | None = None,
        player_names: tuple[str, str] | None = None,
        ps_session: bool = False,
        ally_targets: bool = False,
    ) -> Battle: ...
    @staticmethod
    def from_position(
        battle_json: _Json,
        ps_seed: str | None = None,
        prefix: dict[str, list[str]] | list[str] | None = None,
        reveals: dict[Any, Any] | None = None,
        switch_in_effects: bool = False,
        protocol: Literal["ps", "compact"] = "ps",
        format: str | None = None,
        player_names: tuple[str, str] | None = None,
        ally_targets: bool = False,
    ) -> Battle: ...
    @staticmethod
    def from_bytes(data: bytes, ally_targets: bool = False) -> Battle: ...
    @staticmethod
    def from_json(data: str, ally_targets: bool = False) -> Battle: ...
    def to_bytes(self) -> bytes: ...
    def to_json(self) -> str: ...
    def clone(self, seed: int | None = None) -> Battle: ...
    def reseed(self, seed: int) -> None: ...
    def __copy__(self) -> Battle: ...
    def __deepcopy__(self, _memo: object = None) -> Battle: ...

    @property
    def turn(self) -> int: ...
    @property
    def format(self) -> Literal["singles", "doubles"]: ...
    @property
    def champions(self) -> bool: ...
    @property
    def seed(self) -> int: ...
    @property
    def ps_seed(self) -> str | None: ...
    @property
    def ended(self) -> bool: ...
    @property
    def ally_targets(self) -> bool: ...
    @ally_targets.setter
    def ally_targets(self, value: bool) -> None: ...

    def legal_choices(self, side: Literal[0, 1], actor_slot: int) -> list[_Choice]: ...
    def mid_turn_picks(self, side: Literal[0, 1], choice: _Choice) -> list[_Choice]: ...
    def needs_replacements(self) -> bool: ...
    def step_move(self, p1_choices: Sequence[_Choice], p2_choices: Sequence[_Choice], strict: bool = False) -> _StepResult: ...
    def step_switch(self, side: Literal[0, 1], actor_slot: int, team_index: int) -> _StepResult: ...
    def step_pass(self) -> _StepResult: ...

    def observe(self, side: _Side | None = None) -> dict[str, Any]: ...
    def active_hp(self, side: Literal[0, 1], slot: int) -> int | None: ...
    def active_species(self, side: Literal[0, 1], slot: int) -> str | None: ...
    def unimplemented_moves(self) -> list[tuple[int, int, str]]: ...

    def request(self, side: _Side) -> str | None: ...
    def choose(self, side: _Side, choice: str) -> str | None: ...
    def player_stream(self, side: _View, since: int = 0) -> list[str]: ...
    def player_chunks(self, side: _View, since: int = 0) -> list[str]: ...
    def protocol_log(self, view: Literal["omniscient", "spectator", "p1", "p2"] = "omniscient") -> list[str] | None: ...
    def force_tie(self) -> None: ...
    def reconstruction_report(self) -> dict[str, Any] | None: ...

@final
class BattleStream:
    """Pokémon Showdown's BattleStream in-process: write `>start`, `>player` and `>p1` lines, read its messages.

    The only class that plays Gens 1 to 8. Those formats, and Champions National Dex, need `protocol="ps"`.
    """

    def __new__(
        cls,
        protocol: Literal["ps", "compact"] = "ps",
        replay: bool = False,
        spectate: bool = False,
        keep_alive: bool = False,
        timestamp: int | None = None,
    ) -> BattleStream: ...
    def write(self, chunk: str) -> None: ...
    def read(self) -> str | None: ...
    def read_all(self) -> list[str]: ...
    @property
    def ended(self) -> bool: ...
    @property
    def input_log(self) -> list[str]: ...
    def player_streams(self) -> PlayerStreams: ...

@final
class PlayerStreams:
    @property
    def omniscient(self) -> PlayerStream: ...
    @property
    def spectator(self) -> PlayerStream: ...
    @property
    def p1(self) -> PlayerStream: ...
    @property
    def p2(self) -> PlayerStream: ...

@final
class PlayerStream:
    @property
    def name(self) -> Literal["omniscient", "spectator", "p1", "p2"]: ...
    def read(self) -> str | None: ...
    def read_all(self) -> list[str]: ...
    def write(self, data: str) -> None: ...

@final
class ValueNet:
    """A state-only value net on the CPU, from a tools/value-net/export.py weight file."""

    def __new__(cls, path: str) -> ValueNet: ...
    @property
    def meta(self) -> str: ...
    @property
    def param_count(self) -> int: ...
    def values(self, battles: Sequence[Battle]) -> list[float]: ...
    def win_prob(self, battles: Sequence[Battle]) -> list[float]: ...

def calc(
    attacker: str,
    defender: str,
    move_: str,
    weather: str | None = None,
    terrain: str | None = None,
    spread: bool = False,
    format: str | None = None,
    switch_in_effects: bool = False,
    doubles: bool = False,
    reflect: bool = False,
    light_screen: bool = False,
    aurora_veil: bool = False,
    helping_hand: bool = False,
    friend_guard: bool = False,
    power_spot: bool = False,
    battery: bool = False,
    steely_spirit: bool = False,
) -> _DamageWithCrit: ...
def joint_actions(battle: Battle, side: _SideName = "p1") -> list[_Joint]: ...
def parse_and_verify(team_text: str, format: str = "regmb") -> list[str]: ...
def unimplemented_moves(format: str = "doubles") -> list[str]: ...
def position_from_board(
    board: _Json,
    sets: _Json | None = None,
    format: str = "gen9championsvgc2026regmc",
    side_of_own: _SideName = "p1",
) -> str: ...
def position_from_replay(
    log: str | list[str] | dict[str, Any],
    turn: int | None = None,
    prior: str | None = None,
    ps_seed: str | None = None,
    viewer: _SideName | None = None,
    stop: Literal["move", "replace"] | None = None,
    sets: dict[str, Any] | None = None,
    request: dict[str, Any] | None = None,
    lookahead: bool = False,
    format: str | None = None,
    protocol: Literal["ps", "compact"] = "ps",
    player_names: tuple[str, str] | None = None,
    prior_sample_seed: int | None = None,
    ally_targets: bool = False,
) -> Battle: ...
def solve_endgame(
    battle: Battle,
    leaf: Callable[[list[dict[str, Any]]], Sequence[float]],
    record_seed: int = 0,
    time_budget_ms: int | None = None,
    replay_budget: int | None = None,
) -> dict[str, Any] | None: ...
def solve_endgame_exact(
    battle: Battle,
    max_depth: int = 16,
    node_budget: int = 1000000,
    exact_hp: bool = False,
    max_actions: int | None = None,
    max_chance_combinations: int | None = None,
    time_budget_ms: int | None = ...,
    replay_budget: int | None = None,
) -> dict[str, Any]: ...
def solve_endgame_anytime(
    battle: Battle,
    time_budget_ms: int = 2000,
    max_depth: int = 16,
    compress: bool = True,
    mass_eps: float = 0.02,
    max_combos: int = 64,
    replay_budget: int | None = None,
    outcome_classes: bool = False,
    chance_samples: int | None = None,
    row_menu: Sequence[Sequence[_Choice]] | None = None,
    col_menu: Sequence[Sequence[_Choice]] | None = None,
    row_support: Sequence[Sequence[_Choice]] | None = None,
    col_support: Sequence[Sequence[_Choice]] | None = None,
    value_net: ValueNet | None = None,
    threads: int = 1,
) -> dict[str, Any]: ...
def solve_endgame_worlds(
    battles: Sequence[Battle],
    weights: Sequence[float] | None = None,
    side: _SideName = "p1",
    time_budget_ms: int = 2000,
    max_depth: int = 16,
    compress: bool = True,
    mass_eps: float = 0.02,
    max_combos: int = 64,
    replay_budget: int | None = None,
    value_net: ValueNet | None = None,
) -> dict[str, Any]: ...
def solve_belief(
    battles: Sequence[Battle],
    weights: Sequence[float] | None = None,
    side: _SideName = "p1",
    time_budget_ms: int = 2000,
    max_depth: int = 1,
    compress: bool = True,
    mass_eps: float = 0.02,
    max_combos: int = 64,
    outcome_classes: bool = False,
    chance_samples: int | None = None,
    replay_budget: int | None = None,
    own_menu: Sequence[Sequence[_Choice]] | None = None,
    opp_menus: Sequence[Sequence[Sequence[_Choice]] | None] | None = None,
    leaf: Callable[[list[dict[str, Any]]], Sequence[float]] | None = None,
    anytime: bool = True,
    value_net: ValueNet | None = None,
    threads: int = 1,
    opp_prior: Sequence[Sequence[tuple[Sequence[_Choice], float]] | None] | None = None,
    opp_prior_weight: float = 0.0,
) -> dict[str, Any]: ...
def solve_safe_ko(
    battle: Battle,
    side: _SideName = "p1",
    time_budget_ms: int = 1500,
    horizon: int = 2,
    threshold: float = 0.9,
    compress: bool = True,
    mass_eps: float = 0.01,
    max_combos: int = 64,
    replay_budget: int | None = None,
) -> dict[str, Any]: ...
def value_net_spec() -> dict[str, Any]: ...
def value_net_encode(battles: Sequence[Battle], cats: Buffer, nums: Buffer) -> None: ...
