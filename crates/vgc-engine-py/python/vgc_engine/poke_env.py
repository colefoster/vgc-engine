"""Run poke-env players on vgc-engine, in this process, without a Pokémon Showdown server.

    from poke_env.player import RandomPlayer
    from vgc_engine.poke_env import connect

    p1 = RandomPlayer(battle_format="gen9ou", team=TEAM, start_listening=False)
    p2 = RandomPlayer(battle_format="gen9ou", team=TEAM, start_listening=False)
    connect(p1, p2, seed=7)
    await p1.battle_against(p2, n_battles=100)

A poke-env player talks to a server through its client's websocket. `connect` puts an object in the websocket's place
that answers as Showdown's server does, with `vgc_engine.BattleStream` as the simulator. The guide, with what differs
from a server: docs/poke-env.md. This module doesn't import poke-env.
"""

import asyncio
import itertools
import json
import random
import re
from typing import Any, Optional

from . import BattleStream

__all__ = ["connect"]

# Players find their battles by tag, so no two rooms of a process share a number.
_numbers = itertools.count(1)


def connect(*players: Any, seed: Optional[int] = None) -> None:
    """Connect poke-env players to each other through vgc-engine.

    `players` are poke-env `Player`s or environments (`SinglesEnv`, `DoublesEnv`, `SingleAgentWrapper`), all built with
    `start_listening=False`. They can challenge each other, but nobody connected in another call. `seed` (an int) fixes
    the dice of every battle, in the order the battles start; poke-env's own choices use Python's `random`.
    """
    _Server(seed).connect(players)


def _to_id(name):
    return re.sub(r"[^a-z0-9]", "", name.lower())


class _Socket:
    """Stands where a client's websocket would."""

    def __init__(self, server, client):
        self.server = server
        self.client = client
        self.name = client.username
        self.id = _to_id(client.username)
        self.team = None
        self.tasks = set()

    async def send(self, text):
        """The client says something."""
        self.server.receive(self, text)

    async def close(self):
        self.server.disconnect(self)

    def deliver(self, message):
        """The client hears something. It takes one task per message, as poke-env's own `listen` does."""
        task = self.client.loop.create_task(self.client._handle_message(message))
        self.tasks.add(task)
        task.add_done_callback(self.tasks.discard)


class _Server:
    """The parts of Showdown's server that a poke-env player meets. Runs on the players' event loop."""

    def __init__(self, seed=None):
        self.random = random.Random(seed)
        self.sockets = {}
        self.formats = {}
        self.challenges = {}  # (from, to): (format, team)
        self.searches = {}  # format: (socket, team)
        self.rooms = {}

    def connect(self, players):
        clients = []
        for player in players:
            while not hasattr(player, "ps_client") and not hasattr(player, "agent1") and hasattr(player, "env"):
                player = player.env  # SingleAgentWrapper, Gymnasium's wrappers
            is_env = hasattr(player, "agent1")
            for agent in (player.agent1, player.agent2) if is_env else (player,):
                _check(agent, is_env)
                clients.append(agent.ps_client)
                self.formats[_to_id(agent.username)] = agent.format
        for client in clients:
            if hasattr(client, "_listening_coroutine"):
                raise ValueError(f"{client.username} is connecting to a server: build it with start_listening=False")
            if hasattr(client, "websocket"):
                raise ValueError(f"{client.username} is already connected: connect all players in one call")
            if client.loop is not clients[0].loop:
                raise ValueError("players on different event loops can't be connected; connect each environment by itself")
        sockets = {s.id: s for s in (_Socket(self, client) for client in clients)}
        if len(sockets) < len(clients):
            raise ValueError("two players have the same name")
        self.sockets = sockets
        for socket in sockets.values():
            socket.client.websocket = socket
            socket.client.loop.call_soon_threadsafe(socket.deliver, f"|updateuser| {socket.name}|1|1|{{}}")

    def disconnect(self, socket):
        self.sockets.pop(socket.id, None)
        self.challenges = {k: v for k, v in self.challenges.items() if socket.id not in k}
        self.searches = {k: v for k, v in self.searches.items() if v[0] is not socket}

    def receive(self, socket, text):
        tag, _, message = text.partition("|")
        command, _, rest = message.partition(" ")
        if tag:
            if tag in self.rooms:
                self.rooms[tag].receive(socket, command, rest, message)
        elif command == "/utm":
            socket.team = None if rest == "null" else rest
        elif command == "/challenge":
            name, _, battle_format = rest.partition(",")
            other, battle_format = self.find(name), battle_format.strip()
            if self.formats[other.id] != battle_format:  # poke-env would ignore the challenge, and both would wait
                raise ValueError(f"{other.name} plays {self.formats[other.id]}, not {battle_format}")
            self.challenges[socket.id, other.id] = battle_format, socket.team
            pm = f"|pm| {socket.name}| {other.name}|/challenge {battle_format}|{battle_format}|||"
            socket.deliver(pm)
            other.deliver(pm)
        elif command == "/accept":
            other = self.find(rest)
            if (other.id, socket.id) not in self.challenges:
                raise ValueError(f"{other.name} has not challenged {socket.name}")
            battle_format, team = self.challenges.pop((other.id, socket.id))
            self.start(battle_format, (other, team), (socket, socket.team))
        elif command == "/search":
            waiting = self.searches.pop(rest, None)
            if waiting is None or waiting[0] is socket:
                self.searches[rest] = socket, socket.team
            else:
                self.start(rest, waiting, (socket, socket.team))
        elif command == "/leave":
            if rest in self.rooms:
                self.rooms[rest].leave(socket)
        else:
            socket.client.logger.warning("vgc-engine has no server that answers this: %s", text)

    def find(self, name):
        try:
            return self.sockets[_to_id(name)]
        except KeyError:
            raise ValueError(f"no player named {name.strip()!r} is connected") from None

    def next_seed(self):
        return f"sodium,{self.random.getrandbits(128):032x}"

    def start(self, battle_format, *players):
        for socket, team in players:
            if not team:
                raise ValueError(f"{socket.name} has no team, and vgc-engine doesn't generate any: pass team=...")
        room = _Room(self, f"battle-{battle_format}-{next(_numbers)}", players)
        room.start(battle_format, self.next_seed())
        self.rooms[room.tag] = room


