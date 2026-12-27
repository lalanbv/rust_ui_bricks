# Rust UI Bricks 直接操作與幾何事務契約

本規格整合 Ant Design Vue、Element UI、Element Plus、Naive UI、Arco Design Vue、Arco Design React、TDesign Vue、Vuetify、Ant Design、MUI、shadcn/ui、Vant Weapp 與 Ant Design Mobile 的固定原始碼證據。目標是讓拖曳排序、欄寬調整、分割器、滑桿、邊緣手勢與外部檔案拖放共用一套可攜的操作模型，再由各宿主提供指標、捕捉、捲動、繪製與輔助技術能力。

本文件是設計定稿候選。原始碼取樣證明上游採用的機制，不代表 Bricks 已實作，也不代表上游在每個平台都有相同體驗。本輪 54 個取樣檔均已核對固定提交的 Git blob(內容識別碼)與 SHA-256(檔案摘要)，其中 52 個為新增來源，完整清單見[直接操作與幾何事務補充](來源與證據.md#直接操作與幾何事務補充)。既有[資料列表契約](Rust-UI-Bricks-資料列表選取與查詢契約.md)已把任意拖曳排序留待獨立設計，本文件即為該設計。

## 1. 要解決的失敗

| 失敗 | 常見成因 | Bricks 必須提供的結果 |
|---|---|---|
| 輕點一下就被當成拖曳，原按鈕失效 | 按下即啟動，沒有啟動門檻 | 門檻前不顯示預覽、不發 `DragStarted`，原 click 照常交付 |
| 拖曳結束後原元素多收到一次點擊 | 只靠 `setTimeout` 或 CSS 類別壓制 | 同一 `InputId` 與 `PointerSerial` 的後續 click 零公開效果 |
| 觸控裝置上同一次觸控啟動兩次拖曳 | `pointerdown` 與 `touchstart` 各自註冊 | 以 `pointer_id` 去重，第二個事件只補充識別 |
| 第二根手指讓把手跳到另一處 | 所有移動事件都被視為當前手勢 | 只接受擁有手勢的指標，其餘忽略 |
| 放開事件被其他元素吃掉，把手卡在拖曳中 | 只依賴 `pointerup` 或 `mouseup` | 移動時發現按鍵已放開即主動結束，並以 `pointercancel`、`touchcancel` 與失焦補足 |
| 拖到捲動容器上，容器與預覽一起亂動 | 手勢與原生捲動同時被攔截 | 啟動前檢查捲動競爭，有可捲動餘裕即讓出並記錄 `YieldedToScroll` |
| 順序已經換了，應用的資料卻沒換 | 元件直接改寫內部樹或陣列 | 核心只交付提議，應用發布新快照後才改變公開畫面 |
| 應用延遲發布時，使用者看到半套順序 | 預覽與正式資料共用同一節點 | 預覽走獨立視覺，受控模式先恢復原順序，發布後才顯示新順序 |
| 樹節點拖到自己的子節點裡 | 只檢查目標是否存在，未檢查結構 | 來源自身、祖先與相鄰無意義位置由核心拒絕，不交給應用 |
| 拖曳中視窗縮放，指示器停在舊位置 | 座標只在啟動時量測一次 | 幾何版次前進即作廢舊判定，以新幾何重算 |
| 鍵盤使用者無法拖曳排序 | 只有指標入口 | 每種直接操作都有拾起、移動、放下、取消的鍵盤等效 |
| 讀屏只聽到「拖曳中」，不知道目標 | 沒有 live region(即時區域) 宣告 | 目標變化以 live region 宣告，把手與目標有角色、名稱與值 |
| 卸載的滑桿仍處理整頁滑鼠移動 | 監聽綁在 `window` 且未清理 | 卸載時釋放捕捉、監聽、預覽與父層 `dragging` 狀態 |
| 欄寬字串 `"120"` 被當成百分比 | 以字串型別推斷單位 | 像素與百分比使用帶單位型別，字串只在剖析邊界出現 |
| 步階 7 配上範圍 0 到 100 時末端亂跳 | 吸附只看 `round` | 範圍非步階整數倍時，前半吸附最後整步，後半吸附最大值 |
| 把 shadcn/ui 包裝層當成完整拖曳證據 | 實際行為位於 Radix 或 `react-resizable-panels` | 分開驗證包裝層、底層依賴與宿主能力 |

## 2. 範圍、非目標與五類操作

首版直接操作分成五類。`DragReorder`(拖曳排序)處理列表、表格列、欄與樹節點的順序變更。`ResizeHandle`(調整把手)處理欄寬、分割器與可拖曳面板。`Slider`(滑桿)處理單值與範圍值的連續輸入。`EdgeGesture`(邊緣手勢)處理抽屜、輪播與滑動刪除。`ExternalDrop`(外部拖放)處理來自其他應用或檔案系統的拖入。五類共用身分、門檻、捕捉、取消與終態，差異只在幾何與提交語義。

首版不包含多指捏合縮放、自由變形、跨視窗拖曳、跨程序拖曳、繪圖軟體式的精準筆壓曲線、拖曳時的多選群組、3D 物件操作與作業系統原生拖曳影像的客製。這些能力需要獨立契約，不可從本文件的 `ManipulationId` 與目標模型直接推斷已經支援。

## 3. 身分、版次與資料所有權

每次直接操作都建立 `ManipulationId`(操作識別)。識別在視窗內嚴格遞增且不回繞，舊操作的回呼、量測、指示器與提交一律零公開效果。操作的輸入身分沿用 `InputId` 與 `PointerSerial`，程式化操作（例如鍵盤或輔助技術觸發）的 `PointerSerial` 為 `None`。

| 欄位 | 責任 |
|---|---|
| `ManipulationId` | 單一手勢會話的身分，從按下到終態沿用，不同手勢不重用 |
| `DragSourceId` | 可拖曳來源的穩定身分，由 `CollectionId + RowKey + RowIncarnation`、`ColumnKey` 或 `PaneKey` 組成 |
| `DropTargetId` | 放置目標的穩定身分，與來源同一命名空間，不以索引或節點位址替代 |
| `PayloadHandle` | 應用擁有的酬載控制代碼，核心只轉交，不複製、不剖析、不序列化業務資料 |
| `GeometryRevision` | 來源、目標、容器、視口、縮放或字型度量改變時前進，舊判定作廢 |
| `CoordinateSpace` | 座標所屬空間，分為視窗、容器與預覽本地，跨空間換算須版次相符 |
| `ManipulationPolicy` | 門檻、命中區、邊緣區、軸鎖定、吸附與提交規則，屬於行為，不讀主題 |
| `DropProposal` | 凍結來源、目標、位置、幾何版次與操作識別的提議，應用據此發布新快照 |

`PayloadHandle` 只保證在單一操作期間有效。應用若需在操作結束後保留酬載，必須自行保存，核心不提供跨操作查詢。這讓核心不必理解業務資料，也避免把可變借用帶進鎖外回呼。

## 4. 直接操作狀態機

| 階段 | 公開效果 | 捕捉與監聽 | 失敗或取消 |
|---|---|---|---|
| `Idle` | 沒有預覽、指示器或 live region 訊息 | 不持有捕捉 | 終態 |
| `Pending` | 已記錄按下點與來源，尚未顯示任何拖曳視覺 | 不捕捉，只在來源節點等待 | 門檻前放開回到 `Idle`，原 click 照常 |
| `Active` | 門檻已過，預覽與指示器可見，`DragStarted` 已發 | 持有捕捉或視窗層級監聽 | Escape、取消、失焦或卸載進 `Cancelling` |
| `Dropping` | 放開已發生，正在判定目標與建立提議 | 仍持有捕捉直到提議交付 | 無有效目標進 `Cancelling` |
| `CommitPending` | 提議已交付，等待應用發布新快照 | 釋放捕捉，保留預覽或恢復原狀 | 應用拒絕或逾時進 `Cancelled`，舊提議零效果 |
| `Committed` | 應用已發布，公開畫面已切換 | 全部釋放 | 終態 |
| `Cancelled` | 預覽與指示器清除，畫面回到原狀 | 全部釋放 | 終態，`Cancelled` 帶原因 |
| `Rejected` | 啟動被拒絕，畫面不變 | 全部釋放 | 終態，不發 `DragStarted` |
| `Abandoned` | 操作無法完成交付，已清理 | 全部釋放 | 終態，僅供診斷 |

`Active` 階段只改預覽與指示器，不改任何正式資料。`Dropping` 階段才讀取目標幾何並建立 `DropProposal`。`CommitPending` 階段的核心不得假定應用一定會接受，也不得在回呼內遞迴分派。受控模式下，核心在 `Dropping` 時先恢復原順序，待應用發布後才顯示新順序。TDesign 的表格拖曳在 `onEnd` 先呼叫 `sort(lastRowList)` 恢復原始排序，等待外部資料變化，正是這種受控恢復。[TDesign Vue 表格拖曳](來源與證據.md#tdesign-vue-直接操作補充)

## 5. 啟動門檻、軸鎖定與輸入正規化

指標操作必須先經過 `Pending` 階段。位移超過 `DragThreshold` 才進入 `Active`。預設門檻為 3 個邏輯像素，可依輸入類型配置，觸控可高於滑鼠。Vuetify 的指標轉接器以 3 為門檻，MUI 的抽屜以 3 像素為方向不確定門檻，並以 4 像素區分軌道輕點與拖曳，這些都是同一類規則的上游實例。[Vuetify 拖曳來源](來源與證據.md#vuetify-直接操作補充) · [MUI 抽屜與滑桿](來源與證據.md#mui-直接操作補充)

輸入在進入核心前必須正規化為 `NormalizedPointer`。欄位包含 `pointer_id`、`kind`、`position`、`pressure`、`buttons`、`modifiers` 與 `time`。`kind` 分為 `Mouse`、`Touch`、`Pen` 與 `Programmatic`。觸控事件先取 `touches`，放開時改取 `changedTouches`。Ant Design Vue 的欄寬把手與 Naive UI 的滑桿都在計算前先正規化觸控點，TDesign 的滑桿把手則先以滑鼠屬性算出差值，之後才覆寫觸控座標而未重算，取樣檔案中的觸控路徑因此需依賴上層另行處理。Bricks 的規則是先正規化再計算，任何座標只計算一次。[Ant Design Vue 欄寬把手](來源與證據.md#ant-design-vue-直接操作補充) · [Naive UI 滑桿](來源與證據.md#naive-ui-直接操作補充) · [TDesign Vue 滑桿把手](來源與證據.md#tdesign-vue-直接操作補充)

軸鎖定在門檻判定時一次決定。水平位移大於垂直位移且超過門檻即鎖定水平，反之鎖定垂直。鎖定後只沿主軸位移，直到會話結束。MUI 抽屜以 `dx > dy && dx > UNCERTAINTY_THRESHOLD` 判定水平手勢，垂直位移先超過門檻則直接結束，Ant Design Mobile 的滑動刪除以 `axis: 'x'` 鎖定水平，輪播則依方向屬性切換 `axis`。[MUI 抽屜](來源與證據.md#mui-直接操作補充) · [Ant Design Mobile 手勢](來源與證據.md#ant-design-mobile-直接操作補充)

| 規則 | 固定語義 |
|---|---|
| 門檻前放開 | 回到 `Idle`，不發 `DragStarted`，後續 click 照常 |
| 門檻後放開於來源上 | 預覽清除，無目標則 `Cancelled`，click 零公開效果 |
| 非主要鍵按下 | `Rejected`，不得留下 `dragging` 類別或已量測的起始尺寸 |
| 同一 `pointer_id` 重複按下 | 只更新位置，不建立新 `ManipulationId` |
| 非擁有者的第二個指標 | 忽略其移動與放開 |
| 移動時 `buttons` 已為零 | 視為遺失的放開，主動結束並以最後位置提交 |
| 程式化操作 | 跳過門檻與軸鎖定，直接進入 `Active` |

## 6. 捕捉、所有權仲裁與捲動競爭

宿主支援指標捕捉時，核心在 `Active` 進入時要求捕捉，在離開 `Active` 時釋放。宿主不支援時，退回視窗層級監聽。兩種路徑都要處理遺失的放開事件。MUI 的滑桿在 `pointermove` 時檢查 `buttons === 0` 並主動結束，註解明確說明是為了其他元素吃掉 `pointerup` 的情形，並以 `try` 包住 `setPointerCapture`，因為合成事件或已釋放的指標會拋出例外。[MUI 滑桿](來源與證據.md#mui-直接操作補充)

單一視窗同時只有一個手勢擁有者。新手勢在 `Pending` 進入 `Active` 前，先向視窗仲裁者要求所有權。既有手勢仍在 `Active` 時，新手勢依 `OwnershipPolicy` 處理，預設為拒絕新手勢並保留既有手勢。Vuetify 與 MUI 都以模組級變數保證同時只有一個實例處理手勢，Ant Design Mobile 的輪播也以模組級 `currentUid` 做同樣限制。這些單例在多視窗 Rust 核心中不適用，Bricks 改為每視窗一個仲裁者。[Vuetify 拖曳來源](來源與證據.md#vuetify-直接操作補充) · [MUI 抽屜](來源與證據.md#mui-直接操作補充) · [Ant Design Mobile 輪播](來源與證據.md#ant-design-mobile-直接操作補充)

捲動競爭在門檻判定前檢查。核心沿觸控路徑收集可捲動容器，若任一容器在即將鎖定的方向上仍有捲動餘裕，手勢讓出給捲動，記錄 `YieldedToScroll` 並回到 `Idle`。MUI 抽屜的 `computeHasNativeHandler` 以 `scrollPosition`、`clientLength` 與 `scrollLength` 判定是否仍在起點或終點之間，是這條規則的直接參考。Vant 的滑動刪除在方向非水平時直接返回，讓垂直捲動通過，也是同一精神。[MUI 抽屜捲動讓出](來源與證據.md#mui-直接操作補充) · [Vant 滑動刪除](來源與證據.md#vant-weapp-直接操作補充)

## 7. 目標幾何、放置位置與指示器

放置目標以 `DropTargetId` 定址，幾何由宿主在 `GeometryRevision` 下提供。核心在每次移動時以正規化指標位置判定目標與位置，一次移動最多對一個目標發出 `DragOverChanged`。位置分為 `Before`、`Inside` 與 `After`。列表與表格列以目標中心或四分位判定，樹節點以四分之一與四分之三高度判定前、內、後。Element Plus 的樹在 `allowDrop` 允許不同組合時動態調整 `prevPercent` 與 `nextPercent`，只有前後時用 0.45 與 0.55，只有前時用 1，只有後時用 0。[Element Plus 樹拖曳](來源與證據.md#element-plus-直接操作補充)

| 判定方式 | 適用 | 規則 |
|---|---|---|
| 中心二分 | 單層列表、表格列 | 指標在目標中心之前為 `Before`，之後為 `After` |
| 四分位 | 樹節點、含 `Inside` 的列表 | 上四分之一 `Before`，下四分之一 `After`，中間 `Inside` |
| 依允許組合調整 | 部分位置被拒絕的樹 | 只有前時 `Before` 佔滿，只有後時 `After` 佔滿，前後都有時各佔一半 |
| 就近把手 | 範圍滑桿的軌道點擊 | 選距離最近者，等距時沿移動方向選 |
| 中點二分 | 範圍滑桿的軌道點擊 | Ant Design Mobile 以兩把手中點決定移動哪一個，Bricks 預設用就近把手 |

結構合法性由核心檢查，不交給應用。來源等於目標、目標是來源的祖先、目標是來源的子節點、目標是來源的前一個兄弟且位置為 `After`、目標是來源的後一個兄弟且位置為 `Before`，都必須拒絕。Element Plus 的樹在 `treeNodeDragOver` 中逐一排除這些情形，並在 `allowDrop` 回傳全部拒絕時把 `dropNode` 重設為 `null`。[Element Plus 樹拖曳](來源與證據.md#element-plus-直接操作補充)

放置指示器的幾何由核心計算，以 `IndicatorGeometry` 交付，宿主只負責繪製。指示器分為線與框，`Before` 與 `After` 用線，`Inside` 用框。樹的指示器需對齊展開圖示並考慮層級縮排與容器捲動。Ant Design 與 Ant Design Vue 的 `dropIndicator` 以 `dropLevelOffset * indent` 表達層級位移，並依文字方向決定從左或右起算。[Ant Design 樹指示器](來源與證據.md#ant-design-直接操作補充) · [Ant Design Vue 樹指示器](來源與證據.md#ant-design-vue-直接操作補充)

## 8. 自動捲動

指標進入捲動容器的邊緣區後，核心以有界速度要求容器捲動。邊緣區預設為容器邊界內 32 個邏輯像素，速度依進入深度線性增加，上限為每秒 1200 個邏輯像素。離開邊緣區、會話結束或容器卸載即停止。自動捲動造成的內容位移會推進 `GeometryRevision`，核心據此重算目標，但每次捲動最多觸發一次目標重判，不得形成捲動與重判互相驅動的循環。Ant Design Mobile 的輪播在拖曳中每次都呼叫 `getSlidePixels` 重新量測軌道，MUI 的滑桿在每次移動時 `resetSize`，TDesign 與 Element UI 的滑桿也有同樣行為，這些都是 Bricks 要避免的熱路徑重量測。[Ant Design Mobile 輪播](來源與證據.md#ant-design-mobile-直接操作補充) · [MUI 滑桿](來源與證據.md#mui-直接操作補充) · [TDesign Vue 滑桿把手](來源與證據.md#tdesign-vue-直接操作補充) · [Element UI 滑桿把手](來源與證據.md#element-ui-直接操作補充)

## 9. 鍵盤、讀屏與焦點

每種直接操作都有鍵盤等效。拖曳排序採拾起、移動、放下、取消四步。來源聚焦後按 Space 或 Enter 拾起，方向鍵依容器方向移動提議位置，再按 Space 或 Enter 放下，Escape 取消並回到來源。拾起後焦點留在來源，提議位置以 live region 宣告，不隨指示器跳動。分割器把手以方向鍵調整一次一個步階，Enter 或方向鍵觸發收合與恢復。Ant Design 的分割器把手具有 `role="separator"`、方向、目前值、最小值、最大值與收合按鈕的 Enter 與 Space 操作，是這組規則最完整的上游參考。[Ant Design 分割器](來源與證據.md#ant-design-直接操作補充)

滑桿的鍵盤規則沿用 MUI 與 Element Plus 的覆蓋面。方向鍵移動一個步階，PageUp 與 PageDown 移動四個步階，Home 與 End 跳到最小與最大值，Shift 加方向鍵移動 `ShiftStep`。只有已處理的按鍵才呼叫 `preventDefault`，Tab 與其他導覽鍵保留預設行為。Element Plus 的 `onKeyDown` 以 `isPreventDefault` 旗標只在已知按鍵時阻止預設，TDesign 的滑桿把手則在判斷按鍵前無條件 `preventDefault`，取樣檔案中會一併阻斷 Tab 等非方向鍵的預設行為。[Element Plus 滑桿](來源與證據.md#element-plus-直接操作補充) · [TDesign Vue 滑桿把手](來源與證據.md#tdesign-vue-直接操作補充) · [MUI 滑桿](來源與證據.md#mui-直接操作補充)

讀屏角色與屬性如下。拖曳來源在 `Active` 時標記 `aria-grabbed`，現代輔助技術改以 `aria-pressed` 或 live region 表達拾起狀態時，宿主依能力選擇。放置目標在 `DragOverChanged` 時以 live region 宣告「移至某項之前」、「進入某項」或「移至某項之後」。滑桿把手使用 `role="slider"`、`aria-valuemin`、`aria-valuemax`、`aria-valuenow`、`aria-valuetext` 與 `aria-orientation`。分割器把手使用 `role="separator"`、`aria-valuenow`、`aria-valuemin`、`aria-valuemax`、`aria-orientation` 與 `aria-expanded`。Naive UI 的滑桿把手、Ant Design Vue 的把手與 MUI 的隱藏輸入都提供這組屬性的上游實例。[Naive UI 滑桿](來源與證據.md#naive-ui-直接操作補充) · [Ant Design Vue 把手](來源與證據.md#ant-design-vue-直接操作補充) · [MUI 滑桿](來源與證據.md#mui-直接操作補充)

焦點規則與彈層契約一致。指標驅動的聚焦不顯示 focus ring，鍵盤驅動才顯示。Ant Design Vue 的把手以 `clickFocused` 區分兩種聚焦，MUI 則把 `focusVisible` 選項傳入 `focus`，兩者都是 Bricks 要在宿主層封裝的能力。[Ant Design Vue 把手](來源與證據.md#ant-design-vue-直接操作補充) · [MUI 滑桿](來源與證據.md#mui-直接操作補充)

## 10. 取消、強制卸載與資源釋放

取消只有一條路徑。Escape、`pointercancel`、`touchcancel`、視窗失焦、宿主明確要求、來源卸載與目標全部失效，都產生帶原因的 `Cancel`。核心依序清除指示器、移除預覽、釋放捕捉、移除監聽、回復游標、清除選取範圍、通知父元件 `dragging` 為假，最後進入 `Cancelled`。取消不建立 `DropProposal`，也不發任何提交事件。Vant 的滑桿把 `touchcancel` 綁到與 `touchend` 相同的處理器，是取消與結束共用清理路徑的實例。[Vant 滑桿](來源與證據.md#vant-weapp-直接操作補充)

強制卸載由核心主動處理，不依賴應用記得呼叫。來源、目標或所屬容器卸載時，核心立即取消該操作，並釋放所有屬於該掛載的捕捉與監聽。Element Plus 的滑桿把手在 `onBeforeUnmount` 清除計時器、移除視窗監聽、重設父滑桿的 `dragging`，註解明確指出中斷的拖曳永遠不會到 `onDragEnd`，而卡住的 `dragging` 會讓父滑桿忽略之後的軌道點擊。Naive UI 的欄寬把手也在 `onBeforeUnmount` 移除視窗監聽。[Element Plus 滑桿](來源與證據.md#element-plus-直接操作補充) · [Naive UI 欄寬把手](來源與證據.md#naive-ui-直接操作補充)

| 釋放項目 | 責任 | 遺漏時的症狀 |
|---|---|---|
| 指標捕捉 | 宿主在離開 `Active` 時釋放 | 後續點擊落在錯誤元素 |
| 視窗層級監聽 | 核心在終態移除 | 整頁移動持續觸發已卸載的處理器 |
| 預覽節點 | 核心在終態移除 | 殘留的半透明複本 |
| 游標與選取 | 核心還原進入前的值 | 游標卡在調整形狀，文字被選取 |
| 父元件 `dragging` | 核心在終態設為假 | 軌道點擊被忽略 |
| 自動捲動 | 核心在離開邊緣區或終態停止 | 容器持續捲動 |
| Live region | 核心在終態清空 | 讀屏重複朗讀舊目標 |
| 幾何快取 | 核心在 `GeometryRevision` 前進時失效 | 指示器停在舊位置 |

還原游標與選取時，核心保存進入前的值並還原，不寫死為 `default` 或 `null`。TDesign 的欄寬調整保存 `document.onselectstart` 與 `ondragstart` 的原值並在結束時恢復，Element UI 則直接設為 `null`，Arco Design React 的分割群組把游標寫死為 `default`。Bricks 採用保存與還原。[TDesign Vue 欄寬](來源與證據.md#tdesign-vue-直接操作補充) · [Element UI 欄寬](來源與證據.md#element-ui-直接操作補充) · [Arco Design React 分割群組](來源與證據.md#arco-design-react-直接操作補充)

## 11. 預覽與提交分離

預覽只是視覺。核心在 `Active` 時以來源節點的快照建立預覽，預覽移除所有 `id`、設為 `aria-hidden`、停用指標事件，並攜帶來源作用域的主題、文字方向與文字色。預覽不進入輔助樹，不接收焦點，不參與命中判定。Vuetify 的 `createPreview` 完整示範了這組規則，包含移除子節點 `id`、設定 `aria-hidden`、停用 `pointerEvents`、複製主題與方向標記，以及背景透明時改用表面色。[Vuetify 拖曳來源](來源與證據.md#vuetify-直接操作補充)

提交分為兩個獨立事件。`DropAccepted`(放置已接受)表示核心已找到合法目標並建立 `DropProposal`，`Committed`(已提交)表示應用已接受提議並發布新快照。兩者之間應用可以拒絕、延遲或改寫。Vuetify 的放置區在呼叫目標的 `drop` 回呼前先把 `dropped` 設為 `true`，因此 `onEnd` 收到的 `dropped` 只能表示放置曾被接受，不能表示業務資料已成功提交。Bricks 把這兩個語義拆成不同事件。[Vuetify 放置區](來源與證據.md#vuetify-直接操作補充)

| 事件 | 觸發時機 | 攜帶 | 應用責任 |
|---|---|---|---|
| `DragStarted` | 進入 `Active` | `ManipulationId`、`DragSourceId`、`PayloadHandle` | 可記錄狀態，不得改變資料 |
| `DragOverChanged` | 目標或位置改變 | `ManipulationId`、`Option<DropTargetId>`、`DropPosition`、`IndicatorGeometry` | 可更新輔助宣告，不得改變資料 |
| `DropAccepted` | 放開且有合法目標 | `DropProposal` | 決定是否接受，接受則發布新快照 |
| `Committed` | 應用發布後 | `ManipulationId`、新快照識別 | 清理草稿，舊提議作廢 |
| `Cancelled` | 任何取消路徑 | `ManipulationId`、`CancelReason` | 清理草稿，資料不變 |
| `Rejected` | 啟動被拒絕 | `ManipulationId`、`RejectReason` | 不需動作 |

受控模式下，核心在 `DropAccepted` 前先恢復原順序，應用發布後才顯示新順序。非受控模式下，核心可在本地建立候選順序，但仍以 `DropProposal` 交付，應用可在 `Committed` 前覆寫。兩種模式都不允許核心直接改寫應用擁有的集合。

## 12. 欄寬調整

欄寬以 `ColumnKey` 定址。最小與最大寬度使用 `SizeValue`(尺寸值)帶單位型別，分為 `Pixels` 與 `Percent`，字串只在主題與設定檔的剖析邊界出現。Arco Design React 的分割面板以 `typeof size === 'string'` 判定像素模式，Element Plus 的分割器則明確區分百分比與像素字串，Bricks 採用帶單位型別而不以字串型別隱含單位。[Arco Design React 分割面板](來源與證據.md#arco-design-react-直接操作補充) · [Element Plus 分割器](來源與證據.md#element-plus-直接操作補充)

拖曳中只更新代理線，放開才寫入欄寬。Element UI 與 TDesign 的表格都在移動時只動 `resizeProxy` 或 `resizeLine`，放開時才更新欄寬並重排。Bricks 沿用這種延遲提交，但代理線幾何由核心以 `IndicatorGeometry` 交付。[Element UI 欄寬](來源與證據.md#element-ui-直接操作補充) · [TDesign Vue 欄寬](來源與證據.md#tdesign-vue-直接操作補充)

相鄰欄的約束由 `ResizeMode` 決定。`ShiftNeighbour` 保持相鄰兩欄總和不變，適用於表格未超出容器的情形。`GrowTotal` 只改當前欄並改變表格總寬，適用於已有橫向捲軸的情形。`FixedNeighbour` 不允許超過相鄰欄的最小寬。TDesign 的表格在註解中明確區分「表格未超出時為相鄰調整」與「已超出時改當前列與總寬」，並在拖曳結束時依 `isWidthOverflow` 決定是否調整相鄰欄。[TDesign Vue 欄寬](來源與證據.md#tdesign-vue-直接操作補充)

| 規則 | 固定語義 |
|---|---|
| 命中區 | 距欄右邊界 8 個邏輯像素內顯示調整游標，欄寬需大於 12 邏輯像素 |
| 可調整資格 | 不可調整的欄不顯示游標，依政策跳過或阻止 |
| 多級表頭 | 只有葉子欄可調整 |
| 固定欄 | 右側固定欄作用中時，拖曳方向與受影響欄依固定側反轉 |
| 最小寬 | 取欄位 `min_width` 與表格預設的較大者，不寫死單一常數 |
| 總寬 | 代理線位置 clamp 在最小與最大之間，無上限時不 clamp 上界 |
| 提交 | 放開時寫入並重排，移動中不重排 |
| 回呼 | `ColumnResized` 攜帶新寬、舊寬、欄鍵與 `ManipulationId`，不攜帶滑鼠事件 |

## 13. 分割器

分割器以 `PaneKey` 定址，把手以 `SeparatorKey` 定址。拖曳只影響把手兩側的面板，兩面板總和不變。最小與最大值先各自換算為比例，再依「最小值優先於最大值」傳播約束。Arco Design React 的 `getMinAndMax` 先取兩面板的 `min` 與 `max`，再以 `totalOffset - nextMax` 抬高 `currentMin`、以 `totalOffset - nextMin` 壓低 `currentMax`，並回頭壓低 `nextMax`。[Arco Design React 分割群組](來源與證據.md#arco-design-react-直接操作補充)

把手與面板的尺寸需扣除把手寬度。Arco Design React 的 `getPaneSize` 扣除前後觸發器的寬度，`split.tsx` 則扣除半個把手寬度。Bricks 的規則是面板可用空間等於容器空間減去所有把手佔位，把手佔位由宿主量測並綁定 `GeometryRevision`。[Arco Design React 分割面板](來源與證據.md#arco-design-react-直接操作補充)

| 模式 | 移動中 | 放開時 | 適用 |
|---|---|---|---|
| `Immediate` | 直接寫入面板尺寸並重排 | 最後一次寫入 | 桌面、效能足夠 |
| `Lazy` | 只更新代理線或偏移 | 一次寫入面板尺寸 | 面板內容重排成本高 |

Ant Design 的分割器同時提供 lazy 預覽與立即更新兩種模式，Element Plus 的分割器在移動期間只更新偏移，結束才寫面板尺寸，並在 `lazy` 改變時補送合成 `mouseup` 結束舊操作。Bricks 不依賴合成輸入，模式改變一律走明確的 `Cancel` 再以新模式重新開始。[Ant Design 分割器](來源與證據.md#ant-design-直接操作補充) · [Element Plus 分割器](來源與證據.md#element-plus-直接操作補充)

收合與恢復有固定規則。收合時保存被收合面板的舊尺寸，恢復時先檢查當前限制是否仍允許舊尺寸，不允許時分配可用空間。Ant Design 的 `useResize` 在多個把手重疊時依首次非零偏移確認實際調整的面板，負向移動會向前尋找可調整面板，最小與最大值同時約束相鄰兩面板。[Ant Design 分割器](來源與證據.md#ant-design-直接操作補充)

多面板以穩定 `PaneKey` 與 `SeparatorKey` 定址，不以索引為鍵。Arco Design React 的分割群組以 `key={index}` 渲染面板，並以 `JSON.stringify(panes.map(item => item.size))` 作為重算依賴，面板重排或尺寸屬性變化會重置所有偏移。Bricks 的規則是每個面板與把手各自持有偏移，屬性變化只影響明確指定的面板，除非應用要求整組重設。[Arco Design React 分割群組](來源與證據.md#arco-design-react-直接操作補充)

## 14. 滑桿

滑桿以 `SliderId + ThumbIndex` 定址。單值滑桿只有一個把手，範圍滑桿有兩個。拖曳開始時快取軌道幾何，之後只在 `GeometryRevision` 前進時重量測。把手命中區以實際尺寸與 24 邏輯像素的較大者計算，粗步階時以未吸附的原始值判定是否落在兩把手之間。MUI 的 `MIN_THUMB_HIT_SIZE_PX` 與 `isOnThumb` 是這組規則的直接參考。[MUI 滑桿](來源與證據.md#mui-直接操作補充)

值的吸附依下列順序。先 clamp 到 `[min, max]`，再依 `step` 吸附，最後若設有 `marks` 且政策為 `MarksPreferred`，則在步階點與標記點中選最近者。鍵盤步進時帶方向旗標，確保值一定會改變，避免停在標記點上不動。Naive UI 的 `sanitizeValue` 以 `stepBuffer` 傳遞方向並讓標記優先，是這組規則的上游實例。[Naive UI 滑桿](來源與證據.md#naive-ui-直接操作補充)

範圍非步階整數倍時，吸附規則固定。令 `full_steps = floor((max - min) / step)`，`full_range = full_steps * step`，前 `full_range` 的區間吸附到整步，之後以 `full_range + (range - full_range) / 2` 為界，前半吸附到 `min + full_range`，後半吸附到 `max`。Element Plus 的 `setPosition` 明確實作了這段邏輯。[Element Plus 滑桿](來源與證據.md#element-plus-直接操作補充)

範圍滑桿的把手互換由 `RangeSwap` 決定。`Allow` 允許兩把手交越並交換索引，Vant 的 `handleOverlap` 在左值大於右值時反轉。`Forbid` 把新值夾在相鄰把手之間，MUI 的 `disableSwap` 以相鄰值 clamp。`Forbid` 模式下拖曳中的把手索引固定，不隨值交換。[Vant 滑桿](來源與證據.md#vant-weapp-直接操作補充) · [MUI 滑桿](來源與證據.md#mui-直接操作補充)

| 輸入 | 規則 |
|---|---|
| 軌道點擊 | 就近把手優先，等距時沿移動方向選，點擊後焦點移到把手 |
| 把手拖曳 | 以起始值加位移比例計算，不以絕對座標反推 |
| 方向鍵 | 一個步階，`reverse` 與 RTL 決定方向 |
| PageUp 與 PageDown | 四個步階或四個標記點 |
| Home 與 End | 最小與最大值 |
| Shift 加方向鍵 | `ShiftStep`，未設定時退回一個步階 |
| 觸控捲動 | 滑桿區域 `touch-action: none`，避免拖曳時頁面捲動 |
| 失焦 | 進行中的拖曳取消 |

## 15. 邊緣手勢與輪播

邊緣手勢的提交採「位移比例 + 速度」雙條件。放開時計算 `translate_ratio = current_translate / max_translate`，若速度絕對值超過 `min_fling_velocity`，或比例超過 `hysteresis`，則提交，否則回彈。速度以低通濾波平滑，`velocity = velocity * 0.4 + sample * 0.6`。MUI 的抽屜是這組規則的完整實例，並在速度足夠時依剩餘距離與速度計算轉場時長，讓動畫速度匹配手勢速度。[MUI 抽屜](來源與證據.md#mui-直接操作補充)

Vant 的滑動刪除以 30% 為展開門檻，Ant Design Mobile 的滑動操作以 `offset + velocity * direction * 50` 投影位置並吸附到左、關、右三個停靠點。兩者都沒有速度門檻，Bricks 預設同時提供比例與速度兩種條件，讓應用依裝置選擇。[Vant 滑動刪除](來源與證據.md#vant-weapp-直接操作補充) · [Ant Design Mobile 滑動操作](來源與證據.md#ant-design-mobile-直接操作補充)

輪播的索引變更帶 `IndexChangeSource`，分為 `Gesture`、`Auto` 與 `Resize`。手勢放開時以 `velocity * 2000 * direction` 投影，並把目標索引夾在 `floor(offset / slide)` 與其加一之間，確保一次手勢最多移動一頁。Ant Design Mobile 的輪播定義了 `SwiperIndexChangeSource = 'auto' | 'swipe' | 'resize'` 並實作了這段投影，Bricks 沿用其語義。[Ant Design Mobile 輪播](來源與證據.md#ant-design-mobile-直接操作補充)

展開中的滑動項目應互斥。開始拖曳新項目時，其他已展開項目自動關閉。Vant 以模組級陣列記錄所有實例並在拖曳時關閉其他項目，Bricks 改為由視窗仲裁者維護已展開集合。[Vant 滑動刪除](來源與證據.md#vant-weapp-直接操作補充)

## 16. 外部檔案拖放

外部拖放只有 `DragOver` 與 `Drop` 兩個狀態。它沒有內部預覽、沒有穩定鍵、沒有放置位置，也不需要 `PayloadHandle`。宿主在 `dragover` 時提供游標下的位置與修飾鍵，在 `drop` 時提供檔案清單或資料類型清單。核心只轉交，不讀取檔案內容，不判斷檔案類型是否可接受。Element UI 的上傳拖曳區在 `onDrop` 依 `accept` 過濾副檔名、`type/*` 與完整 MIME 類型，這屬於應用政策，Bricks 以 `accept` 回呼交給應用。[Element UI 上傳拖曳](來源與證據.md#element-ui-直接操作補充)

| 規則 | 固定語義 |
|---|---|
| 停用 | 停用時 `dragover` 不改變樣式，`drop` 不交付 |
| 離開 | `dragleave` 清除 `dragover` 樣式，不留殘留 |
| 類型 | 宿主提供 MIME 類型與副檔名，核心原樣轉交 |
| 內容 | 核心不開檔，應用自行讀取 |
| 座標 | 交付視窗與容器座標，供應用決定放置位置 |
| 多視窗 | 拖出視窗後原視窗收到 `DragLeft`，進入另一視窗由該視窗仲裁 |

## 17. 視覺部位與主題邊界

直接操作的視覺部位分為來源、預覽、指示器、把手、游標與回饋文字。`StylePatch` 只能改這些部位的外觀，不能改門檻、資格、吸附、軸鎖定、提交語義或輔助宣告。門檻、命中區、邊緣區、自動捲動速度與步階屬於 `ManipulationPolicy`，不讀主題。只有邏輯像素到實際像素的換算讀取與 `EnvironmentRevision` 綁定的顯示比例。

| 部位 | 主題可改 | 主題不可改 |
|---|---|---|
| 來源 | 拖曳中透明度、邊框、陰影 | 是否可拖曳、何時啟動 |
| 預覽 | 縮放、圓角、陰影、浮層層級 | 預覽是否進輔助樹、是否可被點擊 |
| 指示器 | 線寬、顏色、圓角、偏移 | 指示器幾何、何時顯示 |
| 把手 | 尺寸、形狀、游標、焦點環 | 命中區最小值、鍵盤步階 |
| 游標 | 各階段的游標形狀 | 何時切換游標 |
| 回饋文字 | 字級、顏色、內容格式 | 宣告時機與對象 |

shadcn/ui 的把手以 `aria-[orientation=vertical]` 與 `data-[orientation=vertical]` 驅動方向樣式，並以 `focus-visible:ring` 顯示鍵盤焦點，這與 Bricks 以語義狀態驅動樣式的方向一致。shadcn/ui 的拖曳與滑桿行為分別委派給 `react-resizable-panels` 與 Radix，包裝層本身不是行為證據。[shadcn/ui 把手與滑桿](來源與證據.md#shadcnui-直接操作補充)

## 18. 公開 Rust 型別增補

以下型別沿用既有 `IntentSink`、`InputId`、`PointerSerial`、`GeometryRevision`、`RowKey`、`RowIncarnation`、`ColumnKey` 與 `PaneKey`。所有借用只在回呼期間有效，接收者不得保留。

```rust
/// 直接操作的穩定識別，在單一視窗內嚴格遞增且不回繞。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ManipulationId(pub(crate) u64);

/// 正規化後的指標輸入，滑鼠、觸控、筆與程式化操作共用同一型別。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NormalizedPointer {
    /// 宿主配置的指標識別，同一物理手指或滑鼠在整個會話中沿用。
    pub pointer_id: PointerSerial,
    /// 輸入種類，決定門檻與是否需要去重。
    pub kind: PointerKind,
    /// 所屬座標空間，換算前必須核對幾何版次。
    pub space: CoordinateSpace,
    /// 邏輯像素座標。
    pub position: LogicalPoint,
    /// 壓力，範圍 0 到 1，滑鼠固定為 0。
    pub pressure: f32,
    /// 目前按下的鍵位元組，用來偵測遺失的放開事件。
    pub buttons: u8,
    /// 修飾鍵狀態。
    pub modifiers: Modifiers,
}

/// 放置位置，Before 與 After 以線指示，Inside 以框指示。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropPosition {
    /// 放在目標之前。
    Before,
    /// 放進目標內部。
    Inside,
    /// 放在目標之後。
    After,
}

/// 拖曳排序的提議，凍結來源、目標、位置與幾何版次。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DropProposal {
    /// 本次操作識別。
    pub manipulation: ManipulationId,
    /// 來源的穩定身分。
    pub source: DragSourceId,
    /// 目標的穩定身分，外部拖放時為 None。
    pub target: Option<DropTargetId>,
    /// 放置位置。
    pub position: DropPosition,
    /// 建立提議時的幾何版次，過期即不可交付。
    pub geometry: GeometryRevision,
    /// 應用擁有的酬載控制代碼，只在本次操作期間有效。
    pub payload: PayloadHandle,
}

/// 直接操作的唯一終態。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ManipulationOutcome {
    /// 應用已接受並發布。
    Committed,
    /// 使用者或系統取消。
    Cancelled(CancelReason),
    /// 啟動被拒絕。
    Rejected(RejectReason),
    /// 提議無法交付，已清理。
    Abandoned,
}

/// 直接操作的政策，屬於行為而非主題。
#[derive(Clone, Debug, PartialEq)]
pub struct ManipulationPolicy {
    /// 指標啟動門檻，單位為邏輯像素。
    pub drag_threshold: f32,
    /// 觸控啟動門檻，未設定時沿用 drag_threshold。
    pub touch_threshold: Option<f32>,
    /// 把手最小命中尺寸。
    pub min_hit_size: f32,
    /// 自動捲動邊緣區寬度。
    pub scroll_edge: f32,
    /// 自動捲動速度上限，單位為每秒邏輯像素。
    pub scroll_max_speed: f32,
    /// 捲動讓出政策。
    pub scroll_yield: ScrollYield,
    /// 手勢擁有權政策。
    pub ownership: OwnershipPolicy,
    /// 範圍滑桿把手互換政策。
    pub range_swap: RangeSwap,
    /// 邊緣手勢的遲滯比例。
    pub hysteresis: f32,
    /// 邊緣手勢的最小甩動速度。
    pub min_fling_velocity: f32,
}
```

`DragSourceId` 與 `DropTargetId` 是列舉，分別涵蓋列表列、欄、樹節點、面板與把手。兩者不共享命名空間，不可互轉。`PayloadHandle` 只含 `ManipulationId` 與應用配置的索引，核心不解析其內容。

```rust
/// 可拖曳來源的穩定身分。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum DragSourceId {
    /// 資料列表的一列。
    Row { collection: CollectionId, key: RowKey, incarnation: RowIncarnation },
    /// 表格的一欄。
    Column { table: TableId, key: ColumnKey },
    /// 樹的一個節點。
    TreeNode { tree: TreeId, key: NodeKey },
    /// 分割器的一個面板。
    Pane { group: PaneGroupId, key: PaneKey },
}

/// 放置目標的穩定身分。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum DropTargetId {
    /// 資料列表的一列。
    Row { collection: CollectionId, key: RowKey, incarnation: RowIncarnation },
    /// 樹的一個節點。
    TreeNode { tree: TreeId, key: NodeKey },
    /// 分割器的把手。
    Separator { group: PaneGroupId, key: SeparatorKey },
}

/// 應用擁有的酬載控制代碼。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PayloadHandle {
    /// 所屬操作識別，操作結束即失效。
    pub manipulation: ManipulationId,
    /// 應用配置的索引，核心不解析。
    pub index: u32,
}
```

## 19. 宿主與 Tauri 映射

| 能力 | egui | iced | GPUI | GTK4 | Tauri |
|---|---|---|---|---|---|
| 指標捕捉 | 以視窗層級事件模擬，框架本身以立即模式持有輸入 | 以視窗層級事件模擬，需自行追蹤 `pointer_id` | 以視窗層級事件與 `pointer_id` 追蹤 | 原生 `grab` 與 `EventControllerMotion` | 頁面端 `setPointerCapture`，失敗時退回文件層級監聽 |
| 觸控與手勢 | 依平台事件，需自行去重 | 依平台事件，需自行去重 | 依平台事件，需自行去重 | `GestureDrag`、`GestureSwipe` 與 `EventControllerScroll` | 頁面端 Pointer Events 與 Touch Events |
| 自動捲動 | 由 Bricks 驅動捲動區域 | 由 Bricks 驅動捲動區域 | 由 Bricks 驅動捲動區域 | 可用 `scrolled_window` 動畫，Bricks 仍以有界速度驅動 | 頁面端 `scrollBy`，Bricks 節流 |
| 預覽繪製 | Bricks 在最上層繪製 | Bricks 在最上層繪製 | Bricks 在最上層繪製 | 另建 `Overlay` 節點 | 頁面端另建預覽節點 |
| 讀屏 | 依 egui 無障礙進度，未支援即降級 | 依 iced 無障礙進度，未支援即降級 | 依 GPUI 無障礙進度，未支援即降級 | 原生 AT-SPI(輔助技術服務協定) | 頁面端 ARIA |
| 拖曳影像 | 自繪 | 自繪 | 自繪 | 可用 `DragIcon`，Bricks 預設自繪以保持一致 | 頁面端 `setDragImage` 不用，Bricks 自繪預覽 |

Tauri 的拖曳預覽與指示器若由頁面端繪製，每個繪製指令都綁 `PublicationId` 與 `ManipulationId`。重載進 `Recovering` 時取消進行中的操作，舊 `ManipulationId` 的繪製指令零效果。原生端擁有門檻、資格與幾何判定，頁面端只轉發指標與繪製，不在頁面端重算提交語義。

## 20. 安全、配額與成本

| 議題 | 規則 |
|---|---|
| 識別耗盡 | `ManipulationId`、`PointerSerial`、`DropTargetId` 任一耗盡時拒絕新操作，既有取消與清理仍可用 |
| 酬載邊界 | `PayloadHandle` 不含位址、不序列化、不跨程序，應用不得把指標或可變借用塞進控制代碼 |
| 幾何配額 | 單次操作最多量測來源一次、目標每次移動一次，`GeometryRevision` 前進時重量測一次 |
| 捲動配額 | 自動捲動每幀最多一次 `scrollBy`，每秒最多重判目標 60 次 |
| 熱路徑 | `Active` 階段的移動處理不配置，預覽與指示器幾何以預先配置的緩衝重複使用 |
| 重入 | 應用回呼在內部鎖外執行，回呼內不得遞迴分派直接操作意圖 |
| 逾時 | `CommitPending` 預設 5 秒未發布即 `Cancelled`，應用可延長，不可無限等待 |
| 診斷 | 終態、原因、目標數與量測次數可查詢，不記錄酬載內容 |

0GC(零垃圾回收) 只涵蓋 `Active` 階段的核心路徑，不擴大為宿主、應用回呼或頁面端的保證。P99(第 99 百分位) 2 ms 與 60 Hz 幀預算仍是待驗收目標，量測終點為 `IntentSink::dispatch` 入口。

## 21. 跨庫原始碼對照

下表只列本輪 54 個取樣檔的觀察。未取樣的功能一律保留為未驗證，單一檔案的行為不可擴大為整套函式庫的結論。

| 函式庫 | 取樣對象 | 啟動與捕捉 | 鍵盤與讀屏 | 提交與取消 | 值得借鑒 |
|---|---|---|---|---|---|
| Ant Design Vue | 表格欄寬把手、樹指示器、滑桿把手 | 左鍵檢查、`documentElement` 監聽、`raf` 合併更新 | 把手有 `role="slider"` 與完整 ARIA 值，把手以 `clickFocused` 區分聚焦來源，欄寬把手無鍵盤 | 把手吞噬 click 而非時間延遲，`onUnmounted` 清理 | 以 capture 階段攔截點擊、`focusVisible` 手動實作 |
| Element UI | 表格欄寬、顏色選擇器拖曳、滑桿把手、上傳拖曳 | `document` 監聽，模組級 `isDragging` 單例 | 方向鍵以 Vue 修飾符只在匹配鍵阻止預設，無 ARIA | `setTimeout(0)` 壓制 click，`onselectstart` 設 `null` 不還原 | 上傳拖曳的 `accept` 過濾政策 |
| Naive UI | 欄寬把手、滑桿、上傳拖曳 | `alreadyStarted` 防重複註冊，位移量交付 | `role="slider"` 與完整 ARIA，`keyboard` 開關，失焦取消拖曳 | `onBeforeUnmount` 清理，`stopDragging` 冪等 | 輸入先正規化、`stepBuffer` 方向步進、ARIA 最完整 |
| Arco Design Vue | 欄寬、表格拖曳、樹拖曳、分割盒 | 滑鼠為主，`throttleByRaf` 節流，結束時取消 | 取樣檔未見鍵盤入口 | 以 `sourceKey`、`sourcePath`、`targetPath` 識別，`effectAllowed` 與 `dropEffect` | 樹以四分之一與四分之三判定，欄寬最小值 40 |
| TDesign Vue | 欄寬、表格拖曳、樹拖曳、滑桿把手 | `document` 監聽， sortablejs 委派，`setTimeout(60)` 等待 DOM | 滑桿把手有方向鍵但無條件 `preventDefault`，無 ARIA | 受控模式先 `sort(lastRowList)` 恢復，等待外部資料 | 受控恢復、保存並還原 `onselectstart`、欄寬依溢出切換模式 |
| Vuetify | 拖曳來源、放置區、視窗 resize 指令、滑桿 | `PointerAdapter` 門檻 3，`pointer` 與 `keyboard` 兩種來源，Escape 取消 | 來源型別含 `keyboard`，預覽 `aria-hidden` | `dropped` 先於 `drop` 回呼設定，`suppressClick` 用 capture 加 timeout | 預覽快照、來源與目標資格分離、位置含 `clientLeft` 與 `scrollLeft` |
| Ant Design | 分割器、樹指示器、上傳拖曳 | 雙擊時間差避免誤啟動，單點觸控，`touchcancel`，lazy 與立即兩種模式 | `role="separator"`、方向、值、收合按鈕 Enter 與 Space | 收合保存舊尺寸，恢復前檢查限制 | 重疊把手依首次非零偏移確認，負向移動向前尋找 |
| MUI | 滑桿、抽屜、範圍拖曳 | `activePointerIdRef` 追蹤擁有者，`buttons === 0` 補遺失放開，`setPointerCapture` 包 `try` | 隱藏 `input[type=range]`，方向鍵、PageUp/Down、Home/End、Shift 大步、RTL | `onChange` 與 `onChangeCommitted` 分開，速度低通濾波，比例加速度雙條件 | 3 像素不確定門檻、4 像素輕點門檻、24 像素最小命中、捲動讓出 |
| Arco Design React | 拖曳排序、分割面板與群組、把手 | 以索引計算前後，原生 HTML Drag and Drop，目標中心判定 | 取樣檔未見鍵盤入口，把手有 ResizeObserver | `onMoving` 每次移動都發布，`cursor` 寫死 `default` | 約束傳播「最小值優先於最大值」、兩面板總和不變 |
| shadcn/ui | 分割器包裝、滑桿包裝、文件 | 委派 `react-resizable-panels` 與 Radix | 文件聲明鍵盤支援，`focus-visible:ring`，RTL 透過 `direction` | 包裝層不含行為 | 以 ARIA 屬性驅動方向樣式、偽元素擴大命中區 |
| Vant Weapp | 滑桿、滑動刪除 | `START`、`MOVING`、`END` 三態，`catch:touchmove` 防捲動，`touchcancel` 視同結束 | 取樣檔無 ARIA | `drag` 與 `change` 分開，拖曳時關閉過渡，`asyncClose` 交給應用 | 三態、拖曳關閉動畫、互斥展開、30% 展開門檻 |
| Ant Design Mobile | 滑桿、滑動操作、輪播、手勢 hook | 委派 `@use-gesture/react`，`state.intentional` 判定意圖，`forceCancelDrag` | 動作按鈕聚焦自動展開，`focusout` 到外部關閉 | 速度投影加三點吸附，`IndexChangeSource` 區分手勢、自動與 resize | 索引變更帶來源、一次手勢最多一頁、卸載釋放 |
| Element Plus | 分割器、樹拖曳、自由拖曳、滑桿把手 | `getClientXY` 先正規化，`watchEffect` 依 `draggable` 開關 | 方向鍵、PageUp/Down、Home/End，只在已知鍵 `preventDefault` | `onBeforeUnmount` 清除計時器與父 `dragging`，步階不整除規則 | `allowDrop` 三位置詢問、結構合法性排除、卸載釋放最完整 |

Element Plus 的樹在 `treeNodeDragEnd` 直接呼叫 `remove`、`insertBefore`、`insertAfter` 與 `insertChild` 改寫內部樹，再發出 `node-drop`，並在拖曳後逐一恢復勾選狀態。這是元件擁有資料的設計，Bricks 不借用，改為只交付 `DropProposal`。[Element Plus 樹拖曳](來源與證據.md#element-plus-直接操作補充)

## 22. 需求追蹤

| 編號 | 需求 | 驗證方式 |
|---|---|---|
| MAN-01 | 每次直接操作都有不回繞的 `ManipulationId`，舊操作的回呼、量測、指示器與提交零公開效果 | API、模型測試與快速重開 |
| MAN-02 | 拖曳酬載由應用擁有，核心只持有 `PayloadHandle`，不複製、不剖析、不序列化業務資料 | 型別測試與邊界審查 |
| MAN-03 | 來源與目標以 `CollectionId + RowKey + RowIncarnation`、`ColumnKey`、`PaneKey` 或 `NodeKey` 定址，不以索引或節點位址替代 | 列表重排與同鍵重掛測試 |
| MAN-04 | 指標啟動需超過 `DragThreshold`，門檻前不顯示預覽、不發 `DragStarted`，原 click 照常 | 1、2、3、4 像素位移矩陣 |
| MAN-05 | 滑鼠、觸控、筆先正規化為 `NormalizedPointer` 再計算，同一 `pointer_id` 的重複事件只啟動一次 | 合成 pointer 與 touch 交錯 |
| MAN-06 | 軸在門檻判定時鎖定，鎖定後只沿主軸位移直到會話結束 | 斜向位移與反向位移 |
| MAN-07 | `can_start`、`can_drop` 與 `drop_position` 三種資格分開詢問，不由可拖曳推導可放置 | 可拖不可放與可放不可拖案例 |
| MAN-08 | 宿主支援時使用指標捕捉，不支援時退回視窗層級監聽，兩者都處理遺失的放開 | 吃掉 `pointerup` 的宿主模擬 |
| MAN-09 | 單一視窗單一手勢擁有者，新手勢依 `OwnershipPolicy` 處理，不以模組級單例實作 | 兩視窗同時拖曳 |
| MAN-10 | 手勢開始前檢查捲動競爭，有捲動餘裕即讓出並記錄 `YieldedToScroll` | 捲動容器內垂直與水平滑動 |
| MAN-11 | 拖曳開始後，同一 `InputId` 與 `PointerSerial` 的後續 click 零公開效果，不用時間延遲 | 拖曳後立即 click 與 500 ms 後 click |
| MAN-12 | 一次移動最多對一個目標發 `DragOverChanged`，位置由穩定幾何與目標中心或四分位判定 | 跨越多目標的連續移動 |
| MAN-13 | 來源自身、祖先、子節點與相鄰無意義位置由核心拒絕，不交給應用 | 樹節點拖到自身子樹 |
| MAN-14 | 指示器幾何由核心計算並以 `IndicatorGeometry` 交付，宿主只繪製，不受動畫變換影響 | 動畫中拖曳與 RTL |
| MAN-15 | 自動捲動依邊緣深度以有界速度驅動，離開或結束即停，每次捲動最多重判一次 | 邊緣停留與快速穿越 |
| MAN-16 | 預覽移除 `id`、`aria-hidden`、停用指標事件、不進輔助樹，並攜帶來源主題與方向 | 讀屏樹與命中測試 |
| MAN-17 | `DropAccepted` 與 `Committed` 分開，`dropped` 不等於業務成功 | 應用拒絕與延遲發布 |
| MAN-18 | 受控模式下核心先恢復原順序，應用發布後才顯示新順序 | 延遲 300 ms 發布與中途 release |
| MAN-19 | 每種直接操作都有鍵盤等效，拖曳採拾起、移動、放下、取消，滑桿支援方向鍵、PageUp/Down、Home/End 與 Shift 大步 | 純鍵盤走完五類操作 |
| MAN-20 | 來源、目標、把手與指示器都有角色、名稱、值與狀態，目標變化以 live region 宣告 | 讀屏錄音與輔助樹快照 |
| MAN-21 | 指標驅動的聚焦不顯示 focus ring，鍵盤驅動才顯示，操作結束焦點回到合理目標 | `focus_visible` 矩陣 |
| MAN-22 | Escape、`pointercancel`、`touchcancel`、失焦、宿主要求與卸載都走同一 `Cancel` 路徑，無提交 | 六種取消來源 |
| MAN-23 | 來源、目標或容器卸載時，核心釋放捕捉、監聽、預覽與父 `dragging`，不留卡住狀態 | 拖曳中 `v-if` 與關閉對話框 |
| MAN-24 | 操作中 `GeometryRevision` 前進即作廢舊判定，以新幾何重算，不用舊座標套新布局 | 拖曳中縮放視窗與切換方向 |
| MAN-25 | 欄寬以 `ColumnKey` 定址，尺寸用帶單位型別，拖曳中只動代理線，放開才提交，受控模式先恢復 | 字串 `"120"` 與 `Percent` 不混淆 |
| MAN-26 | 相鄰欄約束由 `ResizeMode` 決定，不可調整欄依政策跳過或阻止，固定欄依固定側反轉 | 未溢出、已溢出與固定欄 |
| MAN-27 | 分割器以 `PaneKey` 與 `SeparatorKey` 定址，兩面板總和不變，約束依最小值優先傳播 | 三面板與不規則 min/max |
| MAN-28 | 收合保存舊尺寸，恢復前檢查限制，失敗時分配可用空間，`Lazy` 只動代理 | 收合後縮小視窗再恢復 |
| MAN-29 | 滑桿以 `SliderId + ThumbIndex` 定址，吸附順序固定，範圍把手互換依 `RangeSwap` | marks 與 step 交錯、兩把手交叉 |
| MAN-30 | 範圍非步階整數倍時，前半吸附最後整步，後半吸附最大值 | 範圍 0 到 100、步階 7 |
| MAN-31 | 邊緣手勢以位移比例與速度雙條件提交，速度低通濾波，方向以不確定門檻判定 | 慢拖、快甩、斜拖 |
| MAN-32 | 輪播索引變更帶 `IndexChangeSource`，投影最多一頁，迴圈用模數定位 | 手勢、自動播放與 resize |
| MAN-33 | 外部拖放只有 `DragOver` 與 `Drop`，無內部預覽與穩定鍵，檔案由宿主交付，核心不開檔 | 停用、離開與 MIME 過濾 |
| MAN-34 | `StylePatch` 只改預覽、指示器、把手、游標與回饋文字的外觀，不改門檻、資格、吸附與提交語義 | 主題切換前後行為比對 |
| MAN-35 | 門檻、命中區、邊緣區與步階屬於 `ManipulationPolicy`，不讀主題，只有像素換算讀 `EnvironmentRevision` | 主題換色不推進幾何版次 |
| MAN-36 | `Active` 階段移動處理不配置，不在移動中重量測軌道，尺寸快取只在 `GeometryRevision` 前進時失效 | 配置計數器與量測計數 |
| MAN-37 | `ManipulationId`、`PointerSerial`、`DropTargetId` 耗盡時拒絕新操作，既有取消與清理仍可用 | 識別接近上限 |
| MAN-38 | Tauri 預覽與指示器綁 `PublicationId` 與 `ManipulationId`，重載走 `Recovering` 並取消進行中的操作 | 拖曳中重載頁面 |
| MAN-39 | 所有座標帶 `CoordinateSpace`，跨空間換算須 `GeometryRevision` 相符 | 預覽本地與容器座標互轉 |
| MAN-40 | 每個操作有唯一終態，`Committed`、`Cancelled`、`Rejected`、`Abandoned` 僅進入一次，應用可查詢 | 狀態機隨機走訪 |

## 23. 必過情境

| 編號 | 情境 | 必須結果 |
|---|---|---|
| MAN-A | 按下並移動 2 像素後放開 | 回到 `Idle`，無預覽、無 `DragStarted`，原 click 照常交付 |
| MAN-B | 按下移動 10 像素後放開於來源上 | 預覽清除，`Cancelled`，後續 click 零公開效果 |
| MAN-C | 以非主要鍵按下把手 | `Rejected`，不留 `dragging` 類別、已量測起始尺寸或監聽 |
| MAN-D | 同一觸控同時發出 `pointerdown` 與 `touchstart` | 只建立一個 `ManipulationId`，只註冊一次監聽 |
| MAN-E | 拖曳中按下第二根手指並移動 | 第二指標的移動與放開被忽略，把手不跳動 |
| MAN-F | 宿主吃掉 `pointerup`，下一次 `pointermove` 的 `buttons` 為零 | 主動結束，以最後位置提交，釋放捕捉 |
| MAN-G | 拖曳中來源被卸載 | 捕捉與監聽釋放，父 `dragging` 為假，`Cancelled`，無提交 |
| MAN-H | 拖曳中目標被卸載 | 指示器清除，`DragOverChanged(None)`，可繼續尋找新目標 |
| MAN-I | 樹節點拖到自己的子節點並停在中央 | `Inside` 被拒絕，不交付應用，指示器不顯示框 |
| MAN-J | 在可捲動容器內垂直滑動 | 讓出給捲動，無預覽，記錄 `YieldedToScroll` |
| MAN-K | 受控模式下應用 300 ms 後才發布 | 核心先恢復原順序，發布後才顯示新順序，中途 release 不顯示半套 |
| MAN-L | 拖曳中切換主題 | 預覽外觀隨新發布，門檻、資格與指示器幾何不變 |
| MAN-M | 拖曳中縮放視窗 | `GeometryRevision` 前進，舊目標判定作廢，指示器以新幾何重算 |
| MAN-N | 鍵盤拾起、移動兩步、放下 | live region 宣告每一步，焦點留在來源，發布後焦點到新位置 |
| MAN-O | 鍵盤拾起後按 Escape | `Cancelled`，順序不變，焦點回來源，live region 宣告已取消 |
| MAN-P | 表格未超出時拖曳欄寬 | 相鄰欄補償，總和不變 |
| MAN-Q | 表格已超出時拖曳欄寬 | 只改當前欄，表格總寬改變，橫向捲軸更新 |
| MAN-R | 分割器收合後縮小視窗再恢復 | 檢查限制，不允許時分配可用空間，不得超出容器 |
| MAN-S | 範圍 0 到 100、步階 7，把手拖到 96 到 100 之間 | 96 到 98.5 吸附 98，98.5 之後吸附 100 |
| MAN-T | 範圍滑桿兩把手拖到交叉，`RangeSwap::Forbid` | 把手被夾在相鄰值，索引不交換，ARIA 值同步 |
| MAN-U | 拖曳中按 Tab | 焦點依預設行為移動，拖曳取消，不被 `preventDefault` 吃掉 |
| MAN-V | 外部檔案拖入再拖出 | `DragOver` 進入後回到 `Closed`，無殘留樣式，無提交 |
| MAN-W | `ManipulationId` 接近上限時開始新拖曳 | 拒絕新操作並回報，既有操作仍可取消與清理 |
| MAN-X | 拖曳中頁面重載 | `Recovering` 取消操作，舊 `ManipulationId` 的繪製指令零效果 |

## 24. 參考模型與實作順序

實作先在 egui 以視窗層級事件建立 `Pending`、`Active` 與 `Cancel` 三條路徑，再以單一列表完成鍵盤拖曳與受控恢復，之後才接滑桿與分割器。GTK4 以 `EventControllerMotion` 與原生 `grab` 驗證捕捉差異，iced 與 GPUI 驗證各自的事件去重，Tauri 最後接入頁面端預覽並驗證重載恢復。每個宿主的首個里程碑都必須通過 MAN-A 到 MAN-F 與 MAN-G 到 MAN-K，缺少任一項即不得開放該宿主的拖曳排序。

| 順序 | 里程碑 | 必過 | 不得開放的能力 |
|---|---|---|---|
| 1 | 核心狀態機與識別 | MAN-01 到 MAN-11、MAN-22、MAN-37、MAN-40 | 任何宿主綁定 |
| 2 | egui 列表拖曳 | MAN-A 到 MAN-K | 樹、欄、外部拖放 |
| 3 | GTK4 捕捉與捲動讓出 | MAN-08、MAN-10、MAN-15、MAN-24 | 多視窗 |
| 4 | 鍵盤與讀屏 | MAN-19 到 MAN-21、MAN-N 到 MAN-O、MAN-U | 未通過讀屏的宿主 |
| 5 | 欄寬與分割器 | MAN-25 到 MAN-28、MAN-P 到 MAN-R | 多級表頭與固定欄 |
| 6 | 滑桿 | MAN-29、MAN-30、MAN-S 到 MAN-T | 範圍互換以外的手勢 |
| 7 | 邊緣手勢與輪播 | MAN-31、MAN-32 | 捏合與自由變形 |
| 8 | 外部拖放 | MAN-33、MAN-V | 跨程序拖曳 |
| 9 | Tauri 發布與恢復 | MAN-38、MAN-X | 原生拖曳影像客製 |
