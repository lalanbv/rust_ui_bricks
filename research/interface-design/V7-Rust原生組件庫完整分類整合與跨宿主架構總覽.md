# Rust UI Bricks V7：88 種原生組件完整分類、整合區分與跨宿主 0GC 總架構

> 本規格記錄 **Rust UI Bricks** 作為**統一純 Rust 跨框架元件庫**之組件分類總表，並已於 [**V8 全鏈路加固與 0GC 統一架構規格**](V8-全鏈路加固無障礙焦點響應式與0GC統一架構規格.md) 補齊第 89 種元件 `InfiniteScrollSpec`（對接 `InfiniteScrollEngine`）實現 100% 零孤兒引擎覆蓋、補齊 `A11yNodeSnapshot`/`FocusManager`/`ShortcutRouter`/`ResponsivePlan`/`UndoRedoStack` 並完成 37 條熱路徑 0GC 實證。

---

## 一、六層嚴格單向依賴架構（零外部依賴、`#![forbid(unsafe_code)]`）

```mermaid
flowchart TD
    T["bricks-tokens (色盤 36 組 / 1,188 WCAG / 27 種不可回繞 ID / SemanticTone / 圖片安全)"]
    R["bricks-resolve (作用域繼承 / 原子發布 / 5 類 0GC 多表面查詢 / .bricks.json & .bricks-theme)"]
    B["bricks-behavior (20+ 0GC 線性狀態機：Runtime / Overlay / Floating / Sonner / cmdk / dnd-kit / Controls)"]
    L["bricks-list-data (ListStore 墓碑 / Fenwick 可變虛擬視口 / ColumnLayout / TanStack TableEngine)"]
    C["bricks-components (88 種借用優先規格 / 靜態 COMPONENT_REGISTRY / HostKind & EcosystemHost)"]
    A["bricks-adapters (5 類密封官方宿主 + UniversalFrameTokens + EcosystemBridge)"]
    H1["官方五宿主：egui · GTK4/Relm4 · iced · GPUI · Tauri"]
    H2["廣義 Rust UI 生態：Slint · Dioxus · Makepad · Xilem · Custom wgpu/vello"]

    T --> R
    T --> B
    T --> L
    R --> C
    B --> C
    L --> C
    C --> A
    A --> H1
    A --> H2
```

### 為什麼這套分層能同時服務所有 Rust UI 庫？
1. **渲染與行為解耦**：`bricks-behavior` 與 `bricks-list-data` 完全不依賴任何特定繪圖後端，每個狀態機皆採固定陣列或純值 `Copy` 設計，直接嵌入 `egui` 每幀狀態、`iced::Application`、`GPUI Entity`、`Relm4 Component`、`Slint/Dioxus` 控制器皆**零堆積配置（0GC）**。
2. **權杖與繪製語義統一**：`bricks-resolve` 新增 `query_surface`、`query_control`、`query_overlay`、`query_badge` 四大 0GC 查詢，再由 `bricks-adapters::UniversalFrameTokens` 一次投影成單幀完整配色與幾何（自動套用 `forced_colors` 與 `fallback_glass_to_flat`），各宿主不再重複撰寫對比或主題邏輯。
3. **能力與降級顯式化**：透過 [`COMPONENT_REGISTRY`](../../crates/bricks-components/src/registry.rs) 與 `plan_component_for_host(...)`，開發者在編譯期或啟動期即可得知任一組件在目標宿主是 `NativeFull` 還是 `DegradedSupported(FallbackStrategy)`，絕不靜默失效。

---

## 二、四層架構分級（`ComponentTier`）與十大互斥領域（`ComponentCategory`）

