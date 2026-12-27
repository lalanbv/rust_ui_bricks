//! 比較按鍵逐列尋找與發布時建立前後索引。只計算工作量，不測牆鐘時間。

/// <summary>每個間隙各存一個向上和向下目標，用切片長度表示沒有下一項。</summary>
struct Links {
    gaps: Vec<[usize; 2]>,
}

impl Links {
    /// <summary>正向與反向各走一次，抵達端點時保留目前列。</summary>
    fn build(enabled: &[bool]) -> Self {
        let end = enabled.len();
        let mut gaps = vec![[end; 2]; end + 1];
        let mut previous = end;
        let mut next = end;
        for i in 0..end {
            if enabled[i] {
                previous = i;
            }
            gaps[i + 1][0] = previous;
            let reverse = end - i - 1;
            if enabled[reverse] {
                next = reverse;
            }
            gaps[reverse][1] = next;
        }
        Self { gaps }
    }

    /// <summary>無起點時從頭或尾進入。上移查左側間隙，下移查右側間隙。</summary>
    fn step(&self, current: Option<usize>, down: bool) -> Option<usize> {
        let end = self.gaps.len() - 1;
        let gap = match (current, down) {
            (Some(i), true) => i + 1,
            (Some(i), false) => i,
            (None, true) => 0,
            (None, false) => end,
        };
        let target = self.gaps[gap][usize::from(down)];
        if target == end {
            return current;
        }
        Some(target)
    }
}

/// <summary>獨立逐列查找，回傳實際檢查的資格數，端點不循環。</summary>
fn scan(enabled: &[bool], current: Option<usize>, down: bool) -> (Option<usize>, usize) {
    let mut count = 0;
    let mut candidate = match (current, down) {
        (None, true) => Some(0),
        (None, false) => enabled.len().checked_sub(1),
        (Some(i), true) => i.checked_add(1),
        (Some(i), false) => i.checked_sub(1),
    };
    while let Some(i) = candidate {
        let Some(&eligible) = enabled.get(i) else {
            break;
        };
        count += 1;
        if eligible {
            return (Some(i), count);
        }
        candidate = if down {
            i.checked_add(1)
        } else {
            i.checked_sub(1)
        };
    }
    (current, count)
}

/// <summary>逐一驗證零到十列的所有資格分布，涵蓋無起點、每個位置及兩個方向。</summary>
#[test]
fn every_small_page_matches_scan() {
    let mut comparisons = 0;
    for n in 0..=10 {
        for mask in 0..(1 << n) {
            let enabled: Vec<_> = (0..n).map(|i| mask & (1 << i) != 0).collect();
            let links = Links::build(&enabled);
            for start in 0..=n {
                let current = (start < n).then_some(start);
                for down in [false, true] {
                    assert_eq!(
                        links.step(current, down),
                        scan(&enabled, current, down).0,
                        "列數 {n}，資格 {mask:b}，起點 {current:?}，向下 {down}"
                    );
                    comparisons += 1;
                }
            }
        }
    }
    assert_eq!(comparisons, 40962);
}

/// <summary>固定首兩鍵向下，之後上下交替。每次發布重新建表，不跨頁沿用。</summary>
#[test]
fn count_work_for_short_and_long_lived_pages() {
    for n in [64, 4096] {
        for sparse in [false, true] {
            let mut enabled = vec![!sparse; n];
            enabled[0] = true;
            enabled[n - 1] = true;
            for keys in [2, 16, 128] {
                let links = Links::build(&enabled);
                let mut current = None;
                let mut inspected = 0;
                for k in 0..keys {
                    let down = k == 0 || k % 2 == 1;
                    let (target, count) = scan(&enabled, current, down);
                    assert_eq!(links.step(current, down), target);
                    inspected += count;
                    current = target;
                }
                let stride = if sparse { n - 1 } else { 1 };
                assert_eq!(inspected, 1 + (keys - 1) * stride);
                println!(
                    "列數 {n}，僅首尾啟用 {sparse}，按鍵 {keys}，掃描 {inspected}，建表讀取 {}，索引查找 {keys}，表內容 {} 位元組",
                    2 * n,
                    std::mem::size_of_val(links.gaps.as_slice())
                );
            }
        }
    }
}

/// <summary>綁定一份不可變資格快照，只記住最後一次實際跨過的相鄰可用列。</summary>
struct Cursor<'a> {
    enabled: &'a [bool],
    current: Option<usize>,
    pair: Option<(usize, usize)>,
}

impl<'a> Cursor<'a> {
    /// <summary>換快照時必須重建游標，禁止把舊位置套在新順序。</summary>
    fn new(enabled: &'a [bool]) -> Self {
        Self {
            enabled,
            current: None,
            pair: None,
        }
    }

