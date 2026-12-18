import json
import os
import subprocess
import sys
import time
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

from regions import chunk, scratch, write_regions

TOOL = Path(__file__).resolve().parents[2] / "tools/stagec/server.py"
FAST_SERVER = """import sys
sys.path.insert(0, sys.argv.pop(1))
import server
server.POLL_SECONDS = 0.02
from pathlib import Path
# Short stop grace only for the shutdown test; a busy machine may need more than 0.2 s to stop the fake.
server.STOP_SECONDS = 0.2 if Path("server/ignore-stop").exists() else 5
server.TERMINATE_SECONDS = 0.2
sys.exit(server.main())
"""
FAKE = """import json
import os
import shutil
import signal
import sys
import time
from pathlib import Path

if Path("ignore-stop").exists():
    signal.signal(signal.SIGTERM, lambda *_: Path("terminated").write_text(str(os.getpid())))
Path("args").write_text(json.dumps(sys.argv[1:]))
if not Path("hang").exists():
    print("[Server thread/INFO]: Done (1.0s)!", flush=True)
for line in sys.stdin:
    with open("commands", "a") as log:
        log.write(line)
    if line.strip() == "stop":
        if Path("ignore-stop").exists():
            time.sleep(6)
        break
    if line.strip() == "save-all flush":
        source = Path("full" if Path("saved").exists() else "partial")
        if source.exists():
            shutil.copytree(source, "world/region", dirs_exist_ok=True)
        Path("saved").touch()
        if not Path("stall").exists():
            print("[Server thread/INFO]: Saved the game", flush=True)
"""