| 架構分級（`ComponentTier`） | V7 (88) | V8 (89) | 職責邊界與實作約定 |
|---|---:|---:|---|
| **`CorePrimitive`（核心視覺原語）** | 20 | 20 | 無複雜多步狀態，直接透過 `bricks-resolve` 查詢 `AssembledStyle`／`AssembledSurfaceStyle`／`AssembledBadgeStyle` 繪製，確保 WCAG ≥ 4.5:1 與強制色降級。 |
| **`StatefulEngine`（狀態機驅動元件）** | 40 | 41 | **100% 綁定真實 0GC Rust 狀態機**（V8 補齊第 89 項 `InfiniteScrollSpec ↔ InfiniteScrollEngine`，零孤兒），具嚴格線性生命週期、鍵盤無障礙與 RTL 鏡射。 |
| **`CompositePattern`（複合互動模式）** | 14 | 14 | 由兩個以上核心原語或引擎正交組合（例如 `DateRangePicker = Popover + CalendarEngine`、`AlertDialog = OverlayArbiter(outside_pointer=false)`）。 |
| **`DomainShowcase`（垂直領域展品）** | 14 | 14 | 遊戲戰術 HUD、二次元／漫畫分鏡與現代 Bento 差旅專屬視覺卡片，完整復用底層權杖與安全圖片邊界。 |
| **合計** | **88** | **89** | **編譯期靜態 `COMPONENT_REGISTRY: [ComponentDescriptor; 89]`，零重複、零遺漏、零孤兒。** |

---

## 三、全 88 種組件精準分類主表（10 大領域 × 零遺漏對照）

### 1. 基礎操作與動作觸發（`Actions` · 7 種）

| # | 穩定 ID | 規格型別（`catalog.rs`） | 分級 | 0GC 行為引擎 | ARIA 角色 | 降級策略 |
|---:|---|---|---|---|---|---|
| 1 | `bricks.button` | `ButtonSpec` | `StatefulEngine` | `ActionSlot` + `resolve_button` | `button` | `NativeDirect` |
| 2 | `bricks.button_group` | `ButtonGroupSpec` | `CorePrimitive` | — | `group` | `NativeDirect` |
| 3 | `bricks.copy_button` | `CopyButtonSpec` | `CompositePattern` | `ActionSlot` | `button` | `NativeDirect` |
| 4 | `bricks.link` | `LinkSpec` | `CorePrimitive` | — | `link` | `NativeDirect` |
| 5 | `bricks.segmented_control` | `SegmentedControlSpec` | `StatefulEngine` | `SegmentedEngine` | `radiogroup` | `NativeDirect` |
| 6 | `bricks.filter_chip` | `FilterChipSpec` | `CorePrimitive` | — | `button` | `NativeDirect` |
| 7 | `bricks.kbd` | `KbdSpec` | `CorePrimitive` | — | `presentation` | `NativeDirect` |

### 2. 表單與數值／憑證輸入（`Forms` · 16 種）

| # | 穩定 ID | 規格型別（`catalog.rs`） | 分級 | 0GC 行為引擎 | ARIA 角色 | 降級策略 |
|---:|---|---|---|---|---|---|
| 8 | `bricks.text_field` | `TextFieldSpec` | `StatefulEngine` | `FormEngine` | `textbox` | `NativeDirect` |
| 9 | `bricks.textarea` | `TextareaSpec` | `StatefulEngine` | `FormEngine` | `textbox` | `NativeDirect` |
| 10 | `bricks.password` | `PasswordSpec` | `CompositePattern` | `FormEngine` | `textbox` | `NativeDirect` |
| 11 | `bricks.number_stepper` | `NumberStepperSpec` | `StatefulEngine` | `FormEngine` + `snap_slider_value` | `spinbutton` | `NativeDirect` |
| 12 | `bricks.otp_input` | `OtpInputSpec` | `StatefulEngine` | `OtpEngine` | `group` | `NativeDirect` |
| 13 | `bricks.switch` | `SwitchSpec` | `CorePrimitive` | — | `switch` | `NativeDirect` |
| 14 | `bricks.checkbox` | `CheckboxSpec` | `CorePrimitive` | — | `checkbox` | `NativeDirect` |
| 15 | `bricks.radio_group` | `RadioGroupSpec` | `StatefulEngine` | `SegmentedEngine` | `radiogroup` | `NativeDirect` |
| 16 | `bricks.select` | `SelectSpec` | `CompositePattern` | `MenuEngine` + `OverlayArbiter` | `combobox` | `ModalSheetFallback` |
| 17 | `bricks.combobox` | `ComboboxSpec` | `StatefulEngine` | `ComboboxEngine` + `OverlayArbiter` | `combobox` | `ModalSheetFallback` |
| 18 | `bricks.slider` | `SliderSpec` | `StatefulEngine` | `ManipulationEngine` + `snap_slider_value` | `slider` | `KeyboardEquivalent` |
| 19 | `bricks.range_slider` | `RangeSliderSpec` | `StatefulEngine` | `RangeSliderEngine` | `slider` | `KeyboardEquivalent` |
| 20 | `bricks.rate` | `RateSpec` | `StatefulEngine` | `RateEngine` | `radiogroup` | `NativeDirect` |
| 21 | `bricks.tag_input` | `TagInputSpec` | `StatefulEngine` | `TagInputEngine` | `group` | `NativeDirect` |
| 22 | `bricks.upload` | `UploadSpec` | `CompositePattern` | `DropzoneEngine` | `button` | `NativeDirect` |
| 23 | `bricks.dropzone` | `DropzoneSpec` | `StatefulEngine` | `DropzoneEngine` + `validate_image_asset` | `button` | `NativeDirect` |

