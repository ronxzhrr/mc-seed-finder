"""Generate scout windows with a local vanilla Java Edition server."""
import argparse
import json
import math
import os
from pathlib import Path
import queue
import re
import shutil
import subprocess
import sys
import threading
import time

# Isolated mode (-I) omits the script's directory from the import path.
sys.path.insert(0, str(Path(__file__).resolve().parent))
import tally

POLL_SECONDS = 5
STOP_SECONDS = 120
TERMINATE_SECONDS = 10


def setting(path, key):
    value = None
    if path.exists():
        for line in path.read_text(encoding="utf-8").splitlines():
            match = re.fullmatch(rf"\s*{key}(?:\s*[:=]\s*|\s+)(.*)", line)
            if match:
                value = match[1].strip()
    return value


def prepare_world(world, seed, accept_eula):
    world.mkdir(parents=True, exist_ok=True)
    eula = world / "eula.txt"
    if not accept_eula and setting(eula, "eula") != "true":
        raise ValueError("EULA not accepted (pass --accept-eula)")
    properties = world / "server.properties"
    previous = setting(properties, "level-seed")
    if not previous and (world / "world" / "level.dat").exists():
        raise ValueError("world exists without level-seed in server.properties")
    if previous is not None and previous != str(seed):
        raise ValueError(f"seed mismatch in {properties}")
    if accept_eula:
        eula.write_text("eula=true\n", encoding="utf-8")
    properties.write_text(f"""level-seed={seed}
level-type=minecraft:normal
generate-structures=true
online-mode=false
server-ip=127.0.0.1
server-port=25599
enable-rcon=false
spawn-protection=0
max-players=1
view-distance=2
simulation-distance=2
sync-chunk-writes=true
max-tick-time=-1
""", encoding="utf-8")


