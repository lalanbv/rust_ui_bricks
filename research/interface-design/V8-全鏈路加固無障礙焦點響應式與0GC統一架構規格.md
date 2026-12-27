# Rust UI Bricks V8：全鏈路安全加固、無障礙／焦點／響應式引擎與 89 組件 0GC 統一架構規格

> **V8** 在 V7 統一架構基礎上完成**全工作區 22,000+ 行純 Rust 原始碼深度逐行稽核與零回歸加固**，補齊無障礙節點投影（AccessKit / AT-SPI / WAI-ARIA）、焦點陷阱與還原、全域快捷鍵仲裁、四種捲軸模型與響應式斷點預算、有界環狀 Undo/Redo、字體／語義圖示／動效視覺權杖，並補齊第 89 種元件 `InfiniteScrollSpec` 實現**零孤兒引擎 100% 覆蓋**。

---

## 一、V8 六層架構升級總覽（零外部依賴、`#![forbid(unsafe_code)]`）

```mermaid
flowchart TD
    T["bricks-tokens (#![no_std] · 256 階 IEC sRGB LUT · 41對/盤 1,476 WCAG · SVG/PNG 安全 · Visual Tokens)"]
    R["bricks-resolve (O(N) 嚴格 JSON ＋序列化 · 分模式 Accent · TH-05 繼承 · 兩階段發布 · 多分支 DFS 快照)"]
    B["bricks-behavior (25 組 0GC 引擎：新增 FocusManager / ShortcutRouter / ResponsivePlan / UndoRedoStack)"]
    L["bricks-list-data (ListStore 墓碑下界 INV-31 · 鍵盤導覽 · Fenwick 動態插刪列 · Table↔Column 同步)"]
    C["bricks-components (89 種零孤兒註冊表 · 0GC A11yNodeSnapshot · 12 宿主一致能力矩陣 · 參考應用修正)"]
    A["bricks-adapters (5 類官方宿主加固 + 完整 UniversalFrameTokens + project_a11y_node + EcosystemBridge)"]

    T --> R
    T --> B
    T --> L
    R --> C
    B --> C
    L --> C
    C --> A
```

### V8 四大里程碑突破
1. **`bricks-tokens` 升級為 `#![no_std]` 且 14× 加速 WCAG 運算**：
   - 以 `core::error::Error` 取代 `std::error::Error`，無外部依賴即達 `#![no_std]`。
   - 以編譯期 256 階 IEC 61966-2-1 查找表 `SRGB_TO_LINEAR_LUT` 取代 `f64::powf(2.4)`，消除跨平台 1 ULP 誤差，使 `custom_color_and_stylized_query` Release P99 由 ~6.0 µs 降至 **417 ns**（**14.4× 加速**）。
   - 新增 `Color::to_rgba_u8` / `to_rgba_f32` / `to_linear_f32` / `to_hex_buf` / `meets_contrast_over_layers`、`BricksId` ＋ `IdAllocator::next_id`，以及完整 `visual.rs`（`TextRoleSpec`、`SemanticIcon` 含 RTL 自動鏡射、`MotionSpec` 含 `reduced_motion` 收斂、`ShadowSpec`、`BorderSpec`、`FocusRingSpec`）。
   - `SemanticPalette::validate_contrast()` 擴充至 **41 組／盤**（36 色盤共 **1,476 對主對比** ＋ 216 對語義徽章對比 ＝ **1,692 組 WCAG 2.2 全數通過**）。
2. **四大缺口核心行為引擎補齊（全數 0GC、P99 42 ns）**：
   - [`FocusManager<MAX_NODES, MAX_TRAPS>`](../../crates/bricks-behavior/src/focus.rs)：模態焦點陷阱堆疊、背景惰性判定、`:focus-visible` 模態區分、正序 `tab_index` 循環與關閉後確定性焦點還原。
   - [`ShortcutRouter<MAX_BINDINGS>`](../../crates/bricks-behavior/src/shortcut.rs)：全域／作用域／彈層三層快捷鍵仲裁，自動於 IME 組字、可編輯輸入框與模態屏障下安全抑制。
   - [`solve_responsive_layout`](../../crates/bricks-behavior/src/responsive.rs)：實作《架構與驗收方案》之 6 階斷點、4 種捲軸模型（`Overlay` / `Classic` / `StableGutter` / `Hidden`）溝槽預算與窄視口單欄／底部動作表降級。
   - [`UndoRedoStack<T, CAP>`](../../crates/bricks-behavior/src/history.rs)：有界環狀 0GC 復原／重做事務堆疊，支援同 `coalesce_key` 連續編輯合併與分岔截斷。
