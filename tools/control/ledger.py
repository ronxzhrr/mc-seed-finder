"""One writer per run. Durable hit rows precede the batch watermark."""
from contextlib import contextmanager
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import tempfile
import time


def fingerprint(path, poll):
    if not path:
        return None
    file = Path(path)
    if not file.is_file():
        raise ValueError("種子來源必須是普通檔案")
    digest = hashlib.sha256()
    with file.open("rb") as stream:
        for data in iter(lambda: stream.read(1024*1024), b""):
            poll()
            digest.update(data)
    return digest.hexdigest()


def source(c, offset, poll):
    if not c["source"]:
        for i in range(c["start"]+offset, c["end"]):
            yield i, i-c["start"]+1
        return
    with Path(c["source"]).open("rb") as stream:
        stream.seek(offset)
        for line in stream:
            poll()
            if not line.strip():
                continue
            value = json.loads(line)
            seed = value.get("seed") if isinstance(value, dict) else value
            if type(seed) is not int or not -(2**63) <= seed < 2**63:
                raise ValueError(f"需要 64 位元世界種子，檔案位移 {stream.tell()}")
            yield seed, stream.tell()


@contextmanager
def locked(folder):
    with (folder/".lock").open("a+b") as lock:
        if os.name == "posix":
            import fcntl
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            yield
        else:
            import msvcrt
            lock.seek(0)
            msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
            try:
                yield
            finally:
                lock.seek(0)
                msvcrt.locking(lock.fileno(), msvcrt.LK_UNLCK, 1)


class Ledger:
    def __init__(self, c, resume, poll):
        snapshot = dict(profile=c, source_sha256=fingerprint(c["source"], poll))
        if resume:
            self.folder = Path(resume)
            import model
            previous = json.loads((self.folder/"profile.json").read_text(encoding="utf8"))
            model.upgrade(previous["profile"])
            if previous != snapshot:
                raise ValueError("續跑設定或輸入檔已變更，請開新任務")
        else:
            root = Path(c["output"])
            root.mkdir(exist_ok=True, parents=True)
            self.folder = Path(tempfile.mkdtemp(dir=root, prefix=time.strftime("%Y%m%d-%H%M%S-")))
            with (self.folder/"profile.json").open("x", encoding="utf8") as file:
                json.dump(snapshot, file, indent=2, ensure_ascii=False)
        self.path = self.folder/"hits.jsonl"
        self.state = dict(checked=0, offset=0, hits=0, last=None, last_index=0,
                          best=None, length=0)

    @contextmanager
    def open(self):
        with locked(self.folder):
            self.db = sqlite3.connect(self.folder/".checkpoint.sqlite")
            try:
                self.db.execute("CREATE TABLE IF NOT EXISTS state (id INTEGER PRIMARY KEY, data TEXT)")
                self.db.execute("CREATE TABLE IF NOT EXISTS seen (seed INTEGER PRIMARY KEY, stamp REAL)")
                saved = self.db.execute("SELECT data FROM state WHERE id=1").fetchone()
                if saved:
                    self.state = json.loads(saved[0])
                with self.path.open("a+b") as self.stream:
                    self.stream.seek(0, os.SEEK_END)
                    if self.stream.tell() < self.state["length"]:
                        raise ValueError("命中紀錄比檢查點短，請檢查檔案")
                    # A crash after flushing a hit (or mid-write) before committing
                    # its watermark must not duplicate a hit or block resume on a torn tail.
                    pos = self.state["length"]
                    self.stream.seek(pos)
                    while True:
                        line = self.stream.readline()
                        if not line:
                            break
                        if not line.endswith(b"\n"):
                            self.stream.truncate(pos)
                            self.stream.seek(pos)
                            os.fsync(self.stream.fileno())
                            break
                        self.observe(json.loads(line))
                        pos += len(line)
                    self.save()
                    yield self
            finally:
                self.db.close()

    def observe(self, row):
        s = self.state
        if row["checked"] <= s["checked"]:
            raise ValueError("重複或倒序的命中紀錄")
        self.db.execute("INSERT OR REPLACE INTO seen VALUES (?,?)", (row["seed"], row["epoch"]))
        s.update(checked=row["checked"], offset=row["offset"], last=row["epoch"],
                 hits=s["hits"]+1, last_index=row["checked"])
        def rank(item):
            return item["score"], item["tie"] is not None, item["tie"], -item["seed"]
        if not s["best"] or rank(row) > rank(s["best"]):
            s["best"] = row

    def hit(self, result, index, offset):
        s = self.state
        seed = result["seed"]
        previous = self.db.execute("SELECT stamp FROM seen WHERE seed=?", (seed,)).fetchone()
        now = time.time()
        row = dict(result, checked=index, offset=offset, epoch=now,
                   found_at=datetime.fromtimestamp(now, timezone.utc).isoformat(),
                   since_last_hit_s=None if s["last"] is None else max(0, now-s["last"]),
                   since_same_seed_s=None if not previous else max(0, now-previous[0]),
                   checked_since_last=index-s["last_index"])
        self.stream.write((json.dumps(row, separators=(",", ":"), allow_nan=False)+"\n").encode())
        self.stream.flush()
        self.observe(row)
        return row

    def save(self):
        if self.stream.tell() != self.state["length"]:
            os.fsync(self.stream.fileno())
        self.state["length"] = self.stream.tell()
        self.db.execute("INSERT OR REPLACE INTO state VALUES (1,?)", (json.dumps(self.state),))
        self.db.commit()
