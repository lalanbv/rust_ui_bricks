"""<summary>離線重算本輪桌面、向量動畫、資源歸還和交付比對證據。歷史報告仍由 verify_preview 核對。</summary>"""
from contextlib import redirect_stdout
from hashlib import sha256
from io import StringIO
from pathlib import Path
import re
import sys

import verify_gtk_memory
import verify_latency
import verify_pressure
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
    check(len(rows) == 85, "配置量測缺列")
    seen = set()
    for row in rows[:-1]:
        match = re.fullmatch(
            r"\[0GC PROOF\] (\w+) +iters=10000 allocs=0 reallocs=0 deallocs=0 bytes=0/0/0/0 "
            r"p50=(\d+)ns p95=(\d+)ns p99=(\d+)ns max=(\d+)ns", row)
        check(match and match[1] not in seen, row)
        seen.add(match[1])
        timings = list(map(int, match.groups()[1:]))
        check(timings == sorted(timings) and timings[2] <= 2_000_000, row)
    check({"snapshot_32x256_handoff", "snapshot_32x256_stale", "snapshot_reused_request",
           "text_cross_window_rejection", "rejected_turn", "list_selection_and_virtual_range"}.issubset(seen), "跨視窗或快照路徑未量測")
    check(re.fullmatch(
        r"十萬幀時間軸及全圖層取樣 [\d.]+ms Stats \{ allocations: 0, deallocations: 0, "
        r"reallocations: 0, bytes_allocated: 0, bytes_deallocated: 0, bytes_reallocated: 0 \}", rows[-1]),
        "向量取樣次數或配置數異常")


def vectors(text):
    """<summary>逐項驗證執行時與內嵌圖，兩份交付物都必須實際播放、暫停並拒絕靜態圖。</summary>"""
    rows = text.splitlines()
    check(len(rows) == 29, "換圖、播放或暫停紀錄缺漏")
    stats = (r"[0-9]+(?:\.[0-9]+)?(?:µs|ms|s) Stats \{ allocations: 0, deallocations: 0, "
             r"reallocations: 0, bytes_allocated: 0, bytes_deallocated: 0, bytes_reallocated: 0 \}")
    check(re.fullmatch("匯入圖形十萬幀取樣 " + stats, rows[0]), "匯入圖片取樣異常")
    check(rows[1] == "匯入圖形連續替換 1000 次，逐次核對紋理識別與最後一次卸載", "歸還次數不符")
    check(re.fullmatch("十萬幀時間軸及全圖層取樣 " + stats, rows[2]), "內嵌圖片取樣異常")
    position = 3
    for origin in ("mac", "starter"):
        check(rows[position] == f"測試來源 {origin}", "應用來源重複或缺漏")
        position += 1
        for name in (None, "外部動畫.svg", "mark.svg", "mark-dark.svg"):
            if name:
                check(rows[position] == f"測試檔案 {name}", "測試圖片重複或缺漏")
                position += 1
            prefix, region = ("匯入動畫", "預覽") if name else ("原生動畫", "標誌")
            match = re.fullmatch(prefix + r" (\d+) 毫秒，" + region + r"區域 (\d+) 個像素改變", rows[position])
            check(match and int(match[1]) >= 2340 and int(match[2]) >= 12, "動畫像素未變或取樣未完成")
            check(rows[position + 1] == "暫停後圖示逐像素一致", "暫停狀態未驗證")
            position += 2
        check(rows[position] == "靜態圖拒絕動畫驗收", "靜態圖未正確拒絕")
        position += 1


