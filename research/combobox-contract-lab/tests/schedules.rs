//! 四輪正式編輯與查詢的全部有序交錯，逐次回覆比較三個發布策略。
use bricks_combobox_contract_lab::{Combo, Input, Popup, Row};

#[derive(Clone, Copy, Debug)]
enum Step {
    Edit(usize),
    Send(usize),
    Reply(usize),
}

#[derive(Default)]
struct Totals {
    cases: usize,
    eligible: usize,
    stale: usize,
    false_accept: [usize; 3],
    false_reject: [usize; 3],
    affected: [usize; 3],
}

/// <summary>從固定腳本直接算出發布時間區間，不讀模型內部的票或狀態。</summary>
fn replay(trace: &[Step], words: [&str; 4], totals: &mut Totals) {
    let mut combo = Combo::new(7, None);
    let mut tickets = [None; 4];
    let mut draft = None;
    let mut latest_sent = None;
    let mut affected = [false; 3];
    let pages = std::array::from_fn::<_, 4, _>(|i| {
        [Row {
            key: i as u64,
            incarnation: 1,
            label: words[i],
            enabled: true,
        }]
    });

    for (time, &step) in trace.iter().enumerate() {
        match step {
            Step::Edit(i) => {
                draft = Some(words[i]);
                combo.input(time as u64, Input::Edit(words[i]));
            }
            Step::Send(i) => {
                let Popup::Waiting(timer) = combo.view().popup else {
                    panic!("遺失計時器 {trace:?}");
                };
                tickets[i] = Some(combo.start(timer).unwrap());
                latest_sent = Some(i);
            }
            Step::Reply(i) => {
                // 腳本先保證發送早於回覆，因此只需找下一個編輯的時間界線。
                let end = trace
                    .iter()
                    .position(|s| matches!(s, Step::Edit(j) if *j == i + 1));
                let expected = end.is_none_or(|t| time < t);
                let before = combo.view();
                let published = combo.finish(tickets[i].unwrap(), Some(&pages[i]));
                let outcomes = [draft == Some(words[i]), latest_sent == Some(i), published];
                for (strategy, actual) in outcomes.into_iter().enumerate() {
                    totals.false_accept[strategy] += usize::from(actual && !expected);
                    totals.false_reject[strategy] += usize::from(!actual && expected);
                    affected[strategy] |= actual != expected;
                }
                if expected {
                    totals.eligible += 1;
                    assert_eq!(combo.view().popup, Popup::Ready(&pages[i]), "{trace:?}");
                } else {
                    totals.stale += 1;
                    assert_eq!(combo.view(), before, "{trace:?}");
                }
                assert_eq!(published, expected, "{trace:?} {words:?}");
            }
        }
    }
    for (count, failed) in totals.affected.iter_mut().zip(affected) {
        *count += usize::from(failed);
    }
    totals.cases += 1;
}

/// <summary>輸入與發送固定交替，每個已發送但未回覆的請求都能成為下一事件。</summary>
fn enumerate(trace: &mut Vec<Step>, next: usize, pending: u8, totals: &mut Totals) {
    if next == 8 && pending == 0 {
        for bits in 0..16 {
            let words = std::array::from_fn(|i| if bits & (1 << i) == 0 { "北" } else { "南" });
            replay(trace, words, totals);
        }
        return;
    }
    if next < 8 {
        let i = next / 2;
        let (step, added) = if next % 2 == 0 {
            (Step::Edit(i), 0)
        } else {
            (Step::Send(i), 1 << i)
        };
        trace.push(step);
        enumerate(trace, next + 1, pending | added, totals);
        trace.pop();
    }
    for i in 0..4 {
        if pending & (1 << i) != 0 {
            trace.push(Step::Reply(i));
            enumerate(trace, next, pending & !(1 << i), totals);
            trace.pop();
        }
    }
}

/// <summary>CMB-04。逐回覆計算誤收和誤拒，另計至少一次出錯的完整腳本數。</summary>
#[test]
fn all_four_search_interleavings() {
    let mut totals = Totals::default();
    enumerate(&mut Vec::with_capacity(12), 0, 0, &mut totals);
    println!(
        "腳本 {}，有效 {}，過期 {}，誤收 {:?}，誤拒 {:?}，受影響腳本 {:?}",
        totals.cases,
        totals.eligible,
        totals.stale,
        totals.false_accept,
        totals.false_reject,
        totals.affected
    );
    // 逆向插入回覆時各有 1、4、7、10 個位置，文字每輪各有兩種。
    assert_eq!(totals.cases, 4 * 7 * 10 * 16);
    assert_eq!(totals.eligible + totals.stale, totals.cases * 4);
    assert_eq!(totals.false_reject, [0; 3]);
    assert_eq!((totals.eligible, totals.stale), (6688, 11232));
    assert_eq!(totals.false_accept, [5616, 2208, 0]);
    assert_eq!(totals.affected, [3600, 1888, 0]);
}
