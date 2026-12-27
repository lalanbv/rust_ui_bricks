# Rust UI Bricks：十三套 Web 元件庫原生 Rust 復刻總體架構與可執行實作方案

[返回專案首頁](../../README.md) · [13 套元件庫原始碼比較](Web-元件庫原始碼比較.md) · [主題檔案格式與相容性規格](Rust-UI-Bricks-主題檔案格式與相容性規格.md) · [五類宿主適配規格](Rust-UI-Bricks-Tauri-GPUI-egui-iced-GTK4-適配規格.md) · [生命週期、0GC 與驗收規格](Rust-UI-Bricks-生命週期-0GC與驗收規格.md) · [Rust UI Bricks（鏽磚）介面設計](../interface-design/README.md)

本文件在既有 13 套 Web 元件庫原始碼研究、40 條主題格式驗收情境（TH-01..40）、五類宿主適配規範與 56 條全域不變量（INV-01..56）基礎上，提出並**實際交付可編譯、零外部依賴、生產庫全面 `#![forbid(unsafe_code)]`、11 條核心熱路徑經全域計數配置器實證 0GC（全數低於 1 µs P99）的七套件純 Rust 工作區（`crates/*`）**，將 13 套 Web 端主流元件庫的架構與元件最佳實踐以原生 Rust 所有權、固定容量槽位與線性狀態機方式完整收斂與復刻。

---

## 一、十三套 Web 元件庫精華萃取與原生 Rust 最優解收斂

針對指定的 13 套 Web 端元件庫，本方案徹底剔除 DOM、CSS 級聯、跨上下文動態注入與執行期 GC 閉包，逐庫提煉其核心設計優勢，轉譯為 Rust 的零成本型別系統、固定容量內聯資料結構與可證明無環的線性狀態機：

| Web 元件庫 | 萃取之最佳設計機制 | Web 實作代價（Rust 端剔除） | Rust UI Bricks 原生復刻落點 |
|---|---|---|---|
| **Ant Design** | 四階權杖推導、語義部位、巢狀主題隔離、Tree/Cascader/DatePicker 企業資料元件 | 執行期 CSS-in-JS 雜湊快取、跨上下文靜態彈窗失聯 | `bricks-tokens` + `bricks-resolve`（`ThemeSpec → ResolvedSnapshot → .bricks-theme`） + `bricks-behavior::{tree, calendar}` |
| **Ant Design Vue** | `useTheme` 關閉繼承開關、延遲忙碌態、Tooltip 空內容不開啟、多維表格資料組合 | Vue 響應式作用域耦合與動態樣式標籤注入 | `bricks-resolve::OverrideOp::{Inherit, Set, Reset}` + `bricks-behavior::ActionSlot` + `bricks-list-data` |
| **Element UI** | 離線編譯視覺基線、表單欄位註冊與重設語義、PopupManager 按識別精確移除 | Sass 編譯期靜態化無法即時多窗換膚 | `bricks-behavior::{form, overlay}`（按 `OverlayId` 精確移除與獨立驗證票） |
| **Element Plus** | 焦點陷阱解耦、遮罩同目標按下／放開驗證、一般表格與虛擬表格（TableV2）統一、TreeV2 停用跳過 | 雙套表格維護與複雜 DOM 屬性同步 | `bricks-behavior::{overlay, tree}` + `bricks-list-data::{ListStore, VariableVirtualViewport}` |
| **Naive UI** | `common / self / peers` 層級隔離、未知總數分頁、Drawer 組字與 Escape 隔離、禁止無界關聯覆寫 | 關聯元件覆寫鏈追蹤困難 | `bricks-resolve::ScopeOverrides`（父鏈深度 ≤32、無環）+ `bricks-behavior::combobox`（組字保護） |
| **Arco Design Vue** | 五維度樣式正交、Trigger 外部點擊與定位整合、表格 `onlyCurrent` 明確換頁範圍 | 單一框架 Teleport 與生命週期綁定 | `bricks-tokens`（8 品牌 × 5 材質 × 3 圓角 × 3 密度 × 2 明暗）+ `SelectionScope::CurrentPage` |
| **Arco Design React** | 忙碌時固定按鈕幾何防抖動、虛擬清單視口上方插列捲動錨點補償、Drawer 完全開啟後鎖焦 | 命令式全域通知跨窗污染 | `bricks-behavior::resolve_button` + `bricks-list-data::{compensate_scroll_on_insert, VariableVirtualViewport}` |
| **TDesign Vue** | 跨框架共用語義權杖子模組、Popup 明確關閉原因（`DismissReason`）、確認／重設／清空三態分離 | 子模組版本漂移、盲目 `pop` 堆疊頂層導致錯位 | `bricks-behavior::DismissReason` + 固定精確索引移除 + `FormEngine::clear_feedback` |
| **Vuetify** | 前景自動配對、密度獨立於變體、Overlay 三種捲動策略（`Block`/`Reposition`/`Close`）與翻轉上限 | 強綁定 Material 外觀與全域瀏覽器斷點 | `bricks-tokens::auto_foreground` + `ScrollPolicy` + 12 候選 O(1) `solve_placement` |
| **MUI (Material UI)** | `THEME_ID` 命名空間隔離、`slotProps` 部位覆寫、Modal 遮罩同目標手勢驗證、DataGrid 欄寬與凍結欄 | 任意元件替換破壞事件與無障礙契約 | `bricks-resolve::ComponentPart` + `bricks-list-data::ColumnLayoutEngine` + 密封 `HostAdapter` |
| **shadcn/ui** | 清晰可讀變體配方、外觀與無頭行為原語徹底分離、可組合 Command Palette 與 Toast 佇列 | 複製代碼後的長期升級合併成本 | `bricks-components::catalog`（44 種純借用規格）與 `bricks-behavior::{navigation, overlay}` 分離 |
| **Vant (Weapp)** | 宿主能力分級（安全區與降級）、非同步關閉前攔截（`beforeClose`）、下拉整理與滑動動作列 | 依賴小程式模板環境，缺少桌面鍵盤網格 | `bricks-components::CapabilityRecord` + `bricks-behavior::gesture::{PullRefreshEngine, SwipeCellEngine}` |
| **Ant Design Mobile** | `use-showing-guard` 防同點擊開啟後立即自關、無限載入單一在途與明確失敗重試、手勢讓出 | 依賴瀏覽器觸控事件與 CSS 動畫結束時機 | `OverlayArbiter` 同 `InputId` 自關防護（INV-39）+ `InfiniteScrollEngine` + `ManipulationEngine` |