def forceload(x, z, size):
    """Tile oversized boxes at chunk boundaries, retaining the exact edges."""
    xmax, zmax = x + size - 1, z + size - 1
    width = xmax // 16 - x // 16 + 1
    depth = zmax // 16 - z // 16 + 1
    if width * depth <= 256:
        yield f"forceload add {x} {z} {xmax} {zmax}"
        return
    for cz in range(z // 16, zmax // 16 + 1, 16):
        for cx in range(x // 16, xmax // 16 + 1, 16):
            x1, z1 = max(x, cx * 16), max(z, cz * 16)
            x2 = min(xmax, (cx + 16) * 16 - 1)
            z2 = min(zmax, (cz + 16) * 16 - 1)
            yield f"forceload add {x1} {z1} {x2} {z2}"


def read_output(stream, events):
    # Drain logs even during region scans and shutdown, without buffering them.
    try:
        for line in stream:
            if "Done (" in line or "Saved the game" in line:
                events.put(line)
    finally:
        events.put(None)


class DeadlineExpired(Exception):
    pass


def wait_for(events, marker, deadline):
    while True:
        remaining = deadline - time.monotonic()
        if remaining <= 0:
            raise DeadlineExpired
        try:
            line = events.get(timeout=remaining)
        except queue.Empty:
            raise DeadlineExpired from None
        if line is None:
            raise ValueError(f"server exited before {marker}")
        if marker in line:
            return


def refresh(region, pending, deadline=None):
    for pos in pending.copy():
        if deadline is not None and time.monotonic() >= deadline:
            raise DeadlineExpired
        try:
            chunk = tally.read_chunk(region, *pos)
        except ValueError:
            # A live save can be torn. The final read after stop is authoritative.
            if deadline is None:
                raise
            continue
        if chunk is not None and chunk.get("Status") == "minecraft:full":
            pending.remove(pos)


def terminate(process):
    if os.name == "nt":
        # terminate() ends only the direct child: a java.cmd wrapper would leave java.exe running.
        taskkill = Path(os.environ.get("SYSTEMROOT", r"C:\Windows"), "System32", "taskkill.exe")
        try:
            subprocess.run([str(taskkill), "/T", "/F", "/PID", str(process.pid)],
                           stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                           stderr=subprocess.DEVNULL, timeout=5, check=False)
            return
        except (OSError, subprocess.SubprocessError):
            pass
    process.terminate()


def wait_for_shutdown(process):
    # A normal stop may still be writing the world after the generation deadline.
    try:
        process.wait(timeout=STOP_SECONDS)
        return
    except subprocess.TimeoutExpired:
        terminate(process)
    try:
        process.wait(timeout=TERMINATE_SECONDS)
    except subprocess.TimeoutExpired:
        process.kill()  # The Popen context reaps the child.
    raise DeadlineExpired("timeout during shutdown")


def generate(args, windows, pending, deadline):
    command = [str(args.java.resolve()), f"-Xmx{args.xmx}",
               "-jar", str(args.jar.resolve()), "--nogui"]
    popen_kwargs = {}
    if os.name == "posix":
        command = ["nice", "-n", "10", *command]
    else:
        popen_kwargs["creationflags"] = getattr(subprocess, "BELOW_NORMAL_PRIORITY_CLASS", 0)
    region = args.world / "world" / "region"
    with subprocess.Popen(command, cwd=args.world, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, text=True, encoding="utf-8",
                          errors="replace", **popen_kwargs) as process:
        events = queue.Queue()
        reader = threading.Thread(target=read_output, args=(process.stdout, events), daemon=True)
        reader.start()

        def send(command):
            print(command, file=process.stdin, flush=True)

        try:
            wait_for(events, "Done (", deadline)
            send("gamerule spawnChunkRadius 0")
            send("gamerule randomTickSpeed 0")
            send("gamerule doFireTick false")
            send("gamerule doWeatherCycle false")
            send("gamerule doMobSpawning false")
            send("forceload remove all")
            for window in windows:
                for command in forceload(*window):
                    if time.monotonic() >= deadline:
                        raise DeadlineExpired
                    send(command)
            while pending:
                if time.monotonic() >= deadline:
                    raise DeadlineExpired
                send("save-all flush")
                wait_for(events, "Saved the game", deadline)
                refresh(region, pending, deadline)
                if pending:
                    time.sleep(min(POLL_SECONDS, max(0, deadline - time.monotonic())))
        finally:
            if process.poll() is None:
                try:
                    send("stop")
                except OSError:
                    pass
            try:
                wait_for_shutdown(process)
            finally:
                reader.join()
        if process.returncode:
            raise ValueError(f"server exited with code {process.returncode}")


def add_server_options(parser, timeout):
    parser.add_argument("--java", required=True, help="Java executable path or name on PATH")
    parser.add_argument("--jar", type=Path, required=True)
    parser.add_argument("--accept-eula", action="store_true")
    parser.add_argument("--timeout", type=float, default=timeout,
                        help=f"generation limit in seconds (default {timeout}). After stop, wait up to "
                             f"{STOP_SECONDS} s, then terminate and wait {TERMINATE_SECONDS} s "
                             "before killing the server")
    parser.add_argument("--xmx", default="4G")


def validate_seed(seed):
    if type(seed) is not int or not -(1 << 63) <= seed < (1 << 63):
        raise ValueError("seed must be a signed 64-bit integer")


def validate_options(args):
    if not math.isfinite(args.timeout) or not 0 < args.timeout <= threading.TIMEOUT_MAX:
        raise ValueError(f"timeout must be positive and at most {threading.TIMEOUT_MAX}")
    has_sep = any(sep in args.java for sep in (os.sep, os.altsep) if sep)
    java = args.java if has_sep else shutil.which(args.java)
    if java is None:
        raise ValueError(f"java not found: {args.java}")
    args.java = Path(java)


def run(args, windows, started):
    """Generate one seed's windows and return the number of distinct chunks."""
    prepare_world(args.world, args.seed, args.accept_eula)
    pending = {pos for window in windows for pos in tally.chunks(*window)}
    total = len(pending)
    try:
        generate(args, windows, pending, started + args.timeout)
    except DeadlineExpired as error:
        refresh(args.world / "world" / "region", pending)
        reason = str(error) or "timeout"
        raise DeadlineExpired(f"{reason}, {len(pending)} chunks not full") from error
    return total


def main():
    parser = argparse.ArgumentParser(prog="server", description=__doc__, allow_abbrev=False)
    add_server_options(parser, 900)
    parser.add_argument("--world", type=Path, required=True)
    parser.add_argument("--windows", type=Path, required=True, help=tally.WINDOW_HELP)
    parser.add_argument("--seed", type=int, required=True)
    args = parser.parse_args()
    started = time.monotonic()
    try:
        validate_seed(args.seed)
        validate_options(args)
        total = run(args, list(tally.read_windows(args.windows)), started)
        print(json.dumps(dict(world=str(args.world / "world"), chunks=total,
                              seconds=round(time.monotonic() - started, 3))))
    except DeadlineExpired as error:
        print(f"server: {error}", file=sys.stderr)
        return 3
    except (OSError, ValueError, RecursionError) as error:
        print(f"server: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