3. **89 種零孤兒元件註冊表 ＋ 0GC 無障礙節點投影（`A11yNodeSnapshot`）**：
   - 補齊 `InfiniteScrollSpec` / `ComponentKind::InfiniteScroll`（對接 `InfiniteScrollEngine`），消除全庫最後一個孤兒狀態機。
   - 精準核對四層架構分級：**`CorePrimitive = 20`、`StatefulEngine = 41`、`CompositePattern = 14`、`DomainShowcase = 14`（合計 89）**；十大領域：**`Actions(7)`、`Forms(16)`、`Navigation(10)`、`DataDisplay(14)`、`Overlays(8)`、`Feedback(4)`、`DirectManipulation(8)`、`DateTime(3)`、`LayoutTheme(8)`、`StylizedGame(11)`**。
   - 新增 [`a11y.rs`](../../crates/bricks-components/src/a11y.rs) 與 `bricks_adapters::project_a11y_node`，所有 89 種元件皆可 0GC 產出相容 **AccessKit / GTK4 AT-SPI / Web WAI-ARIA** 之角色、位元狀態旗標、數值範圍與 `LivePoliteness`。
4. **12 宿主能力矩陣一致性與五類官方適配器協議閉環**：
   - 統一以 `CapabilityRecord::from_flags` 推導 `fallback_glass_to_flat` / `fallback_virtual_to_paged`，徹底消除 Tauri／Headless／Slint／Dioxus 在 `DataTable` 計畫上 `support` 與 `use_paged_fallback` 矛盾。
   - `UniversalFrameTokens` 補齊 `body_text`、`title_text`、`motion_standard_ms`、`forced_colors`、`high_contrast`、`direction`、`scale_percent`；`TauriBridge` 補齊 `project_universal()` 與五類官方宿主完全齊平。

---

## 二、全工作區深度稽核與漏洞／缺陷修補清單

| 套件 | 稽核發現之問題 | V8 根治修補方案 |
|---|---|---|
| `bricks-tokens` | SVG 9 條黑名單易遭 `onload =`、60+ 未列事件、`<animate>`/`<style>`/實體混淆/XXE/外部 `href` 繞過；PNG 未驗 IHDR 尺寸炸彈 | 零堆積掃描器強制驗證 `<svg` 根元素、攔截全部 `on[a-z]+\s*=`、24 類危險標籤／URI／`&#` 與外部 `href`/`src`（保留標準 `xmlns` 與 `#id`），並檢查 PNG IHDR `<= 16384` 與 `<= 64M` 像素 |
| `bricks-tokens` | `derive_custom_palette` 於極端自訂深／淺 `paper`/`surface` 下失敗；`min_ratio_across` 遇半透明略過回傳 `21.0` | 依實際表面亮度收斂中性底色、邊框、文字、次要文字與 4 組狀態色，並將 `min_ratio_across` 改為 fail-closed (`0.0`) |
| `bricks-resolve` | `json.rs` `parse_string` 每字元重掃至檔尾導致 O(N²) DoS；`\u+041` 被接受；`image` 背景預設值遭共用覆蓋 | 依 UTF-8 領位元組擷取 1..=4 位元組達嚴格 O(N)；強制 4 碼 `is_ascii_hexdigit`；區分各背景型別預設值與拒絕別名重複；新增 `lightAccent`/`darkAccent` 與 `.bricks.json` 序列化往復 |
| `bricks-resolve` | `snapshot.rs` 32-bit `align_up` 溢位 panic、`strings.reserve` 未驗證 OOM、`address_str==0` 靜默別名、資源替代鏈只走 `fallback[0]` 漏偵測多分支循環 | 全面改用 `checked_align_up`、預檢 `record_count * 4 <= rem`、拒絕 `address_str==0` 與未知 `v.kind`/`d.mode`、實作零堆積完整多分支 DFS 循環檢測 |
| `bricks-resolve` | `theme.rs` 子作用域換品牌抹除父層 `Set` 強調色（違反 TH-05）；`AppearanceInput` 未影響查詢；`publish.rs` `rollback` 誤清 `Degraded` | 追蹤繼承覆寫修補 TH-05；`forced_colors`/`high_contrast`/`reduced_motion`/`scale_percent` 貫穿所有查詢；新增兩階段 `prepare_spec`/`commit_prepared` 與 `publish_appearance` |
| `bricks-behavior` | `ComboboxEngine` 候選縮減越界 panic 與 `blur` 永久鎖組字；`TreeEngine` 延遲載入插尾破壞前序；`FormEngine` 驗證票可重放；`CommandPalette`/`ZoneLayout` Top-K 排序前截斷 | 邊界重錨與失焦解組字；前序原位插入重映射父索引＋重算父節點三態；驗證票單次消耗與 `unregister_field`；原地有序 Top-K 維護；`Runtime` 零配置回收 `Closed` 視窗槽位；`OverlayArbiter` 模態屏障與 `on_scroll`；`Manipulation`/`Sortable`/`RangeSlider`/`Calendar`/`NumberFlow`/`OTP`/`Dropzone`/`SeatMap`/`Sonner`/`Controls` 全面去溢位與狀態機閉環 |
| `bricks-list-data` | `ListStore` 墓碑滿載違反 INV-31、分離選取佔滿槽位、`compute_virtual_range` 越界反轉；`VariableVirtualViewport` 右邊界多算 0px 列 | 引入 `tombstone_floor` 單調下界、滿載自動清理分離選取、原子 `accept_query_result`、新增 `ListNavKey` 鍵盤導覽；修正 `bottom_edge - 1` 邊界與動態 `insert_row`/`remove_row`；`TableEngine` 補齊 `set_column_pin` 與 `sync_pins_to_layout` |
| `bricks-components` | `RecordsModel` 反向排序顯示與鍵脫節且 `page_size` 可越界 panic；`SettingsPresenter` `begin_save` 失敗洩漏 `save_slot` Busy | 新增排序一致 `current_page_records` 與安全 `effective_page_size`；先過表單守門再啟 `ActionSlot` 並同步 `preview_mode`/`FIELD_STATION` |
| `bricks-adapters` | `Gtk4Adapter` 滿表切換死鎖；`TauriBridge` 恢復期未等基準 Ack 即進 `Stable`、`Committing` 可被覆寫、序列竄改未降級 `Degraded`；`IcedAdapter` 跨掛載共用單一序號；`GpuiAdapter` 漏攔 Unicode 換行 | GTK4 獨占舊槽原子回收＋完整 6 規則命名空間 CSS；Tauri 嚴格遵守 §8.4/§8.5 狀態機；iced 按 `MountId` 獨立追蹤序號；GPUI 攔截 U+0085/U+2028/U+2029 並封裝 `alive` 單向終態 |

