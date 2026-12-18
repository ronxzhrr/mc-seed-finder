# Ocean Ruin（海底廢墟）

- **維度**：主世界（Overworld）
- **適用版本**：Java 1.20 ～ 1.21.x / 26.x
- **放置規則**：`RandomSpread` — `spacing = 20`, `separation = 8`, `salt = 14357621`, `linear`
- **群系條件**：所有海洋群系（冷水海洋生成石磚 `cold` 變種；暖水海洋生成砂岩 `warm` 變種）
- **Seed 位元**：放置與聚落組成 48-bit；冷/暖變種 64-bit

## Piece 清單（小型聚落模板組合）

每處海底廢墟由 **1 座主建築**（90% 機率另加 **3～7 座小型周邊廢墟**形成聚落）組成，取自 `data/minecraft/structure/underwater_ruin/`：

| 變種分類 | Piece 模板 | 關鍵內容 |
| :--- | :--- | :--- |
| **冷水石磚 (`cold`)** | `big_brick_1..3`, `big_cracked_1..3`, `big_mossy_1..3`, `brick_1..8`, `cracked_1..8`, `mossy_1..8` | 溺屍生成、戰利品箱（藏寶圖、釣竿）；1.20+ 帶**可疑的礫石**（寒帶考古：鐵斧、陶片） |
| **暖水砂岩 (`warm`)** | `big_warm_4..7`, `warm_1..8` | 溺屍、戰利品箱；1.20+ 帶**可疑的沙**（唯一**嗅探獸蛋 Sniffer Egg** 來源！） |

## 對 `mc-seed-finder` 的意義

- 非常常見（`spacing = 20`），僅暖海廢墟有「嗅探獸蛋」全收集價值，不需作為獨立搜尋瓶頸。
