# Rust UI Bricks V6：十套現代開源互動庫精粹 × Bento 匠藝美學 × 23 條熱路徑 0GC 架構規格

> 本規格完整記錄 **V6** 如何吸收十套最具代表性的現代開源互動庫（`sonner`、`cmdk`、`dnd-kit`、`TanStack/table`、`input-otp`、`number-flow`、`embla-carousel`、`react-day-picker`、`react-dropzone`、`floating-ui`）的核心互動工程精華，並結合 **Apple / macOS 級 Bento 匠藝視覺語言**，以 **零外部依賴、`#![forbid(unsafe_code)]`、嚴格線性生命週期、23 條熱路徑 0GC 數學實證** 全面落地於純 Rust 七套件核心與六頁離線互動原型。

---

## 1. 十庫核心機制深度對照與純 Rust 0GC 原生架構

| # | 參考開源庫 | 吸收之核心互動與工程精粹 | 純 Rust 0GC 模組與型別 | 線性生命週期與安全保證 | Release 實測（0GC） |
|---|---|---|---|---|---|
| 1 | **sonner** (`emilkowalski/sonner`) | 堆疊景深收合（1.0→0.95→0.90）、懸停／聚焦自動展開與計時暫停、Promise 原地轉態、滑動關閉門檻回彈 | [`bricks_behavior::sonner::SonnerEngine`](../../crates/bricks-behavior/src/sonner.rs) | 同一 `NotificationId` 原地完成 `Loading → Success/Danger`，重複 resolve 零副作用；`dismissible=false` 拒絕滑動關閉；視窗失焦自動暫停 | `allocs=0` · P99 **42 ns** |
| 2 | **cmdk** (`pacocoursey/cmdk`) | 模糊子序列評分（前綴＋詞界縮寫＋連擊加分）、高光標記、分組隱藏、巢狀子頁堆疊與空白 Backspace 退回 | [`bricks_behavior::command::CommandPaletteEngine`](../../crates/bricks-behavior/src/command.rs) | 呼叫端固定緩衝區原地穩定排序（0GC）；UTF-8 安全字元掃描；自動跳過停用項與非當前子頁命令 | `allocs=0` · P99 **209 ns** |
| 3 | **dnd-kit** (`clauderic/dnd-kit`) | 雙感測器（指標距離門檻＋鍵盤 Space/↑↓/Esc）、三種碰撞策略（`ClosestCenter`/`ClosestCorners`/`PointerWithin`）、把手保護與軸向鎖定 | [`bricks_behavior::sortable::SortableEngine`](../../crates/bricks-behavior/src/sortable.rs) | 嚴格隔離 `preview` 與 `committed`；`Escape`／取消原子還原零殘留；重複項目 ID 與無把手拖曳於入口拒絕 | `allocs=0` · P99 **42 ns** |
| 4 | **TanStack Table** (`TanStack/table`) | 無頭多欄優先權排序（`None→Asc→Desc→None`＋Shift 多欄堆疊）、欄位顯隱、移動順序與自動夾緊分頁 | [`bricks_list_data::table::TableEngine`](../../crates/bricks-list-data/src/table.rs) | 不可隱藏欄位與「至少保留一欄可見」防死鎖；篩選縮小總列數時自動夾緊 `page_index` 絕不越界 | `allocs=0` · P99 **42 ns** |
| 5 | **input-otp** (`guilhermerodz/input-otp`) | 單一固定陣列槽位狀態、模式過濾（`Numeric`/`Alphanumeric`/`Hex`）、貼上淨化自動順填、Backspace 智慧退格 | [`bricks_behavior::otp::OtpEngine`](../../crates/bricks-behavior/src/otp.rs) | `Copy` 固定 `[u8; MAX_SLOTS]` 零配置；`completed` 僅於未完成轉完成時觸發一次 | `allocs=0` · P99 **42 ns** |
| 6 | **number-flow** (`barvian/number-flow`) | 平滑滾動數字與逐位滾輪（`DigitRollSlot` 方向 `Up`/`Down`）、千分位格式化、中途中斷平滑重定位 | [`bricks_behavior::number_flow::NumberFlowEngine`](../../crates/bricks-behavior/src/number_flow.rs) | 純整數定點縮放＋整數三次緩出 `1-(1-t)³`（零浮點漂移）；`reduced_motion=true` 即時到位 | `allocs=0` · P99 **42 ns** |
| 7 | **embla-carousel** (`davidjerleke/embla-carousel`) | `Start`/`Center`/`End` 對齊、循環邊界、指標位移與慣性速度吸附、RTL 鍵盤鏡射、安全自動播放 | [`bricks_behavior::carousel::CarouselEngine`](../../crates/bricks-behavior/src/carousel.rs) | 拖曳中、懸停暫停或 `reduced_motion=true` 永不自動跳轉；空投影片於建構期拒絕 | `allocs=0` · P99 **42 ns** |
| 8 | **react-day-picker** (`gpbl/react-day-picker`) | 42 格 0GC 格里曆、單日／區間選取、今天標記、最小／最大晚數限制、跨停用日區間保護與月份跳轉 | [`bricks_behavior::calendar::CalendarEngine`](../../crates/bricks-behavior/src/calendar.rs) | Howard Hinnant 純整數曆法；`exclude_disabled_in_range` 阻擋跨越停用日之非法區間；`selected_nights()` O(1) | `allocs=0` · P99 **< 1 µs** |
| 9 | **react-dropzone** (`react-dropzone/react-dropzone`) | 巢狀拖入深度計數防閃爍（`drag_depth`）、副檔名位元遮罩、大小／數量限額、檔案線性上傳狀態機 | [`bricks_behavior::dropzone::DropzoneEngine`](../../crates/bricks-behavior/src/dropzone.rs) | 圖片位元組直接串接 `validate_image_asset` 攔截惡意 SVG XSS（`UnsafeContent`）；`Completed`/`Failed`/`Cancelled` 單一終態不可逆轉 | `allocs=0` · P99 **42 ns** |
| 10 | **floating-ui** (`floating-ui/floating-ui`) | 完整中介軟體管線：`offset(main+cross) → flip → shift → size → arrow(圓角約束+center_offset) → hide` | [`bricks_behavior::overlay::compute_floating_position`](../../crates/bricks-behavior/src/overlay.rs) | 啟用 `shift` 時 `flip` 優先解決主軸溢出並保留對齊方向；完整保留既有 `solve_placement` 零破壞相容 | `allocs=0` · P99 **42 ns** |
| +1 | **Bento SeatMap**（航空／場館選座矩陣） | 二維走道座位矩陣、已佔用／停用拒選、單選自動平順切換與多選上限、二維方向鍵導覽與費用彙總 | [`bricks_behavior::seatmap::SeatMapEngine`](../../crates/bricks-behavior/src/seatmap.rs) | 固定 `[[SeatCell; COLS]; ROWS]` 零堆積配置；單選模式切換自動釋放舊座，杜絕重複計費 | `allocs=0` · P99 **42 ns** |

