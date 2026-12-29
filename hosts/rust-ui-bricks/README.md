# Rust UI Bricks（鏽磚）原生元件庫

應用只需宣告一個直接相依。視窗、中文字型、按鍵、主題、陰影、圓角和元件狀態由套件提供。應用持有資料，按自己的流程決定何時確認、儲存或連線。原生路徑採用 egui（即時模式介面）與 eframe（桌面視窗整合）0.33.3，無需瀏覽器。

## 快速命令

在應用狀態保留一份 `CommandPalette::default()`，每次繪製呼叫 `ui.commands("搜尋目的地", &mut palette, &["首頁", "元件展廳", "設定"])`。按系統命令鍵加 K 開啟，或從自己的按鈕呼叫 `palette.open()`。收到 `Some(index)` 時用原始清單索引執行動作。要設定關鍵字或停用個別項目，改傳 `Command` 切片。

上下鍵可從搜尋欄或目前結果移動，略過停用項。Tab（定位鍵）與 Shift+Tab（反向定位鍵）在搜尋、目前可執行結果和關閉之間循環。選字時會保留搜尋焦點。若目前列已被移除、換名、重排或停用，同輪的確認不會轉交給後補項目。跨回合請為不同動作提供可區分的名稱。

焦點交給命令按鈕時，元件會在同一幀撤回搜尋欄的輸入法位置。單獨按定位鍵返回搜尋欄時，會用當前字型與縮放重新計算游標位置。同批若有按鈕收到的舊組字提交，會等下一次繪製才啟用搜尋輸入，避免舊字進入查詢。整合時請讓視窗框架處理每幀的輸入法輸出，保留元件請求的重繪。

自訂模態視窗可沿用整合應用的 [`content_with_close`](src/commands.rs)，由外層負責取消、切頁與復焦。只嵌入搜尋和清單則用 `content`，自行安排周邊按鈕及焦點順序。最多 32 項時命令描述借用堆疊，長清單仍可完整搜尋。文字編輯、排序緩衝成長、輔助樹與繪製仍可能配置記憶體。

## 房價、星級評分、分段選擇與整數步進器

用 `cargo run --locked --example catalog -- --new bricks.combo.fare target/my-fare` 建立[房價和星等範本](examples/catalog_ui/samples/fare.rs)，接著執行 `cargo run --manifest-path target/my-fare/Cargo.toml`。從 `prelude` 匯入 `RangeState` 與 `RatingState`，每個欄位各配置一個掛載識別。在畫面中呼叫 `View::range_field` 或 `View::rating_field`，用 `range()` 和 `value_tenths()` 讀取結果。外部資料改版時以 `reset` 回填，舊版拖曳不會覆蓋新值。既有 `range_slider` 和 `rate` 介面仍可使用。

在套件目錄執行 `cargo run --locked --example preferences` 查看[旅程偏好](examples/preferences.rs)。用 `cargo run --locked --example catalog -- --new bricks.combo.flight target/my-flight` 建立[航程卡片](examples/catalog_ui/samples/flight.rs)，再執行 `cargo run --manifest-path target/my-flight/Cargo.toml`。若只需要一個控制項，可將鍵改成 `bricks.segmented_control`、`bricks.switch` 或 `bricks.number_stepper`。

建立一次 `SegmentState::from_labels` 和 `NumberState::from_range`，繪製時分別交給 `View::segmented_control` 和 `View::number_stepper`。改變主題或縮窄視窗不會重設已選航程和人數。

頁面導覽可使用 `View::segments`。若切換內容會重建控制項，請用 `View::segments_with_id`，傳入在該視窗內唯一且跨頁不變的 `egui::Id`。換行後，左右鍵依序選取，上下鍵在列間移動，Home（首項鍵）與 End（末項鍵）可跳到兩端。單選值仍由呼叫端保存。

## 查看實際畫面

從套件目錄執行 `cargo run --locked --features catalog --example appearance_review -- my-views flights`，會用原生繪製邏輯輸出航班的寬窄窗及深淺色畫面。省略 `flights` 可擷取全部頁面與圖鑑範例。換成 `audit` 可逐一測試 15 個寬度，將控制項邊界寫入 `index.tsv`。每次使用新目錄，擷取會另建示範設定。

## 單日與往返月曆

在套件目錄執行 `cargo run --locked --example dates`，或用 `cargo run --locked --example catalog -- --new dates target/my-dates` 建立獨立專案。[日期範例](examples/dates.rs)只在初次建立時分配 `DateState` 及 `DateRangeState`，分別交給 `View::date_picker` 和 `View::date_range_picker`。切換主題不會撤銷待選日期。用 `confirmed()` 取得可提交的值，僅選到起點時仍保留上一次確認的區間。

## 新專案

將完整開發包解壓在新專案旁邊，保留包內相對目錄。在新專案的 `Cargo.toml` 加入下面的相依。已有 `[dependencies]` 段落時，只加第二行。

```toml
[dependencies]
rust-ui-bricks = { path = "../rust-ui-bricks-0.2.0-kit" }
```

使用整個工程時，路徑指向 `rust_ui_bricks/hosts/rust-ui-bricks`。工程內的核心與桌面工作區各自管理本機套件，因此單獨複製這一層會遺失相依。精簡包已經將相關本機套件移到同一根目錄。

把以下內容放在 `src/main.rs`，執行 `cargo run` 即可開窗。第一次建置需要取得第三方套件，開發包不包含第三方下載快取。

```rust
//! 一個套件就能建立可操作的原生表單。
use rust_ui_bricks::prelude::*;

/// <summary>讓應用保留表單狀態，按鈕和通知與展廳共用同一份實作。</summary>
pub(crate) fn content() -> impl FnMut(&mut View<'_>) + 'static {
    let mut reminder = true;
    let mut guests = 3;
    let mut notices = Notices::default();
    move |page: &mut View<'_>| {
        page.centered_column(516., |page| {
            page.intro(
                "會議室",
                "空間預約",
                "設定出席人數與提醒，確認後會顯示本次選擇。",
            );
            page.card("booking", |ui| {
                ui.section(Icon::Office, "雪山廳");
                ui.stepper("出席人數", &mut guests, 1..=12);
                ui.switch("會前提醒", &mut reminder);
                if ui.button("確認人數") {
                    let state = if reminder {
                        "已開啟提醒"
                    } else {
                        "未開啟提醒"
                    };
                    notices.push(format!("已選 {guests} 人 · {state}"));
                }
            });
            page.note("切換頁面配色");
            page.themes();
        });
        page.notices(&mut notices);
    }
}

/// <summary>視窗和外觀比對共用同一份頁面，範本可單獨執行。</summary>
fn main() -> AppResult {
    run("空間預約", content())
}
```

## 即時搜尋

圖鑑使用 `View::clearable_search`（可清除的搜尋欄），沿用 `View::search_input`（即時搜尋欄）的輸入處理。每個搜尋區各自持有一份 `Composition`（組字狀態）和固定識別。候選字只顯示在欄內，程式可以用 `changed()`（正式內容變更）決定何時更新結果。按欄旁的 × 只會清除文字並回到原欄位。從其他位置清除條件或離開頁面時呼叫 `cancel()`（取消組字），阻止舊輸入法稍後送來的確認覆寫新內容。

```rust
use rust_ui_bricks::{controls::Composition, prelude::*};

/// <summary>應用只持有正式關鍵字和組字狀態，選字期間保留原結果。</summary>
fn main() -> AppResult {
    let mut query = String::new();
    let mut composition = Composition::default();
    let mut count = 3;
    run("鏽磚搜尋", move |ui| {
        let id = ui.native().make_persistent_id("search");
        let input = ui.clearable_search(id, "搜尋元件", "輸入名稱", &mut query, &mut composition);
        if input.changed() {
            count = ["按鈕", "向量圖片", "行程卡"].iter()
                .filter(|name| name.contains(query.trim())).count();
        }
        ui.note(&format!("{count} 項結果"));
    })
}
```

系統輔助工具可對可用的搜尋欄整欄改值，組字期間保留原輸入。搜尋不會自動增刪底線。圖鑑以空白分隔關鍵字，所有詞都須命中，可分別出現在元件名稱、方法或分類。固定索引只含範例資料。各圖鑑僅保留最新一組查詢、層級和分類的結果。建立索引、篩選、文字編輯、輔助節點和繪製會使用記憶體。

### 查無結果時保留搜尋範圍

用 `cargo run --locked --example catalog -- --open bricks.combo.labels` 開啟[航班篩選與標籤](examples/catalog_ui/samples/labels.rs)。先選札幌，再搜尋清邁，按「移除『只看直飛』」即可看到一班轉機航班。已選航班與偏好標籤不參與這兩個條件的計算。

1. 每次資料或條件改變，建立一份 `SearchCounts::<N>::default()`（N 組條件的計數器）。遍歷可查詢的完整資料，每筆呼叫 `record(文字是否相符, 各組是否通過)`。未啟用的組傳 `true`。回傳真值的列才要顯示。
2. `visible()` 是結果總數，`in_scope()` 是保留篩選、忽略文字的總數。沒有結果時，將同一個搜尋識別、標題、計數器和同序的條件名稱交給 `View::search_recovery`（放寬建議）。應用依回傳的 `SearchAction`（搜尋動作）取消組字並修改指定條件。
3. 如果只有分頁資料，請使用服務端提供的完整統計，或直接顯示不帶筆數的 `View::empty_state`（空狀態）。載入、錯誤和無權查看由應用分開呈現。

執行 `cargo run --locked --example catalog -- --search-previews target/search-demo` 可把五張原生畫面輸出到新目錄。若要取用完整範例，改用 `--new bricks.combo.labels target/flight-demo`。

## 區域減少動效

在「向量圖片與標誌動畫」開啟「此區減少動效」，預覽會停在靜止影格，導覽列仍保留原來的播放設定。若要逐幀查看，開啟「暫停此視窗的向量動畫以定位」再拖曳時間。這個手動暫停會影響同一視窗的其他向量圖。

```rust
use rust_ui_bricks::prelude::*;

/// <summary>限制預覽區的動效，保留其他區域的播放狀態。</summary>
fn main() -> AppResult {
    let mut preview = VectorPreview::default();
    let mut reduce = false;
    run("向量預覽", move |ui| {
        preview.show_with_motion_control(ui, &mut reduce);
    })
}
```

`show_with_motion_control`（帶開關的預覽）是整合圖鑑與外部範例共同使用的方法。若已有自己的開關，可改用 `ui.with_reduced_motion(reduce, |panel| preview.show(panel));`。

`View::with_reduced_motion`（區域動效限制）不需要設定中心。傳入 `false` 會沿用父層要求。子區域換色、暫時預覽其他主題及從該區開啟的對話框都會保留限制。自訂元件可讀取 `ui.reduced_motion()`。在 macOS 上，系統減少動作也會限制內建動效。

減少動效時，`number_flow`（動態數字）當幀顯示目標值，`skeleton`（載入骨架）停止變色，內嵌及匯入向量圖不再為該區排程播放。自行呼叫 `AnimatedNumber::text` 或指定 `paint` 的時間時，請自行套用動效偏好。區域限制不會更動儲存的主題或系統設定。

## 原生向量動畫

### 執行時載入

在元件庫目錄執行 `cargo run --locked --example runtime_svg -- examples/orbit.svg`。替換檔案後按「重新載入」。[完整範例](examples/runtime_svg.rs)只依賴 `rust-ui-bricks`，建置時可以沒有圖檔。整合展廳也可在元件圖鑑的「向量圖片與標誌動畫」拖入一份 SVG（向量圖形）或以 `--svg 圖片.svg` 開啟。

