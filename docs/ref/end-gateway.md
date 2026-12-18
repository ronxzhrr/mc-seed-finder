# End Gateway（終界折躍門）

- **維度**：終界（The End）
- **適用版本**：Java 1.20 ～ 1.21.x / 26.x
- **放置規則**：
  - **主島固定折躍門（20 座）**：位於主島半徑 **96 格**、`Y = 75` 圓環上（每擊殺 1 次終界龍依 48-bit 洗牌順序解鎖 1 座，共 20 座，`getFixedEndGateways`）
  - **外島傳送目標（Linked Outer Gateway）**：依主島折躍門方向向外推算至距原點 **768 ～ 1,280 格** 的外島落點（`getLinkedGatewayPos`）
  - **外島自然折躍門（Return Gateway）**：外島區塊隨機散落生成的返程折躍門（指向主島出生平台）
- **Seed 位元**：20 座解鎖順序與外島落點皆可由 48-bit 計算（地形落點確認高度）

## Piece 清單

| Piece 名稱 | 尺寸 (X × Y × Z) | 數量 | 關鍵內容 |
| :--- | :--- | :--- | :--- |
| `EndGatewayFeature`（折躍門本體） | **3 × 5 × 3**（基岩菱形框架 + 中央 1 格終界折躍門方塊） | 主島固定 20 座 + 對應外島 20 座 + 外島隨機散落 | 雙向傳送（主島 ↔ 外島；往外島需投終界珍珠或爬行進入） |

## 對 `mc-seed-finder` 的意義

- 搭配 [end-city.md](./end-city.md) 使用：先算出第 1 座解鎖折躍門對應的外島落點 `getLinkedGatewayPos`，再評估該點附近 200～500 格內是否有帶終界船（`END_SHIP`）的終界城，大幅縮短開局拿鞘翅時間。
- **參考 Oracle**：`cubiomes` `getFixedEndGateways` / `getLinkedGatewayPos`（MIT）。
