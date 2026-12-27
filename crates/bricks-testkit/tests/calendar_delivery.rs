//! 直接核對可攜月曆與展廳共同使用的格里曆運算。
use bricks_behavior::{CalendarEngine, CalendarMode, CalendarNavKey as Key, CivilDate};

/// <summary>只產生測例宣告的有效年月日。</summary>
fn day(y: i32, m: u8, d: u8) -> CivilDate {
    CivilDate::new(y, m, d).unwrap()
}

/// <summary>方向鍵必須略過停用日。週首、週尾、鏡像及日期上下限均要適用。</summary>
#[test]
fn navigation_skips_disabled_dates() {
    let fri = day(2024, 3, 1);
    let mon = day(2024, 3, 4);
    let mut calendar = CalendarEngine::new(CalendarMode::Single, fri);
    calendar.disabled_weekday_mask = 0b1000001;
    assert_eq!(calendar.handle_key(Key::Right), mon);
    assert_eq!(calendar.handle_key(Key::Left), fri);
    assert_eq!(calendar.handle_key(Key::End), fri);
    calendar.rtl = true;
    assert_eq!(calendar.handle_key(Key::Left), mon);
    calendar.first_day_of_week = 0;
    assert_eq!(calendar.handle_key(Key::Home), mon);
    calendar.min_date = Some(mon.add_days(-2));
    assert_eq!(calendar.handle_key(Key::Right), mon);
    calendar.max_date = Some(mon.add_days(6));
    assert_eq!(calendar.handle_key(Key::PageDown), day(2024, 3, 8));
    assert_eq!(calendar.handle_key(Key::Left), day(2024, 3, 8));
}

/// <summary>公開欄位可直接組成非法日期。不可在計算星期前讓這類資料進入算術。</summary>
#[test]
fn invalid_external_dates_and_padding_are_inert() {
    let mut calendar = CalendarEngine::new(CalendarMode::Single, CivilDate::MIN);
    calendar.first_day_of_week = 0;
    assert!(calendar.build_month_grid()[0].disabled);
    for bad in [
        CivilDate {
            year: 2025,
            month: 2,
            day: 29,
        },
        CivilDate {
            year: 2026,
            month: 0,
            day: 0,
        },
        CivilDate {
            year: 10000,
            month: 1,
            day: 1,
        },
    ] {
        assert!(calendar.is_disabled(bad));
        assert!(calendar.select(bad).is_err());
        assert_eq!(calendar.selected_start, None);
    }
    calendar.goto_month(9999, 12).unwrap();
    assert!(calendar.build_month_grid()[41].disabled);
}

use bricks_components::{
    CalendarAction as Action, CalendarLayout, CalendarText, DateRangeState, DateState, EditError,
    style::ResolvedScope,
    tokens::{BrandPreset, IdAllocator, ThemeMode},
};

/// <summary>與圖一相同的起訖日。正式值和過渡中的端點需分開。</summary>
fn december() -> CalendarEngine {
    let start = day(2026, 12, 24);
    let mut rules = CalendarEngine::new(CalendarMode::Range, start);
    rules.min_range_days = Some(1);
    rules.select(start).unwrap();
    rules.select(start.add_days(4)).unwrap();
    rules
}

/// <summary>兩端合法但中間有禁選日，不能預覽或交付。跨月取消要完整恢復。</summary>
#[test]
fn disabled_crossing_cannot_replace_a_confirmed_trip() {
    let mut rules = december();
    rules.disabled_weekday_mask = 1 << 2;
    rules.exclude_disabled_in_range = true;
    let mut state = DateRangeState::new(IdAllocator::new().next_id().unwrap(), rules).unwrap();
    let original = state.confirmed();
    let mut editor = state.editor();
    let start = day(2026, 12, 28);
    let end = start.add_days(2);
    let first = editor.act(Action::Pick(start)).unwrap();
    assert_eq!(state.update(first), Ok(false));
    assert_eq!(state.pending(), Some(start));
    assert_eq!(state.confirmed(), original);
    let preview = editor.grid(Some(end));
    assert!(!preview.iter().any(|c| c.in_range));
    assert!(preview.iter().any(|c| c.date == end && c.disabled));
    assert_eq!(
        editor.act(Action::Pick(end)).unwrap_err(),
        EditError::Invalid
    );
    assert_eq!(
        state.update(editor.act(Action::Move(Key::PageDown)).unwrap()),
        Ok(false)
    );
    assert_eq!(state.focused().month, 1);
    assert_eq!(state.update(editor.act(Action::Cancel).unwrap()), Ok(false));
    assert_eq!(state.confirmed(), original);
    assert_eq!(state.focused(), rules.focused);
    assert_eq!(state.pending(), None);
}

