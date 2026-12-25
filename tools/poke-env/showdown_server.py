"""Start and stop a local Pokémon Showdown server for the scripts beside this file and benchmarks/poke_env_speed.py."""

import contextlib
import os
import socket
import subprocess
import tempfile
import time
from pathlib import Path


@contextlib.contextmanager
def showdown_server(checkout):
    """Yield the websocket address of a server run from a built checkout, as poke-env's guide starts one."""
    checkout = Path(checkout).resolve()
    if not (checkout / "dist" / "server").is_dir():
        raise SystemExit(f"{checkout} is not a built Showdown checkout: run `npm install` and `node build` in it")
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        port = s.getsockname()[1]
    with tempfile.TemporaryFile("w+") as log:
        server = subprocess.Popen(["node", str(checkout / "pokemon-showdown"), "start", str(port), "--no-security", "--skip-build"],
                                  stdout=log, stderr=log, cwd=checkout, start_new_session=os.name != "nt")
        try:
            for _ in range(300):
                with contextlib.suppress(OSError), socket.create_connection(("127.0.0.1", port), 1):
                    break
                if server.poll() is not None:
                    log.seek(0)
                    raise SystemExit("Showdown did not start:\n" + log.read())
                time.sleep(0.1)
            else:
                raise SystemExit("Showdown did not start in 30 seconds")
            time.sleep(2)  # its simulator processes
            yield f"ws://127.0.0.1:{port}/showdown/websocket"
        finally:
            server.terminate()
            server.wait(20)
