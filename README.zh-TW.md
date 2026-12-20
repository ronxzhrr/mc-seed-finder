# mc-seed-finder

[English](./README.md) | 繁體中文

用 Rust 寫的 Minecraft Java 1.20–1.21.x / 26.x 種子搜尋器：用 TOML 條件篩選種子、在已知種子上定位結構，並探勘資源。

## 功能

- **TOML 條件檔與預設組合**：用一個檔案描述想要的種子，或直接跑內建預設。
- **結構群聚**：四連女巫小屋、四連海底神殿、四連試煉密室，以及 2–3 個相鄰結構。
- **低 Y 女巫小屋**：Java 1.21.x 深洞女巫小屋檢查，實際計算地形、洞穴切割與含水層。
- **地獄要塞**：十字路口群，可限定在單一生態域內（例如 `soul_sand_valley`）。
- **已知種子探勘**：在任一點附近排名洞穴、鐵/銅礦脈、地下生態域與方解石。
- **48-bit 種子池**：列舉結構種子基底、合併兩個池，再展開成完整世界種子。
- **CPU 與 GPU**：純 CPU 搭配 SIMD（NEON / AVX2），或用 Metal（macOS）/ CUDA（Linux 與 Windows）跑神殿種子池。各模式輸出完全相同。

## 搜尋器

可寫進條件檔（`[[condition]]`）的條件。所有條件都要成立。完整欄位見 [`docs/spec-format.md`](./docs/spec-format.md)。

| 條件 | 找什麼 | 種子位元 |
| :--- | :--- | :--- |
| `structure` | 區域內的一座女巫小屋 | 48（檢查生態域時 64） |
| `structure_cluster` | 半徑內 2–4 座女巫小屋或試煉密室 | 48（檢查生態域時 64） |
| `monument_cluster` | 半徑內 4 座海底神殿（等級 2 或 3） | 48（檢查生態域時 64） |
| `nearby_cluster` | 半徑內 2–3 座女巫小屋或海底神殿 | 48（檢查生態域時 64） |
| `low_y_hut` | 深陷洞穴的女巫小屋（`max_avg_y`） | 64 |
| `biomes_present` | 圓形範圍內出現所有指定生態域 | 64 |
| `fortress_crossroads` | 相連且十字路口多的地獄要塞 | 48（指定生態域時 64） |
| `slime_cluster` | 史萊姆區塊多的掛機點 | 48 |
| `geode_cluster` | 紫水晶晶洞多的掛機點 | 64 |
| `biome_disc` | 單一生態域的大範圍區域（主世界或地獄） | 64 |

指令：

| 指令 | 用途 |
| :--- | :--- |
| `check` | 檢查條件檔或預設 |
| `search` | 在種子範圍、結構種子範圍或種子檔中找符合的種子 |
| `locate` | 列出單一種子上符合的位置 |
| `presets` | 列出內建預設（`god-seed`、`quad-witch`、`quad-monument`、`quad-trial`、`fortress-ssv`、`low-y-hut`） |
| `scout` | 在已知種子上跑 `caves`、`veins`、`biomes`、`calcite` 或 `all` |
| `pool` | `quad-huts`、`monument-quads`、`trial-quads`、`join`、`seeds` |
| `rank` | 為 JSONL 結果評分排名 |
| `biome` | 查單一方塊的生態域 |
| `map` | 把主世界生態域地圖輸出成 PNG |
| `tui` | 終端機地圖瀏覽器 |

若結果用到尚未與遊戲逐位元比對的機制，會附上 `unverified` 清單（例如 `surface`、`carvers`、`voronoi`）。

## 運作方式

由數個小 crate 組成的 Rust workspace：

| Crate | 負責 |
| :--- | :--- |
| `mcrng` | Java 亂數、Xoroshiro、噪聲、結構放置 |
| `biome` | 主世界氣候與生態域查詢 |
| `nether` | 地獄生態域與要塞結構件 |
| `lowy` | 1.21.x 地形、洞穴、含水層、礦脈 |
| `spec` | TOML 條件檔解析與驗證 |
| `engine` | 搜尋、定位、種子池、探勘 |
| `map`, `tui` | 生態域地圖圖片與終端機瀏覽器 |
| `mc-seed-finder` | 命令列工具（`crates/cli`） |

搜尋逐層縮小範圍，便宜的檢查先跑：

1. **L0**：48-bit 結構種子池（`.bin`）。
2. **L1**：合併兩個種子池。
3. **L2**：在完整 64-bit 種子上檢查生態域。
4. **L3**：地形檢查（低 Y 女巫小屋、掛機刷怪空間）。
5. **L4**：為留下的種子排名。
6. **L5**（選用）：在你自備的本機 Java 伺服器上確認。

詳見 [`docs/architecture.md`](./docs/architecture.md)。

## 安裝與快速開始

