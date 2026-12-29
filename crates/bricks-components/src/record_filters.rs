//! 搜尋、取件區及可用狀態共同產生一份順序。選取保留在完整集合中，與可見結果分離。
use crate::{
    CalloutSpec, FilterChipSpec, PickupStatus, SemanticTone, StatCardSpec, TagSpec,
    apps::{PrintRecord, RECORD_FIXTURES, RecordsModel, STATIONS},
};
use bricks_tokens::MountId;

/// <summary>業務條件使用穩定鍵，避免兩個名稱相同的北站共用篩選狀態。</summary>
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordFacet {
    South,
    Riverside,
    Harbor,
    Available,
    Disabled,
}

impl RecordFacet {
    pub const ALL: [Self; 5] = [
        Self::South,
        Self::Riverside,
        Self::Harbor,
        Self::Available,
        Self::Disabled,
    ];

    /// <summary>取件區以站點識別查詢顯示名稱，狀態名稱與資料列一致。</summary>
    pub fn label(self) -> &'static str {
        let id = match self {
            Self::South => 0,
            Self::Riverside => 7,
            Self::Harbor => 8,
            Self::Available => return "可選取",
            Self::Disabled => return "已停用",
        };
        STATIONS
            .iter()
            .find(|s| s.id == id)
            .map_or("未指定", |s| s.secondary)
    }

    /// <summary>只顯示已啟用條件的關閉入口，移除與選取分開交付。</summary>
    pub fn tag(self) -> TagSpec<'static> {
        TagSpec {
            label: self.label(),
            tone: if self == Self::Disabled {
                SemanticTone::Warning
            } else {
                SemanticTone::Accent
            },
            closable: true,
            disabled: false,
        }
    }

    /// <summary>固定列舉只佔一個位元，與 UI 的按鈕掛載識別分開。</summary>
    const fn bit(self) -> u8 {
        1 << (self as u8)
    }
}

/// <summary>範例取件簿只含同年十二月的五個營業日。端點都包含在內，未指定範圍時不限制日期。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PickupRange {
    first: u8,
    last: u8,
}

impl PickupRange {
    /// <summary>拒絕逆序或超出示範資料日曆的範圍，避免在查詢時悄悄互換端點。</summary>
    pub const fn new(first: u8, last: u8) -> Option<Self> {
        if first >= 20 && first <= last && last <= 24 {
            Some(Self { first, last })
        } else {
            None
        }
    }

    /// <summary>提供給兩個日期編輯器讀回已套用的首天與末天。</summary>
    pub const fn days(self) -> (u8, u8) {
        (self.first, self.last)
    }
}

/// <summary>相同分類的條件取聯集，不同分類和文字查詢取交集，未指定的分類不限制資料。</summary>
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordFilters {
    bits: u8,
    pub period: Option<PickupRange>,
    pub pickup: Option<PickupStatus>,
}

impl RecordFilters {
    const AREAS: u8 =
        RecordFacet::South.bit() | RecordFacet::Riverside.bit() | RecordFacet::Harbor.bit();
    const STATES: u8 = RecordFacet::Available.bit() | RecordFacet::Disabled.bit();

    /// <summary>產生候選條件，必須等資料層接受候選順序後才可取代畫面狀態。</summary>
    pub const fn with(mut self, facet: RecordFacet, active: bool) -> Self {
        if active {
            self.bits |= facet.bit();
        } else {
            self.bits &= !facet.bit();
        }
        self
    }

    /// <summary>檢查指定條件是否啟用。</summary>
    pub const fn contains(self, facet: RecordFacet) -> bool {
        self.bits & facet.bit() != 0
    }

    /// <summary>未指定條件時可以直接回到文字搜尋結果。</summary>
    pub const fn is_empty(self) -> bool {
        self.bits == 0 && self.period.is_none() && self.pickup.is_none()
    }