class _Room:
    """One battle, with what Showdown's server/room-battle.ts adds to the simulator's messages."""

    def __init__(self, server, tag, players):
        self.server = server
        self.tag = tag
        self.players = players
        self.sides = {socket.id: f"p{n}" for n, (socket, _) in enumerate(players, 1)}
        self.present = [socket for socket, _ in players]
        self.stream = BattleStream()
        views = self.stream.player_streams()
        self.views = [(players[0][0], views.p1), (players[1][0], views.p2)]
        self.sheets = {}
        self.requests = 0

    def start(self, battle_format, seed):
        # The simulator first: it may refuse a team, and then no battle has begun.
        self.stream.write(">start " + json.dumps({"formatid": battle_format, "seed": seed}))
        for socket, team in self.players:
            avatar = getattr(socket.client, "_avatar", None) or 1
            player = {"name": socket.name, "avatar": str(avatar), "team": team}
            self.stream.write(f">player {self.sides[socket.id]} {json.dumps(player)}")
        first, second = (socket.name for socket, _ in self.players)
        self.tell(f"|init|battle\n|title|{first} vs. {second}\n|j|☆{first}\n|j|☆{second}")
        self.pump()

    def tell(self, text):
        for socket in self.present:
            socket.deliver(f">{self.tag}\n{text}")

    def pump(self):
        """Pass on what the simulator said."""
        for socket, view in self.views:
            for chunk in view.read_all():
                if chunk.startswith("|request|{"):
                    self.requests += 1
                    chunk = f'{chunk[:-1]},"rqid":{self.requests}}}'
                if socket in self.present:
                    socket.deliver(f">{self.tag}\n{chunk}")

    def receive(self, socket, command, rest, message):
        side = self.sides.get(socket.id)
        if side is None:
            return
        if command == "/choose":
            self.stream.write(f">{side} {rest}")
        elif command in ("/team", "/move", "/switch", "/pass", "/undo"):
            self.stream.write(f">{side} {message[1:]}")
        elif command == "/forfeit":
            self.tell(f"|-message|{socket.name} forfeited.")
            self.stream.write(f">forcelose {side}")
        elif command in ("/acceptopenteamsheets", "/rejectopenteamsheets"):
            self.answer_sheets(socket, command == "/acceptopenteamsheets")
        elif command == "/leave":
            self.leave(socket)
        elif not message.startswith("/"):
            self.tell(f"|c|☆{socket.name}|{message}")
        elif command != "/timer":
            socket.client.logger.warning("vgc-engine has no server that answers this: %s", message)
        self.pump()

    def answer_sheets(self, socket, accept):
        if socket.id in self.sheets or (accept and False in self.sheets.values()):
            return
        self.sheets[socket.id] = accept
        self.tell(f"{socket.name} {'has agreed to' if accept else 'rejected'} open team sheets.")
        if len(self.sheets) == 2 and all(self.sheets.values()):
            try:
                self.stream.write(">show-openteamsheets")
            except ValueError:  # older generations have none; the players wait for the sheets or for this line
                self.tell(f"{socket.name} rejected open team sheets.")

    def leave(self, socket):
        if socket in self.present:
            self.present.remove(socket)
            socket.deliver(f">{self.tag}\n|deinit")
        if not self.present:
            self.server.rooms.pop(self.tag, None)


def _check(agent, is_env):
    """Refuse now what would otherwise leave a player waiting."""
    battle_format = agent.format
    if "bo3" in battle_format:
        raise ValueError(f"{battle_format}: best-of-three series need a server; play the single-game format")
    if "random" in battle_format:
        raise ValueError(f"{battle_format}: vgc-engine doesn't generate random teams; pick a format you bring a team to")
    stream = BattleStream()
    stream.write(">start " + json.dumps({"formatid": battle_format}))
    builder = getattr(agent, "_team", None)
    if is_env and builder is None:
        raise ValueError("the environment has no team, and vgc-engine doesn't generate any: pass team=...")
    team = getattr(builder, "packed_team", None)  # a fixed team; other builders may give a new one each time
    if team:
        for side in ("p1", "p2"):
            stream.write(f">player {side} {json.dumps({'name': side, 'team': team})}")
