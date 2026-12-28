"""<summary>在隔離資料目錄依序執行兩種網頁，核對雙區塊的發布順序和明暗配對。</summary>"""
from pathlib import Path
import platform
import sys
from tempfile import TemporaryDirectory

import pairs
import smoke

REPORT = Path(__file__).resolve().parent / "evidence/integrated-macos-arm64/web-sync.txt"
RELOAD = "第一個目標已確認，重載撤銷未完成候選"
COMPLETE = "兩個目標均確認，已確認本機頁面基準及深色發布"


def cases():
    """<summary>從通用視窗測試取出原始操作及應讀回的結果，不另造儲存與匯出流程。</summary>"""
    return [(name, required, args) for name, required, args in smoke.scenarios()
            if name in ("tauri_settings", "tauri_records")]


def verify(text):
    """<summary>第一頁補確認一次，換色時沉默，下一頁恢復相同基準並取回原回覆，最後再換色。</summary>"""
    text, marker, layout = text.partition("寬窄窗交接\n")
    if not marker:
        raise ValueError("缺少寬窄窗交接")
    layout, marker, direct = layout.partition("交接中直接銷毀\n")
    if not marker:
        raise ValueError("缺少交接中直接銷毀")
    verify_layout(layout, "關閉")
    verify_layout(direct, "直接銷毀")
    sections = text.split("劇本 ")
    scenarios = cases()
    if len(sections) != 3 or sections[0] or len(scenarios) != 2:
        raise ValueError("網頁重載缺少完整的兩個視窗")
    for (name, required, _), section in zip(scenarios, sections[1:]):
        title, _, log = section.partition("\n")
        if title != name or any(marker not in log for marker in required):
            raise ValueError(f"{name} 操作或重載結果不全")
        smoke.validate_close(name, log)
        # 兩份隔離資料都是從空目錄開始。設定頁先連續更新四次，紀錄頁直接換色。
        start, stable, request = (2, 6, 6) if name == "tauri_settings" else (1, 1, 2)
        expected = [
            f"安裝起點 頁 1 基準 {start} 深色 false",
            "安裝查詢狀態 頁 1 請求 1",
            *(f"安裝完成 發布 {revision} 深色 false" for revision in range(start, stable + 1)),
            f"安裝查詢狀態 頁 1 請求 {request}",
            f"安裝停止修改 頁 1 請求 {request}",
            RELOAD,
            f"安裝起點 頁 2 基準 {stable} 深色 false",
            f"安裝完成 發布 {stable} 深色 false",
            f"安裝讀回 發布 {stable} 深色 false",
            f"安裝完成 發布 {stable + 2} 深色 true",
            COMPLETE,
            "視窗結案 原生銷毀 世代 1 資源 3 訂閱 0 未結案 0",
        ]
        transitions = [line for line in log.splitlines()
                       if line.startswith(("安裝", "操作區", "視窗結案", "第一個目標", "兩個目標"))]
        if transitions != expected or not log.endswith(expected[-1] + "\n"):
            raise ValueError(f"{name} 網頁查詢、恢復或原生關窗順序錯誤 {transitions}")


def verify_layout(text, termination):
    """<summary>新區不能接收舊區確認。兩次換位沿用最後發布，第三次只有預留和撤銷。</summary>"""
    sections = text.split("劇本 ")
    scenarios = cases()
    if len(sections) != 3 or sections[0] or len(scenarios) != 2:
        raise ValueError("缺少操作區重排情境")
    for (name, required, _), section in zip(scenarios, sections[1:]):
        title, _, log = section.partition("\n")
        if title != name or any(marker not in log for marker in required):
            raise ValueError(f"{name} 換位前的操作或重載結果不全")
        smoke.validate_close(name, log)
        request, revision = (9, 8) if name == "tauri_settings" else (5, 3)
        expected = [
            RELOAD,
            "操作區 2 編輯器已確認，要求窄窗",
            "操作區 2 保留下一輪 3",
            f"操作區 3 新基準 請求 {request} 發布 {revision}",
            "操作區 3 拒絕已卸載節點的確認",
            f"操作區 3 已安裝 窄窗 true 發布 {revision}",
            "操作區 3 保留下一輪 4",
            f"操作區 4 新基準 請求 {request + 2} 發布 {revision}",
            "操作區 4 拒絕已卸載節點的確認",
            f"操作區 4 已安裝 窄窗 false 發布 {revision}",
            COMPLETE,
            "操作區 4 保留下一輪 5",
            f"操作區 {termination}已撤銷接手、掛載等待與輸入",
            "視窗結案 原生銷毀 世代 1 資源 3 訂閱 0 未結案 0",
        ]
        transitions = [line for line in log.splitlines()
                       if line.startswith(("安裝", "操作區", "視窗結案", "第一個目標", "兩個目標"))]
        if transitions != expected or not log.endswith(expected[-1] + "\n"):
            raise ValueError(f"{name} 操作區替換或關窗順序錯誤 {transitions}")


def compare_pairs(directory):
    """<summary>對照既有 89 項的輸入次數、操作、判定和明暗各自的開始及完成畫面指紋。</summary>"""
    table = pairs.FILE.read_text(encoding="utf-8")
    pairs.read(table)
    for dark in (False, True):
        actual = pairs.run(directory, dark, "Tauri", "tauri", None)
        for row in table.splitlines()[1:]:
            key, host, count, a, b, c, d, script, result = row.split("\t")
            before, after = (c, d) if dark else (a, b)
            if host == "Tauri" and actual[key] != (count, before, after, script, result):
                raise ValueError(f"網頁配對有差異 {key}")


def run(directory, record):
    """<summary>全部視窗與明暗配對都通過才允許寫入。一般重跑不改動既有證據。</summary>"""
    logs = []
    for name, required, args in cases():
        normal = smoke.check(name, required, *args)
        if any(row.startswith(("安裝", "操作區")) for row in normal.splitlines()):
            raise ValueError(f"{name} 一般劇本進入故障測試")
        probe = smoke.check(name, required, *args, "--probe-sync")
        logs.append(f"劇本 {name}\n{probe}")
    for title, options in (("寬窄窗交接", ()), ("交接中直接銷毀", ("--probe-destroy",))):
        logs.append(f"{title}\n")
        for name, required, args in cases():
            resize = smoke.check(name, required, *args, "--probe-layout", *options)
            logs.append(f"劇本 {name}\n{resize}")
    report = "".join(logs)
    verify(report)
    compare_pairs(directory)
    if record:
        if sys.platform != "darwin" or platform.machine() != "arm64":
            raise ValueError("只在蘋果晶片的實機更新此份報告")
        with TemporaryDirectory(dir=REPORT.parent) as scratch:
            temporary = Path(scratch) / REPORT.name
            temporary.write_text(report, encoding="utf-8")
            temporary.replace(REPORT)
    print("網頁驗收通過，兩個一般視窗、兩個故障視窗、重排中請求關閉及直接銷毀各兩個視窗、178 次共用畫布配對")


if __name__ == "__main__":
    if sys.argv[2:] not in ([], ["--record"]) or len(sys.argv) < 2:
        raise SystemExit("用法 hosts/run.zsh web-sync [--record]")
    run(Path(sys.argv[1]).resolve(), len(sys.argv) == 3)
