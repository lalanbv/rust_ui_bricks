# <img src="assets/logo/native/mark-app-64.png" width="40" alt=""> Rust UI Bricks

**English** · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md)

Build native Rust desktop interfaces with a single Cargo dependency. The catalog offers **96 individual components and 23 combinations**, including the new [adjustable glass panel](hosts/rust-ui-bricks/examples/catalog_ui/samples/glass.rs). Try a component, then copy a working Rust program with your chosen theme.

[**Download the Mac preview**][mac] · [**Get the component kit**][kit] · [All v0.2.0 downloads][release]

Search for `bricks.glass` to try three glass presets and adjust the opacity, blur, refraction, tint and highlights. Save the material under **設定中心 → 表面材質 → 玻璃**. If you initialize all fields of `Palette` or `WorkspaceSettings` directly, add `glass: GlassStyle::default()`. Existing settings files load without conversion.

![The native showroom combines a destination carousel, date range, passenger count, fare and seat map](assets/readme/showroom.png)

*Open 元件展廳 (Showroom), change the dates or passenger count and watch the fare update. All bookings and prices use local demo data.*

## Choose a download

| I want to… | Download | What to open |
| --- | --- | --- |
| Try the app without Rust | [macOS · Apple silicon][mac] | Unzip and open `Rust UI Bricks（鏽磚）.app`. |
| Add the library to a project | [Native component kit][kit] | Point Cargo at the extracted folder. Includes examples, themes and SVG support. |
| Customize the whole app | [Starter project][starter] | Keep `鏽磚展廳` and the bundled kit side by side. |
| Pick individual controls | [Portable kit][portable] | Open `元件接入地圖.html` for core features and the egui and iced adapters. |
| Explore all five frameworks | [Full source package][source] | Start with `README.md` for the workspaces, lockfiles, tests and tooling. |

[Illustrated guides in four languages][guides] · [Offline test report in Traditional Chinese][review] · [SHA-256 checksums][sums]

The preview uses Traditional Chinese. It is ad hoc signed and has not been notarized by Apple. macOS may block it on first launch. You can also build the starter with a Rust 2024 toolchain, access to Cargo dependencies and a system font that supports Chinese. Run this from the extracted starter folder to open the example below.

```sh
cargo run --locked --manifest-path 鏽磚展廳/Cargo.toml -- --open bricks.carousel
```

## Take a carousel from the catalog

1. Open **元件圖鑑** (Catalog) in the preview and search for `bricks.carousel`.
2. Drag the cover or choose a thumbnail. The large image, active dot and slide counter follow the same selection.
3. Scroll down and choose **複製程式碼** (Copy code) for a complete `src/main.rs`. To reuse just the carousel, see the [component example](hosts/rust-ui-bricks/examples/catalog_ui/samples/slides.rs).

![Catalog search and filters on the left, with the selected carousel and three destination thumbnails on the right](assets/readme/carousel.png)

### Use the kit in your own app

Unzip the [kit][kit] next to your Cargo project. Add this line under `[dependencies]` in the project's `Cargo.toml`.

```toml
rust-ui-bricks = { path = "../rust-ui-bricks-0.2.0-kit" }
```

Paste the copied program into `src/main.rs`, or try this smaller version. Run `cargo run` from your project. The app keeps the selected index between frames.

```rust
use rust_ui_bricks::prelude::*;

/// <summary>Keep the selection when the window redraws.</summary>
fn main() -> AppResult {
    let mut index = 0;
    run("Destinations", move |page| {
        let slides = [
            Slide::new(Cover::Snow, "Mountains", "6 days"),
            Slide::new(Cover::Sea, "Coast", "4 days"),
            Slide::new(Cover::Aurora, "Aurora", "7 days"),
        ];
        page.card("trip", |ui| {
            ui.carousel(&slides, &mut index);
        });
    })
}
```

## Try a narrow window

Use the menu beside the logo or press **⌘K** to switch pages. The preview moves below the results when the window gets narrower.

| Catalog | Itinerary board | Settings |
| --- | --- | --- |
| ![Search results above the interactive button](hosts/evidence/egui/bricks-catalog-450.png) | ![Stacked cards with drag handles and pin buttons](assets/readme/board-450.png) | ![Workspace form with station search and corner options](hosts/evidence/egui/bricks-settings-450.png) |
| Filter by category and try the button below the list. | Drag a card by its title. Press **⌘S** to save the layout. | Save a theme, then copy a sample from the catalog to use it. |

## Run from the repository

From the repository root, open the carousel with the project's zsh launcher. The second command runs the seven core crates' tests without a desktop framework.

```sh
hosts/run.zsh catalog --open bricks.carousel
cargo test --workspace --locked
```

The native kit uses **egui + eframe 0.33.3**. The [test matrix](hosts/evidence/component-coverage.tsv) covers 89 registered components across egui, GTK4, iced, GPUI and Tauri. These 445 pairings measure scripted interactions and rendering. Screen readers, physical keyboards and input methods still need device testing. The only prebuilt app here is for Apple silicon Macs.

<a name="web-元件庫研究"></a>
**Further reading in Traditional Chinese** · [Integration guide](hosts/rust-ui-bricks/README.md) · [Selective imports](hosts/按需引用.md) · [Validation notes](hosts/驗收記錄.md) · [Project guide](GUIDE.zh-TW.md) · [Web UI research](GUIDE.zh-TW.md#web-元件庫研究)

[release]: https://github.com/lalanbv/rust_ui_bricks/releases/tag/v0.2.0
[mac]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-macos-arm64.zip
[kit]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-kit.zip
[starter]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-starter.zip
[portable]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-portable.zip
[source]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-source.zip
[guides]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-guides.zip
[review]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-review.html
[sums]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/SHA256SUMS
