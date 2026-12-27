//! 搜尋、取件區及可用狀態共同產生一份順序。選取保留在完整集合中，與可見結果分離。
use crate::{
    CalloutSpec, FilterChipSpec, SemanticTone, StatCardSpec, TagSpec,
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

/// <summary>相同分類的條件取聯集，不同分類和文字查詢取交集，未指定的分類不限制資料。</summary>
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordFilters(u8);

impl RecordFilters {
    const AREAS: u8 =
        RecordFacet::South.bit() | RecordFacet::Riverside.bit() | RecordFacet::Harbor.bit();
    const STATES: u8 = RecordFacet::Available.bit() | RecordFacet::Disabled.bit();

    /// <summary>產生候選條件，必須等資料層接受候選順序後才可取代畫面狀態。</summary>
    pub const fn with(self, facet: RecordFacet, active: bool) -> Self {
        if active {
            Self(self.0 | facet.bit())
        } else {
            Self(self.0 & !facet.bit())
        }
    }

    /// <summary>檢查指定條件是否啟用。</summary>
    pub const fn contains(self, facet: RecordFacet) -> bool {
        self.0 & facet.bit() != 0
    }

    /// <summary>未指定條件時可以直接回到文字搜尋結果。</summary>
    pub const fn is_empty(self) -> bool {
        self.0 == 0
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
        let status = if row.eligible {
            RecordFacet::Available
        } else {
            RecordFacet::Disabled
        };
        if self.0 & Self::STATES != 0 && !self.contains(status) {
            return false;
        }
        self.0 & Self::AREAS == 0
            || match row.station_id {
                0 => self.contains(RecordFacet::South),
                7 => self.contains(RecordFacet::Riverside),
                8 => self.contains(RecordFacet::Harbor),
                _ => false,
            }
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
