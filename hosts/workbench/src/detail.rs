//! 列的查閱與核取是兩個不同動作。查閱不需要匯出資格，複製只接受當前明細的固定編號。
use super::*;
use bricks_components::{CopyButtonSpec, RecordInfo};
use bricks_tokens::{MountId, OverlayId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowIntent {
    pub key: u32,
    pub stamp: ChoiceStamp,
}

impl RowIntent {
    /// <summary>與表格、列表及卡片共用列掛載，切換檢視不依賴舊的畫面索引。</summary>
    pub fn mount(self) -> MountId {
        row_mount(self.key)
    }
}

/// <summary>編號必為正向偏移，對所有 32 位元無號數都能建立非零掛載。</summary>
fn row_mount(key: u32) -> MountId {
    MountId::from_raw(1000 + u64::from(key)).unwrap_or(MountId::INVALID)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKey {
    Up(bool),
    Down(bool),
    Toggle(bool),
    All,
    Reset,
    Open,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DetailId {
    owner: u64,
    open: u64,
}

impl DetailId {
    /// <summary>保留完整視窗與開啟世代，網頁端不需將識別轉成浮點數。</summary>
    pub fn wire(self) -> String {
        format!("{:x}-{:x}", self.owner, self.open)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowEvent {
    Key(RowIntent, RowKey),
    Tab(DetailId),
    Close(DetailId),
    Copy(DetailId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyResult {
    Submitted,
    Confirmed,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Detail {
    pub id: DetailId,
    pub info: RecordInfo,
    pub copy_focus: bool,
    pub result: Option<CopyResult>,
}

impl Detail {
    /// <summary>只有確實完成寫入才變更標籤。僅接受排程的原生介面保留重試入口。</summary>
    pub fn copy_button(self) -> CopyButtonSpec<'static> {
        CopyButtonSpec {
            mount: MountId::from_raw(850).unwrap_or(MountId::INVALID),
            label: "複製編號",
            copied_label: "已複製編號",
            copied: self.result == Some(CopyResult::Confirmed),
            disabled: false,
        }
    }
    /// <summary>補充編號的用途，按鈕本身仍有完整可讀名稱。</summary>
    pub const fn copy_hint(self) -> bricks_components::TooltipSpec<'static> {
        bricks_components::TooltipSpec::plain("只複製編號，可貼回搜尋欄。")
    }
    /// <summary>共用按鈕規格的可見文字。</summary>
    pub fn copy_label(self) -> &'static str {
        let b = self.copy_button();
        if b.copied { b.copied_label } else { b.label }
    }
    /// <summary>失敗時仍能閱讀編號，回饋不宣稱未經平台確認的成功。</summary>
    pub fn feedback(self) -> &'static str {
        match self.result {
            None => "",
            Some(CopyResult::Submitted) => "已送出複製要求，請貼上確認。",
            Some(CopyResult::Confirmed) => "已複製編號",
            Some(CopyResult::Failed) => "複製失敗，請手動複製上方編號。",
        }
    }
    /// <summary>固定順序讓各桌面宿主逐欄建立原生文字，不讀取外部提供的格式字串。</summary>
    pub fn fields(self) -> [(&'static str, String); 5] {
        let d = self.info;
        [
            ("編號", d.code.into()),
            ("取件人", d.row.owner.into()),
            ("取件站", format!("{} · {}", d.station, d.district)),
            ("預約時間", d.appointment.into()),
            (
                "狀態",
                if d.row.eligible {
                    d.status.label().into()
                } else {
                    format!("{}（無法匯出）", d.status.label())
                },
            ),
        ]
    }
    /// <summary>兩個動作的自管焦點循環，預設為關閉。</summary>
    pub fn activate(self) -> RowEvent {
        if self.copy_focus {
            RowEvent::Copy(self.id)
        } else {
            RowEvent::Close(self.id)
        }
    }
}

impl Control {
    /// <summary>停用的核取方塊仍能在同列提供可用的明細按鈕。</summary>
    pub fn row(&self, app: &Workbench) -> Option<RowIntent> {
        let Action::Toggle(key, _) = self.action else {
            return None;
        };
        app.row_intent(key)
    }
}

impl Workbench {
    /// <summary>複製只讀投影，避免原生回呼持有指向可變清單的借用。</summary>
    pub fn detail(&self) -> Option<Detail> {
        self.detail
    }

    /// <summary>每個列事件保留頁面、選取、排序、資料和視窗世代。</summary>
    pub fn row_intent(&self, key: u32) -> Option<RowIntent> {
        if self.screen != Screen::Records || self.overlay_open() || !self.accepts_input() {
            return None;
        }
        self.records.page_info(key)?;
        Some(RowIntent {
            key,
            stamp: self.choice_stamp(ChoiceKind::Checkbox),
        })
    }

    /// <summary>只在本頁內按實際焦點反查，防止鍵盤焦點移交後仍選取另一頁。</summary>
    pub fn focused_row(&self, mount: MountId) -> Option<RowIntent> {
        let row = self
            .records
            .current_page_slice()
            .0
            .iter()
            .find(|r| row_mount(r.id) == mount)?;
        self.row_intent(row.id)
    }

    /// <summary>控制項共用的按鍵與指標路徑。回傳應恢復的列掛載。只在票仍有效時呼叫一次宿主剪貼簿。</summary>
    pub fn row_event(
        &mut self,
        event: RowEvent,
        deliver: impl FnOnce(&str) -> CopyResult,
    ) -> Option<MountId> {
        if !self.accepts_input() || self.settings.form.is_composing() {
            return None;
        }
        match event {
            RowEvent::Key(intent, key) => {
                if self.row_intent(intent.key) != Some(intent) {
                    return None;
                }
                self.reclaim_visual();
                if self.pending_visual.is_some() {
                    return None;
                }
                self.resume_input();
                let mut target = intent.key;
                match key {
                    RowKey::Open => {
                        let info = self.records.page_info(target)?;
                        let id = self.ids.next_id::<OverlayId>().ok()?;
                        self.prompts.begin_overlay(id);
                        self.detail = Some(Detail {
                            id: DetailId {
                                owner: self.instance,
                                open: id.raw(),
                            },
                            info,
                            copy_focus: false,
                            result: None,
                        });
                    }
                    RowKey::All => {
                        if self.records.header_state() != HeaderCheckState::Checked {
                            self.dispatch(Action::SelectPage);
                        } else {
                            self.records.store.clear_anchor();
                        }
                    }
                    RowKey::Reset => self.records.store.clear_anchor(),
                    RowKey::Toggle(extend) => self.dispatch(Action::Toggle(target, extend)),
                    RowKey::Up(extend) | RowKey::Down(extend) => {
                        let (page, _) = self.records.current_page_slice();
                        let pos = page.iter().position(|r| r.id == target)?;
                        let next = if matches!(key, RowKey::Down(_)) {
                            Some(pos + 1)
                        } else {
                            pos.checked_sub(1)
                        };
                        // 遇到邊界時不得再次切換最後一列，已取消列仍可移入焦點。
                        if let Some(row) = next.and_then(|index| page.get(index)) {
                            target = row.id;
                            if extend && row.eligible {
                                self.dispatch(Action::Toggle(target, true));
                            }
                        }
                    }
                }
                self.records.store.set_current(Some(target));
                Some(row_mount(target))
            }
            RowEvent::Tab(id) | RowEvent::Copy(id) | RowEvent::Close(id) => {
                let d = self.detail.as_mut().filter(|d| d.id == id)?;
                let target = row_mount(d.info.row.id);
                match event {
                    RowEvent::Tab(_) => d.copy_focus = !d.copy_focus,
                    RowEvent::Copy(_) => {
                        d.copy_focus = true;
                        d.result = Some(deliver(d.info.code));
                    }
                    RowEvent::Close(_) => self.detail = None,
                    RowEvent::Key(..) => return None,
                }
                Some(target)
            }
        }
    }
}

/// <summary>僅供隔離視窗劇本。每次繪製執行一步，使用受控接收端核對內容，不碰使用者剪貼簿。</summary>
#[derive(Default)]
pub struct RecordWalk(u8);

impl RecordWalk {
    /// <summary>先在取消列檢查勾選與範圍，再經自管焦點交付複製和關閉。失敗時不輸出成功證據。</summary>
    pub fn step(
        &mut self,
        model: &Workbench,
        focus: Option<MountId>,
        host: &str,
    ) -> Option<RowEvent> {
        if model.screen != Screen::Records || self.0 > 6 || !model.test_output() {
            return None;
        }
        let row = |id, k| model.row_intent(id).map(|r| RowEvent::Key(r, k));
        let detail = model.detail();
        let result = match self.0 {
            0 => row(2415, RowKey::Down(true)),
            1 if focus == Some(row_mount(2414)) && model.records.store.selected_count() == 0 => {
                row(2414, RowKey::Toggle(false))
            }
            2 if model.records.store.selected_count() == 0 => row(2414, RowKey::Open),
            3 if detail.is_some_and(|d| {
                !d.info.row.eligible && !d.copy_focus && d.info.code == "PK-2414"
            }) =>
            {
                Some(RowEvent::Tab(detail?.id))
            }
            4 if detail?.copy_focus => Some(detail?.activate()),
            5 if detail?.copy_button().copied => Some(RowEvent::Close(detail?.id)),
            6 if detail.is_none()
                && focus == Some(row_mount(2414))
                && model.records.store.selected_count() == 0 =>
            {
                println!("紀錄明細 {host} PK-2414 停用列查閱、隔離複製與復焦通過");
                None
            }
            _ => None,
        };
        // 任一步不符合即終止，不允許後續關閉動作單獨產生成功記錄。
        self.0 = if result.is_some() { self.0 + 1 } else { 7 };
        result
    }

    /// <summary>只對符合劇本的完整文字回報確認。</summary>
    pub fn receive(code: &str) -> CopyResult {
        if code == "PK-2414" {
            CopyResult::Confirmed
        } else {
            CopyResult::Failed
        }
    }
}
