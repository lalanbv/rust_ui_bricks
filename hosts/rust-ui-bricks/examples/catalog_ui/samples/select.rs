use rust_ui_bricks::prelude::*;

/// <summary>依穩定識別區分同名站點，停用項目無法選取。</summary>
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

    move |ui| {
        ui.select("from", "選擇目的地", &mut from, &options);
        if from.can_submit(&options) {
            ui.note(&format!("站點編號 {:?}", from.confirmed()));
        } else {
            ui.note("請選定站點，或按退出鍵還原");
        }
    }
}