1. 從本地檔案使用 `svg::Document::open(path, 256)`，從記憶體使用 `svg::Document::from_bytes(bytes, 256)`。兩者都在呼叫時檢查內容及繪製圖層。請在載入或變更時呼叫一次，解析本身有配置和繪製成本。
2. 在視窗中以 `document.upload(ui.ctx())` 建立 `svg::Image`。保留它並逐幀呼叫 `image.show(ui, size, "圖片說明")`，或用 `paint` 提供自訂時間。不同紋理管理器需要分別上傳。
3. 換圖時先建立新文件，再用 `image.replace(ui.ctx(), document)`。裝置尺寸不足時保留原圖。關閉預覽、替換或卸載圖片會歸還原生紋理，沒有常駐的匯入圖形快取。

### 在自己的程式使用原稿

圖鑑可選八份隨包提供的向量原稿，七份有動畫，單色圖示為靜態。直接以 `BrandLogo::ALL` 列出選項，`logo.label()` 取得名稱。將 `svg::Document::preview_from_bytes(BrandLogo::BilingualDark.source())?` 上傳即可繪製深色雙語版。檔案可改用 `svg::Document::open_preview(path)?`。兩者都依寬高比選擇預覽尺寸。若要使用整套切換與播放控制，持有一份 `VectorPreview::default()`，在載入時呼叫 `preview.select_logo(ctx, BrandLogo::Light)?`，每幀呼叫 `preview.show(page)`。重選同一份原稿會沿用該視窗的紋理。橫標底色可單獨切換，不會寫入設定中心。

執行時可顯示 `text`（文字）與靜態 `tspan`（文字區段）。圖形與文字共用同一時間軸。單份文件最多 64 個文字節點與區段合計、1,024 個字元。解析時僅載入宿主選定的本機字型，合計上限 128 MiB。若字形不全，可用 `BRICKS_FONT` 指定涵蓋所需字形的本機字型檔，或將文字轉為輪廓。不同系統的字寬和字重可能不同。套件不散發系統字型。

### 建置時嵌入

執行 `cargo run --locked --example vector` 查看[原生範例](examples/vector.rs)。可把 [orbit.svg](examples/orbit.svg) 放入新專案的 `examples` 目錄，將下列程式存成 `src/main.rs`。只需上方的單一相依。檔案路徑相對於呼叫端的套件根目錄。

```rust
//! 獨立應用只需將 orbit.svg 放在專案的 examples 目錄。
use rust_ui_bricks::prelude::*;
static ORBIT: svg::Asset = include_svg!("examples/orbit.svg");

/// <summary>範例保留文字與操作，關閉動效仍有完整語義。</summary>
fn main() -> AppResult {
    run("Rust UI Bricks（鏽磚）", |page| {
        page.heading("向量動畫");
        ORBIT.show(
            page.native(),
            rust_ui_bricks::egui::vec2(96., 96.),
            "軌道示意",
        );
        let mut playing = !svg::paused(page.native().ctx());
        if page.switch("播放動畫", &mut playing) {
            svg::set_paused(page.native().ctx(), !playing);
        }
    })
}
```

`include_svg!` 在建置時解析向量檔和動畫軌道，將原始視野框、來源路徑、SHA-256（內容摘要）、時間配方和圖層嵌入應用。執行時不需要網頁檢視元件、網路或原檔。編譯器拒絕外部引用、腳本及不支援的動效。請以審核過的專案資產建置。檔案上傳不執行任意向量文字。

| 項目 | 支援範圍 |
| --- | --- |
| 圖形 | 可用 `viewBox`（視野框）或固定寬高，支援路徑、基本形狀、群組、漸層、模糊與陰影。執行時可排版文字，使用 `include_svg!` 建置時請先將文字轉為輪廓 |
| CSS（樣式動畫） | 單一類別使用無限循環的百分比關鍵幀，支援透明度、平移、等比縮放、角度旋轉和固定變換中心。各屬性獨立插值，可用線性或三次貝茲曲線 |
| SVG（向量圖）宣告動畫 | `animate` 的透明度和 `animateTransform` 的平移、固定中心旋轉或等比縮放，採線性無限循環。可給起迄值或多個值與時間點。複合動效分到父子群組，同一檔案選一種動畫語法 |
| 資源限制 | 每份原檔最多 256 KiB、4,096 個節點、16 個動效類別、每個屬性 64 個關鍵幀、32 個繪製層。嵌入與一般預覽的取樣長邊為 256 像素。含文字且寬度至少為高度兩倍的預覽採用 768 像素，掃光圖集仍以 256 像素取樣。執行時可選 1 到 2048 像素，單一圖集邊長上限為 2048 像素，每份文件最多 8,388,608 個像素。水平裁剪掃光取樣 49 個位置，其他旋轉、縮放、位移及透明度按當前時間計算 |
| 播放 | `show` 等比置中，傳入名稱供輔助技術使用，裝飾圖留空。`paint` 接受由宿主指定的時間，`sample` 可在無視窗狀態取樣。`svg::set_paused` 與 `svg::seek` 控制目前視窗。向量預覽依圖片最長軌道分段，保留所在段的絕對時間，靜態圖隱藏播放控制 |
| 系統 | macOS 在前景跟隨系統減少動作設定。無法取得偏好時預設暫停，使用者可以手動播放。手動定位仍可檢查單幀。視窗失焦、縮小、裁剪到畫面外時不為該圖排程重繪 |

`cargo test --locked --test svg -- --nocapture` 核對畫布變化、同圖紋理重用、連續換圖 1,000 次與最後卸載、長幀恢復、暫停及兩種來源各十萬幀時間取樣的配置計數。首次解碼、紋理上傳和框架繪製另有成本。


## 在整個程式或單一元件套用配色

在「設定中心」選擇品牌、明暗、材質、圓角與間距。點「程式與元件配色」中的色票可複製色碼，「複製配色程式碼」可取用當前草稿。儲存後，整合應用中「元件圖鑑」複製的完整程式會帶上這些選項，無須讀取工作區檔案。

```rust
use rust_ui_bricks::prelude::*;

/// <summary>主視窗和卡片共用設定中心提供的外觀選項。</summary>
fn main() -> AppResult {
    let palette = Palette::brand(BrandPreset::Plum, ThemeMode::Dark)
        .with_surface(SurfaceStyle::Glass, RadiusScale::Rounded, Density::Normal);
    run_styled("旅程", palette, |page| {
        page.card("fare", |ui| {
            ui.metric("¥1,924");
            ui.palette_strip();
        });
    })
}
```

已有設定中心可直接傳入 `center.palette()`。局部預覽使用 `page.styled(palette, |ui| { ui.palette_strip(); })`。透過 `page.palette().semantic()` 可取得文字、背景、選取、焦點及狀態色。應用內嵌圖鑑時可呼叫 `catalog::program_styled("bricks.switch", palette)` 取得含完整外觀的程式。

## 從同一份主題檔切換明暗和作用域

使用預設功能時，`theme`（主題）模組與 `Palette::published`（已發布色盤）均由根套件提供。下例只在載入時解析檔案，並把同一份色盤交給現有視窗。需要局部套用時可呼叫 `View::styled`。在切換外觀或正式發布時重新取得色盤即可。

```rust
use rust_ui_bricks::{prelude::*, theme::{parse_bricks_theme_json, ThemePublisher}, tokens::BricksError};

/// <summary>直接由單一套件載入主題，核對子層識別與顏色並在原生介面繪製一次。</summary>
fn main() -> Result<(), BricksError> {
    let doc = parse_bricks_theme_json(br##"{
        "format":"bricks-theme","formatVersion":1,"id":"reader","surface":"bento",
        "modes":{"light":{"parts":{"button.root.background":[
            {"set":{"color":"#173965"}},
            {"when":{"variant":"primary","states":["hover"]},"set":{"ref":"semantic.primary.hover"}}
        ]}},"dark":{}},
        "scopes":[{"id":"panel","parent":"root","modes":{
            "light":{"semantic":{"primary.hover":{"set":{"color":"#342143"}}}},"dark":{}
        }}]
    }"##)?;
    let publisher = ThemePublisher::new(&doc.spec)?;
    let panel = doc.spec.declarations.as_ref()
        .and_then(|d| d.scope_id("panel")).ok_or(BricksError::invalid("missing.panel"))?;
    let palette = Palette::published(publisher.current(), Some(panel))?;
    assert_eq!(palette.semantic().accent_hover, Color::hex(0x342143));
    let ctx = rust_ui_bricks::egui::Context::default();
    let mut preview = None;
    let frame = ctx.run(Default::default(), |ctx| {
        show_styled(ctx, palette, &mut preview, |page| {
            page.button("套用");
        });
    });
    assert!(!frame.shapes.is_empty());
    Ok(())
}
```

簡式品牌檔可繼續使用。分層檔須同時宣告 `light`（淺色）和 `dark`（深色）。本版支援 `brand.primary`（品牌主色）、主色的背景、前景、懸停與按下角色，以及按鈕背景和前景。相同位址可使用陣列指定預設值和較具體的變體、懸停規則。未知角色、狀態、重複選擇器、低對比配對和引用循環會拒絕整份候選。分層檔請使用文字格式往返，舊版二進位快照不支援此表。

字型及圖示由應用先核准並驗證解碼。將獨立的 `AssetInput`（核准內容）、索引和位元組預算交給 `AssetCatalog::verify`，再以 `parse_bricks_theme_with_assets` 載入。支援已驗證的 TTF、OTF 字型和 PNG 點陣圖。只有本次主題可達的內容能用 `snapshot.asset` 借用。宿主負責字型安裝、替代報告與實際量測。可縮放向量圖仍走上方的原生向量入口。

使用 `View::menu_decorated` 可單獨標記已選和危險命令，命令可用性由選單項目決定。`View::split_pane`（分欄）會隨已發布的閱讀方向鏡射。`View::help_in` 接受已扣除軟鍵盤和安全邊距的可見區，長提示自動換行。放不下時保留觸發項目的完整輔助說明。

## 從元件圖鑑取得可以執行的程式

在開發包根目錄執行 `cargo run --locked --example catalog`。也可以在鏽磚展廳選「元件圖鑑」。試著搜尋「輪播」、`slider` 或「日期」，選取項目後操作右側的實際控制項。窄窗的預覽位於清單下方。切換配色會保留操作狀態，「重設範例」會還原當前資料。在展廳可調整直飛、預算或票價動畫。範例工作台將行程編排、空間預約、旅程偏好、選擇日期和卡片材質放在同一列切換。

1. 從「全部」、「基礎件」、「互動件」、「組合件」、「場景件」篩選，再選操作、表單、資料或遊戲等功能分類，選取項目後按「複製程式碼」。將完整內容放進上面新專案的 `src/main.rs` 並執行 `cargo run`。每份程式只有一個直接相依，關閉 `settings` 也能建置。
2. 想加到自己的頁面，可取出 `demo()`。在視窗建立時呼叫一次，保留回傳的閉包，在頁面或卡片中逐幀呼叫。每次建立新閉包都會重設示範資料。
3. 要一次取得全部程式，可在解壓目錄執行 `cargo run --locked --example catalog -- --export ../catalog-src`。父目錄必須存在。工具只建立新目錄，重複執行時會保留已編輯的檔案。

[登記清單](examples/catalog_ui/samples/mod.rs)涵蓋 89 個原有登錄元件、7 個新增單件和 23 組搭配，共 119 份程式。例如 [flight.rs](examples/catalog_ui/samples/flight.rs) 同時展示分段控制、開關與人數步進。展廳預覽和複製使用相同來源，程式內的票價、行程、通知及附件都作本機示範。

