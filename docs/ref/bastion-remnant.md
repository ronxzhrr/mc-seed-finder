# Bastion Remnant（堡壘遺跡）

- **維度**：地獄（Nether）
- **適用版本**：Java 1.20 ～ 1.21.x / 26.x
- **放置規則**：與地獄堡壘共享 `nether_complexes` — `spacing = 27`, `separation = 4`, `salt = 30084232`, `linear`；`nextInt(5) >= 2`（60%）
- **群系條件**：`nether_wastes`、`crimson_forest`、`warped_forest`、`soul_sand_valley`（**排除 `basalt_deltas`**，落入玄武岩三角洲則改生為地獄堡壘）
- **Seed 位元**：位置、roll 與 4 大變種抽取為 48-bit；地獄群系 64-bit

## Piece 與 4 大變種結構池（Jigsaw，`size = 6`）

堡壘遺跡起始池 `minecraft:bastion/starts` 從以下 **4 種等權（各 25%）變種**中擇一展開（`data/minecraft/worldgen/template_pool/bastion/`）：

| 變種 (`starts`) | 主要子池與 Piece 結構 | 關鍵內容與生電／資源價值 |
| :--- | :--- | :--- |
| **`treasure`**（寶藏室） | `bastion/treasure/starters`、`bastion/treasure/bases`、`bastion/treasure/ramparts`、`bastion/treasure/roofs`、`bastion/treasure/brains`、`bastion/treasure/walls`、`bastion/treasure/connectors` | **最高價值變種**：中央熔岩池 + **1 座岩漿怪生怪籠（Magma Cube Spawner）** + 底部**巨型金塊堆** + 寶藏箱（**100% 含獄髓升級鍛造模板**、Pigstep 唱片、鑽裝） |
| **`housing_units`**（居住區） | `bastion/units/base`、`bastion/units/pathways`、`bastion/units/wall_units`、`bastion/units/edge_wall_units`、`bastion/units/ramparts`、`bastion/units/stages` | 中央地獄疙瘩庭院 + 多層城牆（含著名**三連寶箱斜坡**）+ 牆角藏大量金塊 |
| **`hoglin_stable`**（豬布獸廄） | `bastion/hoglin_stable/origin`、`starting_pieces`、`large_stables`、`small_stables`、`posts`、`ramparts`、`walls` | 多層豬布獸圍欄、大量活體豬布獸、雙箱廄舍與藏金塊 |
| **`bridge`**（橋樑） | `bastion/bridge/start`、`bridge_pieces`、`legs`、`walls`、`ramparts`、`connectors` | 標誌性豬靈頭像大橋、多處隱藏單／雙寶箱與橋底金塊 |
| **共用元件** | `bastion/mobs/piglin`、`piglin_melee`（豬靈蠻兵）、`hoglin`、`bastion/blocks/gold` | 豬靈蠻兵（不重生）、金塊堆疊模組 |

## 對 `mc-seed-finder` 的意義

- 4 變種抽取屬於 48-bit（權重相等各 25%）；若找「近基地寶藏堡壘（快速拿獄髓模板 + 岩漿怪籠）」可在 48-bit 先濾出 `treasure`，再於 64-bit 確認 `!= basalt_deltas`。
- 注意：若目標是「雙地獄堡壘重疊」，鄰近區域若抽中合法堡壘遺跡會搶走該區域槽位，因此 `nether_complexes` 必須先判別堡壘遺跡是否有效。