---

## 2. Bento 匠藝美學系統升級（18 品牌 × 2 明暗 = 36 色盤 / 1,188 WCAG 2.2）

V6 在既有 16 套品牌（8 經典＋賽博／二次元／漫畫／五大遊戲風）之上，新增兩套高完成度現代匠藝品牌與第 12 種表面材質 **`SurfaceStyle::Bento`**（對應 `StyleArchetype::Bento` 與 `CustomStylePack::bento_frost()`）：

1. **冰川清透（`BrandPreset::Frost`）**：
   - 淺色採用冷白畫布 `#F3F5F9` 襯托純白 `#FFFFFF` Bento 浮卡與清澈湛藍 `#225CE3`；深色採用極夜墨藍 `#0D1117` 與晴空電藍 `#73B2FF`。
2. **北歐原木（`BrandPreset::Nordic`）**：
   - 淺色採用溫潤石白 `#F5F3EE` 搭配深松杉綠 `#225E4A`；深色採用冷炭墨綠 `#121513` 與薄荷杉青 `#7CD6B1`。
3. **匠藝 Bento 表面（`SurfaceStyle::Bento`）**：
   - 20px 大圓角、微透髮絲外框、頂部 1px 內高光與雙層柔霧擴散陰影，讓高密度資訊（驗證碼、分段控制、天氣、匯率、輪播、可排序行程、日曆、滾動價格、航空選座、資料表、上傳區）在單一視窗內仍保持輕盈呼吸感與極高可讀性。