/// <summary>同一輪連續輸入按序處理，重播、跳號、外來掛載及重設前的訊息都失效。</summary>
#[test]
fn reverse_range_and_stale_edits() {
    let mut ids = IdAllocator::new();
    let mut state = DateRangeState::new(ids.next_id().unwrap(), december()).unwrap();
    let mut second = DateRangeState::new(ids.next_id().unwrap(), december()).unwrap();
    let mut editor = state.editor();
    let a = day(2026, 12, 30);
    let b = day(2026, 12, 20);
    let first = editor.act(Action::Pick(a)).unwrap();
    let last = editor.act(Action::Pick(b)).unwrap();
    assert_eq!(second.update(first), Err(EditError::ForeignMount));
    assert_eq!(state.update(last), Err(EditError::Stale));
    assert_eq!(state.update(first), Ok(false));
    assert_eq!(state.update(first), Err(EditError::Stale));
    assert_eq!(state.update(last), Ok(true));
    assert_eq!(state.confirmed(), Some((b, a)));
    let pending = editor.act(Action::Pick(b)).unwrap();
    state.reset(december()).unwrap();
    assert_eq!(state.update(pending), Err(EditError::Stale));
    let mut editor = state.editor();
    state.update(editor.act(Action::Pick(b)).unwrap()).unwrap();
    let delayed = editor.act(Action::Pick(a)).unwrap();
    state.set_enabled(false).unwrap();
    assert_eq!(state.pending(), None);
    assert_eq!(state.update(delayed), Err(EditError::Disabled));
    state.set_enabled(true).unwrap();
    assert_eq!(state.update(delayed), Err(EditError::Stale));
}

/// <summary>跨年到非閏年遇禁選月底時，優先選同月可用日期。切換限制後的游標仍合法。</summary>
#[test]
fn leap_day_year_jump_and_reconfigured_limits() {
    let leap = day(2024, 2, 29);
    let mut rules = CalendarEngine::new(CalendarMode::Single, leap);
    rules.disabled_weekday_mask = 1 << 5;
    let mut state = DateState::new(IdAllocator::new().next_id().unwrap(), rules).unwrap();
    let mut editor = state.editor();
    state
        .update(editor.act(Action::Year { forward: true }).unwrap())
        .unwrap();
    assert_eq!(state.focused(), day(2025, 2, 27));
    state
        .update(editor.act(Action::Pick(state.focused())).unwrap())
        .unwrap();
    assert_eq!(
        state.confirmed(),
        Some((day(2025, 2, 27), day(2025, 2, 27)))
    );
    rules.min_date = Some(day(2026, 12, 25));
    rules.max_date = Some(day(2026, 12, 29));
    state.reset(rules).unwrap();
    assert_eq!(state.focused(), day(2026, 12, 26));
    rules.max_date = rules.min_date;
    assert_eq!(state.reset(rules), Err(EditError::Invalid));
    assert_eq!(state.focused(), day(2026, 12, 26));
    assert_eq!(state.reset(december()), Err(EditError::Invalid));
}

/// <summary>圖一與兩個宿主使用相同的七欄座標。四至六週、鏡像與窄欄皆以繪製中心驗證實際命中。</summary>
#[test]
fn painted_centers_match_pointer_targets() {
    let scope = ResolvedScope::preset(BrandPreset::Plum);
    let mut ids = IdAllocator::new();
    for rtl in [false, true] {
        for month in 1..=12 {
            let mut rules = CalendarEngine::new(CalendarMode::Single, day(2026, month, 1));
            rules.rtl = rtl;
            let state = DateState::new(ids.next_id().unwrap(), rules).unwrap();
            let editor = state.editor();
            for width in [164, 210, 246, 320] {
                let mut count = 0;
                editor.tiles(width, scope.palette(ThemeMode::Light), true, None, |tile| {
                    let (x, y, w, h) = tile.bounds;
                    assert!(x >= 0 && y >= 0 && x + w <= width && y + h <= 288);
                    if let CalendarText::Day(d) = tile.text {
                        let hit = editor.hit(width, ((x + w / 2) as f32, (y + h / 2) as f32));
                        assert_eq!(hit, Some(Action::Pick(day(2026, month, d))));
                        count += 1;
                    }
                });
                assert_eq!(count, bricks_behavior::calendar::days_in_month(2026, month));
            }
        }
    }
    assert_eq!(
        CalendarLayout::new(246, false, false).day(24),
        (123, 218, 28, 32)
    );
}

/// <summary>起點不存在、規格矛盾、星期全部停用及初始跨越禁選日都不能掛載。</summary>
#[test]
fn reject_incomplete_and_invalid_external_models() {
    let mut ids = IdAllocator::new();
    let mut bad = december();
    bad.selected_end = None;
    assert!(DateRangeState::new(ids.next_id().unwrap(), bad).is_err());
    bad = december();
    bad.disabled_weekday_mask = 1;
    bad.exclude_disabled_in_range = true;
    assert!(DateRangeState::new(ids.next_id().unwrap(), bad).is_err());
    bad.disabled_weekday_mask = 127;
    assert!(DateRangeState::new(ids.next_id().unwrap(), bad).is_err());
    bad = december();
    bad.max_range_days = Some(0);
    assert!(DateRangeState::new(ids.next_id().unwrap(), bad).is_err());
}
