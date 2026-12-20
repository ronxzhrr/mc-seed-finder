"""Native dashboard. Launch with python3 -I tools/control/panel.py."""
from pathlib import Path
import json
import queue
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import tkinter as tk
from tkinter import ttk, filedialog, messagebox

sys.path.insert(0, str(Path(__file__).resolve().parent))
import model
import runner
import seedmap

FORTRESS_COLOURS = dict(crossroads="#ff3b30",bridge="#ffd60a",spawner="#bf5af2",wart="#30d158",corridor="#0a84ff")
# Corner offsets in pixels of the icon drawn for a structure too small to show its box: house, diamond, square.
ICONS = dict(hut=((0,-6),(6,0),(6,6),(-6,6),(-6,0)),monument=((0,-7),(7,0),(0,7),(-7,0)),
             fortress=((-6,-6),(6,-6),(6,6),(-6,6)))
MAP_LAYERS = dict(overworld=("hut","slime","monument"),nether=("fortress",))
FONT = "PingFang TC" if sys.platform == "darwin" else "Segoe UI" if sys.platform=="win32" else "sans-serif"
LABELS = dict(version="Java 版本", start="起始 seed（含）", end="結束 seed（不含）",
              source="種子檔（留白走區間）", output="輸出資料夾", threads="CPU 執行緒 · 0 自動",
              batch="每批種子數", benchmark="每項測試樣本數", timeout="每批每項逾時（秒）",
              budget="本次時間上限（秒）", minimum="最低記錄分", target="達標停止分數",
              primary="同分優先項目", strategy="詳細分析策略", top="快速模式每批上限",
              worlds="Stage C 世界根目錄", generate="使用已同意 EULA 的本機伺服器產生世界",
              jar="本機 Server JAR", java="Java 執行檔", xmx="JVM 最大記憶體",
              detail_timeout="單次內部分析（秒）", role="用途", weight="相對權重",
              floor="單項最低分", zero="0 分基準", ideal="100 分基準", distance="距離尺度 · 0 關閉",
              origin_x="中心 X", origin_z="中心 Z", extent="X 半寬", extent_z="Z 半寬 · 0 同 X",
              biome="驗證生態域", radius="搜尋半徑", max_avg_y="最高平均 Y",
              count="結構數量（2–4）", min_volume="最低生成體積", exact_volume="精確計算 2、3 連生成體積", tier="最低等級",
              interior="驗證內部結構", min_effective="最低有效試煉塔", include_chamber_8="計入 chamber_8",
              include_encounter_4="計入 encounter_4", min_crossroads="最低十字路口數",
              min_chain="最短路口連鎖", biome_name="綁定生態域", biome_clear_radius="純淨半徑",
              min_chunks="最少區塊數", min_geodes="最少晶洞數", dimension="維度",
              biomes="生態域（逗號分隔）", y="取樣高度 Y", scale="取樣尺度", min_radius="最低純淨半徑",
              cap="半徑上限", coverage_radius="覆蓋半徑 · 0 不檢查", min_coverage="最低覆蓋率 0–1",
              exclude="排除生態域", radius_zero="0 分半徑", radius_ideal="100 分半徑")
LABELS.update({label:label+" 最低分" for _,label in model.GRADES[:-1]})
LABELS["min_fortresses"] = "最少連接堡壘數"
LABELS.update(scope_mode="範圍策略", scope_tier="尺度檔位", scope_x="全域中心 X",
              scope_z="全域中心 Z", scope_radius="統一半徑",
              custom_scope="自訂此項範圍（覆寫全域）")
OPTIONS = dict(role=model.ROLES, primary=model.NAMES, strategy={"exact":"精確 · 全部候選","fast":"快速 · 每批前 K"},
               scope_mode=model.SCOPE_MODES, scope_tier=model.SCOPE_TIERS,
               count={"2":"2","3":"3","4":"4"}, tier={"2":"L2","3":"L3"},
               dimension={"overworld":"主世界","nether":"地獄"},
               biome_name={v:v or "不限制" for v in ("","soul_sand_valley","warped_forest",
                                                   "crimson_forest","nether_wastes","basalt_deltas")})


def style(root):
    s = ttk.Style(root)
    if "vista" in s.theme_names():
        s.theme_use("vista")
    elif "aqua" in s.theme_names():
        s.theme_use("aqua")
    else:
        s.theme_use("clam")
    s.configure("Treeview", rowheight=29)
    s.configure("Title.TLabel", font=(FONT,14,"bold"))
    s.configure("Note.TLabel", font=(FONT,11 if sys.platform=="darwin" else 9))
    s.configure("Go.TButton", padding=(8,4))


def checkbox(root, checked):
    image = tk.PhotoImage(master=root, width=16, height=16)
    image.put("#0067c0" if checked else "#808080",to=(1,1,15,15))
    if not checked:
        image.put("white",to=(2,2,14,14))
    else:
        for x,y in enumerate([7,8,9,10,9,8,7,6,5,4],3):
            image.put("white", to=(x,y,x+1,y+2))
    return image


def table(parent, titles):
    tree = ttk.Treeview(parent, columns=list(range(len(titles))), show="headings", selectmode="browse")
    for i,(title,size) in enumerate(titles):
        tree.heading(i, text=title)
        tree.column(i, width=size, anchor="w", minwidth=45)
    return tree


def scroll(parent):
    canvas = tk.Canvas(parent, background=ttk.Style().lookup("TFrame","background"), highlightthickness=0, width=100)
    bar = ttk.Scrollbar(parent, command=canvas.yview)
    canvas.configure(yscrollcommand=bar.set)
    bar.pack(side="right",fill="y")
    canvas.pack(side="left",fill="both",expand=True)
    body = ttk.Frame(canvas, padding=(10,6,16,12))
    window = canvas.create_window(0,0,window=body,anchor="nw")
    body.bind("<Configure>",lambda e: canvas.configure(scrollregion=canvas.bbox("all")))
    canvas.bind("<Configure>",lambda e: canvas.itemconfigure(window,width=e.width))
    def wheel(e):
        w = e.widget
        while w and w != parent:
            w = getattr(w,"master",None)
        if w and body.winfo_height() > canvas.winfo_height():
            canvas.yview_scroll(-1 if e.delta > 0 else 1, "units")
    parent.winfo_toplevel().bind("<MouseWheel>", wheel, add="+")
    return body


def section(parent, title, note=""):
    box = ttk.LabelFrame(parent,text=title,padding=(10,5))
    box.pack(fill="x",pady=(5,6))
    box.columnconfigure(1,weight=1)
    if note:
        ttk.Label(box,text=note,style="Note.TLabel",wraplength=435).grid(
            row=1,column=0,columnspan=3,sticky="w",pady=(0,7))
    return box


def variables(root, fields):
    return {key:(tk.BooleanVar(root,value=v) if type(v) is bool else tk.StringVar(root,value=str(v)))
            for key,v in fields.items() if not isinstance(v,dict)}


