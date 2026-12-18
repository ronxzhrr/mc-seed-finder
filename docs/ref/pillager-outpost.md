# Pillager Outpost（掠奪者前哨站）

- **維度**：主世界（Overworld）
- **適用版本**：Java 1.20 ～ 1.21.x / 26.x
- **放置規則**：`RandomSpread` — `spacing = 32`, `separation = 8`, `salt = 165745296`, `linear`
- **額外 48-bit 過濾**：
  1. `nextInt(5) == 0`（直接淘汰 **80%** 候選區域）
  2. 周圍半徑 **10 區塊**內不得存在村莊（Village）候選位置
- **群系條件**：12 種主世界地表群系（含平原、沙漠、莽原、針葉林、積雪平原、草甸、櫻花林、各種山坡等）
- **Seed 位元**：放置 + `nextInt(5)==0` + 村莊互斥為 48-bit；群系 64-bit

## Piece 與 Jigsaw 結構池清單

掠奪者前哨站為小型 **Jigsaw 結構**（`size = 7`，`data/minecraft/worldgen/template_pool/pillager_outpost/`），中心為固定瞭望塔，周圍最多生成 4 個附屬設施：

| 結構池分類 | Piece 模板名稱 | 數量 | 關鍵內容 |
| :--- | :--- | :--- | :--- |
| **`base_plates`**（起點基底） | `base_plate` | 固定 1 | 承載主塔與四周附屬設施的連接點 |
| **`towers`**（主瞭望塔） | `watchtower` + `watchtower_overgrown`（覆蓋變種） | 固定 1 | 頂層 **1 個戰利品箱**（弩、山羊角、哨兵盔甲紋樣、不祥之瓶相關物資），旗幟與掠奪者刷新中心 |
| **`feature_plates`** + **`features`**（週邊附屬設施） | • `feature_cage1` / `feature_cage2`（木牢籠）<br>• `feature_cage_with_allays`（悅靈牢籠）<br>• `feature_tent1` / `feature_tent2`（帳篷）<br>• `feature_logs`（原木堆）<br>• `feature_targets`（箭靶假人） | 隨機 0～4 個 | 牢籠內隨機生成 **鐵傀儡** 或 **悅靈（Allay）** |

## 生成與刷怪邊界盒規則

- **掠奪者刷怪範圍**：以瞭望塔中心為準的 **72 × 54 × 72** 大立方區域內持續刷新掠奪者（含旗幟隊長 → 1.21 起掉落**不祥之瓶 Ominous Bottle**）。
- 與女巫塔共用 **`spacing = 32`** 區域網格。

## 對 `mc-seed-finder` 的意義

- **高生電聯動價值**：掠奪者前哨站緊鄰 4 連女巫塔（或近出生點）可一站式兼顧不祥之瓶／襲擊塔與女巫塔。
- **極便宜的 48-bit 篩選**：光 `nextInt(5) == 0` 就能砍掉 80%，非常適合當作低成本的附加篩選或加分項。