    /// <summary>取得受控的篩選按鈕狀態，不將樣式當作按下狀態。</summary>
    pub fn chip(self, facet: RecordFacet, mount: MountId) -> FilterChipSpec<'static> {
        FilterChipSpec {
            mount,
            label: facet.label(),
            pressed: self.contains(facet),
        }
    }

    /// <summary>先檢查狀態與站點。未知站點僅在沒有地區條件時保留。</summary>
    pub fn accepts(self, row: PrintRecord) -> bool {
        self.passes(row).into_iter().all(|pass| pass)
    }

    /// <summary>條件與放寬建議共用順序。同組有多個勾選時，一次解除整個聯集。</summary>
    pub const GROUPS: [&'static str; 4] = ["取件區", "可用狀態", "取件日期", "取件進度"];

    /// <summary>只清除一組已套用條件，保留其他組與文字。未知索引不變更資料。</summary>
    pub fn without_group(mut self, group: usize) -> Self {
        match group {
            0 => {
                self.bits &= !Self::AREAS;
            }
            1 => {
                self.bits &= !Self::STATES;
            }
            2 => {
                self.period = None;
            }
            3 => {
                self.pickup = None;
            }
            _ => {}
        }
        self
    }

    /// <summary>每一組獨立求值，日期以明細中同一筆預約為準，不以目前排序位置推算。</summary>
    pub(crate) fn passes(self, row: PrintRecord) -> [bool; 4] {
        let status = if row.eligible {
            RecordFacet::Available
        } else {
            RecordFacet::Disabled
        };
        let eligible = self.bits & Self::STATES == 0 || self.contains(status);
        let area = self.bits & Self::AREAS == 0
            || match row.station_id {
                0 => self.contains(RecordFacet::South),
                7 => self.contains(RecordFacet::Riverside),
                8 => self.contains(RecordFacet::Harbor),
                _ => false,
            };
        if self.period.is_none() && self.pickup.is_none() {
            return [area, eligible, true, true];
        }
        let info = row.info();
        let day = self.period.is_none_or(|period| {
            info.and_then(|v| v.appointment.strip_prefix("12/"))
                .and_then(|s| s.get(..2))
                .and_then(|s| s.parse::<u8>().ok())
                .is_some_and(|n| (period.first..=period.last).contains(&n))
        });
        let pickup = self
            .pickup
            .is_none_or(|value| info.is_some_and(|v| v.status == value));
        [area, eligible, day, pickup]
    }
}

/// <summary>頁內、同一結果的其他頁及條件以外三個互斥範圍相加，等於可匯出的選取總數。</summary>
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RecordScope {
    pub total: usize,
    pub matched: usize,
    pub eligible: usize,
    pub on_page: usize,
    pub other_pages: usize,
    pub hidden: usize,
}

impl RecordsModel {
    /// <summary>取得已發布的篩選條件，候選被拒絕時不變。</summary>
    pub const fn filters(&self) -> RecordFilters {
        self.filters
    }

    /// <summary>判斷匯出票中的鍵是否存在於任一頁的正式結果。只看目前一頁會誤判其他頁。</summary>
    pub fn result_contains(&self, key: u32) -> bool {
        self.ordered[..self.matched].iter().any(|row| row.id == key)
    }

    /// <summary>依正式結果逐列計數，停用列永遠不增加選取數或可選數。</summary>
    pub fn scope_counts(&self) -> RecordScope {
        let rows = &self.ordered[..self.matched];
        let eligible = rows.iter().filter(|r| r.eligible).count();
        let selected = |r: &&PrintRecord| r.eligible && self.store.is_selected(r.id);
        let matched_selected = rows.iter().filter(selected).count();
        let on_page = self.current_page_slice().0.iter().filter(selected).count();
        RecordScope {
            total: RECORD_FIXTURES.len(),
            matched: rows.len(),
            eligible,
            on_page,
            other_pages: matched_selected.saturating_sub(on_page),
            hidden: self
                .prepare_export()
                .ready_count
                .saturating_sub(matched_selected),
        }
    }
}

