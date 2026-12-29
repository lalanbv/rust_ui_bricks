# <img src="assets/logo/native/mark-app-64.png" width="40" alt=""> Rust UI Bricks（鏽磚）

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · **日本語**

Cargo の依存関係にクレートを 1 つ追加するだけで、Rust でネイティブのデスクトップ UI を作れます。カタログには、新しい[調整可能なガラスパネル](hosts/rust-ui-bricks/examples/catalog_ui/samples/glass.rs)を含め、**単体のコンポーネント 96 件と組み合わせ例 23 件** があります。実際に操作してから、選んだテーマを反映したプログラムを丸ごとコピーできます。

[**Mac 用プレビューをダウンロード**][mac] · [**コンポーネントキットを入手**][kit] · [v0.2.0 の配布物一覧][release]

`bricks.glass` を検索すると、3 種類のプリセットから選んで、不透明度、ぼかし、屈折、色合い、ハイライトを調整できます。**設定中心 → 表面材質 → 玻璃** で保存するとワークスペースに反映されます。`Palette` または `WorkspaceSettings` の全フィールドを直接指定する場合は `glass: GlassStyle::default()` を追加してください。以前の設定ファイルもそのまま使えます。

![行き先のカルーセル、日付の範囲、人数、運賃、座席表を組み合わせたショールーム](assets/readme/showroom.png)

*「元件展廳」（ショールーム）で日付や人数を変えて、運賃の表示がどう変わるか試してみてください。予約と料金の計算にはローカルのデモデータを使います。*

## ダウンロードするファイルを選ぶ

| 目的 | ダウンロード | 展開後の手順 |
| --- | --- | --- |
| Rust を入れずに試す | [macOS 版プレビュー（Apple シリコン）][mac] | `Rust UI Bricks（鏽磚）.app` を開きます。 |
| 既存のプロジェクトに組み込む | [ネイティブコンポーネントキット一式][kit] | 展開先を Cargo に指定します。サンプル、テーマ、SVG 描画機能を同梱しています。 |
| アプリ全体をカスタマイズする | [スタータープロジェクト][starter] | `鏽磚展廳` と同梱のキットを同じ階層に置きます。 |
| 必要な部品だけ使う | [個別導入用キット][portable] | `元件接入地圖.html` でコア機能や egui、iced のアダプターを選びます。 |
| 5 種類のフレームワークの実装を調べる | [ソースコード一式][source] | 同梱の `README.md` でワークスペース、ロックファイル、テスト、ツールを確認します。 |

[4 言語の図解ガイド][guides] · [オフライン検証レポート（繁体字中国語）][review] · [SHA-256 チェックサム][sums]

プレビューの表示言語は繁体字中国語です。アドホック署名を使用しており、Apple の公証は受けていません。初回起動時に macOS が実行をブロックする場合があります。スターターからビルドする場合は、Rust 2024 対応のツールチェーンと中国語を表示できるシステムフォントを用意してください。初回ビルド時には Cargo の依存パッケージを取得できる環境が必要です。展開したスターターのルートで次のコマンドを実行すると、下のカルーセルが開きます。

```sh
cargo run --locked --manifest-path 鏽磚展廳/Cargo.toml -- --open bricks.carousel
```

## カタログからカルーセルを取り出す

1. プレビューで「**元件圖鑑**」（カタログ）を開き、`bricks.carousel` を検索します。
2. 大きな画像を左右にドラッグするか、サムネイルを選びます。画像、下のドット、表示中の番号が連動します。
3. 下にスクロールして「**複製程式碼**」（コードをコピー）を押すと、`src/main.rs` の内容をすべてコピーできます。カルーセルだけを組み込む場合は[実装例](hosts/rust-ui-bricks/examples/catalog_ui/samples/slides.rs)をご覧ください。

![左側に検索と絞り込み、右側にカルーセルと 3 つの行き先のサムネイルがあるカタログ](assets/readme/carousel.png)

### 自分のアプリでキットを使う

[キット][kit]を展開し、Cargo プロジェクトと同じ階層に置きます。プロジェクトの `Cargo.toml` の `[dependencies]` に次の行を追加します。

```toml
rust-ui-bricks = { path = "../rust-ui-bricks-0.2.0-kit" }
```

コピーしたプログラムか、次の短い例を `src/main.rs` に貼り付け、プロジェクトのディレクトリで `cargo run` を実行します。選択中の画像の番号をアプリ側で保持するため、再描画しても同じ画像が表示されます。

```rust
use rust_ui_bricks::prelude::*;

/// <summary>ウィンドウを再描画しても選んだ行き先を保持します。</summary>
fn main() -> AppResult {
    let mut index = 0;
    run("行き先", move |page| {
        let slides = [
            Slide::new(Cover::Snow, "雪山", "6 日間"),
            Slide::new(Cover::Sea, "海辺", "4 日間"),
            Slide::new(Cover::Aurora, "オーロラ", "7 日間"),
        ];
        page.card("trip", |ui| {
            ui.carousel(&slides, &mut index);
        });
    })
}
```

## ウィンドウの幅を狭くしてみる

ロゴの横のメニューか **⌘K** でページを切り替えます。幅を狭くすると、カタログのプレビューが検索結果の下に移動します。

| カタログ | 旅程ボード | 設定 |
| --- | --- | --- |
| ![検索結果の下に表示される操作可能なボタン](hosts/evidence/egui/bricks-catalog-450.png) | ![ドラッグ用のハンドルと固定ボタンのある縦並びのカード](assets/readme/board-450.png) | ![ワークスペース名、受取場所の検索、角の丸みの設定](hosts/evidence/egui/bricks-settings-450.png) |
| カテゴリで絞り込み、一覧の下のボタンを押してみます。 | タイトルをドラッグしてカードを並べ替え、**⌘S** で配置を保存します。 | テーマを保存すると、カタログからコピーするコードにもその設定が反映されます。 |

## リポジトリから実行する

リポジトリのルートで zsh スクリプトを実行してカルーセルを開きます。ウィンドウを閉じた後、2 行目のコマンドでデスクトップフレームワークを使わずに 7 つのコアクレートをテストできます。

```sh
hosts/run.zsh catalog --open bricks.carousel
cargo test --workspace --locked
```

ネイティブキットは **egui と eframe 0.33.3** を使用します。[テスト一覧](hosts/evidence/component-coverage.tsv)には、登録済みの 89 コンポーネントを egui、GTK4、iced、GPUI、Tauri で操作・描画した計 445 通りの結果があります。スクリーンリーダー、物理キーボード、入力メソッドについては引き続き実機での検証が必要です。ビルド済みのアプリは Apple シリコン搭載 Mac 向けのみです。

**関連資料（繁体字中国語）** · [導入ガイド](hosts/rust-ui-bricks/README.md) · [個別導入](hosts/按需引用.md) · [検証記録](hosts/驗收記錄.md) · [プロジェクト詳細](GUIDE.zh-TW.md) · [Web UI ライブラリの調査](GUIDE.zh-TW.md#web-元件庫研究)

[release]: https://github.com/lalanbv/rust_ui_bricks/releases/tag/v0.2.0
[mac]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-macos-arm64.zip
[kit]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-kit.zip
[starter]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-starter.zip
[portable]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-portable.zip
[source]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-source.zip
[guides]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-guides.zip
[review]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/rust-ui-bricks-0.2.0-review.html
[sums]: https://github.com/lalanbv/rust_ui_bricks/releases/download/v0.2.0/SHA256SUMS