### 3. 導覽、階層與命令（`Navigation` · 10 種）

| # | 穩定 ID | 規格型別（`catalog.rs`） | 分級 | 0GC 行為引擎 | ARIA 角色 | 降級策略 |
|---:|---|---|---|---|---|---|
| 24 | `bricks.tabs` | `TabsSpec` | `StatefulEngine` | `TabsEngine` | `tablist` | `NativeDirect` |
| 25 | `bricks.breadcrumb` | `BreadcrumbSpec` | `CorePrimitive` | — | `navigation` | `NativeDirect` |
| 26 | `bricks.pagination` | `PaginationSpec` | `StatefulEngine` | `PaginationEngine` | `navigation` | `NativeDirect` |
| 27 | `bricks.stepper` | `StepperSpec` | `StatefulEngine` | `StepperEngine` | `list` | `NativeDirect` |
| 28 | `bricks.accordion` | `AccordionSpec` | `StatefulEngine` | `AccordionEngine` | `region` | `NativeDirect` |
| 29 | `bricks.menu` | `MenuSpec` | `StatefulEngine` | `MenuEngine` + `OverlayArbiter` | `menu` | `ModalSheetFallback` |
| 30 | `bricks.context_menu` | `ContextMenuSpec` | `CompositePattern` | `MenuEngine` + `compute_floating_position` | `menu` | `ModalSheetFallback` |
| 31 | `bricks.command_palette` | `CommandPaletteSpec` | `StatefulEngine` | `CommandPaletteEngine` + `OverlayArbiter` | `dialog` | `ModalSheetFallback` |
| 32 | `bricks.tree` | `TreeSpec` | `StatefulEngine` | `TreeEngine` | `tree` | `NativeDirect` |
| 33 | `bricks.cascader` | `CascaderSpec` | `CompositePattern` | `TreeEngine` + `OverlayArbiter` | `combobox` | `ModalSheetFallback` |

### 4. 資料展示與虛擬化（`DataDisplay` · 14 種）

