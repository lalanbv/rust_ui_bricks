//! 同一頁面只容許一筆明細提示。原生程序持有幾何票據，網頁僅回傳量測命令的序號。
use super::*;
use bricks_adapters::tooltip::{TooltipGeometry, TooltipLayout, TooltipRect};
use bricks_workbench::DetailId;

#[derive(Deserialize, Serialize)]
#[serde(tag = "op", deny_unknown_fields)]
pub(super) enum Step {
    Measure {
        anchor: [i32; 4],
        viewport: [i32; 4],
        size: [i32; 2],
        opening: bool,
    },
    Observe {
        ticket: String,
        actual: [i32; 4],
    },
}

/// <summary>同一時間只持有一份待確認的版面，不保留指標移動歷史或網頁節點。</summary>
#[derive(Default)]
pub(super) struct Hint {
    owner: Option<DetailId>,
    layout: TooltipLayout,
    pending: Option<(u64, TooltipGeometry)>,
    confirmed: Option<u64>,
}

/// <summary>網頁與原生程序皆使用視口內的整數邏輯像素，先檢查非空與座標溢出。</summary>
fn rect([x, y, width, height]: [i32; 4]) -> Option<TooltipRect> {
    if width <= 0 || height <= 0 {
        return None;
    }
    x.checked_add(width)?;
    y.checked_add(height)?;
    Some(TooltipRect {
        x,
        y,
        width,
        height,
    })
}

impl Hint {
    /// <summary>只接受本輪確實核對過的序號，缺少量測、已重排或已換代都不產生驗收結果。</summary>
    pub(super) fn matches(&self, id: DetailId, ticket: &str) -> bool {
        self.owner == Some(id) && self.confirmed.is_some_and(|n| n.to_string() == ticket)
    }

    /// <summary>量測以已驗證的訊息序號定址，錯號不消耗當輪資格。實際位置偏移時同一形狀退回行內。</summary>
    fn apply(&mut self, id: DetailId, sequence: u64, step: Step) -> Value {
        match step {
            Step::Measure {
                anchor,
                viewport,
                size,
                opening,
            } => {
                if opening || self.owner != Some(id) {
                    self.layout.close();
                }
                self.owner = Some(id);
                self.pending = None;
                self.confirmed = None;
                if let (Some(anchor), Some(viewport)) = (rect(anchor), rect(viewport))
                    && size[0] > 0
                    && size[1] > 0
                    && let Ok(Some(panel)) = self.layout.measure(anchor, viewport, size)
                    && let Some(ticket) = self.layout.pending()
                {
                    self.pending = Some((sequence, ticket));
                    return json!({"ticket":sequence.to_string(),"panel":[panel.x,panel.y,panel.width,panel.height]});
                }
                Value::Null
            }
            Step::Observe { ticket, actual } => {
                if self.owner != Some(id) {
                    return Value::Bool(false);
                }
                let Some((n, receipt)) = self.pending else {
                    return Value::Bool(false);
                };
                if n.to_string() != ticket {
                    return Value::Bool(false);
                }
                self.pending = None;
                let ok = rect(actual).is_some_and(|r| self.layout.acknowledge(receipt, r));
                self.confirmed = ok.then_some(n);
                Value::Bool(ok)
            }
        }
    }
}

impl Session {
    /// <summary>沿用已核對的頁面、掛載與命令序列，額外檢查目前查閱列及明細世代。</summary>
    pub(super) fn hint_step(&mut self, key: u32, stamp: &str, sequence: u64, step: Step) -> Value {
        let Some(d) = self.model.detail() else {
            return Value::Null;
        };
        if d.info.row.id != key || d.id.wire() != stamp || d.copy_hint().description().is_none() {
            return Value::Null;
        }
        self.hint.apply(d.id, sequence, step)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detail::Operation;

    /// <summary>跨明細、跨頁以及同座標重新量測都會撤銷舊資格，錯號不妨礙真實回覆。</summary>
    #[test]
    fn only_the_latest_browser_measurement_can_confirm() -> Result<(), BricksError> {
        let mut s = Session::new(
            Workbench::at(Screen::Records, std::path::PathBuf::new())?,
            false,
        )?;
        let initial = choice_stamp(s.model.choice_stamp(ChoiceKind::Checkbox));
        s.record_op(2414, &initial, Operation::Open);
        let d = s
            .model
            .detail()
            .ok_or_else(|| BricksError::invalid("test.no_detail"))?;
        let stamp = d.id.wire();
        let measure = |opening| Step::Measure {
            anchor: [50, 50, 20, 20],
            viewport: [0, 0, 200, 180],
            size: [60, 25],
            opening,
        };
        let ack = |n: u64, x| Step::Observe {
            ticket: n.to_string(),
            actual: [x, 25, 60, 25],
        };
        assert_eq!(
            s.hint_step(2414, &stamp, 1, measure(true))["panel"],
            json!([30, 25, 60, 25])
        );
        assert_eq!(s.hint_step(2414, &stamp, 2, measure(false))["ticket"], "2");
        assert!(s.hint_step(2414, "old", 3, ack(2, 30)).is_null());
        assert!(s.hint_step(2418, &stamp, 4, ack(2, 30)).is_null());
        assert_eq!(s.hint_step(2414, &stamp, 5, ack(1, 30)), false);
        assert_eq!(s.hint_step(2414, &stamp, 6, ack(2, 30)), true);
        assert_eq!(s.hint_step(2414, &stamp, 7, ack(2, 30)), false);
        assert!(s.hint.matches(d.id, "2"));
        s.hint_step(2414, &stamp, 8, measure(false));
        assert!(!s.hint.matches(d.id, "2"));
        assert_eq!(s.hint_step(2414, &stamp, 9, ack(8, 31)), false);
        assert!(s.hint_step(2414, &stamp, 10, measure(false)).is_null());
        assert_eq!(s.hint_step(2414, &stamp, 11, measure(true))["ticket"], "11");
        s.loading();
        assert!(s.hint_step(2414, &stamp, 12, ack(11, 30)).is_null());
        assert!(s.hint.pending.is_none());
        Ok(())
    }
}