---

## 二、純 Rust 七套件工作區架構（零外部依賴、生產庫零 `unsafe`）

根目錄 [Cargo.toml](../../Cargo.toml) 採 Rust 2024 Edition，所有 6 個核心／適配庫套件啟用 `#![forbid(unsafe_code)]`，並透過 `workspace.exclude` 與既有獨立契約模型（`research/combobox-contract-lab`、`research/visual-contract-lab`）零衝突共存：

```mermaid
flowchart TD
    T["bricks-tokens\n21 種不可回繞 ID · sRGB/WCAG · 10 色盤 · 5 樣式軸 · 錯誤分類"]
    R["bricks-resolve\n作用域繼承/重設 · 原子發布 · 嚴格 .bricks.json\nFIPS 180-4 SHA-256 · 160B .bricks-theme 二進位快照 · DTCG 2025.10"]
    B["bricks-behavior\nRuntime/Window · Button · Form · Combobox · 5 類 Overlay\nManipulation · Motion · Tree · Calendar · Tabs/Menu/Toast · Mobile Gestures"]
    L["bricks-list-data\nListStore/墓碑 · 跨頁選取與動作票 · QueryTicket\nFenwick O(log N) 可變列高虛擬視口 · 凍結欄位拖曳引擎"]
    C["bricks-components\n44 種借用規格目錄 · 五類宿主能力矩陣\n設定中心(MVP) · 紀錄瀏覽器(MVU)"]
    A["bricks-adapters\n密封 HostAdapter · egui · GTK4/Relm4 · iced · GPUI · Tauri §8 跨程序橋接"]
    K["bricks-testkit\nINV-01..56 · TH-01..28 十份金樣本 · 2,500 次模糊測試\n11 條熱路徑計數配置器 0GC 證明與 P99 延遲稽核"]

    R --> T
    B --> T
    L --> T
    C --> T
    C --> R
    C --> B
    C --> L
    A --> T
    A --> R
    A --> B
    A --> C
    K --> B
    K -.dev.-> T
    K -.dev.-> R
    K -.dev.-> L
    K -.dev.-> C
    K -.dev.-> A
```

