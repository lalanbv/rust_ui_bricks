# Rust UI Bricks（鏽磚） · GTK4 資源驗收

2026-12-27，macOS 27.3.1，Apple 晶片，Rust 1.100.1，gtk4-rs 0.11.5，GTK 4.24.2。

預覽應用是單一原生程式。日常開發只要引用 `rust-ui-bricks`。本頁針對工程內的 GTK4 適配器及其 macOS 宿主。預覽程式、起始工程及精簡開發包均不需要下列原生修正。

## 先看結果

每份[逐輪證據](evidence/gtk4-memory-macos-arm64)有 20 輪預熱，以第 20 輪為第 0 列，再跑 1,000 輪。每輪對控制項安裝淺色和深色，等到兩次繪製，驗證組字訊號、延遲回覆、訂閱、表面和視窗弱參考。儲存與取消各 500 輪。四種關閉路徑各 250 輪，其中模擬宿主先停止的 250 筆按設計記錄拋棄及未確認責任。其他 750 筆各交付一次。

| 對照 | 樣式識別總數 | 關窗後的追蹤區數量，基準／500／1,000 輪 | 常駐量，起點／峰值／終點，KiB |
|---|---:|---|---|
| [遞增名稱](evidence/gtk4-memory-macos-arm64/before.csv) | 2,002 | 未計類別 | 67,296／67,984／67,984 |
| [重用名稱](evidence/gtk4-memory-macos-arm64/after.csv) | 2 | 未計類別 | 70,656／71,328／71,328 |
| [同版原始 GTK](evidence/gtk4-memory-macos-arm64/stock.csv) | 2 | 42／1,042／2,042 | 71,360／72,032／69,136 |
| [同版修正 GTK](evidence/gtk4-memory-macos-arm64/fixed.csv) | 2 | 0／0／0 | 71,200／72,176／72,144 |
| [原版重播](evidence/gtk4-memory-macos-arm64/replay/stock.csv) | 2 | 42／1,042／2,042 | 71,664／72,320／69,648 |
| [修正重播](evidence/gtk4-memory-macos-arm64/replay/fixed.csv) | 2 | 0／0／0 | 71,696／72,192／72,176 |
| [原版重新建置](evidence/gtk4-memory-macos-arm64/rebuilt/stock.csv) | 2 | 42／1,042／2,042 | 71,152／72,160／72,160 |
| [修正重新建置](evidence/gtk4-memory-macos-arm64/rebuilt/fixed.csv) | 2 | 0／0／0 | 71,152／72,192／72,192 |

八次的 Rust 追蹤存活量相對各自基準每輪差額都是零。這一指標允許同一輪先配置再釋放，不能用來宣稱整個介面零配置。各程序有獨立的配置器和頁面回收行為。原版常駐量下降時仍多出 2,000 個追蹤區。修正版三次常駐量分別多 944、480 和 1,040 KiB，配置器筆數變化分別為 67,018 → 69,627、66,918 → 68,908 和 66,905 → 69,602。尚未解釋全部變動。樣本包含診斷工具等待時間，不適合用於輸入延遲評比。

## 分開驗證兩個來源

