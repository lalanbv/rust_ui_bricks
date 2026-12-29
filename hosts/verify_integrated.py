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
import verify_scenarios
import verify_support
import verify_web_sync
import verify_windows

ROOT = Path(__file__).resolve().parent
EVIDENCE = ROOT / "evidence"
RUN = EVIDENCE / "integrated-macos-arm64"
HOSTS = ("egui", "gtk4", "iced", "gpui", "tauri")
ANIMATED_LOGOS = ("mark.svg", "mark-dark.svg", "mark-app.svg", "logo-light.svg",
                  "logo-dark.svg", "logo-cast-light.svg", "logo-cast-dark.svg")


def check(condition, name):
    """<summary>在停用語言內建斷言的情況下仍拒絕缺漏與異常。</summary>"""
    if not condition:
        raise ValueError(name)


def read(name):
    """<summary>只讀取固定驗收目錄的 UTF-8 紀錄。</summary>"""
    return (RUN / (name + ".txt")).read_text(encoding="utf-8")


def recovery(data):
    """<summary>逐一核對兩種文件、兩種起始狀態及四個中斷點。替換成功前不可讀到新版本。</summary>"""
    expected = []
    for target in ("settings", "board"):
        for existed in (0, 1):
            prior = "原版本" if existed else "缺檔"
            for phase in ("created", "partial", "synced", "published"):
                value = "新版本" if phase == "published" else prior
                expected.append(f"中斷重開 {target} 原檔={existed} {phase} 讀回={value} 再存成功 殘留=0")
    check(data.splitlines() == expected, "儲存中斷階段、讀回版本或回收結果不符")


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
           "text_cross_window_rejection", "rejected_turn", "list_selection_and_virtual_range",
           "overlay_manipulation_motion", "v6_dnd_kit_sortable_cycle", "v6_tanstack_table_cycle",
           "v6_embla_carousel_cycle", "v6_react_dropzone_cycle", "v7_rate_time_range_slider"}.issubset(seen), "跨視窗、快照或直接操作路徑未量測")
    check(re.fullmatch(
        r"十萬幀時間軸及全圖層取樣 [\d.]+ms Stats \{ allocations: 0, deallocations: 0, "
        r"reallocations: 0, bytes_allocated: 0, bytes_deallocated: 0, bytes_reallocated: 0 \}", rows[-1]),
        "向量取樣次數或配置數異常")


def sampling(rows):
    """<summary>獨立核對取樣、換圖和卸載，不從這些值推斷視窗是否曾取得焦點。</summary>"""
    stats = (r"[0-9]+(?:\.[0-9]+)?(?:µs|ms|s) Stats \{ allocations: 0, deallocations: 0, "
             r"reallocations: 0, bytes_allocated: 0, bytes_deallocated: 0, bytes_reallocated: 0 \}")
    check(re.fullmatch("匯入圖形十萬幀取樣 " + stats, rows[0]), "匯入圖片取樣異常")
    check(rows[1] == "匯入圖形連續替換 1000 次，逐次核對紋理識別與最後一次卸載", "歸還次數不符")
    check(re.fullmatch("十萬幀時間軸及全圖層取樣 " + stats, rows[2]), "內嵌圖片取樣異常")


def captures(text):
    """<summary>局部紀錄須含明確的證據邊界，與需要前景的播放紀錄分開驗證。</summary>"""
    rows = text.splitlines()
    check(len(rows) == 8 and rows[0] == "只核對取樣、靜態拒收與兩組畫面，未驗證前景播放", "非播放驗收紀錄不符")
    sampling(rows[1:4])
    check(rows[4:] == ["測試來源 mac", "靜態圖拒絕動畫驗收", "測試來源 starter", "靜態圖拒絕動畫驗收"], "兩份靜態圖拒收紀錄不完整")


def vectors(text):
    """<summary>逐項驗證執行時與內嵌圖，兩份交付物都必須實際播放、暫停並拒絕靜態圖。</summary>"""
    rows = text.splitlines()
    check(len(rows) == 3 + 2 * (4 + 3 * (1 + len(ANIMATED_LOGOS))), "換圖、播放或暫停紀錄缺漏")
    sampling(rows)
    position = 3
    for origin in ("mac", "starter"):
        check(rows[position] == f"測試來源 {origin}", "應用來源重複或缺漏")
        position += 1
        for name in (None, "外部動畫.svg", *ANIMATED_LOGOS):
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
        "editor_defers_rebuild_and_consumes_only_current_measurements",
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
        "save::tests::pending_validation_never_autosaves", "save::tests::measured_checks_and_writes_keep_new_edits",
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


