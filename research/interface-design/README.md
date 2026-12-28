<p align="left">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../../assets/logo/logo-cast-dark.svg" />
    <source media="(prefers-color-scheme: light)" srcset="../../assets/logo/logo-cast-light.svg" />
    <img alt="鏽磚 · Rust UI Bricks" src="../../assets/logo/logo-cast-light.svg" height="64" />
  </picture>
</p>

# Rust UI Bricks（鏽磚）介面設計與純 Rust 組件庫總覽（V8）

**第八版全鏈路加固、89 種零孤兒純 Rust 組件庫與 Bento 匠藝原型**　瀏覽器離線原型以 **6 個互聯可操作頁面**、**18 套品牌色盤（36 組明暗、1,476 對主對比 ＋ 216 對徽章對比 ＝ 1,692 組 WCAG 2.2 驗算）**、**12 種表面材質（含 `Bento`）**、**8 種背景紋理（純淨＋7 紋理）**、**cmdk 模糊子頁命令面板**、**Sonner 堆疊展開＋Promise 通知**與 **16 大分類 74 規格互動元件**，對齊純 Rust 七套件 **89 種零孤兒規格**與 **37 條熱路徑 0GC 行為契約（Release P99 42 ns – 541 ns）**。

[V8 全鏈路加固與統一架構規格](V8-全鏈路加固無障礙焦點響應式與0GC統一架構規格.md) · [V7 89 種組件分類總覽](V7-Rust原生組件庫完整分類整合與跨宿主架構總覽.md) · [開啟 Bento 美學展廳](prototype/bento.html) · [開啟自定義風格與版面工坊](prototype/studio.html) · [開啟元件圖鑑與工坊](prototype/components.html) · [開啟工作台總覽](prototype/overview.html) · [開啟紀錄瀏覽器](prototype/records.html) · [開啟設定中心](prototype/settings.html) · [V6 十庫精粹與 Bento 美學架構規格](V6-十庫精粹與Bento美學架構規格.md) · [V5 多元風格與自定義架構規格](V5-多元風格與自定義架構設計規格.md) · [深度分析與優化報告](介面設計分析與優化報告.md) · [樣式與元件規格](樣式與元件規格.md) · [操作走查與驗收](操作走查與驗收.md)

本機瀏覽器直接開啟任一入口即可離線操作；在任意頁面按下 **`⌘K`／`Ctrl+K`** 皆可開啟 **cmdk 模糊高光與巢狀子頁命令面板**（空白按 Backspace 退回上一層），一鍵跳頁或即時切換 18 套品牌與 12 種材質。

## V6 新增：Bento 匠藝美學與十庫互動展廳

[Bento 美學展廳](prototype/bento.html)完整集成 **Sonner**、**cmdk**、**dnd-kit**、**TanStack Table**、**input-otp**、**number-flow**、**Embla Carousel**、**DayPicker**、**Dropzone**、**Floating UI** 與互動機艙選座矩陣（`SeatMapEngine`），全部具備純 Rust 0GC 對應狀態機與完整鍵盤無障礙支援。

<table>
<tr><th>V6 Bento · 冰川清透（Frost Light）</th><th>V6 Bento · 北歐原木（互動排序＋選座＋表格彈層）</th><th>V6 Bento · 深空冰川（Frost Dark）</th></tr>
<tr>
<td valign="top"><img src="previews/bento-frost.png" width="300" alt="V6 Bento 冰川清透淺色展廳，呈現 OTP、分段控制、天氣、匯率、風景輪播、可排序行程、區間日曆、NumberFlow 總價、航空選座與 TanStack 表格。"></td>
<td valign="top"><img src="previews/bento-nordic.png" width="300" alt="V6 Bento 北歐原木風格，展示完成 OTP 驗證、鍵盤重排行程、區間連動總價、Floating UI 欄位顯隱彈層與 Dropzone 惡意 SVG 安全攔截。"></td>
<td valign="top"><img src="previews/bento-dark.png" width="300" alt="V6 Bento 深空冰川深色版，全部 1,188 組 WCAG 2.2 對比驗證合格。"></td>
</tr>
</table>

## 零、V5 新增：自定義風格、背景圖片與多作用域分區區塊工坊

