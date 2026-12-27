# Rust UI Bricks（鏽磚）品牌識別與動態向量 Logo 資產（V6 仿生機械運動學旗艦版）

- **正式國際開源名稱**：`Rust UI Bricks`
- **中文簡稱**：`鏽磚`
- **視覺標誌印記**：`鑄磚 · Rust UI Bricks`
- **即時動態預覽**：在瀏覽器直接開啟 [`assets/logo/preview.html`](preview.html) 體驗 V6 Z 軸咬合＋30° 徑向微張耦合動效。

## V6 四學科統一規則與設計邏輯

由參考圖 400% 放大逆向解構並嚴格重構為 `4×4` 真 3D 精密等軸結構：

1. **工學（Engineering & Ergonomics）**：
   - 全部組件嚴格收斂於 `[0..4] × [0..4]` 模數化等軸立方體，統一精密間隙、CNC 圓弧倒角與 100% 沿 `x = y` 軸左右鏡像對稱。
2. **機械學（Mechanics — 跨縫橋接鎖止 × 分體三爪底座）**：
   - **下層三組分體午夜藍鈦夾爪基座**：左 L 爪、前階梯主爪與右 L 爪以精確 `0.16` 垂直脹縫獨立分隔，台階均齊平於 `z=0.76`、角柱齊平於 `z=1.38`。
   - **上層四塊 90° 對稱 L 型拱翼磚＋左右兩條一體化通長矩形齒榫（`2.08×0.96`）**：通長矩形齒榫如同「跨縫銀錠橋榫」，兩端嚴絲合縫對齊角柱與前主鎖，垂直下壓等行程 `ΔZ = 0.50` 時同時鎖緊分體三爪底座、零穿模。
3. **生物學（Biomimetics — 甲殼分節外骨骼＋雙腔生物發光核心）**：
   - 分節 L 型外骨骼如甲蟲鞘翅般包覆核心，由**上腔核心（承托中央軸芯、照亮四片 L 磚內壁）**與**下腔核心（照亮三組藍鈦榫槽並向上反光）**雙腔驅動整體生命光感。
4. **運動學（Kinematics — 3-DOF 耦合諧波行程，`4.4s` 週期）**：
   - 上冠沿 **Z 軸線性行程**平順咬合與停頓鎖止；
   - 左／右 L 型拱翼在釋放階段同步沿 **±30° 等軸導軌**微張（`translate(∓dx, +dy)`）；
   - 中央軸心鎖芯同頻協振，**雙腔熔金能量於完全鎖止瞬間同步增強**，並自動遵守 `prefers-reduced-motion: reduce`。

## 資產清單

| 檔案 | 用途 | 說明 |
| :--- | :--- | :--- |
| [`preview.html`](preview.html) | **V6 動態互動展廳** | 瀏覽器直接檢視 3-DOF 耦合動效、明暗切換與 16px–188px 縮放 |
| [`logo-light.svg`](logo-light.svg) | 主橫式標誌（淺色底） | V6 仿生機械動態標誌＋落地接觸影＋漸層 `UI` 字標 |
| [`logo-dark.svg`](logo-dark.svg) | 主橫式標誌（深色底） | 雙色環境光暈動態版，自動適配 GitHub 深色模式 |
| [`logo-cast-light.svg`](logo-cast-light.svg) | 雙語橫式標誌（淺色底） | `鑄磚 · Rust UI Bricks` 精簡動態鎖定版 |
| [`logo-cast-dark.svg`](logo-cast-dark.svg) | 雙語橫式標誌（深色底） | `鑄磚 · Rust UI Bricks` 深色亮金動態版 |
| [`mark.svg`](mark.svg) | 獨立圖示（淺色底） | `128×128` V6 PBR 動態純向量標誌 |
| [`mark-dark.svg`](mark-dark.svg) | 獨立圖示（深色底） | 雙色環境光暈動態版 |
| [`mark-app.svg`](mark-app.svg) | 旗艦應用／倉庫頭像 | `128×128` 午夜黑藍金屬光環圓角方磚動態圖示 |
| [`mark-mono.svg`](mark-mono.svg) | 單色自適應標誌 | `currentColor` 精簡單色版（適用 Favicon 與單色印刷） |
| [`brand-sheet.jpg`](brand-sheet.jpg) | 3D 旗艦參考概念圖 | 雙色品牌參考圖 |
| [`app-icon-hero.jpg`](app-icon-hero.jpg) | 3D 應用圖示參考圖 | 1:1 概念參考圖 |
