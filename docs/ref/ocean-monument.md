# Ocean Monument（海底神殿）

- **維度**：主世界（Overworld）
- **適用版本**：Java 1.20 ～ 1.21.x / 26.x
- **放置規則**：`RandomSpread` — `spacing = 32`, `separation = 5`, `salt = 10387313`, **`triangular`**（`getLargeStructurePos`，每軸抽兩次取平均）
- **群系條件**：中心點 `deep_ocean`（y = 36），且半徑 29 格內（y = 63）全為海洋／河流群系（`areBiomesViable`）
- **Seed 位元**：放置 48-bit；群系驗證 64-bit；內部房間 48-bit 隨機切分

## Piece 清單

海底神殿外框尺寸固定為 **58 × 23 × 58**（Y 固定於 `39..=61`，另加向下延伸至海底的巨柱），內部以 **8 × 8 × 4** 為基本單元格（Room Unit）切分並由以下模組拼裝：

| Piece / 房間類型 | 單元格尺寸（每格 8×4×8） | 數量 | 關鍵內容 |
| :--- | :--- | :--- | :--- |
| `MonumentBuilding`（外殼與巨柱） | 58 × 23 × 58 整體外框 | 固定 1 | 定義完整守衛者刷怪邊界盒 |
| `EntryRoom`（正門入口大廳） | 1 × 1 × 1（入口區） | 固定 1 | 主入口 |
| `CoreRoom`（寶藏核心室） | **2 × 2 × 2** | 固定 1 | **8 塊金塊**（被暗海磷石包覆） |
| `Penthouse`（頂樓房間） | 頂層專屬 | 固定 1 | **1 隻遠古守衛者** |
| `WingRoom`（左翼／右翼大廳） | 兩側主翼 | 固定 2 | 各含 **1 隻遠古守衛者**（全殿共 3 隻） |
| `SimpleRoom`（1×1 標準房） | 1 × 1 × 1 | 隨機多間 | 迷宮通道；有機會生成**海綿房（Sponge Room）** |
| `SimpleTopRoom`（1×1 頂部房） | 1 × 1 × 1 | 隨機 | 頂部封閉房，常見海綿房來源 |
| `DoubleXRoom` / `DoubleZRoom` | 2 × 1 × 1 / 1 × 1 × 2 | 隨機 | 雙格橫向連通房 |
| `DoubleYRoom` | 1 × 2 × 1 | 隨機 | 雙層挑高房 |
| `DoubleXYRoom` / `DoubleYZRoom` | 2 × 2 × 1 / 1 × 2 × 2 | 隨機 | 四格大房間 |

## 生成與刷怪邊界盒規則

- **守衛者刷怪範圍**：整個外殼的 **58 × 23 × 58**（水平面積 `58 × 58 = 3,364` 格，Y 固定 `39..=61`）內的所有水方塊皆可刷守衛者，**與內部房間切分無關**。
- **海綿房**：並無固定保證生成；每次生成內部迷宮時隨機替換部分 `SimpleRoom` / `SimpleTopRoom`，最多可同時出現 3+ 間，但也可能 0 間。

## 對 `mc-seed-finder` 的意義

- **生電篩選不需展開內部 Piece**，只需看外框 58×23×58 與 AFK 球殼（24–128）交集（4 座上限 `4 × 3,364 = 13,456` 水平格）。
- **無 `low20` 捷徑**（因 triangular 分佈），全 $2^{48}$ 空間僅約 2.8 萬組真 4 連基底；與女巫塔共用 `spacing = 32` 區域網格，可直接走 2D Lattice Spatial Join。
- **參考 Oracle**：`Whisperlyric/MultiMonumentFinder`（MIT）、`SunnySlopes/DoubleMonumentFinderBase`（MIT）、`cubiomes`。
