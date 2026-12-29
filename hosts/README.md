# Rust UI Bricks（鏽磚）桌面工作區

執行 `BRICKS_LAYOUT_TRACE=1 hosts/run.zsh appearance target/my-points checkpoints` 可擷取十組臨界尺寸的明暗畫面與邏輯座標。

從專案根目錄執行 `hosts/run.zsh appearance target/my-views` 擷取目前畫面，或執行 `hosts/run.zsh appearance target/my-widths audit` 檢查換窗邊界。請各用一個新目錄。

執行 `hosts/run.zsh` 開啟元件圖鑑。主導覽包含元件圖鑑、元件展廳、範例工作台和設定中心。分框架的設定和紀錄視窗僅供開發診斷。新專案從 [rust-ui-bricks（鏽磚元件庫）](原生元件入門.md) 開始。

執行 `hosts/run.zsh pairs` 逐一開啟五種驗收宿主，核對 89 種元件的明暗事件與畫布。參見[驗收記錄](驗收記錄.md)及[原始配對結果](evidence/bricks-pairs.tsv)。

## 嵌入已有框架

[按需引用指南](按需引用.md)涵蓋 89 種可單選規格及兩個框架各十八個原生入口。[第九版元件設計](元件設計與驗收.md)列出狀態歸屬和驗收方法。用 `hosts/run.zsh portable` 重跑單項編譯、相依隔離及輸入驗證。用 `hosts/run.zsh portable-kit` 產生可搬移開發包。

## 直接組合原生元件

[元件庫指南](rust-ui-bricks/README.md)包含一個直接相依的完整接入步驟。先執行 `hosts/run.zsh quick-start` 看最小表單，接著可用 `hosts/run.zsh bento-start` 試用[三欄旅程範本](rust-ui-bricks/examples/bento_start.rs)，再用 `hosts/run.zsh dashboard` 查看[獨立預約範例](consumers/dashboard/src/main.rs)。要比對視覺原型，執行 `hosts/run.zsh bento`，開啟[鏽磚展廳](evidence/egui/bricks-home-1180.png)。`hosts/run.zsh settings` 開啟[設定中心](evidence/egui/bricks-settings-1180.png)。以上入口均使用 Rust 原生視窗，設定頁也可由展廳頂部開啟。

