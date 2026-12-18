# Ruined Portal（廢棄傳送門）

- **維度**：主世界（Overworld）與地獄（Nether）
- **適用版本**：Java 1.20 ～ 1.21.x / 26.x
- **放置規則**：
  - 主世界：`RandomSpread` — `spacing = 40`, `separation = 15`, `salt = 34222645`, `linear`
  - 地獄：`RandomSpread` — `spacing = 25`, `separation = 10`, `salt = 34222645`, `linear`
- **群系條件**：全群系（依群系決定地表、半埋、地下、氣穴、水下或地獄變種）
- **Seed 位元**：放置 48-bit；群系變種（是否地下／氣穴）64-bit

## Piece 清單（NBT 單件模板）

每座廢棄傳送門從以下 **13 個固定 NBT 模板**（`data/minecraft/structure/ruined_portal/`）中擇一生成（先以 **5% 機率**判定是否為巨型，其餘 95% 為普通）：

| 模板類別 | Piece 名稱 | 機率 | 關鍵內容 |
| :--- | :--- | :---: | :--- |
| **普通傳送門** | `portal_1` ～ `portal_10`（10 種不同破損與高度變種） | 95%（各約 9.5%） | 1 個戰利品箱（金裝/金工具/火焰彈/打火石/金蘋果/黑曜石）+ 1～2 塊金塊 + 黑曜石/哭泣黑曜石框 |
| **巨型傳送門** | `giant_portal_1`, `giant_portal_2`, `giant_portal_3`（3 種巨型結構） | **5%** | 巨型黑曜石框 + 更多金塊（最多 4～6 塊）+ 1 個戰利品箱 |

## 生成規則與特性

- **7 種群系擺放模式**：`standard`（地表/50% 地下）、`desert`（半埋沙中）、`jungle`（長藤蔓）、`swamp`（沼澤）、`mountain`（山頂或氣穴 `airpocket`）、`ocean`（海底）、`nether`（地獄，多帶熔岩）。
- **完整可點火（Completable）**：框架缺口與哭泣黑曜石替換由結構處理器隨機決定，若沒有哭泣黑曜石佔住內框且寶箱內有足夠黑曜石＋打火石/火焰彈，即可直接點亮進地獄。

## 對 `mc-seed-finder` 的意義

- 主要作為出生點開局體驗加分項（巨型 `giant_portal` + 近出生點 + 地表暴露）。
- 48-bit 即可先算出位置，64-bit `getVariant` 判別巨型與是否地下埋藏。