def catalog_groups(rows):
    """<summary>逐組對帳具名案例和執行結果。同一份圖鑑或展廳重播不能再當成程式庫通過。</summary>"""
    groups = {}
    group = None
    for row in rows:
        if row.startswith("測試組 "):
            name = row.removeprefix("測試組 ")
            check(group is None and name not in groups and re.fullmatch(r"[a-z0-9-]+/\w+", name),
                  "重複或無效的測試組 " + name)
            group = groups[name] = []
            continue
        check(group is not None, "缺少測試組 " + row)
        case = re.fullmatch(r"test (\S+) [.]{3} ok", row)
        if case:
            check(case[1] not in group, "重複測試 " + case[1])
            group.append(case[1])
            continue
        report = re.fullmatch(r"test result: ok[.] (\d+) passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in [0-9.]+s", row)
        check(report and int(report[1]) == len(group), "具名測試數量和報告不符 " + row)
        group = None
    check(group is None and len(groups.get("rust-ui-bricks/catalog", [])) == 13
          and len(groups.get("rust-ui-bricks/egui_bento", [])) == 18, "圖鑑或展廳案例缺漏")
    check("check::search_commits_only_confirmed_text" in groups["rust-ui-bricks/catalog"]
          and "bento::tests::vector_preview_and_motion" in groups["rust-ui-bricks/egui_bento"],
          "搜尋組字或向量預覽案例缺漏")
    check("bento::tests::command_palette_named_focus_cycle" in groups["rust-ui-bricks/egui_bento"],
          "展廳命令焦點案例缺漏")
    check("nested_dialog_restores_one_trigger_per_escape" in groups.get("rust-ui-bricks/panels", []),
          "雙層對話框與輔助輸入隔離案例缺漏")
    check("bento::tests::nested_window_focus_return" in groups["rust-ui-bricks/egui_bento"],
          "展廳輔助點擊、組字位置與逐層復焦案例缺漏")
    for case in ("command_accessible_selection_tracks_results", "command_long_list_focus_scroll_and_commit",
                 "command_focused_row_cannot_activate_a_replacement", "commands_ime_and_stale_item"):
        check(case in groups.get("rust-ui-bricks/reuse", []), "命令焦點案例缺漏 " + case)
    for case in ("published_motion_is_scoped", "scoped_vectors_do_not_drive_the_window_clock",
                 "scoped_dialog_inherits_motion", "scoped_preview_preserves_manual_pause"):
        check(case in groups.get("rust-ui-bricks/panels", []), "區域動效案例缺漏 " + case)
    return groups


