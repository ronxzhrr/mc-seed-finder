# Trial Chambers（試煉密室）

- **維度**：主世界（Overworld，深板岩層 `Y = -40 .. -20`）
- **適用版本**：Java 1.21+（注意 **1.21.2 變更過 Jigsaw 佈局與池內容**）
- **放置規則**：`RandomSpread` — `spacing = 34`, `separation = 12`, `salt = 94251327`, `linear`
- **群系條件**：全主世界群系皆可生成，僅排除 `deep_dark`
- **Seed 位元**：放置 48-bit；群系（`!= deep_dark`）64-bit；Jigsaw 展開使用 `setLargeFeatureSeed`（待於 1.21.x 實證確認是否嚴格僅依賴低 48-bit）

## Piece 與 Jigsaw 結構池清單

試煉密室為原版最深、最複雜的 **Jigsaw 結構**（`size = 20`，引擎深度上限），由 `data/minecraft/worldgen/template_pool/trial_chambers/` 下多個模組池組合，並透過 `pool_aliases` 隨機指派該座密室的生怪種類（近戰／小型近戰／遠程）：

| 結構池分類（Template Pool） | 主要子池與代表 Piece | 功能與生電價值 |
| :--- | :--- | :--- |
| **入口與起點** | `corridor/end_1..2`, `corridor/entrance_1..3` | 結構起始節點與樓梯入口 |
| **主走廊骨幹** | `corridor`（`first_plate`, `second_plate`, `straight_1..8`, `intersection_1..3`, `atrium_1`） | 串聯所有戰鬥大廳與交叉口；附帶走廊儲物桶、補水井與裝飾 |
| **走廊附屬模組** | `corridors/addon/lower`, `corridors/addon/middle`, `corridors/addon/upper` | 掛載於走廊兩側的**寶庫（Vault）**、**不祥寶庫（Ominous Vault）**、發射器陷阱、補給箱與床位 |
| **戰鬥大廳外殼** | `chamber/assembly`（`chamber_1`, `chamber_2`, `chamber_4`, `chamber_8`, `eruption`, `pedestal`, `slanted` 等） | 核心多層大型戰鬥房；每座大廳固定配置多座試煉生怪磚與高台 |
| **大廳附屬與封口** | `chamber/addon`（橋樑、高台、柱子、樓梯）、`chamber/end` | 改變大廳內部動線與可到達性 |
| **中庭（Atrium）** | `atrium`（雙層開放中庭、`atrium_1` 等） | 大型垂直挑空樞紐，常帶高處不祥寶庫 |
| **生怪磚池（Pool Aliases）** | `spawner/melee/*`（殭屍/屍殼/蜘蛛）、`spawner/small_melee/*`（史萊姆/洞穴蜘蛛/蠹魚/幼年殭屍）、`spawner/ranged/*`（骷髏/流浪者/沼骸）、`spawner/breeze/*`（旋風人） | 透過 `pool_aliases` 在整座密室層級統一綁定生怪種類；旋風人為重錘核心（風彈／旋風棒）來源 |
| **寶庫與陷阱** | `dispensers/chamber`, `decor`, `reward/*` | 寶庫（普通鑰匙）與不祥寶庫（不祥鑰匙 → 重核 Heavy Core） |

## 生成與觸發機制

- **生怪磚觸發半徑**：試煉生怪磚（Trial Spawner）在玩家進入 **14 格內且具視線** 時激活（與女巫/守衛的 128 格刷怪球完全不同）。
- **重疊與 4 連密室**：`spacing = 34, sep = 12`，相鄰區域原點最小距離可達 `12` 區塊（192 格），加上單座密室本身可延展 80～120+ 格，**4 座緊密聚類（`r ≤ 300`）可讓大量房間緊鄰甚至交錯**，已知極品案例達 **83 生怪磚 + 83 寶庫**。
- **版本差異**：1.21.2 調整了部分走廊與入口模板（例如走廊床位、房間連接權重），因此 1.21.1 與 1.21.4 的 Jigsaw 結果必須分開驗證。

## 對 `mc-seed-finder` 的意義

- **兩階段篩選**：先以 48-bit 找 2×2 緊密聚類（幾何極快），再對通過聚類的 4 座跑 Jigsaw 並做**生怪磚上界剪枝**。
- **雙評分指標**：
  1. 4 座總計 `spawners_total` / `vaults_total` / `ominous_vaults`（總產量）。
  2. `max_spawners_r14`（單點 14 格觸發球內可同時激活的最大生怪磚數，衡量自動化效率）。
- **參考 Oracle**：`xvyz1/Trial-Chamber-Finder`（MIT，單核約 8,000 座/秒）。
