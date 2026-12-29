//! 一次登記實際可操作的示範與其原始碼。編譯器和複製按鈕讀取同一個檔案。
use super::{ComponentKind, Palette, View};
pub(crate) type Draw = Box<dyn FnMut(&mut View<'_>)>;
pub(crate) struct Sample {
    pub kinds: &'static [ComponentKind],
    pub extra: Option<(&'static str, &'static str)>,
    pub name: &'static str,
    pub api: &'static str,
    pub hint: &'static str,
    pub code: &'static str,
    pub build: fn() -> Draw,
}

impl Sample {
    /// <summary>加上可直接執行的視窗入口。程式碼只引用元件庫，沒有依賴圖鑑內部狀態。</summary>
    pub fn program(&self) -> String {
        self.source(None)
    }
    /// <summary>可選擇把目前完整外觀寫入範例，程式不需工作區設定檔。</summary>
    pub fn source(&self, style: Option<Palette>) -> String {
        let launch = if let Some(style) = style {
            format!(
                "let palette = {};\n    run_styled(\"鏽磚\", palette, demo())",
                style.preset_code()
            )
        } else {
            "run(\"鏽磚\", demo())".to_owned()
        };
        format!(
            "{}\n/// <summary>建立原生視窗，保留互動狀態。</summary>\nfn main() -> AppResult {{\n    {launch}\n}}\n",
            self.code
        )
    }
}

macro_rules! examples {
    (@extra $file:ident [] , $label:literal) => {Some((concat!("bricks.",stringify!($file)), $label))};
    (@extra $file:ident [$($kind:ident),+] , $label:literal) => {Some((concat!("bricks.combo.",stringify!($file)), $label))};
    (@extra $file:ident [$kind:ident]) => {None};
    ($($file:ident [$($item:ident),*] $api:literal $hint:literal $(=> $label:literal)?;)+) => {
        $(mod $file;)+
        pub(crate) static EXAMPLES: &[Sample]=&[$(
            Sample {
                kinds:&[$(ComponentKind::$item),*],
                extra:examples!(@extra $file [$($item),*] $(,$label)?),
                name:stringify!($file),
                api:$api,
                hint:$hint,
                code:include_str!(concat!(stringify!($file),".rs")),
                build:||Box::new($file::demo()),
            },
        )+];
    };
}

examples! {
    slides [Carousel] "carousel · cover_card" "點選縮圖切換目的地，或左右拖曳封面。";
    flight [SegmentedControl,Switch,NumberStepper] "segmented_control · switch · number_stepper" "改變航程、人數和直飛偏好，查看總價。" => "航班偏好與報價";
    budget [Slider,Progress] "slider · progress" "調整預算上限，進度與剩餘額度一起更新。" => "預算與剩餘額度";
    picker [Combobox,Select] "combobox · select" "輸入站名或地區，試選兩個不同的北站。" => "起訖站選擇";
    choices [Checkbox,RadioGroup] "checkbox · radio_group" "分別勾選兩項通知，觀察全選狀態。" => "座位與通知偏好";
    labels [FilterChip,Tag,TagInput,TextField,EmptyState] "filter_chip · clearable_search · search_recovery · tag · tag_input" "搜尋「清邁」，試著放寬直飛條件。已選航班和自訂偏好會保留。" => "航班篩選與標籤";
    private [Password,Textarea] "password · textarea" "輸入測試文字查看遮罩，請勿使用真實密碼。" => "私密旅程表單";
    fare [RangeSlider,Rate] "range_slider · rate" "拖動任一端設定房價，再點選半星評分。" => "房價與評分篩選";
    clock [TimePicker] "time_picker" "調整集合時間，分鐘以五分鐘為單位。";
    actions [ButtonGroup,Link,Kbd] "button_group · link · kbd" "切換排序方式，開啟快捷鍵說明。" => "排序與快捷鍵";
    upload [Upload] "upload" "指定本機檔案，檢查後加入或移除。";
    otp [OtpInput] "code" "點擊第一格，鍵入或貼上五位數。";
    day [DatePicker] "date_picker" "方向鍵移動，換頁切月，按住上檔鍵換年。";
    range [DateRangePicker] "date_range_picker" "選擇起訖日，按退出鍵可取消暫選。";
    seats [SeatMap] "seats" "選取兩個座位，再按一次取消。";
    trend [PriceTrendCard] "price_trend_card" "在折線上點選不同日期，比較票價。";
    weather [WeatherCard] "weather_card" "按一下預報日期查看當天氣溫。";
    currency [CurrencySwap] "currency_swap" "點擊中間的交換按鈕，切換金額位置。";
    menu [ContextMenu] "context_menu_card" "選擇收藏或移除，檢查操作結果。";
    order [SortableList] "sortable · agenda_card" "拖動把手，或用空白鍵與方向鍵調序。";
    number [NumberFlow] "number_flow" "增加一位旅客，觀察整數金額的過渡。";
    table [DataTable,Pagination] "table" "搜尋城市、點票價排序，或切到下一頁。" => "可搜尋分頁表格";
    rows [DataList] "list_row" "選取和查看明細可以分開操作。";
    input [TextField] "input" "輸入旅客姓名，然後清除。";
    empty [EmptyState] "empty_state" "清除查詢後，原來的資料會重新顯示。";
    commands [CommandPalette] "commands" "輸入目的地，用方向鍵和確認鍵選擇。";
    files [Dropzone] "documents" "拖入本機檔案，或按一下加入示範附件。";
    help [Tooltip] "help" "將指標或鍵盤焦點移到提示上。";
    notices [Toast,SonnerStack] "notices" "連按三次，觀察通知堆疊和自動消失。" => "行程通知佇列";
    tabs [Tabs] "navigation" "切換兩個頁籤，按品牌標誌返回首項。";
    book [Button,Badge] "button · badge" "按一下收藏，再按一次取消。" => "行程收藏狀態";
    copy [CopyButton] "copy_button" "將範例印件編號交給系統剪貼簿。";
    card [Card,StatCard] "card · metric" "調整人數，卡片會重新計算總價。" => "票價統計卡";
    colors [ZoneContainer] "option_grid · swatch" "為下方卡片選一個品牌配色。";
    faq [Accordion,Divider] "accordion · divider" "收合與展開偏好，確認直飛狀態仍然保留。" => "可收合航班偏好";
    scroll [ScrollArea] "scroll_area" "在清單內捲動，其他內容保留在原位。";
    route [Breadcrumb,Stepper] "breadcrumb · steps" "完成一個步驟後，點上方路徑回到之前的頁面。" => "預訂步驟導覽";
    regions [Tree] "tree" "點箭頭展開，勾選子項後觀察父層的半選狀態。";
    destinations [Cascader] "cascader" "先選地區再選城市，切換地區會清除原先的城市。";
    quick [Menu] "menu" "展開命令，用上下鍵略過不可選項，按確認鍵執行。";
    updates [Avatar,Timeline] "avatar · timeline" "切換時間順序，事件內容與線上狀態保持一致。" => "成員動態時間軸";
    loading [Skeleton] "skeleton" "切換載入狀態與減少動效，比較骨架和實際內容。";
    receipt [Callout,Result] "callout · result" "關閉提醒，按下確認後查看結果，亦可返回。" => "行程確認回饋";
    editor [Dialog,Drawer] "dialog · drawer" "對話框與側邊抽屜共享草稿，只有按下套用才會更新名稱。" => "雙入口名稱編輯";
    confirm [AlertDialog] "alert_dialog" "點擊背景不會提交或取消，請明確選擇一個動作。";
    sharing [ActionSheet,Popover] "action_sheet · popover" "切換浮層內的偏好，再從底部選擇分享範圍。" => "分享設定與對象";
    contact [HoverCard] "hover_card" "懸停或用鍵盤聚焦，稍候即可查看聯絡人資料。";
    arrows [FloatingArrow] "floating_arrow" "選擇方向，再移到按鈕上查看自動翻轉及箭頭位置。";
    split [SplitPane] "split_pane" "拖曳中線或聚焦後按左右鍵。窄窗會自動上下排列。";
    transfer [Transfer] "transfer" "勾選景點加入行程，或批次移回候選清單。";
    swipe [SwipeCell] "swipe_cell" "左右滑動或點擊行程，展開另一筆時前一筆自動收起。";
    refresh [PullRefresh] "pull_refresh" "向下拖過門檻並放開，或按一下更新示範票價。";
    more [InfiniteScroll] "infinite_scroll" "捲到最後一列。第一批模擬失敗，按下重新載入即可繼續。";
    paint [ColorPicker,BackgroundEditor] "color_picker · background_editor" "切換漸層、光暈或紋理，點選色票或開啟原生色盤。" => "漸層配色編輯";
    picture [ImageFrame] "image_frame" "調整水平焦點與遮罩，比較填滿及完整顯示。";
    blocks [BlockWidget] "board · block_widget" "拖動標題跨欄搬移，或用空白鍵取放、方向鍵定位。置頂後固定，解除即可搬移。";
    radar [MinimapRadar] "minimap_radar" "調整航向，觀察固定座標如何旋轉，並切換掃描。";
    pilot [CharacterCard,HudBar] "character_card · hud_bar" "調整剩餘能源，低於兩格時查看警示。" => "角色與能源狀態";
    loadout [InventorySlot,SkillHotbar] "inventory_slot · skill_hotbar" "點擊裝備解鎖第三個技能。沒有文字焦點時可用數字鍵。" => "裝備與技能聯動";
    quest [QuestTracker,AchievementToast] "quest_tracker · achievement_toast" "完成兩個目標，觸發一次成就通知。" => "任務達成回饋";
    standings [Leaderboard] "leaderboard" "點選隊伍切換關注名次，分數旁為排名變動。";
    story [DialogueBox] "dialogue_box" "選擇下一站查看分支，按繼續返回。";
    comic [ComicPanel,SpeechBubble] "comic_panel · speech_bubble" "切換分鏡，觀察場景、旁白和氣泡語氣。" => "漫畫與對話氣泡";

    // 分拆後的元件保留各自的原始碼和狀態，組合範例透過登錄鍵連回這些元件。
    button [Button] "button" "點擊按鈕，切換收藏狀態。";
    badge [Badge] "badge" "狀態文字使用目前的選取色。";
    simple_card [Card] "card" "把標題與正文放入同一張自適應卡片。";
    stat_card [StatCard] "card · metric" "調整人數，觀察卡片的主要數值。";
    segment [SegmentedControl] "segmented_control" "選取航程，保留目前索引。";
    switch [Switch] "switch" "點選開關或文字切換直飛偏好。";
    number_stepper [NumberStepper] "number_stepper" "在人數範圍內加減，邊界會停用。";
    slider [Slider] "slider" "拖動滑桿，以一百為單位調整。";
    progress [Progress] "progress" "更新完成比例，觀察進度條。";
    combo [Combobox] "combobox_editor" "輸入北，按兩次向下可略過停用站。確認後按套用站點，清空草稿會保留已套用的選擇。";
    select [Select] "select" "依穩定識別區分同名站點，停用項目無法選取。";
    radio [RadioGroup] "radio_group" "可選項互斥，中間座位停用。";
    checkbox [Checkbox] "checkbox" "全選框可顯示兩個通知的半選狀態。";
    filter_chip [FilterChip] "filter_chip" "兩個篩選條件可以同時啟用。";
    tag [Tag] "tag" "從清單移除標籤，或再加入。";
    tag_input [TagInput] "tag_input" "輸入偏好後按確認鍵，上限四個。";
    password [Password] "password" "切換文字遮罩，請使用測試資料。";
    textarea [Textarea] "textarea" "多行輸入最多一百二十字。";
    range_slider [RangeSlider] "range_field" "移動上下限，保留至少三百元間距。";
    rating [Rate] "rating_field" "以半星為單位調整評分。";
    button_group [ButtonGroup] "button_group" "切換排序依據，選取狀態隨之更新。";
    link [Link] "link" "點擊連結展開或收起說明。";
    kbd [Kbd] "kbd" "顯示平台對應的複製快捷鍵。";
    pagination [Pagination] "pagination" "清單直接使用頁碼，不必先建立資料表。";
    data_table [DataTable] "table_rows" "點欄位標題排序，按住 Shift（多選鍵）依多欄排序。";
    toast [Toast] "notices" "一次只顯示一則通知，重按會替換前一則。";
    stack [SonnerStack] "notices · push" "快速連按三次，觀察堆疊與逾時。";
    accordion [Accordion] "accordion" "展開才掛載內容，收合時保留輸入狀態。";
    divider [Divider] "divider" "分隔相鄰的內容群組。";
    breadcrumb [Breadcrumb] "breadcrumb" "選擇上層路徑，返回後可重設到最深層。";
    steps [Stepper] "steps" "完成目前步驟，前進至下一步。";
    avatar [Avatar] "avatar" "切換線上狀態，文字與頭像同步。";
    timeline [Timeline] "timeline" "反向排列時間軸，保留每筆事件的語義色。";
    callout [Callout] "callout" "關閉提醒後可再次顯示。";
    result [Result] "result" "確認後顯示結果，按下主動作返回。";
    dialog [Dialog] "dialog" "編輯名稱時可挑選建議。退出鍵只關閉最上層，套用前保留草稿。";
    drawer [Drawer] "drawer" "套用前只編輯草稿。";
    action_sheet [ActionSheet] "action_sheet" "從底部選擇分享對象。";
    popover [Popover] "popover" "打開浮層並切換偏好。";
    color_picker [ColorPicker] "color_picker" "選擇色票或自訂顏色，查看文字對比。";
    background [BackgroundEditor] "background_editor" "切換漸層、紋理和光暈。";
    character [CharacterCard] "character_card" "切換角色時一併更換插圖。";
    hud [HudBar] "hud_bar" "調整能源，低於兩格時顯示警告。";
    inventory [InventorySlot] "inventory_slot" "點選物品切換裝備狀態。";
    hotbar [SkillHotbar] "skill_hotbar" "按數字鍵或點擊切換技能。";
    objectives [QuestTracker] "quest_tracker" "逐項完成任務，進度同步更新。";
    achievement [AchievementToast] "achievement_toast" "達成條件後發出成就通知。";
    panel [ComicPanel] "comic_panel" "切換分鏡與旁白。";
    bubble [SpeechBubble] "speech_bubble" "切換氣泡語氣和指向。";
    account [] "account_button" "點擊組織名稱，展開工作區資料。" => "工作區入口";
    vector_preview [] "VectorPreview · SVG" "拖入向量圖，試用播放、暫停與時間軸。" => "向量圖片與標誌動畫";
    cover [] "cover_card" "點擊封面查看目的地。" => "封面縮圖";
    glass [] "glass_panel · glass_editor" "切換玻璃樣式，拖動滑桿調節折射與柔焦。移入面板觀察反光，點按開關可試用。" => "液態玻璃面板";
    palette_strip [] "palette_strip" "點擊色票複製色碼，跟隨目前應用的明暗與品牌。" => "語義色票";
    metric [] "metric" "單獨顯示品牌色的關鍵數值。" => "指標數值";
    pinned [] "block_widget" "點擊固定標記，程式可據此調整排列。" => "可固定區塊";
}