def lifecycle(text):
    """<summary>逐項核對指定案例、四種仲裁次序、真實容量與歸還結果。大小由目標平台決定。</summary>"""
    rows = text.splitlines()
    cases = [line for line in rows if line.startswith("test ")]
    expected = {f"test {name} ... ok" for name in (
        "independent_text_owners_cannot_settle_matching_stamps", "local_duplicates_and_stale_mounts_are_inert",
        "only_latest_proposal_can_settle", "oversized_utf8_and_full_queue_can_recover",
        "reversed_validation_replies_are_stale", "sustained_overload_drains_in_order",
        "unchanged_reset_revokes_without_user_intent", "cancelled_review_never_revives_on_repeated_identifiers",
        "completion_and_cleanup_have_separate_lifetimes", "empty_form_has_no_successful_submission",
        "independent_windows_cannot_consume_each_others_validation", "independent_windows_cannot_settle_each_others_save",
        "post_dispatch_late_result_does_not_touch_new_form", "pre_dispatch_changes_invalidate_candidate",
        "submission_diagnostics_omit_values", "transient_edits_retire_undelivered_reviews",
        "warning_review_keeps_navigation_separate", "failed_freeze_never_consumes_a_slot_or_discloses_text",
        "full_snapshot_pool_preserves_values_and_reclaims_each_lease", "production_capacity_edges_and_shutdown",
        "save::tests::close_abandons_undelivered_write", "save::tests::independent_writer_settles_once_and_exits_before_cleanup",
        "save::tests::pending_validation_never_autosaves",
        "authoritative_replacement_retires_both_replies", "business_ownership_changes_only_at_delivery",
        "close_is_independent_of_exhausted_form_budgets", "committed_text_survives_overflow_without_persisting_a_prefix",
        "errors_follow_live_navigation_and_related_edits", "latest_check_wins_in_every_order",
        "only_navigation_preserves_an_undelivered_save", "remount_and_reorder_preserve_field_identity",
        "reset_and_clear_separate_feedback_from_worker_cleanup", "warnings_follow_the_consumer_policy_and_review")}
    check(len(cases) == len(expected) and set(cases) == expected, "生命週期案例缺漏或重複")
    evidence = [line for line in rows if not line.startswith("test ")]
    expected_order = [f"儲存順序 取消先到={cancel} 寫入衝突={conflict} 可發布={1-cancel} 峰值=1 剩餘工作=0 剩餘位置=0"
                      for cancel in range(2) for conflict in range(2)]
    check(len(evidence) == 6 and evidence[2:] == expected_order, "儲存順序或資源歸還不符")
    values = re.fullmatch(r"快照 峰值=4 欄數=32 每欄=256 資料=32768 池大小=(\d+) 租約=(\d+) 交付值=(\d+) 歸還後=0", evidence[0])
    check(values and int(values[1]) >= 4 * int(values[3]) >= 32768 and int(values[2]) > 0, "快照容量與歸還不符")
    sizes = re.fullmatch(r"容量 掛載=128 意圖=1024 完成=1024 文字=64 診斷=512 完成池大小=(\d+) 文字佇列大小=(\d+)", evidence[1])
    check(sizes and int(sizes[1]) >= 1024 * 8 and int(sizes[2]) >= 64 * 256, "池容量不符")


def replay_lifecycle():
    """<summary>依序執行純核心與工作台測試，只傳回指定格式的逐筆證據，不改寫原檔。</summary>"""
    import subprocess
    results = []
    for args in (("-p", "bricks-testkit", "--test", "fixed_text", "--test", "snapshot_pool", "--test", "submission"),
                 ("--manifest-path", "hosts/Cargo.toml", "-p", "bricks-workbench", "--lib", "save::tests"),
                 ("--manifest-path", "hosts/Cargo.toml", "-p", "bricks-workbench", "--test", "form_lifecycle")):
        log = subprocess.check_output(["cargo", "test", "--offline", "--locked", *args,
                                       "--", "--test-threads=1", "--show-output"], cwd=ROOT.parent, text=True)
        results.extend(row for row in log.splitlines() if row.startswith(("test ", "快照 ", "容量 ", "儲存順序 "))
                       and not row.startswith("test result:"))
    text = "\n".join(results)
    lifecycle(text)
    print(text)


