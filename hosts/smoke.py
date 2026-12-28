"""依序驗證真實視窗。每次使用新資料夾，逾時終止子程序並回報失敗。"""
import csv
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


def check(name, expected, *args, binary_path=None):
    """<summary>同時驗證結束狀態與程式內的換色或回收確認。</summary>"""
    suffix = ".exe" if os.name == "nt" else ""
    binary = binary_path or Path(sys.argv[1]) / (name + suffix)
    print(f"檢查 {name}", flush=True)
    with tempfile.TemporaryDirectory(prefix="bricks-") as data:
        directory = Path(data)
        (directory / ".bricks-smoke").touch()
        env = {**os.environ, "BRICKS_DATA_DIR": data, "BRICKS_RELM_SMOKE": "1"}
        if binary_path:
            # 從解壓包檢查時，排除開發快取和外部指定的字型。
            for key in ("BRICKS_FONT", "DYLD_LIBRARY_PATH", "DYLD_FRAMEWORK_PATH", "LIBRARY_PATH"):
                env.pop(key, None)
        if name.startswith(("gtk4_", "relm4_")):
            if env.get("BRICKS_TEST_LIBS"):
                env["DYLD_LIBRARY_PATH"] = env["BRICKS_TEST_LIBS"]
        try:
            result = subprocess.run(
                [binary, *args],
                env=env,
                cwd=directory if binary_path else None,
                timeout=30,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                encoding="utf-8",
                check=False,
            )
        except subprocess.TimeoutExpired as failure:
            # 逾時後仍要保留最後的有效步驟，不能把開窗失敗與回呼停滯混在一起。
            for output in (failure.stderr, failure.stdout):
                if output:
                    print(output.decode("utf-8", errors="replace"), file=sys.stderr, flush=True)
            raise
        print(result.stderr, end="", file=sys.stderr, flush=True)
        print(result.stdout, end="", flush=True)
        result.check_returncode()
        if binary_path and "找不到中文字型" in result.stderr:
            raise SystemExit(f"{name} 無法讀取系統字型")
        if "-CRITICAL" in result.stderr:
            raise SystemExit(f"{name} 原生框架回報嚴重錯誤")
        if name.endswith("_settings"):
            doc = json.loads((directory / "settings.json").read_text(encoding="utf-8"))
            if doc["version"] != 1 or doc["station"] != 8 or not doc["name"].strip():
                raise SystemExit(f"{name} 儲存結果錯誤")
            if "--probe-layout" in args and doc["name"] == "重排保留草稿":
                raise SystemExit(f"{name} 重排時誤存草稿")
            if doc["radius"] != "sharp" or doc["density"] != "compact":
                raise SystemExit(f"{name} 單選控制項回填不一致")
            print("已讀回港區設定、直角及緊湊間距", flush=True)
        if name.endswith("_records"):
            files = list(directory.glob("records-*.csv"))
            if len(files) != 1:
                raise SystemExit(f"{name} 匯出檔數量錯誤 {len(files)}")
            with files[0].open(encoding="utf-8-sig", newline="") as file:
                rows = list(csv.DictReader(file))
            if len(rows) != 6 or {int(row["編號"]) for row in rows} != {2418,2417,2416,2415,2413,2412}:
                raise SystemExit(f"{name} 跨頁匯出內容錯誤")
            appointments = {
                2418: ("12/24 16:30", "待取件"), 2417: ("12/24 14:15", "已取件"),
                2416: ("12/24 10:20", "待取件"), 2415: ("12/23 18:00", "已取件"),
                2413: ("12/23 11:10", "已取件"), 2412: ("12/22 17:20", "待取件"),
            }
            if {int(r["編號"]): (r["預約時間"], r["狀態"]) for r in rows} != appointments:
                raise SystemExit(f"{name} 匯出預約時間或取件狀態錯誤")
            print("已讀回單一匯出檔，共六筆，預約時間及狀態逐筆相符", flush=True)
        validate_close(name, result.stdout)
        for marker in expected:
            if marker not in result.stdout:
                raise SystemExit(f"{name} 缺少驗證結果 {marker}")
        return result.stdout


