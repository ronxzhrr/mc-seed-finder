"""Native GUI smoke test. Run with python3 -I tests/control/gui_smoke.py."""
from pathlib import Path
import json
import sys
import tempfile
import time
import tkinter as tk

sys.path.insert(0, str(Path(__file__).resolve().parents[2]/"tools/control"))
import panel
import model


def pump(root, done, seconds=15):
    start = time.monotonic()
    while time.monotonic()-start < seconds:
        root.update()
        if done():
            return
        time.sleep(.01)
    raise AssertionError("GUI worker timeout")


def smoke():
    root = tk.Tk()
    try:
        app = panel.Panel(root)
        root.update()
        for k, r in model.defaults()["rules"].items():
            app.select(k)
            root.update()
            assert set(app.vars[k]) == set(r)
        with tempfile.TemporaryDirectory() as tmp:
            app.general["output"].set(tmp)
            app.general["end"].set("8")
            app.general["batch"].set("2")
            app.general["benchmark"].set("2")
            app.vars["hut"]["biome"].set(False)
            app.general["mode"].set("target")
            app.general["target"].set("90")
            app.launch("benchmark")
            pump(root, lambda: app.job is None)
            assert app.stats["hut"]["pass_rate"] == 1
            app.launch("run")
            pump(root, lambda: app.job is None)
            assert len((app.folder/"hits.jsonl").read_text().splitlines()) == 1
            app.launch("resume")
            pump(root, lambda: app.job is None)
            assert len((app.folder/"hits.jsonl").read_text().splitlines()) == 2
            app.general["mode"].set("continuous")
            app.launch("run")
            app.toggle_pause()
            pump(root, lambda: app.job is not None and app.job.pause.is_set())
            app.toggle_pause()
            pump(root, lambda: app.job is None)
            assert len(app.history.get_children()) == 8, app.history.get_children()
            assert len((app.folder/"hits.jsonl").read_text().splitlines()) == 8
            assert app.history.get_children() == tuple(map(str,range(8,0,-1)))
            app.general["end"].set("100000")
            app.launch("run")
            app.stop()
            pump(root, lambda: app.job is None)
            assert not app.running
        app.map_seed.insert(0, "0")
        app.show_seed()
        pump(root, lambda: app.map_photo is not None)
        app.map_photo = None
        app.open_map(0, (0, 0), [("hut", 0, 0)])
        pump(root, lambda: app.map_photo is not None)
        labels = [app.map_canvas.itemcget(i, "text") for i in app.map_canvas.find_all()
                  if app.map_canvas.type(i) == "text"]
        assert labels == ["hut"], labels
        app.map_version.delete(0, "end")
        app.map_version.insert(0, "9.9.9")
        app.show_seed()
        pump(root, lambda: "unsupported" in app.map_status.cget("text"))
        assert app.shown is None and app.map_file is None
        print("PASS native Tk: forms, benchmark, target, resume, pause, continuous, stop, seed map")
    finally:
        root.destroy()


if __name__ == "__main__":
    smoke()