def desktop(text):
    """<summary>依程式獨立拆分，防止同一個正常結案掩蓋另一個視窗未釋放。</summary>"""
    results = [line for line in text.splitlines() if line.startswith("test result:")]
    tests = [re.match(r"test result: ok\. (\d+) passed; 0 failed; 0 ignored;", row) for row in results]
    check(all(tests) and sum(int(test[1]) for test in tests) == 205, "桌面測試數或結果不符")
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
    check(data.splitlines().count("新專案已用單一相依完成跨頁選取、凍結及確認") == 1, "缺少跨頁選取範例執行紀錄")
    check("新專案已用單一相依完成表單凍結、交付和結案" in data, "缺少表單範例執行紀錄")
    sequence = re.findall(r"^比對通過 (.+)$", data, re.M)
    check(len(sequence) == 2 * len(shots) and set(sequence[:len(shots)]) == shots
          and sequence[:len(shots)] == sequence[len(shots):], "封裝和起始工程畫面不完整或次序不符")
    check(data.splitlines()[:2] == read("import").splitlines()[4:6], "應用動畫與同輪實測不符")
    check([line for line in data.splitlines() if line.startswith("解壓後視窗 ")] == [
        f"解壓後視窗 {width} 點，14 個入口通過" for width in (1180, 450)], "桌面入口不完整")
    check(data.splitlines().count("外部專案僅依賴原生元件庫，118 份圖鑑範例全部完成建置") == 1,
          "外部工程缺少 118 份獨立建置")
    catalog = read("catalog").splitlines()
    check(catalog[:2] == ["圖鑑 89 個登錄項目，118 項複製內容一致",
                          "圖鑑排版 118 份原生範例，360、700、1120 點"], "圖鑑複製或排版未驗證")
    reports = [line for line in catalog if line.startswith("test result:")]
    passes = [re.fullmatch(r"test result: ok[.] (\d+) passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in [0-9.]+s", row)
              for row in reports]
    check(all(passes), "整合測試報告有失敗、略過、過濾或格式錯誤")
    counts = [int(m[1]) for m in passes]
    check(counts[:2] == [11, 14] and sum(counts[2:]) == 213, "圖鑑、展廳或程式庫測試缺漏")
    lifecycle_checks = {"layout::tests::clipped_grid_reflows_once_without_replaying_children",
                        "publish_or_recover_without_replaying_commands",
                        "no_recovery_id_stops_only_the_affected_window"}
    lifecycle_checks.update({
        "export_cannot_cross_identical_record_mounts",
        "unavailable_records_disable_export_but_keep_clear",
        "header_cannot_cross_windows_or_republished_order",
        "frozen_export_is_single_use",
    })
    checks = [line.removeprefix("回歸通過 ") for line in catalog if line.startswith("回歸通過 ")]
    check(len(checks) == len(lifecycle_checks) and set(checks) == lifecycle_checks, "列表、重排或主題回復證據缺漏")
    tests = [line[5:-7] for line in catalog if line.startswith("test ") and line.endswith(" ... ok")]
    check(len(tests) == len(set(tests)) == 25 and {"check::controlled_station_in_catalog",
          "check::every_preview_uses_workspace_colors", "check::gallery_source_and_links",
          "check::vector_pixels_follow_focus"}.issubset(tests), "圖鑑重播缺少具名案例")
    replayed = re.findall(r"^展廳通過 (\w+)$", data, re.M)
    original = [name.removeprefix("bento::tests::") for name in tests if name.startswith("bento::tests::")]
    check(len(original) == 14 and sorted(replayed) == sorted(original), "搬移後展廳重播未逐項對應")
    variants = {f"{host} {mode} 通過 89 項" for host in ("Egui", "Gtk4", "Iced", "Gpui", "Tauri")
                for mode in ("light", "dark")}
    check(variants.issubset(read("pairs").splitlines()), "明暗配對紀錄缺漏")


def verify():
    """<summary>從逐筆事件重新計算報告，再核對視窗世代、動態圖示、外部程式與擷取結果。</summary>"""
    lifecycle(read("lifecycle"))
    desktop(read("desktop"))
    allocations(read("allocations"))
    probes = (EVIDENCE / "core-macos-arm64.txt").read_text(encoding="utf-8").splitlines()
    check([row for row in probes if row.startswith("[0GC PROOF] ")] == read("allocations").splitlines()[:-1],
          "配置與原始計數不是同一輪")
    vectors(read("import"))
    check(read("allocations").splitlines()[-1] == read("import").splitlines()[2],
          "內嵌動畫取樣不是同一輪")
    comparison()
    report = StringIO()
    with redirect_stdout(report):
        verify_latency.verify(RUN)
    check(report.getvalue() == read("latency"), "延遲報告與實測原始檔不符")
    verify_windows.verify(RUN / "windows.csv")
    verify_gtk_memory.verify()
    verify_pressure.verify()
    print("鏽磚整合紀錄一致。213 項程式庫及整合測試、11 項圖鑑、14 項展廳、118 份外部建置、兩份交付物各 10 張畫面、換圖 1,000 次及 84 條核心路徑。另核對 33 項生命週期案例（含新增 10 項表單重播）、先前 205 項桌面測試與 13 個視窗")


if __name__ == "__main__":
    if sys.argv[1:] == ["--lifecycle"]:
        replay_lifecycle()
    elif len(sys.argv) == 1:
        verify()
    else:
        raise SystemExit("用法 python3 -B hosts/verify_integrated.py [--lifecycle]")
