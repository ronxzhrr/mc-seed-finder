"""Native GUI smoke test. Run with python3 -I tests/control/gui_smoke.py."""
from pathlib import Path
from types import SimpleNamespace
import json
import subprocess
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
        names = app.shown["names"]
        app.hover_map(SimpleNamespace(x=0, y=0))
        name = names[str(app.shown["ids"][0])]
        assert app.map_status.cget("text").startswith(name + " · "), app.map_status.cget("text")
        assert app.map_legend.winfo_children(), "legend is empty"
        app.map_photo = None
        # Centre on a hut from the map (seed 0, 1.21.4), so a structure is in view.
        app.map_version.delete(0, "end")
        app.map_version.insert(0, "1.21.4")
        calls = []
        real_command = panel.seedmap.command
        panel.seedmap.command = lambda *a, **k: calls.append(k) or real_command(*a, **k)
        app.open_map(0, (-1824, 304), [("hit", -1824, 304)], afk={"hut": (-1824, 304)})
        pump(root, lambda: app.map_photo is not None)
        assert calls[-1]["afk"] == {"hut": (-1824, 304)} and calls[-1]["dimension"] == "overworld", calls[-1]
        # Boxes come from the engine, in the hut's own turn: 7 x 9 or 9 x 7 blocks.
        boxes = app.shown["hut_boxes"]
        assert boxes and all((b[3]-b[0]+1, b[5]-b[2]+1) in ((7, 9), (9, 7)) for b in boxes), boxes
        assert set(calls[-1]["layers"]) == {"hut", "slime", "monument"}, calls[-1]
        # A new render stops the engine run of the view it replaces.
        sleeper = subprocess.Popen([sys.executable, "-I", "-c", "import time; time.sleep(60)"])
        app.map_proc = sleeper
        app.render_map()
        assert sleeper.wait(10) is not None
        pump(root, lambda: app.map_status.cget("text").startswith("種子"))
        labels = [app.map_canvas.itemcget(i, "text") for i in app.map_canvas.find_withtag("structure")
                  if app.map_canvas.type(i) == "text"]
        assert labels == ["hit"], labels
        assert app.shown["huts"], "no hut in view"
        tagged = app.map_canvas.find_withtag("structure")
        assert tagged and {app.map_canvas.itemcget(i, "state") for i in tagged} == {"normal"}
        requests = app.map_request
        app.map_structures.set(False)
        app.apply_structures()
        assert {app.map_canvas.itemcget(i, "state") for i in tagged} == {"hidden"}
        app.map_structures.set(True)
        app.apply_structures()
        assert {app.map_canvas.itemcget(i, "state") for i in tagged} == {"normal"}
        assert app.map_request == requests, "toggle must not re-render"
        c = app.map_canvas
        state = lambda tag: {c.itemcget(i, "state") for i in c.find_withtag(tag)}
        for tag in ("slime", "monument", "hut"):
            assert c.find_withtag(tag) and state(tag) == {"normal"}, tag
        assert [w.cget("text") for w in app.map_layers.winfo_children()] == ["女巫小屋", "史萊姆", "海底神殿"]
        app.layer_vars["slime"].set(False)
        app.apply_layers()
        assert state("slime") == {"hidden"} and state("monument") == {"normal"} and state("hut") == {"normal"}
        assert app.map_request == requests, "layer toggle must not re-render"
        app.layer_vars["slime"].set(True)
        app.apply_layers()
        # The wheel moves one scale step and keeps the block under the cursor, within one pixel.
        at = (100, 80)
        before = panel.seedmap.to_block(*at, app.shown["centre"], app.shown["size"], 16)
        app.zoom_map(-1, at)
        pump(root, lambda: app.shown["scale"] == 8)
        after = panel.seedmap.to_block(*at, app.shown["centre"], app.shown["size"], 8)
        # Pixel-centre blocks (as the hover shows them) differ by at most new_scale//2.
        assert all(abs((a+4)-(b+8)) <= 4 for a, b in zip(after, before)), (before, after)
        app.zoom_map(1)
        pump(root, lambda: app.shown["scale"] == 16)
        app.zoom_map(2)
        pump(root, lambda: app.shown["scale"] == 64)
        assert "放大才看得到史萊姆區塊" in app.map_status.cget("text"), app.map_status.cget("text")
        assert not c.find_withtag("slime") or all(c.type(i) != "image" for i in c.find_withtag("slime"))
        # Far out a hut is a fixed-size icon, not a box.
        items = c.find_withtag("hut")
        assert any("icon" in c.gettags(i) for i in items) and not any(c.type(i) == "rectangle" for i in items)
        app.zoom_map(-2)
        pump(root, lambda: app.shown["scale"] == 16)
        # A list entry recentres: a hut opens at scale 1 with its real box, an AFK point where its circle fits.
        hut = next(i for i, e in enumerate(app.map_entries) if e[0].startswith("小屋 ·"))
        _, x, z, scale, _ = app.map_entries[hut]
        assert scale == 1
        app.jump_entry(hut)
        pump(root, lambda: app.shown["scale"] == 1 and app.shown["centre"] == (x, z))
        items = c.find_withtag("hut")
        assert any(c.type(i) == "rectangle" for i in items) and not any("icon" in c.gettags(i) for i in items)
        afk = next(i for i, e in enumerate(app.map_entries) if e[0].startswith("史萊姆 AFK"))
        _, x, z, scale, layer = app.map_entries[afk]
        assert scale == panel.seedmap.fit_scale(app.shown["size"]) and layer == "slime"
        app.jump_entry(afk)
        pump(root, lambda: app.shown["scale"] == scale and app.shown["centre"] == (x, z))
        # The clicked point is scored as given, not searched again around the new view.
        assert calls[-1]["afk"]["slime"] == (x, z) and app.shown["result"]["slime"]["afk"]["x"] == x
        # Below the last row nothing is under the pointer: no jump.
        assert len(app.map_entries) < 9 and app.list_row_at(app.map_list.winfo_height()-1) == -1
        assert app.list_row_at(2) == 0
        # The pin lasts for that view only: a zoom asks the engine without it.
        app.zoom_map(1)
        pump(root, lambda: app.shown["scale"] == scale*2)
        # The hit's own pin (hut) stays; only the list's (slime) goes.
        assert "slime" not in (calls[-1]["afk"] or {}) and app.map["list_afk"] == {}, calls[-1]
        assert calls[-1]["afk"]["hut"] == (-1824, 304), calls[-1]
        # A drag-pan drops the list pin too.
        afk = next(i for i, e in enumerate(app.map_entries) if e[0].startswith("史萊姆 AFK"))
        app.jump_entry(afk)
        pump(root, lambda: app.shown["centre"] == app.map["centre"] and app.map["list_afk"])
        app.map_drag = (0, 0)
        app.release_map(SimpleNamespace(x=40, y=0))
        pump(root, lambda: app.shown["centre"] == app.map["centre"] and app.map["list_afk"] == {})
        assert "slime" not in (calls[-1]["afk"] or {}), calls[-1]
        app.layer_vars["monument"].set(False)
        app.apply_layers()
        assert not any(e[0].startswith("神殿") for e in app.map_entries)
        app.layer_vars["monument"].set(True)
        app.apply_layers()
        app.map["centre"] = (-500, -700)
        app.map_dim.set("nether")
        app.switch_dimension()
        pump(root, lambda: app.shown["dimension"] == "nether")
        assert calls[-1]["dimension"] == "nether" and calls[-1]["layers"] == ("fortress",), calls[-1]
        # Overworld (-500, -700) is Nether (-63, -88); an AFK point is not carried over.
        assert app.map["centre"] == (-63, -88) and app.map["afk"] is None and not calls[-1]["afk"], calls[-1]
        # Pieces only exist at scale 4, so the switch opens the Nether there.
        assert app.shown["scale"] == 4, app.shown["scale"]
        assert [w.cget("text") for w in app.map_layers.winfo_children()] == [t for _, t in panel.seedmap.FORTRESS_GROUPS]
        groups = {k for k, _ in panel.seedmap.FORTRESS_GROUPS}
        assert all(c.find_withtag("fortress:"+g) for g in groups), "a fortress group has no boxes"
        requests = app.map_request
        app.layer_vars["fortress:corridor"].set(False)
        app.apply_layers()
        assert state("fortress:corridor") == {"hidden"}
        assert all(state("fortress:"+g) == {"normal"} for g in groups-{"corridor"})
        assert app.map_request == requests
        assert any(e[0].startswith("堡壘 ·") and e[3] == 1 for e in app.map_entries), app.map_entries
        app.zoom_map(2)
        pump(root, lambda: app.shown["scale"] == 16)
        assert "放大才看得到地獄堡壘" in app.map_status.cget("text"), app.map_status.cget("text")
        app.map_dim.set("overworld")
        app.switch_dimension()
        pump(root, lambda: app.shown["dimension"] == "overworld")
        assert app.map["centre"] == (-504, -704), app.map["centre"]
        app.map_seed.delete(0, "end")
        app.map_seed.insert(0, "0")
        app.show_seed()
        pump(root, lambda: app.shown and app.shown["afk"] is None and app.shown["centre"] == (0, 0))
        assert calls[-1]["afk"] is None
        iid = app.history.get_children()[0]
        app.history.selection_set(iid)
        app.open_row_map()
        row = app.rows[iid]
        assert panel.seedmap.markers(row), "hit row has no position"
        # A hut-only row has no engine AFK point: nothing is pinned.
        assert not panel.seedmap.afk_points(row) and not calls[-1]["afk"], calls[-1]
        pump(root, lambda: app.shown and app.shown["seed"] == row["seed"])
        # A cluster row pins the hut layer to the engine point (x, z), not to the structure centre.
        app.rows[iid] = dict(row, afks={"witch": [-1824, 60, 304]})
        app.open_row_map()
        assert calls[-1]["afk"] == {"hut": (-1824, 304)}, calls[-1]
        pump(root, lambda: app.shown and app.shown["afk"] == {"hut": (-1824, 304)})
        panel.seedmap.command = real_command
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
