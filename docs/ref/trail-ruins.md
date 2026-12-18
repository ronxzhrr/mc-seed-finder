# Trail Ruins（古蹟廢墟）

- **維度**：主世界（Overworld，多數埋藏於地下，僅塔頂露出地表）
- **適用版本**：Java 1.20 ～ 1.21.x / 26.x
- **放置規則**：`RandomSpread` — `spacing = 34`, `separation = 8`, `salt = 83469867`, `linear`
- **群系條件**：`taiga`、`snowy_taiga`、`old_growth_pine_taiga`、`old_growth_spruce_taiga`、`old_growth_birch_forest`、`jungle`
- **Seed 位元**：放置 48-bit；群系 64-bit；Jigsaw 展開（`size = 7`）

## Piece 與 Jigsaw 結構池清單

古蹟廢墟為埋藏式 **Jigsaw 結構**（`data/minecraft/worldgen/template_pool/trail_ruins/`）：

| 結構池分類 | 主要 Piece 模板 | 關鍵內容 |
| :--- | :--- | :--- |
| **`tower`**（主塔起點） | `tower_1..5` + `tower_top_1..5` | 唯一常露出地表的標記建築，向下連接整條地下街道 |
| **`roads`**（主幹道） | `road_section_1..4`, `road_end_1`, `road_spacer_1` | 礫石／泥磚主幹道，穿插大量**可疑的礫石（Suspicious Gravel）** |
| **`buildings`**（地下建築群） | `one_room_1..5`、`group_room_1..5`、`group_hall_1..5`、`group_full_1..5`、`group_lower_1..5`（鐵匠坊、陶藝室、住屋、大廳等） | 集中生成**可疑的礫石**（共 4 種專屬盔甲紋樣：雇主/籌集者/塑形者/旅人、Relic 唱片、陶片） |
| **`decor`** | `decor_1..7` | 路邊裝飾與補塊 |

## 對 `mc-seed-finder` 的意義

- 屬於收集／考古型結構，一般非生電核心；若做全收集種子可只看距離出生點最近的一座（不需展開 Jigsaw）。
