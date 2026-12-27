//! 紀錄列表的每頁筆數。三筆與六筆的原快捷切換仍可用，兩種操作共用頁長及版面失效規則。
use super::{Action, InputStamp, Screen, Workbench};
pub use bricks_components::NumberStep;
use bricks_components::{NumberChange, NumberStepperSpec};
use bricks_tokens::MountId;

/// <summary>繪製當下保存視窗、模態世代和頁面版次。即使頁長變回舊值也不重新接受舊操作。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageSizeControl {
    stamp: InputStamp,
    revision: u64,
    spec: NumberStepperSpec<'static>,
}

/// <summary>綁定當次畫面，目標值不可由回呼自行修改。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageSizeChange {
    stamp: InputStamp,
    revision: u64,
    change: NumberChange,
}

impl PageSizeControl {
    /// <summary>交給宿主繪製的當輪數值及上下界。</summary>
    pub fn spec(self) -> NumberStepperSpec<'static> {
        self.spec
    }

    /// <summary>建立操作時保留繪製身分，不能等收到延遲回呼後重新取得。</summary>
    pub fn action(self, step: NumberStep) -> Option<Action> {
        self.accept(self.spec.change(step)?)
    }

    /// <summary>原生控制項的絕對目標與鍵盤增減均使用同一個值域檢查。</summary>
    pub fn accept(self, change: NumberChange) -> Option<Action> {
        self.spec
            .accepts(change)
            .then_some(Action::PageSize(PageSizeChange {
                stamp: self.stamp,
                revision: self.revision,
                change,
            }))
    }
}

impl Workbench {
    /// <summary>記錄頁獨有的數字輸入，資料列暫時為空時仍可設定分頁方式。</summary>
    pub fn page_size_control(&self) -> PageSizeControl {
        PageSizeControl {
            stamp: self.input_stamp(),
            revision: self.grid_revision,
            spec: NumberStepperSpec {
                mount: MountId::from_raw(604).unwrap_or(MountId::INVALID),
                label: "每頁筆數",
                value: i32::try_from(self.records.page_size).unwrap_or(-1),
                min: 1,
                max: 6,
                step: 1,
                disabled: self.screen != Screen::Records
                    || !self.enabled(Action::Resize)
                    || self.settings.form.is_composing(),
            },
        }
    }

    /// <summary>實際交付前再比對當前正式值與版次，防止跨窗、重送和對話框關閉後重用。</summary>
    pub(super) fn page_size_target(&self, edit: PageSizeChange) -> Option<usize> {
        if self.page_size_control().accept(edit.change) != Some(Action::PageSize(edit)) {
            return None;
        }
        usize::try_from(edit.change.value).ok()
    }
}

/// <summary>隔離視窗驗證用的兩次操作。每次先讀回上輪正式頁面的列鍵，不能用最後一個值代表中間值。</summary>
#[derive(Default)]
pub struct PageSizeWalk(u8);

impl PageSizeWalk {
    /// <summary>表格劇本的第十六步之後才開始。只有當已選鍵、排序、畫面與實際頁長均相符才輸出一次回執。</summary>
    pub fn step(&mut self, app: &Workbench, host: &str) -> Option<NumberStep> {
        if app.screen != Screen::Records || self.0 >= 3 || !app.test_output() {
            return None;
        }
        let keys = app.records.current_page_keys();
        let selected = [2418, 2417, 2416, 2415, 2413, 2412]
            .into_iter()
            .all(|key| app.records.store.is_selected(key));
        let op = match self.0 {
            0 if selected && app.table_probe_passed() => Some(NumberStep::Increment),
            1 if selected
                && app.records.store.selected_count() == 6
                && app.records.page_size == 4
                && keys == [2405, 2408, 2412, 2414, 0, 0] =>
            {
                Some(NumberStep::Decrement)
            }
            2 if selected && app.table_probe_passed() => {
                println!("數字步進器 {host} 每頁 3→4→3 筆，六筆選取與排序保留");
                None
            }
            _ => None,
        };
        self.0 = if op.is_some() { self.0 + 1 } else { 3 };
        op
    }
}
