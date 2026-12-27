//! 單一掛載、固定集合的受控組合框參考模型。時間、文字、列與可見性證據由測試提供。

/// <summary>一筆候選。標籤允許重複，同一頁內的鍵必須唯一。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row<'a> {
    pub key: u64,
    pub incarnation: u64,
    pub label: &'a str,
    pub enabled: bool,
}

/// <summary>掛載內不可重用的流水號。不同種類的票不可互換。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stamp {
    mount: u64,
    serial: u64,
}

/// <summary>一次可取消的等待，尚未向供應者發出請求。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Delay(Stamp);

/// <summary>一次實際查詢。查詢文字相同也會取得不同的票。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Query(Stamp);

/// <summary>單欄表單的一次凍結，僅供檢驗交付前的失效時機。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Submission(Stamp);

/// <summary>一次導覽的投影要求。再次走回同一列仍須有新的可見性證據。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target<'a> {
    stamp: Stamp,
    row: Row<'a>,
}

impl<'a> Target<'a> {
    /// <summary>供宿主定位的唯讀資料，宿主不能改寫待確認的目標。</summary>
    pub fn row(self) -> Row<'a> {
        self.row
    }
}

/// <summary>已送交應用但尚未核准的值提議，沿用本次導覽的唯一識別。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Proposal<'a>(Target<'a>);

impl<'a> Proposal<'a> {
    /// <summary>取得這一次提議所指的完整列。</summary>
    pub fn row(self) -> Row<'a> {
        self.0.row
    }
}

/// <summary>單一替換查詢的呈現階段。成功零筆和查詢失敗分開。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Popup<'a> {
    Closed,
    Waiting(Delay),
    Loading(Query),
    Ready(&'a [Row<'a>]),
    Failed,
    DuplicateKey,
    OverCapacity,
}

/// <summary>宿主正規化後的輸入。已被輸入法消費的鍵即使晚到也要保留來源。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input<'a> {
    Compose,
    Finish(u64, Option<&'a str>),
    ConsumedByIme,
    Edit(&'a str),
    Retry,
    Down,
    Up,
    Enter,
    Escape,
    Leave,
}

/// <summary>一個輸入只產生一個路由決定。交還上層不表示已提交表單。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route<'a> {
    Ignored,
    Editor,
    Handled,
    Parent,
    Propose(Proposal<'a>),
    Exhausted,
}

/// <summary>表單凍結前的檢查。空值是否允許由欄位規則決定。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate<'a> {
    Blocked,
    Stable(Option<Row<'a>>),
}

/// <summary>同一回合的可觀察狀態。待投影列與可供輔助技術指向的列分開。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct View<'a> {
    pub value: Option<Row<'a>>,
    pub draft: Option<&'a str>,
    pub composition: Option<u64>,
    pub popup: Popup<'a>,
    pub target: Option<Target<'a>>,
    pub active: Option<Row<'a>>,
    pub pending: Option<Proposal<'a>>,
}

/// <summary>只由視窗寫入者推進。輸入序號在捕捉時給定，須按序路由。</summary>
#[derive(Debug)]
pub struct Combo<'a> {
    clock: Stamp,
    last_input: Option<u64>,
    frozen: Option<Submission>,
    view: View<'a>,
}

impl<'a> Combo<'a> {
    /// <summary>每次重掛由外部提供不重用的掛載識別。</summary>
    pub fn new(mount: u64, value: Option<Row<'a>>) -> Self {
        Self {
            clock: Stamp { mount, serial: 0 },
            last_input: None,
            frozen: None,
            view: View {
                value,
                draft: None,
                composition: None,
                popup: Popup::Closed,
                target: None,
                active: None,
                pending: None,
            },
        }
    }