| 套件 | 路徑 | 職責與關鍵工程保證 |
|---|---|---|
| `bricks-tokens` | [crates/bricks-tokens](../../crates/bricks-tokens/src/lib.rs) | 21 種保留 `0`/`MAX` 且永不回繞的 `Copy` 識別、`IdAllocator`、sRGB 半透明合成與 WCAG 2.2 驗算、`auto_foreground`、**8 品牌 × 2 明暗（16 色盤、528 組對比全合格）**、5 軸樣式權杖（含 5 種表面材質）與完整 `ErrorKind`（含 `VersionUnsupported`/`ProtocolMismatch`） |
| `bricks-resolve` | [crates/bricks-resolve](../../crates/bricks-resolve/src/lib.rs) | `OverrideOp<T>`（`Inherit`/`Set`/`Reset`）、深度 ≤32 無環作用域樹、0GC 二分搜尋 `StyleQuery`、`ThemePublisher` 原子切換、零依賴 FIPS 180-4 `Sha256`、定點正規化 `Decimal`、數值 `CatalogVersion`、160 位元組標頭 `.bricks-theme` 確定性編解碼器（`ResolvedId` 與 `SnapshotId` 分離、`AllowAdditiveCatalog`/`RequireFullCatalog`）、嚴格 `.bricks.json`（含代理對與解碼重複鍵檢查）與 DTCG 2025.10 匯入器 |
| `bricks-behavior` | [crates/bricks-behavior](../../crates/bricks-behavior/src/lib.rs) | `Runtime`/`WindowSession` 雙緩衝鎖外 `IntentSink` 與 `Drop` `Abandoned` 診斷、`ActionSlot`、`FormEngine<N>`、`ComboboxEngine`、`OverlayArbiter<N>` + 12 候選定位、`ManipulationEngine`、`MotionTimeline`、平坦無遞迴 `TreeEngine<N>`、純整數格里曆 `CalendarEngine`（6×7 固定網格）、`TabsEngine`/`AccordionEngine`/`MenuEngine`/`ToastQueue`、以及行動端 `PullRefreshEngine`/`SwipeCellEngine`/`InfiniteScrollEngine` |
| `bricks-list-data` | [crates/bricks-list-data](../../crates/bricks-list-data/src/lib.rs) | 泛型 `ListStore<K, N>`、`RowIncarnation` 墓碑、五組獨立版次、Shift 範圍選取與排序清錨點、`SelectionActionTicket`、`QueryTicket` 亂序過濾、固定列高與 **Fenwick Tree O(log N) 可變列高虛擬視口 `VariableVirtualViewport<N>`**（含視口上方高度更新捲動錨點補償），以及凍結欄寬拖曳 `ColumnLayoutEngine<N>` |
| `bricks-components` | [crates/bricks-components](../../crates/bricks-components/src/lib.rs) | 44 種借用優先純 Rust 元件規格、五類宿主能力矩陣，以及完整純 Rust 無頭實作的「設定中心（MVP）」與「紀錄瀏覽器（MVU）」 |
| `bricks-adapters` | [crates/bricks-adapters](../../crates/bricks-adapters/src/lib.rs) | 密封 `HostAdapter` 介面與五類官方宿主狀態機／投影引擎：`EguiAdapter`（LIFO 作用域與毛玻璃降級）、`Gtk4Adapter`（Provider 參考計數、成對 `freeze`/`thaw`、延後錯誤回復與 `Relm4ControllerGuard`）、`IcedAdapter`（統一按鈕啟動守門點）、`GpuiAdapter`（多行防 panic 塑形路由、弱實體過濾、`UniformListGuard`）、`TauriBridge`（§8 `PageId`/`PageToken` 握手、`sequence`+SHA-256 防竄改、`Preparing → Committing → AppliedAck` 與白名單 CSS 變數清單） |
| `bricks-testkit` | [crates/bricks-testkit](../../crates/bricks-testkit/src/lib.rs) | 23 項自動化契約測試套件（[invariants.rs](../../crates/bricks-testkit/tests/invariants.rs)、[theme_format_and_fuzz.rs](../../crates/bricks-testkit/tests/theme_format_and_fuzz.rs)、[adapters_and_widgets.rs](../../crates/bricks-testkit/tests/adapters_and_widgets.rs)）＋ 2,500 次確定性對抗模糊測試 ＋ [zero_gc_proof.rs](../../crates/bricks-testkit/tests/zero_gc_proof.rs) 11 條熱路徑 0GC 證明 |

---

## 三、十三庫全元件原生 Rust 復刻對照矩陣（44 種元件家族）

