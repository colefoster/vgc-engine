"""A fast Pokémon battle simulator for bots, search and reinforcement learning. Guide: docs/python.md."""

from . import vgc_engine as _compiled
from .vgc_engine import *  # noqa: F403

__all__ = _compiled.__all__
