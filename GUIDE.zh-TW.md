<p align="left">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo/mark-dark.svg" />
    <source media="(prefers-color-scheme: light)" srcset="assets/logo/mark.svg" />
    <img alt="鏽磚" src="assets/logo/mark.svg" height="76" />
  </picture>
</p>

# Rust UI Bricks（鏽磚）

執行 `hosts/run.zsh` 即可開啟元件圖鑑。主導覽包含元件圖鑑、元件展廳、範例工作台和設定中心，窄窗使用品牌旁的選單。淺色、深色和應用圖示取自[既有標誌目錄](assets/logo/README.md)。應用和公開套件共用 `rust-ui-bricks` 識別，沿用原設定目錄以讀取既有資料。

新專案只要引用 [rust-ui-bricks（鏽磚元件庫）](hosts/原生元件入門.md)。想直接試用可執行 `hosts/run.zsh catalog --open bricks.carousel`，或以 `hosts/run.zsh catalog --new bento target/my-gallery` 產生完整應用。圖鑑提供 96 個單件與 23 組搭配，共 119 份可複製程式。

用 `hosts/run.zsh catalog --open bricks.glass` 試用[液態玻璃面板](hosts/rust-ui-bricks/README.md#可調式液態玻璃)。可微調不透明度、背景模糊、邊緣折射、品牌染色和高光強度。若要套用至工作區，請到「設定中心 → 表面材質 → 玻璃」調整並儲存。

在圖鑑選「基礎件」並搜尋 `bricks.carousel`。移除層級會保留搜尋並找到輪播，清除搜尋則保留基礎件。用 `hosts/run.zsh catalog --open bricks.combo.labels` 試試選取札幌後搜尋清邁。詳見[即時搜尋接入方式](hosts/rust-ui-bricks/README.md#即時搜尋)。

按 ⌘K（其他平台用 Ctrl+K）搜尋目的地。上下鍵變更選取，Tab（定位鍵）在搜尋、目前結果與關閉之間循環，Shift+Tab（反向定位鍵）可以往回移動。整合應用與外部專案共用[快速命令](hosts/rust-ui-bricks/README.md#快速命令)，可查看[焦點與組字的實測範圍](hosts/驗收記錄.md#命令面板的組字交接)。

在圖鑑搜尋「模態對話框」，按「編輯名稱」再按「挑選建議名稱」。輔助技術只會看到最上層的三個建議和一個「關閉」。選取建議只改草稿，按「套用名稱」才會儲存。自訂模態視窗也可以使用[元件庫的焦點與輔助操作介面](hosts/rust-ui-bricks/README.md#導覽浮層和自訂外觀)。詳見[實測與限制](hosts/驗收記錄.md#雙層對話框與輔助操作)。

在圖鑑的「向量圖片與標誌動畫」啟用「此區減少動效」，就能單獨靜止預覽。可直接複製[區域減少動效範例](hosts/rust-ui-bricks/README.md#區域減少動效)，同一視窗的其他區域會沿用原有播放設定。

圖鑑的[即時搜尋](hosts/rust-ui-bricks/README.md#即時搜尋)只用已確認的文字篩選。輸入中文時，即使暫時沒有符合拼音的項目，仍會保留拖入的向量圖與目前選取。[組字驗證](hosts/驗收記錄.md#圖鑑搜尋與組字)涵蓋取消、失焦、延遲確認和連續選字。

設定和工作台共用[儲存與重開規則](hosts/rust-ui-bricks/README.md#儲存途中退出)。若程序在寫入中途退出，重開只載入最後完成替換的版本。[16 種中斷測試](hosts/驗收記錄.md#儲存中斷與重開)逐一核對首次建立和更新的結果。

在圖鑑搜尋 `bricks.dialog` 可以試用[雙層對話框](hosts/rust-ui-bricks/examples/catalog_ui/samples/dialog.rs)。鍵盤能逐層返回，來源離開畫面再掛載時不會自動重開舊彈窗。[驗收步驟](hosts/驗收記錄.md#雙層對話框與來源重掛)涵蓋內層選取、外層提交與焦點回復。

開啟對話框後，快速命令會讓目前元件先處理按鍵。要檢查五種框架的繪製結果，可執行 `hosts/run.zsh display target/display`，用新目錄保存 89 個情境的 1,780 張明暗讀回圖。只驗證桌面圖鑑採用的框架可執行 `hosts/run.zsh display-egui target/egui-readback`。[驗收記錄](hosts/驗收記錄.md#五種框架的繪製讀回)列出各框架取樣位置和實機限制。

[跨欄驗證範例](hosts/rust-ui-bricks/README.md#跨欄驗證與重排)示範用一份相依接收多欄結果。需要多視窗編輯與延後儲存時，可用[表單快照與回覆範例](hosts/rust-ui-bricks/README.md#表單凍結與跨視窗回覆)。執行 `hosts/run.zsh lifecycle` 可重播 35 項[文字、表單、持久化和關窗測試](hosts/驗收記錄.md#儲存重掛與容量)。

需要跨頁全選、分頁查詢和延後確認時，可直接使用[跨頁選取與延後確認範例](hosts/rust-ui-bricks/README.md#跨頁選取與延後確認)。動作票會驗證原始列表與目前資料，拒絕跨視窗回填。刪除後同鍵重加須由應用明確核對。

在圖鑑的「向量圖片與標誌動畫」可直接選取 [八份品牌原稿](assets/logo/)，或拖入本機 SVG（向量圖形）。含中英文的橫標可單獨切換底色，播放、暫停或定位都在同一頁完成。也可直接執行 `hosts/run.zsh app --svg hosts/rust-ui-bricks/examples/orbit.svg`。開發者可用 [原生 SVG（向量圖）範例](hosts/rust-ui-bricks/README.md#原生向量動畫)載入自己的循環動效。

**本機開發預覽**已在 Apple 晶片的 macOS 驗證。五種框架各有獨立診斷入口，正式使用者只需一個鏽磚應用。各框架皆以相同的原生元件繪製和輸入判定進行配對驗收。跨系統、讀屏、真實輸入法及長時間穩定性仍需另驗。

[核心跨目標執行紀錄與重跑方式](research/native-architecture/核心執行.md)涵蓋 Apple 晶片原生執行、Intel 指令轉譯與 WebAssembly（32 位元可攜式執行環境）。故障隔離與程序中止分開驗證。

## 從設計到驗收

[第九版元件設計](hosts/元件設計與驗收.md)說明如何拆分正式值、輸入草稿與繪製，並以[89 項情境](hosts/元件契約.tsv)定義逐項驗收。執行 `python3 -B hosts/portable_map.py` 後開啟 `target/portable-kit/元件接入地圖.html`，可依五種框架篩選、查看實際入口並複製相依設定。地圖分列原生功能、示範流程與平台驗收狀態。詳見[離線地圖與 125 組相依片段的回歸方法](research/portable-design/README.md)。

## 用展廳樣式建立房價、航程與日期範本

執行 `hosts/run.zsh catalog --new bricks.combo.fare target/my-fare` 建立[房價與星等卡片](hosts/rust-ui-bricks/examples/catalog_ui/samples/fare.rs)，再用 `cargo run --manifest-path target/my-fare/Cargo.toml` 啟動。區間滑桿與半星評分和旅程偏好頁共用元件。已有介面框架可直接參閱[按需引用](hosts/按需引用.md#雙端滑桿與星級評分)。

執行 `hosts/run.zsh catalog --new bricks.combo.flight target/my-flight` 建立[航程卡片](hosts/rust-ui-bricks/examples/catalog_ui/samples/flight.rs)，再用 `cargo run --manifest-path target/my-flight/Cargo.toml` 啟動。分段選擇、開關、整數步進器和即時票價共用一個直接相依。用 `hosts/run.zsh preferences` 可查看[完整旅程偏好](hosts/evidence/egui/preferences-1120.png)。

在工作區根目錄執行 `hosts/run.zsh dates` 預覽[日期範本](hosts/evidence/egui/dates-696.png)。執行 `hosts/run.zsh catalog --new dates target/my-dates` 建立只相依於 `rust-ui-bricks` 的專案。[範例程式](hosts/rust-ui-bricks/examples/dates.rs)示範如何設定公休日、往返天數與主題。

## 在既有介面只引用一個元件

[按需引用指南](hosts/按需引用.md)提供三組可直接編譯的開關範例。其他 Rust 介面框架可單選 **89 種規格**與部位樣式。egui（即時模式）與 iced（訊息驅動）各有十八個單選入口，涵蓋按鈕、開關、徽章、核取方塊、單選群組、下拉選單、可搜尋單選框、滑桿、單行文字、多行文字、密碼欄位、分段選擇、整數步進器、[雙端滑桿與星級評分](hosts/按需引用.md#雙端滑桿與星級評分)、[單日與區間月曆](hosts/按需引用.md#單日與區間月曆)與[分格驗證碼](hosts/按需引用.md#只使用展廳樣式的分格驗證碼)。以純核心開關為例，應用只會編譯三個本機庫，無須視窗、圖形後端或註冊表。

```toml
[dependencies]
bricks-components = { path = "../rust_ui_bricks/crates/bricks-components", default-features = false, features = ["switch"] }
```

用 `hosts/run.zsh portable` 檢查單項與相依隔離，或用 `hosts/run.zsh portable-kit` 匯出已驗證的可搬移開發包。原有完整應用可繼續使用預設功能。

## 一個相依組合原生畫面

執行 `hosts/run.zsh settings` 或在展廳按「設定中心」，可開啟同一份原生設定頁。[淺色](hosts/evidence/egui/bricks-settings-1180.png)、[深色](hosts/evidence/egui/settings-dark-760.png)和[窄窗](hosts/evidence/egui/settings-340.png)共用一組版面。獨立應用只需呼叫 `rust_ui_bricks::run_settings()`。要嵌入既有視窗，可用 `SettingsCenter::at` 指定專案目錄。詳見[套件指南](hosts/rust-ui-bricks/README.md#使用原生設定中心)。

新應用可直接複製[工作區範本](hosts/rust-ui-bricks/examples/workspace.rs)，以 `hosts/run.zsh workspace` 試用。它已接好主頁、固定導覽、設定和重開還原。`hosts/run.zsh surfaces` 開啟[卡片材質圖鑑](hosts/evidence/egui/surfaces-1120.png)。設定頁的預覽、主頁和展廳都用相同的卡片繪製函式。

用 `hosts/run.zsh settings` 搜尋設定，或從範例工作台切到「遠端預約」。`hosts/run.zsh remote` 直接開啟可測試斷線、重試及確認的本機示範服務。執行 `hosts/run.zsh scenes target/my-scenes` 可在新目錄重建 11 張原生畫面。

圖鑑可直接取用資料表、清單和分頁。`hosts/run.zsh records` 開啟完整紀錄瀏覽器。單獨查看資料表可用 `hosts/run.zsh app --page bricks.data_table`。使用 `hosts/run.zsh egui records` 仍可單獨試用[列表](hosts/evidence/egui/bricks-records-1180.png)和[深色卡片](hosts/evidence/egui/cards-760.png)。[工作區](hosts/rust-ui-bricks/examples/workspace.rs)可按需用 `.with_records()?` 掛載同一頁。主頁、設定和紀錄共用儲存後的外觀，返回時保留搜尋和勾選。要顯示自己的資料，可直接用 [ListRow（資料列）](hosts/rust-ui-bricks/README.md#使用自己的資料列)，無須開啟示範頁。

用 `hosts/run.zsh preferences` 試用[旅程偏好](hosts/evidence/egui/preferences-1120.png)。[範本](hosts/rust-ui-bricks/examples/preferences.rs)使用與設定中心和展廳相同的原生套件，包含搜尋式單選、時間、雙端滑桿、星級評分、標籤和多行文字。

展廳中的[行程工作台](hosts/evidence/egui/bricks-board-1180.png)支援跨欄搬移、置頂、復原和重做。按「儲存版面」或 ⌘S 後，重開會還原排列。工作台與設定中心共用資料目錄，各自單獨儲存。用 `hosts/run.zsh board` 試用可儲存的雙欄工作台，或執行 `hosts/run.zsh catalog --new board target/my-saved-board` 建立新專案。

用 `hosts/run.zsh catalog --new bricks.block_widget target/my-board` 取得[精簡雙欄範例](hosts/rust-ui-bricks/examples/catalog_ui/samples/blocks.rs)，再執行 `cargo run --manifest-path target/my-board/Cargo.toml`。範例不需要設定中心和內嵌圖鑑。

要直接從完整展廳開發，在工程根目錄執行 `hosts/run.zsh catalog --new bento target/my-gallery`，再執行 `cargo run --manifest-path target/my-gallery/Cargo.toml`。可從 `src/bento/content.rs` 修改品牌、目的地及行程。把 `bento` 換成 `catalog` 可建立只內嵌圖鑑的應用。兩個專案都只有一個直接相依，圖鑑透過套件的選用功能提供。

`hosts/run.zsh kit` 會同時產生開發包及 `target/rust-ui-bricks/rust-ui-bricks-0.2.0-starter.zip`。後者已包含一個整合應用及其引用的元件庫，解壓後可依根目錄說明直接開發。

建包時會逐檔比對原始碼、起始工程與精簡包。若在編譯期間發生版本變動，會列出差異並保留舊包。之後可在工程根目錄執行 `python3 -B hosts/verify_distribution.py` 重查。已另行產生完整源碼包、按需開發包或單一應用包時，可分別加上 `--source`、`--portable` 或 `--mac`。最後一項核對應用內只有一個主執行檔。

建好五個包後，執行 `python3 -B hosts/verify_distribution.py --assemble`，確認來源一致後會把按需包複製到 `target/rust-ui-bricks` 並更新 `SHA256SUMS`。如目錄內已有交付說明及離線盤點，也會記錄這兩份檔案的校驗值。執行 `python3 -B hosts/verify_distribution.py --delivery` 可唯讀複驗交付副本，不依賴按需包的建置目錄。兩個命令都在本機執行。

組裝和複驗都會檢查應用中文名稱、內嵌圖示與明暗標誌原稿。若隨附離線盤點，會從工程重建頁面並比對。帶圖版另核對 356 張畫布和配對表。[展廳比對與回歸方法](research/acceptance-review/README.md#頁面回歸)說明如何核對圖一的卡片邊界、明暗配色與操作差異。

在工程根目錄執行下列命令即可建立[單一相依專案](hosts/rust-ui-bricks/README.md#從範本建立新專案)。把 `preferences` 換成 `bento-start`、`workspace`、`settings` 或 `bricks.combobox` 可選用其他入口。指定的新目錄必須尚未存在。

```sh
hosts/run.zsh catalog --new preferences target/my-app
cargo run --manifest-path target/my-app/Cargo.toml
```

從展廳的「元件圖鑑」或 `hosts/run.zsh catalog` 開啟[原生圖鑑](hosts/evidence/egui/bricks-catalog-1180.png)。可以按元件名稱、分類或方法搜尋，試用後按「複製程式碼」就能取得完整的 `src/main.rs`。96 個單件與 23 組搭配各有一份可執行程式，共 [119 份程式](hosts/rust-ui-bricks/examples/catalog_ui/samples/)。可同時按元件層級與功能分類篩選，用 `hosts/run.zsh catalog --open bricks.tree` 直接試用三態樹狀清單。全部範例只需 `rust-ui-bricks` 一個直接相依。需要一次取出全部範例時，執行 `hosts/run.zsh catalog --export target/catalog-src`，請使用尚未建立的輸出目錄。

想套用[三欄卡片樣式](hosts/evidence/egui/bento-start-1120.png)，先執行 `hosts/run.zsh bento-start`。把[旅程範本](hosts/rust-ui-bricks/examples/bento_start.rs)複製到應用的 `src/main.rs` 即可開始替換內容。`top_bar` 提供固定導覽，`intro` 排入標題與主題按鈕，`bento` 依視窗寬度把三欄折成兩欄或一欄。頁籤和輪播共用同一個選項。天氣、匯率、操作選單和票價趨勢都能在其他頁面單獨使用。選取折線日期或調整人數後，總價、明細和示範換算會同步更新。

以 `hosts/run.zsh bento` 開啟[鏽磚展廳](hosts/evidence/egui/bricks-home-1180.png)。以 `hosts/run.zsh dashboard` 開啟[空間預約](hosts/evidence/egui/bricks-dashboard-1180.png)，實際操作選座、切換會議室和搜尋預約。下方的議程排序、附件拖放和快速命令也直接重用展廳元件。這個[獨立專案](hosts/consumers/dashboard/Cargo.toml)只直接引用 `rust-ui-bricks`。

把下面這行加入應用的 `[dependencies]`，將路徑調整到本機工程位置。

```toml
rust-ui-bricks = { path = "../rust_ui_bricks/hosts/rust-ui-bricks" }
```

```rust
use rust_ui_bricks::prelude::*;

/// <summary>由應用保留偏好，元件自動排版並處理輸入。</summary>
fn main() -> AppResult {
    let mut enabled = true;
    run("工作區", move |page| {
        page.heading("工作區");
        page.themes();
        page.card("preferences", |ui| {
            ui.title("訊息設定");
            ui.switch("到期提醒", &mut enabled);
        });
    })
}
```

[原生元件與開發指南](hosts/rust-ui-bricks/README.md) · [入門表單](hosts/rust-ui-bricks/examples/quick_start.rs) · [空間預約原始碼](hosts/consumers/dashboard/src/main.rs)

`hosts/run.zsh kit` 會將必要的本機元件、範例和鎖檔封裝到 `target/rust-ui-bricks/rust-ui-bricks-0.2.0-kit.zip`。解壓後可以直接引用開發包根目錄。此入口以 egui（原生即時模式介面）繪製，不使用網頁。展廳示範中的預約與交易操作只在本機模擬。

## 快速開始

在工程根目錄選一行執行，關閉視窗即可結束。

```sh
hosts/run.zsh egui settings
hosts/run.zsh egui records
```

把 `egui` 換成 `gtk4`、`iced`、`gpui` 或 `tauri` 即可切換框架。首次建置會依鎖檔下載依賴。[桌面應用與設定說明](hosts/README.md) · [本機實測與 36 項驗收缺口](hosts/驗收記錄.md) · [共用命令與資料](hosts/workbench/src/lib.rs)

- [核心工作區](Cargo.toml) 維持七個純 Rust 套件，無外部依賴。`bricks-tokens` 支援 `no_std`。原生 egui 圖鑑已涵蓋 89 個登錄項目。五宿主的參考應用及獨立驗收另計。
- [桌面工作區](hosts/Cargo.toml) 和 [Tauri 工作區](hosts/bricks-tauri/Cargo.toml) 各有鎖檔。需要圖形介面時才引入框架依賴。Slint、Dioxus、Makepad、Xilem 和自訂渲染器目前只有 `EcosystemBridge` 協議。
- [介面設計原型](research/interface-design/README.md) 保留 16 區圖鑑與視覺研究，供實作核對。

兩個應用都可用頁首的「快速命令」、⌘K 或 Ctrl+K（控制鍵加 K）開啟面板。試著搜尋「紫韻」或「卡片」，按方向鍵選擇，按 Enter（確認鍵）執行。匯出和放棄變更仍會要求確認。[命令與分組操作](hosts/README.md#快速命令) · [命令面板的實測範圍](hosts/驗收記錄.md#快速命令與背景隔離)

在紀錄瀏覽器按「明細」可讀取取件站、預約時間與狀態。「複製編號」取得的 `PK-2414` 可直接貼回搜尋。這筆已取消的印件不能勾選或匯出。[列導覽與複製操作](hosts/README.md#紀錄明細與鍵盤操作) · [頁內範圍回歸](hosts/workbench/tests/record_detail.rs)

在五種桌面宿主的明細中，移到「複製編號」或用鍵盤聚焦就會看到提示。按一次退出鍵收起提示，明細仍開著。[提示元件接入方式](hosts/README.md#工具提示) · [定位與退出測試](crates/bricks-testkit/tests/tooltip.rs)

[錨定浮層的量測流程](hosts/README.md#錨定浮層的量測與投影)已接入五個紀錄瀏覽器的工具提示。每次繪製都以當前版次核對宿主回報的位置，無法放下完整文字時改用行內說明。純 Rust 介面可以按容器安全距離、捲動裁切與鍵盤上方的可視區定位，並拒絕其他視窗或舊版次的回覆。[定位測試與限制](hosts/驗收記錄.md#錨定浮層與量測回報)

[混合負載測試](hosts/驗收記錄.md#混合負載及關閉進度)在連續滿載時核對另一視窗的關閉與整體恢復。[每輪處理上限](crates/bricks-behavior/src/runtime/turn.rs)將取消、完成、輸入、交付及清理分開計數，避免單一來源佔用全部處理時間。

## 本機預覽與元件進度

[離線驗收盤點](research/acceptance-review/README.md)可依框架、分類、操作與證據狀態搜尋元件，並核對 36 項原始案例。執行 `python3 -B research/acceptance-review/build.py` 後，直接開啟 `target/rust-ui-bricks/驗收盤點.html`。

要查實機進度，在「元件與框架」篩選尚未實測、部分實測、實測未通過或待人工覆核。展開未測的配對即可[填寫與匯出觀察單](research/acceptance-review/README.md#填寫與覆核觀察單)。執行 `python3 -B hosts/verify_support.py` 可核對同版繪製環境與各組缺項。

要檢查每項的核心證據，可在「原始案例」中搜尋 `ARCH-01` 至 `ARCH-24`，依名稱查看本輪通過的測試。執行 `hosts/run.zsh scenarios ARCH-01` 可重播四種呈現模式的八步流程。省略編號將逐一重播全部 38 個相關測試，詳見[核對方式與驗收邊界](research/acceptance-review/README.md#計數與核對)。

打開離線盤點的「查看桌面畫面」，可查看 [egui 實際畫面](hosts/evidence/egui)及窄窗操作。預設尺寸的紀錄列表與卡片可直接打開首屏全部六筆明細。[視窗尺寸與縮放的驗證](hosts/驗收記錄.md#視窗尺寸與縮放)

紀錄瀏覽器提供[每頁筆數](hosts/README.md#每頁筆數)。可在 1 到 6 筆間逐筆增減，原頁第一筆仍在畫面上，排序與勾選都保留。[整數步進邏輯](crates/bricks-components/src/number_stepper.rs) · [五種框架的操作驗證](hosts/驗收記錄.md#數字步進器與選取保留)

[egui 組字輸入](hosts/README.md#egui-組字輸入)已接入工作區名稱、取件站、紀錄搜尋和快速命令，取消候選文字或切換欄位不會把拼音寫入正式值。[回歸與限制](hosts/驗收記錄.md#編輯器的組字取消與回填)

執行 `hosts/run.zsh mac-preview` 為 Apple 晶片的 macOS 建立一個鏽磚應用。應用包內只含一個主程式，經過本機臨時簽章，未經 Apple 公證。`hosts/run.zsh package` 另建可移動的源碼包並驗證解壓副本。兩者輸出至 `target/rust-ui-bricks/`。

[元件與宿主對照表](hosts/evidence/component-coverage.tsv)列出 89 × 5 共 445 個配對。原有 140 個參考流程均保留，本輪補齊其餘 305 個，並以 `hosts/run.zsh pairs` 重新驗證全部配對。明暗共 890 次，[逐項證據](hosts/evidence/bricks-pairs.tsv)包含操作、輸入數、預期及前後畫布指紋。比對範圍是交給各框架的共用繪製結果。

兩個應用共用[開關、核取方塊與單選群組](crates/bricks-components/src/choice.rs)。在紀錄瀏覽器勾選第一筆，可看到本頁進度為 20%。按「全選本頁」後輸入沒有匹配的搜尋詞，再按「清除搜尋」。[選取摘要](crates/bricks-components/src/selection.rs)會保留五筆並排除停用列。另有[獨立應用範例](hosts/consumers/records/src/main.rs)示範直接讀取畫面上的無障礙節點。

在紀錄瀏覽器切換到「表格」，先按「取件區」，勾選「多欄排序」再按「編號」。結果會先依取件區、再依編號升序排列。列表、卡片和表格共用選取與排序。[表格模型](crates/bricks-components/src/record_table.rs) · [操作步驟](hosts/README.md#紀錄表格) · [交錯操作測試](crates/bricks-testkit/tests/record_table.rs)

在「篩選與統計」展開面板，勾選南區和港區，應看到 10 筆符合、9 筆可選。再勾選「已停用」只留下 2414。收合後仍能移除條件。匯出涵蓋全部勾選，確認視窗會列出被搜尋或篩選隱藏的印件編號。[組合篩選模型](crates/bricks-components/src/record_filters.rs) · [操作與預期結果](hosts/README.md#組合篩選與匯出範圍) · [逐頁核對](crates/bricks-testkit/tests/record_filters.rs)

五種框架的十個應用已接入[共用視窗關閉流程](hosts/README.md#視窗建立與關閉)。關窗時停止接收操作，等框架移除視窗並釋放已登記的工作台、訂閱與資源後才結案。[逐程序結果](hosts/驗收記錄.md#十個桌面應用的關窗證據)列出各框架採用的證據。GTK4 另驗證[執行緒退出順序](hosts/bricks-gtk4/examples/gtk4_lifecycle/workers.rs)和[一千輪原生視窗與移交](hosts/驗收記錄.md#關閉與移交的驗證範圍)。[核心回歸測試](crates/bricks-testkit/tests/window_cleanup.rs)涵蓋四類清理與緊急移交。

五種框架也共用[確認與焦點交接](hosts/README.md#確認與焦點交接)。取消放棄時保留草稿並回到原按鈕，確認還原後回到主欄位。兩個視窗即使同時詢問是否匯出，也只能回答自己開啟的那一次。[回歸測試與各宿主的證據](hosts/驗收記錄.md#五種框架的確認與復焦)

GTK4 的設定中心和紀錄瀏覽器共用[原生對話框與焦點交接](hosts/README.md#原生對話框與焦點交接)。在設定中心儲存名稱後再編輯，取消還原會保留草稿，確認還原會回到上次儲存的內容。換色時若部分控制項已改變，工作台會以新編號重裝最後正常的主題。[故障測試](hosts/驗收記錄.md#原生發布失敗與回復)列出準備失敗、部分安裝及無法回復時的實際行為。

## 純 Rust 核心與宿主適配工作區（84 條指定路徑零堆積配置）

[V8 全鏈路加固與 89 組件 0GC 統一架構規格](research/interface-design/V8-全鏈路加固無障礙焦點響應式與0GC統一架構規格.md) · [V7 89 種組件完整分類與跨宿主總架構](research/interface-design/V7-Rust原生組件庫完整分類整合與跨宿主架構總覽.md) · [V6 十庫精粹與 Bento 美學架構規格](research/interface-design/V6-十庫精粹與Bento美學架構規格.md) · [十三庫全元件原生 Rust 復刻總體架構與實作方案](research/web-ui-component-libraries/Rust-UI-Bricks-十三庫全元件原生Rust復刻總體架構與實作方案.md) · [V5 多元風格與自定義架構規格](research/interface-design/V5-多元風格與自定義架構設計規格.md) · [工作區配置](Cargo.toml)

- [`bricks-tokens`](crates/bricks-tokens/src/lib.rs)：**`#![no_std]`** 基礎權杖庫——27 種永不回繞檢查識別（含 `BricksId` ＋ `IdAllocator::next_id`）、統一 `SemanticTone`、**256 階 IEC 61966-2-1 編譯期 sRGB 查找表**與跨引擎色彩轉換（`to_rgba_u8`/`to_rgba_f32`/`to_linear_f32`/`to_hex_buf`/`meets_contrast_over_layers`）、**18 品牌 × 2 明暗（36 色盤、1,476 組主對比＋216 組語義徽章對比 ＝ 1,692 組 WCAG 2.2 全合格）**、**12 種表面材質（含 `Bento`）**、**視覺資源權杖（`TextRoleSpec`/`SemanticIcon`/`MotionSpec`/`ShadowSpec`/`FocusRingSpec`）**、**極端自訂表面 0GC 自動收斂引擎**與強化版 PNG IHDR 防炸彈／SVG XSS・XXE・SSRF 驗證器。
- [`bricks-resolve`](crates/bricks-resolve/src/lib.rs)：`Inherit`/`Set`/`Reset` 作用域繼承樹（含 TH-05 父層覆寫保留與分模式 `lightAccent`/`darkAccent`）、兩階段 `ThemePublisher` 原子視窗發布與 `publish_appearance`、**完整 `AppearanceInput` 響應式多表面查詢（`query_button`/`query_field`/`query_surface`/`query_control`/`query_overlay`/`query_badge`/`query_typography`/`query_motion`）**、FIPS 180-4 `Sha256`（含 0GC `to_hex_bytes`）、嚴格 `Decimal`、`CatalogVersion`、160 位元組 `.bricks-theme` 快照（完整多分支 DFS 循環檢測）、O(N) 嚴格 `.bricks.json` 解析＋序列化與 DTCG 2025.10 匯入器。
- [`bricks-behavior`](crates/bricks-behavior/src/lib.rs)：包含[固定文字與提議票](crates/bricks-behavior/src/text.rs)、[按鈕輸入與交付](crates/bricks-behavior/src/button.rs)、[工作完成與退出](crates/bricks-behavior/src/completion.rs)、可回收視窗槽位之 `Runtime`/`WindowSession`、`ActionSlot`、`FormEngine`（驗證票單次消耗防重放與動態欄位卸除）、`ComboboxEngine`、`OverlayArbiter`（模態屏障＋捲動策略＋Floating UI 管線）、`ManipulationEngine`、`MotionTimeline`、`TreeEngine`（前序原位延遲載入）、`CalendarEngine`（O(1) 停用區間檢測）、導覽與行動手勢、`ZoneLayoutEngine`、V6 十庫引擎、V7 八組控制引擎，以及 **V8 四大基礎引擎（`FocusManager` 焦點陷阱／還原、`ShortcutRouter` 快捷鍵仲裁、`solve_responsive_layout` 斷點與四種捲軸預算、`UndoRedoStack` 有界環狀復原／重做）**。
- [`bricks-list-data`](crates/bricks-list-data/src/lib.rs)：泛型 `ListStore<K, N>`（含滿載單調下界 `tombstone_floor` 嚴守 INV-31、自動分離選取清理與 `ListNavKey` 鍵盤導覽）、跨頁 `SelectionActionTicket`、`QueryTicket`、**Fenwick Tree O(log N) 可變列高虛擬視口 `VariableVirtualViewport`**（支援動態 `insert_row`/`remove_row` 保留實測高度）、`ColumnLayoutEngine` 與 **TanStack 風格 `TableEngine<C, S>`**（支援 `sync_pins_to_layout` 雙向同步）。
- [`bricks-components`](crates/bricks-components/src/lib.rs)：**89 種零孤兒、零堆積借用優先純 Rust 組件規格**（補齊 `InfiniteScrollSpec`）、**編譯期靜態 10 領域 × 4 分級註冊表 `COMPONENT_REGISTRY`**（`CorePrimitive=20`/`StatefulEngine=41`/`CompositePattern=14`/`DomainShowcase=14`）、**0GC `A11yNodeSnapshot` 無障礙節點投影（相容 AccessKit / AT-SPI / WAI-ARIA）**、無矛盾 12 宿主能力矩陣，以及純 Rust 無頭參考應用。[設定中心呈現接法](crates/bricks-components/src/presentation.rs)可用四種模式對照[八步軌跡](hosts/evidence/presentations.csv)。
- [`bricks-adapters`](crates/bricks-adapters/src/lib.rs)：密封 `HostAdapter` 五類官方適配引擎契約（`EguiAdapter`、`Gtk4Adapter`/`Relm4ControllerGuard`、`IcedAdapter`、`GpuiAdapter`、`TauriBridge`——全數完成 V8 協議與邊界加固），以及 **跨宿主統一 0GC 投影 `UniversalFrameTokens`、`project_a11y_node`、`ComponentHostPlan` 與 `EcosystemBridge`**（此套件只含純 Rust 協議與投影層，圖形框架接入見 [hosts](hosts/README.md)）。
- [`bricks-testkit`](crates/bricks-testkit/src/lib.rs)：[V8 全鏈路安全加固與新引擎驗收](crates/bricks-testkit/tests/v8_hardening_and_contracts.rs)、[全域不變量驗收](crates/bricks-testkit/tests/invariants.rs)、[V7/V8 89 組件註冊表／控制引擎與跨宿主統一投影驗收](crates/bricks-testkit/tests/v7_unified_library.rs)、[V6 十庫精粹與 Bento 驗收](crates/bricks-testkit/tests/v6_ten_libs_and_bento.rs)、[V5 多元風格與分區區塊驗收](crates/bricks-testkit/tests/custom_themes_and_layout.rs)、[主題格式與 2,500 次模糊測試](crates/bricks-testkit/tests/theme_format_and_fuzz.rs)、[擴展元件與五類宿主適配驗收](crates/bricks-testkit/tests/adapters_and_widgets.rs)與[全域計數配置器 0GC 證明](crates/bricks-testkit/tests/zero_gc_proof.rs)。另見[跨視窗、重掛、容量及隨機重播回歸測試](crates/bricks-testkit/tests/host_regressions.rs)、[視窗計數與識別上限](crates/bricks-testkit/tests/runtime_ledger.rs)及[混合操作與失敗縮減](crates/bricks-testkit/tests/replay.rs)。[本輪核心](research/native-architecture/核心執行.md)原生通過 **356 項**。[桌面整合](hosts/驗收記錄.md)共 238 項，含 213 項程式庫與整合測試、11 項圖鑑及 14 項展廳測試。另見[明暗主題與局部覆寫](hosts/rust-ui-bricks/README.md#從同一份主題檔切換明暗和作用域)、[彈層與焦點交接](hosts/rust-ui-bricks/README.md#彈層與焦點交接)、[資料列表與穩定排序](hosts/rust-ui-bricks/README.md#資料列表與穩定排序)、[型別化欄位與驗證](hosts/rust-ui-bricks/README.md#型別化欄位與驗證)、[放置線與焦點](hosts/驗收記錄.md#放置線與焦點)、[欄寬、分欄與滑桿](hosts/rust-ui-bricks/README.md#欄寬分欄與滑桿)及[受控排序接入範例](hosts/rust-ui-bricks/README.md#受控排序與延後發布)。配置計數涵蓋 84 條指定路徑，宿主繪製與檔案操作另計。

```sh
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --release --package bricks-testkit --test zero_gc_proof -- --nocapture
```

[歷史文件移轉與保存對帳](research/移轉與保存對帳.md) · [歷史搬移證據與重驗](research/歷史搬移證據與重驗.md) · [83 個交付檔案的 SHA-256 清單](research/交付檔案.sha256)。已識別的歷史工作區完成整樹搬移，原始工具紀錄與目前目錄識別、交付包摘要均已核對。

## 介面設計與操作原型

[Rust UI Bricks（鏽磚）介面設計總覽（V8）](research/interface-design/README.md) · [V6 十庫精粹與 Bento 美學架構規格](research/interface-design/V6-十庫精粹與Bento美學架構規格.md) · [V5 多元風格與自定義架構規格](research/interface-design/V5-多元風格與自定義架構設計規格.md) · [深度分析與優化報告](research/interface-design/介面設計分析與優化報告.md) · [樣式與元件規格](research/interface-design/樣式與元件規格.md) · [操作走查與驗收](research/interface-design/操作走查與驗收.md)

離線原型涵蓋 **6 個互聯頁面**、**18 套品牌色盤**（10 經典含 V6 冰川清透／北歐原木 + 8 風格與遊戲主題；36 組明暗 **1,476 對主對比 ＋ 216 對徽章對比 WCAG 2.2 全合格**）、**12 種表面材質（含 Bento）**、**8 種程式化背景紋理（含純淨與 7 紋理）**、**自定義色彩／背景／圖片／分區／區塊工坊**、**cmdk 模糊評分＋巢狀子頁 `⌘K` 命令面板**、**Sonner 堆疊展開＋Promise 原地轉態通知**與 **16 區 74 規格瀏覽器互動元件**（對應純 Rust 工作區 89 種零孤兒規格）：
- [Bento 美學與十庫互動展廳](research/interface-design/prototype/bento.html)：集結 `input-otp`、`number-flow`、`embla-carousel`、`dnd-kit` 可排序行程、`react-day-picker` 區間日曆、互動機艙選座矩陣、`TanStack Table`、`react-dropzone`（含惡意 SVG 攔截）、`floating-ui` 自動翻轉箭頭與 `sonner` 堆疊通知。
- [自定義風格與版面工坊](research/interface-design/prototype/studio.html)：8 套一鍵主題風格包（賽博／二次元／漫畫／五大遊戲風）、自定義色彩即時自動 WCAG 收斂、漸層／紋理／內建向量藝術場景與本機圖片上傳（含保護性 Scrim 與記憶體清理）、多獨立風格分區（`.theme-scope`）與可編排區塊畫布、嚴格 V5/V6 `.bricks.json` 一鍵匯出。
- [元件圖鑑與樣式工坊](research/interface-design/prototype/components.html)：13 組一鍵風格預設、18 品牌 × 12 材質 × 8 紋理即時切換、16 區 74 規格企業／行動／遊戲 HUD／二次元／漫畫與 V6 十庫精粹元件。
- [工作台總覽](research/interface-design/prototype/overview.html)、[紀錄瀏覽器](research/interface-design/prototype/records.html)、[設定中心](research/interface-design/prototype/settings.html)：保留既有完整營運流程、雙視圖跨頁選取與可搜尋組合框契約。

[V6 Bento · 冰川清透](research/interface-design/previews/bento-frost.png) · [V6 Bento · 北歐原木](research/interface-design/previews/bento-nordic.png) · [V6 Bento · 深空冰川](research/interface-design/previews/bento-dark.png) · [元件圖鑑的「向量圖片與標誌動畫」 · 賽博霓虹](research/interface-design/previews/studio-cyberpunk.png) · [元件圖鑑的「向量圖片與標誌動畫」 · 漫畫×二次元分鏡](research/interface-design/previews/studio-manga-anime.png) · [本輪檔案摘要](research/interface-design/交付檔案.sha256)

## 首版設計規格

- [原生 Rust 物件設計與 MVC、MVP、MVVM、MVU 比較](research/native-architecture/README.md) · [生命週期、容量與零配置驗收方案](research/native-architecture/執行期與驗收.md) · [36 項待驗證案例](research/native-architecture/驗收案例.tsv)
- [純 Rust 元件 API 規格](research/web-ui-component-libraries/Rust-UI-Bricks-首版純Rust-API規格.md) · [API 必過情境](research/web-ui-component-libraries/Rust-UI-Bricks-首版純Rust-API規格.md#12-api-必過情境)
- [可搜尋單選組合框契約](research/web-ui-component-libraries/Rust-UI-Bricks-可搜尋單選組合框契約.md) · [取件站逐步走查](research/web-ui-component-libraries/Rust-UI-Bricks-可搜尋單選組合框契約.md#1-先走完一次取件站選擇) · [24 項必過情境](research/web-ui-component-libraries/Rust-UI-Bricks-可搜尋單選組合框契約.md#10-必過情境) · [純 Rust 重播與導覽比較](research/combobox-contract-lab/README.md)
- [彈層定位、焦點與關閉契約](research/web-ui-component-libraries/Rust-UI-Bricks-彈層定位焦點與關閉契約.md) · [13 套函式庫的彈層對照](research/web-ui-component-libraries/Web-元件庫原始碼比較.md#彈層定位焦點與關閉的機制對照) · [定位與視覺聯合驗收](research/web-ui-component-libraries/Rust-UI-Bricks-首版設計系統落地方案.md#彈層定位焦點與視覺聯合驗收)
- [資料列表選取與查詢契約](research/web-ui-component-libraries/Rust-UI-Bricks-資料列表選取與查詢契約.md) · [列表必過情境](research/web-ui-component-libraries/Rust-UI-Bricks-資料列表選取與查詢契約.md#22-列表必過情境) · [跨庫資料列表比較](research/web-ui-component-libraries/Web-元件庫原始碼比較.md#資料列表選取與查詢的機制對照)
- [表單狀態與驗證契約](research/web-ui-component-libraries/Rust-UI-Bricks-表單狀態與驗證契約.md) · [表單必過情境](research/web-ui-component-libraries/Rust-UI-Bricks-表單狀態與驗證契約.md#17-表單必過情境) · [跨庫表單比較](research/web-ui-component-libraries/Web-元件庫原始碼比較.md#表單狀態與驗證的機制對照)
- [主題檔案格式與相容性規格](research/web-ui-component-libraries/Rust-UI-Bricks-主題檔案格式與相容性規格.md) · [原生快照容器](research/web-ui-component-libraries/Rust-UI-Bricks-主題檔案格式與相容性規格.md#10-原生快照容器) · [固定記錄布局](research/web-ui-component-libraries/Rust-UI-Bricks-主題檔案格式與相容性規格.md#102-固定記錄布局) · [識別雜湊輸入](research/web-ui-component-libraries/Rust-UI-Bricks-主題檔案格式與相容性規格.md#103-resolvedid-與-snapshotid-的精確輸入)
- [Tauri、GPUI、egui、iced、GTK4 適配規格](research/web-ui-component-libraries/Rust-UI-Bricks-Tauri-GPUI-egui-iced-GTK4-適配規格.md) · [Tauri 發布與信任邊界](research/web-ui-component-libraries/Rust-UI-Bricks-Tauri-GPUI-egui-iced-GTK4-適配規格.md#8-tauri-適配與信任邊界) · [發布集合與恢復](research/web-ui-component-libraries/Rust-UI-Bricks-Tauri-GPUI-egui-iced-GTK4-適配規格.md#85-視窗發布集合重載與恢復)
- [生命週期、0GC 與驗收規格](research/web-ui-component-libraries/Rust-UI-Bricks-生命週期-0GC與驗收規格.md) · [規格反例與修正追蹤](research/web-ui-component-libraries/Rust-UI-Bricks-生命週期-0GC與驗收規格.md#規格反例與修正追蹤) · [需求追蹤與發布閘門](research/web-ui-component-libraries/Rust-UI-Bricks-生命週期-0GC與驗收規格.md#需求追蹤與發布閘門)
- [Rust 宿主固定版本與證據](research/web-ui-component-libraries/Rust-宿主固定版本與證據.md) · [34 筆固定原始檔](research/web-ui-component-libraries/rust-host-sources.tsv)

以上文件均為設計定稿候選，尚無正式適配器通過全部驗收。0GC 只涵蓋明示的 Bricks 路徑，不擴大為全應用保證。

### 已收斂的核心決策

| 議題 | 首版取捨 |
|---|---|
| 主題管線 | `ThemeSpec → ResolvedSnapshot → AssembledStyle → HostStyle`，同一輪只讀同一發布 |
| 主題來源 | 嚴格 JSON `.bricks.json`，只用 `Inherit`、`Set`、`Reset` 與有界 `when` 選擇器，單檔自我包含，拒絕任意 CSS、URL 與程式碼 |
| 原生快照 | `.bricks-theme` 採 160 位元組標頭、三個 SHA-256、固定 Declarations／Values／Resources 記錄、有界 section 與安全讀取，`ResolvedId` 和 `SnapshotId` 分開 |
| 目錄相容 | 目錄版本採數值 `major.minor`，同 major 只隔離可忽略新增，既有語義衝突或新記錄布局一律拒絕，`PartId` 不跨程序 |
| 元件 API | 借用規格更新既有掛載，識別不回繞，單一 `IntentSink::dispatch`，應用回呼在內部鎖外執行 |
| 原生發布 | 每視窗單一寫入者，候選獨立準備，失敗保留穩定版，回復也建立新發布識別 |
| Tauri 發布 | `Stable → Preparing → Committing → Stable`，凍結目標集合並取得全部存活目標的 `Applied Ack`，重載經 `Recovering` 重建基準，不以 `eval` 返回判定套用 |
| 環境驗證 | `AppearanceInput` 與 `EnvironmentRevision` 綁定同輪樣式、量測和對比證據，系統強制色先標環境待驗，呈現改變走新發布 |
| 生命週期 | 視窗、掛載、請求、動作、動畫與查詢都有單一終態，舊結果零公開效果，業務副作用另由應用管理。明確關閉等待 `Closed`，`Drop` 只走緊急失效與擁有權移交，無法交付的意圖明確進 `Abandoned` |
| 資料列表 | `CollectionId + RowKey + RowIncarnation` 定址，集合、順序、選取、條件、請求與視口版次獨立。全選範圍、範圍錨點、樹狀政策、動作票、排序篩選、游標與查詢票都有明確契約，晚到結果使用最新選取 |
| 表單與提交 | 應用擁有值、局部草稿與只借語義三種接入。驗證票綁定值、規則、掛載與請求版次，部分驗證保留未選回饋，提交先凍結快照，UI 交付與業務成功分開 |
| 可搜尋單選 | 搜尋文字、導覽目標、活動項、待答提議與正式值分開。正式編輯立即撤銷舊查詢，組字確認不選取，候選確認不送表單。未解草稿在失焦後仍能更正，回復原值不復活舊提交 |
| 彈層與定位 | 五種呈現與模態性、焦點範圍、關閉政策、捲動政策及層級分開。每次開啟有新世代，單一視窗仲裁輸入，堆疊按識別精確移除。十二個基本候選、每版兩次量測、三次跨版交替後結束，幾何過期只擋幾何依賴關閉 |
| 直接操作 | 拖曳排序、欄寬、分割器、滑桿、邊緣手勢與外部拖放共用 `ManipulationId` 狀態機。門檻前不顯示預覽，單一視窗單一手勢擁有者，捲動有餘裕即讓出，結構非法由核心拒絕。`DropAccepted` 與 `Committed` 分開，受控模式先恢復原順序，卸載釋放全部資源 |
| 效能與安全 | 冷熱成本分開，指定路徑才承諾零配置，核心互動 P99 2 ms 與 60 Hz 幀預算列為待驗收目標 |

首版不追求任意 CSS 級聯、全應用 0GC、跨重載或崩潰的業務 exactly-once，也不宣稱 Rust 與 WebView 有共同像素提交。這些邊界須由產品文件與驗收證據共同維持。

## Web 元件庫研究

- [13 套元件庫的組合框與選取器比較](research/web-ui-component-libraries/Web-元件庫原始碼比較.md#可搜尋單選與組合框的機制對照) · [4,480 條查詢腳本](research/combobox-contract-lab/README.md#四輪交錯比較) · [三種導覽策略與單頁計時](research/combobox-contract-lab/README.md#方向鍵要不要建索引)
- [彈層、定位、焦點與關閉的跨庫對照](research/web-ui-component-libraries/Web-元件庫原始碼比較.md#彈層定位焦點與關閉的機制對照) · [OVL 必過情境](research/web-ui-component-libraries/Rust-UI-Bricks-彈層定位焦點與關閉契約.md#18-必過情境) · [五類宿主與 Tauri 定位 Ack](research/web-ui-component-libraries/Rust-UI-Bricks-Tauri-GPUI-egui-iced-GTK4-適配規格.md#87-彈層訊息定位-ack-與恢復)
- [資料列表選取與查詢的跨庫對照](research/web-ui-component-libraries/Web-元件庫原始碼比較.md#資料列表選取與查詢的機制對照) · [列表視覺聯合驗收](research/web-ui-component-libraries/Rust-UI-Bricks-首版設計系統落地方案.md#資料列表狀態與視覺聯合驗收)
- [直接操作與幾何事務的跨庫對照](research/web-ui-component-libraries/Web-元件庫原始碼比較.md#直接操作與幾何事務的機制對照) · [拖曳、把手與滑桿視覺聯合驗收](research/web-ui-component-libraries/Rust-UI-Bricks-首版設計系統落地方案.md#直接操作與視覺聯合驗收)
- [13 套 Web 元件庫原始碼比較](research/web-ui-component-libraries/Web-元件庫原始碼比較.md) · [五個機制的深入對照](research/web-ui-component-libraries/Web-元件庫原始碼比較.md#五個機制的深入對照)
- [Rust UI Bricks 設計理念與能力模型](research/web-ui-component-libraries/Rust-UI-Bricks-設計理念與能力模型.md) · [設定中心與紀錄瀏覽器的視覺方案](research/web-ui-component-libraries/Rust-UI-Bricks-設計理念與能力模型.md#從元件圖鑑走到完整頁面)
- [Rust UI Bricks 架構與驗收方案](research/web-ui-component-libraries/Rust-UI-Bricks-架構與驗收方案.md) · [實作順序與驗收](research/web-ui-component-libraries/Rust-UI-Bricks-架構與驗收方案.md#實作里程碑與驗收閘門)
- [Rust UI Bricks 首版設計系統落地方案](research/web-ui-component-libraries/Rust-UI-Bricks-首版設計系統落地方案.md) · [首批宿主的按鈕接入判斷](research/web-ui-component-libraries/Rust-UI-Bricks-首版設計系統落地方案.md#同一個按鈕如何接上首批宿主)
- [Rust UI Bricks 視覺資源與動態契約](research/web-ui-component-libraries/Rust-UI-Bricks-視覺資源與動態契約.md) · [透明色彩、字型、圖示與減少動效](research/web-ui-component-libraries/Rust-UI-Bricks-視覺資源與動態契約.md#首版決策摘要) · [純 Rust 契約模型](research/visual-contract-lab/README.md)
- [Web 固定版本與原始碼證據](research/web-ui-component-libraries/來源與證據.md) · [Web 390 筆來源與檔案摘要](research/web-ui-component-libraries/sources.tsv) · [Rust 34 筆固定原始檔](research/web-ui-component-libraries/rust-host-sources.tsv)，兩份清單合計 424 筆

### 設計深化

- [試選與回復](research/web-ui-component-libraries/Rust-UI-Bricks-設計理念與能力模型.md#讓使用者能試選也能回復) · [組合框介面](research/web-ui-component-libraries/Rust-UI-Bricks-首版純Rust-API規格.md#610-可搜尋單選組合框) · [可搜尋單選與視覺聯合驗收](research/web-ui-component-libraries/Rust-UI-Bricks-首版設計系統落地方案.md#可搜尋單選與視覺聯合驗收) · [跨宿主投影與失敗回退](research/web-ui-component-libraries/Rust-UI-Bricks-可搜尋單選組合框契約.md#8-跨宿主投影與失敗回退)
- [彈層開啟、攔截、退場與強制卸載](research/web-ui-component-libraries/Rust-UI-Bricks-生命週期-0GC與驗收規格.md#53-對話框與其他彈層) · [彈層目錄與共用表面](research/web-ui-component-libraries/Rust-UI-Bricks-主題檔案格式與相容性規格.md#41-彈層目錄與共用表面) · [純 Rust 彈層 API](research/web-ui-component-libraries/Rust-UI-Bricks-首版純Rust-API規格.md#68-彈層定位與關閉)
- [直接操作與幾何事務](research/web-ui-component-libraries/Rust-UI-Bricks-直接操作與幾何事務契約.md) · [必過情境](research/web-ui-component-libraries/Rust-UI-Bricks-直接操作與幾何事務契約.md#23-必過情境) · [五類宿主映射](research/web-ui-component-libraries/Rust-UI-Bricks-Tauri-GPUI-egui-iced-GTK4-適配規格.md#35-直接操作與幾何事務) · [主題部位與行為邊界](research/web-ui-component-libraries/Rust-UI-Bricks-主題檔案格式與相容性規格.md#42-直接操作目錄與行為邊界)
- [表單狀態與驗證](research/web-ui-component-libraries/Rust-UI-Bricks-表單狀態與驗證契約.md) · [重設、清空與清除回饋](research/web-ui-component-libraries/Rust-UI-Bricks-表單狀態與驗證契約.md#9-重設清空與清除的精確語義) · [提交狀態機](research/web-ui-component-libraries/Rust-UI-Bricks-表單狀態與驗證契約.md#10-提交是獨立狀態機)
- [局部換膚與彈層的上游對照](research/web-ui-component-libraries/Web-元件庫原始碼比較.md#局部換膚與彈層的邊界) · [同一視窗內的主題覆蓋](research/web-ui-component-libraries/Rust-UI-Bricks-設計理念與能力模型.md#同一視窗內的主題覆蓋)
- [換膚準備與發布](research/web-ui-component-libraries/Rust-UI-Bricks-架構與驗收方案.md#換膚準備與發布) · [巢狀作用域的原生映射](research/web-ui-component-libraries/Rust-UI-Bricks-架構與驗收方案.md#巢狀作用域的原生映射)
- [響應式與方向的機制對照](research/web-ui-component-libraries/Web-元件庫原始碼比較.md#響應式與方向的機制對照) · [版面切換的發布條件](research/web-ui-component-libraries/Rust-UI-Bricks-架構與驗收方案.md#版面切換的發布條件) · [重排與彈層聯合驗收](research/web-ui-component-libraries/Rust-UI-Bricks-首版設計系統落地方案.md#重排與彈層聯合驗收)
- [捲軸寬度預算、巢狀容器與單欄降級](research/web-ui-component-libraries/Rust-UI-Bricks-架構與驗收方案.md#捲軸寬度預算與單欄降級) · [四種捲軸模型與焦點驗收](research/web-ui-component-libraries/Rust-UI-Bricks-首版設計系統落地方案.md#四種捲軸模型與聯合驗收)
- [首批宿主能力矩陣](research/web-ui-component-libraries/Rust-UI-Bricks-設計理念與能力模型.md#首批宿主能力矩陣) · [語義角色、樣式部位與宿主節點](research/web-ui-component-libraries/Rust-UI-Bricks-設計理念與能力模型.md#語義角色樣式部位與宿主節點)
- [狀態組合與啟動規則](research/web-ui-component-libraries/Rust-UI-Bricks-首版設計系統落地方案.md#狀態組合與啟動規則) · [邊界、前景與焦點的配對驗收](research/web-ui-component-libraries/Rust-UI-Bricks-首版設計系統落地方案.md#邊界前景與焦點的配對驗收)
- [權杖匯入的最小驗收](research/web-ui-component-libraries/Rust-UI-Bricks-首版設計系統落地方案.md#權杖匯入的最小驗收) · [宿主投影與失敗證據](research/web-ui-component-libraries/Rust-UI-Bricks-首版設計系統落地方案.md#宿主投影與失敗證據) · [多視窗草稿與持久化衝突](research/web-ui-component-libraries/Rust-UI-Bricks-首版設計系統落地方案.md#多視窗草稿與持久化衝突)
- [半透明色彩的實際對比](research/web-ui-component-libraries/Rust-UI-Bricks-視覺資源與動態契約.md#半透明不是一張永遠合格的配對證書) · [字型資源與文字塑形](research/web-ui-component-libraries/Rust-UI-Bricks-視覺資源與動態契約.md#字體是帶資源與度量的角色配方) · [圖示語義與資源](research/web-ui-component-libraries/Rust-UI-Bricks-視覺資源與動態契約.md#圖示要共用語義不強制同一張圖) · [動畫中斷與完成](research/web-ui-component-libraries/Rust-UI-Bricks-視覺資源與動態契約.md#中斷與完成比曲線更重要)
- [新目錄的前向讀取](research/web-ui-component-libraries/Rust-UI-Bricks-主題檔案格式與相容性規格.md#121-新目錄內容的前向讀取) · [環境覆蓋與實際對比](research/web-ui-component-libraries/Rust-UI-Bricks-主題檔案格式與相容性規格.md#62-環境覆蓋與實際對比的階段)
- [未顯式關閉與 Drop](research/web-ui-component-libraries/Rust-UI-Bricks-生命週期-0GC與驗收規格.md#33-未顯式關閉與-drop) · [已接受意圖的交付](research/web-ui-component-libraries/Rust-UI-Bricks-生命週期-0GC與驗收規格.md#56-已接受意圖的交付) · [Tauri 握手與頁面世代](research/web-ui-component-libraries/Rust-UI-Bricks-Tauri-GPUI-egui-iced-GTK4-適配規格.md#83-握手與頁面世代)

## 前期 Rust 研究

| 研究階段 | 文件 |
|---|---|
| 原始碼比較 | [Twill、shadcn-rs、GPUI Kit 原始碼研究與架構設計](research/rust-prototypes/outputs/Rust-UI-原始碼研究與架構設計.md) |
| 第二階段 | [egui、iced 實證與決策](research/rust-prototypes/outputs/Rust-UI-第二階段實證與決策.md) |
| 第三階段 | [互動流程、幾何與瀏覽器效能實驗](research/rust-prototypes/outputs/Rust-UI-第三階段實驗記錄.md) |
| 第四階段 | [九端實測](research/rust-prototypes/outputs/Rust-UI-第四階段九端實測.md) |
| 第五階段 | [十端驗證](research/rust-prototypes/outputs/Rust-UI-第五階段十端驗證.md) |
| 十二端 | [十二端實測、證據限制與開發方案](research/rust-prototypes/outputs/Rust-UI-十二端實測與可執行架構方案.md) |
| GTK4 局部換膚 | [實測範圍](research/web-ui-component-libraries/Rust-UI-Bricks-架構與驗收方案.md#gtk4-局部換膚實測) · [探針原始碼](research/rust-prototypes/gtk-scope-probe/scope_probe.c) · [macOS 執行日誌](research/rust-prototypes/gtk-scope-probe/macos-gtk-4.24.2.txt) |

完整歷史工作區保存在本機 `research/rust-prototypes/`。`outputs/` 收錄研究報告、截圖與必要素材。原型、腳本與執行記錄位於 `work/`。`work/`、單檔預覽和交付壓縮包在本機保留並由 Git 忽略，需在完整本機工作區開啟這些歷史連結。
