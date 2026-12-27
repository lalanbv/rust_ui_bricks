//! 網頁只能送出已投影列的鍵和命令，不提供接受任意字串的原生剪貼簿命令。
use super::*;
use bricks_workbench::{CopyResult, RowEvent, RowKey};

#[derive(Deserialize, Serialize)]
#[serde(tag = "op", deny_unknown_fields)]
pub(super) enum Operation {
    Up { extend: bool },
    Down { extend: bool },
    Toggle { extend: bool },
    All,
    Reset,
    Open,
    Close,
    HintObserved { ticket: String },
    Copy { ok: bool },
}

impl Session {
    /// <summary>操作後的焦點僅隨該次回覆交付。網頁寫入結果也必須核對當前明細識別。</summary>
    pub(super) fn record_op(&mut self, key: u32, stamp: &str, operation: Operation) -> Option<u32> {
        use Operation::*;
        let (event, outcome) = match operation {
            HintObserved { ticket } => {
                // 只接受隔離測試內目前取消列的提示證據。必須先完成提示檢查，再執行複製。
                if self.smoke
                    && self.model.test_output()
                    && let Some(d) = self.model.detail()
                    && d.info.row.id == key
                    && key == 2414
                    && d.id.wire() == stamp
                    && d.result.is_none()
                    && self.hint.matches(d.id, &ticket)
                {
                    self.hint_checked = Some(d.id);
                }
                return None;
            }
            Close | Copy { .. } => {
                let d = self.model.detail()?;
                if d.info.row.id != key || d.id.wire() != stamp {
                    return None;
                }
                match operation {
                    Copy { ok } => (
                        RowEvent::Copy(d.id),
                        if ok {
                            CopyResult::Confirmed
                        } else {
                            CopyResult::Failed
                        },
                    ),
                    _ => (RowEvent::Close(d.id), CopyResult::Failed),
                }
            }
            _ => {
                let row = self.model.row_intent(key)?;
                if choice_stamp(row.stamp) != stamp {
                    return None;
                }
                let op = match operation {
                    Up { extend } => RowKey::Up(extend),
                    Down { extend } => RowKey::Down(extend),
                    Toggle { extend } => RowKey::Toggle(extend),
                    Reset => RowKey::Reset,
                    All => RowKey::All,
                    Open => RowKey::Open,
                    HintObserved { .. } | Close | Copy { .. } => return None,
                };
                (RowEvent::Key(row, op), CopyResult::Failed)
            }
        };
        // 網頁劇本還要讀回關閉後的焦點才能重載；後端另核對本次確有複製和關閉取消列。
        let closing_copy = self.smoke
            && matches!(event, RowEvent::Close(_))
            && self.model.detail().is_some_and(|d| {
                self.hint_checked == Some(d.id)
                    && d.info.code == "PK-2414"
                    && !d.info.row.eligible
                    && d.copy_button().copied
            });
        let target = self.model.row_event(event, |_| outcome);
        if self.model.detail().is_none() {
            self.hint = tooltip::Hint::default();
            self.hint_checked = None;
        }
        let target = target?;
        let key = self.model.focused_row(target)?.key;
        if closing_copy && key == 2414 && self.model.records.store.selected_count() == 0 {
            self.detail_checked = true;
        }
        Some(key)
    }

    /// <summary>明細文字與核取資格分別來自模型，不在網頁根據停用樣式推測。</summary>
    pub(super) fn record_info(&self) -> Value {
        let Some(d) = self.model.detail() else {
            return Value::Null;
        };
        json!({"stamp":d.id.wire(),"id":d.info.row.id,"code":d.info.code,"title":d.info.row.title,
            "fields":d.fields(),"hint":d.copy_hint().text,"copy":d.copy_label(),"feedback":d.feedback(),"failed":d.result==Some(CopyResult::Failed)})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// <summary>錯號、舊畫面和頁面重載撤銷的寫入回覆都不會套用到新明細。</summary>
    #[test]
    fn stale_copy_and_row_key_are_ignored() -> Result<(), BricksError> {
        let mut s = Session::new(
            Workbench::at(Screen::Records, std::path::PathBuf::new())?,
            false,
        )?;
        let initial = choice_stamp(s.model.choice_stamp(ChoiceKind::Checkbox));
        s.record_op(2414, &initial, Operation::Open);
        let old = s.record_info()["stamp"]
            .as_str()
            .ok_or_else(|| BricksError::invalid("test.detail"))?
            .to_owned();
        assert_eq!(s.record_info()["hint"], "只複製編號，可貼回搜尋欄。");
        s.record_op(2414, &old, Operation::HintObserved { ticket: "1".into() });
        assert!(s.hint_checked.is_none());
        s.record_op(2418, &old, Operation::Copy { ok: true });
        assert_eq!(s.record_info()["feedback"], "");
        s.record_op(2414, &old, Operation::Copy { ok: false });
        assert_eq!(s.record_info()["failed"], true);
        s.loading();
        s.record_op(2414, &initial, Operation::Open);
        assert!(s.record_info().is_null());
        let next = choice_stamp(s.model.choice_stamp(ChoiceKind::Checkbox));
        s.record_op(2414, &next, Operation::Open);
        s.record_op(2414, &old, Operation::Copy { ok: true });
        s.record_op(2414, &old, Operation::Close);
        assert_eq!(s.record_info()["feedback"], "");
        assert_eq!(s.record_info()["id"], 2414);
        Ok(())
    }
}
