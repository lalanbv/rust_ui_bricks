# Rust 宿主固定版本與證據

本文件記錄首版規格所使用的固定原始檔、版本與證據限制。目的是讓後續實作能分辨「原始碼存在的接入點」「官方文件語義」與「本專案已執行的驗證」。本輪只做設計與文件工作，沒有建置適配器，也沒有執行上游測試。

機讀清單為[rust-host-sources.tsv](rust-host-sources.tsv)，含表頭與 **34 筆**固定提交原始檔，跨越 **7 個倉庫**。每筆保存 repository、commit、path、Git blob 與 SHA-256。Git blob 用於和固定提交的檔案樹核對，SHA-256 用於保存原始位元組摘要，兩者都不代表來源可信或建置已通過。

## 1. 固定版本與工具鏈

| 對象 | 套件版本 | 固定提交 | 最低 Rust 版本線索 |
|---|---|---|---:|
| GPUI | `0.3.0` | [`531fd5df2f7fb9c6f8406f885c5254dfa5755ba9`](https://github.com/zed-industries/gpui/tree/531fd5df2f7fb9c6f8406f885c5254dfa5755ba9) | 待乾淨建置確認 |
| gpui-component | `1.0.0` | [`9c586e3a6ee147841a75aed97a33dcc8f47a870f`](https://github.com/longbridge/gpui-kit/tree/9c586e3a6ee147841a75aed97a33dcc8f47a870f) | 不作 Bricks 執行依賴 |
| Tauri | `2.12.7` | [`9319e539f34237035cb4693bed9246660bc0a926`](https://github.com/tauri-apps/tauri/tree/9319e539f34237035cb4693bed9246660bc0a926) | `1.90` |
| Tauri runtime／wry | `2.12.4`／`2.12.5` | 同一批 Tauri 研究提交 | 隨整體工具鏈確認 |
| egui | `0.33.3` | [`44cdd653e2317d300fb8a6c9c36b03f23991e803`](https://github.com/emilk/egui/tree/44cdd653e2317d300fb8a6c9c36b03f23991e803) | `1.88` |
| iced／iced_widget | `0.14.0`／`0.14.2` | [`54abf81d13fec06d4d9ac754b03ce2c3313e8a1f`](https://github.com/iced-rs/iced/tree/54abf81d13fec06d4d9ac754b03ce2c3313e8a1f) | 待乾淨建置確認 |
| GTK4 Rust 綁定 | `0.11.5` | [`2fcbc1544689df84b4f607d4dd6e7be668482494`](https://github.com/gtk-rs/gtk4-rs/tree/2fcbc1544689df84b4f607d4dd6e7be668482494) | `1.92` |
| Relm4 | `0.11.0` | [`813423036c280bf68ec85bde6b67616c23693f8d`](https://github.com/Relm4/Relm4/tree/813423036c280bf68ec85bde6b67616c23693f8d) | `1.93` |

Relm4 的 `1.93` 使整體候選基線至少為 Rust `1.93`。這只是靜態最低版本線索，仍須以乾淨鎖定檔、各平台目標與完整依賴建置確認，不可把數字直接當成已驗證工具鏈。

## 2. 證據等級與重現方式

| 證據 | 本輪實際完成 | 可以支援的結論 |
|---|---|---|
| 固定提交原始檔 | 34 筆路徑、Git blob 與 SHA-256，所選本機快照已逐檔比對 | 指定提交存在取樣內容，之後引用不會漂移 |
| crates.io 套件中繼資料 | 核對版本、`Cargo.toml.orig` 與可對應原始檔 | 套件版本與固定提交的取樣映射 |
| 固定版官方文件 | 核對 API、生命週期、安全與平台邊界 | 文件明示的接入點與限制 |
| 歷史原型與探針 | 其他原型沿用保存紀錄。GTK4 C 探針於 2026 年 12 月 23 日重新建置並完成三次實際視窗執行，輸出與保存日誌一致 | 只支援各自原有範圍，不能擴充為 Rust 綁定或正式適配證據 |
| 正式 Bricks 適配器 | 尚未實作 | 沒有可宣稱的通過項目 |

重現時先以固定 commit 取原始位元組，保留換行格式，以 `blob <長度>\0<內容>` 的 Git 物件格式計算 SHA-1，取得 40 個十六進位字元的 `git_blob`，再以檔案原始內容計算 64 個十六進位字元的 `sha256`。也可以從固定提交的檔案樹核對 Git blob。crates.io 為了發布可能重新寫 `Cargo.toml`，因此須使用 `Cargo.toml.orig` 對應，不得把正規化清單誤當原始提交。

2026-12-23 已從固定提交的 raw URL(原始檔位址) 重新取得本清單與 Web 清單共 165 個檔案，逐筆核對欄數、Git blob 與原始檔 SHA-256。校驗同時發現 Rust 宿主清單最初把「Git blob 物件的 SHA-256」誤放進 `git_blob`，已將 34 筆全部修正為 GitHub 使用者可從檔案樹比對的 SHA-1，原始檔 `sha256` 欄未改變。這次校驗證明位元組與清單一致，仍不代表建置或平台行為通過。

## 3. GPUI 與 gpui-component

GPUI 取樣六個檔案，gpui-component 取樣五個檔案。

| 固定原始檔 | 取證重點 |
|---|---|
| [`element.rs`](https://github.com/zed-industries/gpui/blob/531fd5df2f7fb9c6f8406f885c5254dfa5755ba9/crates/gpui/src/element.rs) | `request_layout`、`prepaint`、`paint` 與元素生命週期 |
| [`window.rs`](https://github.com/zed-industries/gpui/blob/531fd5df2f7fb9c6f8406f885c5254dfa5755ba9/crates/gpui/src/window.rs) | 視窗重新整理、動畫幀、主執行緒與更新邊界 |
| [`text_system.rs`](https://github.com/zed-industries/gpui/blob/531fd5df2f7fb9c6f8406f885c5254dfa5755ba9/crates/gpui/src/text_system.rs) | 單行與多行塑形、換行 panic、`Arc<LineLayout>` |
| [`uniform_list.rs`](https://github.com/zed-industries/gpui/blob/531fd5df2f7fb9c6f8406f885c5254dfa5755ba9/crates/gpui/src/elements/uniform_list.rs) | 只量首個元素、等高假設與列表閉包成本 |
| [`animation.rs`](https://github.com/zed-industries/gpui/blob/531fd5df2f7fb9c6f8406f885c5254dfa5755ba9/crates/gpui/src/elements/animation.rs) | 動畫幀與減少動效接入 |
| [`a11y.rs`](https://github.com/zed-industries/gpui/blob/531fd5df2f7fb9c6f8406f885c5254dfa5755ba9/crates/gpui/src/window/a11y.rs) | 非 `None` 元素 ID、`a11y_role` 與無障礙節點 |
| [`theme/mod.rs`](https://github.com/longbridge/gpui-kit/blob/9c586e3a6ee147841a75aed97a33dcc8f47a870f/crates/component/src/theme/mod.rs) | 元件主題配方 |
| [`theme/registry.rs`](https://github.com/longbridge/gpui-kit/blob/9c586e3a6ee147841a75aed97a33dcc8f47a870f/crates/component/src/theme/registry.rs) | 主題註冊與重用 |
| [`dialog/dialog.rs`](https://github.com/longbridge/gpui-kit/blob/9c586e3a6ee147841a75aed97a33dcc8f47a870f/crates/component/src/dialog/dialog.rs) | 對話框控制項與生命週期 |
| [`input/state.rs`](https://github.com/longbridge/gpui-kit/blob/9c586e3a6ee147841a75aed97a33dcc8f47a870f/crates/component/src/input/state.rs) | 編輯狀態與控制項重用 |
| [`component_traits.rs`](https://github.com/longbridge/gpui-kit/blob/9c586e3a6ee147841a75aed97a33dcc8f47a870f/crates/component/src/component_traits.rs) | 元件共同介面 |

原始碼支援元素樹每幀重建、穩定 `ElementId`、文字與列表成本等接入判斷。它不支援整個 GPUI 熱路徑零配置，也不支援所有後端的輸入法、鍵盤與讀屏能力。`Window::refresh` 只標記下一幀重繪，連續動畫需另走 `request_animation_frame`。

## 4. Tauri

Tauri 取樣七個檔案，另有 runtime 與 wry 的版次映射。

| 固定原始檔 | 取證重點 |
|---|---|
| [`Cargo.toml`](https://github.com/tauri-apps/tauri/blob/9319e539f34237035cb4693bed9246660bc0a926/crates/tauri/Cargo.toml) | 套件版本、最低 Rust 與依賴邊界 |
| [`webview_window.rs`](https://github.com/tauri-apps/tauri/blob/9319e539f34237035cb4693bed9246660bc0a926/crates/tauri/src/webview/webview_window.rs) | `eval`、關閉、銷毀、頁面載入與主執行緒 |
| [`webview/mod.rs`](https://github.com/tauri-apps/tauri/blob/9319e539f34237035cb4693bed9246660bc0a926/crates/tauri/src/webview/mod.rs) | WebView 生命週期與能力邊界 |
| [`ipc/channel.rs`](https://github.com/tauri-apps/tauri/blob/9319e539f34237035cb4693bed9246660bc0a926/crates/tauri/src/ipc/channel.rs) | IPC 通道與資料傳遞 |
| [`ipc/protocol.rs`](https://github.com/tauri-apps/tauri/blob/9319e539f34237035cb4693bed9246660bc0a926/crates/tauri/src/ipc/protocol.rs) | 協議訊息與輸入邊界 |
| [`event/mod.rs`](https://github.com/tauri-apps/tauri/blob/9319e539f34237035cb4693bed9246660bc0a926/crates/tauri/src/event/mod.rs) | `emit_to` 與事件目標 |
| [`lib.rs`](https://github.com/tauri-apps/tauri/blob/9319e539f34237035cb4693bed9246660bc0a926/crates/tauri/src/lib.rs) | 執行期與主執行緒入口 |

固定版 `WebviewWindow` 文件位於[docs.rs 2.12.7](https://docs.rs/tauri/2.12.7/tauri/webview/struct.WebviewWindow.html)。`eval` 接受任意 JavaScript，`eval_with_callback` 在 Windows 會忽略例外，`emit` 回傳也不代表前端已套用。`close` 會先送 `CloseRequested`，`destroy` 不送該事件並強制銷毀。

本專案因此禁止把使用者文字、主題值或任意 CSS 拼入 `eval`，並以 `Applied Ack` 與實際狀態查詢判定套用。事件指定 `EventTarget::WebviewWindow`，避免全域廣播。Tauri 的 Rust 與 WebView 是不同信任邊界，前端輸入視為不可信。

官方安全與程序模型文件已列入規格依據。

- [Security(安全)](https://v2.tauri.app/security/)
- [Capabilities(能力配置)](https://v2.tauri.app/security/capabilities/)
- [CSP(內容安全政策)](https://v2.tauri.app/security/csp/)
- [IPC(程序間通訊)](https://v2.tauri.app/concept/inter-process-communication/)
- [Process Model(程序模型)](https://v2.tauri.app/concept/process-model/)

Capabilities 預設可能涵蓋所有視窗與 WebView，官方文件也明示其無法防止惡意 Rust、錯誤 scope 檢查或 WebView 供應鏈攻擊。Bricks 必須按視窗或 WebView 限制命令、事件與資源，CSP 不可取代輸入驗證。

## 5. egui

egui 取樣五個檔案。

| 固定原始檔 | 取證重點 |
|---|---|
| [`ui.rs`](https://github.com/emilk/egui/blob/44cdd653e2317d300fb8a6c9c36b03f23991e803/crates/egui/src/ui.rs) | `Ui::set_style`、區域樣式與識別 |
| [`context.rs`](https://github.com/emilk/egui/blob/44cdd653e2317d300fb8a6c9c36b03f23991e803/crates/egui/src/context.rs) | 全域 visuals 與重繪 |
| [`button.rs`](https://github.com/emilk/egui/blob/44cdd653e2317d300fb8a6c9c36b03f23991e803/crates/egui/src/widgets/button.rs) | 按鈕狀態與互動 |
| [`style.rs`](https://github.com/emilk/egui/blob/44cdd653e2317d300fb8a6c9c36b03f23991e803/crates/egui/src/style.rs) | 樣式與視覺狀態 |
| [`scroll_area.rs`](https://github.com/emilk/egui/blob/44cdd653e2317d300fb8a6c9c36b03f23991e803/crates/egui/src/containers/scroll_area.rs) | 捲動區域與版面 |

固定版文件入口為[egui 0.33.3](https://docs.rs/egui/0.33.3/egui/)。區域品牌使用 `Ui::set_style`，不以 `Context::set_visuals_of` 覆蓋局部子樹。穩定 `push_id` 或持久識別用於延續狀態，不能只用顯示文字。

原始碼可支援樣式與接入判斷，不能代替真實鍵盤、輔助技術與中文輸入法證據。直接指定填色或描邊可能覆蓋原生狀態回饋，需在圖鑑與互動案例中分別驗證。

## 6. iced 與 iced_widget

iced 取樣四個檔案。

| 固定原始檔 | 取證重點 |
|---|---|
| [`widget/Cargo.toml`](https://github.com/iced-rs/iced/blob/54abf81d13fec06d4d9ac754b03ce2c3313e8a1f/widget/Cargo.toml) | `iced_widget` 版本與依賴 |
| [`button.rs`](https://github.com/iced-rs/iced/blob/54abf81d13fec06d4d9ac754b03ce2c3313e8a1f/widget/src/button.rs) | 樣式函式、訊息與事件走訪 |
| [`text_input.rs`](https://github.com/iced-rs/iced/blob/54abf81d13fec06d4d9ac754b03ce2c3313e8a1f/widget/src/text_input.rs) | 欄位識別、編輯與提交 |
| [`scrollable.rs`](https://github.com/iced-rs/iced/blob/54abf81d13fec06d4d9ac754b03ce2c3313e8a1f/widget/src/scrollable.rs) | 捲動與版面狀態 |

固定版文件入口為[iced 0.14.0](https://docs.rs/iced/0.14.0/iced/)與[iced_widget 0.14.2](https://docs.rs/iced_widget/0.14.2/iced_widget/)。按鈕與文字樣式函式會裝箱，檢視每次重建。標準按鈕自身啟動分支主要處理滑鼠與觸控，操作走訪委派給內容。

因此 Bricks 需補鍵盤、輔助啟動、焦點與輸入法證據，不可只憑 `on_press_maybe` 發布完整按鈕。檢視配置與宿主文字成本必須獨立量測。

## 7. GTK4

GTK4 Rust 綁定取樣四個檔案。

| 固定原始檔 | 取證重點 |
|---|---|
| [`Cargo.toml`](https://github.com/gtk-rs/gtk4-rs/blob/2fcbc1544689df84b4f607d4dd6e7be668482494/gtk4/Cargo.toml) | 套件版本與最低 Rust |
| [`functions.rs`](https://github.com/gtk-rs/gtk4-rs/blob/2fcbc1544689df84b4f607d4dd6e7be668482494/gtk4/src/functions.rs) | 顯示裝置層級樣式 provider |
| [`style_context.rs`](https://github.com/gtk-rs/gtk4-rs/blob/2fcbc1544689df84b4f607d4dd6e7be668482494/gtk4/src/auto/style_context.rs) | 樣式上下文與控制項接入 |
| [`scrolled_window.rs`](https://github.com/gtk-rs/gtk4-rs/blob/2fcbc1544689df84b4f607d4dd6e7be668482494/gtk4/src/auto/scrolled_window.rs) | 捲動視窗與政策 |
固定版文件入口為[gtk4 0.11.5](https://docs.rs/gtk4/0.11.5/gtk4/)。GTK4 使用顯示裝置層級 provider，規則需要命名空間、作用域與投影標記。GObject `freeze_notify`／`thaw_notify` 須成對，恢復通知可重入。CSS 延後解析錯誤需按投影與受影響視窗處理，回復前再確認故障投影仍生效。

## 8. Relm4 與 dirty 限制

Relm4 只收錄三個已逐位比對的 `.rs` 檔，沒有把 `Cargo.toml` 收入 TSV。

| 固定原始檔 | 取證重點 |
|---|---|
| [`component/async/traits.rs`](https://github.com/Relm4/Relm4/blob/813423036c280bf68ec85bde6b67616c23693f8d/relm4/src/component/async/traits.rs) | 非同步元件生命週期 |
| [`component/sync/traits.rs`](https://github.com/Relm4/Relm4/blob/813423036c280bf68ec85bde6b67616c23693f8d/relm4/src/component/sync/traits.rs) | 同步元件更新與清理 |
| [`channel/component.rs`](https://github.com/Relm4/Relm4/blob/813423036c280bf68ec85bde6b67616c23693f8d/relm4/src/channel/component.rs) | 元件訊息、傳送器與關閉 |

`relm4-0.11.0/.cargo_vcs_info.json` 標示 `"dirty": true`。其正規化 `Cargo.toml` 及 `Cargo.toml.orig` 與固定提交 raw 檔不完全相同，差距包含一個依賴註解。因此不可宣稱整個 Relm4 crate 套件與該提交逐位一致，也不可把最低 Rust 版本視為整個套件已完整核對的證明。

Relm4 的 controller、shutdown 與 detach 生命週期須接入掛載失效。GTK widget 清理不足以代表延後訊息與非同步工作已停止，正式適配仍須以實際發布套件重做鎖定與取證。

## 9. Web 元件庫與歷史證據

13 套 Web 元件庫與 TDesign Common 共取樣 **390 個檔案、14 個倉庫**，其中包含後續新增的 52 個表單檔、53 個資料列表檔、71 個彈層、定位及焦點檔、52 個直接操作檔與 31 個組合框及選取器檔。清單位於[sources.tsv](sources.tsv)，詳細路徑與結論見[Web 來源與證據](來源與證據.md)。這些研究支援主題分層、部位覆寫、作用域、響應式、捲軸、表單、資料列表、彈層、焦點與元件配方的設計取捨，不支援原生宿主已通過對應能力。

歷史 Twill、shadcn-rs、GPUI Kit、egui、iced、GTK4 與其他原型保存於 `research/rust-prototypes/`。既有 GTK4 4.24.2 探針涵蓋部分樣式類別通知、幀末計算前景色與共享 provider 清理。2026 年 12 月 23 日已重新建置該 C 探針並完成三次實際視窗執行，輸出與保存日誌逐字一致。這項結果沒有擴充為 Rust 綁定或正式適配器證據。

## 10. 尚未執行與發布前補證

| 專案 | 目前狀態 | 發布前需要 |
|---|---|---|
| 乾淨鎖定建置 | 未執行 | 以候選 Rust `1.93` 或更新且鎖定的工具鏈建置全部適配器 |
| 上游測試 | 未逐庫建置或執行 | 保存命令、版本、結果與失敗，不引用未跑的上游通過數 |
| Bricks 核心與快照 | 只有設計規格 | 金樣本、參考模型、隨機、模糊與確定性測試 |
| 正式原生適配器 | 未實作 | 兩個獨立應用、實際視窗、鍵盤、輸入法、讀屏與效能證據 |
| Tauri 橋接 | 未實作 | 三個系統 WebView 的握手、Ack、重載、權限與亂序案例 |
| GTK4 探針 | 2026 年 12 月 23 日重新建置並完成三次實際視窗執行，輸出與保存日誌一致 | 正式 Rust 適配器仍須獨立建置、操作與平台驗收 |
| macOS 實際視窗 | C 探針三次重跑皆使用 `GdkMacosDisplay` 並通過 | 正式適配器就緒後仍須重跑，不把 C 探針結果當成 Rust 適配通過 |
| pkg-config | 系統 `PATH` 沒有此工具，保存工作區內含 `pkgconf` 3.0.11。直接啟動會引用搬移前路徑，本次以 `DYLD_LIBRARY_PATH` 與暫存 `pkgconfig` 完成建置 | 正式開發環境仍須安裝並配置可用工具，重現時保留函式庫與 `.pc` 路徑證據 |
| Git 提交 | 尚未 commit | 完成文件連結、格式、證據與差異檢查後再由後續工作提交 |

本文件不把固定來源、文檔存在或歷史畫面當成正式實機驗收。所有新增實作都需回到[生命週期與驗收規格](Rust-UI-Bricks-生命週期-0GC與驗收規格.md#需求追蹤與發布閘門)補齊證據。