4. **元件目錄擴展（60 → 74 種 0GC 借用規格）**：
   - [`crates/bricks-components/src/catalog.rs`](../../crates/bricks-components/src/catalog.rs) 新增 14 種規格：`SonnerStackSpec`、`OtpInputSpec`、`NumberFlowSpec`、`CarouselSpec`、`DropzoneSpec`、`SortableListSpec`、`DataTableSpec`、`FloatingArrowSpec`、`SegmentedControlSpec`、`SeatMapSpec`、`WeatherCardSpec`、`CurrencySwapSpec`、`PriceTrendCardSpec`、`ContextMenuSpec`。

---

## 3. 全域互動體驗與瀏覽器展廳（`bento.html` ＋ `components.html` §16）

- **[Bento 美學與十庫互動展廳](prototype/bento.html)**：將十庫互動引擎編織於真實差旅訂票情境——改選日曆晚數、切換往返／單程、加減乘客人數或點擊機艙座位（如 `15A` → `11A`）都會即時驅動 **NumberFlow** 滾動總價；點擊「鎖定價格」觸發 **Sonner Promise** 原地轉態通知；點擊「想去哪兒 `⌘K`」喚出支援模糊高光與巢狀子頁的 **cmdk** 命令面板；行程清單同時支援指標拖曳與鍵盤 `Space + ↑/↓`；下方整合 **TanStack Table**（含自動翻轉＋水平位移之 **Floating UI** 欄位顯隱彈層）、**React Dropzone**（含惡意 SVG XSS 實測攔截）與 **Floating UI 箭頭舞台**。
- **跨頁升級**：全站 6 頁的頂部導覽、**cmdk** 命令面板與 **Sonner** 堆疊收合通知皆已同步升級，並通過真實 Chromium 檢查。

---

## 4. 完整驗證與品質閘門證據

| 驗證項目 | 驗證範圍 | 實測結果 |
|---|---|---|
| **Rust 靜態與嚴格檢查** | `cargo clippy --workspace --all-targets -- -D warnings`（`#![forbid(unsafe_code)]`、禁 `unwrap`/`expect`/`panic`） | **0 警告、0 錯誤** |
| **Rust 單元與整合測試** | `cargo test --workspace` ＋ `combobox-contract-lab` ＋ `visual-contract-lab` | **35/35 工作區測試＋24/24 研究實驗室全數通過**（含 36 色盤 1,188 WCAG 對比、2,500 次模糊測試與 V6 十庫全覆蓋） |
| **0GC 數學證明（Release）** | `bricks-testkit/tests/zero_gc_proof.rs`（`#[global_allocator]` 計數器） | **23 條核心熱路徑（52,000 次迭代）全數 `allocs=0, deallocs=0`**，P99 42 ns – 2.58 µs |
| **Chromium 色盤對比稽核** | 18 品牌 × 2 明暗 = 36 色盤（900 組文字＋288 組非文字） | **1,188/1,188 全部合格**（文字最低 **5.84:1**，邊界最低 **3.68:1**） |
| **Chromium 版面、縮放與強制色** | 6 頁 × LTR/RTL × 16px/32px × 7 寬度（320–1180px）＋ 6 頁 `forced-colors` 模態 | **336 組版面組合零水平溢位**，零未處理頁面錯誤 |
| **視覺截圖與雜湊驗證** | `review.cjs --capture` 產出 19 張截圖並目檢 V6 `bento-frost` / `bento-nordic` / `bento-dark` | 全部通過並完成 `交付檔案.sha256` 校驗 |