執行 `hosts/run.zsh catalog --new bricks.combo.fare target/my-fare` 建立[房價與星等卡片](rust-ui-bricks/examples/catalog_ui/samples/fare.rs)，再用 `cargo run --manifest-path target/my-fare/Cargo.toml` 啟動。區間滑桿與半星評分和旅程偏好頁共用元件。已有介面框架可直接參閱[按需引用](按需引用.md#雙端滑桿與星級評分)。

執行 `hosts/run.zsh catalog --new bricks.combo.flight target/my-flight` 建立[航程卡片](rust-ui-bricks/examples/catalog_ui/samples/flight.rs)，再用 `cargo run --manifest-path target/my-flight/Cargo.toml` 啟動。分段選擇、開關、整數步進器和即時票價共用一個直接相依。

用 `hosts/run.zsh preferences` 試用[旅程偏好](evidence/egui/preferences-1120.png)。[範本](rust-ui-bricks/examples/preferences.rs)使用與設定中心和展廳相同的原生套件，包含搜尋式單選、時間、雙端滑桿、星級評分、標籤和多行文字。

展廳中的[行程工作台](evidence/egui/bricks-board-1180.png)支援跨欄搬移、置頂、復原和重做。按「儲存版面」或 ⌘S 後，重開會還原排列。工作台與設定中心共用資料目錄，各自單獨儲存。用 `hosts/run.zsh board` 試用可儲存的雙欄工作台，或執行 `hosts/run.zsh catalog --new board target/my-saved-board` 建立新專案。

用 `hosts/run.zsh catalog --new bricks.block_widget target/my-board` 取得[精簡雙欄範例](rust-ui-bricks/examples/catalog_ui/samples/blocks.rs)，再執行 `cargo run --manifest-path target/my-board/Cargo.toml`。範例不需要設定中心和內嵌圖鑑。

要直接從完整展廳開發，在工程根目錄執行 `hosts/run.zsh catalog --new bento target/my-gallery`，再執行 `cargo run --manifest-path target/my-gallery/Cargo.toml`。可從 `src/bento/content.rs` 修改品牌、目的地及行程。把 `bento` 換成 `catalog` 可建立只內嵌圖鑑的應用。兩個專案都只有一個直接相依，圖鑑透過套件的選用功能提供。

`hosts/run.zsh kit` 會同時產生開發包及 `target/rust-ui-bricks/rust-ui-bricks-0.2.0-starter.zip`。後者已包含一個整合應用及其引用的元件庫，解壓後可依根目錄說明直接開發。

建包時會逐檔比對原始碼、起始工程與精簡包。若在編譯期間發生版本變動，會列出差異並保留舊包。之後可在工程根目錄執行 `python3 -B hosts/verify_distribution.py` 重查。已另行產生完整源碼包、按需開發包或單一應用包時，可分別加上 `--source`、`--portable` 或 `--mac`。最後一項核對應用內只有一個主執行檔。

建好五個包後，執行 `python3 -B hosts/verify_distribution.py --assemble`，確認來源一致後會把按需包複製到 `target/rust-ui-bricks` 並更新 `SHA256SUMS`。如目錄內已有交付說明及離線盤點，也會記錄這兩份檔案的校驗值。執行 `python3 -B hosts/verify_distribution.py --delivery` 可唯讀複驗交付副本，不依賴按需包的建置目錄。兩個命令都在本機執行。

在工程根目錄執行下列命令即可建立[單一相依專案](rust-ui-bricks/README.md#從範本建立新專案)。把 `preferences` 換成 `bento-start`、`workspace`、`settings` 或 `bricks.combobox` 可選用其他入口。指定的新目錄必須尚未存在。

```sh
hosts/run.zsh catalog --new preferences target/my-app
cargo run --manifest-path target/my-app/Cargo.toml
```

從展廳的「元件圖鑑」或 `hosts/run.zsh catalog` 開啟[原生圖鑑](evidence/egui/bricks-catalog-1180.png)。可以按元件名稱、分類或方法搜尋，試用後按「複製程式碼」就能取得完整的 `src/main.rs`。96 個單件與 23 組搭配各有一份可執行程式，共 [119 份程式](rust-ui-bricks/examples/catalog_ui/samples/)。可同時按元件層級與功能分類篩選，用 `hosts/run.zsh catalog --open bricks.tree` 直接試用三態樹狀清單。全部範例只需 `rust-ui-bricks` 一個直接相依。需要一次取出全部範例時，執行 `hosts/run.zsh catalog --export target/catalog-src`，請使用尚未建立的輸出目錄。

用 `hosts/run.zsh catalog --open bricks.glass` 試用[液態玻璃面板](rust-ui-bricks/README.md#可調式液態玻璃)。可微調不透明度、背景模糊、邊緣折射、品牌染色和高光強度。若要套用至工作區，請到「設定中心 → 表面材質 → 玻璃」調整並儲存。

`hosts/run.zsh dashboard --check` 依次重播排版、座位與預約。`hosts/run.zsh bento --capture target/gallery.png` 可在有圖形桌面的機器擷取完整長頁。目標必須是未使用的 PNG（點陣圖）檔名。一般模式沒有自動擷取。

用 `hosts/run.zsh settings` 搜尋設定，或從範例工作台切到「遠端預約」。`hosts/run.zsh remote` 直接開啟可測試斷線、重試及確認的本機示範服務。執行 `hosts/run.zsh scenes target/my-scenes` 可在新目錄重建 11 張原生畫面。

圖鑑可直接取用資料表、清單和分頁。`hosts/run.zsh records` 開啟完整紀錄瀏覽器。單獨查看資料表可用 `hosts/run.zsh app --page bricks.data_table`。使用 `hosts/run.zsh egui records` 仍可單獨試用列表和[深色卡片](evidence/egui/cards-760.png)。[工作區](rust-ui-bricks/examples/workspace.rs)可按需用 `.with_records()?` 掛載同一頁。主頁、設定和紀錄共用儲存後的外觀，返回時保留搜尋和勾選。要顯示自己的資料，可直接用 [ListRow（資料列）](rust-ui-bricks/README.md#使用自己的資料列)，無須開啟示範頁。

執行 `hosts/run.zsh workspace` 開啟[含設定頁的工作區](rust-ui-bricks/examples/workspace.rs)，試改外觀後儲存並返回。重開視窗會套用已存設定。用 `hosts/run.zsh surfaces` 比較[十二種材質](evidence/egui/surfaces-1120.png)。兩個範本都能直接作為獨立專案的入口。

## 使用展廳樣式的單日與區間月曆

在工作區根目錄執行 `hosts/run.zsh dates` 預覽[日期範本](evidence/egui/dates-696.png)。執行 `hosts/run.zsh catalog --new dates target/my-dates` 建立只相依於 `rust-ui-bricks` 的專案。[範例程式](rust-ui-bricks/examples/dates.rs)示範如何設定公休日、往返天數與主題。

## 五種宿主的設定中心與紀錄瀏覽器

五個設定中心從[同一份設定頁資料](workbench/src/settings.rs)取得工作區、取件站、版面細節、18 套品牌和 12 種材質。快速命令、放棄與儲存固定在頁首。用 `hosts/run.zsh iced settings` 可比較 [760 點雙欄](evidence/iced/settings-dark-760.png)和 [340 點單欄](evidence/iced/settings-dark-340.png)。兩張圖均使用深色模式並選取港區北站，窄窗向下捲動可繼續調整外觀。各宿主沿用原生輸入與焦點處理，可直接讀寫原有的第一版設定檔。

在 [工程根目錄](../README.md) 執行下列任一命令。每次啟動一個獨立小視窗，結束視窗後指令才返回。兩個應用共用 [命令與欄位狀態](workbench/src/lib.rs)，各有自己的資料與主題發布器。

| 框架及鎖定版本 | 設定中心 | 紀錄瀏覽器 | 接入方式 |
|---|---|---|---|
| [egui / eframe 0.33.3](bricks-egui/src/lib.rs) | `hosts/run.zsh egui settings` | `hosts/run.zsh egui records` | 區域樣式、穩定識別、文字欄位與模態確認 |
| [GTK4 0.11.5](bricks-gtk4/src/lib.rs) | `hosts/run.zsh gtk4 settings` | `hosts/run.zsh gtk4 records` | 原生控制項、每次安裝獨立的樣式類別、獨立暫時子視窗 |
| [iced 0.14.0](bricks-iced/src/lib.rs) | `hosts/run.zsh iced settings` | `hosts/run.zsh iced records` | tiny-skia 繪製、樣式閉包、訊息更新及頁內確認 |
| [GPUI 0.3.0](bricks-gpui/src/lib.rs) | `hosts/run.zsh gpui settings` | `hosts/run.zsh gpui records` | 持久編輯器、文字位置轉換、鍵盤導覽及頁內確認 |
| [Tauri 2.12.7](bricks-tauri/src/lib.rs) | `hosts/run.zsh tauri settings` | `hosts/run.zsh tauri records` | [封裝的本機頁面](bricks-tauri/frontend/index.html)、原生網頁對話框及頁面發布確認 |

另執行 `hosts/run.zsh relm4` 可開啟 [Relm4 0.11.0 控制器範例](bricks-gtk4/examples/relm4_scope.rs)。先修改文字，再切換明暗，觀察輸入文字與控制項是否保留。此範例驗證 GTK4 實作重用。

## 環境與目錄

- 本次使用 Apple 晶片、macOS 27.3.1、Rust 1.100.1、Cargo 1.100.1。使用 Rust 2024 版次。長期支援的最低 Rust 版本仍需另測。
- 使用圖形桌面及本機開發工具。GTK4 需要能由 `pkg-config` 找到的 GTK4 開發檔與執行庫，本次為 4.24.2。Tauri 使用系統網頁檢視元件，資產隨程式封裝，沒有前端開發伺服器。GPUI 需要平台繪製支援。
- `hosts/run.zsh` 使用 Zsh，依序建置，預設產物在 `target/native`。首次取得依賴需要連線。可指定 `CARGO_HOME` 和 `CARGO_TARGET_DIR`。本機如已有 `target/native-cache/registry` 且未指定 `CARGO_HOME`，腳本會重用該快取。清除建置目錄後可使用一般 Cargo 快取。
- macOS 若系統找不到 GTK4，腳本可從本機原有的 `research/rust-prototypes/work/bottles` 讀取已解壓套件，只在 `target/native-pc` 寫入更正路徑後的套件描述。這份歷史快取不隨版本庫提供，全新環境請安裝 GTK4 與 pkg-config。
- egui 依次嘗試 `BRICKS_FONT` 和平台上的中文字型路徑。缺字時可把該變數設成本機字型檔的完整路徑。其餘框架使用系統字型。未附帶第三方字型。
- 根工作區與圖形工作區分開。只驗證核心不需 GTK、網頁檢視元件或其他圖形依賴。桌面四個框架使用 [共用鎖檔](Cargo.lock)，Tauri 包含自己的建置工具與 [獨立鎖檔](bricks-tauri/Cargo.lock)。五者都以本機路徑引用同一份核心。Tauri 的圖示由[專案標誌](../assets/logo/mark-app.svg)轉製。

沒有 Zsh 時可直接使用 Cargo。以 egui 設定中心和 Tauri 紀錄瀏覽器為例，依次執行下列指令。

```sh
cargo run --locked --manifest-path hosts/Cargo.toml -p bricks-egui --example egui_settings
cargo run --locked --manifest-path hosts/bricks-tauri/Cargo.toml --example tauri_records
```

## egui 桌面畫面

[擷取範例](bricks-egui/examples/egui_layout.rs)使用正式應用的繪製程式與獨立的暫存目錄。它只讀取自己的影像緩衝區，擷取後自動關閉。從工程根目錄執行下列指令可取得深色雙欄卡片，最後一個參數須為尚未使用的檔案路徑。

```sh
cargo run --locked --manifest-path hosts/Cargo.toml -p bricks-egui --example egui_layout -- cards 760 720 cards-760.png
```

`settings`（設定）、`settings-dark`（深色設定）、`records`（列表）、`cards`（深色卡片）使用 760 × 720 點。`settings`、`records`、`palette`（快速命令）、`confirm`（匯出確認）另有 340 × 400 點的範例。自訂寬度可用 340 至 1920 點，高度可用 400 至 1440 點。影像像素尺寸隨作業系統縮放改變。[本機畫面](evidence/egui)每點兩像素，未附帶任何字型。macOS 預設中文字型缺少的「・」由系統的日文字型補上。

## egui 組字輸入

[組字狀態](bricks-egui/src/composition.rs)由每個接收鍵盤輸入的區域各自保存。先呼叫 `begin` 交入可編輯欄位的識別和當輪正式值，回傳結果可用來阻擋確認鍵、送出和快捷鍵。各欄位以 `edit` 包住單行編輯器。使用 `BricksUi::field_id` 取得相同識別。繪製後用 `check_focus` 取得仍持有組字的欄位。模態層啟用時只讓前景區域處理輸入。

預編輯暫時借用選取範圍，副本和正式編輯器的撤銷歷史分開。只在正式字串改變時更新查詢。顯示副本也會產生編輯器的變更通知，不能單憑通知當成提交。焦點轉移或不同文字回填後會拒收舊確認。這個接入會配置暫時字串，未納入核心零配置量測。

執行 `cargo test --locked --manifest-path hosts/Cargo.toml -p rust-ui-bricks --lib desktop:: -- --test-threads=1` 可在沒有前景視窗的環境重播兩個應用。詳見[組字案例與實測限制](驗收記錄.md#編輯器的組字取消與回填)。

## 快速命令

按頁首「快速命令」或 ⌘K、Ctrl+K（控制鍵加 K）即可開啟。首頁空白時先列分組和常用動作。輸入關鍵字可搜尋所有分組，進入分組後只搜尋當前分組。

| 操作 | 預期結果 |
|---|---|
| 在設定中心輸入「紫韻」或 `nordic`（北歐原木） | 按 Enter（確認鍵）預覽品牌，按「儲存設定」才寫入本機 |
| 進入「品牌」，按上一頁或下一頁 | 每頁最多六列，三頁共十八種品牌。方向鍵略過停用項目 |
| 在沒有結果時按面板中的「快速命令」 | 由分組返回首頁，清空查詢。查詢為空時也能用退格鍵返回 |
| 在紀錄瀏覽器搜尋「卡片」或「表格」 | 切換檢視，保留搜尋條件和勾選。已選中的檢視不可重複選取 |
| 搜尋「匯出」 | 尚未勾選時停用。勾選後先核對確認視窗，取消不產生檔案 |
| 按 Esc（退出鍵）或「關閉」 | 離開面板，原有編輯內容保留。組字中優先交給文字編輯器 |

[工作台實作](workbench/src/palette.rs)從已掛載的控制項產生清單，排除單筆紀錄和業務答覆。每次開啟上限 80 項，超過上限拒絕建立。查詢限單行、4096 位元組。已進入業務提問或外觀尚未確認時無法另開。確認後仍由原宿主交付動作，確認視窗和主題安裝使用原本的流程。

自訂宿主應在建立結果列時保存 `Palette::stamp()`，點擊時傳回對應版次和命令鍵。每次查詢、切頁及方向移動後重新讀取投影。若正處於輸入法組字，宿主應保留預編輯字串，正式確認後才送入工作台。視窗卸載時呼叫 `retire_prompt()` 或 `stop_input()`。各框架實測差異見[命令驗收](驗收記錄.md#快速命令與背景隔離)。

## 兩條操作流程

**設定中心**

1. 編輯工作區名稱。讀寫時會檢查空白、換行、控制字元和 24 個 Unicode 純量值上限。超過 256 位元組時保留編輯器全文並阻擋儲存，可縮短或確認放棄。Tauri(原生網頁宿主)對超過 4096 位元組的輸入另有本頁保護，按 Esc(退出鍵)還原該欄上次同步的內容。
2. 在搜尋欄輸入「北站」。三筆同名站以地區區分，山城區暫停服務。選取港區或取消搜尋後才可儲存。搜尋草稿不會覆寫已確認的站點。
3. 使用深色模式開關、18 種品牌、12 種表面材質，以及各有三個選項的圓角和間距單選群組。各框架先投影可支援的色彩、邊框、圓角和間距，特殊光效、紋理及透明合成仍待逐一比對。
4. 按「放棄變更」先檢查取消分支，再確認回復。按「儲存設定」並重新開啟即可驗證持久化。

**紀錄瀏覽器**

1. 使用 14 筆本機樣本，每頁最多六筆。搜尋可用編號、印件名或負責人。切換排序或在列表、卡片與表格之間切換時，以穩定鍵保留選取。
2. 第一頁勾選 2418，表頭應顯示部分選取，進度為 1 / 5。按「全選本頁」後，進度變成 5 / 5。停用的 2414 不列入。
3. 搜尋「沒有這筆印件」。進度條會隱藏，保留「可匯出 5 筆」。按「清除搜尋」回到第一頁，五筆應仍選取。搜尋 2414 時，停用列仍可見，頁面提示沒有可選紀錄。
4. 清空搜尋後翻到第二頁，勾選 2412。應選中六筆，五筆在頁外。「清除選取」會取消整份選取，與「清除搜尋」效果不同。
5. 按「匯出 CSV」核對筆數，取消時不產生檔案。確認後畫面顯示檔案路徑。每次確認產生獨立檔案。此流程使用固定樣本，沒有連接正式後端。

## 紀錄明細與鍵盤操作

在列表、卡片或表格按「明細」。例如 2414 的取件站為南站南區，預約時間為 12/23 15:45，狀態為已取消。按「複製編號」後可將 `PK-2414` 貼回主欄位搜尋。數字搜尋仍可使用。取件站由穩定識別區分兩個同名北站。

| 焦點位置 | 操作 | 結果 |
|---|---|---|
| 紀錄列 | ↑ 或 ↓ | 在本頁移動，已取消列仍可查閱 |
| 紀錄列 | 空白鍵 | 切換本列勾選，已取消列不會被選中 |
| 紀錄列 | Shift（範圍選取鍵）加方向鍵或空白鍵 | 從上次單選的位置算到目標列，依目標原狀勾選或取消，跳過已取消印件 |
| 紀錄列 | ⌘A 或 Ctrl+A（控制鍵加 A） | 全選本頁可匯出的紀錄，連按保留全選。文字編輯器內仍為選取文字 |
| 紀錄列 | Enter（確認鍵）或 Esc（退出鍵） | 前者開啟明細，後者清除範圍起點並保留選取 |
| 明細 | Esc（退出鍵） | 提示顯示時先收起提示。沒有提示時關閉明細，回到原列明細入口 |
| 紀錄頁非編輯區 | / | 前往搜尋框。搜尋時按 Esc（退出鍵）清空查詢 |

翻頁會清除範圍起點，先前勾選仍保留。先選 2418，翻頁後按住範圍選取鍵再選 2411，只會勾選這兩筆。匯出檔保留編號、印件、負責人和取件站識別四欄，末尾新增預約時間和狀態。依固定欄數匯入的工具需調整。

[共用明細模型](workbench/src/detail.rs)區分已送出、已確認與失敗。四個原生框架只回報已送出，請貼上核對。網頁版等待寫入成功才顯示已複製，失敗時選取編號方便手動複製。[測試範圍與限制](驗收記錄.md#紀錄明細與頁內範圍)

## 工具提示

在五種桌面宿主的紀錄明細中，聚焦或指向「複製編號」，會顯示「只複製編號，可貼回搜尋欄。」按一次退出鍵，提示消失，明細保留。焦點及指標都離開後再回來，提示才會重新顯示。也可以直接按「關閉」離開明細。

| 接入點 | 呼叫端負責的工作 |
|---|---|
| [共用提示狀態](../crates/bricks-components/src/tooltip.rs) | 每個觸發項、每次開啟各持有一份 `TooltipState`。以 `TooltipSpec::plain` 提供補充文字。空白不顯示，數字零有效。焦點留在來源，操作入口放在提示之外 |
| [egui](rust-ui-bricks/src/desktop/detail.rs) | 每次開啟明細建立 `TooltipHandle`。按鈕處理焦點後呼叫 `BricksUi::measured_tooltip`，讀回繪製清單。原 `BricksUi::tooltip` 仍支援同步狀態。遇到 `TooltipPlan::Inline`，在觸發項之後放入完整說明。接收退出鍵時優先呼叫 `dismiss`，回傳真值就停止傳遞 |
| [GTK4](bricks-gtk4/examples/common/detail.rs) | 為頁面提供覆蓋容器及可換行標籤。呼叫 `Tooltip::attach`，持有回傳物件直到頁面拆除。原生排版可晚於焦點訊號，`presented()` 會等標籤掛載且實際位置相符才成立。離開頁面時釋放綁定，移除控制器和浮層。對話框先檢查按鍵重複與組字，再交給 `dismiss` |
| [iced](bricks-iced/src/tooltip.rs) | 以 `bricks_iced::tooltip` 包裝沒有子浮層的按鈕。每次開啟建立一份 `TooltipHandle`，傳入焦點狀態，控制項負責量測、提示浮層及行內換行。先以把手處理退出，再決定是否關閉明細 |
| [GPUI](bricks-gpui/src/tooltip.rs) | 把 `bricks_gpui::tooltip` 加到相對定位的觸發項下，提供當前焦點及前景、背景色。每次開啟使用獨立把手。當 `plan()` 回傳 `Inline` 時，在按鈕之外排入完整文字，包含多行說明 |
| [Tauri](bricks-tauri/frontend/tooltip.js) | 將對話框、按鈕、具唯一識別的標籤、說明和[序列化命令回呼](bricks-tauri/frontend/ui.js)交給 `attachTooltip`。幾何變動時先量測，再回報瀏覽器的實際外框。以 `aria-describedby` 關聯描述。對話框結束時解除監聽，避免舊畫面誤操作新明細 |
| [多層退出](../crates/bricks-behavior/src/overlay.rs) | 若宿主使用共用仲裁器，給同一次退出鍵傳入同一個 `InputId`，後續按鍵按視窗單調遞增。攔截被拒後重試也要換新編號。無識別的輸入仍須由宿主停止冒泡 |

四個原生接入點都能用 `inline_only` 指定常駐行內說明。網頁端在主要指標僅支援粗略定位且無法懸停時自動改用行內說明。純文字浮層只在完整放得下且不蓋住按鈕時顯示。座標採同一容器的邏輯單位，宿主提供本輪可見區與同步量測。非同步量測需另檢查視窗、掛載與版次。[已測範圍與限制](驗收記錄.md#工具提示與退出順序)

## 錨定浮層的量測與投影

[核心定位器](../crates/bricks-behavior/src/overlay/geometry.rs)適合需要延遲回報實際位置的錨定面板。五個紀錄瀏覽器共用[單行提示定位器](../crates/bricks-adapters/src/tooltip_layout.rs)。每次開啟建立獨立的局部座標空間，觸發項、視口或內容尺寸發生變化時才更新幾何版次。同一位置重新繪製也會更換回報序號。

使用[原生提示把手](../crates/bricks-adapters/src/tooltip.rs)時，先透過 `project` 或 `project_input` 取得計畫。由 `pending()` 取得當輪憑證。以繪製清單或原生排版讀到的矩形呼叫 `acknowledge`，再從 `confirmed()` 讀回已核對位置。`complete()` 只記錄已呼叫繪製介面。錯位會撤銷浮動資格，直到幾何改變或再次開啟。網頁端在本機保留同等憑證，另查核頁面、明細及量測序號。

若需可縮放內容、額外裁切或多層彈窗，直接使用核心定位器。

1. 在所屬視窗的 `OverlayArbiter` 開啟彈層。以執行期、視窗、呈現容器掛載及開啟票建立 `CoordinateSpace`，用 `AnchorLayout::attach` 掛接一次。保存至關閉。重建介面時沿用原定位器，關閉後重開才重新掛接。
2. 把讀取當下的來源、幾何版次和整數邏輯矩形包成 `Measurement`。同一座標空間內，以 `AnchorFrame::new` 傳入錨點、容器和左上右下四項安全距離。逐次用 `clip` 與捲動祖先及鍵盤上方可視區取交集。首次量測前可讀 `viewport()`。
3. 呼叫 `measured` 提供含內距的實際寬高與可讀下限。傳入邏輯對齊及來源閱讀方向。收到 `Remeasure` 時依 `maximum()` 重新量測內容，將原票與新尺寸交給 `corrected`。兩軸都不可增長。同輪不可再測第三次。
4. 收到 `Project` 才套用位置。由宿主另讀實際矩形後呼叫 `acknowledge`。只有 `Confirmed` 表示這次矩形吻合。焦點、讀屏及顯示器呈現需各自核對。收到 `Fallback` 時改用元件允許的行內說明、其他呈現方式或拒絕開啟。
5. 捲動、縮放或字型變更時先以 `advance_geometry` 推進幾何版次，舊票就會失效。純換色不推進。關閉或移除來源時走既有仲裁器，舊量測不會重開面板。

[完整呼叫範例與回歸測試](../crates/bricks-testkit/tests/anchored_geometry.rs)含兩個同號視窗、內容一次修正、交替尺寸、裁切及快速重開。[驗收範圍](驗收記錄.md#錨定浮層與量測回報)

## 每頁筆數

在紀錄瀏覽器的選取摘要下方，用減號或加號調整每頁筆數。鍵盤焦點在數字欄時，按 ↑ 增加一筆，按 ↓ 減少一筆。最少 1 筆，最多 6 筆。原本工具列的三筆與六筆快捷切換仍可用。

1. 選取本頁，再翻到下一頁。調整筆數後，原頁第一筆仍在畫面上，頁碼可能改變。
2. 改成每頁 1 筆，再改回 6 筆。其他頁的勾選仍保留，跨列範圍選取的起點會重設。
3. 搜尋不存在的印件，仍可調整頁長。清除搜尋後使用新的頁長。

[共用規格](../crates/bricks-components/src/number_stepper.rs)從最小值起算步距。組裝元件時要保留[繪製時的控制項](workbench/src/page_size.rs)，將接受的變更交回該控制項。已切換視窗、開關確認視窗或更新表格版面後，舊命令即告失效。[實測範圍](驗收記錄.md#數字步進器與選取保留)

## 紀錄表格

1. 接續上面的六筆選取，依次切換到「卡片」及「表格」。按「取件區」，接著勾選「多欄排序」，再按「編號」。欄名旁的箭頭代表方向，數字代表優先順序。第一頁依次為 2405、2408、2412、2414、2417、2407。首五筆都在南區，停用列依然不可勾選。
2. 取消顯示「負責人」，按「末欄移到前面」和「改為每頁 3 筆」。現在從左到右為編號、取件區、印件。第一筆是南區的「南境旅行手冊」，第三筆 2412 仍已選取。換頁長時保留原頁第一筆所在的頁面。
3. 同一欄連按三次會依序升序、降序及移除。多欄排序會保留其他欄位，單欄操作只留本欄或清空。隱藏參與排序的欄會同步移除條件。按「清除欄位排序」恢復預設編號方向。文字以 Rust 字串次序比較，同值依編號排序。尚未提供中文筆畫、拼音或注音排序。
4. 檢視、欄位和選取只保留於這次開窗。表格以本頁為範圍，在窄視窗內可水平捲動。匯出格式固定，切換可見欄位不改變匯出欄。

[共用命令及欄位](workbench/src/table.rs)將欄位鍵、排序順位和資料投影至各宿主。[egui 表格](bricks-egui/src/table.rs)允許呼叫端自訂儲存格，使用獨立欄、列識別。表頭索引為零，無障礙列數包含本頁表頭。[Tauri 網頁](bricks-tauri/frontend/ui.js)使用原生表格及具範圍的表頭。其他框架以格線或固定欄寬排列，尚未逐一驗證讀屏結構。

## 組合篩選與匯出範圍

接續六筆選取，在「篩選與統計」按「展開篩選」。同一類的條件只需符合其中一項，取件區、可用狀態與搜尋文字須同時符合。沒有指定的類別不限制結果。三張統計卡會統計所有符合條件的頁面，本頁進度只計本頁可選的印件。

| 依序操作 | 應看到的結果 |
|---|---|
| 按「南區」，再按「港區」 | 符合 10 筆，可選 9 筆，結果內已選 4 筆。另有 2 筆已選印件被隱藏 |
| 再按「已停用」 | 只剩 2414，這筆不能勾選。本頁進度條隱藏，原有 6 筆仍可匯出 |
| 收合面板，按「移除 南區 ×」 | 保留港區及已停用，結果為空。頁面保留匯出提醒 |
| 按「匯出 CSV」後取消 | 確認視窗列出 6 筆隱藏的編號。取消後不會新增檔案 |
| 按「清除篩選」 | 恢復原排序、可見欄和每頁筆數，回到第一頁，6 筆選取保留 |

「清除搜尋」只清空文字，「清除篩選」只移除取件區和狀態，「清除選取」才會取消全部勾選。[條件狀態](../crates/bricks-components/src/record_filters.rs)與[面板及標籤](workbench/src/filters.rs)分層處理。條件和收合狀態只保留在本次開窗期間。

## 控制項與獨立使用範例

[選擇控制項](../crates/bricks-components/src/choice.rs)輸出期望值。[工作台](workbench/src/choice.rs)交付時重新核對視窗、掛載、外觀及列表版次。只讀取[選取摘要](../crates/bricks-components/src/selection.rs)不會建立字串，宿主需要呈現文字時才格式化數字。iced 以文字提示部分選取，GPUI 自行繪製選取標記。

[獨立紀錄程式](consumers/records/src/main.rs)依賴 egui 和核心套件。在命令列執行下列指令，可在不開窗的情況下建立兩輪介面，並讀取 AccessKit(無障礙介面)輸出的名稱、進度值、統計卡與隱藏選取提醒。

```sh
cargo run --locked --manifest-path hosts/consumers/records/Cargo.toml
```

## 本機資料

預設目錄為 `~/.rust-ui-bricks`，用 `BRICKS_DATA_DIR` 可變更。五種框架共享同一目錄的設定檔。紀錄瀏覽器獨立使用自己的主題。測試腳本會為每個程序另建暫存目錄。

[本機儲存實作](workbench/src/storage.rs) 限制 `settings.json` 最多 8192 位元組，讀取時核對欄位及站點。損壞檔案保留原狀。儲存時先取得 `settings.lock` 檔案鎖並重讀基準，若別的視窗已寫入不同設定，會保留本次草稿並提示衝突。成功時同步同目錄暫存檔後替換正式檔。匯出檔為 `records-*.csv`，使用帶位元組順序記號的 UTF-8。完整寫入及同步後才發布匯出檔，若檔名衝突會保留已有檔案。檔案操作是同步的，慢速磁碟仍可能暫停視窗更新。

## 每輪工作上限

[TurnBudget(每輪預算)](../crates/bricks-behavior/src/runtime/turn.rs)提供單一寫入者的有限批次。宿主先使已強制關閉的目標失效，再把五個佇列當下的就緒數填入 `WorkCounts`。將它傳入 `run`，回呼依收到的類別消費最早的一項。消費成功就回傳真值，包括辨認並移除已失效的票據。暫時受阻時保留隊首並回傳假值，其餘類別繼續執行。

預設每輪至多處理 8 筆控制、16 筆完成、32 筆輸入、32 筆意圖和 32 筆清理。額度可於啟動時調整，各類至少保留一筆。回呼新產生的工作排在該類隊尾，下輪才可取得。保留原佇列擁有者並在回呼外處理錯誤及喚醒。回呼本身若長時間阻塞，這個筆數限制無法保證實際等候時間。[可執行的混合案例](../crates/bricks-testkit/tests/mixed_pressure.rs)及[單機實測](驗收記錄.md#混合負載及關閉進度)分開列出輪數及單調時鐘時間。

## 視窗建立與關閉

兩個參考應用使用 [DesktopWindow(桌面視窗管理器)](workbench/src/lifetime.rs)。每個視窗有一個工作台掛載和八個清理位置，工作台先占一個。模型和原生回呼持有各自的存活憑據，管理器只持有弱引用。框架移除視窗與資源釋放的先後可以不同。

1. 以 `DesktopWindow::open` 取得管理器與工作台。由能收到視窗移除通知的一方保留管理器。把 `track_subscription` 或 `track_resource` 回傳的憑據交給對應回呼或資源擁有者，避免由管理器自己一直持有。
2. 收到關閉請求先呼叫 `stop_input` 或 `begin_close`。前者同步撤銷未確認的操作，後者使所有工作台命令失效。工作台被直接釋放時也會停收新訂閱。
3. 等到框架實際移除視窗，再以 `confirm_removed` 回報[該框架使用的證據](驗收記錄.md#十個桌面應用的關窗證據)。呼叫 `progress` 可核對尚未歸還的數量。以 `finish(false)` 結案，若仍有持有者就保留管理器，在下一安全回合重試。測試用 `finish(true)` 另輸出一筆收據。

此處的管理器只處理單視窗與登記過的資源。應用命令和檔案操作仍同步執行。若需非同步工作、滿載意圖交付或緊急接管，請按下列核心介面保留獨立的接收端。

[執行期](../crates/bricks-behavior/src/runtime.rs)有兩種建立方式。純核心的 `Runtime::new` 沿用既有結案規則，未提供接收器時會記錄未交付數。需要原生銷毀確認的宿主使用 [`Runtime::with_host`](../crates/bricks-behavior/src/runtime/close.rs)，另傳入每視窗清理容量。這個容量不含宿主本身。接收端要由獨立於執行期的宿主保留。

1. 先呼叫 `try_create_window`。在建立者中用局部變數取得資源，成功後才公開節點。GTK4 的 [`prepare_window`](bricks-gtk4/src/window.rs) 會在建立失敗時銷毀頂層。其他原生控制代碼需要各自的釋放處理。用 `host_ticket` 保存視窗銷毀票，在開始每項可延後清理的工作前以 `track_cleanup` 取得一張票。建立工作失敗也須歸還票。
2. 原生回呼內可用 [`run_host_callback`](../crates/bricks-behavior/src/runtime/boundary.rs) 保護可展開的操作。用 `dispatch_guarded` 逐筆交付。若業務回呼中斷，該視窗停止接受新工作，已進入的那筆不重送。請改用獨立接收器經 `recover_pending` 取回餘項。低階的 `take_intent` 在取出時即計交付，僅適合已備妥接收器的宿主。
3. 關閉單一視窗時先呼叫 `begin_close`，整體關閉用 `begin_shutdown`。解除每項訂閱、釋放資源、確認工作者已退出以及原生節點已銷毀或不再公開之後，分別呼叫 `acknowledge_cleanup`。取消工作本身不能代替退出回報。以 `close_progress` 查詢尚缺證據。
4. 交付待處理操作並再次呼叫 `finish_close` 或 `finish_shutdown`，以 `state` 判斷是否完成。`finish_close` 回傳的是新增拋棄數，零也可能表示仍在等待。若多個視窗共用的接收器失敗，當輪停止。更換接收器再繼續關閉。
5. 若最後一個執行期擁有者提早釋放，宿主下一次安全回合用 `EmergencyInbox::try_take` 取得原執行期並沿用同一批票。讀取收據前請用 `monitor` 另持一份唯讀觀察者。接收端已停止時，收據保留未確認數及未交付原因。監看不會延長接收端壽命。

[原生建立失敗及錯誤隔離](bricks-gtk4/examples/gtk4_lifecycle.rs) · [單一寫入者範例](bricks-gtk4/examples/gtk4_windows.rs) · [驗收範圍](驗收記錄.md#關閉與移交的驗證範圍)

## 確認與焦點交接

在設定中心儲存一個名稱，再鍵入另一個名稱。按「放棄變更」，預設選項為「取消」。取消後應保留新名稱，焦點回到「放棄變更」。再開一次並確認，名稱還原，原按鈕停用，焦點回到主欄位。在紀錄瀏覽器確認匯出後再匯出一次，改按取消。兩次都回到匯出按鈕，資料夾只會多一個檔案。

接入自訂視窗時，請使用[工作台的提問介面](workbench/src/prompt.rs)。

1. 建立按鈕或鍵盤訂閱時記下 `input_stamp()`。回呼先確認工作台仍接受輸入、識別未改變、動作仍啟用，再移動焦點或執行操作。取消後舊畫面看起來可能完全相同，開啟前建立的回呼仍然過期。
2. 這版的 `Action::Reply` 改用 `PromptId`。從當次 `Prompt.id` 取得並保留完整值，舊回呼不能臨時讀取最新提問。局部號碼 `raw()` 限已綁定視窗的通道使用。網頁另核對頁面權杖、序號及提問識別。自管導覽的宿主可用 `prompt_tab` 和 `prompt_positive` 切換及讀取選項。
3. 送出回覆，待模型結案且原控制項重新可用時，呼叫一次 `take_prompt_target(id, owned)`。使用者已轉移焦點時傳入 `false`。收到控制項識別後仍要核對當前實體是否可操作。網頁還原設定需等兩個目標都確認。重載用 `retire_prompt` 取消未完成的提問，關窗則用 `stop_input`。
4. 新的直接外觀操作或提問會撤銷先前的工作台候選。未安裝的候選可呼叫 `abort_visual`，丟棄後下一次準備會回收該位置。已有原生寫入時須走下方的回復流程。

[五種框架的實測和限制](驗收記錄.md#五種框架的確認與復焦) · [雙視窗與跨回合測試](workbench/tests/prompts.rs)

## 原生對話框與焦點交接

[GTK4 對話框管理器](bricks-gtk4/src/dialog.rs)由每扇根視窗各自持有。設定中心的還原和紀錄瀏覽器的跨頁匯出都走[相同的入口](bricks-gtk4/examples/common/mod.rs)。每個管理器有八個位置，包含尚未顯示與仍在退場的視窗。

1. 以 `DialogHost::new` 建立管理器。呼叫 `confirm` 時傳入來源作用域、原觸發控制項、備用目標與當前發布快照。用弱引用連回應用，避免回覆閉包和根視窗互相持有。
2. 建立成功後顯示 `ConfirmView` 的原生視窗。映射完成才接收動作。建立失敗時由呼叫端取消對應業務請求。取消按鈕、退出鍵和標題列關窗都表示取消，確認與取消只交付一次。
3. 移除單一對話框用 `retire`，卸載整個來源用 `detach`。先撤銷已離開的原生目標，再請求復焦。`last_focus` 可查最近的開啟票及復焦結果。父視窗開始關閉時用 `shutdown`，不再嘗試復焦。`counts` 依次回傳互動層數、捲動鎖、尚待結案的位置和已登記訊號數。
4. 其他宿主可使用[固定容量堆疊](../crates/bricks-behavior/src/overlay/dialog.rs)。依次準備、確認定位和啟用。收到 `Pending` 時保留完整攔截票。接受後先取走一次意圖，解除模型借用再執行應用回呼。接手方就緒才呼叫 `handoff` 和 `take_focus`。銷毀樣式與訊號後用正確途徑回報 `released`。強制卸載後仍要取走已接受的意圖，舊的正常退場回呼不再有權結案。

[焦點管理器](../crates/bricks-behavior/src/focus.rs)會略過已退場範圍。若卸載控制項，須先解除其掛載，再以同號開啟另一個範圍。再次開啟同一組常駐節點會恢復它們原有的可用狀態。

## 同步原生發布

[工作台的發布入口](workbench/src/visual/native.rs)接受兩個同步操作。準備階段只取得私有資源。進入安裝階段後，任何失敗都按原生節點可能已改動來處理。宿主應在兩個階段前凍結所有目標的通知，直到獲得最終結果。呼叫時不得保留工作台的借用。

- `Rejected` 代表候選尚未安裝，原有發布及草稿繼續使用。`Installed` 代表新樣式與工作台都已提交。
- `Recovered` 代表原命令失敗，最後正常的內容已經以新編號安裝。請重新取得操作票，避免重送舊命令。還原設定失敗時保留草稿，可重新要求還原。
- `Isolated` 代表工作台已停止輸入。宿主須關閉該視窗並完成資源清理。讀到的最後正常內容只能用於診斷。
- `Unchanged` 表示無須執行原生換色。一般命令已由工作台自行處理，停用命令會被忽略。

GTK4 在發布完成後使用 `Sheet::rebind` 重新綁定動態控制項，保留編輯器和同一份樣式提供器。[原生故障示例](bricks-gtk4/examples/gtk4_lifecycle/publication.rs)包含兩個獨立安裝目標。網頁的非同步回覆仍按[網頁重載](#網頁重載)處理。

## 驗證

```sh
hosts/run.zsh core
hosts/run.zsh check
```

第一行離線執行格式、靜態檢查、核心、配置計數、延遲觀察及兩個獨立實驗室。第二行需要圖形桌面、五種框架的建置環境、Rust 的 rustfmt 與 Clippy 元件及 Python 3。它會檢查圖形套件和三個獨立使用範例，依序開啟十個應用及 Relm4 範例，再做 GTK4 樣式回收。GTK4 另以不接收點擊的透明小視窗執行輸入與三輪關窗檢查。隔離測試在 GPUI 明確觸發繪製，在 Tauri 讀取兩個區塊的實際尺寸及計算樣式。這些檢查可在桌面暫停動畫回呼時執行，沒有量測畫面送至顯示器的時間。每個快速測試程序逾時上限為 30 秒，編譯時間另計。已有快取時可用 `CARGO_NET_OFFLINE=true hosts/run.zsh check`。

十個應用各自核對一次關閉世代、登記數、宿主移除途徑與未結案數。另有[四個 GTK4 執行緒案例](bricks-gtk4/examples/gtk4_lifecycle/workers.rs)，各在前景測試內等待單一測試執行緒實際退出。取消先到時不發布，完成先到時只計一次發布。請勿把測試用的阻塞等待放入正式視窗的事件回呼。

在未安裝圖形框架的機器上，可用 `python3 -B hosts/verify_preview.py` 比對既有紀錄。它會按程序核對十個視窗與三個額外劇本，檢查核心量測、釋放時配置、附錄、一千輪關窗的逐筆狀態，以及元件表是否重複或缺列。這條指令只重驗資料，不會開窗或重新計時。

[驗收記錄](驗收記錄.md) 列出已取得的證據、已知警告、測量邊界及未完成事項。

## 長程驗證與原始資料

以下指令分開執行，需本機 GTK4 圖形桌面與 Python 3。前者以透明小視窗執行一千次映射和關閉。後者以原生按鈕訊號測正常、突發與過載，約需三分半鐘。兩者均在前景依次執行。啟動一般應用時仍是可見且能接收鍵盤的視窗。

```sh
hosts/run.zsh windows
hosts/run.zsh latency
```

結果預設存在 `target/native/gtk4-windows.csv` 與 `target/native/gtk4-latency/`。設定 `CARGO_TARGET_DIR` 可更換輸出根目錄。檢查本次留存的樣本無須重新開窗。

```sh
python3 hosts/verify_windows.py hosts/evidence/gtk4-windows-macos-arm64.csv
python3 hosts/verify_latency.py hosts/evidence/gtk4-latency-macos-arm64
cargo test --locked --offline -p bricks-testkit --test presentation -- --nocapture --test-threads=1
```

設定中心的控制式範例見[呈現介面](../crates/bricks-components/src/presentation.rs)。桌面共用工作台使用局部文字編輯。兩種所有權各自測試，兩者共用凍結、交付與回覆的檢查。跨回合確認要保留 `freeze_save` 傳回的原票，交付時呼叫 `deliver_save`，完成時呼叫 `settle_save`。同步寫入可沿用 `begin_save` 和 `finish_save`，不會自行接受警告。

## 本機交付

`hosts/run.zsh test` 可在不開啟測試視窗的情況下循序檢查兩個桌面工作區的格式、編譯、測試與三個使用端。仍需安裝建置相依。`hosts/run.zsh check` 會接著執行需要鍵盤焦點的視窗劇本。

在工程根目錄執行下列命令。輸出檔放在 `target/rust-ui-bricks/`，這是本機建置產物，清理該目錄會一併移除。

| 命令 | 輸出與驗證 |
|---|---|
| `hosts/run.zsh kit` | [精簡封裝器](kit.py)產生 `rust-ui-bricks-0.2.0-kit.zip`。從解壓副本建置範例與獨立使用端，依指南在旁邊另建一個專案執行編譯檢查 |
| `hosts/run.zsh package` | [源碼封裝器](package.py)產生 `rust-ui-bricks-0.2.0-source.zip`。核心測試及設定範例使用空白套件快取。紀錄範例與五個獨立依賴圖使用本機已有的套件登錄資料，缺少時請先依鎖檔取得依賴。封裝器會離線重跑，核對逐檔雜湊、排除旁帶宿主並比較兩次封裝結果 |
| `hosts/run.zsh pairs` | 五種宿主依序執行明暗驗收，所有輸入和畫布核對成功後才更新兩張對照表 |
| `hosts/run.zsh mac-preview` | [封裝器](mac_preview.py)只產生含一個應用的 `rust-ui-bricks-0.2.0-macos-arm64.zip`，解壓後檢查簽章及 17 個入口的寬窄畫面。舊指令 `mac-kit` 指向相同輸出，僅本機簽章 |

[設定範例](consumers/settings/Cargo.toml)和[紀錄範例](consumers/records/Cargo.toml)各有自己的工作區及鎖檔。源碼包含 `SHA256SUMS`，可在解壓後的根目錄執行 `shasum -a 256 -c SHA256SUMS`。檔案清單用來檢查內容一致性，無法證明發行者身分。

[元件對照表](evidence/component-coverage.tsv)由[登錄表匯出工具](../crates/bricks-testkit/examples/component_coverage.rs)重建。`hosts/run.zsh core` 會重算後逐位元組比對。如要加入新證據，請同步修改對應流程、核對各宿主範例，並以 `cargo run --locked --offline -q -p bricks-testkit --example component_coverage` 取得新表。

## 網頁重載

[工作台候選](workbench/src/visual.rs)先準備可供安裝的外觀。[目標確認](bricks-tauri/src/targets.rs)分別核對編輯器和操作區的識別、序列、基準旗標、樣式摘要及目標清單摘要。第二個確認完成才推進模型。重載撤銷舊請求、待確認的對話框及候選，重新安裝穩定版。測試模式會在第一個確認後真的重載一次，重載後只重試換色。正常使用時沒有自動重載。

如果畫面顯示「同步中斷」，請按「重新載入」。工作台會重新安裝最後確認的外觀。儲存或匯出曾經送出時，請先查看原檔案。程式不會代為重送寫入動作。

[視窗計時](bricks-tauri/src/installation.rs)從載入起等候握手五秒。送出外觀後，兩個區塊共用兩秒確認期限。超過期限，原生端向同一頁查詢一次，另等兩秒。仍無法核對就停止接收修改。導航或關窗會撤銷原頁的等待與通知通道，已排入主執行緒的通知須再次核對身分。

[網頁端](bricks-tauri/frontend/ui.js)會核對原節點、尺寸和主題色。原生端若已經完成安裝，成功回覆卻遺失，網頁端可用同一張票讀回一次原結果。兩個區塊使用各自的安裝序列，與輸入及按鈕命令分開。查詢、確認與讀回都不會替使用者重按按鈕。

當網頁寬度縮至 709 像素以內，操作區會移到編輯與摘要下方。放寬後再回到內容欄。編輯器留在原處，焦點依原控制項識別恢復。輸入法正在組字、輸入超長或對話框開啟時，已穩定頁面的重排會延到下一次可用的畫面更新。

[重排交接](bricks-tauri/src/layout.rs)先保留下一個掛載識別，前端移除舊節點才送回卸載確認。編輯器已確認的原始集合完成後，新區塊會以新請求重新量測同一版主題。不接受剛離開的舊區塊補送的確認。這項機制限定同頁常駐的編輯器和可替換的操作區。

執行 `hosts/run.zsh web-sync` 可依序重跑設定與紀錄的正常、故障、重排中請求關閉、重排中直接銷毀四種情境及明暗配對。測試使用空白暫存目錄，會實際開啟視窗。只有隔離測試才會故意延遲確認、略過查詢、丟棄成功回覆、在換色時自動縮窗或直接銷毀測試視窗。附加 `--record` 可在蘋果晶片的 macOS 上更新[故障與重排紀錄](evidence/integrated-macos-arm64/web-sync.txt)。

關窗測試選在第三次換位，已預留位置 5，原操作區尚未交回許可。一般關窗收到請求就撤銷接手，直到原生銷毀才結案。直接銷毀的測試略過請求，進入銷毀回呼時仍須有可用的頁面和等待。兩種情況都會分別核對計時器、期限、等待階段與通知通道已清空。這項測試需要收到原生銷毀回呼，無法涵蓋程序突然終止。