| # | 穩定 ID | 規格型別（`catalog.rs`） | 分級 | 0GC 行為引擎 | ARIA 角色 | 降級策略 |
|---:|---|---|---|---|---|---|
| 34 | `bricks.data_list` | `DataListSpec` | `StatefulEngine` | `ListStore` + `VariableVirtualViewport` | `grid` | `PagedFallback` |
| 35 | `bricks.data_table` | `DataTableSpec` | `StatefulEngine` | `TableEngine` + `ColumnLayoutEngine` | `table` | `PagedFallback` |
| 36 | `bricks.stat_card` | `StatCardSpec` | `CorePrimitive` | — | `region` | `SurfaceDegradeFlat` |
| 37 | `bricks.number_flow` | `NumberFlowSpec` | `StatefulEngine` | `NumberFlowEngine` | `status` | `NativeDirect` |
| 38 | `bricks.price_trend_card` | `PriceTrendCardSpec` | `DomainShowcase` | — | `img` | `SurfaceDegradeFlat` |
| 39 | `bricks.progress` | `ProgressSpec` | `CorePrimitive` | — | `progressbar` | `NativeDirect` |
| 40 | `bricks.avatar` | `AvatarSpec` | `CorePrimitive` | — | `img` | `NativeDirect` |
| 41 | `bricks.badge` | `BadgeSpec` | `CorePrimitive` | — | `status` | `NativeDirect` |
| 42 | `bricks.tag` | `TagSpec` | `CorePrimitive` | — | `status` | `NativeDirect` |
| 43 | `bricks.timeline` | `TimelineSpec` | `CorePrimitive` | — | `list` | `NativeDirect` |
| 44 | `bricks.skeleton` | `SkeletonSpec` | `CorePrimitive` | — | `status` | `NativeDirect` |
| 45 | `bricks.empty_state` | `EmptyStateSpec` | `CorePrimitive` | — | `status` | `NativeDirect` |
| 46 | `bricks.weather_card` | `WeatherCardSpec` | `DomainShowcase` | — | `region` | `SurfaceDegradeFlat` |
| 47 | `bricks.currency_swap` | `CurrencySwapSpec` | `DomainShowcase` | `NumberFlowEngine` | `group` | `SurfaceDegradeFlat` |

### 5. 彈層與浮動定位（`Overlays` · 8 種）

| # | 穩定 ID | 規格型別（`catalog.rs`） | 分級 | 0GC 行為引擎 | ARIA 角色 | 降級策略 |
|---:|---|---|---|---|---|---|
| 48 | `bricks.dialog` | `DialogSpec` | `StatefulEngine` | `OverlayArbiter` | `dialog` | `ModalSheetFallback` |
| 49 | `bricks.alert_dialog` | `AlertDialogSpec` | `CompositePattern` | `OverlayArbiter` | `alertdialog` | `ModalSheetFallback` |
| 50 | `bricks.drawer` | `DrawerSpec` | `StatefulEngine` | `OverlayArbiter` | `dialog` | `ModalSheetFallback` |
| 51 | `bricks.popover` | `PopoverSpec` | `StatefulEngine` | `OverlayArbiter` + `compute_floating_position` | `dialog` | `ModalSheetFallback` |
| 52 | `bricks.tooltip` | `TooltipSpec` | `StatefulEngine` | `OverlayArbiter` + `compute_floating_position` | `tooltip` | `NativeDirect` |
| 53 | `bricks.hover_card` | `HoverCardSpec` | `CompositePattern` | `OverlayArbiter` + `compute_floating_position` | `dialog` | `NativeDirect` |
| 54 | `bricks.floating_arrow` | `FloatingArrowSpec` | `StatefulEngine` | `compute_floating_position` | `dialog` | `NativeDirect` |
| 55 | `bricks.action_sheet` | `ActionSheetSpec` | `CompositePattern` | `OverlayArbiter` | `dialog` | `ModalSheetFallback` |

### 6. 回饋與非阻斷通知（`Feedback` · 4 種）

| # | 穩定 ID | 規格型別（`catalog.rs`） | 分級 | 0GC 行為引擎 | ARIA 角色 | 降級策略 |
|---:|---|---|---|---|---|---|
| 56 | `bricks.callout` | `CalloutSpec` | `CorePrimitive` | — | `note` | `NativeDirect` |
| 57 | `bricks.toast` | `ToastSpec` | `StatefulEngine` | `ToastQueue` | `status` | `NativeDirect` |
| 58 | `bricks.sonner_stack` | `SonnerStackSpec` | `StatefulEngine` | `SonnerEngine` | `region` | `NativeDirect` |
| 59 | `bricks.result` | `ResultSpec` | `CorePrimitive` | — | `status` | `NativeDirect` |

### 7. 直接操作與空間互動（`DirectManipulation` · 8 種）

