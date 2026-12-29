# <img src="assets/logo/native/mark-app-64.png" width="40" alt=""> Rust UI Bricks（锈砖）

[English](README.md) · **简体中文** · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md)

在 Cargo 项目中添加一个依赖，就能用 Rust 构建原生桌面界面。组件图鉴新增了[可调节的液态玻璃面板](hosts/rust-ui-bricks/examples/catalog_ui/samples/glass.rs)，共提供 **96 个单独组件和 23 组组合示例**。你可以先试用，再把选好的主题和示例代码一起复制成一个可运行的程序。

[**下载 Mac 预览程序**][mac] · [**获取完整组件库**][kit] · [v0.2.0 全部下载][release]

搜索 `bricks.glass` 可切换三款玻璃，调整不透明度、模糊、折射、染色和高光。要应用到工作区，请在「設定中心 → 表面材質 → 玻璃」保存。如果程序直接列出 `Palette` 或 `WorkspaceSettings` 所有字段，请补上 `glass: GlassStyle::default()`。旧版设置文件可直接读取。

![原生展厅把目的地轮播、日期范围、人数、票价和座位图放在同一页](assets/readme/showroom.png)

*打开组件展厅「元件展廳」，调整日期或乘客人数，观察票价如何变化。预订和报价均使用本地演示数据。*

## 选择下载项

| 我想做什么 | 下载 | 解压后从哪里开始 |
| --- | --- | --- |
| 不安装 Rust 直接试用 | [macOS 预览程序（Apple 芯片）][mac] | 打开 `Rust UI Bricks（鏽磚）.app`。 |
| 接入现有项目 | [完整原生组件开发包][kit] | 让 Cargo 指向解压后的目录，内含示例、主题和 SVG 矢量图支持。 |
| 修改整个应用 | [起始项目][starter] | 保持 `鏽磚展廳` 与随附组件库的相对位置。 |
| 按需引入控件 | [按需开发包][portable] | 打开 `元件接入地圖.html`，选择核心功能或 egui、iced 适配器。 |
| 查看五种框架的实现 | [完整源码包][source] | 从包内的 `README.md` 了解工作区、依赖锁文件、测试和工具。 |

[四语图文指南][guides] · [离线验收报告（繁体中文）][review] · [SHA-256 校验清单][sums]

预览程序使用繁体中文界面，采用本地临时签名，尚未通过 Apple 公证。macOS 首次打开时可能会阻止运行。也可以自行编译起始项目，请准备支持 Rust 2024 的工具链和系统中文字体，首次构建需要能获取 Cargo 依赖。在解压后的起始项目根目录执行下列命令，即可打开下图中的轮播示例。

```sh
cargo run --locked --manifest-path 鏽磚展廳/Cargo.toml -- --open bricks.carousel
```

## 从图鉴中提取轮播组件

1. 在预览程序中打开「**元件圖鑑**」（组件图鉴），搜索 `bricks.carousel`。
2. 左右拖动封面，或点击缩略图。大图、分页圆点和图片序号会同步更新。
3. 向下滚动，点击「**複製程式碼**」（复制代码）获取完整的 `src/main.rs`。只想取用轮播时，可以参考[组件示例](hosts/rust-ui-bricks/examples/catalog_ui/samples/slides.rs)。

![图鉴左侧提供搜索和筛选，右侧显示轮播和三个目的地的缩略图](assets/readme/carousel.png)

### 在自己的应用里使用开发包

解压[组件开发包][kit]，把它和你的 Cargo 项目放在同一级目录。在项目 `Cargo.toml` 的 `[dependencies]` 下添加这一行。

```toml
rust-ui-bricks = { path = "../rust-ui-bricks-0.2.0-kit" }
```

将复制的程序或下方的精简示例放入 `src/main.rs`，在项目目录执行 `cargo run`。由应用保存当前选中的位置，重绘时就能停留在刚才那张图上。

```rust
use rust_ui_bricks::prelude::*;

/// <summary>窗口重绘时保留已选中的目的地。</summary>
fn main() -> AppResult {
    let mut index = 0;
    run("目的地", move |page| {
        let slides = [
            Slide::new(Cover::Snow, "雪山", "6 天"),
            Slide::new(Cover::Sea, "海岸", "4 天"),
            Slide::new(Cover::Aurora, "极光", "7 天"),
        ];
        page.card("trip", |ui| {
            ui.carousel(&slides, &mut index);
        });
    })
}
```

## 缩窄窗口试试看

点击标志旁的菜单或按 **⌘K** 切换页面。窗口变窄时，图鉴会把预览移到搜索结果下方。

| 组件图鉴 | 行程编排 | 设置中心 |
| --- | --- | --- |
| ![搜索结果下方的交互按钮](hosts/evidence/egui/bricks-catalog-450.png) | ![纵向排列的卡片、拖动手柄和置顶按钮](assets/readme/board-450.png) | ![工作区表单、取件站搜索和圆角选项](hosts/evidence/egui/bricks-settings-450.png) |
| 按分类筛选，再试用列表下方的按钮。 | 拖动卡片标题重新排序，按 **⌘S** 保存布局。 | 保存主题后，从图鉴复制的示例就会使用这套外观。 |

## 从源码运行

在仓库根目录用 zsh 启动轮播示例。关闭窗口后，第二行会测试七个纯 Rust 核心包，无需桌面框架。

```sh
hosts/run.zsh catalog --open bricks.carousel
cargo test --workspace --locked
```

原生开发包使用 **egui 和 eframe 0.33.3**。[测试对照表](hosts/evidence/component-coverage.tsv)覆盖 89 个注册组件和 egui、GTK4、iced、GPUI、Tauri 五种框架，共 445 组交互与渲染测试。屏幕阅读器、实体键盘和输入法仍需真机验证。目前仅提供适用于 Apple 芯片 Mac 的预编译程序。

**延伸阅读（繁体中文）** · [组件接入指南](hosts/rust-ui-bricks/README.md) · [按需引用](hosts/按需引用.md) · [验收记录](hosts/驗收記錄.md) · [完整项目指南](GUIDE.zh-TW.md) · [网页组件库研究](GUIDE.zh-TW.md#web-元件庫研究)

[release]: https://github.com/lalanbv/rust_ui_bricks/releases/tag/v0.2.0
[mac]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-macos-arm64.zip
[kit]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-kit.zip
[starter]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-starter.zip
[portable]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-portable.zip
[source]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-source.zip
[guides]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-guides.zip
[review]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-review.html
[sums]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/SHA256SUMS