# 以原生劇本中的因果順序比對完整記錄，防止重複、挪到其他程序或前綴相同的錯誤摘要通過。
NATIVE_PROOFS = {
    "gtk4_settings": (
        "GTK4 取消還原保留草稿",
        "GTK4 確認還原已儲存設定且釋放對話框",
    ),
    "gtk4_lifecycle": (
        "GTK4 下層先卸載 上層第二個動作保留焦點 五個訊號有效",
        "GTK4 雙品牌開啟 發布 1 來源 1 2 兩層十訊號 乙關閉後焦點回甲",
        "GTK4 甲卸載焦點回退 乙同號重開保留焦點 舊退場零效果 確認一次取消一次",
        "GTK4 已移動焦點不搶回 兩個目標停用不復焦",
        "GTK4 回覆展開僅進入一次 故障視窗已關閉 健康視窗可重開",
        "GTK4 關閉內卸載只交付一次 堆疊 0 捲動鎖 0 待清理 0 訂閱 0",
        "GTK4 準備失敗 保留發布 1 原生寫入 0 仍可互動",
        "GTK4 部分寫入 2 回復發布 3 兩個目標僅通知 3 仍可互動",
        "GTK4 回復失敗 部分寫入 2 再寫入 3 視窗隔離 後續輸入 0",
        "GTK4 正常換色 發布 2 兩個目標僅通知 2 仍可互動",
    ),
}
NATIVE_PREFIXES = tuple(line.split(" ", 2)[1] for group in NATIVE_PROOFS.values() for line in group)


# 逐一核對每個程式的兩次回覆。網頁在本機頁面內讀取焦點，通過全部檢查後才繼續重載。
PROMPT_PROOFS = {
    f"{host}_{screen}": tuple(f"提問復焦 {host} {result}" for result in steps)
    for host in ("egui", "gtk4", "iced", "gpui")
    for screen, steps in (
        ("settings", ("取消 掛載 40", "確認 主欄位")),
        ("records", ("確認 掛載 57", "取消 掛載 57")),
    )
}
for screen in ("settings", "records"):
    PROMPT_PROOFS[f"tauri_{screen}"] = (f"網頁提問 {screen.title()} 舊節點隔離與兩次復焦通過",)


# 這一行只在模型已交付指定命令後出現，不能由另一個程序或錯誤頁面補齊。
PALETTE_PROOFS = {
    name: f"快速命令 {name.partition('_')[2].title()} 分組返回與執行通過"
    for name in PROMPT_PROOFS
}


PAGE_PROOFS = {
    f"{host}_records": f"數字步進器 {host} 每頁 3→4→3 筆，六筆選取與排序保留"
    for host in ("egui", "gtk4", "iced", "gpui", "tauri")
}


TOOLTIP_PROOFS = {
    f"{host}_records": f"工具提示 {host} 複製按鈕提示位置核對通過，退出後明細保留"
    for host in ("egui", "gtk4", "iced", "gpui", "tauri")
}


DETAIL_PROOFS = {
    f"{host}_records": f"紀錄明細 {host} PK-2414 停用列查閱、隔離複製與復焦通過"
    for host in ("egui", "gtk4", "iced", "gpui", "tauri")
}


