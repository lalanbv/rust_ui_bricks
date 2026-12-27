# Rust 原生跨框架介面樣式系統
## Twill、shadcn-rs、GPUI Kit 原始碼比較與架構決策建議

**研究目的**　讓沒有專職設計師的團隊，也能在保留既有 Rust 介面框架、輸入與渲染方式的情況下，快速做出視覺一致、操作可靠的客戶端。

**建議決策**　先自主管理設計規範、元件外觀規則、狀態契約及測試。採用 egui 與 iced 驗證兩種介面模式。Twill 作為可替換的樣式輸入實驗，shadcn-rs 作為元件設計與差異測試參照，GPUI Kit 作為桌面交互及工程品質參照。先不把任何一套的型別寫入公共核心。這些是提案，尚未凍結選型。

> **最重要的實測**　在鎖定版本的 egui-shadcn 按鈕上，單獨設定禁用或載入中，仍能收到點擊。另一個實驗中，同一個背景參數在直接轉換和先解析深色主題時分別得到白色和近黑色。兩個現象說明設計規範要同時交代誰決定互動、誰解析主題、誰承擔轉換損失。

### 閱讀順序

| 想確認的問題 | 對應章節 |
|---|---|
| 哪些成果能採用，哪些要自己做 | 01、05 |
| 三套原始碼如何運作，哪些結論能重跑 | 02、03、04、10 |
| 共用核心、元件和框架如何分工 | 06、07 |
| 如何定義美觀、相容、效能和完成條件 | 08、09 |

## 01　研究基線

本次採用以下三份提交。所有程式碼連結固定到對應提交，套件版本來自該份原始碼。專案說明只用來確認定位。套件站已發布版本、預設分支及後續變化需要分開看待。

