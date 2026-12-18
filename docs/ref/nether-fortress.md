# Nether Fortress（地獄堡壘）

- **維度**：地獄（Nether）
- **適用版本**：Java 1.20 ～ 1.21.x / 26.x（Piece 生成自 1.16+ 無版本分支）
- **放置規則**：與堡壘遺跡共享 `nether_complexes` — `RandomSpread` `spacing = 27`, `separation = 4`, `salt = 30084232`, `linear`
- **結構判定（1.18+）**：區域內以 `chunkGenerateRnd` 抽 `nextInt(5)`，`< 2`（40%）為堡壘、`>= 2`（60%）為堡壘遺跡；若堡壘遺跡落在 `basalt_deltas` 失敗，該區域仍會轉生為地獄堡壘
- **群系條件**：地獄 5 種群系皆可生成（絕不因群系失敗）；生電極品條件通常要求周圍半徑 128 格為 **`soul_sand_valley`**（免清空防刷怪）
- **Seed 位元**：區域放置、roll 與全部 Piece 邊界盒皆為 **48-bit**；地獄群系為 **64-bit**

## Piece 清單（`NetherFortressPieces.java` / `cubiomes` `features/fortress.c`）

尺寸皆為含兩端方塊之精確包圍盒大小（對照 `.worktrees/fortress/tests/fixtures/fortress/pieces.tsv` 實測驗證），起點固定位於 `(cx*16 + 2, 64, cz*16 + 2)`，整座堡壘最後整體隨機平移至 `Y = 48 .. 70`、水平最大延伸距起點 `±112` 格。

### 1. 起點與封口件

| `cubiomes` ID | 名稱（cubiomes / Java） | 尺寸 (X × Y × Z) | 權重 | 上限 | 關鍵內容與生電意義 |
| :---: | :--- | :--- | :---: | :---: | :--- |
| `0` | **`FORTRESS_START`** / `StartPiece` | **19 × 10 × 19** | — | 固定 1 | **大型露天十字路口（必算入大十字）**；與 `BRIDGE_CROSSING` 造型完全相同 |
| `14` | `BRIDGE_END` / `BridgeEndFiller` | 5 × 10 × 8 | — | — | 橋樑末端破損斷橋封口 |

### 2. 橋樑系統（`BRIDGE_PIECE_WEIGHTS`）

| `cubiomes` ID | 名稱（cubiomes / Java） | 尺寸 (X × Y × Z) | 權重 | 上限 | 連生 (`allowInRow`) | 關鍵內容與生電意義 |
| :---: | :--- | :--- | :---: | :---: | :---: | :--- |
| `1` | `BRIDGE_STRAIGHT` / `BridgeStraight` | 5 × 10 × 19 | 30 | 無上限 | 是 | 橋樑直段；常夾在兩座大十字之間（造成兩中心相距 38 格） |
| `2` | **`BRIDGE_CROSSING`** / `BridgeCrossing` | **19 × 10 × 19** | 10 | **4** | 否 | **大型露天十字路口（凋靈塔主力，361 格/層）**；實測 162/162 座堡壘皆刷滿 4 個 |
| `3` | `BRIDGE_FORTIFIED_CROSSING` / `RoomCrossing` | 7 × 9 × 7 | 10 | 4 | 否 | 有頂拱門小十字（49 格/層）；**不算大十字**，可計入總刷怪面積 |
| `4` | `BRIDGE_STAIRS` / `StairsRoom` | 7 × 11 × 7 | 10 | 3 | 否 | 橋上旋轉樓梯小塔 |
| `5` | **`BRIDGE_SPAWNER`** / `MonsterThrone` | **7 × 8 × 9** | 5 | **2** | 否 | **烈焰人生怪籠平台**（約 99% 堡壘刷滿 2 座；兩座距離 ≤ 32 格可單點雙掛！） |
| `6` | `BRIDGE_CORRIDOR_ENTRANCE` / `CastleEntrance` | 13 × 14 × 13 | 5 | 1 | 否 | 熔岩井大廳，連結橋樑區與室內走廊區的唯一入口 |

### 3. 室內走廊系統（`CASTLE_PIECE_WEIGHTS`）

| `cubiomes` ID | 名稱（cubiomes / Java） | 尺寸 (X × Y × Z) | 權重 | 上限 | 連生 (`allowInRow`) | 關鍵內容與生電意義 |
| :---: | :--- | :--- | :---: | :---: | :---: | :--- |
| `7` | `CORRIDOR_STRAIGHT` / `CastleSmallCorridorPiece` | 5 × 7 × 5 | 25 | 無上限 | 是 | 室內直廊 |
| `8` | `CORRIDOR_CROSSING` / `CastleSmallCorridorCrossingPiece` | 5 × 7 × 5 | 15 | 5 | 否 | 室內小十字（25 格/層，**不算大十字**） |
| `9` | `CORRIDOR_TURN_RIGHT` / `CastleSmallCorridorRightTurnPiece` | 5 × 7 × 5 | 5 | 10 | 否 | 右轉走廊（1/3 機率生成戰利品箱） |
| `10` | `CORRIDOR_TURN_LEFT` / `CastleSmallCorridorLeftTurnPiece` | 5 × 7 × 5 | 5 | 10 | 否 | 左轉走廊（1/3 機率生成戰利品箱） |
| `11` | `CORRIDOR_STAIRS` / `CastleCorridorStairsPiece` | 5 × 14 × 10 | 10 | 3 | 是 | 室內長階梯 |
| `12` | `CORRIDOR_T_BALCONY` / `CastleCorridorTBalconyPiece` | 9 × 7 × 9 | 7 | 2 | 否 | 室內 T 字陽台 |
| `13` | `CORRIDOR_NETHER_WART` / `CastleStalkRoom` | 13 × 14 × 13 | 5 | 2 | 否 | 雙層地獄疙瘩種植樓梯房（必帶地獄疙瘩與靈魂沙） |

## 刷怪與本專案規格

- **1.21 `fortress.json` 刷怪框**：`bounding_box = "piece"`，僅結構件邊界盒內具堡壘專屬刷怪表（凋靈骷髏、烈焰人、骷髏、岩漿怪）。
- **大十字定義**：`FORTRESS_START`（1）+ `BRIDGE_CROSSING`（最多 4），單座堡壘上限 **5 個**；若相鄰兩座堡壘任一 piece 邊界盒相接或重疊（joined），合併群上限可達 **6 ～ 10 個**。
- **篩選順序**：48-bit 區域 roll → 48-bit `getFortressPieces` 計算相鄰大十字群／Piece 面積／雙烈焰人距離 → 64-bit 驗證 `soul_sand_valley` 包圍。
- **參考 Oracle**：`xpple/cubiomes` `features/fortress.c`（MIT）。
