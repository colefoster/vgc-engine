"""Play many battles on every core.

    python examples/parallel_battles.py [BATTLES]

Processes, not threads: `step_move` holds Python's global interpreter lock.
"""

import collections
import multiprocessing
import os
import sys
import time

from random_battle import play_many


def run(battles, workers=None, chunk=50):
    seeds = [range(i, min(i + chunk, battles)) for i in range(0, battles, chunk)]
    total = collections.Counter()
    with multiprocessing.Pool(workers) as pool:
        for part in pool.imap_unordered(play_many, seeds):
            total += part
    return total


if __name__ == "__main__":  # needed: macOS and Windows start workers by importing this file
    battles = int(sys.argv[1]) if len(sys.argv) > 1 else 2000
    start = time.perf_counter()
    total = run(battles)
    seconds = time.perf_counter() - start
    print(f"{battles} battles in {seconds:.1f} s on {os.cpu_count()} cores")
    print({k: total[k] for k in ("p1_win", "p2_win", "tie")}, f"{total['turns'] / battles:.1f} turns each")