| # | 穩定 ID | 規格型別（`catalog.rs`） | 分級 | 0GC 行為引擎 | ARIA 角色 | 降級策略 |
|---:|---|---|---|---|---|---|
| 60 | `bricks.split_pane` | `SplitPaneSpec` | `StatefulEngine` | `ManipulationEngine` + `solve_split_pane` | `separator` | `KeyboardEquivalent` |
| 61 | `bricks.sortable_list` | `SortableListSpec` | `StatefulEngine` | `SortableEngine` | `list` | `KeyboardEquivalent` |
| 62 | `bricks.carousel` | `CarouselSpec` | `StatefulEngine` | `CarouselEngine` | `region` | `KeyboardEquivalent` |
| 63 | `bricks.transfer` | `TransferSpec` | `StatefulEngine` | `TransferEngine` | `group` | `NativeDirect` |
| 64 | `bricks.seat_map` | `SeatMapSpec` | `StatefulEngine` | `SeatMapEngine` | `grid` | `KeyboardEquivalent` |
| 65 | `bricks.pull_refresh` | `PullRefreshSpec` | `StatefulEngine` | `PullRefreshEngine` | `status` | `NativeDirect` |
| 66 | `bricks.swipe_cell` | `SwipeCellSpec` | `StatefulEngine` | `SwipeCellEngine` | `listitem` | `KeyboardEquivalent` |
| 89 | `bricks.infinite_scroll` | `InfiniteScrollSpec` | `StatefulEngine` | `InfiniteScrollEngine` | `feed` | `NativeDirect` |

### 8. 日期與時間選取（`DateTime` · 3 種）

| # | 穩定 ID | 規格型別（`catalog.rs`） | 分級 | 0GC 行為引擎 | ARIA 角色 | 降級策略 |
|---:|---|---|---|---|---|---|
| 67 | `bricks.date_picker` | `DatePickerSpec` | `CompositePattern` | `CalendarEngine` + `OverlayArbiter` | `grid` | `ModalSheetFallback` |
| 68 | `bricks.date_range_picker` | `DateRangePickerSpec` | `CompositePattern` | `CalendarEngine` + `OverlayArbiter` | `grid` | `ModalSheetFallback` |
| 69 | `bricks.time_picker` | `TimePickerSpec` | `StatefulEngine` | `TimePickerEngine` | `group` | `NativeDirect` |

### 9. 版面結構與主題工坊（`LayoutTheme` · 8 種）

| # | 穩定 ID | 規格型別（`catalog.rs`） | 分級 | 0GC 行為引擎 | ARIA 角色 | 降級策略 |
|---:|---|---|---|---|---|---|
| 70 | `bricks.card` | `CardSpec` | `CorePrimitive` | — | `region` | `SurfaceDegradeFlat` |
| 71 | `bricks.divider` | `DividerSpec` | `CorePrimitive` | — | `separator` | `NativeDirect` |
| 72 | `bricks.scroll_area` | `ScrollAreaSpec` | `CorePrimitive` | — | `region` | `NativeDirect` |
| 73 | `bricks.color_picker` | `ColorPickerSpec` | `CompositePattern` | `derive_custom_palette` | `group` | `NativeDirect` |
| 74 | `bricks.background_editor` | `BackgroundEditorSpec` | `CompositePattern` | `BackgroundSpec::validate` | `group` | `SurfaceDegradeFlat` |
| 75 | `bricks.image_frame` | `ImageFrameSpec` | `CompositePattern` | `validate_image_asset` | `figure` | `NativeDirect` |
| 76 | `bricks.zone_container` | `ZoneContainerSpec` | `StatefulEngine` | `ZoneLayoutEngine` | `region` | `NativeDirect` |
| 77 | `bricks.block_widget` | `BlockWidgetSpec` | `StatefulEngine` | `ZoneLayoutEngine` | `article` | `KeyboardEquivalent` |

### 10. 風格化、遊戲 HUD 與敘事表現（`StylizedGame` · 11 種）

