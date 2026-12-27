//! 從登錄表列出所有元件與桌面宿主組合。規格推算和參考應用的證據分欄，禁止由能力旗標推斷已驗收。
#![forbid(unsafe_code)]
use bricks_adapters::plan_component_for_host;
use bricks_components::{COMPONENT_REGISTRY, CapabilityRecord, ComponentKind, HostKind};
use bricks_tokens::SurfaceStyle;
use std::io::{self, Write};

/// <summary>明確標示最小可重現流程，不將畫面相似或共用主題當作完整元件實證。</summary>
fn example(kind: ComponentKind, host: HostKind) -> Option<&'static str> {
    use ComponentKind::*;
    match kind {
        Button => Some("儲存、匯出與停用條件"),
        Switch => Some("深色模式開關與主題發布"),
        Checkbox => Some(match host {
            HostKind::Iced => "核取一列、部分選取文字、全選及翻頁",
            _ => "核取一列、混合態、全選可用列及翻頁",
        }),
        RadioGroup => Some("分別選擇直角與緊湊間距，儲存後讀回兩個值"),
        TextField => Some("工作區名稱與紀錄搜尋"),
        Combobox => Some("站名搜尋、地區區分與停用站"),
        NumberStepper => Some("每頁筆數由三筆增至四筆再減回三筆，六筆選取與多欄排序保留"),
        Pagination => Some("切換至第二頁且保留選取"),
        Badge => Some("跨頁及無搜尋結果時仍顯示可匯出的總數"),
        Progress => Some("以五筆可用列計算本頁進度，零可選列時隱藏"),
        EmptyState => Some("搜尋無結果後清除搜尋，五筆選取保留"),
        SegmentedControl => Some("依序選擇列表、卡片與表格，保留跨頁選取"),
        DataTable => Some("依取件區及編號升序，隱藏負責人、移動欄位並改為每頁三筆"),
        Accordion => Some("展開及收合篩選面板，已生效的條件仍可移除"),
        FilterChip => Some("南區或港區共十筆，再限定已停用只剩 2414"),
        Tag => Some("面板收合後移除南區，保留港區與已停用兩個條件"),
        StatCard => Some("統計全結果筆數、可選筆數與結果內已選數，隨條件更新"),
        Callout => Some("條件外仍勾選六筆，顯示匯出提醒，清除篩選後消失"),
        DataList => Some("選取頁內及頁外共六筆並匯出"),
        CopyButton => Some("已取消印件 PK-2414 仍可查閱，隔離接收完整編號後回到原列"),
        Tooltip => Some(match host {
            HostKind::Iced | HostKind::Gpui => {
                "自管焦點移到複製編號，核對浮層繪製後退出，明細及邏輯焦點保留"
            }
            HostKind::Tauri => "指標移進提示，核對描述和位置，退出後保留焦點，重開拒絕舊節點",
            _ => "明細內聚焦複製編號，按退出鍵只收起提示，保留明細和按鈕焦點",
        }),
        CommandPalette => Some("快速命令搜尋紫韻或卡片，執行後核對實際外觀或檢視"),
        Kbd => Some("頁首快速命令顯示平台對應的快捷鍵"),
        Breadcrumb => Some("由品牌或檢視與翻頁分組返回快速命令並清空查詢"),
        Dialog => Some(match host {
            HostKind::Gtk4 => "暫時子視窗確認匯出",
            HostKind::Egui => "模態層確認匯出",
            HostKind::Tauri => "網頁對話框確認匯出",
            _ => "頁內確認匯出，未證實模態焦點",
        }),
        // 這些操作僅在原生展廳重播。尾端的測試名稱供起始工程建包時逐一比對。
        OtpInput if host == HostKind::Egui => {
            Some("展廳 · 貼上含空白及連字號的五位數，再退格回到未完成 · controls_and_commands")
        }
        Slider if host == HostKind::Egui => {
            Some("展廳 · 把預算滑桿拖至右端，核對上限 12000 · controls_and_commands")
        }
        CurrencySwap if host == HostKind::Egui => {
            Some("展廳 · 對調兩種貨幣後左側為日元 10,000 · shared_card_positions_and_actions")
        }
        PriceTrendCard if host == HostKind::Egui => Some(
            "展廳 · 點擊首日票價，向右移動一天，再跳到最後一天 · shared_card_positions_and_actions",
        ),
        WeatherCard if host == HostKind::Egui => {
            Some("展廳 · 點擊週五預報，核對新增一筆通知 · shared_card_positions_and_actions")
        }
        ContextMenu if host == HostKind::Egui => {
            Some("展廳 · 點選退票申請，再按退出鍵收起確認面板 · shared_card_positions_and_actions")
        }
        SortableList if host == HostKind::Egui => Some(
            "展廳 · 拖動老街早餐，鍵盤預覽下一次移動後取消，保留已提交的順序 · carousel_and_itinerary",
        ),
        Carousel if host == HostKind::Egui => {
            Some("展廳 · 點擊左右按鈕跨越首尾，再向左拖動切至第二張 · carousel_and_itinerary")
        }
        SeatMap if host == HostKind::Egui => {
            Some("展廳 · 點擊已佔座位保留 15A，改選 11F 後總價變為 1954 · quote_and_seat")
        }
        DateRangePicker if host == HostKind::Egui => {
            Some("展廳 · 重選起訖日得到三晚，再切至下一年一月並返回 · quote_and_seat")
        }
        Dropzone if host == HostKind::Egui => {
            Some("展廳 · 點擊拖放區新增範例憑證再移除，保留一筆 · scroll_and_footer")
        }
        FloatingArrow if host == HostKind::Egui => {
            Some("展廳 · 捲動至定位示範，按左側並核對首選方向 · scroll_and_footer")
        }
        SonnerStack if host == HostKind::Egui => {
            Some("展廳 · 點擊連發，核對堆疊中有三筆通知 · scroll_and_footer")
        }
        ScrollArea if host == HostKind::Egui => {
            Some("展廳 · 捲動長頁後點擊票價欄並翻頁，確認命中位置 · scroll_and_footer")
        }
        BlockWidget if host == HostKind::Egui => Some(
            "展廳 · 進入工作台，置頂日期、跨欄搬移偏好、復原及重做 · workbench_keeps_live_state",
        ),
        _ => None,
    }
}