| 分類 | 純 Rust 借用規格型別（`bricks-components`） | 驅動狀態機與資料核心 | 對應 Web 元件庫精華來源 |
|---|---|---|---|
| **通用按鈕** | `ButtonSpec`（6 變體 × 3 尺寸） | `resolve_button` + `ActionSlot` | AntD / Arco / Naive / shadcn |
| **文字與密碼輸入** | `TextFieldSpec` / `TextareaSpec` / `PasswordSpec` | `FormEngine<N>` + IME 保護 | Element Plus / AntD / Vuetify |
| **數值、開關與評分** | `NumberStepperSpec` / `SwitchSpec` / `CheckboxSpec` / `RadioGroupSpec` / `FilterChipSpec` / `RateSpec` | `FormEngine` + 語義角色查詢 | Element Plus / Naive / MUI / Vant |
| **選擇器與樹狀級聯** | `ComboboxSpec` / `TreeSpec` / `CascaderSpec` / `TransferSpec` | `ComboboxEngine` / `TreeEngine<N>` | AntD / Element Plus TreeV2 / Naive / Arco / TDesign / MUI |
| **日期與時間選取** | `DatePickerSpec` / `DateRangePickerSpec` / `TimePickerSpec` | `CalendarEngine`（純整數 Howard Hinnant 曆法） | AntD / Element Plus / Naive / Vuetify / MUI X / Vant / AntD Mobile |
| **檔案上傳與外部拖放** | `UploadSpec` | `ManipulationEngine`（`ExternalDrop`） | AntD / Element Plus / Arco / TDesign / Vant |
| **導覽與組織** | `TabsSpec`（底線／膠囊）/ `BreadcrumbSpec` / `PaginationSpec` / `StepperSpec` / `AccordionSpec` | `TabsEngine<N>` / `AccordionEngine<N>` | AntD / Vuetify / Element Plus / TDesign |
| **資料列表、虛擬與欄寬** | `DataListSpec`（列表／卡片雙視圖） | `ListStore<K, N>` + `VariableVirtualViewport<N>` + `ColumnLayoutEngine<N>` | AntD Table / Element Plus TableV2 / Naive / Arco / MUI DataGrid |
| **資料展示與空態** | `StatCardSpec` / `ProgressSpec` / `AvatarSpec` / `SkeletonSpec` / `TimelineSpec` / `EmptyStateSpec` / `ResultSpec` | 減少動效與語義色盤 | AntD / Vuetify / Arco / MUI / Element Plus |
| **回饋與通知** | `CalloutSpec` / `ToastSpec` | `ToastQueue<N>` + `LayerClass::Toast` | AntD / Element Plus / Arco / TDesign / shadcn |
| **五類彈層與行動選單** | `DialogSpec` / `DrawerSpec` / `PopoverSpec` / `MenuSpec` / `TooltipSpec` / `CommandPaletteSpec` / `ActionSheetSpec` | `OverlayArbiter<N>` + `solve_placement` + `MenuEngine` | MUI / Vuetify / Element Plus / AntD Mobile / Vant / shadcn |
| **直接操作與行動手勢** | `SliderSpec` / `SplitPaneSpec` / `PullRefreshSpec` / `SwipeCellSpec` | `ManipulationEngine` + `PullRefreshEngine` + `SwipeCellEngine<N>` + `InfiniteScrollEngine` | AntD Mobile / Vant / Arco / MUI |

---

## 四、11 條熱路徑 0GC 零堆積配置實證與亞微秒 P99 延遲基準

在 Apple Silicon macOS 環境以 `cargo test --release --package bricks-testkit --test zero_gc_proof -- --nocapture` 執行自訂 `#[global_allocator]` 計數配置器實測（預熱後計數所有 `alloc` / `realloc` / `dealloc`，規格目標 P99 ≤ 2 ms = 2,000,000 ns）：

| 熱路徑基準項目 | 迭代次數 | `allocs` | `deallocs` | 實測 P50 | 實測 P99 | 相對 2 ms 預算餘裕 |
|---|---:|---:|---:|---:|---:|---|
| `style_query`（作用域二分查詢＋元件樣式組裝） | 5,000 | **0** | **0** | 41 ns | **42 ns** | 快 47,600× |
| `button_and_intent_cycle`（按鈕啟動＋雙緩衝鎖外排空） | 2,000 | **0** | **0** | 41 ns | **42 ns** | 快 47,600× |
| `form_and_combobox`（表單編輯驗證票＋組合框方向導覽） | 2,000 | **0** | **0** | 41 ns | **42 ns** | 快 47,600× |
| `overlay_manipulation_motion`（彈層＋12 候選定位＋拖放＋分割器＋動效） | 2,000 | **0** | **0** | 42 ns | **84 ns** | 快 23,800× |
| `list_selection_and_virtual_range`（跨頁選取＋動作票＋5 萬列視口） | 2,000 | **0** | **0** | 83 ns | **125 ns** | 快 16,000× |
| `tree_nav_and_cascade`（樹狀三態連動核取＋鍵盤漫遊） | 2,000 | **0** | **0** | 41 ns | **42 ns** | 快 47,600× |
| `calendar_grid_and_nav`（純整數 42 格月曆網格＋區間選取＋導覽） | 2,000 | **0** | **0** | 709 ns | **792 ns** | 快 2,520× |
| `tabs_menu_toast_cycle`（分頁＋手風琴＋選單前綴搜尋＋通知佇列） | 2,000 | **0** | **0** | 41 ns | **42 ns** | 快 47,600× |
| `mobile_gestures_cycle`（阻尼下拉＋互斥滑動列＋無限捲動） | 2,000 | **0** | **0** | 41 ns | **42 ns** | 快 47,600× |
| `variable_virtual_fenwick_cols`（1,024 列 Fenwick 高度更新＋視口＋凍結欄寬） | 2,000 | **0** | **0** | 83 ns | **125 ns** | 快 16,000× |
| `host_adapter_projections`（egui／GTK4／iced／GPUI 熱路徑投影與守門） | 2,000 | **0** | **0** | 41 ns | **42 ns** | 快 47,600× |

