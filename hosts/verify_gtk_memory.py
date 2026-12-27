"""<summary>逐輪核對 GTK 的樣式名稱、空白視窗及實際互動。原版保留問題作為陽性對照。</summary>"""
from contextlib import redirect_stdout
from io import StringIO
from pathlib import Path
import re
import sys

import verify_windows

EVIDENCE = Path(__file__).resolve().parent / "evidence/gtk4-memory-macos-arm64"


def check(valid, message):
    """<summary>以明確失敗代替可被最佳化關閉的斷言。</summary>"""
    if not valid:
        raise ValueError(message)


def read_profile(text, variant):
    """<summary>依產生順序讀取每一筆。不同實驗程序分別校準，禁止用另一份記錄填補缺值。</summary>"""
    records = iter(text.splitlines())

    def take(section, cycle, size):
        """<summary>名稱、階段、筆數和數字格式必須完全相符。</summary>"""
        line = next(records, "").split(",")
        check(line[:2] == ["mac-" + section, str(cycle)] and len(line) == size + 2,
              f"{variant} 第 {cycle} 輪缺少 {section} 或欄位錯誤")
        return line[2:]

    def counts(section, cycle):
        """<summary>同一程序同一類別的總大小需與校準所得單筆大小相符。</summary>"""
        count, size = map(int, take(section, cycle, 2))
        check(count >= 0 and size >= 0 and (count == 0) == (size == 0), "追蹤區計數無效")
        if section == "control":
            check(count > 0 and size >= count and size % count == 0, "活視窗校準不完整")
            return size // count
        check(size == count * width, "追蹤區數量與位元組數不符")
        return count

    native = variant in ("stock", "fixed")
    check(native or variant in ("before", "after"), "未知實驗")
    blank, full, zones = [], [], []
    if native:
        width = counts("control", 1)
        blank = [counts("blank", step) for step in (0, 50, 100)]
        width = counts("control", 1)
    for step in range(0, 1001, 100):
        if native and step % 500 == 0:
            full.append(counts("tracking", step))
        raw = take("memory", step, 13)
        page, resident, dirty, swapped, total, main, md, ms, nodes = map(int, raw[:9])
        regions, graphics = map(int, raw[11:])
        check(page > 0 and page & (page - 1) == 0 and 0 < main <= resident
              and 0 <= md <= dirty <= resident and md <= main and 0 <= ms <= swapped
              and 0 < nodes <= total and regions > 0 and graphics >= 0, "原生配置器欄位矛盾")
        check(all(re.fullmatch(r"[0-9]+(?:[.][0-9]+)?[BKMG]?", value) for value in raw[9:11]),
              "配置量或碎片量格式錯誤")
        zones.append((page, total, graphics))
    check(next(records, None) is None and len({r[0] for r in zones}) == 1, "多餘紀錄或頁大小變更")
    if native:
        growth = 2 if variant == "stock" else 0
        check(blank == [blank[0] + growth * i for i in (0, 50, 100)], "空白視窗的追蹤區趨勢不符")
        check(full == [full[0] + growth * i for i in (0, 500, 1000)], "完整視窗的追蹤區趨勢不符")
        if not growth:
            check(full == [0, 0, 0], "歸還後仍有滑鼠追蹤區")
    return blank, full, zones


def verify(directory=EVIDENCE, variants=None):
    """<summary>重用視窗驗收器的完整終態要求，額外核對四十一筆常駐量、十一筆分區與樣式識別。</summary>"""
    if variants is None:
        verify(directory, ("before", "after", "stock", "fixed"))
        print("核對載入路徑後的再測")
        verify(directory / "replay", ("stock", "fixed"))
        print("原始壓縮檔重新建置後的再測")
        verify(directory / "rebuilt", ("stock", "fixed"))
        return
    for variant in variants:
        blank, full, zones = read_profile((directory / (variant + ".txt")).read_text(encoding="utf-8"), variant)
        with redirect_stdout(StringIO()):
            count, rss = verify_windows.verify(directory / (variant + ".csv"),
                                                classes="serial" if variant == "before" else "pooled")
        print(variant, f"樣式識別 {count} 個，常駐量 {rss[0]} → {rss[-1]} KiB，峰值 {max(rss)} KiB，"
              f"配置筆數 {zones[0][1]} → {zones[-1][1]}")
        if full:
            print("空白視窗", blank, "實際互動", full)


if __name__ == "__main__":
    if len(sys.argv) == 1:
        verify()
    elif len(sys.argv) == 2:
        verify(Path(sys.argv[1]), ("stock", "fixed"))
    else:
        raise SystemExit("用法  python3 -B hosts/verify_gtk_memory.py [同版對照資料夾]")