/// <summary>由呈現層持有的格式化文字。數值計算不需要建立字串。</summary>
#[derive(Clone, Debug)]
pub struct StatText {
    label: &'static str,
    value: String,
    trend: String,
    tone: SemanticTone,
}

impl StatText {
    /// <summary>各框架借用同一組指標文字與語義色。</summary>
    pub fn spec(&self) -> StatCardSpec<'_> {
        StatCardSpec {
            label: self.label,
            value: &self.value,
            trend: &self.trend,
            tone: self.tone,
        }
    }
}

impl RecordScope {
    /// <summary>以全資料、停用數及目前結果內的選取來說明各指標的比較範圍。</summary>
    pub fn cards(self) -> [StatText; 3] {
        [
            StatText {
                label: "符合條件",
                value: format!("{} 筆", self.matched),
                trend: format!("全部 {} 筆", self.total),
                tone: SemanticTone::Accent,
            },
            StatText {
                label: "可選印件",
                value: format!("{} 筆", self.eligible),
                trend: format!("停用 {} 筆", self.matched.saturating_sub(self.eligible)),
                tone: SemanticTone::Success,
            },
            StatText {
                label: "結果內已選",
                value: format!("{} 筆", self.on_page.saturating_add(self.other_pages)),
                trend: format!("本頁 {} 筆", self.on_page),
                tone: SemanticTone::Neutral,
            },
        ]
    }

    /// <summary>只在匯出包含條件外的紀錄時提醒。純翻頁不觸發提示。</summary>
    pub fn warning(self) -> Option<CalloutSpec<'static>> {
        (self.hidden > 0).then_some(CalloutSpec {
            tone: SemanticTone::Warning,
            title: "匯出包含未顯示的選取",
            body: "匯出前可在確認視窗核對隱藏的編號。清除選取會取消全部勾選。",
            dismissible: false,
        })
    }

    /// <summary>把條件外筆數加入標題，不依靠警示顏色辨識。</summary>
    pub fn warning_title(self, title: &str) -> String {
        format!("{title}（{} 筆）", self.hidden)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PickupStatus::*, SearchAction};
    use bricks_tokens::{BricksError, CollectionId};

    /// <summary>每一項預估都重跑完整查詢驗證，跨越單頁大小，包含同組聯集、取消和多組衝突。</summary>
    #[test]
    fn suggestions_match_real_publications() -> Result<(), BricksError> {
        assert_eq!(PickupRange::new(19, 24), None);
        assert_eq!(PickupRange::new(24, 20), None);
        assert_eq!(PickupRange::new(21, 25), None);
        let mut model = RecordsModel::new(CollectionId::try_from(1)?)?;
        model.page_size = 1;
        for bits in 0..32 {
            for pickup in [None, Some(Pending), Some(Collected), Some(Cancelled)] {
                for period in [
                    None,
                    PickupRange::new(20, 20),
                    PickupRange::new(21, 23),
                    PickupRange::new(24, 24),
                ] {
                    for query in ["", " pk-24 ", "PK-2418", "2414", "不存在"] {
                        let filters = RecordFilters {
                            bits,
                            period,
                            pickup,
                        };
                        model.apply_filters(query, filters)?;
                        let counts = model.search_counts(query);
                        assert_eq!(counts.total(), 14);
                        assert_eq!(counts.visible(), model.scope_counts().matched);
                        if pickup == Some(Cancelled) {
                            assert_eq!(model.scope_counts().eligible, 0);
                        }
                        for (action, expected) in counts.suggestions() {
                            let (text, next) = match action {
                                SearchAction::RemoveFilter(i) => (query, filters.without_group(i)),
                                SearchAction::ClearQuery => ("", filters),
                                SearchAction::ClearFilters => (query, RecordFilters::default()),
                                SearchAction::Reset => ("", RecordFilters::default()),
                            };
                            model.apply_filters(text, next)?;
                            assert_eq!(model.scope_counts().matched, expected);
                            assert!(expected > 0);
                        }
                    }
                }
            }
        }
        Ok(())
    }
}