| # | 穩定 ID | 規格型別（`catalog.rs`） | 分級 | 0GC 行為引擎 | ARIA 角色 | 降級策略 |
|---:|---|---|---|---|---|---|
| 78 | `bricks.hud_bar` | `HudBarSpec` | `DomainShowcase` | — | `progressbar` | `SurfaceDegradeFlat` |
| 79 | `bricks.minimap_radar` | `MinimapRadarSpec` | `DomainShowcase` | — | `img` | `SurfaceDegradeFlat` |
| 80 | `bricks.inventory_slot` | `InventorySlotSpec` | `DomainShowcase` | — | `button` | `SurfaceDegradeFlat` |
| 81 | `bricks.quest_tracker` | `QuestTrackerSpec` | `DomainShowcase` | — | `region` | `SurfaceDegradeFlat` |
| 82 | `bricks.dialogue_box` | `DialogueBoxSpec` | `DomainShowcase` | — | `region` | `SurfaceDegradeFlat` |
| 83 | `bricks.skill_hotbar` | `SkillHotbarSpec` | `DomainShowcase` | — | `toolbar` | `SurfaceDegradeFlat` |
| 84 | `bricks.leaderboard` | `LeaderboardSpec` | `DomainShowcase` | — | `table` | `SurfaceDegradeFlat` |
| 85 | `bricks.achievement_toast` | `AchievementToastSpec` | `DomainShowcase` | `SonnerEngine` | `status` | `SurfaceDegradeFlat` |
| 86 | `bricks.comic_panel` | `ComicPanelSpec` | `DomainShowcase` | — | `figure` | `SurfaceDegradeFlat` |
| 87 | `bricks.speech_bubble` | `SpeechBubbleSpec` | `DomainShowcase` | — | `note` | `SurfaceDegradeFlat` |
| 88 | `bricks.character_card` | `CharacterCardSpec` | `DomainShowcase` | — | `article` | `SurfaceDegradeFlat` |

---

## 四、易混淆組件精準區分與選型決策樹

| 比較組 | 精準區分與適用場景 |
|---|---|
| **`Select` vs `Combobox` vs `CommandPalette` vs `Cascader`** | 固定少量選項且不需打字 → **`Select`**；長清單、需中文輸入法組字過濾與未解草稿守門 → **`Combobox`**；跨頁全域快速指令、模糊子序列與巢狀子頁（`⌘K`） → **`CommandPalette`**；多層級地理／組織路徑 → **`Cascader`**。 |
| **`Dialog` vs `AlertDialog` vs `Drawer` vs `Popover` vs `HoverCard` vs `Tooltip` vs `ActionSheet`** | 一般表單或資訊確認 → **`Dialog`**；不可逆破壞性操作（強制停用外部點擊、必須顯式按鈕確認） → **`AlertDialog`**；大資訊量側邊詳情／篩選器 → **`Drawer`**；錨點附近可互動小面板（如欄位顯隱） → **`Popover`**；懸停預覽富文本但不搶焦點 → **`HoverCard`**；純短文字提示 → **`Tooltip`**；行動端底部動作表 → **`ActionSheet`**。 |
| **`Toast` vs `SonnerStack` vs `Callout` vs `Result`** | 輕量單筆系統提示 → **`Toast`**；需堆疊景深展開、Promise 原地轉態（Loading→Success）或滑動關閉 → **`SonnerStack`**；需持久停留於頁內之脈絡提醒 → **`Callout`**；獨立頁面級成功／失敗引導 → **`Result`**。 |
| **`DataList` vs `DataTable`** | 卡片／列表雙視圖與跨頁批次選取（墓碑與動作票） → **`DataList` (`ListStore`)**；多欄優先權排序、欄位顯隱、凍結欄寬與分頁協調 → **`DataTable` (`TableEngine` + `ColumnLayoutEngine`)**；大數據高度不一致捲動兩者皆可疊加 **`VariableVirtualViewport`**。 |
| **`Slider` vs `RangeSlider` vs `NumberStepper` vs `NumberFlow`** | 單值連續微調 → **`Slider`**；雙端上下限不交錯選取 → **`RangeSlider`**；離散精準整數加減 → **`NumberStepper`**；唯讀動態滾輪數字呈現（價格／匯率／KPI） → **`NumberFlow`**。 |
| **`SegmentedControl` vs `Tabs` vs `RadioGroup` vs `FilterChip`** | 2–4 項即時視圖／模式切換（滑動膠囊） → **`SegmentedControl`**；切換整塊內容面板（`role="tablist"`） → **`Tabs`**；表單提交用單選題 → **`RadioGroup`**；可多選開關之篩選條件 → **`FilterChip`**。 |

