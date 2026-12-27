"""<summary>離線重算本輪桌面、向量動畫、資源歸還和交付比對證據。歷史報告仍由 verify_preview 核對。</summary>"""
from contextlib import redirect_stdout
from hashlib import sha256
from io import StringIO
from pathlib import Path
import re

import verify_latency
import verify_windows

ROOT = Path(__file__).resolve().parent
EVIDENCE = ROOT / "evidence"
RUN = EVIDENCE / "integrated-macos-arm64"
HOSTS = ("egui", "gtk4", "iced", "gpui", "tauri")


def check(condition, name):
    """<summary>在停用語言內建斷言的情況下仍拒絕缺漏與異常。</summary>"""
    if not condition:
        raise ValueError(name)


def read(name):
    """<summary>只讀取固定驗收目錄的 UTF-8 紀錄。</summary>"""
    return (RUN / (name + ".txt")).read_text(encoding="utf-8")


def allocations(data):
    """<summary>每條路徑各自核對迭代次數、配置、釋放、位元組以及百分位數順序。</summary>"""
    rows = data.splitlines()
    check(len(rows) == 80, "配置量測缺列")
    seen = set()
    for row in rows[:-1]:
        match = re.fullmatch(
            r"\[0GC PROOF\] (\w+) +iters=10000 allocs=0 reallocs=0 deallocs=0 bytes=0/0/0/0 "
            r"p50=(\d+)ns p95=(\d+)ns p99=(\d+)ns max=(\d+)ns", row)
        check(match and match[1] not in seen, row)
        seen.add(match[1])
        timings = list(map(int, match.groups()[1:]))
        check(timings == sorted(timings), row)
    check(re.fullmatch(
        r"十萬幀時間軸及全圖層取樣 [\d.]+ms Stats \{ allocations: 0, deallocations: 0, "
        r"reallocations: 0, bytes_allocated: 0, bytes_deallocated: 0, bytes_reallocated: 0 \}", rows[-1]),
        "向量取樣次數或配置數異常")


def desktop(text):
    """<summary>依程式獨立拆分，防止同一個正常結案掩蓋另一個視窗未釋放。</summary>"""
    results = [line for line in text.splitlines() if line.startswith("test result:")]
    tests = [re.match(r"test result: ok\. (\d+) passed; 0 failed; 0 ignored;", row) for row in results]
    check(all(tests) and sum(int(test[1]) for test in tests) == 200, "桌面測試數或結果不符")
    expected = {f"{host}_{view}" for host in HOSTS for view in ("settings", "records")}
    parts = re.split(r"^檢查 (\w+)$", text, flags=re.M)
    check(len(parts) == 27 and set(parts[1::2]) == expected | {
        "relm4_scope", "gtk4_lifecycle", "gtk4_windows"}, "視窗情境缺漏")
    for name, report in zip(parts[1::2], parts[2::2]):
        if name in expected:
            closed = [line for line in report.splitlines() if line.startswith("視窗結案 ")]
            check(len(closed) == 1 and closed[0].endswith(" 未結案 0"), name + " 未正確結案")


def comparison():
    """<summary>從固定畫面和配對範圍出發，比較雜湊清單和重建後逐圖相符的操作證明。</summary>"""
    shots = {f"bricks-{name}-1180.png" for name in (
        "home", "board", "catalog", "studio", "dashboard", "settings", "records")}
    shots.update(f"bricks-{name}-450.png" for name in ("settings", "records", "catalog"))
    names = {"egui/" + name for name in shots} | {"bricks-pairs.tsv", "component-coverage.tsv"}
    checksums = read("sha256").splitlines()
    expected = {sha256((EVIDENCE / name).read_bytes()).hexdigest() + "  " + name for name in names}
    check(len(checksums) == len(expected) and set(checksums) == expected, "畫面或配對資料已變更")
    data = read("consumer")
    check(set(re.findall(r"^比對通過 (.+)$", data, re.M)) == shots, "起始工程畫面不完整")
    check("暫停後圖示逐像素一致" in data and re.search(r"區域 [1-9]\d* 個像素改變", data), "動畫驗收缺漏")
    check(len(set(re.findall(r"^展廳通過 (\w+)$", data, re.M))) == 14, "起始工程驗收不完整")
    variants = {f"{host} {mode} 通過 89 項" for host in ("Egui", "Gtk4", "Iced", "Gpui", "Tauri")
                for mode in ("light", "dark")}
    check(variants.issubset(read("pairs").splitlines()), "明暗配對紀錄缺漏")


def verify():
    """<summary>從逐筆事件重新計算報告，再核對視窗世代、動態圖示、外部程式與擷取結果。</summary>"""
    desktop(read("desktop"))
    allocations(read("allocations"))
    comparison()
    report = StringIO()
    with redirect_stdout(report):
        verify_latency.verify(RUN)
    check(report.getvalue() == read("latency"), "延遲報告與實測原始檔不符")
    verify_windows.verify(RUN / "windows.csv")
    print("鏽磚本輪驗收紀錄一致，含 200 項測試、13 個視窗、79 條核心路徑、動態取樣及 10 張反向比對")


if __name__ == "__main__":
    verify()