[自定義工坊](prototype/studio.html)提供 8 套一鍵主題風格包、自定義色彩（極端色自動收斂 WCAG ≥ 4.5:1）、純色／漸層／8 紋理／6 組向量場景與本機圖片上傳（含 Scrim 保護與記憶體釋放）、支援獨立風格作用域（`.theme-scope`）的自定義分區與可編排區塊畫布，並可一鍵匯出嚴格 V5 `.bricks.json`。

<table>
<tr><th>賽博朋克霓虹 ＋ 跨風格分區混搭</th><th>漫畫網點墨韻 × 二次元賽璐璐分鏡</th><th>奇幻鎏金 RPG × 遊戲 HUD 多區混搭</th></tr>
<tr>
<td valign="top"><img src="previews/studio-cyberpunk.png" width="300" alt="自定義工坊賽博朋克霓虹深色，展示 8 套風格包與跨分區混搭漫畫／二次元／奇幻區塊。"></td>
<td valign="top"><img src="previews/studio-manga-anime.png" width="300" alt="自定義工坊漫畫風與二次元分鏡範本，展示粗墨邊框、網點底紋與晴空雲海插畫。"></td>
<td valign="top"><img src="previews/studio-rpg-game.png" width="300" alt="自定義工坊奇幻鎏金 RPG，同畫布混搭賽博 HUD 頂欄、二次元劇情塊與電競底欄。"></td>
</tr>
</table>

## 一、工作台總覽：八品牌氣質與現代資訊層次

[工作台總覽](prototype/overview.html)示範真實營運情境中的 KPI 指標卡（含 SVG Sparkline 與環形進度）、8 品牌 × 5 材質快速氣質預覽條、可關閉復原的 Callout 提醒橫幅、互動式四階段 Stepper、鍵盤頁籤負載分布、作業時間軸、摺疊手風琴與非阻斷 Toast 通知。

<table>
<tr><th>工作台總覽 · 松綠・澄明淺色</th><th>工作台總覽 · 紫韻・通透毛玻璃深色 ＋ Toast</th></tr>
<tr>
<td valign="top"><img src="previews/overview-sage.png" width="420" alt="松綠品牌淺色工作台總覽，展示 8 品牌與 5 材質切換條、四張 KPI 卡、履約步驟條、站點負載頁籤、時間軸與手風琴。"></td>
<td valign="top"><img src="previews/overview-plum-dark.png" width="420" alt="紫韻品牌深色通透毛玻璃工作台，展示深色高對比色盤與右下角非阻斷 Toast 通知。"></td>
</tr>
</table>

## 二、紀錄瀏覽器：列表／卡片雙視圖與安全跨頁批次

[紀錄瀏覽器](prototype/records.html)支援**列表視圖 ↔ 卡片網格視圖**即時切換，切換呈現時跨頁選取鍵、目前操作列與批次計數完全保留。工具列內建 `/` 快速聚焦搜尋、行內清除鈕、即時狀態筆數分段器與情境批次列；匯出確認窗以醒目琥珀色「頁外」徽章標出跨頁紀錄，明細窗支援一鍵「複製編號」。

<table>
<tr><th>紀錄瀏覽器 · 陶土・列表視圖</th><th>紀錄瀏覽器 · 松綠・浮雕卡片網格（保留選取）</th></tr>
<tr>
<td valign="top"><img src="previews/records-clay.png" width="420" alt="陶土品牌列表視圖，具分段筆數、情境批次列與等寬編號。"></td>
<td valign="top"><img src="previews/records-grid.png" width="420" alt="松綠浮雕卡片網格視圖，先前勾選的兩筆印件在切換視圖後仍保持選取與批次摘要一致。"></td>
</tr>
</table>

[查看七筆匯出確認（含頁外徽章）](previews/records-export.png) · [查看 390 窄版深色列表](previews/records-narrow.png)

## 三、設定中心：八套品牌、五種材質與可搜尋單選

[設定中心](prototype/settings.html)完整呈現 **8 套品牌色系**（靛藍、陶土、松綠、紫韻、墨石、海青、緋櫻、琥珀）、**5 種表面材質**（澄明、浮雕、平實、通透、精雕）、**3 種圓角氣質**（銳利、標準、柔和）與 **3 階密度**（寬適、標準、緊湊），並為全部 8 套品牌各自繪製專屬晝夜海岸與置中微縮介面縮圖。支援 `⌘S`／`Ctrl+S` 快捷儲存、結構化同名站點組合框與離開前放棄確認。