/// <summary>列出規格角色和玻璃材質的預期降級，保留每個未驗收項目供後續按編號核對。</summary>
fn main() -> io::Result<()> {
    // 只採用本機實測記錄，獨立的核心開發包沒有圖形工作區時保留原始覆蓋率。
    let path = std::env::args_os()
        .nth(1)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../hosts/evidence/bricks-pairs.tsv")
        });
    let evidence = if path.try_exists()? {
        std::fs::read_to_string(path)?
    } else {
        String::new()
    };
    let mut pairs = evidence.lines().skip(1);
    let invalid = || {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "元件實測記錄缺少、重複或不符合登錄順序",
        )
    };
    let mut out = io::BufWriter::new(io::stdout().lock());
    writeln!(
        out,
        "元件識別\t名稱\t分類\t層級\t核心引擎\t規格角色\t宿主\t能力推算\t玻璃材質推算\t應用流程\t可重跑操作\t獨立元件驗收"
    )?;
    for item in COMPONENT_REGISTRY {
        for host in [
            HostKind::Egui,
            HostKind::Gtk4,
            HostKind::Iced,
            HostKind::Gpui,
            HostKind::Tauri,
        ] {
            let plan = plan_component_for_host(
                item.kind,
                CapabilityRecord::baseline(host),
                SurfaceStyle::Glass,
                false,
            );
            let paired = if evidence.is_empty() {
                None
            } else {
                let fields = pairs
                    .next()
                    .ok_or_else(invalid)?
                    .split('\t')
                    .collect::<Vec<_>>();
                if fields.len() != 9
                    || fields[0] != item.id
                    || fields[1] != format!("{host:?}")
                    || fields[2].parse::<usize>().unwrap_or_default() == 0
                    || fields[3] == fields[4]
                    || fields[5] == fields[6]
                    || fields[3..7]
                        .iter()
                        .any(|x| x.len() != 16 || u64::from_str_radix(x, 16).is_err())
                    || fields[7].is_empty()
                    || fields[8].is_empty()
                {
                    return Err(invalid());
                }
                Some(format!("共用畫布 · {} → {}", fields[7], fields[8]))
            };
            let trace = example(item.kind, host).or(paired.as_deref());
            writeln!(
                out,
                "{}\t{}\t{:?}\t{:?}\t{}\t{}\t{:?}\t{:?}\t{:?}\t{}\t{}\t{}",
                item.id,
                item.display_name,
                item.category,
                item.tier,
                item.engine.unwrap_or("—"),
                item.aria_role,
                host,
                plan.support,
                plan.effective_surface,
                if trace.is_some() {
                    "有對應流程"
                } else {
                    "待補證據"
                },
                trace.unwrap_or("—"),
                if paired.is_some() {
                    "明暗操作通過"
                } else {
                    "待驗收"
                }
            )?;
        }
    }
    if pairs.next().is_some() {
        return Err(invalid());
    }
    out.flush()
}
