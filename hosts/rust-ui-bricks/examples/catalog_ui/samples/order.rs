use rust_ui_bricks::prelude::*;

/// <summary>拖曳排序時先預覽，提交後才讀取新順序。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut order = SortableEngine::<3>::default();
    let _ = order.set_items(&[1, 2, 3]);
    let mut mode = 0;
    let mut opened = None;
    move |ui| {
        let labels = [
            ("06:10", "老街早餐", "步行 6 分鐘", AgendaIcon::Coffee),
            ("09:30", "美術館", "搭地鐵", AgendaIcon::Museum),
            ("14:00", "海邊騎車", "租車點在碼頭", AgendaIcon::Bicycle),
        ];
        ui.segments(&["行程卡", "簡潔清單"], &mut mode);
        let event = if mode == 0 {
            ui.agenda_card("第 2 天", &mut order, |id| {
                let (time, title, detail, icon) = labels[id as usize - 1];
                AgendaItem {
                    time,
                    title,
                    detail,
                    icon,
                }
            })
        } else {
            ui.sortable(&mut order, |id| {
                let (_, title, detail, _) = labels[id as usize - 1];
                (title, detail)
            })
        };
        if let Some(id) = event.opened {
            opened = Some(id);
        }
        if let Some(id) = opened {
            let (time, title, detail, _) = labels[id as usize - 1];
            ui.note(&format!("{time} · {title} · {detail}"));
        }
    }
}