平台：macOS、Linux 與 Windows（x86_64）。

需要 Rust 1.91 以上。

```sh
git clone https://github.com/ronxzhrr/mc-seed-finder.git
cd mc-seed-finder
cargo build --release --locked
```

執行檔在 `target/release/mc-seed-finder`（Windows 為 `target\release\mc-seed-finder.exe`）。若要在 Windows 使用選用的桌面控制面板（需安裝含 Tk 的 Python 3.10+ 並加入 `PATH`），可執行 `tools\control\build-windows.cmd` 後啟動 `target\release\SeedFinder.exe`。

Apple silicon Mac 可從 [Releases](https://github.com/ronxzhrr/mc-seed-finder/releases) 頁面下載 `SeedFinder-<版本>-macos-arm64.dmg`，桌面控制面板不需 Python 或 Rust。把 `SeedFinder.app` 拖進「應用程式」。App 未經 Apple 公證，macOS 會擋下，請先執行一次 `xattr -dr com.apple.quarantine /Applications/SeedFinder.app`。結果寫到 `~/SeedFinder`。自行建置：`cargo build --release --locked`、`bash tools/metal/build.sh`（GPU 輔助程式），再執行 `tools/control/build-macos-app.sh <python-build-standalone 目錄> target/release SeedFinder.app`。控制面板的「種子地圖」分頁會顯示任一 seed 的生態域地圖，並標出命中結構的位置。滑鼠移到地圖上會顯示該處的生態域名稱，旁邊有可見範圍內生態域的圖例，勾掉「顯示結構」可隱藏結構標記。

```sh
mc-seed-finder presets
mc-seed-finder search --preset quad-witch --matches --top 5
mc-seed-finder locate examples/fortress-ssv.toml --seed 0
mc-seed-finder scout all --seed 0 --version 1.21.4
```

更多範例條件檔：[`examples/`](./examples/)。

## 開發

```sh
cargo fmt --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked
```

- 測試離線執行，使用 repo 內附的 fixture，不需要其他 repo。
- 重新產生 fixture（選用）：把 `CUBIOMES_DIR` 和 `LOWY_ORACLE_DIR` 指向[授權與致謝](#授權與致謝)中兩個專案的本機 checkout。
- GPU 輔助程式（選用）：`bash tools/metal/build.sh`（macOS）、`bash tools/cuda/build.sh`（Linux，需要 `nvcc`），或 `tools\cuda\build.cmd`（Windows，需要 `nvcc`）。

規則、commit 格式與相依套件政策：[`CONTRIBUTING.md`](./CONTRIBUTING.md)。

## 授權與致謝

以 [MIT License](./LICENSE) 授權。

本專案部分內容移植自以下 MIT 授權專案，其聲明保留在 [`THIRD_PARTY_NOTICES.md`](./THIRD_PARTY_NOTICES.md) 與各 crate 的 `LICENSE-*` 檔：

- [cubiomes](https://github.com/Cubitect/cubiomes)，作者 Cubitect，移植自 [xpple/cubiomes](https://github.com/xpple/cubiomes) fork 的 `c46948910d`：噪聲、生態域、地獄要塞、礦脈、海底神殿、晶洞、試煉密室。
- [LowYSwampHutFinderBase](https://github.com/M33Galaxy/LowYSwampHutFinderBase)，作者 M33Galaxy 與 SunnySlopes，版本 `89df28b`：1.21 噪聲模式與低 Y 女巫小屋地形檢查。

使用的 Rust crate：`rayon`、`serde`、`serde_json`、`toml`、`png`、`libc`（Unix）及其相依套件，皆為寬鬆授權。

結構參考筆記：[`docs/ref/README.md`](./docs/ref/README.md)。

## 免責聲明

- 本軟體**依「現狀」提供，不附任何形式的擔保**。作者與貢獻者對使用本軟體所產生的任何主張、損害或損失概不負責。詳見 [`LICENSE`](./LICENSE)。
- 結果可能有誤。部分機制標為 `unverified`。使用種子前請務必先在遊戲中確認。
- 作者不對世界遺失、遊戲或運算時間浪費、長時間 CPU/GPU 運算造成的硬體負載，或資料遺失負責。
- **非 Minecraft 官方產品，未經 Mojang 或 Microsoft 核准，亦與其無關。** Minecraft 為 Mojang 的商標。本專案不含任何 Minecraft 程式碼或素材。
- `tools/stagec/` 的選用伺服器驗證不會附帶、下載或散布 Minecraft。伺服器 `.jar` 由你自備，Minecraft EULA 由你自行同意（`--accept-eula`）。
- 在任何伺服器或社群使用這些結果時，請遵守其規則。作者不對你如何使用負責。
- 若中英文版本有出入，以英文版 [`README.md`](./README.md) 及 [`LICENSE`](./LICENSE) 為準。
