//! 展廳的圖示筆畫與行程插畫由共用元件庫繪製，應用選擇每筆資料的圖像。
use rust_ui_bricks::{AgendaIcon, Cover};
pub const ACTIVITIES: [AgendaIcon; 4] = [
    AgendaIcon::Coffee,
    AgendaIcon::Museum,
    AgendaIcon::Bicycle,
    AgendaIcon::Sunset,
];
pub const COVERS: [Cover; 6] = [
    Cover::Snow,
    Cover::Kyoto,
    Cover::Sea,
    Cover::Aurora,
    Cover::Valley,
    Cover::Trail,
];
