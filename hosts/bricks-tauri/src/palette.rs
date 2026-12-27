//! 網頁只宣告按鍵、查詢和結果識別。命令及業務條件留在工作台內核對。
use super::*;
use bricks_workbench::{Palette, PaletteKey as Nav};

#[derive(Deserialize, Serialize)]
#[serde(tag = "op", deny_unknown_fields)]
pub(super) enum Operation {
    Edit { value: String },
    Next,
    Previous,
    PageNext,
    PagePrevious,
    Home,
    End,
    Root,
    Back,
    Cancel,
    Confirm,
    Pick { key: u32 },
}

impl Operation {
    /// <summary>在序列化或計入重送快取前限制文字長度。</summary>
    pub(super) fn too_large(&self) -> bool {
        matches!(self,Self::Edit{value} if value.len()>4096)
    }
}

impl Session {
    /// <summary>查詢與每一列均來自同一版次，不傳輸敏感的業務參數。</summary>
    pub(super) fn commands(&self) -> Value {
        let Some(p) = self.model.palette() else {
            return Value::Null;
        };
        let items = p
            .rows()
            .map(|r| {
                json!({"key":r.id,"label":r.label,"group":r.group,
            "category":r.category,"active":r.active,"disabled":r.disabled})
            })
            .collect::<Vec<_>>();
        json!({"stamp":p.stamp().wire(),"path":p.path().items,"query":p.spec().query,
            "previous":p.range().start>0,"next":p.range().end<p.spec().matched_count,"status":p.status(),"items":items})
    }

    /// <summary>忽略舊畫面和卸載後的事件。選擇結果走一般發行程序，需要換色時仍等待兩個目標。</summary>
    pub(super) fn operate(&mut self, stamp: &str, operation: Operation) -> Result<(), BricksError> {
        let Some(s) = self
            .model
            .palette()
            .map(Palette::stamp)
            .filter(|s| s.wire() == stamp)
        else {
            return Ok(());
        };
        let nav = match operation {
            Operation::Edit { value } => {
                if !self.model.palette_query(s, &value) {
                    return Err(BricksError::invalid("palette.query"));
                }
                return Ok(());
            }
            Operation::Next => Nav::Next,
            Operation::Previous => Nav::Previous,
            Operation::PageNext => Nav::PageNext,
            Operation::PagePrevious => Nav::PagePrevious,
            Operation::Home => Nav::Home,
            Operation::End => Nav::End,
            Operation::Root => Nav::Root,
            Operation::Back => Nav::Back,
            Operation::Cancel => Nav::Cancel,
            Operation::Confirm => Nav::Confirm,
            Operation::Pick { key } => Nav::Pick(u64::from(key)),
        };
        if let Some(action) = self.model.palette_key(s, nav) {
            self.dispatch(action)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// <summary>舊搜尋、確認重送、未確認的外觀和卸載後查詢都不能再次發出命令。</summary>
    #[test]
    fn stale_results_and_pending_theme() -> Result<(), BricksError> {
        let mut s = Session::new(
            Workbench::at(Screen::Settings, std::path::PathBuf::new())?,
            false,
        )?;
        let first = s.model.open_palette()?.wire();
        s.operate(
            &first,
            Operation::Edit {
                value: "nordic".into(),
            },
        )?;
        s.operate(&first, Operation::Confirm)?;
        let current = s.commands()["stamp"]
            .as_str()
            .ok_or_else(|| BricksError::invalid("test.palette"))?
            .to_owned();
        assert!(s.visual.is_none());
        assert_ne!(first, current);
        let before = s.model.theme().publication_id;
        s.operate(&current, Operation::Confirm)?;
        assert!(s.visual.is_some());
        s.operate(&current, Operation::Confirm)?;
        assert_eq!(s.model.theme().publication_id, before);
        s.loading();
        assert!(s.visual.is_none());
        let next = s.model.open_palette()?.wire();
        s.operate(&first, Operation::Cancel)?;
        assert_eq!(s.commands()["stamp"], next);
        s.loading();
        assert!(s.commands().is_null());
        Ok(())
    }
}