def validate_close(name, output):
    """<summary>每個主視窗要求一筆且僅一筆結案，核對證據來源、實際登記數量及未結項。</summary>"""
    pages = [line for line in output.splitlines() if line.startswith("數字步進器")]
    if pages != ([PAGE_PROOFS[name]] if name in PAGE_PROOFS else []):
        raise ValueError(f"{name} 數字步進器證據有誤 {pages}")
    details = [line for line in output.splitlines() if line.startswith("紀錄明細")]
    if details != ([DETAIL_PROOFS[name]] if name in DETAIL_PROOFS else []):
        raise ValueError(f"{name} 明細證據有誤 {details}")
    hints = [line for line in output.splitlines() if line.startswith("工具提示")]
    if hints != ([TOOLTIP_PROOFS[name]] if name in TOOLTIP_PROOFS else []):
        raise ValueError(f"{name} 工具提示證據有誤 {hints}")
    if hints and output.index(hints[0]) > output.index(details[0]):
        raise ValueError(f"{name} 工具提示晚於明細關閉")
    commands = [line for line in output.splitlines() if line.startswith("快速命令")]
    if commands != ([PALETTE_PROOFS[name]] if name in PALETTE_PROOFS else []):
        raise ValueError(f"{name} 快速命令結果缺失、重複或頁面錯誤 {commands}")
    prompts = tuple(line for line in output.splitlines() if line.startswith(("提問復焦", "網頁提問")))
    if prompts != PROMPT_PROOFS.get(name, ()):
        raise ValueError(f"{name} 提問回覆或復焦順序錯誤 {prompts}")
    native = tuple(line for line in output.splitlines()
                   if line.startswith("GTK4 ") and line[5:].startswith(NATIVE_PREFIXES))
    if native != NATIVE_PROOFS.get(name, ()):
        raise ValueError(f"{name} 原生對話框或發布記錄缺漏、重複或次序錯誤 {native}")
    workers = [line for line in output.splitlines() if line.startswith("GTK4 執行緒結案")]
    expected_workers = [
        f"GTK4 執行緒結案 {first}先到 最後確認{last} 發布 {published} 世代 1 未結案 0"
        for last in ("工作者", "宿主")
        for first, published in (("完成", 1), ("取消", 0))
    ] if name == "gtk4_lifecycle" else []
    if workers != expected_workers:
        raise ValueError(f"{name} 工作者退出或清理先後次序錯誤 {workers}")
    receipts = [line for line in output.splitlines() if line.startswith("視窗結案")]
    host, _, screen = name.partition("_")
    if screen not in {"settings", "records"}:
        if receipts:
            raise ValueError(f"{name} 有其他程序的關窗結果")
        return
    editors = 2 if screen == "settings" else 1
    proof, resources, subscriptions = {
        "egui": ("事件迴圈返回", 1, 0),
        "iced": ("事件迴圈返回", 1, 1),
        "gtk4": ("原生銷毀", 2, editors + 1),
        "gpui": ("視窗清單移除", 1, editors + 1),
        "tauri": ("原生銷毀", 3, 0),
    }[host]
    expected = f"視窗結案 {proof} 世代 1 資源 {resources} 訂閱 {subscriptions} 未結案 0"
    if receipts != [expected]:
        raise ValueError(f"{name} 主視窗結案缺失、重複或與登記資源不符 {receipts}")


def scenarios():
    """<summary>即時執行、解壓試跑和報告重驗共用同一份逐程序檢查項。</summary>"""
    for host in ("egui", "gtk4", "iced", "gpui", "tauri"):
        markers = {
            "gtk4": ["Dark 海", "Some(true)"],
            "gpui": ["逐輪繪製完成 35 輪 Dark"],
            "tauri": ["第一個目標已確認，重載撤銷未完成候選", "兩個目標均確認，已確認本機頁面基準及深色發布"],
        }.get(host, ["35 幀 Dark"])
        for screen in ("settings", "records"):
            extra = []
            if host == "gtk4":
                extra = (["取件站 8", "GTK4 兩組單選各自保留"] if screen == "settings"
                         else ["GTK4 部分選取與舊回呼隔離", "空態清除後保留五筆"])
            elif host != "tauri" and screen == "records":
                extra = ["部分選取一筆", "已全選五筆可用紀錄", "空態清除後保留五筆"]
            if screen == "records":
                extra.extend(["表格多欄排序與換位通過", "條件外六筆確認通過", "組合篩選與移除標籤通過"])
            yield f"{host}_{screen}", markers + extra, ("--smoke",)
    yield "relm4_scope", ["控制器發布 Light", "控制器發布 Dark", "切換後欄位 確認保留"], ()
    yield "gtk4_lifecycle", [
        "完成 1000 輪", "GTK4 建立回復通過", "GTK4 訊號隔離通過",
    ], ()
    yield "gtk4_windows", ["delta_rust_bytes", "unconfirmed_hosts", ",explicit,", ",transfer,", ",continue,", ",stopped,", "\n3,"], ("--quick",)


if __name__ == "__main__":
    for program, required, options in scenarios():
        check(program, required, *options)
