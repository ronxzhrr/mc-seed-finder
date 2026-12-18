import sys
from pathlib import Path
import tkinter as tk
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools/control"))
import panel

root=tk.Tk()
try:
    p=panel.Panel(root)
    root.update()
    assert p.tabs.select()==str(p.pages["結構與權重"])
    p.select("witch")
    r=p.vars["witch"]
    assert r["role"].get()=="off"
    p.toggle("witch")
    assert r["role"].get()=="required"
    r["role"].set("preferred")
    r["weight"].set("18.5")
    r["count"].set("2")
    root.update()
    assert float(r["ideal"].get())==882
    p.toggle("witch")
    p.select("trial")
    root.update()
    assert p.controls["min_effective"].instate(["disabled"])
    p.vars["trial"]["interior"].set(True)
    root.update()
    assert p.controls["min_effective"].instate(["!disabled"])
    p.select("witch")
    p.toggle("witch")
    assert r["role"].get()=="preferred" and r["weight"].get()=="18.5"
    p.select("monument")
    p.vars["monument"]["count"].set("3")
    p.toggle("monument")
    root.update()
    assert p.profile()["rules"]["monument"]["count"]==3
    assert p.controls["count"].winfo_ismapped()
    print("PASS native selection, preserved role, dynamic controls and volume")
finally:
    root.destroy()

# Exercise the actual row hit boxes, not only the command callbacks.
root=tk.Tk()
try:
    p=panel.Panel(root)
    for dimensions in ("910x610","1070x760"):
        root.geometry(dimensions)
        root.update()
        tree=p.listing
        key="monument"
        tree.see(key)
        root.update()
        for column,enabled in (("#1",False),("#0",True)):
            x,y,w,h=tree.bbox(key,column)
            tree.event_generate("<Button-1>",x=x+w//2,y=y+h//2)
            tree.event_generate("<ButtonRelease-1>",x=x+w//2,y=y+h//2)
            root.update()
            assert p.active==key and (p.vars[key]["role"].get()!="off")==enabled
        tree.focus_force()
        root.update()
        tree.event_generate("<space>")
        root.update()
        assert p.vars[key]["role"].get()=="off"
        for k in p.vars:
            p.select(k)
            root.update()
            for name,widget in p.controls.items():
                assert widget.winfo_rootx() + widget.winfo_width() <= root.winfo_rootx()+root.winfo_width(), (dimensions,k,name)
        for key,b in p.buttons.items():
            assert b.winfo_ismapped() and b.winfo_width()>12, (dimensions,key)
        print("PASS geometry and keyboard",dimensions)
finally:
    root.destroy()

root=tk.Tk()
try:
    app=panel.Panel(root)
    for key,field,master,on,off,value in [
        ("trial","min_effective","interior",True,False,30),
        ("fortress","biome_clear_radius","biome_name","warped_forest","",80),
        ("disc","min_coverage","coverage_radius","64","0",0.5),
        ("witch","min_volume","exact_volume",True,False,700)]:
        app.select(key)
        app.toggle(key)
        fields=app.vars[key]
        if key=="witch":
            fields["count"].set("2")
        fields[master].set(on)
        fields[field].set(value)
        fields[master].set(off)
        root.update()
        assert app.controls[field].instate(["disabled"])
        assert app.profile()["rules"][key][field]==0
        fields[master].set(on)
        assert app.profile()["rules"][key][field]==value
    print("PASS dependent controls preserve draft values without applying inactive filters")
finally:
    root.destroy()

root=tk.Tk()
try:
    app=panel.Panel(root)
    app.select("witch")
    w=app.vars["witch"]
    # Simulate loading an old count=2 profile (exact_volume=False, ideal=1764.0).
    app.loading=True
    w["count"].set("2")
    w["exact_volume"].set(False)
    w["ideal"].set("1764.0")
    app.loading=False
    root.update()
    w["exact_volume"].set(True)
    root.update()
    assert float(w["ideal"].get())==882.0, w["ideal"].get()
    # Custom lower ideal stays untouched when toggling exact_volume.
    w["ideal"].set("700.0")
    w["exact_volume"].set(False)
    w["exact_volume"].set(True)
    root.update()
    assert float(w["ideal"].get())==700.0, w["ideal"].get()
    print("PASS legacy count=2 profile rescales ideal when enabling exact_volume")
finally:
    root.destroy()

root=tk.Tk()
try:
    app=panel.Panel(root)
    root.update()
    # Default rarity mode gives 4-quad=100k, low=300k, fortress=12.5k Nether.
    assert app.vars["witch"]["extent"].get()=="100000"
    assert app.vars["low"]["extent"].get()=="300000"
    assert app.vars["fortress"]["extent"].get()=="12500"
    # Switching count in rarity mode auto-updates extent.
    app.select("witch")
    app.vars["witch"]["count"].set("2")
    root.update()
    assert app.vars["witch"]["extent"].get()=="2048", app.vars["witch"]["extent"].get()
    app.vars["witch"]["count"].set("4")
    root.update()
    assert app.vars["witch"]["extent"].get()=="100000"
    # Switching tier to expedition updates low->500k and fortress->25k.
    app.general["scope_tier"].set("expedition")
    root.update()
    assert app.vars["low"]["extent"].get()=="500000"
    assert app.vars["fortress"]["extent"].get()=="25000"
    # Per-item custom_scope unlocks and preserves manual extent.
    app.vars["witch"]["custom_scope"].set(True)
    app.vars["witch"]["extent"].set("7777")
    app.general["scope_tier"].set("compact")
    root.update()
    assert app.vars["witch"]["extent"].get()=="7777"
    assert app.vars["low"]["extent"].get()=="100000"
    # Recipe applies roles, counts, and scope cleanly (both Mode B and Mode A).
    app.preset.set("綜合神種（T1 必備）")
    app.apply_preset()
    root.update()
    assert app.vars["trial"]["role"].get()=="required" and app.vars["low"]["role"].get()=="required"
    assert app.vars["fortress"]["role"].get()=="preferred" and app.vars["fortress"]["min_chain"].get()=="4"
    assert "試煉密室 → 低 Y 女巫小屋" in app.exec_order_text.get(), app.exec_order_text.get()
    app.preset.set("全都要神種（全必要）")
    app.apply_preset()
    root.update()
    assert app.exec_order_text.get()=="預估淘汰順序：深海神殿群聚 → 試煉密室 → 女巫小屋群聚 → 地獄堡壘 → 低 Y 女巫小屋", app.exec_order_text.get()
    app.preset.set("開局緊湊 Hub")
    app.apply_preset()
    root.update()
    assert app.general["scope_tier"].get()=="compact"
    assert app.vars["witch"]["count"].get()=="2"
    assert app.vars["witch"]["extent"].get()=="1024"
    # Collapsible advanced section toggles cleanly.
    app.toggle_advanced()
    root.update()
    assert app.show_advanced is True
    app.toggle_advanced()
    root.update()
    assert app.show_advanced is False
    print("PASS smart rarity scope, custom override, recipes and collapsible advanced panel")
finally:
    root.destroy()
