# Minecraft Structure Pieces Reference (`ref/`)

本目錄收錄 Minecraft Java 1.20 ～ 1.21.x / 26.x 各結構的 **Piece（結構件）清單、尺寸、權重／上限、放置參數與生電搜尋重點**，供 `mc-seed-finder` 實作各 Finder 與設計評分條件時查閱。

> 註：非結構件型的世界特徵（如史萊姆區塊、紫水晶晶洞、礦脈、地牢刷怪籠、埋藏寶藏）無多件 Piece 拼裝表，其條件與搜尋規則請參考 [../spec-format.md](../spec-format.md)。

## 主世界與地下（Overworld & Underground）

| 結構 | 檔案 | 生成類型 | Placement (`spacing/sep/salt`) | 核心生電／搜尋焦點 |
| :--- | :--- | :--- | :--- | :--- |
| 女巫小屋 | [swamp-hut.md](./swamp-hut.md) | 單件 (`7×7×9`) | `32 / 8 / 14357620` (linear) | 4 連滿體積 (1,764)、低 Y (-40～-64) |
| 海底神殿 | [ocean-monument.md](./ocean-monument.md) | 固定外框 `58×23×58` + 8×8×4 模組房 | `32 / 5 / 10387313` (triangular) | 真 4 連 / 偽 4 連、守衛刷怪盒 (13,456) |
| 試煉密室 | [trial-chambers.md](./trial-chambers.md) | Jigsaw (`size = 20`) | `34 / 12 / 94251327` (linear) | 4 連密室生怪磚／寶庫最大化、14 格密度 |
| 終界要塞 | [stronghold.md](./stronghold.md) | 硬編碼 13 種 Piece | 8 環共 128 座（環 1: 1,280–2,816） | 距離出生點、10～12 眼傳送門、雙圖書館 |
| 遠古城市 | [ancient-city.md](./ancient-city.md) | Jigsaw (`size = 7`, `Y = -51`) | `24 / 8 / 20083232` (linear) | 2～3 連古城、附魔金蘋果密度 |
| 林地府邸 | [woodland-mansion.md](./woodland-mansion.md) | 3 層網格 (`1×1`/`1×2`/`2×2`) | `80 / 20 / 10387319` (triangular) | 近出生點、雙府邸、鑽石／悅靈密室 |
| 村莊 | [village.md](./village.md) | Jigsaw (`size = 6`, 5 風格) | `34 / 8 / 10387312` (linear) | 鐵匠鋪、出生點附近數量、殭屍村莊 2% |
| 掠奪者前哨站 | [pillager-outpost.md](./pillager-outpost.md) | Jigsaw (`size = 7`, 主塔+0～4 設施) | `32 / 8 / 165745296` (+`nextInt(5)==0`) | 緊鄰 4 連女巫、悅靈牢籠 |
| 廢棄礦坑 | [mineshaft.md](./mineshaft.md) | 硬編碼 4 種 Piece | 逐區塊 `0.004` | 多連洞穴蜘蛛籠、低 Y 女巫切槽 |
| 廢棄傳送門 | [ruined-portal.md](./ruined-portal.md) | 單件 NBT（10 普通 + 3 巨型） | OW `40/15`, Nether `25/10` (`34222645`) | 5% 巨型、開局可點火 |
| 沙漠神殿 | [desert-pyramid.md](./desert-pyramid.md) | 單件 (`21×15×21` + 考古室) | `32 / 8 / 14357617` (linear) | 開局 4 箱、沙丘考古室 |
| 叢林神廟 | [jungle-temple.md](./jungle-temple.md) | 單件 (`12×10×15`) | `32 / 8 / 14357619` (linear) | 黏性活塞、荒野紋樣 |
| 雪屋 | [igloo.md](./igloo.md) | 1～3 件垂直拼裝 | `32 / 8 / 14357618` (linear) | 50% 地下室（村民＋殭屍村民＋金蘋果） |
| 古蹟廢墟 | [trail-ruins.md](./trail-ruins.md) | Jigsaw (`size = 7`) | `34 / 8 / 83469867` (linear) | 4 種考古盔甲紋樣與唱片 |
| 沉船 | [shipwreck.md](./shipwreck.md) | 單件 NBT（20 變種） | `24 / 4 / 165745295` (linear) | 開局 3 箱與藏寶圖 |
| 海底廢墟 | [ocean-ruin.md](./ocean-ruin.md) | 聚落 NBT（冷/暖變種） | `20 / 8 / 14357621` (linear) | 暖海可疑沙（嗅探獸蛋） |

## 地獄與終界（Nether & The End）

| 結構 | 檔案 | 生成類型 | Placement (`spacing/sep/salt`) | 核心生電／搜尋焦點 |
| :--- | :--- | :--- | :--- | :--- |
| 地獄堡壘 | [nether-fortress.md](./nether-fortress.md) | 硬編碼 15 種 Piece | `27 / 4 / 30084232` (`nether_complexes`) | 相鄰 19×19 大十字（單座≤5 / 雙重疊≤10）、靈魂沙包圍、雙烈焰人 |
| 堡壘遺跡 | [bastion-remnant.md](./bastion-remnant.md) | Jigsaw (`size = 6`, 4 變種) | `27 / 4 / 30084232` (`nether_complexes`) | `treasure` 寶藏變種（獄髓模板 + 岩漿怪籠 + 金塊堆） |
| 終界城 | [end-city.md](./end-city.md) | 遞迴 NBT（塔樓/樓層/橋/船） | `20 / 11 / 10387313` (triangular) | `ship` 終界船（12.5%/橋）、高界伏蚌數 |
| 終界折躍門 | [end-gateway.md](./end-gateway.md) | 單件 (`3×5×3`) | 主島固定 20 座（r=96）→ 外島 768–1,280 | 第 1 座外島落點緊鄰帶船終界城 |