<table>
<tr><th>設定中心 · 靛藍・寬版（8 品牌 × 5 材質）</th><th>設定中心 · 陶土・寬版</th></tr>
<tr>
<td valign="top"><img src="previews/settings-blue.png" width="420" alt="設定中心靛藍寬版，展示 8 品牌、5 材質、3 圓角、3 密度與髒態頁尾快捷鍵提示。"></td>
<td valign="top"><img src="previews/settings-clay.png" width="420" alt="設定中心陶土暖色羊皮紙畫布寬版，展示溫潤品牌色調和對稱微縮介面縮圖。"></td>
</tr>
</table>

[查看名稱錯誤與焦點並存](previews/settings-error.png) · [查看 390 窄版深色陶土與結構化組合框](previews/settings-narrow.png)

## 四、元件圖鑑與多維樣式工坊（16 區 74 規格互動元件）

[元件圖鑑與樣式工坊](prototype/components.html)集中展示 **16 大分類、74 規格互動元件**（涵蓋企業、行動、遊戲戰術 HUD、二次元／漫畫分鏡與 V6 十庫精粹互動元件），並提供頂部 **13 組一鍵風格預設**與多維控制盤即時組合 18 品牌 × 12 材質 × 8 紋理 × 3 圓角 × 3 密度 × 明暗 × LTR/RTL。

<table>
<tr><th>元件圖鑑 · 賽博朋克霓虹（15 區全展開）</th><th>元件圖鑑 · 緋櫻・通透深色・柔和圓角</th></tr>
<tr>
<td valign="top"><img src="previews/components-teal-dark.png" width="420" alt="元件圖鑑賽博朋克霓虹深色版，完整展示 15 大區 54+ 種企業、行動與遊戲／二次元／漫畫互動元件。"></td>
<td valign="top"><img src="previews/components-dark.png" width="420" alt="元件圖鑑緋櫻深色通透柔和圓角版，所有 8 組代表配對對比合格。"></td>
</tr>
</table>

[查看元件圖鑑靛藍浮雕淺色版](previews/components-blue.png)

## 交付與驗證證據

- [V8 全鏈路安全加固、無障礙／焦點／響應式與 89 組件 0GC 統一架構規格](V8-全鏈路加固無障礙焦點響應式與0GC統一架構規格.md)：完整詳述 22,000+ 行全庫逐行稽核修補清單、`#![no_std]` `bricks-tokens`、四大新核心行為引擎、`A11yNodeSnapshot` 與 37 條熱路徑 Release 0GC 實證。
- [V7 89 種組件完整分類、整合區分與跨宿主總架構](V7-Rust原生組件庫完整分類整合與跨宿主架構總覽.md)：涵蓋 89 種純 Rust 元件十大領域 × 四層分級總表、易混淆元件選型決策與五類官方／生態系宿主統一接入指南。
- [V6 十庫精粹與 Bento 美學架構規格](V6-十庫精粹與Bento美學架構規格.md)：完整詳述十套現代開源互動庫（Sonner / cmdk / dnd-kit / TanStack Table / input-otp / number-flow / Embla / DayPicker / Dropzone / Floating UI）、Bento 匠藝風格、23 條熱路徑 0GC 實證與 74 元件規格。
- [V5 多元風格與自定義架構規格](V5-多元風格與自定義架構設計規格.md)：完整詳述賽博／二次元／漫畫／五大遊戲風格、0GC 自定義色彩／背景／圖片／分區／區塊引擎與 60 元件純 Rust 架構。
- [介面設計分析與優化報告](介面設計分析與優化報告.md)：記錄 V1→V5 設計演進、多維樣式架構與純 Rust 0GC 對齊決策。
- [樣式與元件規格](樣式與元件規格.md)：完整收錄品牌色票、材質、圓角、密度、元件規則與原生宿主銜接指引。
- [操作走查與驗收](操作走查與驗收.md)：列出完整鍵盤／指標操作、對比驗算、版面矩陣與截圖證據（V8 純 Rust 主對比已擴展至 1,476 組＋216 組徽章對比）。
- [重播腳本](review.cjs) 與 [本輪檔案摘要](交付檔案.sha256)：一鍵重播所有互動、對比與排版斷言並校驗全部交付檔案雜湊值。
