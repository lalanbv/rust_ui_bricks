use rust_ui_bricks::{
    components::{ComboboxCatalog, ControlledCombobox},
    prelude::*,
    tokens::{CollectionId, RowIncarnation},
};

/// <summary>依穩定識別區分同名站點，停用項目無法選取。</summary>
fn stations() -> Option<ControlledCombobox<'static, String>> {
    const OPTIONS: [ComboboxOption<'static>; 4] = [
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
    const FIRST: RowIncarnation = match RowIncarnation::from_raw(1) {
        Some(first) => first,
        None => unreachable!(),
    };
    let catalog = ComboboxCatalog::new(
        CollectionId::from_raw(1)?,
        &OPTIONS,
        &[FIRST; 4],
        &[0, 1, 2, 3],
    )
    .ok()?;
    ControlledCombobox::new(MountId::from_raw(1)?, catalog, None).ok()
}

/// <summary>只確認站點草稿。明確套用才交付給應用，離開或重設範例即釋放本次狀態。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut model = stations();
    let mut applied = None;
    move |ui| {
        let Some(field) = model.as_mut() else {
            ui.note("無法建立站點目錄");
            return;
        };
        let (_, edit, composing) = ui.combobox_editor("站點快選", "搜尋站名或地區", field);
        if let Some(input) = edit
            && let Ok(Some(choice)) = field.update(input)
            && field.accept(choice).is_err()
        {
            // 可在此改為交由業務程式審核。本例採用即時核准。
            ui.note("站點已變更，請重新選擇");
        }
        if !composing && !field.field().expanded() {
            if let Ok(ticket) = field.freeze(true)
                && ui.button("套用站點")
                && let Ok(Some(id)) = field.deliver(ticket)
            {
                applied = field.summary().filter(|row| row.id == id.key);
            }
            if (field.value().is_some() || !field.field().can_submit())
                && ui.button("清空草稿")
                && field
                    .clear(field.field().stamp())
                    .and_then(|clear| field.accept(clear))
                    .is_err()
            {
                ui.note("請重新確認草稿");
            }
        }
        if let Some(row) = applied {
            ui.badge(&format!("已套用　{} · {}", row.label, row.secondary));
        } else {
            ui.note("請選定站點，再套用至範例");
        }
    }
}