---

## 五、Rust 原生與多宿主統一接入指南（0GC 單幀模式）

### 5.1 五類官方宿主統一投影（`egui` / `iced` / `GPUI` / `GTK4` / `Tauri`）

```rust
use bricks_adapters::{egui::EguiAdapter, plan_component_for_host};
use bricks_components::{ComponentKind, SemanticTone};
use bricks_resolve::{ComponentVariant, StyleQuery, ThemePublisher, ThemeSpec};
use bricks_tokens::{BrandPreset, SurfaceStyle};

let spec = ThemeSpec {
    default_brand: BrandPreset::Frost,
    default_surface: SurfaceStyle::Bento,
    ..ThemeSpec::default()
};
let publisher = ThemePublisher::new(&spec)?;
let egui = EguiAdapter::<8>::new();

// 熱路徑 0GC（實測 P99 ~167 ns，allocs=0）：一次取得同輪按鈕、欄位、卡片表面、控制項、彈層與 6 色徽章
let tokens = egui.project_universal(
    publisher.current(),
    StyleQuery::button(ComponentVariant::Primary),
);
let ok_badge = tokens.badge(SemanticTone::Success); // 數學保證 WCAG >= 4.5:1
let table_plan = plan_component_for_host(
    ComponentKind::DataTable,
    egui.capabilities(),
    SurfaceStyle::Glass,
    false,
);
// table_plan.effective_surface == SurfaceStyle::Flat（自動安全降級）
// table_plan.use_paged_fallback == true（自動切為無障礙分頁視口）
```

### 5.2 服務更廣泛 Rust UI 生態（Slint / Dioxus / Makepad / Xilem / 自訂 wgpu/vello）

```rust
use bricks_adapters::EcosystemBridge;
use bricks_components::{ComponentKind, EcosystemHost};
use bricks_resolve::{ComponentVariant, StyleQuery};
use bricks_tokens::SurfaceStyle;

let bridge = EcosystemBridge::for_ecosystem(EcosystemHost::DioxusDesktop);
let frame = bridge.project(publisher.current(), None, StyleQuery::button(ComponentVariant::Soft));
let plan = bridge.plan_component(ComponentKind::Popover, SurfaceStyle::Bento, false);
```

---

## 六、V7 完整量化驗證與 30 條熱路徑 0GC 實證

- **靜態與安全閘門**：`cargo clippy --workspace --all-targets -- -D warnings` **0 警告**；全生產套件零外部依賴、`#![forbid(unsafe_code)]`、零 `unwrap`/`expect`/`panic`。
- **單元與整合測試**：`cargo test --workspace` **38/38 全數通過**（含 36 色盤 1,188 主色對比 ＋ 216 語義徽章對比 ＋ 88 元件靜態註冊表不變量 ＋ 2,500 次模糊測試）；兩套獨立研究實驗室（`combobox-contract-lab` 16/16、`visual-contract-lab` 8/8）零回歸。
- **0GC 數學計數證明（Release）**：[`zero_gc_proof.rs`](../../crates/bricks-testkit/tests/zero_gc_proof.rs) 涵蓋 **30 條核心熱路徑（78,000 次迭代）**，全數嚴格達成 **`allocs=0, deallocs=0`**，新增 7 條 V7 熱路徑（補齊控制引擎、多表面查詢、88 元件註冊表檢索、跨宿主統一投影與降級計畫）P99 全面落在 **42 ns – 167 ns**。
