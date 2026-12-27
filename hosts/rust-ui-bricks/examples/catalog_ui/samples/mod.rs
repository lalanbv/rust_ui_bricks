//! 一次登記實際可操作的示範與其原始碼。編譯器和複製按鈕讀取同一個檔案。
use super::{ComponentKind, View};
pub(crate) type Draw = Box<dyn FnMut(&mut View<'_>)>;
pub(crate) struct Sample {
    pub kinds: &'static [ComponentKind],
    pub name: &'static str,
    pub api: &'static str,
    pub hint: &'static str,
    pub code: &'static str,
    pub build: fn() -> Draw,
}

impl Sample {
    /// <summary>加上可直接執行的視窗入口。程式碼只引用元件庫，沒有依賴圖鑑內部狀態。</summary>
    pub fn program(&self) -> String {
        format!(
            "{}\n/// <summary>建立原生視窗，保留互動狀態。</summary>\nfn main() -> AppResult {{\n    run(\"鏽磚\", demo())\n}}\n",
            self.code
        )
    }
}

mod actions;
mod arrows;
mod blocks;
mod book;
mod budget;
mod card;
mod choices;
mod clock;
mod colors;
mod comic;
mod commands;
mod confirm;
mod contact;
mod copy;
mod currency;
mod day;
mod destinations;
mod editor;
mod empty;
mod faq;
mod fare;
mod files;
mod flight;
mod help;
mod input;
mod labels;
mod loading;
mod loadout;
mod menu;
mod more;
mod notices;
mod number;
mod order;
mod otp;
mod paint;
mod picker;
mod picture;
mod pilot;
mod private;
mod quest;
mod quick;
mod radar;
mod range;
mod receipt;
mod refresh;
mod regions;
mod route;
mod rows;
mod scroll;
mod seats;
mod sharing;
mod slides;
mod split;
mod standings;
mod story;
mod swipe;
mod table;
mod tabs;
mod transfer;
mod trend;
mod updates;
mod upload;
mod weather;

macro_rules! examples {
    ($($file:ident [$($item:ident),+] $api:literal $hint:literal;)+) => {
        pub(crate) static EXAMPLES: &[Sample]=&[$(
            Sample {
                kinds:&[$(ComponentKind::$item),+],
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
    flight [SegmentedControl,Switch,NumberStepper] "segmented_control · switch · number_stepper" "改變航程、人數和直飛偏好，查看總價。";
    budget [Slider,Progress] "slider · progress" "調整預算上限，進度與剩餘額度一起更新。";
    picker [Combobox,Select] "combobox · select" "輸入站名或地區，試選兩個不同的北站。";
    choices [Checkbox,RadioGroup] "checkbox · radio_group" "分別勾選兩項通知，觀察全選狀態。";
    labels [FilterChip,Tag,TagInput] "filter_chip · tag · tag_input" "調整篩選條件，輸入偏好後按確認鍵。";
    private [Password,Textarea] "password · textarea" "輸入測試文字查看遮罩，請勿使用真實密碼。";
    fare [RangeSlider,Rate] "range_slider · rate" "拖動任一端設定房價，再點選半星評分。";
    clock [TimePicker] "time_picker" "調整集合時間，分鐘以五分鐘為單位。";
    actions [ButtonGroup,Link,Kbd] "button_group · link · kbd" "切換排序方式，開啟快捷鍵說明。";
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
    table [DataTable,Pagination] "table" "搜尋城市、點票價排序，或切到下一頁。";
    rows [DataList] "list_row" "選取和查看明細可以分開操作。";
    input [TextField] "input" "輸入旅客姓名，然後清除。";
    empty [EmptyState] "empty_state" "清除查詢後，原來的資料會重新顯示。";
    commands [CommandPalette] "commands" "輸入目的地，用方向鍵和確認鍵選擇。";
    files [Dropzone] "documents" "拖入本機檔案，或按一下加入示範附件。";
    help [Tooltip] "help" "將指標或鍵盤焦點移到提示上。";
    notices [Toast,SonnerStack] "notices" "連按三次，觀察通知堆疊和自動消失。";
    tabs [Tabs] "navigation" "切換兩個頁籤，按品牌標誌返回首項。";
    book [Button,Badge] "button · badge" "按一下收藏，再按一次取消。";
    copy [CopyButton] "copy_button" "將範例印件編號交給系統剪貼簿。";
    card [Card,StatCard] "card · metric" "調整人數，卡片會重新計算總價。";
    colors [ZoneContainer] "option_grid · swatch" "為下方卡片選一個品牌配色。";
    faq [Accordion,Divider] "accordion · divider" "收合與展開偏好，確認直飛狀態仍然保留。";
    scroll [ScrollArea] "scroll_area" "在清單內捲動，其他內容保留在原位。";
    route [Breadcrumb,Stepper] "breadcrumb · steps" "完成一個步驟後，點上方路徑回到之前的頁面。";
    regions [Tree] "tree" "點箭頭展開，勾選子項後觀察父層的半選狀態。";
    destinations [Cascader] "cascader" "先選地區再選城市，切換地區會清除原先的城市。";
    quick [Menu] "menu" "展開命令，用上下鍵略過不可選項，按確認鍵執行。";
    updates [Avatar,Timeline] "avatar · timeline" "切換時間順序，事件內容與線上狀態保持一致。";
    loading [Skeleton] "skeleton" "切換載入狀態與減少動效，比較骨架和實際內容。";
    receipt [Callout,Result] "callout · result" "關閉提醒，按下確認後查看結果，亦可返回。";
    editor [Dialog,Drawer] "dialog · drawer" "對話框與側邊抽屜共享草稿，只有按下套用才會更新名稱。";
    confirm [AlertDialog] "alert_dialog" "點擊背景不會提交或取消，請明確選擇一個動作。";
    sharing [ActionSheet,Popover] "action_sheet · popover" "切換浮層內的偏好，再從底部選擇分享範圍。";
    contact [HoverCard] "hover_card" "懸停或用鍵盤聚焦，稍候即可查看聯絡人資料。";
    arrows [FloatingArrow] "floating_arrow" "選擇方向，再移到按鈕上查看自動翻轉及箭頭位置。";
    split [SplitPane] "split_pane" "拖曳中線或聚焦後按左右鍵。窄窗會自動上下排列。";
    transfer [Transfer] "transfer" "勾選景點加入行程，或批次移回候選清單。";
    swipe [SwipeCell] "swipe_cell" "左右滑動或點擊行程，展開另一筆時前一筆自動收起。";
    refresh [PullRefresh] "pull_refresh" "向下拖過門檻並放開，或按一下更新示範票價。";
    more [InfiniteScroll] "infinite_scroll" "捲到最後一列。第一批模擬失敗，按下重新載入即可繼續。";
    paint [ColorPicker,BackgroundEditor] "color_picker · background_editor" "切換漸層、光暈或紋理，點選色票或開啟原生色盤。";
    picture [ImageFrame] "image_frame" "調整水平焦點與遮罩，比較填滿及完整顯示。";
    blocks [BlockWidget] "board · block_widget" "拖動標題跨欄搬移，或用空白鍵取放、方向鍵定位。置頂後固定，解除即可搬移。";
    radar [MinimapRadar] "minimap_radar" "調整航向，觀察固定座標如何旋轉，並切換掃描。";
    pilot [CharacterCard,HudBar] "character_card · hud_bar" "調整剩餘能源，低於兩格時查看警示。";
    loadout [InventorySlot,SkillHotbar] "inventory_slot · skill_hotbar" "點擊裝備解鎖第三個技能。沒有文字焦點時可用數字鍵。";
    quest [QuestTracker,AchievementToast] "quest_tracker · achievement_toast" "完成兩個目標，觸發一次成就通知。";
    standings [Leaderboard] "leaderboard" "點選隊伍切換關注名次，分數旁為排名變動。";
    story [DialogueBox] "dialogue_box" "選擇下一站查看分支，按繼續返回。";
    comic [ComicPanel,SpeechBubble] "comic_panel · speech_bubble" "切換分鏡，觀察場景、旁白和氣泡語氣。";
}