def fields(box, values, keys, controls=None):
    for i, key in enumerate(keys,2):
        var = values[key]
        if isinstance(var, tk.BooleanVar):
            widget=ttk.Checkbutton(box, text=LABELS[key], variable=var)
            if controls is not None:
                controls[key]=widget
            widget.grid(
                row=i,column=0,columnspan=3,sticky="w",pady=1)
            continue
        label = LABELS[key]
        if key == "radius" and ("count" in values or "tier" in values):
            label = "最大群聚半徑"
        ttk.Label(box,text=label,width=19).grid(row=i,column=0,sticky="w",pady=3)
        if key in OPTIONS:
            choices = OPTIONS[key]
            widget = ttk.Combobox(box,state="readonly",values=list(choices.values()),width=13)
            widget.set(choices.get(var.get(),var.get()))
            widget.bind("<<ComboboxSelected>>", lambda e, v=var, opts=list(choices):
                        v.set(opts[e.widget.current()]))
            def sync(*_, widget=widget, choices=choices, var=var):
                if widget.winfo_exists():
                    widget.set(choices.get(var.get(),var.get()))
            token = var.trace_add("write",sync)
            widget.bind("<Destroy>",lambda e,v=var,t=token:v.trace_remove("write",t))
        elif key in ("weight","floor","min_volume","min_crossroads","min_effective","benchmark","threads","batch","target","minimum"):
            maximum={"floor":100,"min_crossroads":10,"min_volume":1764,"benchmark":1000,
                     "threads":256,"batch":65536,"target":100,"minimum":100}.get(key,100000)
            widget=ttk.Spinbox(box,textvariable=var,from_=1 if key in ("benchmark","batch") else 0,
                               to=maximum,width=14)
        else:
            widget = ttk.Entry(box,textvariable=var,width=15)
        if controls is not None:
            controls[key]=widget
        widget.grid(row=i,column=1,sticky="ew",pady=3)
        if key in ("source","output","jar","java","worlds"):
            def browse(v=var, directory=key in ("output","worlds")):
                path = filedialog.askdirectory() if directory else filedialog.askopenfilename()
                if path:
                    v.set(path)
            ttk.Button(box,text="…",command=browse,width=3).grid(row=i,column=2,padx=3)


