use rust_ui_bricks::prelude::*;

/// <summary>同一批選項供搜尋和固定清單使用，顯示名稱相同時依資料鍵區分。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let options = [
        ComboboxOption {
            id: 1,
            label: "南站",
            secondary: "南區",
            enabled: true,
        },
        ComboboxOption {
            id: 2,
            label: "北站",
            secondary: "河東區",
            enabled: true,
        },
        ComboboxOption {
            id: 3,
            label: "北站",
            secondary: "山城區（暫停服務）",
            enabled: false,
        },
        ComboboxOption {
            id: 4,
            label: "北站",
            secondary: "港區",
            enabled: true,
        },
    ];
    let mut from = Picker::new(1);
    let mut to = Picker::new(4);
    move |ui| {
        ui.label("出發站");
        ui.combobox("from", "搜尋站名或地區", &mut from, &options);
        ui.label("抵達站");
        ui.select("to", "選擇目的地", &mut to, &options);
        if !from.can_submit(&options) || !to.can_submit(&options) {
            ui.note("請選定站點，或按退出鍵還原");
        } else if from.confirmed() == to.confirmed() {
            ui.note("請選擇不同站點");
        } else {
            ui.badge("可安排接駁");
        }
    }
}