> [!NOTE]
> 上述 0GC 證明嚴格界定於預熱後的 Bricks 核心擁有路徑，符合[生命週期、0GC 與驗收規格](Rust-UI-Bricks-生命週期-0GC與驗收規格.md#1-範圍與術語)的誠實邊界：宿主元素樹、字型塑形、GPU 繪製與 Tauri WebView IPC 仍各自獨立計量；實機像素、原生讀屏與輸入法體驗須在各目標宿主實機另行取證。

---

## 五、全域不變量、主題格式與五類宿主驗證追蹤

| 驗證面向 | 涵蓋編號與測試規模 | 實作位置 | 測試檔案 |
|---|---|---|---|
| **全域不變量** | INV-01..56（19→21 種不可回繞 ID、線性生命週期、表單 6 維票、列表墓碑、彈層 12 候選、直接操作） | `bricks-tokens`, `bricks-resolve`, `bricks-behavior`, `bricks-list-data`, `bricks-components` | [invariants.rs](../../crates/bricks-testkit/tests/invariants.rs)（10 項） |
| **主題容器、金樣本與模糊測試** | FIPS 180-4 SHA-256、TH-01/02/06/10/11/12/13/15/16/18/19/20/21/23/24/25/28、10 份金樣本、DTCG 2025.10、**2,500 次確定性對抗模糊測試** | `bricks-resolve::{sha256, decimal, snapshot, dtcg, json}` | [theme_format_and_fuzz.rs](../../crates/bricks-testkit/tests/theme_format_and_fuzz.rs)（6 項） |
| **擴展元件與五類宿主** | Tree / Calendar / Tabs / Accordion / Menu / Toast / Mobile Gestures / Fenwick 512 列暴力 Oracle 對照 / ColumnLayout / egui(E-04) / GTK4+Relm4(G-01..05) / iced(I-02) / GPUI(P-02/03/05) / Tauri(§8) | `bricks-behavior::{tree, calendar, navigation, gesture}`, `bricks-list-data::{viewport, columns}`, `bricks-adapters::*` | [adapters_and_widgets.rs](../../crates/bricks-testkit/tests/adapters_and_widgets.rs)（6 項） |
| **0GC 與 P99 延遲** | 11 條核心熱路徑，合計 25,000 次計數配置器觀測 | 全 6 核心／適配庫 | [zero_gc_proof.rs](../../crates/bricks-testkit/tests/zero_gc_proof.rs)（1 項 / 11 條基準） |

---

## 六、可執行驗證命令總表

```sh
# 1. 靜態檢查（七套件零警告、全部生產庫禁止 unsafe）
cargo clippy --workspace --all-targets -- -D warnings

# 2. 全工作區功能、金樣本、模糊與 56 條不變量測試（23/23 通過）
cargo test --workspace

# 3. Release 模式全域計數配置器 0GC 證明與 P99 延遲量測（11 條熱路徑全數 0 allocs / < 1 µs）
cargo test --release --package bricks-testkit --test zero_gc_proof -- --nocapture

# 4. 既有獨立契約研究模型零回歸驗證
cargo test --manifest-path research/combobox-contract-lab/Cargo.toml
cargo test --manifest-path research/visual-contract-lab/Cargo.toml

# 5. V4 瀏覽器介面原型（16 色盤 528 對比 + 4 頁 224 版面 + 12 區 38+ 元件互動）與交付摘要校驗
node research/interface-design/review.cjs
shasum -a 256 -c research/interface-design/交付檔案.sha256
```
