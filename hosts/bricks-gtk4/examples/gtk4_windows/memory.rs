//! 僅用於 macOS 的前景診斷。取自己的分區合計，不輸出路徑、位址或逐物件內容。
use super::Result;
use std::process::Command;

/// <summary>保留系統工具的輸出單位與精度。分區名稱帶有位址，不能寫入紀錄。</summary>
fn zone<'a>(lines: &'a str, prefix: &str) -> Result<Vec<&'a str>> {
    let mut rows = lines.lines().filter(|line| line.starts_with(prefix));
    let fields: Vec<_> = rows
        .next()
        .ok_or("缺少配置區")?
        .split_whitespace()
        .skip(1)
        .collect();
    // 虛擬頁、常駐頁、髒頁、換出頁、配置筆數、配置量、碎片量、比率、區域數。
    if fields.len() != 9 || rows.next().is_some() {
        return Err("配置區摘要格式改變".into());
    }
    Ok(fields)
}

/// <summary>每百輪取一次包含圖形區域及配置器的摘要。只在視窗和回呼都已釋放後採樣。</summary>
pub(super) fn sample(row: usize) -> Result<()> {
    if row.is_multiple_of(500) {
        let (count, bytes) = tracking()?;
        eprintln!("mac-tracking,{row},{count},{bytes}");
    }
    let page = Command::new("/usr/bin/pagesize").output()?;
    let page_size = std::str::from_utf8(&page.stdout)?.trim().parse::<u64>()?;
    let out = Command::new("/usr/bin/vmmap")
        .args([
            "-summary",
            "-pages",
            "-wide",
            &std::process::id().to_string(),
        ])
        .env("LC_ALL", "C")
        .output()?;
    if !page.status.success() || !out.status.success() {
        return Err("未取得本程序的原生記憶體摘要".into());
    }
    let text = std::str::from_utf8(&out.stdout)?;
    let (regions, zones) = text.split_once("\nMALLOC ZONE ").ok_or("缺少配置器摘要")?;
    let all = zone(zones, "TOTAL ")?;
    let primary = zone(zones, "DefaultMallocZone_")?;
    let mut graphics = 0_u64;
    let mut matched = 0;
    for line in regions.lines() {
        // 從固定八個數值欄向前取，允許區域名稱含括號與空格。
        if [
            "CoreAnimation ",
            "CoreGraphics ",
            "IOAccelerator ",
            "IOKit ",
        ]
        .iter()
        .any(|prefix| line.starts_with(prefix))
        {
            graphics += line
                .split_whitespace()
                .rev()
                .nth(6)
                .ok_or("圖形區域資料不足")?
                .parse::<u64>()?;
            matched += 1;
        }
    }
    if matched == 0 {
        return Err("缺少圖形區域".into());
    }
    eprintln!(
        "mac-memory,{row},{page_size},{},{},{},{},{},{},{},{},{},{},{},{graphics}",
        all[1],
        all[2],
        all[3],
        all[4],
        primary[1],
        primary[2],
        primary[3],
        primary[4],
        primary[5],
        primary[6],
        matched,
    );
    Ok(())
}

/// <summary>只讀本程序的類別合計。先以已繪製的空白視窗校準，避免把欄位變動解讀為零。</summary>
fn tracking() -> Result<(usize, usize)> {
    let out = Command::new("/usr/bin/heap")
        .args(["--noContent", "-q", &std::process::id().to_string()])
        .env("LC_ALL", "C")
        .output()?;
    if !out.status.success() {
        return Err("本程序類別統計失敗".into());
    }
    let text = std::str::from_utf8(&out.stdout)?;
    if !text.contains("CLASS_NAME")
        || !text
            .lines()
            .any(|line| line.trim_end().ends_with("ObjC    AppKit"))
    {
        return Err("缺少 AppKit 類別統計".into());
    }
    let mut rows = text
        .lines()
        .filter(|line| line.split_whitespace().nth(3) == Some("NSTrackingArea"));
    let Some(row) = rows.next() else {
        return Ok((0, 0));
    };
    let fields: Vec<_> = row.split_whitespace().collect();
    if fields.get(3..) != Some(&["NSTrackingArea", "ObjC", "AppKit"][..]) || rows.next().is_some() {
        return Err("滑鼠追蹤區資料格式不符".into());
    }
    let count = fields[0].parse::<usize>()?;
    let bytes = fields[1].parse::<usize>()?;
    if count == 0 || bytes < count {
        return Err("滑鼠追蹤區對照無效".into());
    }
    Ok((count, bytes))
}

/// <summary>對照視窗透明、不接收焦點和指標。每次先等到首幀繪製，結束後驗證原生表面釋放。</summary>
struct Control(gtk4::Window);

impl Drop for Control {
    /// <summary>建立後即持有關窗責任，診斷工具拒絕取樣或等待失敗時也走同一路徑。</summary>
    fn drop(&mut self) {
        use gtk4::prelude::*;
        self.0.close();
    }
}

impl Control {
    /// <summary>不使用鏽磚樣式、元件和事件系統，只讓 GTK 建立一個空白表面。</summary>
    fn open() -> Result<Self> {
        use gtk4::prelude::*;
        let window = gtk4::Window::builder()
            .default_width(32)
            .default_height(32)
            .decorated(false)
            .focusable(false)
            .build();
        let control = Self(window);
        let window = &control.0;
        window.set_opacity(0.);
        window.set_visible(true);
        let surface = window.surface().ok_or("缺少對照表面")?;
        surface.set_input_region(Some(&gtk4::cairo::Region::create()));
        let clock = window.frame_clock().ok_or("空白視窗無繪製時鐘")?;
        let painted = std::rc::Rc::new(std::cell::Cell::new(false));
        let frame = painted.clone();
        let id = clock.connect_after_paint(move |_| frame.set(true));
        window.queue_draw();
        let result = super::pump("空白視窗映射", || {
            painted.get() && window.is_mapped() && surface.is_mapped()
        });
        clock.disconnect(id);
        result?;
        Ok(control)
    }

    /// <summary>先關窗再等候弱參考失效，排除正在退場的視窗物件。</summary>
    fn close(self) -> Result<()> {
        use gtk4::prelude::*;
        let surface = self.0.surface().ok_or("對照表面遺失")?.downgrade();
        let window = self.0.downgrade();
        drop(self);
        let closed = super::pump("空白視窗釋放", || {
            window.upgrade().is_none() && surface.upgrade().is_none()
        });
        if closed.is_err() {
            eprintln!(
                "window={} surface={} tops={}",
                window.upgrade().is_some(),
                surface.upgrade().is_some(),
                gtk4::Window::list_toplevels().len()
            );
        }
        closed
    }
}

/// <summary>先驗證系統工具在真實的活視窗上能找到指定類別，才接受關閉後的零讀值。</summary>
pub(super) fn calibrate() -> Result<()> {
    let anchor = Control::open()?;
    let (count, bytes) = tracking()?;
    anchor.close()?;
    if count == 0 {
        return Err("缺少活視窗追蹤區對照".into());
    }
    eprintln!("mac-control,1,{count},{bytes}");
    Ok(())
}

/// <summary>只建立和關閉空白視窗，確認追蹤區變化是否也出現在未掛載元件的環境。</summary>
pub(super) fn blank() -> Result<()> {
    calibrate()?;
    for step in 0..=100 {
        if step != 0 {
            Control::open()?.close()?;
        }
        if step % 50 == 0 {
            let (count, bytes) = tracking()?;
            println!("mac-blank,{step},{count},{bytes}");
        }
    }
    Ok(())
}