選擇「航班偏好與報價」後，可從「拆開使用」直接取出分段控制器、開關或數字步進器。由單件按「查看組合」可返回整個範例。搜尋「海岸設計室」可取得工作區入口。`studio`、`templates`、`records` 和 `remote` 啟動參數分別開啟向量預覽、範例工作台、紀錄瀏覽器和遠端預約。單獨查看圖鑑的資料表可用 `bricks.data_table`。

新增自己的文件或設定面板時，可用 `toolbar` 排放按鈕、`accordion` 收合一組內容、`scroll_area` 控制捲動範圍、`divider` 畫分隔線。`empty_state` 會回傳使用者是否啟動建議動作。`source_code` 和 `copy_button` 將原文交給宿主，複製結果不受畫面裁切影響。已有事件迴圈可用 `show_styled` 套用工作區色盤，用 `Option<Theme>` 保留暫時配色，設為 `None` 還原。

## 導覽、浮層和自訂外觀

在圖鑑搜尋 `bricks.dialog`，點「編輯名稱」再點「挑選建議名稱」。內層可選取「湖畔散步」填入草稿。按退出鍵時只關閉最上層，焦點會回到呼叫它的按鈕。外層按「套用名稱」才會變更正式名稱。可直接複製[雙層對話框範例](examples/catalog_ui/samples/dialog.rs)。

內建對話框、確認框、抽屜、底部動作表與快速命令會把標題和模態角色掛在包含控制項的容器。輔助技術送出的點擊、焦點或編輯請求，必須命中該視口上一輪公開的最上層或其前景選單。內層已開啟時，舊的外層「關閉」不能再觸發。最後一層離開後，背景控制項恢復可操作。

使用自訂 `egui::Modal`（原生模態視窗）時，在內容閉包開頭呼叫 `rust_ui_bricks::modal_access(ui, title)`。把同一個標題交給 `ui.heading(title)`，可參考[整合應用的模態視窗](examples/bento/nav.rs)。只在實際顯示模態內容時呼叫。一般面板和非模態提示不用呼叫。自訂視窗仍由應用決定何時關閉與復焦。鏽磚會在輔助功能啟用時維護節點索引，重用走訪空間。初次建立和容量成長會配置記憶體。

若應用另有全域快捷鍵，可參考[展廳導覽](examples/bento/nav.rs)的 `command_shortcut`。自訂命令面板每幀呼叫 `CommandPalette::open_shortcut`，由元件檢查前景、連發、模態層與彈出選單。回傳真值時面板已開啟，直接呼叫 `content` 繪製即可。

取消時呼叫 `dismiss(ctx, modal.response.layer_id)`，下一輪在來源控制項繪製後呼叫 `restore_focus(ctx)`。這次機會只保留一個繪製回合。若已換頁、卸載或主動撤銷，改用 `close()` 直接捨棄來源。使用內建 `ui.commands` 時元件會自行處理。可參考[六種焦點結果](tests/reuse.rs)。

請在每個繪製回合以穩定、唯一的業務鍵呼叫彈層。當一個來源缺席完整一幀，同鍵重掛不會沿用舊彈層或等待中的復焦。由對話框切換到抽屜也要重新開啟。應用持有的草稿可繼續編輯。若新資料直接取代舊資料，中間沒有離開畫面，請將資料世代納入鍵值。

在圖鑑搜尋方法名就能找到下列組合。以相同的業務資料鍵跨幀呼叫，同一個容器內的不同控制項請給不同鍵。主題、密度和圓角沿用所在的 `View`。

| 需要的操作 | 可直接執行的範例 | 資料由誰處理 |
|---|---|---|
| 路徑、分步表單、選單 | [步驟](examples/catalog_ui/samples/route.rs)、[命令](examples/catalog_ui/samples/quick.rs) | `steps` 沿用核心的線性跳轉限制。`menu` 回傳命令鍵，子選單內容由應用按鍵另行提供 |
| 樹狀清單、逐層選擇 | [父子連動](examples/catalog_ui/samples/regions.rs)、[地區與城市](examples/catalog_ui/samples/destinations.rs) | `tree` 以鍵回報 `TreeEvent`。收到 `Load` 後由應用給 `set_expanded` 請求識別，再用 `complete_lazy_load` 或 `fail_lazy_load` 結案。`cascader` 使用已載入節點，只提交葉節點 |
| 編輯及確認 | [對話框和抽屜](examples/catalog_ui/samples/editor.rs)、[破壞性確認](examples/catalog_ui/samples/confirm.rs)、[分享動作](examples/catalog_ui/samples/sharing.rs) | 在內容閉包回傳 `Some` 時提交。`alert_dialog` 只有 `Some(true)` 代表確認，背景點擊與退出鍵不會代替決定 |
| 提示與回饋 | [預覽](examples/catalog_ui/samples/contact.rs)、[箭頭](examples/catalog_ui/samples/arrows.rs)、[結果](examples/catalog_ui/samples/receipt.rs)、[時間軸](examples/catalog_ui/samples/updates.rs)、[骨架](examples/catalog_ui/samples/loading.rs) | 預覽適合唯讀內容，互動請用 `popover`。以 `reduced_motion` 關閉骨架動畫 |
| 分割、移動與手勢 | [分欄](examples/catalog_ui/samples/split.rs)、[雙欄移轉](examples/catalog_ui/samples/transfer.rs)、[滑動列](examples/catalog_ui/samples/swipe.rs) | `split_pane` 在窄窗保留偏好。滑動列以穩定識別註冊，刪除資料時呼叫 `unregister_row` |
| 更新與分頁 | [下拉](examples/catalog_ui/samples/refresh.rs)、[載入更多](examples/catalog_ui/samples/more.rs) | 應用提供新請求識別與集合版次，僅在回傳真值時執行載入。後端回應須通過識別校驗後才能併入。範例完全在本機模擬 |
| 背景、圖片、區塊 | [雙色及紋理](examples/catalog_ui/samples/paint.rs)、[焦點及遮罩](examples/catalog_ui/samples/picture.rs)、[固定卡片](examples/catalog_ui/samples/blocks.rs) | `color_picker` 顯示色票與自動文字色的對比。`image_frame` 使用 `Cover` 和來源寬高比，紋理生命週期、模糊與混合由應用處理。固定後的排序由應用決定 |
| 遊戲與敘事 | [雷達](examples/catalog_ui/samples/radar.rs)、[資源](examples/catalog_ui/samples/pilot.rs)、[裝備](examples/catalog_ui/samples/loadout.rs)、[任務](examples/catalog_ui/samples/quest.rs)、[排名](examples/catalog_ui/samples/standings.rs)、[分支](examples/catalog_ui/samples/story.rs)、[分鏡](examples/catalog_ui/samples/comic.rs) | 雷達接收單位圓內的座標，技能列讀取冷卻遮罩，對話回報分支。數值、計時與存檔由遊戲管理 |

## 從範本建立新專案

新專案的套件名稱由範本鍵和末層目錄名稱決定。共用建置目錄時，不同範本會各自保留執行檔。同一範本若在不同位置使用相同的末層目錄名稱，請另取專案名稱或使用各自的建置目錄。

在解壓後的開發包根目錄執行以下兩行，就能開啟一個有獨立入口與相依清單的[旅程偏好表單](examples/preferences.rs)。同名目錄會被拒絕，請改用新的名稱。`--new` 只建立檔案，第二行才執行應用。

```sh
cargo run --locked --example catalog -- --new preferences ../my-app
cargo run --manifest-path ../my-app/Cargo.toml
```

新專案的 `Cargo.toml` 只引用 `rust-ui-bricks`。範本和開發包以相對路徑連結，跨磁碟時改用完整路徑。移動後若兩者的相對位置改變，請同步調整 `path`。新目錄中的 `[workspace]` 可避免意外加入外層工作區。

| 替換 `preferences` 的值 | 初始畫面 | 設定功能 |
|---|---|---|
| `bento` | 完整應用，含圖鑑、展廳、範例工作台、設定和十四項互動測試 | 開啟，另啟用 `catalog` |
| `catalog` | 內嵌圖鑑、獨立輪播預覽和原始碼 | 關閉，另啟用 `catalog` |
| `quick-start`、`bento-start`、`preferences`、`dates` | 最小表單、三欄旅程、旅程偏好、單日與區間月曆 | 關閉 |
| `board` | 可儲存版面的雙欄工作台與設定中心 | 開啟 |
| `workspace`、`settings`、`records` | 整合導覽、原生設定中心、紀錄瀏覽器 | 開啟 |
| `bricks.combobox` 等完整元件鍵 | 圖鑑複製的同一份完整原始碼 | 關閉 |

先執行 `cargo run --locked --example catalog -- --open bricks.combobox` 可直接試用指定元件。展開「元件規格」可查看完整元件鍵。全部登錄項都有範例。找不到的鍵不會建立空專案。

### 建立參考圖中的完整展廳

在開發包根目錄執行以下命令。完整展廳採用 1180 點設計寬度，預設可捲動。縮小視窗後分區重排。只需自動分欄和幾張卡片的頁面可以用 `bento-start`。

~~~sh
cargo run --locked --example catalog -- --new bento ../my-gallery
cargo test --manifest-path ../my-gallery/Cargo.toml
cargo run --manifest-path ../my-gallery/Cargo.toml
~~~

- 從 `src/bento/content.rs` 調整視窗名稱、品牌、行程及航班。`settings()` 同時處理首次載入與失敗重試，預設沿用鏽磚的設定。可改用 `SettingsCenter::at` 限定應用資料目錄。
- [行程卡](examples/catalog_ui/samples/order.rs)可直接使用 `ui.agenda_card`。依資料識別提供 `AgendaItem`，點擊後從 `OrderEvent.opened` 讀取原始識別。選擇 `AgendaIcon::Symbol(Icon::Office)` 即可使用品牌色圖示。只在提交時讀取新順序，窄欄自動收起插畫。
- [縮圖](examples/catalog_ui/samples/slides.rs)用 `ui.cover_card` 接收與輪播相同的 `Slide`，可與 `grid` 組合。自訂紋理的生命週期由應用負責。
- 在有圖形桌面的環境，加上 `-- --capture ../gallery.png` 可保存整張範例圖，目標檔案須尚未建立。擷取會使用內建資料，不讀個人設定。這項功能以預設參考圖版面為準。

### 在自己的應用內嵌圖鑑

[完整範例](examples/catalog_ui/embedded.rs)可以用 `--new catalog` 建立。既有專案在 `rust-ui-bricks` 相依宣告內加上 `features = ["catalog"]`。若不需要設定中心和紀錄頁，可另加 `default-features = false`。一般應用可省略 `catalog`，避免將所有示範與原始碼編入程式。

| 需要的內容 | 呼叫 |
|---|---|
| 單個互動範例 | `rust_ui_bricks::catalog::preview("bricks.carousel")` 回傳獨立的繪製閉包，建立一次後跨幀保留 |
| 可編譯原文 | `rust_ui_bricks::catalog::program("bricks.carousel")` 回傳完整程式，未知鍵回傳 `None` |
| 可搜尋的完整頁面 | `rust_ui_bricks::catalog::Catalog::new(true)`，每幀呼叫 `draw(page)`。返回鍵送出 `Some(Action::Back)`，展廳專用跳轉預設隱藏 |
| 定位指定元件 | `focus(id)` 只在必要時清除篩選，無效鍵不改變搜尋內容。`current()` 回傳目前可見的鍵 |

### 表單的資料與事件

