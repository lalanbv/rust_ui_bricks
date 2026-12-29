use rust_ui_bricks::{controls::Composition, prelude::*};

/// <summary>移除預設條件不影響自訂標籤，兩者可以分別保存。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let flights = [
        (Cover::Snow, "札幌", 9, true),
        (Cover::Kyoto, "大阪", 14, true),
        (Cover::Sea, "沖繩", 20, true),
        (Cover::Valley, "清邁", 10, false),
        (Cover::Trail, "峴港", 15, false),
        (Cover::Aurora, "特羅姆瑟", 22, false),
    ];
    let filters = ["只看直飛", "白天出發"];
    let mut active = [true, false];
    let mut query = String::new();
    let mut composition = Composition::default();
    let mut selected = None;
    let mut tags = TagEditor::<4>::default();
    let _ = tags.add("山景");
    move |ui| {
        let id = ui.native().make_persistent_id("flight-search");
        ui.clearable_search(id, "搜尋航班", "輸入目的地", &mut query, &mut composition);
        ui.toolbar(|bar| {
            for (label, enabled) in filters.into_iter().zip(&mut active) {
                bar.filter_chip(label, enabled);
            }
            if bar
                .toolbar_button(
                    "全部航班",
                    88.,
                    false,
                    !query.is_empty() || active.contains(&true),
                )
                .clicked()
            {
                active.fill(false);
                query.clear();
                composition.cancel();
            }
        });

        // 先在全部航班上計數。顯示索引只用於排版，已選目的地不隨篩選而改變。
        let mut counts = SearchCounts::default();
        let mut visible = flights.map(|_| 0);
        for (index, &(_, city, hour, direct)) in flights.iter().enumerate() {
            let passes = [!active[0] || direct, !active[1] || (6..18).contains(&hour)];
            if counts.record(city.contains(query.trim()), passes) {
                visible[counts.visible() - 1] = index;
            }
        }
        if counts.visible() == 0 {
            if let Some(action) = ui.search_recovery(id, "沒有相符航班", &counts, filters) {
                composition.cancel();
                match action {
                    SearchAction::RemoveFilter(i) => {
                        active[i] = false;
                    }
                    SearchAction::ClearFilters => {
                        active.fill(false);
                    }
                    SearchAction::ClearQuery => {
                        query.clear();
                    }
                    SearchAction::Reset => {
                        active.fill(false);
                        query.clear();
                    }
                }
            }
        } else {
            ui.note(&format!(
                "符合條件 · {} 班　點選封面保留航班",
                counts.visible()
            ));
            ui.grid(counts.visible(), 185., |position, col| {
                let (cover, city, hour, direct) = flights[visible[position]];
                let route = if direct { "直飛" } else { "轉機" };
                let time = format!("{hour:02}:00 · {route}");
                // 限制航班封面寬度，避免單一結果橫跨整個預覽欄而扭曲風景。
                let width = col.native().available_width().min(240.);
                col.native().set_max_width(width);
                if col.cover_card(&Slide::new(cover, city, &time)) {
                    selected = Some(city);
                }
            });
        }
        if let Some(city) = selected {
            ui.toolbar(|bar| {
                bar.note("已選航班");
                if bar.tag(city) {
                    selected = None;
                }
            });
        }
        ui.tag_input("tags", "新增偏好", &mut tags);
        ui.note(&format!(
            "自訂偏好  {} / 4　不影響航班篩選",
            tags.values().len()
        ));
    }
}