def catalog_log(checks, tests):
    """<summary>從同輪圖鑑檢查和單執行緒 Cargo 結果擷取套件與目標，移除絕對路徑及建置雜湊。</summary>"""
    rows = checks.splitlines()
    for row in tests.splitlines():
        if row.strip().startswith("Running "):
            info = re.search(r"/build/([a-z0-9-]+)/[0-9a-f]+/out/(\w+)-[0-9a-f]+[)]$", row)
            check(info, "無法識別測試檔 " + row)
            rows.append(f"測試組 {info[1]}/{info[2]}")
        elif row.startswith("test "):
            rows.append(row)
    catalog_groups(rows[2:])
    return "\n".join(rows) + "\n"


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
    check(data.splitlines().count("精簡專案已用單一相依建置即時搜尋與組字範例") == 1,
          "缺少精簡專案搜尋建置紀錄")
    check(data.splitlines().count("新專案已用單一相依完成分層主題載入、發布與原生繪製")==1, "缺少分層主題外部範例執行紀錄")
    check(data.splitlines().count("新專案已用單一相依完成跨頁選取、凍結及確認") == 1, "缺少跨頁選取範例執行紀錄")
    check(data.splitlines().count("新專案已用單一相依完成受控排序及拒絕重複發布") == 1, "缺少受控排序範例執行紀錄")
    check(data.splitlines().count("新專案已用單一相依完成欄寬確認、面板回復與交錯標記") == 1, "缺少幾何操作範例執行紀錄")
    check(data.splitlines().count("新專案已用單一相依完成跨欄驗證及整批發布")==1, "缺少跨欄驗證外部範例執行紀錄")
    check("新專案已用單一相依完成表單凍結、交付和結案" in data, "缺少表單範例執行紀錄")
    check(data.splitlines().count("新專案已用單一相依完成受控重設、空值檢查與一次性警告確認")==1, "缺少型別化表單範例執行紀錄")
    check(data.splitlines().count("新專案已用單一相依完成樹狀核取、穩定排序與篩選查詢")==1, "缺少資料列表外部範例執行紀錄")
    check(data.splitlines().count("新專案已用單一相依完成浮窗開啟、外點攔截與焦點交接")==1, "缺少彈層外部範例執行紀錄")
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
    groups = catalog_groups(catalog[2:])
    tests = groups.pop("rust-ui-bricks/catalog") + groups.pop("rust-ui-bricks/egui_bento")
    check(len(groups) == 39 and sum(map(len, groups.values())) == 233, "程式庫或整合測試缺漏")
    check("command_focus_returns_once_to_an_eligible_source" in groups.get("rust-ui-bricks/reuse", []),
          "命令取消後的來源、失焦與逾期驗證缺漏")
    check("panels::tests::overlay_history_expires_per_viewport" in groups.get("rust-ui-bricks/rust_ui_bricks", []),
          "缺少視口隔離與彈層記錄回收測試")
    for case in ("nested_dialog_restores_one_trigger_per_escape", "remounted_sources_start_closed",
                 "removed_parent_disposes_the_entire_dialog_chain", "remounted_hover_cannot_complete_an_old_deadline",
                 "changing_modal_kind_does_not_transfer_an_open_layer"):
        check(case in groups.get("rust-ui-bricks/panels", []), "缺少彈層生命週期測試 " + case)
    for case in ("restart_after_interrupted_publication", "cleanup_is_per_document_and_requires_current_baseline",
                 "invalid_receipts_preserve_published_file", "replaced_paths_never_authorize_recovery"):
        check("storage::interruption::" + case in groups.get("bricks-workbench/bricks_workbench", []),
              "缺少儲存中斷驗證 " + case)
    check("tests::text_requires_approved_fonts_and_bounded_spans" in groups.get("bricks-svg-core/bricks_svg_core", [])
          and "brand::tests::original_wordmarks_keep_visible_type_and_release_textures" in groups.get("rust-ui-bricks/rust_ui_bricks", []),
          "缺少字型限制或標誌原稿測試")
    check("published_theme_paints_actual_native_buttons" in groups.get("rust-ui-bricks/surfaces", []), "缺少按鈕配色實繪")
    for case in ("decorated_menu_separates_state_icons_and_commands",
                 "split_focus_drag_and_disable_follow_published_direction",
                 "translated_tooltips_obey_modal_mask_and_keyboard_insets"):
        check(case in groups.get("rust-ui-bricks/panels", []), "缺少明暗與方向重播 "+case)
    for case in ("tooltip_focus_description_and_blank_content", "menu_ime_and_tab_preserve_single_delivery"):
        check(case in groups.get("rust-ui-bricks/panels", []), "缺少桌面浮層重播 "+case)
    for target, case in (
        ("rust-ui-bricks/compose","stable_table_keys_are_checked_before_filtering"),
        ("rust-ui-bricks/compose","column_headers_expose_direction_and_priority"),
        ("rust-ui-bricks/compose","table_cache_only_reuses_a_valid_publication"),
        ("rust-ui-bricks/rows","disabled_check_keeps_focus_and_global_position"),
    ):
        check(case in groups.get(target,[]),"缺少資料列表測試 "+case)
    for target, case in (
        ("bricks-workbench/bricks_workbench","save::tests::measured_checks_and_writes_keep_new_edits"),
        ("rust-ui-bricks/fields","related_messages_only_point_to_current_nodes"),
        ("rust-ui-bricks/rust_ui_bricks","desktop::layout_tests::name_feedback_follows_the_live_field"),
        ("rust-ui-bricks/rust_ui_bricks","desktop::layout_tests::composed_name_survives_shortcut_and_reopen"),
    ):
        check(case in groups.get(target,[]),"缺少表單測試 "+case)
    check("preview_is_decoration_and_only_keyboard_draws_focus" in groups.get("rust-ui-bricks/agenda", []),
          "行程卡缺少焦點框與指示線驗證")
    lifecycle_checks = {"layout::tests::clipped_grid_reflows_once_without_replaying_children",
                        "publish_or_recover_without_replaying_commands",
                        "no_recovery_id_stops_only_the_affected_window"}
    lifecycle_checks.update({
        "export_cannot_cross_identical_record_mounts",
        "unavailable_records_disable_export_but_keep_clear",
        "header_cannot_cross_windows_or_republished_order",
        "frozen_export_is_single_use",
    })
    lifecycle_checks.update({
        "invalid_release_never_publishes_a_schedule",
        "tab_keeps_default_focus_navigation",
        "interrupted_board_drag_cannot_move_a_card",
        "live_updates_follow_the_focused_item",
        "native_column_grip_obeys_scroll_and_cancellation",
        "interrupted_split_never_writes_back",
        "interrupted_carousel_stays_on_the_current_page",
    })
    checks = [name for cases in groups.values() for name in cases if name in lifecycle_checks]
    check(len(checks) == len(lifecycle_checks) and set(checks) == lifecycle_checks, "拖曳、列表或主題回復證據缺漏")
    check(len(tests) == len(set(tests)) == 31 and {"check::controlled_station_in_catalog", "check::nested_dialog_in_catalog",
          "bento::tests::nested_window_focus_return", "bento::tests::nested_window_shortcuts",
          "bento::tests::command_shortcut_only_on_fresh_input",
          "check::every_preview_uses_workspace_colors", "check::gallery_source_and_links",
          "check::vector_pixels_follow_focus"}.issubset(tests), "圖鑑重播缺少具名案例")
    replayed = re.findall(r"^展廳通過 (\w+)$", data, re.M)
    original = [name.removeprefix("bento::tests::") for name in tests if name.startswith("bento::tests::")]
    check(len(original) == 18 and sorted(replayed) == sorted(original), "搬移後展廳重播未逐項對應")
    variants = {f"{host} {mode} 通過 89 項" for host in ("Egui", "Gtk4", "Iced", "Gpui", "Tauri")
                for mode in ("light", "dark")}
    check(variants.issubset(read("pairs").splitlines()), "明暗配對紀錄缺漏")


