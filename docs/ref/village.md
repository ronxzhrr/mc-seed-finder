# Village（村莊）

- **維度**：主世界（Overworld）
- **適用版本**：Java 1.20 ～ 1.21.x / 26.x
- **放置規則**：`RandomSpread` — `spacing = 34`, `separation = 8`, `salt = 10387312`, `linear`
- **群系條件**：5 種風格各自對應群系 — `plains`（平原/草甸）、`desert`（沙漠）、`savanna`（莽原）、`snowy`（積雪平原）、`taiga`（針葉林）
- **Seed 位元**：放置與殭屍村莊判定（2%）48-bit；群系與地表貼合 64-bit

## Piece 與 Jigsaw 結構池清單

村莊為標準 **Jigsaw 結構**（`size = 6`，道路與房屋貼合地表高度 `terrain_matching`），依 5 種風格分成 `data/minecraft/worldgen/template_pool/village/<style>/`：

| 結構池分類 | 說明與代表 Piece | 關鍵內容 |
| :--- | :--- | :--- |
| **`town_centers`**（中心廣場） | `meeting_point_1..5`（水井、鐘樓、市集廣場） | 固定為起點（深度 0），含 1 座鐘與水井 |
| **`streets`**（道路網） | `straight_*`, `corner_*`, `crossroad_*`, `turn_*` | 沿地表起伏延展，向兩側接出房屋 |
| **`houses`**（民宅與職業屋） | 依風格命名：<br>• **鐵匠鋪**（`weaponsmith_1`, `armorer_1`, `toolsmith_1`）<br>• 圖書館（`library_1..2`）<br>• 教堂（`temple_1..2`，含釀造台）<br>• 屠夫／製圖師／牧羊人／製箭師／皮匠／石匠屋<br>• 普通民居（`small_house_*`, `medium_house_*`, `big_house_*`）<br>• 農田（`small_farm_*`, `large_farm_*`）、動物圍欄（`animal_pen_*`）、稻草堆 | **鐵匠鋪（`weaponsmith`）**含熔岩、鐵砧／砂輪與最高價值前期寶箱（鑽石、黑曜石、鐵裝）；教堂含釀造台 |
| **`terminators`**（道路封口） | `terminator_01..04` | 深度達上限或碰撞時封閉道路末端 |
| **`villagers`** / **`decor`** | 村民、鐵傀儡、貓、路燈、樹、乾草塊 | 初始村民數量與鐵傀儡生成 |
| **`zombie/`**（殭屍村莊 2%） | 各風格對應 `zombie/town_centers`, `zombie/houses`, `zombie/streets` | 蜘蛛網、苔石與殭屍村民 |

## 生成規則與特性

- **26.3 群系變動**：加入 `dappled_forest` 後，平原村莊可用區塊略有減少。
- **與前哨站互斥**：掠奪者前哨站生成時會檢查半徑 10 區塊內不可有村莊候選槽（村莊本身不受前哨站阻擋）。
- **地形高度依賴**：因為道路與房屋採 `terrain_matching`，實際 Jigsaw 碰撞結果會受 64-bit 地表高度影響（這也是開源界尚無純 48-bit 現代村莊鐵匠鋪搜尋器的原因）。

## 對 `mc-seed-finder` 的意義

- 目前適合以「出生點半徑內村莊數量 / 最近距離」或「殭屍村莊 2%（48-bit `getVariant`）」作快速評分；若要篩選鐵匠鋪數量與寶箱內容，需待 R4 地形高度 + R5 Jigsaw 整合後實作。
