# Jungle Temple（叢林神廟）

- **維度**：主世界（Overworld）
- **適用版本**：Java 1.20 ～ 1.21.x / 26.x
- **放置規則**：`RandomSpread` — `spacing = 32`, `separation = 8`, `salt = 14357619`, `linear`
- **群系條件**：`jungle`、`bamboo_jungle`（cubiomes 於 `y = 319` 驗證）
- **Seed 位元**：放置 48-bit；群系 64-bit

## Piece 清單

| Piece 名稱 | 尺寸 (X × Y × Z) | 數量 | 關鍵內容 |
| :--- | :--- | :--- | :--- |
| `JungleTemplePiece`（神廟本體） | **12 × 10 × 15** | 固定 1 | 3 層結構（地上 2 層 + 地下 1 層）：**2 個戰利品箱**（含荒野盔甲紋樣、竹子、鑽石／綠寶石）、2 個絆線發射器陷阱、3 個拉桿紅石活塞機關（含黏性活塞與紅石中繼器） |

## 對 `mc-seed-finder` 的意義

- 早期免費黏性活塞與盔甲紋樣來源；與女巫塔同為 `spacing = 32` 區域網格。
- 注意：`cubiomes` 舊版曾有叢林神廟群系名稱檢查 bug（移植實作 R3 群系表時務必使用本專案自己的版本群系 ID）。