    /// <summary>命中已知相鄰列可省去資格掃描，其他路徑沿用逐列檢查。</summary>
    fn step(&mut self, down: bool) -> usize {
        if let (Some(i), Some((left, right))) = (self.current, self.pair) {
            if (down && i == left) || (!down && i == right) {
                self.current = Some(if down { right } else { left });
                return 0;
            }
        }
        let (next, count) = scan(self.enabled, self.current, down);
        if let (Some(i), Some(j)) = (self.current, next) {
            if i != j {
                self.pair = Some((i.min(j), i.max(j)));
            }
        }
        self.current = next;
        count
    }
}

/// <summary>所有八列資格分布及八次按鍵序列，逐步對照獨立建表的目標。</summary>
#[test]
fn adjacent_pair_stays_local_to_one_snapshot() {
    for mask in 0..256 {
        let enabled = std::array::from_fn::<_, 8, _>(|i| mask & (1 << i) != 0);
        let links = Links::build(&enabled);
        for keys in 0..256 {
            let mut cursor = Cursor::new(&enabled);
            let mut current = None;
            for i in 0..8 {
                let down = keys & (1 << i) != 0;
                current = links.step(current, down);
                cursor.step(down);
                assert_eq!(
                    cursor.current, current,
                    "資格 {mask:b}，按鍵 {keys:b}，步 {i}"
                );
            }
        }
    }
}

/// <summary>三種同長腳本檢查快取的適用範圍，包含每步換向與每兩步換向。</summary>
#[test]
fn compare_locality_on_the_same_page() {
    for stride in [1, 2048] {
        let mut enabled = vec![false; 4097];
        for eligible in enabled.iter_mut().step_by(stride) {
            *eligible = true;
        }
        let index = Links::build(&enabled);
        for directions in [
            [true, false, true, false],
            [true, true, false, false],
            [true; 4],
        ] {
            let mut cursor = Cursor::new(&enabled);
            let mut plain = 0;
            let mut cached = 0;
            let mut current = None;
            for i in 0..128 {
                let down = if i == 0 {
                    true
                } else {
                    directions[(i - 1) % 4]
                };
                let (next, count) = scan(&enabled, current, down);
                plain += count;
                cached += cursor.step(down);
                current = index.step(current, down);
                assert_eq!(current, next);
                assert_eq!(cursor.current, next);
            }
            println!("間距 {stride}，方向 {directions:?}，掃描 {plain}，只記一對 {cached}");
            assert!(cached <= plain);
        }
    }
}

/// <summary>用相同方向腳本量測單頁的完整導覽工作，含索引建立及釋放。</summary>
fn run_page(page: &[bool], keys: &[bool], strategy: usize) -> usize {
    let mut sum = 0;
    let mut current = None;
    match strategy {
        0 => {
            for &down in keys {
                current = scan(page, current, down).0;
                sum += current.unwrap_or(page.len());
            }
        }
        1 => {
            let mut cursor = Cursor::new(page);
            for &down in keys {
                cursor.step(down);
                sum += cursor.current.unwrap_or(page.len());
            }
        }
        _ => {
            let links = Links::build(page);
            for &down in keys {
                current = links.step(current, down);
                sum += current.unwrap_or(page.len());
            }
        }
    }
    sum
}

/// <summary>先預熱及核對輸出，再輪換順序重算中位數。時間只作觀察，不設跨機門檻。</summary>
#[test]
#[ignore = "純量計時請以 release 模式單獨執行"]
fn measure_page_cost() {
    use std::{hint::black_box, time::Instant};
    for n in [65, 4097] {
        let pages = if n == 65 { 2048 } else { 64 };
        for stride in [1, (n - 1) / 2] {
            let mut page = vec![false; n];
            for item in page.iter_mut().step_by(stride) {
                *item = true;
            }
            for (length, run) in [(2, 1), (128, 1), (128, 2), (128, 128)] {
                let keys: Vec<_> = (0..length)
                    .map(|i| i == 0 || ((i - 1) / run) % 2 == 0)
                    .collect();
                let expected = run_page(&page, &keys, 0);
                for strategy in 0..3 {
                    assert_eq!(run_page(&page, &keys, strategy), expected);
                }
                let mut samples = std::array::from_fn::<_, 3, _>(|_| Vec::with_capacity(15));
                for round in 0..15 {
                    for slot in 0..3 {
                        let strategy = (round + slot) % 3;
                        let start = Instant::now();
                        for _ in 0..pages {
                            black_box(run_page(black_box(&page), black_box(&keys), strategy));
                        }
                        samples[strategy].push(start.elapsed().as_nanos() as f64 / pages as f64);
                    }
                }
                let median = samples.map(|mut row| {
                    row.sort_by(f64::total_cmp);
                    row[7].round() as u64
                });
                println!(
                    "每頁奈秒 列 {n} 間距 {stride} 鍵 {length} 換向間隔 {run} 掃描、相鄰、建表 {median:?}"
                );
            }
        }
    }
}