| 範例 | 可重用的介面 | 應用負責的資料 |
|---|---|---|
| [同名站點](examples/catalog_ui/samples/picker.rs) | `combobox`、`select` | 為每欄保留一個 `Picker`，每個選項要有唯一識別。`confirmed()` 保留已確認鍵，`query()` 是未確認文字。送出前核對 `can_submit(&options)`。放棄草稿可呼叫 `restore()` |
| [通知與座位](examples/catalog_ui/samples/choices.rs) | `checkbox`、`radio_group` | 由個別選項計算 `Checked::Mixed`，以 `OptionTile::disabled` 停用無效項 |
| [標籤](examples/catalog_ui/samples/labels.rs) | `tag_input`、`tag`、`filter_chip` | `TagEditor::<4>` 最多保留四項。`values()` 只含已確認文字 |
| [文字](examples/catalog_ui/samples/private.rs) | `password`、`textarea` | 密碼遮罩只控制畫面可見性。應用負責保管、清除及避免記錄原文。多行上限按字元計 |
| [住宿](examples/catalog_ui/samples/fare.rs) | `range_slider`、`rate` | `range()` 取得有最小間距的上下限。評分採十分位整數，35 代表 3.5 分 |
| [時間](examples/catalog_ui/samples/clock.rs) | `time_picker` | 同一時刻可切換時制、分鐘步距和秒數顯示 |
| [選擇附件](examples/catalog_ui/samples/upload.rs) | `upload`、`documents` | 選檔回呼在按下時執行，回傳本機路徑或 `None` 取消。範例用手動輸入路徑。只檢查檔頭、類型、容量與件數，無網路傳輸 |
| [操作](examples/catalog_ui/samples/actions.rs) | `button_group`、`link`、`kbd` | 按鈕回傳索引，連結回傳啟動事件。應用決定目的地，鍵帽只顯示提示 |

## 套用展廳的三欄版面

把 [三欄旅程範本](examples/bento_start.rs) 整份複製到 `src/main.rs` 即可開始。先改 `tabs` 的標題和 `scenes` 的封面，再把三欄閉包中的出行偏好、輪播和行程報價換成自己的內容。範本沒有視窗座標、額外的圖片檔或樣式表。

| 頁面區塊 | 使用方式 | 可以調整的部分 |
|---|---|---|
| 固定導覽 | `page.top_bar(NavBar::new(brand, &tabs, current))` | 在頁面開頭呼叫。`NavItem::new(Icon::Calendar, label)` 設定項目。寬度不足時自動收進選單，`NavAction::Section(i)` 仍回傳原始索引 |
| 頁面標題 | `page.intro(eyebrow, title, description)` | 首行和說明可留空。長文字會換行。在獨立程式需要切換預設主題時可明確呼叫 `page.themes()` |
| 三欄區塊 | `page.bento("trip", content)` | 預設頁面寬 1180 點時，欄寬依序為 270、411、427 點，間距 16 點。每欄可放多張卡片 |
| 自訂比例 | `page.weighted_grid("tools", &[665, 459], 320, content)` | 數列代表各欄權重，320 為最小欄寬。剩餘項目會換行，單欄可縮到容器寬度，尾列會填滿 |
| 平均分欄 | `page.grid(3, 300., content)` | 依欄數和最小寬度折行，適合尺寸相同的卡片 |

分欄回呼都接收原始索引與該欄的 `&mut View`。請為同一頁的各個區塊使用不同且穩定的識別。頁籤可以加上 `.commands()` 與 `.account("工作室")`，由應用決定收到命令、帳戶與首頁事件後的動作。[空間預約](../consumers/dashboard/src/main.rs)示範如何切換整頁內容、保留輸入並用 `page.scroll_to_top()` 回到開頭。

### 捲動時維持穩定欄數

設定中心使用 `weighted_grid_in`（保留排版狀態的自訂比例分欄）。從同一個套件取得 `rust_ui_bricks::behavior::ResponsiveGrid`，在建立頁面時為每個容器各保存一份 `ResponsiveGrid::default()`。進入垂直捲動區前，先記下父層可用寬度。繪製時呼叫 `page.weighted_grid_in("preferences", &[1, 1], 280, parent_width, &mut grid, content)`。內容回呼的三個參數依序是原始索引、這一輪的欄數和欄介面。

例如兩欄各需 280 點，間隔 16 點。當父層寬度為 576 點，捲軸占用 15 點時會改成單欄。捲軸消失後仍呈現單欄，直到父層寬度、最小欄寬、間距或欄數上限改變。若分欄後子介面右側溢出超過 1 點，下一幀會改成單欄。單欄仍放不下時，內容需自行提供換行或捲動。設定中心以同一個欄數決定色票位置，切換排列時不會重新執行同一幀的按鍵回呼。

## 拖動卡片組成自己的工作台

用 `cargo run --locked --example catalog -- --new bricks.block_widget ../my-board` 建立可獨立執行的[雙欄工作台](examples/catalog_ui/samples/blocks.rs)。應用只引用本套件，可關閉預設功能。也可執行完整展廳並點「範例工作台」，查看[七張卡片](examples/bento/board.rs)如何沿用首頁資料。執行 `cargo run --locked --example egui_bento -- --capture-board board.png` 可以擷取初始版面。

- 在繪製回呼外呼叫 `Board::new(["規劃中", "已確認"], [(0, "旅費", 0), (1, "天氣", 1)])`。每張卡提供唯一業務鍵、標題及從零開始的初始欄號。相同標題可對應不同的鍵。
- 在畫面內呼叫 `page.board("trip", &mut board, |key, card| { ... })`，使用 `key` 查詢資料並用 `card` 組合控制項。拖動標題或點擊把手拿起，方向鍵定位，空白鍵放下，退出鍵取消。置頂後須先解除才可搬移。窄窗自動折行，拖近視窗邊緣可捲動。
- 回傳 `true` 代表本次互動已改變版面。呼叫 `layout()` 取得鍵、欄號及置頂狀態的完整陣列，應用自行決定儲存位置。`restore` 拒絕壞鍵、重複鍵或不存在的欄位，保留上次成功的版面。`reset` 還原初始排列，`undo` 和 `redo` 在最近十六份版面間移動。這些操作都不會回捲業務資料。
- `set_palette(1, Some(Theme::Midnight.palette()))` 只覆寫第二欄。搬過去的卡片沿用該欄外觀，傳入 `None` 即可恢復頁面配色。

### 讓工作台記住使用者的排列

預設已開啟 `settings` 功能。要直接取得完整的[四張卡片範本](examples/board.rs)，在開發包根目錄執行以下命令。

~~~sh
cargo run --locked --example catalog -- --new board ../my-saved-board
cargo run --manifest-path ../my-saved-board/Cargo.toml
~~~

建立 `Board` 後，呼叫一次 `let mut store = center.board_store("tickets", &mut board)?;`。首次載入以傳入版面開始，重開時套用已保存的排列，清空前一次的復原歷史。讀取時不會建立檔案。只想指定目錄時可用 `BoardStore::at(dir, "tickets", &mut board)?`。

- `store.changed(&board)` 比較已提交的版面，拿起卡片時尚未放下的預覽不計入。按儲存時才呼叫 `store.save(&board)`。只保存卡片業務鍵、所在欄、順序和置頂狀態。卡片內的旅客、費用、表單和設定草稿由應用管理。
- `store.reload(&mut board)` 重讀檔案，可用 `board.undo()` 取回讀回前的排列。另一個視窗先儲存時，寫入會回傳 `storage.conflict`。先讓使用者讀回，再由使用者決定要保留哪一版。
- 工作台名稱可用 1 到 64 個小寫英文字母、數字、短橫線或底線。展廳與雙欄範本分別使用 `board-journey.json` 和 `board-tickets.json`。不同專案可指定不同目錄。版面檔上限為 256 KiB。
- 卡片鍵的文字表示須唯一且穩定，改標題不會影響重開。列舉可透過 `BoardStore::with_keys(dir, id, &mut board, encode)` 提供轉換。變更鍵集合時可改用新的版面名稱。未知格式、缺漏或多餘卡片會回報錯誤，應用應保留舊檔供修復。

## 儲存途中退出

設定中心與工作台都先同步暫存檔，再原子替換正式檔案。重開時只讀正式版本。若程式在替換後、收到成功回覆前退出，重開就會看見新版。其他視窗仍須重新讀取，不能以舊基準覆寫新版。

每份文件在應用的私人資料夾使用自己的 `.lock` 檔案。原有空鎖檔可以沿用。取得鎖並確認基準一致後，下一次明確儲存才回收該次中斷的暫存檔。鎖檔記錄隨機檔名的識別與檔案資訊，不含表單內容。請保留鎖檔，避免多個寫入者各自取得不同的鎖。遇到 `storage.io` 時，保留草稿並檢查資料夾權限、檔案連結和鎖檔格式。

此機制處理程序退出，沒有提供斷電後的磁碟復原保證。舊版未登記的暫存檔、其他文件及紀錄匯出檔不會被批次刪除。

## 內建主頁與設定導覽

將[工作區範例](examples/workspace.rs)複製到 `src/main.rs`。`Workspace::new(SettingsCenter::open()?).run("鏽磚", draw)` 負責視窗、字型、頁首、設定、返回和還原。`draw` 只繪製主頁內容，不需要再畫 `top_bar`。自有事件迴圈可以在建立視窗時呼叫 `skin::fonts(ctx)`，之後每幀使用 `workspace.show(ctx, title, draw)`。同一個工作區物件與應用資料須保留到下次更新。

首次開啟圖鑑採用冰川淺色、圓角卡片及柔和圓角。設定頁即時預覽草稿，其他頁只讀最後成功儲存的外觀。多個視窗同時編輯時，後存者如遇版本衝突會保留草稿，重新開啟可載入先前寫入的內容。應用如需獨立資料目錄，可改用 `SettingsCenter::at(directory)?`。

## 受控站點快選

在圖鑑搜尋「站點快選」，或按 ⌘K 輸入相同名稱。輸入「北」後按兩次向下，會略過暫停服務的山城區。按確認鍵後，港區只成為草稿。按「套用站點」才會更新結果。「清空草稿」保留上一次套用的結果。

[單件範例](examples/catalog_ui/samples/combo.rs)使用 `View::combobox_editor`（受控搜尋欄），與紀錄瀏覽器的站點篩選共用外觀和鍵盤操作。控制項借用目錄和目前狀態，回傳當次編輯、焦點回應與組字狀態。應用可自行審核提議。多視窗或非同步操作應為每次掛載分配不同識別，先確認組字完畢再交付。

## 設定搜尋與遠端預約

[設定中心](src/desktop/settings.rs)支援快捷鍵 ⌘F 或 Ctrl+F（搜尋設定），搜尋詞可用空白分隔。分類可縮小範圍。若「工作區」內找不到「玻璃」，按「搜尋全部設定」即可直接編輯材質。搜尋不會提交外觀草稿，按「儲存設定」後才影響其他頁。

[遠端預約範本](examples/remote.rs)可用 `cargo run --locked --no-default-features --example remote` 獨立執行。用 `cargo run --locked --example catalog -- --new remote target/my-room` 建立只依賴本套件的專案。範例使用本機示範日曆，預約不會保存到磁碟。

每個視窗只建立一次 [`RemoteBooking`（預約頁）](src/remote.rs)。使用 `RemoteBooking::default()` 可試用[回環服務](src/remote_demo.rs)。若要接上自己的服務，實作 `BookingService`（預約服務介面）並交給 `RemoteBooking::with_service(service)`，再於每輪呼叫 `booking.show(page)`。

- `submit`（提交）和 `poll`（取回回覆）都應立即返回，等待期間回傳 `Ok(None)`。按請求編號回覆。查詢分配唯一的時段識別，供確認時比對。
- `Request.id`（請求編號）每次遞增。`Operation::Reserve.key`（同一預約的識別碼）跨重試保持不變。外部服務須把識別碼限定在獨立工作階段，核對授權、時段、容量和重複提交。示範沒有實作跨機同步或持久收據。
- `cargo run --locked --example scene_previews -- target/preview` 在全新目錄重建設定、紀錄和預約的 11 張預覽。預覽不讀取個人工作區，需要系統中文字型和本機回環連線。

