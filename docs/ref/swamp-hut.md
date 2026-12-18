# Swamp Hut（女巫小屋）

- **維度**：主世界（Overworld）
- **適用版本**：Java 1.20 ～ 1.21.x / 26.x
- **放置規則**：`RandomSpread` — `spacing = 32`, `separation = 8`, `salt = 14357620`, `linear`
- **群系條件**：`swamp`
- **Seed 位元**：放置 48-bit；群系與低 Y 地形（洞穴 + 含水層）64-bit

## Piece 清單

女巫小屋為 **單一固定結構件（Single Piece）**，無子結構分支。

| Piece 名稱 | 尺寸 (X × Y × Z) | 數量 | 關鍵內容 |
| :--- | :--- | :--- | :--- |
| `SwampHutPiece`（小屋本體） | **7 × 7 × 9**（依朝向為 `7×9` 或 `9×7`，含高架木柱向下延伸至地面） | 固定 1 | 1 隻女巫 + 1 隻黑貓、煉藥鍋、工作台、花盆 |

## 生成與刷怪邊界盒規則

- **刷怪範圍（Structure Bounding Box）**：寬 `7 × 9`（依隨機 4 方向旋轉）、高 `7` 格，箱內僅生成女巫（無其他敵對生物）。
- **地板高度 `minY`**：取小屋 63 格（`7 × 9`）地基的 `MOTION_BLOCKING_NO_LEAVES` 平均地表高度（原版 `updateAverageGroundHeight`）；**1.19.3+ 低 Y 女巫塔**仰賴洞穴切開地表且未於 `y = 62` 全淹水，可下沉至 `Y = -40 ～ -59`（`-56` 以下遇熔岩）。

## 對 `mc-seed-finder` 的意義

- **4 連女巫（Quad Hut）**：單一 24–128 AFK 球殼內最多 **4 座**，最大有效刷怪體積 `4 × (7 × 7 × 9) = 1,764` 格。可用 `engine::quad`（`low20` + `move_to`）於 48-bit 直接反解。
- **低 Y 女巫塔**：透過 `crates/lowy` Phase 1（`erosion` + `cave ladder`）→ Phase 2（63 格 carver + aquifer 高度圖與淹水檢查）精算。
- **參考 Oracle**：`cubiomes`（4 連）、`M33Galaxy/LowYSwampHutFinderBase`（MIT，低 Y）。