class ServerTests(unittest.TestCase):
    def setUp(self):
        tmp = scratch()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()  # macOS temp dirs sit behind the /var -> /private/var link
        self.world = self.root / "server"
        java = self.root / "java"
        java.write_text(f"#!{sys.executable} -I\n" + FAKE)
        java.chmod(0o755)
        (self.root / "fake.jar").touch()
        self.windows = self.root / "windows"
        self.windows.write_text('{"x":-8,"z":-10,"size":256}\n{"x":512,"z":2,"size":4}\n')

    def server(self, *args, code=0, fast=False, timeout=15, env=None):
        script = ["-c", FAST_SERVER, TOOL.parent] if fast else [TOOL]
        proc = subprocess.run(
            [sys.executable, "-I", *script, "--java", "./java", "--jar", "fake.jar",
             "--world", self.world, "--seed", "-123", "--windows", self.windows, *args],
            cwd=self.root, text=True, capture_output=True, timeout=timeout, env=env)
        self.assertEqual(proc.returncode, code, proc.stderr)
        self.assertNotIn("Traceback", proc.stderr)
        if code:
            self.assertIn("server:", proc.stderr)
        return proc

    def test_server_fake(self):
        refusal = self.server(code=2)
        self.assertEqual(refusal.stderr, "server: EULA not accepted (pass --accept-eula)\n")
        self.assertFalse((self.world / "commands").exists())
        self.assertFalse((self.world / "eula.txt").exists())
        props = self.world / "server.properties"
        self.world.mkdir(exist_ok=True)
        props.write_text("level-seed=123\n")
        self.assertIn("seed", self.server("--accept-eula", code=2).stderr)
        self.assertEqual(props.read_text(), "level-seed=123\n")
        self.assertFalse((self.world / "commands").exists())
        props.write_text("level-seed=-123\n")
        expected = {(x, z) for x in range(-1, 16) for z in range(-1, 16)} | {(32, 0)}
        chunks = {pos: (2, chunk()) for pos in expected}
        write_regions(self.world / "full", chunks)
        chunks[32, 0] = (2, chunk(status="minecraft:light"))
        write_regions(self.world / "partial", chunks)
        result = self.server("--accept-eula", "--timeout", "10", fast=True)
        self.assertEqual((self.world / "eula.txt").read_text().strip(), "eula=true")
        self.assertEqual(dict(line.split("=", 1) for line in props.read_text().splitlines()), {
            "level-seed": "-123", "level-type": "minecraft:normal", "generate-structures": "true",
            "online-mode": "false", "server-ip": "127.0.0.1", "server-port": "25599",
            "enable-rcon": "false", "spawn-protection": "0", "max-players": "1",
            "view-distance": "2", "simulation-distance": "2", "sync-chunk-writes": "true",
            "max-tick-time": "-1",
        })
        self.assertEqual(json.loads((self.world / "args").read_text()),
                         ["-Xmx4G", "-jar", str(self.root / "fake.jar"), "--nogui"])
        commands = (self.world / "commands").read_text().splitlines()
        self.assertEqual(commands[:6], [
            "gamerule spawnChunkRadius 0", "gamerule randomTickSpeed 0",
            "gamerule doFireTick false", "gamerule doWeatherCycle false",
            "gamerule doMobSpawning false", "forceload remove all",
        ])
        self.assertEqual(commands[-4:], ["forceload add 512 2 515 5", "save-all flush",
                                         "save-all flush", "stop"])
        self.assertGreater(len(commands[6:-4]), 1)
        covered = set()
        for line in commands[6:-4]:
            self.assertTrue(line.startswith("forceload add "))
            x1, z1, x2, z2 = map(int, line.split()[2:])
            self.assertTrue(-8 <= x1 <= x2 <= 247 and -10 <= z1 <= z2 <= 245)
            part = {(x, z) for x in range(x1 // 16, x2 // 16 + 1)
                    for z in range(z1 // 16, z2 // 16 + 1)}
            self.assertLessEqual(len(part), 256)
            covered.update(part)
        self.assertEqual(covered | {(32, 0)}, expected)
        self.assertEqual(len(result.stdout.splitlines()), 1)
        row = json.loads(result.stdout)
        self.assertGreaterEqual(row.pop("seconds"), 0)
        self.assertEqual(row, {"world": str(self.world / "world"), "chunks": len(expected)})

    def test_torn_read_retried(self):
        self.windows.write_text('{"x":0,"z":0,"size":1}\n')
        write_regions(self.world / "partial", {(0, 0): (3, chunk()[:-1])})
        write_regions(self.world / "full", {(0, 0): (3, chunk())})
        result = self.server("--accept-eula", "--timeout", "2", fast=True)
        self.assertEqual(json.loads(result.stdout)["chunks"], 1)
        self.assertEqual((self.world / "commands").read_text().splitlines()[-3:],
                         ["save-all flush", "save-all flush", "stop"])

    def test_torn_read_after_stop(self):
        self.windows.write_text('{"x":0,"z":0,"size":1}\n')
        write_regions(self.world / "partial", {(0, 0): (3, chunk()[:-1])})
        result = self.server("--accept-eula", "--timeout", "1", code=2, fast=True)
        self.assertIn("truncated data", result.stderr)
        commands = (self.world / "commands").read_text().splitlines()
        self.assertGreater(commands.count("save-all flush"), 1)
        self.assertEqual(commands[-1], "stop")

    def test_shutdown_timeout(self):
        self.windows.write_text('{"x":0,"z":0,"size":1}\n')
        write_regions(self.world / "partial", {(0, 0): (2, chunk())})
        (self.world / "ignore-stop").touch()
        result = self.server("--accept-eula", fast=True, timeout=4, code=3)
        self.assertEqual(result.stderr, "server: timeout during shutdown, 0 chunks not full\n")
        self.assertEqual((self.world / "commands").read_text().splitlines()[-1], "stop")
        pid = int((self.world / "terminated").read_text())
        with self.assertRaises(ProcessLookupError):
            os.kill(pid, 0)  # Existence check only.

    def test_server_timing(self):
        with patch.object(sys, "path", [str(TOOL.parent), *sys.path]):
            import server
        self.assertEqual(server.POLL_SECONDS, 5)
        self.assertEqual(server.STOP_SECONDS, 120)
        self.assertEqual(server.TERMINATE_SECONDS, 10)
        help_text = " ".join(self.server("--help").stdout.split())
        self.assertIn("120 s", help_text)
        self.assertIn("10 s", help_text)
        write_regions(self.world / "full", {(0, 0): (2, chunk())})
        args = SimpleNamespace(world=self.world, java=self.root / "java",
                               jar=self.root / "fake.jar", xmx="4G")
        with patch.object(server, "time", wraps=time) as clock:
            clock.sleep.return_value = None
            server.generate(args, [(0, 0, 1)], {(0, 0)}, time.monotonic() + 15)
            clock.sleep.assert_called_once_with(5)

    def test_existing_world_without_seed(self):
        (self.world / "world").mkdir(parents=True)
        (self.world / "world/level.dat").touch()
        props = self.world / "server.properties"
        for contents in (None, "server-port=25599\n", "level-seed=\n"):
            with self.subTest(contents=contents):
                if contents is not None:
                    props.write_text(contents)
                result = self.server("--accept-eula", "--timeout", "1", code=2)
                self.assertEqual(result.stderr,
                                 "server: world exists without level-seed in server.properties\n")
                self.assertEqual(props.read_text() if props.exists() else None, contents)
                self.assertFalse((self.world / "commands").exists())

    def test_java_on_path(self):
        self.windows.write_text('{"x":0,"z":0,"size":1}\n')
        write_regions(self.world / "partial", {(0, 0): (2, chunk())})
        bin_dir = self.root / "bin"
        bin_dir.mkdir()
        (bin_dir / "fake-java").symlink_to(self.root / "java")
        env = {"PATH": str(bin_dir) + os.pathsep + os.defpath}
        self.server("--accept-eula", "--java", "fake-java", env=env)
        self.assertTrue((self.world / "args").exists())

    def test_java_not_found(self):
        result = self.server("--accept-eula", "--java", "no-such-stagec-java", code=2)
        self.assertEqual(result.stderr, "server: java not found: no-such-stagec-java\n")

    def test_timeout_before_done(self):
        self.world.mkdir()
        (self.world / "hang").touch()
        (self.world / "eula.txt").write_text("# already accepted\neula=true\n")
        result = self.server("--timeout", "1", code=3)
        self.assertEqual(result.stderr, "server: timeout, 290 chunks not full\n")
        self.assertEqual((self.world / "commands").read_text(), "stop\n")

    def test_explicit_eula_flag(self):
        self.server("--accept", "--timeout", "1", code=2)
        self.assertFalse((self.world / "eula.txt").exists())

    def test_timeout_during_save(self):
        self.world.mkdir()
        (self.world / "stall").touch()
        self.windows.write_text('{"x":0,"z":0,"size":32}\n{"x":15,"z":15,"size":2}\n')
        write_regions(self.world / "partial", {(0, 0): (2, chunk()),
                                               (1, 0): (2, chunk(status="minecraft:light"))})
        result = self.server("--accept-eula", "--timeout", "1", code=3)
        self.assertEqual(result.stderr, "server: timeout, 3 chunks not full\n")
        self.assertEqual((self.world / "commands").read_text().splitlines()[-3:],
                         ["forceload add 15 15 16 16", "save-all flush", "stop"])