## 整合紀錄瀏覽器

[工作區範例](examples/workspace.rs)預設只包含主頁及設定中心。若需要獨立紀錄應用，可在 `Workspace::new(center)` 後加上 `.with_records()?`。整合應用中可從範例工作台按「開啟紀錄瀏覽器」，或用快速命令搜尋「紀錄瀏覽器」。在篩選面板指定取件日期或進度後，若搜不到編號，會提供依全體 14 筆資料計算的放寬建議。

- 想單獨開窗可以直接用 [`run_records()`](examples/records.rs)。內建資料為 14 筆本機印件，列表、卡片、表格共用搜尋、排序、選取與翻頁狀態。取消的印件可查看明細。只有確認匯出才會在資料目錄建立檔案。
- 自有視窗安裝字型後，建立並保留 `RecordBrowser::from_settings(&center)?`。再次切入前以 `browser.sync_settings(&center)?` 同步同一目錄的正式設定。每幀呼叫 `browser.show(ctx)`，回傳 `true` 時下幀再畫自己的主頁。獨立載入也可以使用 `RecordBrowser::at(directory)?`。
- 正式設定未變更時，紀錄頁內臨時切換的深淺模式會保留到關閉視窗。設定中心按下儲存後，下一次進入會套用新外觀。應用可用 `workspace.records()` 取得已掛載的頁面，從 `query()` 與 `model()` 讀取查詢、選取及當前頁。

## 使用自己的資料列

下例只需本套件，可關閉預設功能。用資料庫主鍵等穩定值識別資料列。同一張卡片內避免重複使用同一個鍵，排序時也保留原鍵。`ListEvent::Toggle` 交回新勾選值，`ListEvent::Open` 交由應用決定顯示的內容。

```rust
use rust_ui_bricks::prelude::*;

/// <summary>使用應用自己的項目與選取狀態。停用勾選時仍可檢視詳細內容。</summary>
fn main() -> AppResult {
    let mut items = [(17, "設計提案", true, false), (23, "樣品交付", false, false)];
    let mut detail = "點選明細查看項目";
    run("今日工作", move |page| {
        page.compact_card("tasks", |ui| {
            ui.title("今日工作");
            for (id, title, available, selected) in &mut items {
                let row = ListRow::new(title, *selected)
                    .caption("設計組")
                    .status(if *available { "進行中" } else { "已結案" })
                    .selectable(*available);
                match ui.list_row(*id, row) {
                    Some(ListEvent::Toggle(value)) => { *selected = value; }
                    Some(ListEvent::Open) => { detail = *title; }
                    None => {}
                }
            }
            ui.note(detail);
        });
    })
}
```

## 欄寬、分欄與滑桿

一般應用照常呼叫 `ui.table` 或 `ui.table_rows`。表頭邊緣可拖曳，點擊邊緣後可按左右鍵微調八點。移動時只顯示指示線，放開後從 `table.take_resize()` 取走一次變更。鍵從一開始，對應原始資料欄。若要讀取所有欄位，`table.column_widths()` 使用原資料順序，隱藏欄的寬度是零。可見欄或視窗寬度改變時，自動排版會重新均分。自行指定像素的 `Sheet::table` 沿用應用傳入的寬度。

需要延後核准、保存個別欄位偏好或自訂多面板排版時，可以在同一個套件使用下列核心。請為每個視窗分開持有狀態。完成重測後傳入遞增的幾何版次。面板初值與把手寬度分開計算。

```rust
use rust_ui_bricks::{
    behavior::{PaneGroup, PaneKey, PaneSpec, RangeSliderEngine, RangeThumb,
               Separator, SeparatorKey, SplitMode},
    list::{ColumnDef, ColumnKey, ColumnLayoutEngine, ColumnPin},
    tokens::{BricksError, GeometryRevision, SizeLimits, SizeValue::Pixels},
};

/// <summary>同一份限制供表格和分欄使用。外部回覆只需要保留本次操作的票。</summary>
fn main() -> Result<(), BricksError> {
    let limits = SizeLimits { min: Pixels(50), max: None };
    let mut table = ColumnLayoutEngine::<2>::new();
    for id in [9, 27] {
        table.push_column(ColumnDef::sized(
            ColumnKey(id), 100, limits, 200, ColumnPin::None, true,
        )?)?;
    }
    let ticket = table.begin_resize(ColumnKey(9), table.resize_policy(200, 60))?;
    assert_eq!(table.preview_resize(ticket, 55)?.width_px, 140);
    assert!(table.propose_resize(ticket)?.is_some());
    assert_eq!(table.geometry_of(0).map(|c| c.width_px), Some(100));
    table.resolve_resize(ticket, true)?;
    assert_eq!(table.geometry_of(1).map(|c| c.width_px), Some(60));
    assert!(table.resolve_resize(ticket, true).is_err());

    let panes = [9, 27].map(|id| PaneSpec { key: PaneKey(id), initial_px: 100, limits });
    let bars = [Separator { key: SeparatorKey(3), thickness_px: 8 }];
    let mut group = PaneGroup::new(GeometryRevision::try_from(1)?, 208, panes, &bars, SplitMode::Lazy)?;
    group.set_collapsed(PaneKey(9), true)?;
    group.remeasure(GeometryRevision::try_from(2)?, 138, panes, &bars)?;
    group.set_collapsed(PaneKey(9), false)?;
    assert_eq!(group.width(PaneKey(9)), Some(80));

    let mut range = RangeSliderEngine::new(0, 100, 7, 0, 0, 100)?.with_marks(&[3, 9, 14])?;
    range.set_thumb(RangeThumb::Start, 7);
    assert_eq!(range.step_active(1), (9, 100));
    Ok(())
}
```

標記須為遞增且位於範圍內的靜態整數切片。相同的標記和步階只計一次。預設兩個把手不互換。使用 `RangeSwap::Allow` 可讓把手在滿足最小間距後交換。原生桌面的翻頁鍵一次移動四格，按住換檔鍵時依 `shift_step` 移動，預設一格。拖曳、點擊及輔助節點讀取同一份值。

輪播用 `take_change()` 讀取最近一次換頁原因。外部附件用 `ExternalDrop` 交付原始類型與兩組座標，離開視窗呼叫 `leave()`。原生附件區會另外核對檔頭和容量，且只在本機處理。

## 受控排序與延後發布

行程卡預設就地提交。需要服務端核准時，可在自訂把手使用同一個 `SortableEngine`（排序引擎）。指標用 `pointer_arm`（按下）和 `pointer_move`（移動）建立預覽，鍵盤用下列兩個方法。兩者放開時都用 `propose_drop`（提出移動）取回票，預覽會先還原。票上的三個值依序是來源鍵、參照鍵、是否插入其後。

```rust
use rust_ui_bricks::behavior::{CoordinateSpace, DragPoint, DropBounds, IndicatorGeometry, SortableEngine};
use rust_ui_bricks::tokens::{BricksError, Direction, GeometryRevision};

/// <summary>模擬後端確認。等待期間可以繪製原順序，重複答覆不會再移一次。</summary>
fn main() -> Result<(), BricksError> {
    let mut order = SortableEngine::<3>::default();
    order.set_items(&[97, 42, 89])?;
    order.keyboard_pickup(97)?;
    order.keyboard_step(2);
    assert_eq!(order.preview_slice(), [42, 89, 97]);
    // 依照這次排版量得的第三列位置繪製放置線。主題只提供畫筆顏色。
    let row = DropBounds {
        origin: DragPoint {
            revision: GeometryRevision::try_from(1)?,
            space: CoordinateSpace::Container,
            x: 20,
            y: 150,
        },
        width: 240,
        height: 65,
        indent: 12,
        direction: Direction::Rtl,
    };
    assert!(matches!(order.vertical_indicator(row),
        Some(IndicatorGeometry::Line { left, right })
        if left.x == 20 && right.x == 248 && left.y == 215 && right.y == 215));
    if let Some(ticket) = order.propose_drop()? {
        assert_eq!(order.vertical_indicator(row), None);
        assert_eq!(ticket.placement(), (97, 89, true));
        assert_eq!(order.preview_slice(), [97, 42, 89]);
        assert!(order.resolve_drop(&ticket, true)?);
        assert!(order.resolve_drop(&ticket, true).is_err());
    }
    assert_eq!(order.committed_slice(), [42, 89, 97]);
    Ok(())
}
```

否決時傳入 `false`，卸載時呼叫 `cancel()`。重新發布 `set_items`（替換清單）即使鍵相同也會讓舊票失效。這些操作只管理本機畫面，外部寫入與撤回由應用負責。

行程卡會自動處理放置線和焦點框。滑鼠拖動只顯示預覽底色與放置線，放下仍保留把手焦點，按空白鍵可以接著用鍵盤調整。自繪時只在裝飾圖層畫預覽，請勿再建立一組可點擊或可聚焦的控制項。

自訂樹狀清單可用 `DragFrame::convert`（座標換算）在視窗、可捲動內容和預覽之間轉換。每次重新量測時更新版次，將原點和捲動量分開提供，動畫位移只影響預覽。遇到過期或溢位座標會回傳 `None`，此時清除舊目標並重新命中。請勿將預覽的位置當成目標矩形。

對自訂指標來源，每個視窗持有一份 `ManipulationEngine`（直接操作引擎）。同一觸控鏈共用序號，下一次按下換更大的序號。以 `begin_drag` 預備，`drag_sample` 回報啟動時才安裝捕捉或視窗監聽。按返回的主軸量測候選，再用 `retarget` 更新，移出時傳入 `None`。正常放開前用最後座標再命中一次。若移動事件才發現已放開，直接交付按鍵狀態，保留最後有效命中。失焦與卸載時取消，同步移除宿主監聽。業務資料保留在應用，核心只借助槽號識別。

## 跨頁選取與延後確認

資料列以集合、鍵和列世代辨識。這個例子在同一份資料內先勾選第二頁，再回第一頁全選。第三筆停用，確認時只交付兩筆可操作的資料。呼叫端保留審查物件到對話框關閉，再依回覆交付或直接捨棄。

```rust
use rust_ui_bricks::list::{ListStore, ScopeCommand, SelectionScope};
use rust_ui_bricks::tokens::{ActionId, BricksError, CollectionId};

/// <summary>僅依賴鏽磚。操作票只核對交付目標，寫檔與外部交易由應用執行。</summary>
fn main() -> Result<(), BricksError> {
    let mut list = ListStore::<u32, 8>::new(CollectionId::try_from(1)?);
    list.publish_collection(&[(10, true), (20, true), (30, false)])?;
    list.publish_order(&[10, 30, 20])?;
    list.apply_scope(SelectionScope::CurrentPage, &[20], ScopeCommand::Select)?;
    let page = [10, 30];
    list.apply_scope(SelectionScope::CurrentPage, &page, ScopeCommand::Select)?;
    let export = ActionId::try_from(57)?;
    let review = list.prepare_selection_action(export, SelectionScope::All, &page)?;
    assert_eq!(review.report().off_page_count, 1);
    let approved = list.deliver_selection_action(review, export, &page)?;
    assert!(approved.ready_slice().iter().flatten().map(|row| row.key).eq([20, 10]));
    list.close();
    Ok(())
}
```

