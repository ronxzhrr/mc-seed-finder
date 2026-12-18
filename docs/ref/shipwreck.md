# Shipwreck（沉船）

- **維度**：主世界（Overworld）
- **適用版本**：Java 1.20 ～ 1.21.x / 26.x
- **放置規則**：`RandomSpread` — `spacing = 24`, `separation = 4`, `salt = 165745295`, `linear`
- **群系條件**：所有海洋與沙灘（`beach`、`snowy_beach` 產生「擱淺沉船 `shipwreck_beached`」）
- **Seed 位元**：放置與船型模板 48-bit；群系 64-bit

## Piece 清單（單件 NBT 模板）

每座沉船從 `data/minecraft/structure/shipwreck/` 的 **20 種姿態 × 破損模板**中隨機抽 1 個：

| 姿態分類 | 模板變種 | 寶箱數量 | 關鍵內容 |
| :--- | :--- | :---: | :--- |
| **直立（`rightsideup`）** | `full`, `full_degraded`, `front_half`, `back_half`（及其破損版） | 1 ～ 3 | **藏寶圖箱（Map Chest）**、補給箱（Supply）、寶藏箱（Treasure，含鐵／金／鑽石／海岸盔甲紋樣） |
| **側翻（`sideways`）** | `full`, `front_half`, `back_half`（及其破損版） | 1 ～ 3 | 同上（半船缺對應區箱子） |
| **倒扣（`upsidedown`）** | `full`, `front_half`, `back_half`（及其破損版） | 1 ～ 3 | 同上 |
| **含桅杆完整船（`with_mast`）** | `with_mast`, `with_mast_degraded` | **固定 3** | 完整 3 箱全齊 |

## 對 `mc-seed-finder` 的意義

- 極常見（`spacing = 24`），僅在速通或開局體驗評分（出生點旁完整 3 箱沉船）時需要考慮，不列入神種核心門檻。