1. [樣式插槽](bricks-gtk4/src/style_tag.rs)只在同時存在的候選與生效提供器超過歷史峰值時建立名稱。離開樣式先移除控制項類別與顯示裝置提供器，最後才以固定步數歸還名稱。原生呼叫期間不借用插槽池。每個插槽仍保留一份名稱，直到 GTK 主執行緒結束。保留 `rust-ui-bricks-sheet-` 前綴給本庫，請不要自行複製這些類別。公開的 `Sheet::style_markers` 只反映當下類別，不能用於驗證延遲事件。重新繫結仍須核對發布、作用域、外觀及快照身分。
2. 舊版取自 `60beda2`，兩組使用相同的識別讀回方式。另以一個保留其他視窗樣式的[原生案例](bricks-gtk4/examples/gtk4_lifecycle.rs)觀察 2,000 次替換。卸載後仍能從原生表查到的名稱從 2,000 降到 2 個。含字串結尾的內容從 30,970 降到 46 位元組，未包含表格本身。同步退場重入、外部類別撞名、雙品牌和寫入失敗復原均有檢查。
3. 第二組固定使用重用名稱的同一個 Rust 執行檔。先校準真實活視窗的 `NSTrackingArea`（滑鼠追蹤區）讀數，關閉後再測。未掛載鏽磚元件的空白視窗每 50 輪取樣。[同版原始碼](evidence/gtk4-memory-macos-arm64/stock.txt)為 5／105／205，[修正版本](evidence/gtk4-memory-macos-arm64/fixed.txt)為 4／4／4。完整流程另外校準，兩個程序的絕對基準分開看。完整流程原版每千輪增加 160,000 個物件位元組，修正版沒有這個增量。
4. [GTK 4.24.2 的 macOS 視圖](https://raw.githubusercontent.com/GNOME/gtk/4.24.2/gdk/macos/GdkMacosBaseView.c)建立追蹤區時取得所有權。[本機建置工具](gtk4_macos.py)在更換時歸還舊值，在視圖銷毀時歸還最後一個值。只接受固定壓縮檔與來源檔的 SHA-256（內容摘要）。不更動系統 GTK，不在 Rust 程序內攔截原生方法。重播工具核對動態載入的實際路徑，拒絕兩個相同的檔案。
5. 修正版重跑設定、紀錄、控制器、樣式生命週期及短程開關。GTK 配對重跑 89 種元件的淺深兩版，178 次操作和 356 張共用畫布均符合[原始表格](evidence/bricks-pairs.tsv)。曾見略過畫格及系統輸入法通訊警告。輸入測試直接送出原生訊號，尚未驗收實體中文輸入法、讀屏、其他系統或長時間連續使用。

## 離線核對

在工程根目錄執行下列指令。第一個指令也會由整合驗收器執行。第二個指令包含缺列、重複、樣式衝突、識別持續增加、校準無效、追蹤區殘留及未知來源拒絕。

```sh
python3 -B hosts/verify_gtk_memory.py
python3 -B hosts/test_gtk_memory.py
```

每個 CSV（逐輪表）沿用一般驗收的 24 欄，診斷模式另附兩個從控制項實際查到的原生識別。每 25 輪取常駐量。旁邊同名文字檔中的 `mac-control`、`mac-blank`、`mac-tracking` 依序列出階段編號、物件數、位元組數。`mac-memory` 每百輪記錄輪次、頁大小、全配置器的常駐頁／髒頁／換出頁／筆數、主要配置區同四欄、用量、碎片量、圖形區域匹配列數及常駐頁合計。用量與碎片量沿用系統的四捨五入。只觀察本測試程序，不保存物件內容、位址或裝置路徑。

## 從官方原始碼重跑

僅適用 macOS 的可選工程驗收。需有 GTK 4.24.2 及其開發相依、pkg-config（套件查詢工具）、Meson（建置工具）和 Ninja（編譯排程工具）。本機實測後兩者為 1.13.1 和 1.13.2。先取得 [GTK 4.24.2 官方原始壓縮檔](https://download.gnome.org/sources/gtk/4.24/gtk-4.24.2.tar.xz)。這是只啟用 macOS 後端的本機對照，未開啟列印、媒體及 Vulkan。輸出需使用尚不存在的目錄。

```sh
export CARGO_BUILD_JOBS=1
export CARGO_TARGET_DIR="$PWD/target/native"
cargo build --locked --manifest-path hosts/Cargo.toml -p bricks-gtk4 --examples
python3 -B hosts/gtk4_macos.py gtk-4.24.2.tar.xz target/gtk4-macos-4.24.2
python3 -B hosts/gtk4_macos.py --replay "$CARGO_TARGET_DIR/debug/examples/gtk4_windows" target/gtk4-macos-4.24.2 target/gtk4-replay
python3 -B hosts/verify_gtk_memory.py target/gtk4-replay
```

如果相依項位於自訂目錄，建置前配置 `PKG_CONFIG_PATH`、`CPATH`、`LIBRARY_PATH`，並用 `BRICKS_TEST_LIBS` 傳入其執行期函式庫目錄。單獨測試既有 GTK 範例時，可只對該次程序指定 `DYLD_LIBRARY_PATH="$PWD/target/gtk4-macos-4.24.2/fixed${BRICKS_TEST_LIBS:+:$BRICKS_TEST_LIBS}" "$CARGO_TARGET_DIR/debug/examples/gtk4_lifecycle"`。不設定時仍沿用已安裝的 GTK。交付源碼包只含重建工具與資料。