- 只有本頁可操作時，準備和確認均指定 `CurrentPage`（目前頁）與當時頁鍵。換序、換頁或重新發布後需重開確認。純排序時 `All`（全集合）仍保留凍結的目標次序。篩選動作用 `Filtered`（符合結果），由應用在條件變動時更新查詢。
- 完整替換來源請用 `publish_snapshot` 配合 `Continuity::Replacement`（完整取代）。舊選取保留為分離項，核對後呼叫 `reconcile_selection`（接納新世代），也可用 `prune_detached_selections`（移除分離項）。選取已滿會拒絕整批操作。
- 非同步查詢用 `try_begin_query` 取得列表簽發的票，結果原樣帶回。請勿自行組裝票據。取消、失敗與成功零列可透過 `query_state` 分別讀取。游標鏈由呼叫端持有，長度或歷史超限時可重新請求根頁。
- 容量參數是列表可同時保有的列數，與每頁顯示數分開設定。小型資料可直接使用內聯陣列。較大資料請讓供應者維持分頁或索引，避免把完整資料放在執行緒堆疊。

## 單獨使用材質與配色

[材質圖鑑](examples/surfaces.rs)供比較十二種背景、輪廓和陰影。下面的呼叫可放在 `run` 的主頁閉包內。這些樣式不需要開啟 `settings` 功能。

```rust
let style = Palette::brand(BrandPreset::Plum, ThemeMode::Dark)
    .with_surface(SurfaceStyle::Glass, RadiusScale::Soft, Density::Compact);
page.styled(style, |area| {
    area.card("details", |ui| {
        ui.title("行程摘要");
        ui.metric("6 天 5 晚");
    });
});
```

`styled` 的作用範圍只到閉包結束。一般卡片會調整內距與分欄，三階欄距分別是 12、16、20 點。固定座標展廳保留參考欄寬並調整卡片縱向間距。核心圓角規則會讓像素材質維持直角、漫畫保留 4 點圓角、圓角卡片至少保留 16 點。自行填寫 `Palette` 結構時需提供 `cards` 和 `glass` 欄位，亦可使用 `..Theme::Frost.palette()` 保留其餘預設值。

## 可調式液態玻璃

在套件目錄執行 `cargo run --locked --example catalog -- --open bricks.glass`，可試用[液態玻璃面板](examples/catalog_ui/samples/glass.rs)。選擇預設、拖動滑桿或用左右鍵微調，再按「複製玻璃設定」取得目前色盤與數值。圖鑑的修改只影響示範。要讓工作區沿用，請到「設定中心 → 表面材質 → 玻璃」調整，按「儲存設定」後再返回。

| 預設 | 不透明度 | 背景模糊 | 邊緣折射 | 品牌染色 | 高光強度 | 建議用途 |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| 清透 `CLEAR` | 20 | 10 | 84 | 4 | 90 | 背景對比穩定的圖片與短操作列 |
| 標準 `REGULAR` | 52 | 44 | 64 | 12 | 78 | 一般卡片與工具列，預設使用此款 |
| 霧面 `FROSTED` | 76 | 88 | 32 | 20 | 56 | 文字較多或背景較複雜的面板 |

五項強度都是 0 到 100。不透明度控制底色遮蓋量，品牌染色控制底色中的品牌色比例，底色完全透明時看不到染色。模糊依圖片短邊換算取樣半徑。折射只彎曲輪廓附近的背景，文字和控制項的位置保持不變。下例可以關閉套件預設功能獨立執行。

```rust
use rust_ui_bricks::prelude::*;

/// <summary>借用同一份設定預覽與編輯，提醒開關的資料由應用持有。</summary>
fn main() -> AppResult {
    let mut glass = GlassStyle { blur: 60, ..GlassStyle::REGULAR };
    let mut reminder = true;
    run("行程提醒", move |ui| {
        ui.glass_panel("trip", glass, None, |panel| {
            panel.section(Icon::Calendar, "松山 → 羽田");
            panel.switch("出發前提醒", &mut reminder);
        });
        ui.glass_editor(&mut glass);
    })
}
```

- **指定底圖**　以 `Some(image.clone())` 取代 `None`，其中 `image` 是跨幀共用的 `std::sync::Arc<rust_ui_bricks::egui::ColorImage>`。圖片依比例置中裁切，每邊上限為 4096 像素與裝置紋理上限的較小者。缺圖、尺寸或像素數不符時改用內建色帶。需要換圖時傳入新的共享圖片。離開畫面後會回收快取。
- **整頁套用**　把 `Theme::Frost.palette().with_glass(glass)` 傳給 `run_styled` 或 `show_styled`，既有的 `card` 和 `Sheet::card` 會共用固定背景。自行整合繪製時可用 `Palette::central_panel`。單獨在無取樣來源的區域使用 `styled`，僅繪製底色、陰影和反光。
- **可讀性**　強光或繁雜圖片上可提高不透明度，或開啟「減少透明度」保留原有參數並改用實色。系統減少動效時高光不跟隨指標。macOS 的降低透明度、提高對比，以及主題發布的強制色或高對比設定會優先使用實色，可用 `Palette::uses_opaque_glass()` 查詢。
- **相容性**　舊版設定檔未提供 `glass` 時使用標準款。若在程式內直接列出 `WorkspaceSettings` 所有欄位，請補上 `glass: GlassStyle::default()`。切換到其他材質時仍保留自訂玻璃數值。

