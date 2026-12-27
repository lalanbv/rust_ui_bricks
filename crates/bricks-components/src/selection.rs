//! 一次讀取列表的可選範圍與選取票。比例只計本頁可操作列，匯出則包含頁外選取。
use crate::{BadgeSpec, EmptyStateSpec, ProgressSpec, SemanticTone, apps::RecordsModel};

/// <summary>同一輪摘要。沒有可選列時不顯示虛假的零進度或全部完成。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordSummary {
    pub eligible: usize,
    pub selected: usize,
    pub off_page: usize,
    pub badge: BadgeSpec<'static>,
    pub progress: Option<ProgressSpec<'static>>,
    pub empty: Option<EmptyStateSpec<'static>>,
}

impl RecordsModel {
    /// <summary>使用跟匯出相同的穩定選取鍵，搜尋暫時隱藏的資料仍列入總數。</summary>
    pub fn summary(&self) -> RecordSummary {
        let (rows, count) = self.current_page_slice();
        let ticket = self.prepare_export();
        let eligible = rows.iter().filter(|r| r.eligible).count();
        let selected = rows
            .iter()
            .filter(|r| r.eligible && self.store.is_selected(r.id))
            .count();
        let progress = (selected * 100)
            .checked_div(eligible)
            .map(|percent| ProgressSpec {
                label: "本頁已選",
                percent: percent as u8,
                circular: false,
                tone: if selected == eligible {
                    SemanticTone::Success
                } else {
                    SemanticTone::Accent
                },
            });
        let empty = if count == 0 && !self.filters().is_empty() {
            Some(EmptyStateSpec {
                title: "目前條件沒有符合的印件",
                description: "可移除部分條件或清除全部篩選，原有選取會保留。",
                action_label: Some("清除篩選"),
            })
        } else if count == 0 {
            Some(EmptyStateSpec {
                title: "查無符合的紀錄",
                description: if ticket.ready_count > 0 {
                    "已選的紀錄仍可匯出。清除搜尋即可返回列表。"
                } else {
                    "請改用印件名稱、編號或負責人搜尋。"
                },
                action_label: Some("清除搜尋"),
            })
        } else if eligible == 0 {
            Some(EmptyStateSpec {
                title: "本頁沒有可選的紀錄",
                description: "停用的印件可供查閱，但不列入匯出。",
                action_label: None,
            })
        } else {
            None
        };
        RecordSummary {
            eligible,
            selected,
            off_page: ticket.off_page_count,
            empty,
            progress,
            badge: BadgeSpec {
                label: "可匯出",
                count: Some(ticket.ready_count as u32),
                tone: if ticket.ready_count == 0 {
                    SemanticTone::Neutral
                } else {
                    SemanticTone::Accent
                },
                dot_only: false,
            },
        }
    }
}

impl RecordSummary {
    /// <summary>宿主呈現文字時才建立字串。資料快照及每次查詢均無須字串配置。</summary>
    pub fn badge_text(&self) -> String {
        format!(
            "{} {} 筆",
            self.badge.label,
            self.badge.count.unwrap_or_default()
        )
    }

    /// <summary>用實際筆數補充比例，讀取進度不依賴顏色。</summary>
    pub fn page_text(&self) -> String {
        if let Some(p) = self.progress {
            return format!(
                "{} {} / {}　·　頁外 {} 筆",
                p.label, self.selected, self.eligible, self.off_page
            );
        }
        format!("頁外 {} 筆", self.off_page)
    }
}