def verify():
    """<summary>從逐筆事件重新計算報告，再核對視窗世代、動態圖示、外部程式與擷取結果。</summary>"""
    scenarios = verify_scenarios.verify()
    print(f"核心案例 {len(scenarios)} 項的來源、具名重播與四種呈現軌跡核對相符")
    lifecycle(read("lifecycle"))
    recovery(read("recovery"))
    desktop(read("desktop"))
    verify_web_sync.verify(read("web-sync"))
    allocations(read("allocations"))
    probes = (EVIDENCE / "core-macos-arm64.txt").read_text(encoding="utf-8").splitlines()
    check([row for row in probes if row.startswith("[0GC PROOF] ")] == read("allocations").splitlines()[:-1],
          "配置與原始計數不是同一輪")
    vectors(read("import"))
    captures(read("captures"))
    check(read("allocations").splitlines()[-1] == read("import").splitlines()[2],
          "內嵌動畫取樣不是同一輪")
    comparison()
    # 統計和逐筆查詢共用同一份已核對的報告，讓失敗與未測各自可見。
    _, records = verify_support.observations(verbose=True)
    check(len(records) == 445, "實機觀察範圍與配對不符")
    states = [verify_support.progress(record)[0] for record in records.values()]
    summary = "，".join(f"{state} {states.count(state)}" for state in ("尚未實測", "部分實測", "實測未通過", "待人工覆核"))
    print(f"{verify_support.PLATFORM} 共 {len(records)} 組，{summary}")
    report = StringIO()
    with redirect_stdout(report):
        verify_latency.verify(RUN)
    check(report.getvalue() == read("latency"), "延遲報告與實測原始檔不符")
    verify_windows.verify(RUN / "windows.csv")
    verify_gtk_memory.verify()
    verify_pressure.verify()
    print("鏽磚整合紀錄一致。桌面共 264 項，含 233 項程式庫及整合測試、13 項圖鑑、18 項展廳、118 份外部建置、兩份交付物各 10 張畫面、換圖 1,000 次及 84 條核心路徑。另核對 16 種中斷重開、35 項生命週期案例（含 10 項表單重播）、先前 205 項桌面測試與 13 個視窗")


if __name__ == "__main__":
    if sys.argv[1:] == ["--lifecycle"]:
        replay_lifecycle()
    elif len(sys.argv) == 4 and sys.argv[1] == "--catalog":
        print(catalog_log(Path(sys.argv[2]).read_text(), Path(sys.argv[3]).read_text()), end="")
    elif len(sys.argv) == 1:
        verify()
    else:
        raise SystemExit("用法 python3 -B hosts/verify_integrated.py [--lifecycle | --catalog 圖鑑紀錄 測試紀錄]")