class Panel:
    def __init__(self, root):
        self.root = root
        root.title("Seed Finder   /   搜尋控制中心")
        width = min(1070,root.winfo_screenwidth()-40)
        height = min(760,root.winfo_screenheight()-90)
        root.geometry(f"{width}x{height}")
        root.minsize(910,610)
        style(root)
        self.job = self.folder = self.measured = None
        self.stats = {}
        self.running = self.closing = False
        self.queue = queue.Queue(maxsize=2048)
        c = model.defaults()
        self.general = variables(root,c)
        self.grades = variables(root,c["grades"])
        self.vars = {k:variables(root,r) for k,r in c["rules"].items()}
        self.active = "hut"
        self.state = {}
        self.previous={}
        self.loading=False
        self.syncing_scope=False
        self.show_advanced=False
        self.last_count=4
        self.scope_controls={}
        self.checks=(checkbox(root,False),checkbox(root,True))
        strip = ttk.Frame(root,padding=(8,3))
        strip.pack(side="bottom",fill="x")
        self.status=ttk.Label(strip,text="就緒",width=16)
        self.status.pack(side="left")
        self.metrics=[]
        for title in ("已檢查","seeds/s","命中","距上次","最佳分數"):
            ttk.Separator(strip,orient="vertical").pack(side="left",fill="y",padx=7)
            ttk.Label(strip,text=title,style="Note.TLabel").pack(side="left")
            label=ttk.Label(strip,text="—",width=10,anchor="e")
            label.pack(side="left")
            self.metrics.append(label)
        self.progress=ttk.Progressbar(root,maximum=100)
        self.progress.pack(side="bottom",fill="x",padx=12,pady=3)
        foot = ttk.Frame(root,padding=12)
        foot.pack(side="bottom",fill="x")
        self.buttons = {}
        for key, text, action in [
            ("load","載入設定",self.load),("save","另存設定",self.save),
            ("benchmark","測試效能",lambda:self.launch("benchmark")),
            ("resume","續跑",self.resume),("pause","暫停",self.toggle_pause),
            ("stop","停止",self.stop),("run","開始搜尋",lambda:self.launch("run"))]:
            b = ttk.Button(foot,text=text,command=action,style="Go.TButton" if key=="run" else "TButton")
            b.pack(side="left" if key in ("load","save","benchmark") else "right",padx=4)
            self.buttons[key]=b
        self.buttons["run"].configure(default="active")
        self.notice = ttk.Label(root,text="執行中的設定已鎖定。修改欄位會套用於下次啟動。",style="Note.TLabel")
        self.notice.pack(side="bottom",fill="x",padx=18)
        self.tabs = ttk.Notebook(root)
        self.tabs.pack(fill="both",expand=True,padx=12)
        self.pages = {}
        for title in ("結構與權重","搜尋任務","效能基準","命中紀錄","種子地圖"):
            page = ttk.Frame(self.tabs,padding=10)
            self.tabs.add(page,text=title)
            self.pages[title] = page
        self.search_page()
        self.rule_page()
        self.benchmark_page()
        self.results_page()
        self.map_page()
        self.menu()
        self.select("hut")
        self.vars["witch"]["count"].trace_add("write",self.count_changed)
        self.vars["witch"]["exact_volume"].trace_add("write",self.exact_volume_changed)
        for key in ("scope_mode","scope_tier","scope_x","scope_z","scope_radius"):
            self.general[key].trace_add("write",self.scope_changed)
        for k, values in self.vars.items():
            for name in ("count","dimension","scale","custom_scope"):
                if name in values:
                    values[name].trace_add("write",lambda *_, key=k: self.scope_changed(only=key))
            for v in values.values():
                v.trace_add("write",self.refresh)
        self.refresh()
        self.busy(False)
        root.protocol("WM_DELETE_WINDOW",self.close)
        root.after(100,self.tick)

    def menu(self):
        bar = tk.Menu(self.root)
        self.root.config(menu=bar)
        def group(title):
            submenu = tk.Menu(bar, tearoff=False)
            bar.add_cascade(label=title,menu=submenu)
            return submenu
        file = group("檔案")
        search = group("搜尋")
        for menu,key,label,hotkey in [
            (file,"load","載入設定…","Control-o"),(file,"save","另存設定…","Control-s"),
            (search,"run","開始搜尋","F5"),(search,"pause","暫停 / 繼續","F6"),
            (search,"stop","停止","F7"),(search,"resume","續跑","F8"),
            (search,"benchmark","測試效能","F9")]:
            button = self.buttons[key]
            menu.add_command(label=label, accelerator=hotkey.replace("Control-","Ctrl+"), command=button.invoke)
            self.root.bind("<"+hotkey+">",lambda e,b=button: b.invoke())
        file.add_separator()
        file.add_command(label="結束",command=self.close)
        view=group("檢視")
        for title,page in self.pages.items():
            view.add_command(label=title,command=lambda p=page:self.tabs.select(p))
        group("說明").add_command(label="選取與配重",command=lambda:messagebox.showinfo(
            "選取與配重","點選名稱可檢視設定。勾選或按空白鍵才會啟用，取消勾選保留原設定。\n\n"
            "必要項未達門檻就剔除。偏好未達門檻得零分。只記錄不會影響排名。\n\n"
            "每次搜尋使用啟動時的設定。執行期間的修改僅影響下次搜尋。", parent=self.root))

    def toggle(self,k):
        role=self.vars[k]["role"]
        role.set(self.previous.get(k,"required") if role.get()=="off" else "off")
        return "break"

    def click_rule(self,event):
        key=self.listing.identify_row(event.y)
        if key and self.listing.identify_column(event.x)=="#0":
            self.listing.focus_set()
            self.listing.focus(key)
            self.listing.selection_set(key)
            self.select(key)
            return self.toggle(key)

    def count_changed(self,*_):
        v=self.vars["witch"]
        count=int(v["count"].get())
        try:
            if not self.loading and float(v["ideal"].get())==441*self.last_count:
                v["ideal"].set(441*count)
        except ValueError:
            pass
        self.last_count=count
        self.sync_controls()

    def exact_volume_changed(self,*_):
        if not self.loading:
            v=self.vars["witch"]
            try:
                count=int(v["count"].get())
            except ValueError:
                return
            scaled=model.scaled_witch_ideal(v["ideal"].get(),count,v["exact_volume"].get())
            if scaled is not None:
                v["ideal"].set(scaled)
        self.sync_controls()

    def scope_changed(self,*_,only=None):
        if self.loading or self.syncing_scope:
            return
        mode=self.general["scope_mode"].get()
        if mode=="custom":
            self.refresh()
            return
        tier=self.general["scope_tier"].get()
        try:
            sx=int(self.general["scope_x"].get())
            sz=int(self.general["scope_z"].get())
            ur=int(self.general["scope_radius"].get())
        except ValueError:
            self.sync_controls()
            return
        if ur<1:
            self.sync_controls()
            return
        snap=dict(scope_mode=mode,scope_tier=tier,scope_x=sx,scope_z=sz,scope_radius=ur,rules={})
        for k,v in self.vars.items():
            if only is not None and k!=only:
                continue
            r=dict(custom_scope=v["custom_scope"].get())
            for f in ("count","dimension","scale","extent","extent_z","radius","origin_x","origin_z"):
                if f in v:
                    try:
                        r[f]=int(v[f].get()) if f!="dimension" else v[f].get()
                    except ValueError:
                        r[f]=model.defaults()["rules"][k][f]
            snap["rules"][k]=r
        model.apply_scope(snap)
        self.syncing_scope=True
        try:
            for k,r in snap["rules"].items():
                if r.get("custom_scope"):
                    continue
                v=self.vars[k]
                for f in ("origin_x","origin_z","extent","extent_z","radius"):
                    if f in r and f in v and v[f].get()!=str(r[f]):
                        v[f].set(str(r[f]))
        finally:
            self.syncing_scope=False
        self.refresh()

    def toggle_advanced(self):
        self.show_advanced=not self.show_advanced
        if hasattr(self,"adv_button") and self.adv_button.winfo_exists():
            self.adv_button.configure(text=("▾ " if self.show_advanced else "▸ ")+"進階評分與距離衰減基準")
            if self.show_advanced:
                self.adv_box.pack(fill="x",pady=(2,6))
            else:
                self.adv_box.pack_forget()

    def sync_controls(self):
        k=self.active
        v=self.vars[k]
        active=v["role"].get()!="record"
        mode=self.general["scope_mode"].get()
        tier=self.general["scope_tier"].get()
        def enable(key,on,mapping=None):
            target=self.controls if mapping is None else mapping
            if key in target:
                target[key].state(["!disabled" if on else "disabled"])
        enable("scope_tier",mode=="rarity",self.scope_controls)
        enable("scope_radius",mode=="uniform",self.scope_controls)
        enable("scope_x",mode!="custom",self.scope_controls)
        enable("scope_z",mode!="custom",self.scope_controls)
        if hasattr(self,"scope_summary"):
            if mode=="rarity":
                q4=model.format_range(model.CLUSTER_RANGES[4][tier])
                ly=model.format_range(model.RARITY_RANGES["low"][tier])
                ft=model.RARITY_RANGES["fortress"][tier]
                cm=model.format_range(model.RARITY_RANGES["hut"][tier])
                self.scope_summary.set(
                    f"4連 {q4} · 低Y {ly} · 堡壘 {model.format_range(ft)}(地獄≈{model.format_range(ft*8)}主世界) · 常見 {cm}")
            elif mode=="uniform":
                try:
                    ur=int(self.general["scope_radius"].get())
                    self.scope_summary.set(
                        f"全部統一 {model.format_range(ur)}（地獄自動 ÷8 ≈ {model.format_range(max(1,ur//8))}，有上限項目自動裁切）")
                except ValueError:
                    self.scope_summary.set("請輸入正整數統一半徑")
            else:
                self.scope_summary.set("各結構各自使用獨立中心與範圍（舊設定檔相容模式）")
        for key in ("floor","weight","distance"):
            enable(key,active)
        radial=False
        if k=="witch":
            count=int(v["count"].get())
            radial=count<4 and not v["exact_volume"].get()
            enable("exact_volume",count<4)
            self.controls["min_volume"].configure(to=441*count)
            enable("min_volume",not radial)
            self.hint.set("按最小包圍半徑評分。" if radial else
                          f"{count} 間小屋最多 {441*count} 格，依實際地形計算。")
        if k=="monument":
            self.hint.set("L3 的包圍半徑上限為 128 格。" if v["tier"].get()=="3"
                          else "L2 的包圍半徑上限為 160 格，包含 L3。")
        if k=="trial":
            radial=not v["interior"].get()
            for key in ("min_effective","include_chamber_8","include_encounter_4"):
                enable(key,not radial)
            self.hint.set("依群聚半徑評分。開啟內部驗證後改用有效塔數。" if radial else
                          "只計入選定的塔，寶庫只記錄。請在搜尋任務指定世界目錄。")
        for key in ("zero","ideal"):
            enable(key,active and not radial)
            enable("radius_"+key,active and radial)
        if k=="fortress":
            enable("biome_clear_radius",bool(v["biome_name"].get()))
        if k=="disc":
            enable("min_coverage",v["coverage_radius"].get() not in ("","0"))
        auto_scoped=mode!="custom" and not v["custom_scope"].get()
        enable("custom_scope",mode!="custom")
        for key in ("origin_x","origin_z","extent","extent_z"):
            enable(key,not auto_scoped)
        if k in ("low","slime","geode","disc","biomes"):
            enable("radius",not auto_scoped)
        if hasattr(self,"scope_hint"):
            nether=k=="fortress" or (k=="disc" and v["dimension"].get()=="nether")
            if nether:
                try:
                    val=int(v["radius" if k=="disc" else "extent"].get())
                    self.scope_hint.set(f"地獄座標 1:8：{model.format_range(val)} 地獄 ≈ {model.format_range(val*8)} 主世界。")
                except ValueError:
                    self.scope_hint.set("地獄座標（1:8 主世界）。")
            elif auto_scoped:
                self.scope_hint.set("跟隨頂部全域範圍策略。勾選上方「自訂此項範圍」可單獨覆寫。")
            else:
                self.scope_hint.set("已啟用此項獨立範圍，不受頂部全域尺度影響。")

    def search_page(self):
        page = self.pages["搜尋任務"]
        sides = []
        for i in range(2):
            page.columnconfigure(i,weight=1,uniform="side")
            page.rowconfigure(0,weight=1)
            holder = ttk.Frame(page)
            holder.grid(row=0,column=i,sticky="nsew")
            sides.append(scroll(holder))
        a,b = sides
        box = section(a,"搜尋模式","持續模式在範圍結束、時間用完或手動停止時保存進度。達標模式遇到第一筆達標紀錄就停止。")
        for i,(label,value) in enumerate([("持續搜尋","continuous"),("達標停止","target")]):
            ttk.Radiobutton(box,text=label,variable=self.general["mode"],value=value).grid(
                row=2,column=i,sticky="w",pady=5)
        fields(section(a,"命中條件","評級依原始分數計算。相同分數優先比較指定項目的原始表現。"),
               self.general,["minimum","target","primary"])
        fields(section(a,"世界種子","可讀取一行一顆整數或包含 seed 的 JSONL。指定檔案後忽略起訖值。"),
               self.general,["version","start","end","source","output"])
        fields(section(a,"評級門檻","按未四捨五入的分數評級，低於 C 為 D。"),self.grades,list(self.grades))
        fields(section(b,"運算限制","使用本機 Rust CPU 引擎。每批完成即存檔，逾時保留前一批進度。"),
               self.general,["threads","batch","timeout","budget","benchmark"])
        fields(section(b,"詳細分析","精確模式保留所有可能達標者。快速模式只驗證每批前 K 顆，可能漏掉好種子。"),
               self.general,["strategy","top","detail_timeout","worlds"])
        fields(section(b,"原版驗證","預設只讀現有世界。產生世界需專用目錄與各 seed 已接受的 EULA，會寫入伺服器設定。"),
               self.general,["generate","jar","java","xmx"])

    def rule_page(self):
        page = self.pages["結構與權重"]
        bar = ttk.LabelFrame(page,text="全域搜尋範圍",padding=(10,5))
        bar.pack(side="top",fill="x",padx=6,pady=(0,6))
        row = ttk.Frame(bar)
        row.pack(fill="x")
        def add_combo(parent, key, label, width):
            ttk.Label(parent,text=label).pack(side="left",padx=(0,4))
            var = self.general[key]
            choices = OPTIONS[key]
            cb = ttk.Combobox(parent,state="readonly",values=list(choices.values()),width=width)
            cb.set(choices.get(var.get(),var.get()))
            cb.bind("<<ComboboxSelected>>",lambda e,v=var,opts=list(choices): v.set(opts[e.widget.current()]))
            def sync(*_,widget=cb,choices=choices,var=var):
                if widget.winfo_exists():
                    widget.set(choices.get(var.get(),var.get()))
            token = var.trace_add("write",sync)
            cb.bind("<Destroy>",lambda e,v=var,t=token: v.trace_remove("write",t))
            cb.pack(side="left",padx=(0,10))
            self.scope_controls[key]=cb
        add_combo(row,"scope_mode","策略",12)
        add_combo(row,"scope_tier","尺度",9)
        for key, label, width in [("scope_radius","統一半徑",8),("scope_x","中心 X",7),("scope_z","Z",7)]:
            ttk.Label(row,text=label).pack(side="left",padx=(0,3))
            ent = ttk.Entry(row,textvariable=self.general[key],width=width)
            ent.pack(side="left",padx=(0,8))
            self.scope_controls[key]=ent
        self.scope_summary = tk.StringVar()
        ttk.Label(bar,textvariable=self.scope_summary,style="Note.TLabel").pack(anchor="w",pady=(3,0))

        body = ttk.Frame(page)
        body.pack(fill="both",expand=True)
        left = ttk.Frame(body,padding=(6,2))
        left.pack(side="left",fill="y")
        top = ttk.Frame(left)
        top.pack(fill="x",pady=4)
        self.preset = ttk.Combobox(top,values=list(model.RECIPES),state="readonly",width=16)
        self.preset.current(0)
        self.preset.pack(side="left")
        ttk.Button(top,text="套用配方",command=self.apply_preset).pack(side="left",padx=6)
        self.buttons["single"] = ttk.Button(top,text="只測此項",command=lambda:self.launch("single"))
        self.buttons["single"].pack(side="left")
        self.total = ttk.Label(top,style="Note.TLabel")
        self.total.pack(side="right")
        self.listing = table(left,[("結構",122),("用途",54),("範圍",98),("分配",54),("最低分",48)])
        self.listing.configure(show="tree headings",height=10)
        self.listing.column("#0",width=28,stretch=False,minwidth=26)
        self.listing.heading("#0",text="選")
        self.listing.bind("<Button-1>",self.click_rule)
        self.listing.bind("<space>",lambda e:self.toggle(self.active))
        self.listing.pack(fill="both",expand=True)
        self.listing.bind("<<TreeviewSelect>>",self.picked)
        self.exec_order_text = tk.StringVar()
        ttk.Label(left,textvariable=self.exec_order_text,style="Note.TLabel",wraplength=395).pack(anchor="w",pady=(5,0))
        ttk.Label(left,text="點選名稱編輯，空白鍵切換啟用。範圍依稀有度自動調整，亦可單項覆寫。",style="Note.TLabel",wraplength=395).pack(anchor="w",pady=(2,5))
        self.editor = ttk.Frame(body)
        self.editor.pack(side="left",fill="both",expand=True)
        self.form = scroll(self.editor)

    def select(self,k):
        self.active = k
        for child in self.form.winfo_children():
            child.destroy()
        self.form.master.yview_moveto(0)
        v = self.vars[k]
        self.controls={}
        self.hint=tk.StringVar(value="點選名稱只會檢視設定。勾選後才會加入搜尋。")
        self.scope_hint=tk.StringVar()
        ttk.Label(self.form,text=model.NAMES[k],style="Title.TLabel").pack(anchor="w")
        group=section(self.form,"選取條件")
        keys = [n for n in model.FILTERS[k] if n != "exact_volume"]
        if k=="witch":
            keys.insert(2,"exact_volume")
        fields(group,v,["role"]+keys+(["biome"] if "biome" in v else []),self.controls)
        ttk.Label(group,textvariable=self.hint,style="Note.TLabel",wraplength=410).grid(
            row=len(keys)+6,column=0,columnspan=3,sticky="w",pady=4)
        fields(section(self.form,"配重與排名"),v,["weight","floor"],self.controls)
        scope_box=section(self.form,"搜尋範圍")
        scope_keys=["custom_scope"]+[n for n in ("origin_x","origin_z","extent","extent_z") if n in v]
        fields(scope_box,v,scope_keys,self.controls)
        ttk.Label(scope_box,textvariable=self.scope_hint,style="Note.TLabel",wraplength=410).grid(
            row=len(scope_keys)+4,column=0,columnspan=3,sticky="w",pady=4)
        self.adv_button=ttk.Button(self.form,
            text=("▾ " if self.show_advanced else "▸ ")+"進階評分與距離衰減基準",
            command=self.toggle_advanced)
        self.adv_button.pack(anchor="w",pady=(4,2))
        self.adv_box=section(self.form,"品質基準","基準單位為"+model.BENCH[k][0]+"。半徑評分模式使用下方半徑欄位。"
                             if "radius_zero" in v else "基準單位為"+model.BENCH[k][0]+"。")
        fields(self.adv_box,v,[n for n in ("zero","ideal","radius_zero","radius_ideal","distance") if n in v],self.controls)
        if not self.show_advanced:
            self.adv_box.pack_forget()
        self.sync_controls()
        if self.listing.exists(k) and self.listing.selection() != (k,):
            self.listing.selection_set(k)

    def picked(self,event):
        keys = self.listing.selection()
        if keys and keys[0]!=self.active:
            self.select(keys[0])

    def refresh(self,*_):
        def number(v):
            try:
                return max(0,float(v.get()))
            except ValueError:
                return 0
        weights = {k:number(v["weight"]) if v["role"].get() in ("required","preferred") else 0
                   for k,v in self.vars.items()}
        total = sum(weights.values())
        self.total.config(text=f"合計 {total:g}")
        self.sync_controls()
        mode = self.general["scope_mode"].get()
        for k,v in self.vars.items():
            role=v["role"].get()
            if role!="off":
                self.previous[k]=role
            image=self.checks[role!="off"]
            dist_key = "radius" if k in ("slime","geode","disc","biomes") else "extent"
            try:
                dist = int(v[dist_key].get())
                nether = k=="fortress" or (k=="disc" and v["dimension"].get()=="nether")
                tag = "自訂" if mode=="custom" or v["custom_scope"].get() else ("自動" if mode=="rarity" else "統一")
                scope_text = f"{tag} {model.format_range(dist)}{'(獄)' if nether else ''}"
            except ValueError:
                scope_text = "—"
            row = (model.NAMES[k],model.ROLES.get(role,"?"),scope_text,
                   f"{100*weights[k]/(total or 1):.1f}%", v["floor"].get())
            if self.listing.exists(k):
                self.listing.item(k,values=row,image=image)
            else:
                self.listing.insert("","end",iid=k,values=row,image=image)
        if not self.listing.selection():
            self.listing.selection_set(self.active)
        if hasattr(self,"exec_order_text"):
            pri = {"required":0,"preferred":1,"record":2}
            active_rules = []
            for k,v in self.vars.items():
                role = v["role"].get()
                if role == "off":
                    continue
                m = self.stats.get(k)
                if m:
                    unit = m["mean_ms"]/max(.001, 1-m["pass_rate"])
                else:
                    r = {}
                    for f in ("count","radius","extent","extent_z"):
                        if f in v:
                            try:
                                r[f] = int(v[f].get())
                            except ValueError:
                                pass
                    unit = runner.prior_cost(k, r)
                active_rules.append((pri[role], unit, k))
            active_rules.sort()
            names = [model.NAMES[k] for _,_,k in active_rules]
            self.exec_order_text.set("預估淘汰順序：" + (" → ".join(names) if names else "（未啟用）"))

    def apply_preset(self):
        c = model.defaults()
        c["scope_x"] = int(self.general["scope_x"].get() or 0) if self.general["scope_x"].get().lstrip("-").isdigit() else 0
        c["scope_z"] = int(self.general["scope_z"].get() or 0) if self.general["scope_z"].get().lstrip("-").isdigit() else 0
        model.apply_recipe(c, self.preset.get())
        self.loading = True
        try:
            for key in ("scope_mode","scope_tier"):
                self.general[key].set(c[key])
            for k, options in self.vars.items():
                for name, var in options.items():
                    var.set(c["rules"][k][name])
            self.last_count = int(c["rules"]["witch"]["count"])
        finally:
            self.loading = False
        self.refresh()

    def benchmark_page(self):
        page = self.pages["效能基準"]
        ttk.Label(page,text="篩選效能",style="Title.TLabel").pack(anchor="w")
        ttk.Label(page,text="每項獨立測試相同種子，包含啟動 Rust 程式的時間，不含世界生成。平均數值與分數只計命中樣本，詳細驗證前無法計分時顯示 —。",
                  style="Note.TLabel").pack(anchor="w",pady=8)
        self.bench = table(page,[("結構",145),("樣本",70),("通過率",85),("平均 ms",94),
                                 ("P95 ms",94),("seeds/s",82),("平均數值",84),("平均分",70),("順序",55)])
        self.bench.pack(fill="both",expand=True)
        self.order_label = ttk.Label(page,text="優先執行必要條件，同組內先執行單位淘汰成本低的項目。",
                                     style="Note.TLabel",wraplength=845)
        self.order_label.pack(anchor="w",pady=(8,2))
        self.advice_label = ttk.Label(page,text="",style="Note.TLabel",wraplength=845)
        self.advice_label.pack(anchor="w",pady=(0,8))

    def results_page(self):
        page = self.pages["命中紀錄"]
        bar = ttk.Frame(page)
        bar.pack(fill="x",pady=6)
        ttk.Label(bar,text="最近 500 筆",style="Title.TLabel").pack(side="left")
        for text,action in [("讀取紀錄",self.read_history),("複製 seed",self.copy_seed),("匯出完整紀錄",self.export),
                            ("在地圖開啟",self.open_row_map)]:
            ttk.Button(bar,text=text,command=action).pack(side="right",padx=4)
        self.history = table(page,[("命中時間",138),("世界 seed",200),("分數",78),("等級",58),
                                   ("前筆間隔",95),("同 seed 間隔",110),("間隔檢查數",98)])
        bar = ttk.Scrollbar(page,command=self.history.yview)
        self.history.configure(yscrollcommand=bar.set)
        bar.pack(side="right",fill="y")
        self.history.pack(fill="both",expand=True)
        self.history.bind("<Double-1>",lambda e:self.copy_seed())
        self.record_path = None
        self.rows = {}

    def map_page(self):
        page = self.pages["種子地圖"]
        self.map_dir = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.map = self.shown = self.map_file = self.map_ids_file = self.map_photo = self.map_drag = None
        self.map_request = 0
        self.map_proc = None
        bar = ttk.Frame(page)
        bar.pack(fill="x",pady=6)
        ttk.Label(bar,text="種子").pack(side="left")
        self.map_seed = ttk.Entry(bar,width=22)
        self.map_seed.pack(side="left",padx=4)
        ttk.Label(bar,text="版本").pack(side="left",padx=(8,0))
        self.map_version = ttk.Entry(bar,width=10)
        self.map_version.insert(0,self.general["version"].get())
        self.map_version.pack(side="left",padx=4)
        ttk.Button(bar,text="顯示",command=self.show_seed).pack(side="left",padx=4)
        self.map_dim = tk.StringVar(master=self.root,value="overworld")
        for text,value in [("主世界","overworld"),("地獄","nether")]:
            ttk.Radiobutton(bar,text=text,value=value,variable=self.map_dim,
                            command=self.switch_dimension).pack(side="left")
        self.map_structures = tk.BooleanVar(master=self.root,value=True)
        ttk.Checkbutton(bar,text="顯示結構",variable=self.map_structures,
                        command=self.apply_structures).pack(side="left",padx=8)
        ttk.Button(bar,text="存 PNG",command=self.save_map).pack(side="right",padx=4)
        ttk.Button(bar,text="+",width=3,command=lambda:self.zoom_map(-1)).pack(side="right",padx=4)
        ttk.Button(bar,text="−",width=3,command=lambda:self.zoom_map(1)).pack(side="right")
        self.map_status = ttk.Label(page,text="輸入種子後按顯示，或在命中紀錄按在地圖開啟",style="Note.TLabel")
        self.map_status.pack(side="bottom",fill="x",pady=(6,0))
        # Fixed width: the legend's content must not resize the canvas beside it.
        side = ttk.Frame(page,width=290)
        side.pack_propagate(False)
        side.pack(side="right",fill="y",padx=(8,0))
        self.map_layers = ttk.Frame(side)
        self.map_layers.pack(fill="x",pady=(0,6))
        # A click on an entry recentres the map on it (jump_entry), not just selects it.
        list_box = ttk.Frame(side)
        list_box.pack(fill="x",pady=(0,6))
        self.map_list = tk.Listbox(list_box,height=9,exportselection=False)
        scroll = ttk.Scrollbar(list_box,orient="vertical",command=self.map_list.yview)
        self.map_list.config(yscrollcommand=scroll.set)
        scroll.pack(side="right",fill="y")
        self.map_list.pack(side="left",fill="x",expand=True)
        self.map_list.bind("<ButtonRelease-1>",lambda e:self.jump_entry(self.list_row_at(e.y)))
        self.map_entries = []
        self.map_legend = ttk.Frame(side)
        self.map_legend.pack(fill="both",expand=True)
        self.layer_vars = {}
        self.map_canvas = tk.Canvas(page,background="black",highlightthickness=0,width=640,height=480)
        self.map_canvas.pack(fill="both",expand=True)
        c = self.map_canvas
        c.bind("<ButtonPress-1>",lambda e:setattr(self,"map_drag",(e.x,e.y)))
        c.bind("<ButtonRelease-1>",self.release_map)
        c.bind("<Motion>",self.hover_map)
        c.bind("<MouseWheel>",lambda e:self.zoom_map(-1 if e.delta > 0 else 1,(e.x,e.y)))
        c.bind("<Button-4>",lambda e:self.zoom_map(-1,(e.x,e.y)))
        c.bind("<Button-5>",lambda e:self.zoom_map(1,(e.x,e.y)))

    def show_seed(self):
        try:
            seed = int(self.map_seed.get())
        except ValueError:
            self.map_status.config(text="種子必須是整數")
            return
        self.open_map(seed,(0,0),[])

    def switch_dimension(self):
        if self.map is not None:
            dimension = self.map_dim.get()
            if dimension != self.map["dimension"]:
                self.map["centre"] = seedmap.convert_centre(self.map["centre"],dimension)
                self.map["dimension"] = dimension
                # An AFK point is an Overworld block; the Nether view does not score it.
                self.map["afk"] = None
                self.map["list_afk"] = {}
                # Fortress pieces come back only at scale 4.
                if dimension == "nether":
                    self.map["scale"] = 4
            self.render_map()

    def open_map(self,seed,centre,markers,afk=None):
        self.map_seed.delete(0,"end")
        self.map_seed.insert(0,str(seed))
        self.map = dict(seed=seed,version=self.map_version.get().strip(),centre=centre,scale=16,markers=markers,
                        dimension=self.map_dim.get(),afk=afk,list_afk={})
        self.shown = None
        self.render_map()

    def open_row_map(self):
        sel = self.history.selection()
        if sel:
            row = self.rows[sel[0]]
            self.row_version()
            # Select the tab first: the map is sized to the canvas, which must be visible.
            self.tabs.select(self.pages["種子地圖"])
            markers = seedmap.markers(row)
            centre = seedmap.centre(row)
            # Hit positions are Overworld blocks.
            self.map_dim.set("overworld")
            self.open_map(row["seed"],centre,markers,seedmap.afk_points(row))

    def row_version(self):
        # A hit maps with the version of the run that found it; keep the field when that is unknown.
        path = self.record_path and self.record_path.parent/"profile.json"
        if path and path.is_file():
            try:
                version = json.loads(path.read_text(encoding="utf8"))["profile"]["version"]
            except (OSError, ValueError, KeyError, TypeError):
                return
            self.map_version.delete(0,"end")
            self.map_version.insert(0,str(version))

    def render_map(self):
        m = self.map
        self.root.update_idletasks()
        w, h = self.map_canvas.winfo_width(), self.map_canvas.winfo_height()
        m["size"] = (w, h) if w > 1 and h > 1 else (640, 480)
        self.map_request += 1
        token = self.map_request
        out = Path(self.map_dir.name)/f"map{token}.png"
        ids = Path(self.map_dir.name)/f"ids{token}.bin"
        # Always ask for every layer of the dimension: the checkboxes only hide canvas items.
        args = seedmap.command(runner.ENGINE, m["version"], m["seed"], m["centre"], m["size"], m["scale"], str(out), str(ids),
                               layers=MAP_LAYERS[m["dimension"]], dimension=m["dimension"],
                               afk=dict(m["afk"] or {}, **m["list_afk"]) or m["afk"])
        self.map_status.config(text="繪製中…")
        # The old view is stale: stop its engine run instead of letting it use CPU. Its late result
        # (or the error from the kill) carries an old token and is dropped.
        if self.map_proc and self.map_proc.poll() is None:
            self.map_proc.terminate()
        try:
            proc = self.map_proc = subprocess.Popen(args, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                                    stderr=subprocess.PIPE,
                                                    creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        except OSError as exc:
            self.queue.put(("map_error",(token,str(exc))))
            return
        def task():
            try:
                stdout, stderr = proc.communicate()
                if proc.returncode:
                    raise ValueError(stderr.decode(errors="replace").strip() or str(proc.returncode))
                result = seedmap.parse_result(stdout.decode())
                result["ids"] = ids.read_bytes()
                self.queue.put(("map",(token,str(out),str(ids),result)))
            except (OSError, ValueError) as exc:
                self.queue.put(("map_error",(token,str(exc))))
        threading.Thread(target=task,name="seed-map",daemon=True).start()

    def show_map(self,out,ids_file,result):
        try:
            self.map_photo = tk.PhotoImage(master=self.map_canvas,file=out)
        except tk.TclError as exc:
            self.map_status.config(text=str(exc))
            return
        if self.map_file:
            Path(self.map_file).unlink(missing_ok=True)
        if self.map_ids_file:
            Path(self.map_ids_file).unlink(missing_ok=True)
        self.map_file, self.map_ids_file = out, ids_file
        c, m = self.map_canvas, self.map
        self.shown = dict(m, ids=result["ids"], names=result["biomes"], huts=result["huts"],
                          hut_boxes=result.get("hut_boxes") or [],result=result)
        c.delete("all")
        c.create_image(0,0,anchor="nw",image=self.map_photo)
        w, h = m["size"]
        view = (m["centre"], m["size"], m["scale"])
        if (result.get("slime") or {}).get("chunks"):
            self.slime_photo = tk.PhotoImage(master=c,data=seedmap.slime_png(result["slime"]["chunks"],*view))
            c.create_image(0,0,anchor="nw",image=self.slime_photo,tags="slime")
        if result.get("slime"):
            afk = result["slime"]["afk"]
            self.draw_afk("slime",afk["x"],afk["z"],"#ffd60a",f'{afk["count"]} 區塊',view)
        for x, z in result.get("monuments") or []:
            self.draw_box("monument",[x-29,0,z-29,x+28,0,z+28],"#00bcd4",view)
        if result.get("monument_afk"):
            afk = result["monument_afk"]
            self.draw_afk("monument",afk["x"],afk["z"],"#00bcd4",f'{afk["area"]} / 13456',view,(128,))
        boxes = result.get("hut_boxes") or []
        # A hut's own marker is as big as its icon would be: only draw it when the boxes are real boxes.
        if not boxes or not seedmap.too_small(seedmap.box_rect(boxes[0],*view)):
            for hx, hz in result["huts"]:
                px, py = seedmap.to_pixel(hx,hz,m["centre"],m["size"],m["scale"])
                if 0 <= px < w and 0 <= py < h:
                    c.create_rectangle(px-1,py-1,px+2,py+2,fill="black",outline="#ffffff",tags="hut")
        for box in boxes:
            self.draw_box("hut",box,"#ff9500",view)
        if result.get("hut_afk"):
            afk = result["hut_afk"]
            self.draw_afk("hut",afk["x"],afk["z"],"#ff9500",f'{afk["blocks"]} 格',view)
        for pieces in seedmap.fortress_groups(result.get("fortress") or []).values():
            union = [min(p["box"][0] for p in pieces),0,min(p["box"][2] for p in pieces),
                     max(p["box"][3] for p in pieces),0,max(p["box"][5] for p in pieces)]
            if seedmap.too_small(seedmap.box_rect(union,*view)):
                self.draw_box("fortress",union,FORTRESS_COLOURS["crossroads"],view)
            else:
                for piece in pieces:
                    c.create_rectangle(*seedmap.box_rect(piece["box"],*view),outline=FORTRESS_COLOURS[piece["group"]],
                                       tags="fortress:"+piece["group"])
        for key, x, z in m["markers"]:
            px, py = seedmap.to_pixel(x,z,m["centre"],m["size"],m["scale"])
            if 0 <= px < w and 0 <= py < h:
                c.create_oval(px-7,py-7,px+7,py+7,outline="#ff3b30",width=2,tags="structure")
                c.create_text(px+10,py,text=key,anchor="w",fill="#ff3b30",tags="structure")
        self.apply_structures()
        self.show_layers()
        self.show_legend()
        text = f'種子 {m["seed"]} · 1 像素 = {m["scale"]} 格'
        hidden = seedmap.hidden_layers(result,MAP_LAYERS[m["dimension"]])
        self.map_status.config(text=text+(" · 放大才看得到"+"、".join(hidden) if hidden else ""))

    def draw_box(self,tag,box,colour,view):
        """The structure's box, or a fixed-size icon at its centre when the box is under 6 px."""
        c = self.map_canvas
        left, top, right, bottom = seedmap.box_rect(box,*view)
        if not seedmap.too_small((left,top,right,bottom)):
            c.create_rectangle(left,top,right,bottom,outline=colour,tags=tag)
            return
        x, y = (left+right)/2, (top+bottom)/2
        points = [v for dx,dy in ICONS[tag] for v in (x+dx,y+dy)]
        c.create_polygon(*points,fill=colour,outline="black",tags=(tag,"icon"))

    def draw_afk(self,tag,x,z,colour,label,view,radii=(128,24)):
        c = self.map_canvas
        for r in radii:
            c.create_oval(*seedmap.circle_box(x,z,r,*view),outline=colour,width=2 if r == 128 else 1,tags=tag)
        px, py = seedmap.rect(x,z,x,z,*view)[:2]
        c.create_oval(px-2,py-2,px+2,py+2,fill=colour,outline=colour,tags=tag)
        c.create_text(px+6,py-8,text=label,anchor="w",fill=colour,tags=tag)

    def show_layers(self):
        for child in self.map_layers.winfo_children():
            child.destroy()
        if self.shown["dimension"] == "nether":
            rows = [("fortress:"+k,text) for k,text in seedmap.FORTRESS_GROUPS]
        else:
            rows = [("hut","女巫小屋"),("slime","史萊姆"),("monument","海底神殿")]
        for tag, text in rows:
            var = self.layer_vars.setdefault(tag,tk.BooleanVar(master=self.root,value=True))
            ttk.Checkbutton(self.map_layers,text=text,variable=var,command=self.apply_layers).pack(anchor="w")
        self.apply_layers()

    def apply_layers(self):
        # Hiding is a canvas state change: no engine run.
        for tag, var in self.layer_vars.items():
            self.map_canvas.itemconfigure(tag,state="normal" if var.get() else "hidden")
        ticked = [tag for tag, var in self.layer_vars.items() if var.get()]
        # Fortress icons stand for every group at once: show them while any group is ticked.
        self.map_canvas.itemconfigure("fortress",state="normal" if any(t.startswith("fortress:") for t in ticked) else "hidden")
        s = self.shown
        self.map_entries = seedmap.entries(s["result"],ticked,s["dimension"],s["size"])
        self.map_list.delete(0,"end")
        self.map_list.insert("end",*[e[0] for e in self.map_entries])

    def show_legend(self):
        # Swatch colours come from the PhotoImage, so the colour table stays in the engine.
        s = self.shown
        for child in self.map_legend.winfo_children():
            child.destroy()
        w = s["size"][0]
        for name, biome_id, _ in seedmap.legend(s["ids"], s["names"]):
            i = s["ids"].index(biome_id)
            rgb = self.root.tk.splitlist(self.map_photo.get(i % w, i // w))
            colour = "#%02x%02x%02x" % tuple(int(v) for v in rgb)
            row = ttk.Frame(self.map_legend)
            row.pack(anchor="w",fill="x")
            tk.Label(row,background=colour,width=2).pack(side="left",padx=(0,6))
            ttk.Label(row,text=name).pack(side="left")

    def apply_structures(self):
        # Hiding is a canvas state change: no engine run.
        self.map_canvas.itemconfigure("structure",state="normal" if self.map_structures.get() else "hidden")

    def block_at(self,e,s):
        # Pixel centre, so a hover or click names the block the pixel shows.
        x, z = seedmap.to_block(e.x,e.y,s["centre"],s["size"],s["scale"])
        half = s["scale"]//2
        return x+half, z+half

    def hover_map(self,e):
        if self.shown is None:
            return
        x, z = self.block_at(e,self.shown)
        s = self.shown
        biome = seedmap.biome_at(s["ids"], s["size"][0], e.x, e.y)
        name = "" if biome is None else s["names"][str(biome)] + " · "
        self.map_status.config(text=f"{name}{x}, {z}")

    def release_map(self,e):
        if self.shown is None or self.map_drag is None:
            return
        dx, dy = e.x-self.map_drag[0], e.y-self.map_drag[1]
        self.map_drag = None
        s = self.shown
        if abs(dx) < 3 and abs(dy) < 3:
            x, z = self.block_at(e,s)
            text = f"/tp @s {x} ~ {z}"
            self.root.clipboard_clear()
            self.root.clipboard_append(text)
            self.map_status.config(text="已複製 "+text)
        else:
            cx, cz = s["centre"]
            self.map["centre"] = (cx-dx*s["scale"], cz-dy*s["scale"])
            # A list click pins its AFK point for that view only.
            self.map["list_afk"] = {}
            self.render_map()

    def zoom_map(self,steps,at=None):
        """One scale step; `at` is the canvas pixel whose block stays put, else the view centre."""
        if self.map is None:
            return
        m = self.map
        scale = seedmap.zoom(m["scale"],steps)
        if scale != m["scale"]:
            if at:
                m["centre"] = seedmap.zoom_at(m["centre"],m["size"],m["scale"],scale,*at)
            m["scale"] = scale
            m["list_afk"] = {}
            self.render_map()

    def list_row_at(self,y):
        # Listbox.nearest snaps to the last row below the list; accept only a row under the pointer.
        i = self.map_list.nearest(y)
        box = self.map_list.bbox(i)
        return i if box and box[1] <= y < box[1]+box[3] else -1

    def jump_entry(self,i):
        if self.map is None or not 0 <= i < len(self.map_entries):
            return
        _, x, z, scale, layer = self.map_entries[i]
        m = self.map
        m["centre"], m["scale"] = (x,z), scale
        # Score the clicked point itself, or the search over the new view could pick another;
        # the pin lasts until the next pan or zoom.
        m["list_afk"] = {layer:(x,z)} if layer else {}
        self.render_map()

    def save_map(self):
        if self.shown is None:
            return
        path = filedialog.asksaveasfilename(defaultextension=".png",filetypes=[("PNG 圖片","*.png")])
        if not path:
            return
        if not self.map_structures.get():
            try:
                shutil.copyfile(self.map_file,path)
            except OSError as exc:
                self.error(exc)
            return
        # The shown PNG was drawn with --no-huts, so ticked structures need one more engine run.
        s = self.shown
        args = seedmap.command(runner.ENGINE, s["version"], s["seed"], s["centre"], s["size"], s["scale"], path, huts=True,
                               dimension=s["dimension"])
        try:
            proc = subprocess.run(args, stdin=subprocess.DEVNULL, capture_output=True,
                                  creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
            if proc.returncode:
                raise ValueError(proc.stderr.decode(errors="replace").strip() or str(proc.returncode))
        except (OSError, ValueError) as exc:
            self.map_status.config(text=str(exc))

    def copy_seed(self):
        sel = self.history.selection()
        if sel:
            self.root.clipboard_clear()
            self.root.clipboard_append(self.history.item(sel[0],"values")[1])

    def export(self):
        if self.record_path:
            path = filedialog.asksaveasfilename(defaultextension=".jsonl")
            if path:
                import shutil
                try:
                    with self.record_path.open("rb") as a, Path(path).open("xb") as b:
                        shutil.copyfileobj(a,b)
                except OSError as exc:
                    self.error(exc)

    def read_history(self):
        path = filedialog.askopenfilename(filetypes=[("命中紀錄","*.jsonl")])
        if path:
            try:
                self.display(Path(path))
            except (OSError, ValueError, KeyError, TypeError) as exc:
                self.error(exc)

    def display(self,path,limit=None):
        self.history.delete(*self.history.get_children())
        self.rows.clear()
        self.record_path = path
        with path.open("rb") as stream:
            size = stream.seek(0,2) if limit is None else limit
            stream.seek(max(0,size-4*1024*1024))
            if stream.tell():
                stream.readline()
            for line in stream.read(max(0,size-stream.tell())).splitlines()[-500:]:
                self.add_row(json.loads(line))

    def add_row(self,row):
        def gap(value):
            return "—" if value is None else f"{value:.2f} s"
        iid = str(row["checked"])
        self.history.insert("",0,iid=iid,values=(time.strftime("%m/%d %H:%M:%S",time.localtime(row["epoch"])),
                           str(row["seed"]),f'{row["score"]:.4f}',row["grade"],gap(row["since_last_hit_s"]),
                           gap(row["since_same_seed_s"]),f'{row["checked_since_last"]:,}'))
        self.rows[iid] = row
        children = self.history.get_children()
        if len(children) > 500:
            self.history.delete(children[-1])
            self.rows.pop(children[-1],None)

    def profile(self):
        c = model.defaults()
        def read(target, values):
            for k,v in values.items():
                try:
                    target[k] = type(target[k])(v.get())
                except (ValueError,tk.TclError):
                    raise ValueError(LABELS.get(k,k)+" 格式錯誤") from None
        read(c,self.general)
        read(c["grades"],self.grades)
        for k, v in self.vars.items():
            read(c["rules"][k],v)
        # Keep drafts in Tk, but never send inactive gates to the engine.
        rules=c["rules"]
        if not rules["trial"]["interior"]:
            rules["trial"]["min_effective"]=0
        if not rules["fortress"]["biome_name"]:
            rules["fortress"]["biome_clear_radius"]=0
        if not rules["disc"]["coverage_radius"]:
            rules["disc"]["min_coverage"]=0.0
        if model.radial("witch",rules["witch"]):
            rules["witch"]["min_volume"]=0
        model.check(c)
        return c

    def load(self):
        path = filedialog.askopenfilename(filetypes=[("設定","*.json")])
        if path:
            try:
                raw = json.loads(Path(path).read_text(encoding="utf8"))
                c = raw.get("profile",raw)
                model.upgrade(c)
                model.check(c)
                self.loading=True
                self.previous.clear()
                for k,v in self.grades.items():
                    v.set(c["grades"][k])
                for k,v in self.general.items():
                    v.set(c[k])
                for k,options in self.vars.items():
                    for name,var in options.items():
                        var.set(c["rules"][k][name])
                self.last_count=int(c["rules"]["witch"]["count"])
                self.loading=False
                self.refresh()
                self.folder = Path(path).parent if "source_sha256" in raw else None
                self.notice.config(text="已載入 "+path)
            except (ValueError, TypeError, KeyError, OSError, AttributeError) as exc:
                self.error(exc)

    def save(self):
        try:
            c = self.profile()
            path = filedialog.asksaveasfilename(defaultextension=".json")
            if path:
                with Path(path).open("x",encoding="utf8") as stream:
                    json.dump(c,stream,indent=2,ensure_ascii=False)
                self.notice.config(text="已儲存 "+path)
        except (ValueError,OSError) as exc:
            self.error(exc)

    def resume(self):
        if self.folder is None:
            path = filedialog.askdirectory(title="選擇先前執行的目錄")
            if not path:
                return
            self.folder = Path(path)
        self.launch("resume")

    def busy(self,value):
        self.running = value
        for name, button in self.buttons.items():
            active = value if name in ("stop","pause") else not value
            button.configure(state="normal" if active else "disabled")
        self.buttons["pause"].configure(text="暫停")

    def stop(self):
        if self.job:
            self.job.stop.set()
            self.status.configure(text="正在停止…")

    def toggle_pause(self):
        if self.job:
            paused = self.job.pause.is_set()
            (self.job.pause.clear if paused else self.job.pause.set)()
            self.buttons["pause"].configure(text="暫停" if paused else "繼續")
            self.status.configure(text="搜尋中" if paused else "等待本批工作暫停")

    def error(self,exc):
        self.status.configure(text="工作未完成")
        messagebox.showerror("搜尋控制中心",str(exc),parent=self.root)

    def launch(self, action):
        if self.job:
            return
        try:
            c = self.profile()
        except ValueError as exc:
            self.error(exc)
            return
        if c["generate"] and action not in ("benchmark","single") and not messagebox.askokcancel(
                "啟動本機 Java 伺服器",f"將執行 {c['java']} 和 {c['jar']}，並寫入 {c['worlds']} 內的伺服器設定。請確認來源與目錄。"):
            return
        only = self.active if action=="single" else None
        bench = action in ("benchmark","single")
        if bench:
            self.stats = {}
            self.measured = None
            self.bench.delete(*self.bench.get_children())
            self.advice_label.config(text="")
            self.tabs.select(self.pages["效能基準"])
        else:
            self.tabs.select(self.pages["命中紀錄"])
        self.started = time.monotonic()
        self.state = {}
        self.progress.configure(value=0)
        self.initial = None
        self.busy(True)
        self.status.config(text="測試中" if bench else "搜尋中")
        self.notice.config(text="本次使用啟動時的設定，修改欄位會套用於下一次。")
        job = runner.Job(c,lambda name,data:self.queue.put((name,data)),
                         self.stats if self.measured == c else None)
        self.job = job
        folder = self.folder if action=="resume" else None
        def task():
            try:
                if bench:
                    job.measure(only)
                    self.queue.put(("measured",c))
                else:
                    job.run(folder)
            except runner.Stopped as exc:
                self.queue.put(("done",str(exc)))
            except Exception as exc:
                self.queue.put(("error",str(exc)))
            finally:
                self.queue.put(("end",None))
        threading.Thread(target=task,name="seed-control",daemon=True).start()

    def show_order(self,order):
        self.order_label.config(text="執行順序   "+"  →  ".join(model.NAMES[k] for k in order))
        for i,k in enumerate(order,1):
            if self.bench.exists(k):
                self.bench.set(k,8,i)

    def event(self,event,value):
        if event=="end":
            self.job = None
            self.busy(False)
        elif event=="error":
            self.error(value)
        elif event=="folder":
            self.folder = Path(value[0])
            self.display(self.folder/"hits.jsonl",value[1])
            self.notice.config(text=value[0])
        elif event=="status":
            self.status.config(text=value)
        elif event=="order":
            self.show_order(value)
        elif event=="benchmark":
            k,m = value
            self.stats[k]=m
            def rounded(v):
                return "—" if v is None else f"{v:.2f}"
            self.bench.insert("","end",iid=k,values=(model.NAMES[k],m["n"],f'{m["pass_rate"]:.1%}',
                             f'{m["mean_ms"]:.3f}',f'{m["p95_ms"]:.3f}',f'{m["rate"]:.2f}',rounded(m["observed"]),rounded(m["quality"]),"—"))
        elif event=="measured":
            self.measured = value
            self.show_order(self.job.order())
            self.advice_label.config(text=model.benchmark_advice(self.stats))
            self.status.config(text="測試完成")
        elif event=="hit":
            self.add_row(value)
        elif event=="progress":
            self.state = value
            c=self.job.c
            if not c["source"]:
                self.progress.configure(value=100*value["checked"]/(c["end"]-c["start"]))
            else:
                try:
                    self.progress.configure(value=100*value["offset"]/max(1,Path(c["source"]).stat().st_size))
                except OSError:
                    self.progress.configure(value=0)
            if self.initial is None:
                self.initial = value["checked"]
            best = value["best"]
            for label,text in zip(self.metrics,[f'{value["checked"]:,}',"—",f'{value["hits"]:,}',"—",
                                                f'{best["score"]:.4f}' if best else "—"]):
                label.config(text=text)
            if best:
                self.notice.config(text=f'最佳 seed  {best["seed"]}    ·    {best["grade"]}    ·    {self.folder}')
        elif event=="done":
            self.status.config(text=dict(exhausted="已搜尋完整範圍",budget="已達時間上限",
                                         stopped="已停止",target="已達標").get(value,value))
        elif event=="map":
            token, out, ids_file, result = value
            if token == self.map_request:
                self.show_map(out, ids_file, result)
            else:
                Path(out).unlink(missing_ok=True)
                Path(ids_file).unlink(missing_ok=True)
        elif event=="map_error":
            token, text = value
            if token == self.map_request:
                # Clear the old picture so hover and click cannot read a view that is gone.
                self.map_canvas.delete("all")
                for child in self.map_legend.winfo_children():
                    child.destroy()
                if self.map_file:
                    Path(self.map_file).unlink(missing_ok=True)
                if self.map_ids_file:
                    Path(self.map_ids_file).unlink(missing_ok=True)
                self.map_photo = self.map_file = self.map_ids_file = self.shown = None
                self.map_status.config(text=text)

    def tick(self):
        for _ in range(100):
            try:
                event,value = self.queue.get_nowait()
            except queue.Empty:
                break
            self.event(event,value)
        if self.state:
            if self.running:
                speed=(self.state["checked"]-self.initial)/max(.001,time.monotonic()-self.started)
                self.metrics[1].config(text=f"{speed:,.1f}")
            if self.state["last"]:
                self.metrics[3].config(text=f'{max(0,time.time()-self.state["last"]):,.0f} s')
        if self.closing and not self.running:
            self.close()
        else:
            self.root.after(100,self.tick)

    def close(self):
        if self.running:
            self.closing = True
            self.stop()
        else:
            if self.map_proc and self.map_proc.poll() is None:
                self.map_proc.terminate()
            self.map_dir.cleanup()
            self.root.destroy()


if __name__ == "__main__":
    window = tk.Tk()
    icon = Path(__file__).resolve().parents[2] / "assets" / "logo" / "icon-256.png"
    if icon.is_file():  # title bar, taskbar and Dock icon; missing only in odd checkouts
        window.iconphoto(True, tk.PhotoImage(file=str(icon)))
    Panel(window)
    window.mainloop()