    /// <summary>取得快照，外部修改副本不影響這個掛載。</summary>
    pub fn view(&self) -> View<'a> {
        self.view
    }

    /// <summary>只有穩定值可以進入表單快照，失焦不會清除未解決的文字。</summary>
    pub fn gate(&self) -> Gate<'a> {
        let v = self.view;
        if v.composition.is_some()
            || v.pending.is_some()
            || v.draft.is_some()
            || v.value.is_some_and(|row| !row.enabled)
        {
            return Gate::Blocked;
        }
        Gate::Stable(v.value)
    }

    /// <summary>固定欄位與規則下，只容許一張待交付票。正式值在該票有效期間不可變。</summary>
    pub fn freeze(&mut self) -> Option<Submission> {
        if self.frozen.is_some() || self.gate() == Gate::Blocked {
            return None;
        }
        let ticket = Submission(self.next_stamp()?);
        self.frozen = Some(ticket);
        Some(ticket)
    }

    /// <summary>模擬驗證通過後的最後檢查。成功也要消耗票，無法重複交付。</summary>
    pub fn deliver(&mut self, ticket: Submission) -> bool {
        if self.frozen != Some(ticket) {
            return false;
        }
        self.frozen = None;
        self.gate() != Gate::Blocked
    }

    /// <summary>應用重設同一值也撤銷舊提議。保留計數器，避免同鍵重設後舊票復活。</summary>
    pub fn reset(&mut self, value: Option<Row<'a>>) {
        self.close();
        self.frozen = None;
        self.view.value = value;
        self.view.draft = None;
        self.view.pending = None;
        self.view.composition = None;
    }

    /// <summary>彈層失效時立刻斷開所有查詢與位置引用，值提議有自己的生命週期。</summary>
    fn close(&mut self) {
        self.view.popup = Popup::Closed;
        self.view.target = None;
        self.view.active = None;
    }

    /// <summary>流水號用盡時拒絕新工作，既有清理與回復不依賴下一個號碼。</summary>
    fn next_stamp(&mut self) -> Option<Stamp> {
        // 與原生物件提案一致，內部識別保留零與最大值。業務鍵不受此限制。
        let next = self.clock.serial.checked_add(1)?;
        if next == u64::MAX {
            return None;
        }
        self.clock.serial = next;
        Some(self.clock)
    }

    /// <summary>正式輸入立即撤回舊發布資格。等待只延後下一次發送。</summary>
    fn edit(&mut self, text: &'a str) -> Route<'a> {
        self.close();
        self.frozen = None;
        self.view.pending = None;
        self.view.draft = Some(text);
        let Some(stamp) = self.next_stamp() else {
            return Route::Exhausted;
        };
        self.view.popup = Popup::Waiting(Delay(stamp));
        Route::Handled
    }

    /// <summary>只允許目前等待計時器啟動一次查詢，失效計時器不消耗請求識別。</summary>
    pub fn start(&mut self, delay: Delay) -> Option<Query> {
        if self.view.popup != Popup::Waiting(delay) {
            return None;
        }
        self.view.popup = Popup::Closed;
        let query = Query(self.next_stamp()?);
        self.view.popup = Popup::Loading(query);
        Some(query)
    }

    /// <summary>先核票再驗證候選。回傳是否消耗當前票，失敗也只能完成一次。</summary>
    pub fn finish(&mut self, query: Query, result: Option<&'a [Row<'a>]>) -> bool {
        if self.view.popup != Popup::Loading(query) {
            return false;
        }
        self.view.popup = Popup::Failed;
        if let Some(rows) = result {
            // 慢速參考模型逐列比對，避免共用待驗證的產品索引。
            self.view.popup = if rows.len() > 64 {
                Popup::OverCapacity
            } else if rows
                .iter()
                .enumerate()
                .any(|(i, row)| rows[..i].iter().any(|prev| prev.key == row.key))
            {
                Popup::DuplicateKey
            } else {
                Popup::Ready(rows)
            };
        }
        true
    }

    /// <summary>以當前快照的列順序移動，跳過停用列，到端點即停。</summary>
    fn navigate(&mut self, down: bool) -> Route<'a> {
        let Popup::Ready(rows) = self.view.popup else {
            return Route::Handled;
        };
        let current = self
            .view
            .target
            .and_then(|target| rows.iter().position(|row| row.key == target.row.key));
        let next = if down {
            rows[current.map_or(0, |i| i + 1)..]
                .iter()
                .find(|row| row.enabled)
        } else {
            rows[..current.unwrap_or(rows.len())]
                .iter()
                .rfind(|row| row.enabled)
        };
        if let Some(&row) = next {
            let Some(stamp) = self.next_stamp() else {
                return Route::Exhausted;
            };
            self.view.active = None;
            self.view.target = Some(Target { stamp, row });
        }
        Route::Handled
    }

    /// <summary>宿主確認目標可見且語義節點有效後，才允許確認。舊回覆不清除新目標。</summary>
    pub fn expose(&mut self, target: Target<'a>) -> bool {
        if self.view.target != Some(target) || self.view.active.is_some() {
            return false;
        }
        self.view.active = Some(target.row);
        true
    }

    /// <summary>目前節點即將回收。先撤銷舊引用，再為同一邏輯列請求新證據。</summary>
    pub fn recycle(&mut self, target: Target<'a>) -> Option<Target<'a>> {
        if self.view.target != Some(target) {
            return None;
        }
        self.view.active = None;
        self.view.target = None;
        let next = Target {
            stamp: self.next_stamp()?,
            row: target.row,
        };
        self.view.target = Some(next);
        Some(next)
    }

    /// <summary>確認先佔用提議槽並關閉候選，外部取得提議後才可回覆。</summary>
    fn confirm(&mut self) -> Route<'a> {
        if let Some(target) = self.view.target {
            if self.view.active == Some(target.row) {
                let proposal = Proposal(target);
                self.close();
                self.view.pending = Some(proposal);
                return Route::Propose(proposal);
            }
        }
        if self.gate() == Gate::Blocked {
            return Route::Handled;
        }
        Route::Parent
    }

    /// <summary>應用在重新核對資格後回覆。拒絕時保留草稿以供更正或退出。</summary>
    pub fn resolve(&mut self, proposal: Proposal<'a>, accepted: bool) -> bool {
        if self.view.pending != Some(proposal) {
            return false;
        }
        self.view.pending = None;
        if accepted {
            self.view.value = Some(proposal.row());
            self.view.draft = None;
        }
        true
    }

    /// <summary>分派本掛載的有序輸入。組字結束攜帶開始序號，避免遲到事件結束新組字。</summary>
    pub fn input(&mut self, id: u64, input: Input<'a>) -> Route<'a> {
        if self.last_input.is_some_and(|last| id <= last) {
            return Route::Ignored;
        }
        self.last_input = Some(id);
        if let Input::Finish(start, text) = input {
            if self.view.composition != Some(start) {
                return Route::Ignored;
            }
            self.view.composition = None;
            // 取消組字只恢復原草稿。由使用者明確重試才再次查詢。
            return match text {
                Some(text) => self.edit(text),
                None => Route::Handled,
            };
        }
        if self.view.composition.is_some() || input == Input::ConsumedByIme {
            return Route::Editor;
        }
        match input {
            Input::Compose => {
                self.close();
                self.frozen = None;
                self.view.pending = None;
                self.view.composition = Some(id);
                Route::Editor
            }
            Input::Edit(text) => self.edit(text),
            Input::Retry => {
                if let Some(text) = self.view.draft {
                    if self.view.pending.is_none() {
                        return self.edit(text);
                    }
                }
                Route::Ignored
            }
            Input::Up | Input::Down => {
                if self.view.popup != Popup::Closed {
                    return self.navigate(input == Input::Down);
                }
                // 面板已關閉時，待答提議和未解草稿仍屬欄位，不能移動父列表。
                if self.view.pending.is_some() {
                    return Route::Handled;
                }
                match self.view.draft {
                    Some(text) => self.edit(text),
                    None => Route::Parent,
                }
            }
            Input::Enter => self.confirm(),
            Input::Leave => {
                self.close();
                Route::Parent
            }
            Input::Escape => {
                if self.view.draft.is_some() {
                    self.reset(self.view.value);
                    return Route::Handled;
                }
                Route::Parent
            }
            Input::ConsumedByIme | Input::Finish(..) => Route::Editor,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// <summary>CMB-15。耗盡時保留正式值、阻止錯誤提交，仍可退出並清理。</summary>
    #[test]
    fn exhausted_clock_allows_rollback() {
        let mut combo = Combo::new(1, None);
        combo.clock.serial = u64::MAX - 2;
        combo.input(1, Input::Edit("甲"));
        let Popup::Waiting(delay) = combo.view().popup else {
            panic!("應當可以建立最後一張等待票");
        };
        assert_eq!(combo.start(delay), None);
        assert_eq!(combo.gate(), Gate::Blocked);
        assert_eq!(combo.input(2, Input::Edit("乙")), Route::Exhausted);
        assert_eq!(combo.input(3, Input::Escape), Route::Handled);
        assert_eq!(combo.gate(), Gate::Stable(None));
    }
}