| 專案 | 固定版本與主要相依 | 分析範圍 |
|---|---|---|
| [Twill](https://github.com/FerrisMind/twill/tree/e529d3e136afd943e72491f868b01150f739f793) | [0.3.0、Rust 1.93](https://github.com/FerrisMind/twill/blob/e529d3e136afd943e72491f868b01150f739f793/Cargo.toml#L1-L58)，[egui 0.33](https://github.com/FerrisMind/twill/blob/e529d3e136afd943e72491f868b01150f739f793/crates/twill-egui/Cargo.toml#L15-L18)、[iced 0.14](https://github.com/FerrisMind/twill/blob/e529d3e136afd943e72491f868b01150f739f793/crates/twill-iced/Cargo.toml#L15-L30)、[Slint 1.15](https://github.com/FerrisMind/twill/blob/e529d3e136afd943e72491f868b01150f739f793/crates/twill-slint/Cargo.toml#L15-L18) | 合併、狀態、斷點、語義色、三套轉接器。跑核心和 egui 的隔離測試 |
| [shadcn-rs](https://github.com/FerrisMind/shadcn-rs/tree/46cb92a01617195074a4ac570e64737ee2d9749c) | [工作區 0.5.0](https://github.com/FerrisMind/shadcn-rs/blob/46cb92a01617195074a4ac570e64737ee2d9749c/Cargo.toml#L1-L32)，[iced v1 套件 0.5.1](https://github.com/FerrisMind/shadcn-rs/blob/46cb92a01617195074a4ac570e64737ee2d9749c/crates/iced-shadcn/Cargo.toml#L1-L31)，[v2 套件 0.5.0](https://github.com/FerrisMind/shadcn-rs/blob/46cb92a01617195074a4ac570e64737ee2d9749c/crates/iced-shadcn-v2/Cargo.toml#L1-L40)。v2 指介面世代 | 共用樣式與純邏輯、egui、iced 兩代元件。跑共用核心和 egui 按鈕子集 |
| [GPUI Kit](https://github.com/longbridge/gpui-kit/tree/813b630ca6878ca6b7508c2c6a65177bdfd55f0a) | [Kit 1.0.0、官方 GPUI 精確鎖定 0.3.0](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/Cargo.toml#L49-L83)，另有 Fast 選項 | 門面套件、基礎行為、視覺元件、主題登錄、平臺偏好、測試。靜態分析及主題資料檢查 |

**範圍限制**　採用元件流程抽查。GPUI Kit 完整壓縮檔在後段下載逾時，兩次獨立讀取皆已越過 `crates/` 目錄。該目錄 2,946 個一般檔案逐檔比對一致，並與分析目錄一致。沒有把後段未取得的其他資源納入結論。未啟動 GPUI、iced 或 Slint 應用。沒有以程式碼行數、星數或展示圖推斷執行效能。

### 同一個「儲存」按鈕，三套專案分別解決什麼

| 問題 | Twill | shadcn-rs | GPUI Kit |
|---|---|---|---|
| 要保存哪些設計資訊 | 型別化屬性、語義色、狀態子樣式、斷點 | 風格、變體、尺寸階梯、圖示與文字規格 | 語義參數、元件專屬色彩及 GPUI 狀態樣式 |
| 如何知道按鈕正在被按下 | 由呼叫端提供狀態 | egui 讀取回應，iced 接收狀態 | 基礎控制項與 GPUI 事件系統 |
| 如何阻止重複送出 | 轉換函式本身不處理業務事件 | iced v2 省略訊息，抽查的 egui 路徑只改變繪製判斷 | 基礎層處理禁用，外觀層另處理載入中的攔截 |
| 最大借鑑價值 | 易組合、弱依賴的樣式描述 | 元件比例、內容和間距的預設組合 | 從鍵盤、焦點到可訪問性的一整套行為 |
| 直接當作公共核心的代價 | 易把描述結構帶到每幀，轉換品質不一 | 平行實作可能有不同契約 | 型別、視窗和事件生命週期都與 GPUI 相連 |

## 02　Twill 的樣式描述、解析與轉換

### 2.1　依賴方向與合併語義

根套件預設沒有啟用 GUI（圖形介面）後端。[核心相依清單](https://github.com/FerrisMind/twill/blob/e529d3e136afd943e72491f868b01150f739f793/crates/twill-core/Cargo.toml#L1-L19)只直接引入 palette（色彩運算庫）。[轉接共用套件](https://github.com/FerrisMind/twill/blob/e529d3e136afd943e72491f868b01150f739f793/crates/twill-backend-common/src/lib.rs#L1-L28)在這個提交只有陰影色選擇及轉換。它沒有統一處理事件或各後端能力。

1. [Style（樣式描述）](https://github.com/FerrisMind/twill/blob/e529d3e136afd943e72491f868b01150f739f793/crates/twill-core/src/style/style.rs#L39-L114)用可選欄位保留「沒有指定」的資訊。[佈局合併](https://github.com/FerrisMind/twill/blob/e529d3e136afd943e72491f868b01150f739f793/crates/twill-core/src/style/merge.rs#L10-L93)按邊或子欄位合併，修改左內距時可以保留右內距。[一般欄位](https://github.com/FerrisMind/twill/blob/e529d3e136afd943e72491f868b01150f739f793/crates/twill-core/src/style/merge.rs#L163-L211)多採後者有值便覆蓋。
2. [懸停、鍵盤焦點、禁用](https://github.com/FerrisMind/twill/blob/e529d3e136afd943e72491f868b01150f739f793/crates/twill-core/src/style/layers.rs#L19-L76)儲存為子樣式。[同名狀態合併](https://github.com/FerrisMind/twill/blob/e529d3e136afd943e72491f868b01150f739f793/crates/twill-core/src/style/state.rs#L260-L286)會遞迴組合。兩個同時成立的不同狀態仍需要上層決定如何套用。
3. [斷點解析](https://github.com/FerrisMind/twill/blob/e529d3e136afd943e72491f868b01150f739f793/crates/twill-core/src/style/layers.rs#L246-L271)依序套用不大於目標的條件。[主題解析](https://github.com/FerrisMind/twill/blob/e529d3e136afd943e72491f868b01150f739f793/crates/twill-core/src/style/theme.rs#L153-L220)遍歷顏色、狀態及斷點。[主題缺值](https://github.com/FerrisMind/twill/blob/e529d3e136afd943e72491f868b01150f739f793/crates/twill-core/src/style/theme.rs#L9-L37)可保留原語義色，讓下游仍有機會處理。
4. [合併路徑](https://github.com/FerrisMind/twill/blob/e529d3e136afd943e72491f868b01150f739f793/crates/twill-core/src/style/merge.rs#L95-L140)、斷點與主題解析包含複製、建立容器或遞迴。連名為 `merge_in_place` 的操作也會先複製。這些特性很適合撰寫樣式。對每幀成本則應以量測決定快取位置。

**設計影響**　保留強型別組合與局部覆蓋。把「未設定」「設為某值」「清除上一層指定」分開，讓 `0`、透明、無陰影都有明確含義。將可編輯描述和繪製所需的緊湊結果分開。這次在 Apple Silicon 測得單個 `Style` 的內嵌大小為 800 位元組，未計入堆積內容。這個數字不代表每次使用一定配置 800 位元組，也不能用來推算幀率。

### 2.2　相同描述在三個後端的實際落點

| 路徑 | 原始碼行為 | 我們要補的契約 |
|---|---|---|
| [egui 的框架轉換](https://github.com/FerrisMind/twill/blob/e529d3e136afd943e72491f868b01150f739f793/crates/twill-egui/src/lib.rs#L408-L477) | 將內距、填色、圓角、邊框及陰影投射到 `Frame`，刻意省略外距。[變數內距](https://github.com/FerrisMind/twill/blob/e529d3e136afd943e72491f868b01150f739f793/crates/twill-egui/src/lib.rs#L175-L193)走零值。[未解析語義背景](https://github.com/FerrisMind/twill/blob/e529d3e136afd943e72491f868b01150f739f793/crates/twill-egui/src/lib.rs#L255-L269)使用中性淺色主題 | 樣式轉換前須解析完必要變數。外距由父佈局接管，若無接管者要提出診斷 |
| [iced 容器](https://github.com/FerrisMind/twill/blob/e529d3e136afd943e72491f868b01150f739f793/crates/twill-iced/src/widgets/container.rs#L17-L109) | 可使用預設淺色、指定主題和自訂數值。[外距包裝](https://github.com/FerrisMind/twill/blob/e529d3e136afd943e72491f868b01150f739f793/crates/twill-iced/src/widgets/layout.rs#L17-L76)已經要處理子樹差異、尺寸限制及節點偏移 | 註明哪些效果增加佈局節點。測試命中區域、裁切、彈層相對位置及元件身分 |
| [Slint 尺寸與色彩](https://github.com/FerrisMind/twill/blob/e529d3e136afd943e72491f868b01150f739f793/crates/twill-slint/src/lib.rs#L133-L163) | 提供色彩和邏輯尺寸。[陰影轉換](https://github.com/FerrisMind/twill/blob/e529d3e136afd943e72491f868b01150f739f793/crates/twill-slint/src/lib.rs#L207-L235)給垂直位移、模糊與可選顏色 | 仍需 Slint 元件接線和狀態繫結。能轉換陰影值不代表有相同多層陰影 |

### 2.3　實際執行的五組跨層測試

| 送入 egui 轉接器的內容 | 觀察到的結果 | 對下一套框架的要求 |
|---|---|---|
| 背景語義色，直接轉與預先解析中性暗色 | 分別為 `#FFFFFF` 與 `#0A0A0A` | 轉接器明確接收主題快照，避免某一層自行選擇亮色 |
| 水平內距引用未解析的 `--card-x` | 左右都是 0 | 必填變數缺失直接拒絕，非必要效果需有可追蹤的預設值 |
| 上方 12.75、下方 12 個根字級單位 | 上方變 12，下方從 192 限到 127 | 只在轉換邊界量化，報告裁切。大留白優先由外層佈局實現 |
| 小斷點改透明度，中斷點覆蓋懸停，解析大斷點 | 基礎 0.9、懸停 0.6、禁用 0.3 分開保留 | 斷點累積和互動衝突是不同問題 |
| 黑底、懸停白底 | 直接轉為黑底，呼叫端明確合併懸停後為白底 | 樣式描述需要宿主提供實際狀態 |

**採用建議**　允許用 Twill 寫出部分設計，再轉為自己的已驗證規格。首版只處理明確對應的色彩、距離、字級與圓角。若某屬性沒有可靠的讀取或對應方式，先排除該功能。避免先轉成後端型別再反推原始設計意圖。

## 03　shadcn-rs 的元件設計與分支差異

### 3.1　共用層最值得移植的概念

[ResolvedTheme（解析後的主題）](https://github.com/FerrisMind/shadcn-rs/blob/46cb92a01617195074a4ac570e64737ee2d9749c/crates/shadcn-common/src/theme.rs#L12-L62)組合風格、基底色、強調色、明暗、字體和圓角。某些風格會限制圓角。[按鈕規格](https://github.com/FerrisMind/shadcn-rs/blob/46cb92a01617195074a4ac570e64737ee2d9749c/crates/shadcn-common/src/recipes/button.rs#L7-L49)還定義有無圖示時的前後內距、圖示尺寸、文字大小和間隙。

選兩套中型按鈕作對照。數值來自設計規格，未量測實際畫面。

| 風格 | 高度 | 水平內距 | 有圖示一側 | 間隙 | 字級 | 圖示 |
|---|---:|---:|---:|---:|---:|---:|
| [Vega](https://github.com/FerrisMind/shadcn-rs/blob/46cb92a01617195074a4ac570e64737ee2d9749c/crates/shadcn-common/src/recipes/button.rs#L145-L173) | 36 | 10 | 8 | 6 | 14 | 16 |
| [Lyra](https://github.com/FerrisMind/shadcn-rs/blob/46cb92a01617195074a4ac570e64737ee2d9749c/crates/shadcn-common/src/recipes/button.rs#L268-L296) | 32 | 10 | 8 | 6 | 12 | 16 |

這個差異適合用來設計桌面工具。密集模式可以縮小高度和字級，同時保留辨識圖示所需的大小。把所有參數一律乘以 0.85，會改變不同內容之間的關係。對於中文或放大字體，還應根據實際文字行框和最小命中區調高按鈕。

[清單導航](https://github.com/FerrisMind/shadcn-rs/blob/46cb92a01617195074a4ac570e64737ee2d9749c/crates/shadcn-common/src/collection_navigation.rs#L34-L75)把跳過禁用項、是否循環及空清單抽成純函式。[元件退場狀態](https://github.com/FerrisMind/shadcn-rs/blob/46cb92a01617195074a4ac570e64737ee2d9749c/crates/shadcn-common/src/presence.rs#L81-L133)區分顯示、等待退場、已卸載。這類規則可以共用，宿主負責把真實事件轉進來。

**生命週期邊界**　我測了「關閉 A → 重開 → 再關閉 B」。只重開時，舊的完成事件會被忽略。進到 B 的等待退場狀態後，無參數的完成方法無法知道事件來自 A 或 B。這證明這個純狀態機需要呼叫者取消舊回呼或核對代次，沒有證據顯示全部實際對話框都會遭遇這個問題。

### 3.2　不要把共用目錄的存在當作各框架已共用同一實作

| 實作 | 實際路徑與取捨 |
|---|---|
| egui | [套件依賴](https://github.com/FerrisMind/shadcn-rs/blob/46cb92a01617195074a4ac570e64737ee2d9749c/crates/egui-shadcn/Cargo.toml#L22-L40)沒有直接引入 shadcn-common 或 Twill。[自有主題](https://github.com/FerrisMind/shadcn-rs/blob/46cb92a01617195074a4ac570e64737ee2d9749c/crates/egui-shadcn/src/theme.rs#L33-L70)、[自行繪製按鈕](https://github.com/FerrisMind/shadcn-rs/blob/46cb92a01617195074a4ac570e64737ee2d9749c/crates/egui-shadcn/src/button.rs#L1113-L1172)控制文字樣式、尺寸、動畫、外框與圖示。可以精確設計，也必須自己處理事件及語義 |
| iced v1 | [依賴](https://github.com/FerrisMind/shadcn-rs/blob/46cb92a01617195074a4ac570e64737ee2d9749c/crates/iced-shadcn/Cargo.toml#L21-L37)連到共用層與 Twill，[樣式函式](https://github.com/FerrisMind/shadcn-rs/blob/46cb92a01617195074a4ac570e64737ee2d9749c/crates/iced-shadcn/src/button.rs#L315-L368)依主題、屬性和 iced 狀態產生結果。相容現有呼叫方式的價值高 |
| iced v2 | [按功能拆分](https://github.com/FerrisMind/shadcn-rs/blob/46cb92a01617195074a4ac570e64737ee2d9749c/crates/iced-shadcn-v2/Cargo.toml#L26-L89)，[幾何](https://github.com/FerrisMind/shadcn-rs/blob/46cb92a01617195074a4ac570e64737ee2d9749c/crates/iced-shadcn-v2/src/components/button/geometry.rs#L62-L90)讀取共用尺寸並能拒絕無法處理的變數。[內容](https://github.com/FerrisMind/shadcn-rs/blob/46cb92a01617195074a4ac570e64737ee2d9749c/crates/iced-shadcn-v2/src/components/button/render.rs#L16-L65)與[狀態外觀](https://github.com/FerrisMind/shadcn-rs/blob/46cb92a01617195074a4ac570e64737ee2d9749c/crates/iced-shadcn-v2/src/components/button/style.rs#L24-L60)分離。[組裝](https://github.com/FerrisMind/shadcn-rs/blob/46cb92a01617195074a4ac570e64737ee2d9749c/crates/iced-shadcn-v2/src/components/button/mod.rs#L333-L388)先算禁用和事件，樣式覆蓋後再處理按鈕組的拼接圓角 |

共用程度要逐一核對。例如 v2 按鈕讀取共用規格，[輸入框的部分風格數值](https://github.com/FerrisMind/shadcn-rs/blob/46cb92a01617195074a4ac570e64737ee2d9749c/crates/iced-shadcn-v2/src/components/input/style.rs#L28-L87)仍然留在後端。長期維護應以相同測例的輸出比較各實作，讓每次新增風格都能發現落差。

### 3.3　可重現的按鈕行為差異

抽取同一提交的 `button.rs`、`theme.rs` 和 `tokens.rs`，無修改載入 egui 0.33.3。每組使用獨立上下文，第一幀取得實際矩形，然後移到中心、按下、放開。只計算 `Response::clicked()` 成立的幀數。

| 場景 | 回應自報可用 | 點擊幀數 | 產品要求 |
|---|---|---:|---|
| 正常 | 是 | 1 | 通過 |
| 按鈕設定 `enabled(false)` | 是 | 1 | 失敗，應為 0 |
| 按鈕設定 `loading(true)` | 是 | 1 | 失敗，應為 0 |
| 父容器停用，按鈕正常 | 否 | 0 | 通過 |
| 父容器停用，再分別設按鈕禁用或忙碌 | 否 | 每組 0 | 通過 |

[程式碼先計算有效禁用狀態](https://github.com/FerrisMind/shadcn-rs/blob/46cb92a01617195074a4ac570e64737ee2d9749c/crates/egui-shadcn/src/button.rs#L1126-L1137)，之後仍以 `Sense::click()` 配置區域。禁用旗標控制懸停、按下和焦點的畫面，最後[回傳原始回應](https://github.com/FerrisMind/shadcn-rs/blob/46cb92a01617195074a4ac570e64737ee2d9749c/crates/egui-shadcn/src/button.rs#L1152-L1171)。因此，直接用該回應決定提交的程式仍可能送出。這是該提交、該元件、該滑鼠路徑的結果，無法推論所有 egui 應用都會執行業務操作。

相對地，[iced v2](https://github.com/FerrisMind/shadcn-rs/blob/46cb92a01617195074a4ac570e64737ee2d9749c/crates/iced-shadcn-v2/src/components/button/mod.rs#L344-L360)在禁用、載入或缺少操作時不註冊送出訊息。這是靜態判讀，沒有將其列為執行通過。

**我們的決策**　同一份有效互動狀態要同時驅動元件能力、命中、鍵盤、無障礙操作和外觀。對於提交操作，在事件送出時再確認狀態仍有效。按下與放開之間可能發生權限、載入或視窗變化，應用本身仍應防止重複提交。包裝層若要回傳框架原始回應，底層就要真正停用，不能只另加一個安全的便捷方法。

### 3.4　輸入框應保留宿主編輯器

[egui](https://github.com/FerrisMind/shadcn-rs/blob/46cb92a01617195074a4ac570e64737ee2d9749c/crates/egui-shadcn/src/input.rs#L837-L890)在局部設定選取色，再建立保有識別碼的單行文字編輯器，並以 `interactive(false)` 處理唯讀。[iced v2](https://github.com/FerrisMind/shadcn-rs/blob/46cb92a01617195074a4ac570e64737ee2d9749c/crates/iced-shadcn-v2/src/components/input/mod.rs#L413-L461)組裝 `TextInput`，控制密碼、貼上、輸入、提交與樣式回呼。兩者資料流不同。建議只共用標籤、說明、錯誤、圖示、內距及邊框契約。唯讀能否選取與複製、禁用能否獲得焦點，要另外測試。

## 04　GPUI Kit 的桌面控制項與主題生命週期

### 4.1　從一個入口進來，分開維護行為與外觀

[套件門面](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/kit/src/lib.rs#L1-L48)重新匯出執行環境、基礎層、視覺元件和資源。[功能開關](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/kit/Cargo.toml#L18-L44)將引擎、資源、測試及工具分離。[版本鎖定及巨集路徑](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/Cargo.toml#L59-L82)顯示，即使只支援一個框架家族，也要處理相依版本及巨集產生的程式碼引用哪個執行環境。

- **基礎控制項**　[按鈕](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/base/src/button.rs#L18-L93)持有識別碼、焦點、可否停靠、點擊及無障礙名稱。[繪製時](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/base/src/button.rs#L258-L335)禁用會抑制操作，已獲焦點者維持焦點連結以便 Tab 鍵離開。[鍵盤測例](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/base/src/button.rs#L424-L453)模擬 Enter（確認鍵）和空白鍵。
- **視覺控制項**　[直接組合基礎按鈕](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/component/src/button/button.rs#L260-L277)。[計算樣式與焦點](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/component/src/button/button.rs#L675-L725)，[處理快取懸停及名稱](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/component/src/button/button.rs#L815-L848)，[套用無障礙狀態並攔截忙碌點擊](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/component/src/button/button.rs#L889-L975)。只有圖示時，若未顯式命名便使用提示文字作後備。選取、展開、切換與短暫按下各有不同語義。
- **覆蓋順序**　[基礎層](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/base/src/state_style.rs#L27-L53)先放實例值、再疊狀態，[按鈕最後疊禁用](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/base/src/button.rs#L164-L174)。視覺按鈕又在[選取與禁用樣式中重放實例設定](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/component/src/button/button.rs#L898-L917)。這種細節很容易在移植時遺漏。公共契約應說清楚設計師可覆蓋的欄位，以及不能移除的互動保護。
- **基礎層的邊界**　[語義設計參數](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/base/src/theme_tokens.rs#L1-L46)排除了具體元件名稱，仍直接使用 GPUI 的色彩、尺寸、陰影和字串型別。即使抽離外觀，也無法直接把這一層接到 iced 或 egui。可以移植的是行為要求和測試案例。

### 4.2　主題同步與失敗處理

[主題設定](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/component/src/theme/schema.rs#L21-L67)有預設值與可擴充欄位。[登錄表](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/component/src/theme/registry.rs#L41-L95)觀察目前主題，在更新後重新整理視窗。[重新載入](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/component/src/theme/registry.rs#L272-L331)逐一解析檔案，保留失敗原因，再重建登錄表。[對應測例](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/component/src/theme/registry.rs#L335-L363)涵蓋有效與損壞檔案並存。相同名稱會跳過已存在者。自研時應定義確定的優先權，並使損壞檔案保留其上次成功版本。

我另外讀取[預設主題資料](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/component/src/theme/default-theme.json#L1-L95)。淺色和深色的 `colors` 分別顯式列出 100 和 95 個鍵，對稱差集有 7 個。淺色獨有列表懸停及五個表格鍵，深色獨有[說明列表標籤背景](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/component/src/theme/default-theme.json#L231-L245)。這不表示畫面少了七個顏色。驗收要比較預設、繼承和衍生處理完成後的結果。

[主題更新文件](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/component/src/theme/mod.rs#L275-L309)與[同步流程](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/component/src/theme/mod.rs#L315-L366)尤其值得讀。純色、可含漸層的繪製參數和基礎層投影要互相校準，切換字體還可能再刷新。建議把可寫的來源收斂到一處，從同一代快照產生各後端可讀投影。主題切換後不允許新背景搭配舊文字。

### 4.3　被忽略的平臺差異

1. [巢狀焦點範圍](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/base/src/focus_trap.rs#L58-L115)使用弱參照並依目前焦點樹選最內層。對話框關閉、重開時不應依靠註冊順序。
2. [文字模組](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/base/src/input/README.md#L1-L20)拆分編輯核心、單行、多行和編輯器。[編輯狀態](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/base/src/input/base/state.rs#L5-L32)涉及游標、選取區間及文字儲存，[觸控選取](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/component/src/input/input.rs#L20-L49)還能交給宿主。這些責任應留在熟悉平臺的地方。
3. [減少動態效果](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/base/src/reduce_motion.rs#L1-L51)處理系統偏好、應用覆蓋以及 Linux 非同步回報。[舊介面相容測試](https://github.com/longbridge/gpui-kit/blob/813b630ca6878ca6b7508c2c6a65177bdfd55f0a/crates/component/tests/integration/theme_compat.rs#L1-L34)保護外部呼叫者。每個新適配器都應交付偏好更新、升級與舊版相容的測試。

## 05　哪些要自研，哪些值得複用

| 選項 | 導入成本 | 主要風險 | 建議使用場合 |
|---|---|---|---|
| 直接採用 GPUI Kit | 使用 GPUI 的單一桌面產品最省事 | 版本、平臺、行為與 GPUI 綁定 | 先交付一個精美桌面產品時優先試用 |
| 直接採用 shadcn-rs | 有現成元件，原型快 | 各套件設計共享程度及事件契約不一 | 先驗證視覺方向，鎖定版本並補行為測試 |
| 將 Twill 設為公共核心 | 樣式與轉換起步快 | 公共型別演進、不同後端預設、轉換損失會外溢 | 封裝在可替換輸入模組內評估 |
| 自有設計契約及精選適配器 | 首批元件投入較高 | 需要維護相容、視覺及交互驗收 | 以跨框架、可換風格、可長期升級為產品目標時採用 |
| 自建渲染器、佈局與元件樹 | 最高 | 要持續承擔文字、輔助技術、事件與平臺整合 | 超出本案首版範圍 |

**保留自主權的地方**　參數名稱與格式、元件部位和尺度、狀態規則、如何回報降級、主題載入和相容政策、基準頁面及驗收結果。若 Twill 可可靠匯入測試集、升級時不影響公共介面，便可繼續用它。某個框架的元件若已通過行為與設計驗收，也可以直接包裝。

**控制維護成本**　設計師只需維護一份按鈕的共用規格。新增框架時需實作一次按鈕投射與互動接線。若每加一套風格都要在每個後端複製整份配色表，抽象就失敗了。不同框架的輸入法、焦點和元件樹仍有整合成本，不能靠資料格式消除。

## 06　建議架構與相依方向

以下名稱均為設計示意，尚未建立或發布套件。初期可放入同一個工作區，只有形成獨立相依邊界才拆包。

~~~text
設計師用的主題檔 ─┐
原生 Rust 型別 ───┼→ 解析與驗證 → 不可變主題快照 ─┐
可選 Twill 匯入 ──┘                                │
元件規格、部位、變體及局部覆蓋 ───────────────────┼→ 求出各部位的尺寸、繪製與動效
宿主輸入 → 互動規則 → 有效狀態與允許的操作 ───────┘               │
                   │                                               ↓
                   └──────────────────→ egui／iced／GPUI／Slint 適配器
                                            ↓
                              宿主佈局、文字、焦點、事件與渲染
~~~

| 建議模組 | 擁有的資料和責任 | 明確邊界 |
|---|---|---|
| `design-core` | 色彩、尺度、語義角色、部位、狀態、規則與已解析結果 | 不依賴 GUI、檔案監看或作業系統。純函式可測 |
| `design-theme` | 主題格式、舊版遷移、別名圖、驗證、不可變快照 | 所有寫入經過同一提交程序。檔案讀取或嵌入由宿主選擇 |
| `design-recipes` | 元件各部位的預設、變體、尺寸及互動外觀 | 與後端共用，允許應用擴充自訂元件 |
| `design-behavior` | 按鈕可觸發條件、選單移動、開關與動畫生命週期的純規則 | 由宿主管理實際焦點、視窗和事件註冊 |
| `design-egui`、`design-iced` | 轉換尺寸與色彩、元件組合、原生事件、視窗資源、能力回報 | 各自只依賴一種框架。不能透過共用層要求另一種後端 |
| `design-kit`、展示程式與測試 | 可選單入口、可複用頁面區塊、實際示例、相容報告 | 展示、截圖和基準工具不進入產品依賴 |

### 6.1　主題有三層，更新只有一條路

| 層 | 例子 | 設計者可以做什麼 |
|---|---|---|
| 基礎值 | `indigo.600`、`space.3`、`font.body` | 選色階、邏輯長度、字型與字重 |
| 語義角色 | `action.primary.fill`、`on_primary`、`surface.panel`、`focus.ring` | 一起定義底色與文字，建立明暗、高對比和品牌模式 |
| 元件部位 | `button.primary.root.fill`、`button.label`、`input.error` | 局部修改按鈕或輸入框，不污染其他元件 |

外部交換可採用 [DTCG（設計參數社群）2025.10 格式](https://www.designtokens.org/tr/2025.10/format/)的明確子集，另參考[多情境解析規範](https://www.designtokens.org/tr/2025.10/resolver/)。兩者屬於社群規格。第一批匯入色彩、尺寸、字體、時間與參照。元件部位、互動順序及能力診斷獨立版本化。未支援的單位或色域需報告，切勿宣稱完整相容。

載入流程如下。

1. 檢查版本、大小、層數、鍵數及資源來源。外部主題先限制為資料檔，禁止任意程式、網路載入與未授權路徑。
2. 將鍵名轉成穩定的內部識別，檢查遺失、參照循環、類型、非有限數值與必填前景背景配對。錯誤要能追溯到檔案、鍵和參照鏈。
3. 依應用、視窗、區域、元件的順序建立局部上下文。視窗與區域各有識別與修訂號。明暗跟隨系統、明確選亮、明確選暗應分開儲存。
4. 所有必要資料都解析成功後才發布新快照。失敗保留上一個有效版本。較早載入的結果遲到時不得覆蓋新版本。舊快照在最後一個使用者釋放後回收。
5. 只改色彩就重繪。字體、行高、間距改變要重新量測。主題切換保留輸入中的文字、選取、焦點、捲動與浮層狀態。無法做到的地方列為已知限制。

### 6.2　決定覆蓋順序，讓同一組狀態產生唯一答案

建議先建立部位，再逐屬性解析。一般樣式來源由低至高為基礎預設、風格包、應用、視窗、區域、實例。每一來源內由通用值、變體與尺寸、斷點、狀態，到明確複合狀態。同級以顯式規則順序決定。欄位至少區分沿用、指定、清除回到初始值。缺值與刻意清除不能混用。

**關鍵決定**　一般互動狀態由低至高採選取或切換、懸停、按下。禁用及忙碌先排除觸發能力，並遮蔽懸停和按下。錯誤邊界與鍵盤焦點框各有獨立部位。最後施加系統高對比、減少動態效果及焦點可見等保護。狀態規則不能更改事件權限。若要跨所有狀態強制改色，使用明確的專用覆蓋，並經對比檢查。

| 複合情況 | 預期外觀 | 預期行為 |
|---|---|---|
| 已選取又按下 | 保留選取標記，按下改變填色 | 放開仍可用時只觸發一次 |
| 鍵盤焦點加驗證失敗 | 外圈顯示焦點，內邊框、文字和圖示顯示錯誤 | 可繼續輸入，輔助技術能找到錯誤說明 |
| 載入中又懸停 | 保持內容寬度和等待指示，不給可點擊回饋 | 禁止二次提交。忙碌期間保留原焦點，讓使用者能離開 |
| 已停用但保留選取 | 降低強調度，仍能辨識已選 | 停止觸發，跳過新的鍵盤停靠，處理現有焦點轉移 |
| 唯讀輸入框 | 文字仍可辨識 | 若契約要求可選取與複製，單純關閉互動不足以達標 |

測試優先順序和套用順序要公開。除錯工具應能顯示某個欄位最終來自哪一層、套用了哪些條件、後端是否改寫了它。

## 07　實際開發者如何使用

### 7.1　入口應該少，宿主語法可以不同

以下是介面構想，無法直接編譯。舊專案以 `install(宿主, 主題)` 啟用可映射的全域樣式，同時回傳覆蓋報告及解除安裝的操作介面。只更改框架可控的預設值。自繪、硬編碼和特殊佈局仍由原作者決定。若宿主沒有可靠的全域入口，提供局部包裝。不能在每一幀覆蓋使用者的設定。

新增「儲存」元件時，兩套框架的設計宣告使用同一份 `ButtonSpec::primary().size(Medium).busy(saving)`。尺寸、忙碌、圖示和標籤可共用。以下各列保留原框架的操作模型。

| 入口 | 設計示意 | 行為責任 |
|---|---|---|
| egui | `kit.button(ui, save_id, "儲存", spec).clicked()` | 回傳已由宿主實際限制的回應。跨幀用穩定識別碼保存動畫 |
| iced | `kit.button("儲存", spec).on_press(Message::Save)` | 保留訊息流。最後組裝才依有效狀態決定是否綁定觸發，後設回呼也無法繞過 |
| GPUI | `kit.button(save_id, "儲存", spec).on_click(save)` | 使用原生識別、焦點連結與事件回呼。避免建立第二套焦點樹 |
| Slint | 產生主題屬性與可匯入的按鈕元件 | 屬性繫結和事件留在 Slint。先驗證生成與更新成本，再決定完整支援 |

每個按鈕產生一份可測的部位結果，例如外框、標籤、前置圖示、尾端圖示、焦點環與等待指示。測量與繪製使用同一版結果，避免懸停時才改變邊框造成跳動。文字要允許不同語言自然擴張，對忙碌操作預留指示空間。用同一套尺寸表協調相鄰輸入框、按鈕、下拉選單的基線。

#### 一次解析範例

假設儲存按鈕位於深色視窗、緊湊設定區，鍵盤焦點仍在按鈕上。使用者提交後，滑鼠也移到它上面。以下是新框架的預期結果。

| 輸入來源 | 決策 | 後端拿到的結果 |
|---|---|---|
| 視窗套用暗色，區域只改密度 | 繼承深色前景與背景配對，改用緊湊尺寸 | 已求值的色彩、最小高度、內距及字型角色 |
| 已提交、仍有焦點、滑鼠懸停 | 忙碌遮蔽懸停，焦點顯示獨立處理 | 保留焦點環和文字，等待圖示替換原圖示，內容寬度不變 |
| 禁止送出下一次儲存 | 滑鼠、鍵盤與輔助動作共用同一判斷 | 不產生第二個儲存請求，輔助技術能讀出忙碌狀態 |
| 宿主停用控制項會丟失焦點 | 嘗試保留焦點並攔截觸發。若宿主無法兼顧則標成待補足 | 不可只將按鈕變灰後宣稱支援 |
| 視窗在儲存回應前關閉 | 核對元件生命週期及該次請求識別 | 不向已關閉或新建的同名視窗寫回。業務儲存結果由應用處理 |

### 7.2　相容程度要按功能列出

以下是自研的目標分級。每個結果都必須帶有框架、版本、渲染器、作業系統及元件名稱，不能直接標示整個平臺已支援。

| 等級 | 判準 | 示例 |
|---|---|---|
| 直接支援 | 宿主有一致語義 | 單色背景、標準文字、可表達的內距 |
| 補充實作 | 需附加節點或自繪，行為完整且經驗收 | 用父容器表達外距，額外繪製焦點外圈 |
| 視覺降級 | 明確說明差異、替代值和成本 | 多層陰影簡化，玻璃材質改為不透明表面 |
| 不支援 | 必要語義無法表達或驗收 | 禁用仍觸發、輸入法中斷、對話框焦點逃逸，不得宣稱元件相容 |
| 未驗證 | 沒有符合條件的測試證據 | 只編譯成功、只測同框架的另一個渲染器 |

後端判斷需要考慮資料值。例如 12 與 192 的內距不能因同屬內距就共用「直接支援」標記。對 192 可選擇較大的父層佈局，或回報受限。開發時對必要屬性採嚴格模式，次要效果可按產品設定使用已核准的替代方案。正式版按一次性診斷記錄，避免逐幀刷出相同訊息。

### 7.3　完整生命週期

- **啟動與作用域**　載入嵌入的基本主題。視窗可自訂明暗、密度及字體。每個宿主只建立一個偏好觀察者。重複安裝要可辨識，解除時不能回寫蓋掉其他人後來的修改。
- **輸入**　實際可用性由宿主可用、祖先可用、元件允許、操作存在、非忙碌共同決定。按下後若失焦、取消捕捉或被禁用，清理按壓狀態。滑鼠、觸控、鍵盤與輔助操作都要在提交前再次判斷。不要同時從按鍵與框架合成點擊各送一次。
- **浮層**　記住觸發者的弱參照。開啟後聚焦第一個合法項目，最內層對話框管理焦點。關閉時先停止接收操作，視覺可等待退場。完成事件必須匹配視窗、元件身分及開啟代次。原觸發者已刪除時回到父層有效目標。減少動態效果時直接完成，不能等不存在的動畫。
- **回收**　虛擬列表使用資料識別碼而非可見列號。刪除元件時釋放焦點、計時器、訂閱及捕捉。關閉視窗清除本地快取及繪製資源，舊回呼不得寫入重用的識別碼。具有視窗所有權的原生資源不可跨視窗重用。

## 08　視覺與工程品質

### 8.1　先設計兩個看得出差別的真實頁面

首版只做一套精修風格，包含明暗兩種色彩和舒適、緊湊兩種密度。完成後另做一小套不同圓角、層級、字重與密度的測試風格，驗證新增風格是否需要修改宿主程式。不要用十套只有強調色不同的主題代替設計驗收。

| 頁面 | 觀察項目 | 優先元件 |
|---|---|---|
| 設定中心 | 側欄和標題層級、分組、標籤與說明文字、錯誤、儲存中、未儲存離開確認 | 文字、按鈕、輸入框、開關、區段、對話框 |
| 可搜尋的資料清單 | 工具列、選取、空狀態、長文字截斷、列密度、權限變更、刪除確認 | 搜尋框、圖示按鈕、列表項、複選框、浮層 |

建議起始規格為 4 單位間距網格，常用間距 4、8、12、16、24、32。舒適控制項以 36、緊湊以 32 為起始高度。字級 14、行高 20 為正文字體起點。中文、字重與系統放大超出時依量測調整。觸控需單獨定義最小命中區。所有數值均為原型候選值。

**視覺驗收**　同一頁並列檢視繁中、英文、超長名稱、缺字回退、錯誤、無資料、等待、暗色及高對比。比較標籤基線、內容層級、圖示筆畫與間隔、焦點和捲動裁切。選一個真的沒參與設計的開發者，根據文件組出第三頁，記錄手寫尺寸、顏色和特例數量。能減少這些特例才有「導入即好看」的產品價值。

### 8.2　平臺規則與效能假設

- **座標**　核心儲存浮點邏輯尺寸、字體相對單位及邏輯起始與結束方向。只在需要時由宿主進行像素對齊。跨螢幕、125% 和 150% 縮放檢查細線、命中位置和二次縮放。百分比取決於父層，保留給佈局階段。
- **文字**　內建角色映射到系統及可選字型。中文回退、混排、從右至左排列、組字候選窗與快速切換輸入法逐平臺驗證。禁止用一份預測字寬代替各後端排版引擎。
- **顏色**　明定色彩空間、透明度和轉換順序，顏色與背景材質分離。一般透明色只在轉接邊界依需要做預乘。對半透明文字、重疊陰影、漸層及無該色域支援的輸出做基準比對。
- **快取**　主題和風格切換時計算靜態部分。按需快取常見部位組合。鍵包含主題快照、作用域覆蓋版本、元件及部位、變體、尺寸、有效狀態、斷點和相關環境。繪製投影另含後端和縮放。文字內容、時間和任意浮點動畫進度不進入永久樣式快取。限制每視窗容量並記錄命中及淘汰。
- **動效**　共用時間、曲線及取消規則。計時與重繪由宿主執行。視窗隱藏、元件卸載或動畫結束即停。保留減少動態效果模式下的狀態提示。
- **量測**　分開量測冷啟動、首次產生樣式、預熱後命中、不同狀態切換、主題改色與換字體。建立 100、1,000 個可見控制項及 10,000 筆虛擬資料的場景，以相同宿主、渲染器和內容作基線。記錄中位數、95 和 99 百分位、配置次數與位元組、快取上限、峰值記憶體、套件大小和編譯時間。只將「已預熱、已駐留、固定尺寸的核心樣式查詢」設定為零新增堆積配置目標。尚未量測，無法外推整幀表現。

## 09　驗證順序與停止條件

| 階段 | 交付 | 通過條件 |
|---|---|---|
| 0　建立基準 | 固定原始碼、測試包及行為差異表 | 能重現既有差異，標明測到哪一層。本次已完成抽樣 |
| 1　最小跨框架驗證 | egui 與 iced 的相同按鈕、輸入框、對話框，含錯誤與忙碌狀態 | 同一份設計規格，兩套原生事件。任一後端出現重複提交、焦點遺失或組字中斷，就先停下擴增元件 |
| 2　可交付的視覺設計 | 設定中心、資料清單、元件展示、局部改色與外觀預覽 | 新增第二套測試風格只需改設計資產。切換主題不丟失編輯內容。無須為每頁補一批硬編碼顏色 |
| 3　桌面相容 | 每個框架在 macOS、Windows、Linux 的版本與渲染器清單 | 每個宣稱支援的組合都具備實際啟動、輸入、焦點、主題刷新、縮放與截圖證據。Linux 分列 X11 與 Wayland |
| 4　延伸驗證 | GPUI Kit 先接主題或單個元件，Slint 先試屬性生成 | 第三個框架真正加入時，既有核心無須加入後端型別。擴充不破壞前兩個框架，也不默默降低能力 |

先以桌面驗證「跨平臺」。行動端、瀏覽器與作業系統原生控制項另建驗收範圍，依宿主可支援性評估。第三方只想提供外觀轉換時，應明示相容到主題或樣式層。

### 首版必須進入測試的情境

| 代號 | 操作 | 可判斷的結果 |
|---|---|---|
| A01 | 按下後才禁用，放開時仍禁用。忙碌時再按確認鍵 | 操作次數為 0，沒有卡住的按壓外觀 |
| A02 | 正常使用滑鼠、空白、確認鍵及輔助操作分別觸發 | 每次各 1 次。沒有操作的按鈕無法觸發 |
| A03 | 錯誤輸入框有焦點，中文組字中更換明暗 | 無意外提交。焦點、選取與組字維持，焦點圈和錯誤同時可辨 |
| A04 | 退出、重開、再退出，舊動畫完成。另測刪除原觸發者 | 舊回呼無作用。新退場完成一次，焦點有有效歸宿 |
| A05 | 兩視窗不同主題，更新其中一個，輸入錯誤設定或循環別名 | 另一視窗不受影響。失敗保留原快照，修復後能載入 |
| A06 | 傳入無法表示的內距、缺失變數、未支援的模糊材質 | 必要項拒絕或補充實作。視覺替代有原因和可查的結果 |
| A07 | 持續捲動、移除元件、重開視窗及切換主題各多輪 | 焦點不錯移，快取有界，資源與訂閱數回到基線 |
| A08 | 只引入核心、單一適配器、兩個適配器，升級其中一個 | 核心不帶圖形框架，單框架不拉入另一套。既有範例仍能編譯 |

**發布政策**　各轉接器按已驗證的框架版本分開發布。公共型別避免外部窮舉與依賴完整結構字面值。主題格式有獨立版本和遷移測例。跨框架比較記錄部位幾何及語義，視覺回歸則在同一平臺、字型與渲染器內比對截圖。真實輸入法和螢幕閱讀器需要平臺測試。

**第一個投資決策點**　只做一張有姓名輸入、儲存按鈕和離開確認的設定頁。若兩個宿主可以共用部位設計與狀態測例、各自保留原生輸入，且新風格不必在兩處改碼，就值得繼續。若共用樣式只能覆蓋配色，則先縮小全域主題承諾，將精力集中於成套元件和頁面區塊。

## 10　測試記錄與可重現範圍

環境為 macOS 27.2.1、Apple Silicon、Rust 1.100.1，egui 0.33.3。封裝版重跑時，編譯併發數和測試執行緒數均設為 1。配套的 [rust-ui-probes.zip（可重現測試）](./rust-ui-probes.zip) 包含測試、鎖檔、準備腳本、來源校驗、現況與失敗記錄。解壓後依 README.md 執行，首次準備需要下載固定版本的原始碼。封裝後以本地相同的下載檔重新解壓、校驗及重跑，結果一致。

| 測試組 | 結果與限制 |
|---|---|
| Twill | 核心 101、egui 轉接器 8 項上游單元測試通過。共用轉換輔助套件沒有單元測試 |
| shadcn-rs | 共用層 202、按鈕子集 3 項上游測試通過。共用層以最小清單連結上面同一份核心，未開啟選用功能 |
| 自訂觀察測試 | Twill 5、按鈕記錄與對照 2、退場狀態機 1，共 8 項通過 |
| 合計 | 314 項上游測試與 8 項觀察測試通過。另有 2 項產品規格獨立執行，均失敗，詳見 `strict.log` |
| 未執行 | 完整應用、全部上游工作區、GPUI Kit、iced、Slint、實際視窗、鍵盤與輸入法、螢幕閱讀器、跨平臺及效能驗收 |

重現按鈕時，以「點擊幀數應為 0」為判準。`disabled_must_not_activate` 和 `loading_must_not_activate` 都得到 1。觀察測試通過的意義是重現現況。產品規格的失敗保留在另一組命令中，方便將新實作或新版上游接入後繼續驗證。未修改三個上游專案。
