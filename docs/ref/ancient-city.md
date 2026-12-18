# Ancient City（遠古城市）

- **維度**：主世界（Overworld，固定高度 **`Y = -51`**）
- **適用版本**：Java 1.20 ～ 1.21.x / 26.x
- **放置規則**：`RandomSpread` — `spacing = 24`, `separation = 8`, `salt = 20083232`, `linear`
- **群系條件**：`deep_dark`（於 `y = -51` 取樣）
- **Seed 位元**：放置 48-bit；`deep_dark` 群系 64-bit；Jigsaw 佈局以 `size = 7` 展開

## Piece 與 Jigsaw 結構池清單

遠古城市由 `data/minecraft/worldgen/template_pool/ancient_city/` 下的 Jigsaw 結構池組成，圍繞中心傳送門架構向外輻射城牆與建築：

| 結構池分類 | 主要 Piece 模板 | 數量 / 特性 | 關鍵內容 |
| :--- | :--- | :--- | :--- |
| **城市中心 (`city_center/`)** | `city_center_1`, `city_center_2`, `city_center_3` | 每城固定 1（3 種變種等權） | 巨型強化深板岩框（偽傳送門）、**中心下方隱藏紅石密室**（3 變種機關各異）、必有金蘋果箱 |
| **中心圍牆 (`city_center/walls/`)** | `bottom_1..2`, `left`, `right`, `top`, `top_left_corner`, `top_right_corner`, `bottom_left_corner`, `bottom_right_corner` | 圍繞中心固定拼合 | 連接中心與四方主幹道 |
| **城牆與通道 (`walls/`)** | `intact_horizontal_wall_*`, `intact_lshape_wall_*`, `intact_corner_wall_*`, `intact_intersection_wall_*`, `ruined_*` | 大量 | 完整與破損兩種風格，串聯各區建築並附帶走廊羊毛地毯 |
| **入口 (`entrances/`)** | `entrance_connector`, `entrance_path_1..5` | 多條 | 往下延伸至地底洞穴的階梯與拱門 |
| **城內建築 (`structures/`)** | `barracks`（兵營）、`chamber_1..3`（廳堂）、`ice_box_1`（冰屋/雪傀儡實驗室）、`large_pillar_1`、`large_ruin_1`、`medium_pillar_1`、`medium_ruin_1..2`、`sauna_1`、`small_ruin_1..2`、`small_statue`、`tall_ruin_1..4`、`camp_1..3` | 隨機散佈於道路兩側 | **寶箱集中區**（附魔金蘋果、迅捷潛行 III、迴響碎片、靜謐盔甲紋樣）、幽匿尖嘯體與感測體 |
| **幽匿塊 (`sculk/`)** | `sculk_patch` | 隨機覆蓋 | 生成幽匿催發體、感測體與尖嘯體 |

## 生成規則與特性

- **占地極廣**：單座遠古城市水平跨度可達 **200 × 200 格以上**，且因 `spacing = 24, sep = 8`（每區 384 格），在大片 `deep_dark` 山脈底下有機會出現 **2 連～3 連遠古城市**（已知最接近可達 ~163 格甚至部分交疊）。
- **固定高度**：整座城市水平鋪設於 `Y = -51`，不隨地形起伏（但周圍洞穴會切穿外牆）。

## 對 `mc-seed-finder` 的意義

- **高性價比粗篩**：`deep_dark` 僅出現在極低 `erosion` 的高大山脈底下，在 64-bit 階段只驗 `y = -51` 單點即可迅速刷掉絕大多數候選。
- **常見目標**：2～3 連緊密遠古城市（極致附魔金蘋果與資源密度）、或距離主基地最近的城市。
- **參考 Oracle**：目前開源界無主流 C/Rust 遠古城市完整 Jigsaw oracle，未來可直接共用 R5 通用 Jigsaw 引擎讀取官方 1.21 data pack。
