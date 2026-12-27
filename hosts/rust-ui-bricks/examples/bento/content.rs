//! 更換品牌、目的地、活動與航班請先從這裡開始。樣式與互動由 rust-ui-bricks 提供。
use rust_ui_bricks::{SettingsCenter, tokens::BricksError};

pub const WINDOW_TITLE: &str = "澄序 · Bento 展廳";
pub const BRAND: &str = "澄序";
pub const HEADLINE: &str = "Bento 匠藝美學與十庫互動展廳";

/// <summary>首次載入和失敗後重試共用此入口。要單獨儲存新應用，可改用 SettingsCenter::at(資料目錄)。</summary>
pub fn settings() -> Result<SettingsCenter, BricksError> {
    SettingsCenter::open()
}

pub const BOOKED: [&str; 13] = [
    "11E", "12F", "13D", "14E", "15D", "16F", "11B", "12C", "13B", "14C", "16B", "17C", "18B",
];
pub const FARES: [u16; 7] = [1650, 1705, 1792, 1748, 1825, 1880, 1924];
pub const ROUTES: [&str; 3] = ["往返", "單程", "多程"];

// 前四項用於輪播和快速命令，後兩項用於目的地卡片。
pub const PLACES: [(&str, &str); 6] = [
    ("雪山", "6天5晚"),
    ("京都古街", "4天3晚"),
    ("沖繩海岸", "5天4晚"),
    ("極光營地", "7天6晚"),
    ("翡翠山谷", "5天4晚"),
    ("暖陽古道", "4天3晚"),
];

pub const PLAN: [(&str, &str, &str); 4] = [
    ("06:10", "老街早餐", "走路 6 分鐘"),
    ("09:30", "美術館", "地鐵 3 站"),
    ("14:00", "海邊騎車", "租車點在碼頭"),
    ("18:30", "山頂看日出", "纜車 5:40 首班"),
];

pub type Row = (&'static str, &'static str, &'static str, i32, i64);
pub const DATA: [Row; 8] = [
    ("NH-852", "東京羽田", "全日空", 185, 1924),
    ("JL-098", "東京羽田", "日本航空", 190, 2040),
    ("BR-198", "東京成田", "長榮航空", 200, 1860),
    ("JX-800", "東京成田", "星宇航空", 195, 2150),
    ("CI-220", "東京羽田", "中華航空", 185, 1980),
    ("NH-824", "大阪關西", "全日空", 165, 1680),
    ("JX-820", "大阪關西", "星宇航空", 160, 1790),
    ("BR-116", "札幌新千歲", "長榮航空", 235, 2490),
];
