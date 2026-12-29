# <img src="assets/logo/native/mark-app-64.png" width="40" alt=""> Rust UI Bricks（鏽磚）

[English](README.md) · [简体中文](README.zh-CN.md) · **繁體中文** · [日本語](README.ja.md)

在 Cargo 專案中加入一個相依套件，就能用 Rust 建立原生桌面介面。圖鑑包含新加入的[可調式液態玻璃](hosts/rust-ui-bricks/README.md#可調式液態玻璃)，共 **96 個單件與 23 組搭配**，每個範例都能直接操作，也能連同選好的主題複製成一份可執行的程式。

[**下載 Mac 預覽程式**][mac] · [**取得完整元件庫**][kit] · [v0.2.0 全部下載][release]

搜尋 `bricks.glass` 可切換三款玻璃，調整不透明度、模糊、折射、染色和高光。要套用至工作區，請在「設定中心 → 表面材質 → 玻璃」儲存。如果程式直接列出 `Palette` 或 `WorkspaceSettings` 所有欄位，請補上 `glass: GlassStyle::default()`。舊版設定檔可直接讀取。

![原生展廳把目的地輪播、日期區間、人數、票價與座位圖放在同一頁](assets/readme/showroom.png)

*進入「元件展廳」，改變日期或乘客人數，觀察票價如何更新。預約和報價都使用本機示範資料。*

## 選擇下載項目

| 想做什麼 | 下載 | 解壓後從哪裡開始 |
| --- | --- | --- |
| 免裝 Rust 直接試用 | [macOS 預覽程式（Apple 晶片）][mac] | 開啟 `Rust UI Bricks（鏽磚）.app`。 |
| 接入現有專案 | [完整原生元件開發包][kit] | 讓 Cargo 指向解壓後的目錄，內含範例、主題與 SVG 向量圖支援。 |
| 修改整個應用 | [起始工程][starter] | 保留 `鏽磚展廳` 與隨附元件庫的相對位置。 |
| 只挑幾個控制項 | [按需開發包][portable] | 開啟 `元件接入地圖.html`，挑選核心功能或 egui、iced 轉接器。 |
| 查看五種框架的實作 | [完整原始碼包][source] | 從包內的 `README.md` 查閱工作區、鎖檔、測試和工具。 |

[四語圖文指南][guides] · [離線驗收盤點（繁體中文）][review] · [SHA-256 校驗清單][sums]

預覽程式使用繁體中文介面，採用本機臨時簽章，尚未經 Apple 公證。macOS 首次開啟時可能會阻擋執行。也可以自行編譯起始工程，請準備支援 Rust 2024 的工具鏈和系統中文字型，首次建置需能取得 Cargo 相依套件。在解壓後的起始工程根目錄執行下列指令，即可開啟下圖的輪播範例。

```sh
cargo run --locked --manifest-path 鏽磚展廳/Cargo.toml -- --open bricks.carousel
```

## 從圖鑑取用輪播元件

1. 在預覽程式開啟「**元件圖鑑**」，搜尋 `bricks.carousel`。
2. 左右拖曳封面，或按下縮圖。大圖、頁點和張數會一起變化。
3. 往下捲動，按「**複製程式碼**」即可取得完整的 `src/main.rs`。只想取用輪播時，可參考[元件範例](hosts/rust-ui-bricks/examples/catalog_ui/samples/slides.rs)。

![圖鑑左側可搜尋與篩選，右側顯示輪播和三個目的地的縮圖](assets/readme/carousel.png)

### 在自己的應用使用開發包

解壓[元件開發包][kit]，將它和你的 Cargo 專案放在同一層。在專案 `Cargo.toml` 的 `[dependencies]` 下加入這一行。

```toml
rust-ui-bricks = { path = "../rust-ui-bricks-0.2.0-kit" }
```

將複製的程式或下面的精簡範例放入 `src/main.rs`，在專案目錄執行 `cargo run`。由應用保存選取位置，重繪時就能停留在剛才那一張。

```rust
use rust_ui_bricks::prelude::*;

/// <summary>視窗重繪時保留已選取的目的地。</summary>
fn main() -> AppResult {
    let mut index = 0;
    run("目的地", move |page| {
        let slides = [
            Slide::new(Cover::Snow, "雪山", "6 天"),
            Slide::new(Cover::Sea, "海岸", "4 天"),
            Slide::new(Cover::Aurora, "極光", "7 天"),
        ];
        page.card("trip", |ui| {
            ui.carousel(&slides, &mut index);
        });
    })
}
```

## 縮窄視窗試試看

按標誌旁的選單或 **⌘K** 切換頁面。視窗變窄時，圖鑑會把預覽移到搜尋結果下方。

| 元件圖鑑 | 行程編排 | 設定中心 |
| --- | --- | --- |
| ![搜尋結果下方的互動按鈕](hosts/evidence/egui/bricks-catalog-450.png) | ![直排卡片的拖曳把手和置頂按鈕](assets/readme/board-450.png) | ![工作區表單、取件站搜尋和圓角選項](hosts/evidence/egui/bricks-settings-450.png) |
| 依分類篩選，再試按清單下方的按鈕。 | 拖曳卡片標題重新排序，按 **⌘S** 儲存版面。 | 儲存主題後，從圖鑑複製的範例就會套用這組外觀。 |

## 從原始碼執行

在倉庫根目錄用 zsh 啟動輪播範例。關閉視窗後，第二行會測試七個純 Rust 核心套件，無需桌面框架。

```sh
hosts/run.zsh catalog --open bricks.carousel
cargo test --workspace --locked
```

原生開發包使用 **egui 與 eframe 0.33.3**。[測試對照表](hosts/evidence/component-coverage.tsv)涵蓋 89 個登錄元件和 egui、GTK4、iced、GPUI、Tauri 五種框架，共 445 組操作與繪製測試。讀屏軟體、實體鍵盤與輸入法仍需實機驗證。目前僅提供 Apple 晶片的 Mac 預編譯程式。

**延伸閱讀** · [元件接入指南](hosts/rust-ui-bricks/README.md) · [按需引用](hosts/按需引用.md) · [驗收記錄](hosts/驗收記錄.md) · [完整專案指南](GUIDE.zh-TW.md) · [網頁元件庫研究](GUIDE.zh-TW.md#web-元件庫研究)

[release]: https://github.com/lalanbv/rust_ui_bricks/releases/tag/v0.2.0
[mac]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-macos-arm64.zip
[kit]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-kit.zip
[starter]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-starter.zip
[portable]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-portable.zip
[source]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-source.zip
[guides]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-guides.zip
[review]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-review.html
[sums]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/SHA256SUMS
