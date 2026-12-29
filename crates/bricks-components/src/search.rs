//! 搜尋與獨立篩選條件的交集。只統計呼叫端提供的資料，不取得文字、資料列或選取的所有權。

/// <summary>使用者選定的放寬方式。索引對應呼叫端傳入的條件順序。</summary>
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum SearchAction {
    RemoveFilter(usize),
    ClearFilters,
    ClearQuery,
    Reset,
}

/// <summary>一份完整資料快照的計數。每次換條件或換資料時重建，不能只統計當頁。</summary>
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SearchCounts<const N: usize> {
    total: usize,
    visible: usize,
    in_scope: usize,
    matching_query: usize,
    excluded_by_one: [usize; N],
}

impl<const N: usize> Default for SearchCounts<N> {
    /// <summary>建立空白計數器，零個篩選條件時仍可只搜尋文字。</summary>
    fn default() -> Self {
        Self {
            total: 0,
            visible: 0,
            in_scope: 0,
            matching_query: 0,
            excluded_by_one: [0; N],
        }
    }
}

impl<const N: usize> SearchCounts<N> {
    /// <summary>每列呼叫一次，回傳是否顯示。未啟用的條件傳 true，同組多選先由呼叫端合併。</summary>
    pub fn record(&mut self, matches_query: bool, filters: [bool; N]) -> bool {
        self.total += 1;
        self.matching_query += usize::from(matches_query);
        let mut excluded = None;
        for (index, passes) in filters.into_iter().enumerate() {
            if !passes {
                // 同時被兩組擋下時，單獨放寬任何一組都無法顯示這筆資料。
                if excluded.is_some() {
                    return false;
                }
                excluded = Some(index);
            }
        }
        if let Some(index) = excluded {
            self.excluded_by_one[index] += usize::from(matches_query);
            return false;
        }
        self.in_scope += 1;
        self.visible += usize::from(matches_query);
        matches_query
    }

    /// <summary>尚未套用搜尋與篩選的資料總數。</summary>
    pub fn total(&self) -> usize {
        self.total
    }

    /// <summary>同時符合搜尋與所有條件的筆數。</summary>
    pub fn visible(&self) -> usize {
        self.visible
    }

    /// <summary>忽略文字搜尋時，目前篩選範圍內有多少筆資料。</summary>
    pub fn in_scope(&self) -> usize {
        self.in_scope
    }

    /// <summary>零結果時依序建議可找回資料的動作與執行後筆數。優先保留文字和其他條件。</summary>
    pub fn suggestions(&self) -> impl Iterator<Item = (SearchAction, usize)> + '_ {
        let empty = self.visible == 0 && self.total > 0;
        let single = self.excluded_by_one.iter().any(|&count| count > 0);
        self.excluded_by_one
            .iter()
            .enumerate()
            .filter_map(move |(index, &count)| {
                (empty && count > 0).then_some((SearchAction::RemoveFilter(index), count))
            })
            .chain(
                (empty && !single && self.matching_query > 0)
                    .then_some((SearchAction::ClearFilters, self.matching_query)),
            )
            .chain(
                (empty && self.in_scope > 0).then_some((SearchAction::ClearQuery, self.in_scope)),
            )
            .chain(
                (empty && self.matching_query == 0 && self.in_scope == 0)
                    .then_some((SearchAction::Reset, self.total)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// <summary>窮舉三個條件的真值表及任意資料子集。每個建議都要與實際解除條件後的重查一致。</summary>
    #[test]
    fn recovery_matches_a_fresh_query() {
        for dataset in 0_u16..256 {
            for enabled in 0_u8..8 {
                let rows = (0_u8..8).filter(|row| dataset & (1 << row) != 0);
                let recount = |mask: u8| rows.clone().filter(|row| row & mask == mask).count();
                let mut counts = SearchCounts::<2>::default();
                for row in rows.clone() {
                    let passes = |bit: u8| enabled & bit == 0 || row & bit != 0;
                    assert_eq!(
                        counts.record(passes(1), [passes(2), passes(4)]),
                        row & enabled == enabled
                    );
                }
                assert_eq!(counts.total(), rows.clone().count());
                assert_eq!(counts.visible(), recount(enabled));
                assert_eq!(counts.in_scope(), recount(enabled & !1));
                let empty = dataset != 0 && counts.visible() == 0;
                assert_eq!(counts.suggestions().next().is_some(), empty);
                for (action, count) in counts.suggestions() {
                    let kept = match action {
                        SearchAction::RemoveFilter(index) => enabled & !(2 << index),
                        SearchAction::ClearFilters => enabled & 1,
                        SearchAction::ClearQuery => enabled & !1,
                        SearchAction::Reset => 0,
                    };
                    assert!(count > 0);
                    assert_eq!(count, recount(kept));
                }
                for index in 0..2 {
                    let single = SearchAction::RemoveFilter(index);
                    assert_eq!(
                        counts.suggestions().any(|(a, _)| a == single),
                        empty && recount(enabled & !(2 << index)) > 0
                    );
                }
            }
        }
    }

    /// <summary>純文字搜尋只有一個可行動作，真正的空資料集不建議重設。</summary>
    #[test]
    fn query_only() {
        let mut counts = SearchCounts::<0>::default();
        assert_eq!(counts.suggestions().next(), None);
        assert!(!counts.record(false, []));
        assert!(counts.suggestions().eq([(SearchAction::ClearQuery, 1)]));
    }
}