設計參考 [Apple 的 Liquid Glass（液態玻璃）設計說明](https://developer.apple.com/videos/play/wwdc2025/219/)。這套 [egui（即時模式介面）實作](src/glass.rs)以應用底圖計算柔焦和邊緣折射，不呼叫蘋果系統玻璃材質，也不擷取其他控制項、視窗或桌面。

## 使用原生設定中心

將以下程式放進 `src/main.rs`，沿用預設功能即可開啟原生設定視窗。回傳型別同時涵蓋設定檔與視窗啟動錯誤。

```rust
//! 原生設定中心。獨立應用和展廳由同一個套件提供畫面。
use rust_ui_bricks::prelude::*;

/// <summary>使用套件內建的設定檔、輸入與命令處理。</summary>
fn main() -> Result<(), Box<dyn std::error::Error>> {
    run_settings()
}
```

[獨立設定視窗](examples/settings.rs)只需從本套件呼叫 `run_settings()`。展廳、工作區和獨立視窗共用同一份畫面、欄位識別與儲存流程。桌面寬度足夠時左右分欄，窄窗改成單欄並保留頂部操作。色票對應 18 套品牌，材質有 12 種，預覽會反映草稿的材質、圓角和間距。

- 按 ⌘K 或 Ctrl+K（控制鍵加 K）開啟命令。搜尋站名或地區後，方向鍵移動，確認鍵選取。暫停服務的站點不能提交。
- 按「儲存設定」或 ⌘S 後才會寫入。預設位置為 `~/.rust-ui-bricks/settings.json`。設定 `BRICKS_DATA_DIR` 可更換目錄。既有版本的名稱、站點、模式、品牌、材質、圓角和間距沿用原格式。無法讀取時會回報錯誤。
- 嵌入現有原生應用時，建立視窗後呼叫一次 `rust_ui_bricks::skin::fonts(ctx)`。保留 `SettingsCenter::at(directory)?` 的回傳值，進入此頁的每一幀呼叫 `center.show(ctx)`。它會佔用當前主面板，按左上角返回時回傳 `true`。下一幀再繪製原頁，避免同一幀建立兩個主面板。
- `center.draft()` 供即時預覽，`center.saved()` 是最後成功儲存的內容。`page.styled(center.palette(), content)` 可將已存的配色、材質與版面套到其他區域。展廳返回後沿用已存色盤和名稱，保留未儲存的草稿至當次視窗關閉。
- 只要組裝自己的設定畫面，可直接使用 `section`、`input_response`、`toolbar_button` 和 `option_grid`。用 `OptionTile::new(key, label, selected)` 指定穩定的業務鍵，再加上 `.swatch(color)` 或 `.disabled(true)`。選項會依文字寬度換行，點擊後回傳原始索引。無須設定頁與檔案操作時，可在套件相依指定 `default-features = false`。這些組裝元件仍可使用。

## 重用旅程資訊卡

四張卡片均可放在任意欄位。展廳與旅程範本沿用同一份繪製和輸入處理。換算和選單用 `MountId::from_raw(1)` 等非零、非保留的穩定識別。同頁不同實例應使用不同識別。

| 卡片 | 呼叫 | 資料與結果 |
|---|---|---|
| 天氣預報 | `ui.weather_card(&report, current, &icons)` | `WeatherCardSpec` 提供地區、溫度和每日預報。點擊回傳日期索引，缺少圖示時保留文字 |
| 金額換算 | `ui.currency_swap(&mut quote)` | `CurrencySwapSpec` 保存兩組名稱與金額。點擊或按空白鍵會更新 `swapped`，保留原始值 |
| 票價趨勢 | `ui.price_trend_card(&mut trend)` | `PriceTrendCardSpec` 提供數列與焦點索引。滑鼠或方向鍵選點，應用依回傳索引更新價格與明細 |
| 操作選單 | `ui.context_menu_card(&menu, &icons)` | `ContextMenuSpec` 提供標籤、語義色和目前項目。只回傳意圖，應用自行處理收藏或確認 |

旅程範本以固定示範比例 `ExchangeRate::new(1, 20)` 換算兩個整數金額。若左側單位是分，右側是元，100 分對應 20 元時應用 `ExchangeRate::new(100, 20)`。`convert` 在半個最小單位時往遠離零的方向取整，超出範圍回傳 `None`。`AmountText::new(50001, 2)` 會顯示 `500.01`。只有改從另一側輸入時才用 `inverse()`，互換顯示位置不需重算。

## 直接開啟範例

在精簡包根目錄依需要選一條命令。使用原工程時，可改用右欄的腳本。

| 想查看的內容 | 解壓後 | 工程根目錄 |
|---|---|---|
| [最小表單](examples/quick_start.rs) | `cargo run --locked --example quick_start` | `hosts/run.zsh quick-start` |
| [可儲存的雙欄工作台](examples/board.rs) | `cargo run --locked --example board` | `hosts/run.zsh board` |
| [工作區與設定](examples/workspace.rs) | `cargo run --locked --example workspace` | `hosts/run.zsh workspace` |
| [原生紀錄瀏覽器](examples/records.rs) | `cargo run --locked --example records` | `hosts/run.zsh egui records` |
| [元件圖鑑](examples/catalog.rs) | `cargo run --locked --example catalog` | `hosts/run.zsh catalog` |
| 圖鑑搜尋、複製與寬度檢查 | `cargo run --locked --example catalog -- --check` | `hosts/run.zsh catalog --check` |
| [材質圖鑑](examples/surfaces.rs) | `cargo run --locked --example surfaces` | `hosts/run.zsh surfaces` |
| [原生設定中心](examples/settings.rs) | `cargo run --locked --example settings` | `hosts/run.zsh settings` |
| [三欄旅程範本](examples/bento_start.rs) | `cargo run --locked --example bento_start` | `hosts/run.zsh bento-start` |
| [鏽磚展廳](examples/egui_bento.rs) | `cargo run --locked --example egui_bento` | `hosts/run.zsh bento` |
| 獨立空間預約 | `cargo run --locked --manifest-path dashboard/Cargo.toml` | `hosts/run.zsh dashboard` |
| 三種寬度與操作檢查 | `cargo run --locked --manifest-path dashboard/Cargo.toml -- --check` | `hosts/run.zsh dashboard --check` |
| 元件及展廳測試 | `cargo test --locked -- --test-threads=1` | `cargo test --manifest-path hosts/Cargo.toml --locked -p rust-ui-bricks -- --test-threads=1` |

## 直接重用展廳的互動

展廳用 `Sheet`（手動排版）對齊設計稿。一般應用用 `View`（自動排版）就能組合相同控制項，連按鍵、焦點、主題和互動狀態都由元件處理。[獨立預約範例](../consumers/dashboard/src/main.rs)示範如何把同一份資料連到多個控制項。

| 要做的事 | 每幀呼叫 | 應用保留的資料與回傳值 |
|---|---|---|
| 快速搜尋 | `ui.commands(hint, &mut palette, &items)` | `CommandPalette::default()`。用字串或 `Command` 指定標題、關鍵字與停用狀態。點擊或按 ⌘K、Ctrl+K 開啟，確認後回傳原始清單索引 |
| 清單調序 | `ui.sortable(&mut order, labels)` | `SortableEngine::<N>::default()`。資料換批時才呼叫 `set_items` 傳入唯一識別。`opened` 是點擊的識別，`changed` 為真時讀 `committed_slice()` 保存新順序 |
| 檔案拖放 | `ui.documents(hint, &mut files)` | `Documents::<4>::default()`。從 `entries()` 讀取來源。`clicked` 可接應用的檔案選擇器，用 `add_path` 加入結果。`accepted`、`rejected`、`last_error` 和 `removed` 分開回報 |
| 數字過渡 | `ui.number_flow(&mut number, total, "¥", "")` | `AnimatedNumber::new(192450, 2)` 表示 1,924.50。更新目標時可中途轉向。`reduced_motion = true` 可立即到位。計價使用原始目標，不讀動畫中間值 |
| 錨點說明 | `ui.help("說明", tip, Placement::TopCenter)` | 懸停或聚焦展開，按退出鍵收起。回傳實際方位與箭頭位置。自訂繪製可搭配 `tooltip_plan` 與 `Sheet::tooltip` |

下面是一份可以直接放進 `src/main.rs` 的小型工作區。把手支援拖動，也可以按空白鍵選起、上下鍵移動、空白鍵放下，或按退出鍵還原。

```rust
use rust_ui_bricks::prelude::*;

/// <summary>資料與命令由應用決定，繪製與輸入沿用展廳的原生元件。</summary>
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut commands = CommandPalette::default();
    let mut files = Documents::<3>::default();
    let mut count = AnimatedNumber::new(0, 0);
    let mut order = SortableEngine::<2>::default();
    order.set_items(&[1, 2]).map_err(|_| "工作項識別重複")?;
    let tasks = [("確認需求", "設計"), ("核對報價", "採購")];
    let mut notices = Notices::default();
    run("專案工作區", move |page| {
        let bar = NavBar::new("專案工作區", &[], 0).commands();
        match page.top_bar(bar) {
            Some(NavAction::Commands) => { commands.open(); }
            Some(NavAction::Home) => { page.scroll_to_top(); }
            _ => {}
        }
        page.intro("需求與採購", "工作安排", "拖動把手調整順序，或開啟命令搜尋工作項目。");
        if let Some(i) = page.commands("搜尋工作項目", &mut commands, &["確認需求", "核對報價"]) {
            notices.push(tasks[i].1);
        }
        page.weighted_grid("work", &[665, 459], 320, |i, col| {
            if i == 0 {
                col.card("tasks", |ui| {
                    ui.title("工作順序");
                    let event = ui.sortable(&mut order, |id| tasks[id as usize - 1]);
                    if event.changed {
                        notices.push("順序已更新");
                    }
                    if let Some(id) = event.opened {
                        notices.push(tasks[id as usize - 1].1);
                    }
                });
            } else {
                col.card("files", |ui| {
                    ui.title("參考資料");
                    let event = ui.documents("拖入 PDF 或 PNG，或點擊加入範例", &mut files);
                    if event.clicked && files.sample_pdf("設計稿.pdf", 8192).is_err() {
                        notices.push("請先移除一份資料");
                    }
                    if let Some(reason) = event.last_error {
                        notices.push(reason.to_string());
                    }
                    ui.number_flow(&mut count, files.len() as i64, "", " 份");
                    ui.help("附件說明", "檔案只在本機使用", Placement::TopCenter);
                });
            }
        });
        page.notices(&mut notices);
    })?;
    Ok(())
}
```

預設單檔上限 10 MiB。`DocumentSource::Sample` 只有展示資料，`Path` 保存當時的來源路徑，`Bytes` 保存共用的原始內容。路徑日後可能指向其他內容，開啟前請重新驗證。畫面顯示名稱不應直接用作儲存路徑。

## 從一張卡片組成一頁

- `page.grid(3, 300., |i, col| { … })` 依可用寬度排成一到三欄。`col.card("booking", |ui| { … })` 用穩定的鍵區分輸入和焦點。清單重排時請使用資料識別值。
- `ui.title`、`label`、`note`、`metric`、`badge`、`progress` 共用字級、留白和色彩。`page.themes()` 提供冰川清透、北歐原木、深空冰川、紫韻通透四種選擇。要改品牌色，可複製 `page.palette()`，改動 `blue` 與 `on`，再以 `page.styled(palette, |ui| { … })` 套用至一個區域。
- `input`、`segments`、`switch`、`stepper`、`slider` 接收應用的可變資料。`button` 在觸發時回傳真值。`slider` 的上下界差值必須整除步距。
- `carousel` 接收封面、標題、副標題和選取索引。`Cover::Snow` 等六種風景由 Rust 繪製。自訂封面請用 `Cover::Texture(handle.id())`，應用保留同一視窗的紋理控制代碼。可把輪播和分段選擇綁定同一個索引。
- `calendar`、`code`、`seats` 分別使用 `CalendarEngine`、`OtpEngine`、`SeatMapEngine`。日期可用單日或區間模式。座位名稱由應用提供。`trend` 接收整數序列，按下時傳回資料索引。
- `table_rows` 提供可排序表格，資料超過一頁才顯示分頁。只需要換頁時可用 `pagination`。
- `table` 內建搜尋、欄位顯隱、排序、分頁和橫向捲動。按住 Shift（多選鍵）可建立多欄優先順序。小型資料表用 `Table::new(4)` 每頁四筆。大資料可直接使用 `rust_ui_bricks::list` 的列表與視窗計算。
- `Notices::default()` 建立三則堆疊通知，`push` 加入文字，`pending` 與 `finish` 用相同識別更新等待結果。每幀最後呼叫 `page.notices`。指向堆疊時展開並暫停倒數。
- 已有原生視窗時，建立上下文後呼叫一次 `skin::fonts`，每幀呼叫 `show` 或在現有面板使用 `View::new`。`native` 提供目前的原生區域。需要與設計稿對齊時可使用 `skin::Sheet`。此入口與自動排版元件共用繪製和操作邏輯。

以下資料可以來自任何業務。將 `table` 與 `rows` 建立在繪製閉包之外，每幀只需呼叫最後一行。

```rust
let mut table = Table::new(4);
let rows = [
    [Cell::text("雪山廳"), Cell::number(120, "¥120")],
    [Cell::text("海岸廳"), Cell::number(90, "¥90")],
];
page.table(&["會議室", "每小時"], &rows, &mut table);
```

## 本機驗證範圍

已使用支援 2024 版次的 Rust 1.100.1，在 Apple 晶片的 macOS 上開窗。預設從系統載入中文字型，亦可透過 `BRICKS_FONT` 指定本機字型路徑。其他系統的字型、輸入法與讀屏仍需實測。套件沒有附帶系統字型，並未發布到套件登錄站。

展廳中的航班資料、票價、驗證碼、預約和通知都在本機示範。拖入憑證只檢查類型、檔頭和大小，不上傳、解析文件內容或掃描病毒。展廳保留航班資料、行程圖示與導覽動作。調序、附件、命令搜尋、數字過渡和提示定位由元件庫提供。核心的配置量測僅涵蓋指定路徑，文字、繪圖和表格等呈現層仍會配置記憶體。

## 彈層與焦點交接

一般內容可直接使用 `View::dialog`（對話框）、`drawer`（抽屜）、`popover`（浮窗）、`help`（提示）或 `menu`（選單）。自行管理原生容器時，從同一個套件取得 `overlays::OverlayStack`（視窗的彈層堆疊）。每扇視窗建立一份，保留到原生清理完成。容量要包含定位中與退場中的世代。

下例手動開啟一個含數值零的浮窗。開啟事件冒泡到文件時不會誤關，下一次外點須由應用確認。真實宿主在量測完成、可互動、原生物件已銷毀時，分別執行對應步驟。

```rust
use rust_ui_bricks::{
    behavior::{DismissPolicy, FocusScope, LayerClass, Modality, OpenOverlayRequest,
               OverlayKind, ScrollPolicy},
    overlay_style::OverlayRecipes,
    overlays::{Content, DismissOutcome, FocusChoices, Hit, Origin, OverlayStack,
               ReleaseRoute, Restore},
    tokens::{BricksError, GeometryRevision, InputId, MountId, OverlayId, ScopeId},
};

/// <summary>保留觸發與呈現容器的不同身分。交付後如使用者已移到別處，不奪回焦點。</summary>
fn main() -> Result<(), BricksError> {
    let mut recipes = OverlayRecipes::default();
    recipes.apply(OverlayKind::Popover, &[("padding", 12), ("focus-ring", 1)])
        .map_err(|_| BricksError::invalid("example.style"))?;
    // 一組外觀中任何欄位不合規，整組都保持原狀。
    assert!(recipes.apply(OverlayKind::Popover, &[("padding", 8), ("focus-ring", 2)]).is_err());
    let mut layers = OverlayStack::<u64, 4>::new()?;
    let source = MountId::try_from(10)?;
    let container = MountId::try_from(20)?;
    let revision = GeometryRevision::try_from(1)?;
    let opening = InputId::try_from(1)?;
    let request = OpenOverlayRequest {
        overlay_id: OverlayId::try_from(7)?,
        kind: OverlayKind::Popover,
        source_scope: Some(ScopeId::try_from(2)?),
        trigger_mount: Some(source),
        modality: Modality::NonModal,
        focus_scope: FocusScope::RestoreOnly,
        dismiss: DismissPolicy { escape: true, outside_pointer: true, interceptable: true },
        scroll: ScrollPolicy::Reposition,
        layer: LayerClass::Popover,
        opening_input: Some(opening),
        geometry_revision: revision,
    };
    let t = layers.prepare_overlay(request, Origin::native(source, container), Content::Number(0))?;
    assert!(layers.positioned(t, revision) && layers.activate(t));
    assert_eq!(layers.outside(t, Hit::Outside, opening, revision, 1)?, DismissOutcome::Ignored);
    let close = layers.outside(t, Hit::Outside, InputId::try_from(2)?, revision, 2)?;
    let DismissOutcome::Pending(check) = close else {
        return Err(BricksError::stale("example.not_pending"));
    };
    assert!(layers.resolve(check, true) && !layers.resolve(check, true));
    assert_eq!(layers.take_intent(t).map(|action| action.value), Some(2));
    assert!(layers.handoff(t));
    assert_eq!(layers.restore_focus(t, false, true, FocusChoices::default()), Restore::Moved);
    assert!(layers.released(t, ReleaseRoute::Exit));
    assert_eq!(layers.occupied(), 0);
    Ok(())
}
```

- 以 `Origin::parent`（邏輯父層）保留巢狀關係。容器依明確指定、父層、來源作用域、視窗的順序決定。鍵盤可觸發且內容沒有必要互動時才選用純提示。外點傳入同一視窗遞增的輸入號，保留原命中與幾何版次。
- 以 `activate_locked`（取得背景鎖）保存實體掛載、原位置、捲軸寬度和樣式識別。同一範圍的所有持有者都用此入口。交接後立即以 `take_background`（取回首次快照）核對目前掛載。須由宿主實際還原。內部捲動與視口變動分開送交，每幀只取最新重排。
- 資源登記與解除各一次。以 `retiring`（待清理世代）找出需處理的舊票。強制卸載不重送已取走的意圖。視窗關閉後不嘗試復焦。取消按鈕改回報 `DismissReason::Cancel`（取消），編碼為 8。新回傳的 `DismissReason::Back`（返回）和 `ScrollThreshold`（超過捲動門檻）保留既有原因的代碼，逐一列舉原因的舊程式要補上這三個分支。
- 既有同步仲裁器的無世代回覆只適用於首次攔截。需要重試時保存並交回當次的 `DismissGeneration`（判斷世代），或如上例使用完整票據。

## 資料列表與穩定排序

同一份資料在列表和表格中共用業務鍵。下例將核取、邏輯焦點與表格索引分開，排序只移動索引，數字不受顯示單位影響。缺值在兩個方向都排最後。相同值按鍵遞增。

```rust
use rust_ui_bricks::{
    Cell, Table,
    list::{AppliedFilterSet, FilterOwnership, Join, ListFocus, ListStore, TreeLink,
           TreeSelection, ValueOrder},
    tokens::{BricksError, CollectionId, RequestId},
};

/// <summary>從單一相依建立樹、篩選條件及表格。取得查詢票後由應用送交資料供應者。</summary>
fn main() -> Result<(), BricksError> {
    let keys = [30_u64, 20, 10];
    let mut list = ListStore::<u64, 3>::new(CollectionId::try_from(1)?);
    list.publish_collection(&keys.map(|key| (key, true)))?;
    list.publish_order(&keys)?;
    let tree = list.bind_tree(&keys.map(|key| TreeLink {
        key, parent: (key != 30).then_some(30), incomplete: key == 30,
    }), 2)?;
    list.check_branch(&tree, 30, true, TreeSelection::Cascade)?;
    list.set_focus(ListFocus::Row(20))?;
    assert!(tree.check(&list, 30, TreeSelection::Cascade)?.incomplete);
    assert!(list.row_semantics(20).is_some_and(|row| row.focused && row.selected));

    let rows = [[Cell::missing("待定")], [Cell::number(8, "8 人")], [Cell::number(8, "八人")]];
    let mut table = Table::<1>::new(10);
    assert!(table.sort(0, false));
    assert_eq!(table.revision_indices(&rows, &keys, 1)?, &[2, 1, 0]);

    let empty = AppliedFilterSet::<u32, 2, 4>::new(Join::All);
    let mut criteria = empty;
    criteria.replace(1, Join::Any, ValueOrder::Set, &[2, 1, 2])?;
    let mut draft = list.bind_filters(FilterOwnership::Local, empty, empty)?;
    draft.edit(criteria)?;
    let ticket = draft.apply(&mut list, None, |column| column == 1, || RequestId::try_from(1))?;
    assert!(ticket.is_some());
    Ok(())
}
```

- 使用 `View::keyed_table`（業務鍵表格）時，每次核對鍵和資料。只在能保證內容、鍵和來源順序改變時都遞增版次的情況下使用 `View::revision_table`（依版次重用索引的表格）。每份資料獨立持有表格狀態。已驗證的同版次只繪製目前頁，翻頁不重新排序，變更條件、換序或拒收候選都會撤銷快取。
- 對未載全的遠端資料使用 `SortExecution::Remote`（由供應者排序），避免在本頁重新排列。樹狀資料以 `order_tree`（依兄弟節點排序）保留階層，延遲載入的子列不繼承之前的核取命令。
- `ListRow::semantics`（套用列語義）可直接接收 `row_semantics`（讀取列語義）。十萬列等大型唯讀鍵序以 `LogicalRows`（完整邏輯列）借用不可變鍵和呼叫端的反查緩衝。稀疏核取只適用於全部可選的集合。資料更換時重建索引並核對選取，不要按舊下標移植。
- 無法提供完整鍵盤與輔助集合時使用 `RowAccess::Paged`（普通分頁）。同一時間只保留一份視口量測，切換頁面或視口會撤銷舊回覆。核心固定容量的配置量測不涵蓋桌面索引擴容、文字大小寫轉換、輔助節點或繪製。

## 跨欄驗證與重排

選取一個欄位後，可以指定哪些規則讀它，以及會更新哪些欄位。應用取走票據後可在借用結束時運算。每個輸出鍵只交回一次，順序可不同。以下例子只選起點，同時檢查終點。

```rust
use rust_ui_bricks::{
    behavior::{FieldOwnership, FieldValidationState as State, FormEngine,
               form::{ValidationRule, ValidationSelection, ValidationStatus}},
    tokens::{BricksError, FieldKey, IdAllocator},
};

/// <summary>範例中起點和終點不同。交回前任一依賴變更，都不能發布舊結果。</summary>
fn main() -> Result<(), BricksError> {
    let mut ids = IdAllocator::new();
    let mut form = FormEngine::<2>::new(ids.next_id()?);
    let keys: [FieldKey; 2] = [ids.next_id()?, ids.next_id()?];
    for key in keys {
        form.register_field(key, ids.next_id()?, FieldOwnership::Local, true)?;
    }
    let rules = [ValidationRule { inputs: &keys, outputs: &keys }];
    let flight = form.begin_validation_batch(
        ValidationSelection::Explicit(&keys[..1]), &rules, ids.next_id()?,
    )?;
    let (from, to) = ("臺北", "臺中");
    let end = if from != to { State::Valid } else { State::Warning { code: "same" } };
    let report = form.apply_validation_batch(&flight, &[(keys[1], end), (keys[0], State::Valid)])?;
    assert_eq!((report.selected, report.updated, report.status()), (1, 2, ValidationStatus::Passed));
    Ok(())
}
```

放棄作業時呼叫 `cancel_validation_batch`（撤回當輪仍有效的驗證）。空選取會明確拒絕。`reorder`（調整導覽）和 `reorder_data`（調整資料順序）各自有版次。資料路徑改變會令相關舊票失效。僅調整顯示次序時，欄位值與驗證跟隨原鍵。

## 型別化欄位與驗證

數量為零、布林值為假、空字串和未填值可以分別表示。登錄時指定清空後的值，必填判定也採用這個值。例如 `Option<i32>`（可空整數）以 `None`（未填）表示清空。局部草稿立即改值，受控編輯、清空和重設只提出候選。每個視窗保留自己的表單和欄位，卸載前結束或撤銷待答提議。重建編輯器時先解除登錄，再以新掛載及正式值重新登錄。

```rust
use rust_ui_bricks::{
    behavior::{FieldOwnership, FormEngine, form::{FieldOperation as Op, WarningPolicy, WarningStage}},
    tokens::{BricksError, FieldKey, IdAllocator},
};

/// <summary>確認受控值後才啟動驗證。業務動作須在交付成功後執行，本例只核對快照與結案。</summary>
fn main() -> Result<(), BricksError> {
    let mut ids = IdAllocator::new();
    let mut form = FormEngine::<1>::new(ids.next_id()?);
    let seats: FieldKey = ids.next_id()?;
    let mut draft = form.register_value(
        seats, ids.next_id()?, FieldOwnership::Controlled, true, Some(0_i32), None,
    )?;
    draft.apply(&mut form, Op::SetValue(None))?;
    let missing = draft.validate(&mut form, ids.next_id()?, |_| None, |_| None)?;
    assert_eq!(missing.warnings, WarningStage::NotRun);
    draft.apply(&mut form, Op::ResetToBaseline)?;
    let (ticket, proposed) = draft.proposal().ok_or_else(|| BricksError::invalid("missing"))?;
    assert_eq!((draft.value(), proposed), (None, Some(0)));
    draft.resolve(&mut form, ticket, true)?;
    let report = draft.validate(
        &mut form, ids.next_id()?,
        |v| (v < Some(0)).then_some("seats.negative"),
        |v| (v == Some(0)).then_some("seats.none"),
    )?;
    assert_eq!(report.warnings, WarningStage::Warning("seats.none"));
    let frozen = draft.value();
    let mut review = form.freeze(ids.next_id()?, ids.next_id()?)?;
    let policy = WarningPolicy::RequireConfirmation;
    assert!(form.dispatch_review(&mut review, policy, None).is_err());
    // 實際應用在收到對應的確認操作後才交付，舊確認不能套用到其他提交。
    let key = review.key();
    form.dispatch_review(&mut review, policy, Some(key))?;
    assert_eq!(frozen, Some(0));
    assert!(form.dispatch_review(&mut review, policy, Some(key)).is_err());
    assert!(form.complete_review(key)?);
    Ok(())
}
```

`SetValue`（正式回填）不會發出使用者編輯事件。`SetBaseline`（設定基準）只改變重設目標和修改判定。`ClearFeedback`（清除回饋）使該欄的舊票失效，值保持原樣。欄位採用可複製且可比較的值，長文字可使用借用切片。勿在型別化欄位外直接呼叫 `record_edit`（直接登記改值），外部改寫會撤銷舊草稿的操作權。

使用 `revise_field_rules`（變更單欄規則）時傳入新請求會取得該欄的驗證票，傳入空值則等下次明確驗證。舊伺服器錯誤會保留到改值或明確清除。型別化欄位驗證尚未完成或仍在等待值提議時不得凍結。使用 `View::validated_input`（含回饋的文字輸入框）搭配 `FieldFeedback`（欄位回饋）顯示必填、說明、警告和錯誤。只有提交或明確要求播報時才啟用通知。

## 表單凍結與跨視窗回覆

在需要延後確認或交給其他執行緒儲存時，每個視窗建立一個 `SnapshotPool`（快照池）。預設可同時等候四份表單，每份最多 32 個欄位，每欄上限 256 位元組。可按實際用量縮小。欄位依鍵取用，導覽排序可以改變。超長、重複鍵和漏欄位會整份拒絕，原有草稿保持完整。

```rust
use rust_ui_bricks::behavior::{FieldOwnership, FormEngine, SnapshotPool};
use rust_ui_bricks::tokens::{BricksError, FieldKey, IdAllocator};

/// <summary>同一個開發套件即可凍結、確認、交付和結案。本例只核對資料移交，未執行檔案寫入。</summary>
fn main() -> Result<(), BricksError> {
    let mut ids = IdAllocator::new();
    let mut form = FormEngine::<1>::new(ids.next_id()?);
    let name: FieldKey = ids.next_id()?;
    form.register_field(name, ids.next_id()?, FieldOwnership::Local, true)?;
    let pool = SnapshotPool::<1, 1>::default();
    let values = [(name, "南站")];
    let review = pool.freeze(&mut form, ids.next_id()?, ids.next_id()?, &values)?;
    let owned = review.deliver(false)?;
    assert_eq!(owned.get(name), Some("南站"));
    assert_eq!(pool.occupied(), 0);
    assert!(form.complete_review(owned.key())?);
    Ok(())
}
```

等待確認時可透過 `review.form_mut()` 編輯表單、檢視警告或排序。未確認就放棄候選會自動歸還位置。若政策要求確認警告，收到使用者確認後才呼叫 `deliver(true)`。關窗先呼叫 `pool.begin_close()` 撤銷未交付候選的資格，再歸還租約。已交付的值由應用持有，執行緒只需攜帶這份資料與原票。池的上限只涵蓋交付前的候選，交付後另以 `CompletionPool`（完成位置池）限制在途數量。

回覆保留完整的 `SubmissionKey`（提交識別）。使用 `complete_review` 結案，回傳布林值表示草稿版次是否仍一致。應用須依實際寫入結果判定保存成功。舊版只接收請求號的結案方法限於同一掛載內同步使用。驗證票請透過 `begin_field_validation` 取得，來源由表單內部簽發，不支援手動組裝。