---

## 三、V8 完整量化驗證與 37 條熱路徑 0GC 實證（Release）

| 驗收閘門 | 實測結果 |
|---|---|
| `cargo clippy --workspace --all-targets -- -D warnings` | **0 警告、0 錯誤**（全庫 `#![forbid(unsafe_code)]`、零外部依賴、`bricks-tokens` `#![no_std]`） |
| `cargo test --workspace` | **43 / 43 測試群組全數通過**（含 1,476 主對比 ＋ 216 徽章對比 ＋ 89 元件零孤兒註冊表 ＋ 2,500 次模糊測試 ＋ V8 全鏈路回歸驗收） |
| 獨立契約實驗室（`combobox-contract-lab` + `visual-contract-lab`） | **24 / 24 測試全數通過（零回歸）** |
| `zero_gc_proof`（Release，全域計數配置器） | **37 / 37 核心熱路徑全數 `allocs=0, deallocs=0`**，P99 全面落在 **42 ns – 541 ns**（遠低於 2 ms 預算 3,600× 以上） |

### 新增 7 條 V8 熱路徑 Release 實測數據

| 熱路徑名稱 | 迭代次數 | 堆積配置／釋放 | P50 | P99 |
|---|---:|---|---:|---:|
| `v8_focus_manager_trap_and_tab` | 2,000 | `allocs=0, deallocs=0` | 0 ns | **42 ns** |
| `v8_shortcut_router_dispatch` | 5,000 | `allocs=0, deallocs=0` | 0 ns | **42 ns** |
| `v8_responsive_layout_and_gutter` | 5,000 | `allocs=0, deallocs=0` | 0 ns | **42 ns** |
| `v8_undo_redo_ring_coalesce` | 2,000 | `allocs=0, deallocs=0` | 0 ns | **42 ns** |
| `v8_a11y_node_projection` | 5,000 | `allocs=0, deallocs=0` | 0 ns | **42 ns** |
| `v8_focused_queries_and_color_lut` | 5,000 | `allocs=0, deallocs=0` | 0 ns | **42 ns** |
| `v8_tauri_universal_projection` | 5,000 | `allocs=0, deallocs=0` | 41 ns | **42 ns** |
| `custom_color_and_stylized_query`（LUT 加速後） | 2,000 | `allocs=0, deallocs=0` | 292 ns | **417 ns**（較 V7 加速 14.4×） |
