# End City（終界城）

- **維度**：終界（The End，外島 `distance >= 1000` 格）
- **適用版本**：Java 1.20 ～ 1.21.x / 26.x
- **放置規則**：`RandomSpread` — `spacing = 20`, `separation = 11`, `salt = 10387313`, **`triangular`**
- **群系與地形條件**：`end_midlands`、`end_highlands`，且 `isViableEndCityTerrain`（四角地表高度最低點 ≥ 60）
- **Seed 位元**：**終界地形噪音與 Piece 生成於 cubiomes 皆僅讀低 48-bit（`setEndSeed`）**（待移植時實機驗證確認，若成立則整條終界城管線皆可在 48-bit 跑完！）

## Piece 清單（`EndCityPieces.java` 遞迴 NBT 模板系統）

終界城由 `data/minecraft/structure/end_city/` 的固定 NBT 模組遞迴拼裝（最大深度 **8**，單城最多約 421 個 piece）：

### 1. 主建築樓層（House Tower）
| Piece 模板名稱 | 尺寸約略 | 功能與關鍵內容 |
| :--- | :--- | :--- |
| `base_floor` / `base_roof` | 9 × 4 × 9 | 1 樓入口基底與封頂 |
| `second_floor_1` / `second_floor_2` / `second_roof` | 11 × 8 × 11 | 2 樓房間（`second_floor_2` 帶旗幟與界伏蚌） |
| `third_floor_1` / `third_floor_2` / `third_floor_b` / `third_floor_c` / `third_roof` | 13 × 8 × 13 | 3 樓大廳；**`third_floor_c` 為核心寶藏房（雙普通箱 + 1 終界箱）** |

### 2. 塔樓系統（Small Tower & Fat Tower）
| Piece 模板名稱 | 角色與特性 | 關鍵內容 |
| :--- | :--- | :--- |
| `tower_base` / `tower_piece` / `tower_top` | 細高螺旋階梯塔（5×5 水平） | 串聯高層與向外延伸橋樑（每面 50% 機率長橋） |
| `fat_tower_base` / `fat_tower_middle` / `fat_tower_top` | 巨型雙螺旋塔（13×13 水平） | 頂層 `fat_tower_top` 含**雙寶箱**與多隻界伏蚌，四面皆可延伸橋樑 |

### 3. 橋樑與終界船（Bridge & End Ship）
| Piece 模板名稱 | 機率 / 限制 | 關鍵內容 |
| :--- | :--- | :--- |
| `bridge_piece` / `bridge_gentle_stairs` / `bridge_steep_stairs` / `bridge_end` | 塔樓各面 50% 分支 | 連接不同塔樓或通往空中碼頭拱門 |
| **`ship`（終界船）** | 每座獨立碼頭橋 **12.5%（1/8）**，**每城最多 1 艘**（實測整城帶船率約 20%～62%） | 寬約 12 × 高約 23 × 長約 28：**1 對鞘翅（Elytra）**、**1 顆龍頭（Dragon Head）**、釀造台（2 瓶瞬間治療 II）、2 個高階寶箱、3 隻界伏蚌 |

## 對 `mc-seed-finder` 的意義

- **最佳化評分**：結合 [end-gateway.md](./end-gateway.md)，找**第一道連出的外島折躍門旁緊鄰多座帶 `ship` 的大終界城**（高界伏蚌數量 + 速拿多對鞘翅）。
- **參考 Oracle**：`cubiomes` `getEndCityPieces`（MIT，可直接檢測 `END_SHIP` piece）。
