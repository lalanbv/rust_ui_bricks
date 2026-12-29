"""<summary>在暫存目錄模擬壓縮包改動。所有測試均不讀寫既有交付包。</summary>"""
from contextlib import redirect_stderr
from hashlib import sha256
from io import StringIO
from importlib.util import module_from_spec, spec_from_file_location
from shutil import copyfile
from subprocess import CalledProcessError, CompletedProcess
import csv
import json
import os
import plistlib
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
from zipfile import ZipFile

import kit
import mac_preview
import pairs
import package
import portable_kit
import verify_display
import verify_features
import verify_integrated
import verify_scenarios
import verify_support
import verify_vectors
from verify_distribution import delivery, delivery_manifest, executables
from verify_preview import BASE, EVIDENCE, verify_core, verify_gallery


class IntegratedEvidenceTest(unittest.TestCase):
    """<summary>確定本輪驗收器會拒絕偽造的零配置或重複視窗結案。</summary>"""

    def test_failure_keeps_cargo_diagnostics(self):
        """<summary>封裝失敗須保留標準輸出的斷言，並將原始錯誤交給呼叫端。</summary>"""
        error = CalledProcessError(101, ["cargo", "test"], output="受測路徑超出延遲預算\n")
        log = StringIO()
        with patch.object(package.subprocess, "run", side_effect=error), redirect_stderr(log):
            with self.assertRaises(CalledProcessError) as caught:
                package.cargo(Path.cwd(), "test", "Cargo.toml", capture=True, clean=True)
        self.assertIs(caught.exception, error)
        self.assertEqual(log.getvalue(), error.stdout)

    def test_feature_keys_reject_missing_or_substituted_spec(self):
        """<summary>整項漏測、同數替換和完整功能漏列都必須在建立外部專案前拒絕。</summary>"""
        coverage = "元件識別\t宿主\nbricks.button\tEgui\nbricks.button\tIced\nbricks.dialog\tEgui\n"
        features = {"button": [], "dialog": [], "registry": [], "default": ["full"],
                    "bricks-behavior": [], "full": ["bricks-behavior/full", "registry", "button", "dialog"]}
        self.assertEqual(verify_features.feature_keys(coverage, features), ["button", "dialog"])
        for table, manifest in (
            (coverage.replace("bricks.dialog\tEgui\n", ""), features),
            (coverage.replace("bricks.dialog", "bricks.drawer"), features),
            (coverage, dict(features, full=features["full"][:-1])),
            (coverage, dict(features, drawer=[])),
        ):
            with self.subTest(table=table, manifest=manifest), self.assertRaisesRegex(ValueError, "規格清單不一致"):
                verify_features.feature_keys(table, manifest)

    def test_web_sync_rejects_incomplete_recovery(self):
        """<summary>不能多查、換票、假裝讀回、偷換穩定版或漏記原生銷毀。</summary>"""
        original = verify_integrated.read("web-sync")
        verify = verify_integrated.verify_web_sync.verify
        verify(original)
        for before, after in (
            ("安裝查詢狀態 頁 1 請求 1", "安裝查詢狀態 頁 1 請求 1\n安裝查詢狀態 頁 1 請求 1"),
            ("安裝停止修改 頁 1 請求 6", "安裝停止修改 頁 1 請求 7"),
            ("安裝讀回", "安裝完成"),
            ("安裝起點 頁 2 基準 6", "安裝起點 頁 2 基準 7"),
            ("未結案 0", "未結案 1"),
        ):
            with self.subTest(before=before), self.assertRaises(ValueError):
                verify(original.replace(before, after, 1))

    def test_web_sync_rejects_stale_pane_and_unfinished_close(self):
        """<summary>刪除舊票拒收、重複請求、換版、提前接手和遺漏撤銷都不得通過。</summary>"""
        original = verify_integrated.read("web-sync")
        verify = verify_integrated.verify_web_sync.verify
        verify(original)
        for before, after in (
            ("操作區 3 拒絕已卸載節點的確認\n", ""),
            ("操作區 4 新基準 請求 11", "操作區 4 新基準 請求 9"),
            ("操作區 4 已安裝 窄窗 false 發布 8", "操作區 4 已安裝 窄窗 false 發布 9"),
            ("操作區 4 保留下一輪 5", "操作區 5 已安裝 窄窗 true 發布 8"),
            ("操作區 關閉已撤銷接手、掛載等待與輸入\n", ""),
        ):
            with self.subTest(before=before), self.assertRaises(ValueError):
                verify(original.replace(before, after, 1))

    def test_web_sync_requires_direct_destruction_for_both_windows(self):
        """<summary>交接途中直接銷毀需有獨立紀錄，不得代用關閉請求、重複撤銷或留下資源。</summary>"""
        original = verify_integrated.read("web-sync")
        verify = verify_integrated.verify_web_sync.verify
        verify(original)
        prior, header, direct = original.partition("交接中直接銷毀\n")
        evidence = "操作區 直接銷毀已撤銷接手、掛載等待與輸入\n"
        self.assertEqual(direct.count(evidence), 2)
        with self.assertRaises(ValueError):
            verify(prior)
        for change in (
            direct.replace(evidence, evidence.replace("直接銷毀", "關閉"), 1),
            direct.replace(evidence, evidence * 2, 1),
            direct.replace("未結案 0", "未結案 1", 1),
            direct.replace("劇本 tauri_records", "劇本 tauri_settings", 1),
            "".join(direct.rsplit(evidence, 1)),
        ):
            with self.subTest(change=change), self.assertRaises(ValueError):
                verify(prior + header + change)

    def test_scenario_fingerprint_and_ownership(self):
        """<summary>單一測試可支援多個不同情境，但不能改掛目標、複製結果或沿用換版前紀錄。</summary>"""
        original = verify_scenarios.REPORT.read_text(encoding="utf-8")
        cases = verify_scenarios.verify(original)
        self.assertEqual(len(cases), 24)
        self.assertEqual(sum("one_input_one_intent_and_one_terminal" in text for text in cases.values()), 3)
        lines = original.splitlines()
        self.assertEqual(len(lines[3:]), 38)
        for change in (lines[:-1], lines[:-1] + [lines[3]], lines + [lines[3]],
                       lines[:3] + [lines[3].replace("presentation ", "replay ")] + lines[4:]):
            with self.assertRaisesRegex(ValueError, "核心案例測試"):
                verify_scenarios.verify("\n".join(change))
        with patch.object(verify_scenarios, "fingerprint", return_value="0" * 64), self.assertRaisesRegex(
                ValueError, "來源"):
            verify_scenarios.verify(original)

    def test_scenario_output_and_frozen_baseline(self):
        """<summary>總數相符時仍要拒收漏步、改寫已保存值、重複測試和不正確的結案。</summary>"""
        case = verify_scenarios.FOUR_MODES
        log = "\n".join(["running 1 test", f"test {case} ... ok", "", "successes:", "",
                         f"---- {case} stdout ----", *verify_scenarios.trace_rows(), "", "successes:",
                         f"    {case}", "",
                         "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.01s"])
        self.assertEqual(verify_scenarios.check_result("presentation", [case], log),
                         [f"presentation test {case} ... ok"])
        for old, new in (("MVC,5,丙,3,乙", "MVC,5,丙,3,丙"), ("MVU,7", "MVU,6"), ("0 failed", "1 failed"),
                         ("... ok", "... ignored"), ("... ok", f"... ok\ntest {case} ... ok"),
                         ("running 1 test", "running 2 tests"), ("----\nMVC,0", "----\nMVC,1"),
                         ("1 passed", "2 passed"), ("MVVM,0", "MVVM,0\nMVVM,0")):
            altered = log.replace(old, new, 1)
            self.assertNotEqual(log, altered)
            with self.subTest(fragment=old), self.assertRaises(ValueError):
                verify_scenarios.check_result("presentation", [case], altered)

    def test_catalog_round_trip_rejects_stale_or_incomplete_proofs(self):
        """<summary>兩輪各十張、建置數與搬移案例須同時相符，不能只看集合或總數。</summary>"""
        read = verify_integrated.read
        for key, fragment, replacement in (
                ("catalog", "nested_dialog_restores_one_trigger_per_escape", "another_dialog_case"),
                ("catalog", "nested_window_focus_return", "another_window_case"),
                ("consumer", "比對通過 bricks-home-1180.png", "比對通過 bricks-board-1180.png"),
                ("consumer", "118 份圖鑑", "63 份圖鑑"),
                ("consumer", "展廳通過 vector_preview_and_motion", "展廳通過 studio_uses_shared_controls"),
                ("catalog", "check::controlled_station_in_catalog", "check::embedded_routes"),
                ("catalog", "clipped_grid_reflows_once_without_replaying_children", "unexpected_grid"),
                ("catalog", "0 failed", "1 failed")):
            old = read(key)
            damaged = old.replace(fragment, replacement, 1)
            self.assertNotEqual(old, damaged)
            with self.subTest(fragment=fragment), patch.object(
                verify_integrated, "read", side_effect=lambda name: damaged if name == key else read(name)
            ), self.assertRaises(ValueError):
                verify_integrated.comparison()

    def test_device_review_reports_only_progress(self):
        """<summary>以同元件的五個框架驗證離線頁，混合未實測、部分實測、未通過與待覆核，禁止嵌入原始欄位。</summary>"""
        spec = spec_from_file_location("review", package.ROOT / "research/acceptance-review/build.py")
        review = module_from_spec(spec)
        spec.loader.exec_module(review)
        reports = verify_support.verified_reports()
        with TemporaryDirectory() as tmp, patch.object(verify_support, "DEVICE", Path(tmp).resolve()):
            for host, count in (("Egui", 1), ("Gtk4", 2), ("Iced", 5)):
                fields = reports[host].splitlines()[0].split("\t")
                stamp = verify_support.identity("bricks.dialog", host, fields[4])
                lines = [stamp, f"測試機器甲\t{fields[2]}\t{fields[6]}\t測試字型乙\t測試工具丙"]
                for name in verify_support.CHECKS[:count]:
                    outcome = "未通過" if host == "Gtk4" and name == "讀屏" else "通過"
                    lines.append(f"{name}\t{outcome}\t觀察文字丁")
                (verify_support.DEVICE / f"{host}-bricks.dialog.tsv").write_text("\n".join(lines))
            html, _ = review.render()
        for private in ("測試機器甲", "測試字型乙", "測試工具丙", "觀察文字丁"):
            self.assertNotIn(private, html)
        data = json.loads(html.partition('<script type="application/json" id="evidence">')[2].partition("</script>")[0])
        states = {row[3]: row[13] for row in data["items"] if row[0] == "bricks.dialog"}
        self.assertEqual(states, {"egui": "部分實測", "GTK4": "實測未通過", "iced": "待人工覆核",
                                  "GPUI": "尚未實測", "Tauri": "尚未實測"})
        self.assertEqual(sum(row[13] == "尚未實測" for row in data["items"]), 442)
        self.assertEqual(data["checks"], list(verify_support.CHECKS))
        for host, report in reports.items():
            info = data["environments"][review.HOSTS[host]]
            fields = report.splitlines()[0].split("\t")
            self.assertEqual(info["stamp"], [host, fields[1], fields[3], fields[4]])
            self.assertEqual([info["backend"], info["compiler"]], [fields[2], fields[6]])

    def test_nested_delivery_keeps_references(self):
        """<summary>交付位置的上層目錄可以叫 target，只有工程內部的同名重建目錄才排除。</summary>"""
        spec = spec_from_file_location("review", package.ROOT / "research/acceptance-review/build.py")
        review = module_from_spec(spec)
        spec.loader.exec_module(review)
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            snapshots = []
            for root in (folder / "source", folder / "target/source"):
                docs = root / "research/web-ui-component-libraries"
                docs.mkdir(parents=True)
                for source in (package.ROOT / "research/web-ui-component-libraries").glob("*.md"):
                    copyfile(source, docs / source.name)
                for name in ("crates/app/tests/keep.rs", "hosts/target/app/tests/exclude.rs"):
                    file = root / name
                    file.parent.mkdir(parents=True)
                    file.write_text("// TH-01\n")
                # 僅識別真正緊鄰測試屬性的註解，普通產品說明不得被誤算。
                unit = root / "hosts/bricks-tauri/src"
                unit.mkdir(parents=True)
                (unit / "lib.rs").write_text("/// LC-23\n#[test]\nfn record() {}\n")
                (unit / "targets.rs").write_text("/// LC-21\nfn helper() {}\n")
                copyfile(__file__, root / "hosts/test_distribution.py")
                with patch.object(review, "ROOT", root):
                    snapshots.append(review.requirements([]))
            self.assertEqual(snapshots[0], snapshots[1])
            self.assertEqual(next(row[7] for row in snapshots[1] if row[0] == "TH-01"),
                             "crates/app/tests/keep.rs#1")
            self.assertEqual(next(row[7] for row in snapshots[1] if row[0] == "LC-23"),
                             "hosts/bricks-tauri/src/lib.rs#1")
            self.assertEqual(next(row[2] for row in snapshots[1] if row[0] == "LC-21"), "待核對")
            for code in ("INV-20", "OVL-36"):
                row = next(item for item in snapshots[1] if item[0] == code)
                self.assertEqual(row[2], "實機待核對")
                self.assertRegex(row[7], r"^hosts/test_distribution\.py#\d+$")

    def test_packaged_macro(self):
        """<summary>接受 Cargo 程序巨集和重複相依標記，同時拒絕解析後落在壓縮包外的來源。</summary>"""
        with TemporaryDirectory() as tmp:
            root = Path(tmp).resolve() / "source (local)"
            source = root / "hosts/bricks-svg"
            source.mkdir(parents=True)
            line = f"bricks-svg v0.1.0 (proc-macro) ({source}) (*)"
            with patch.object(package, "cargo", return_value=line):
                package.dependencies(root, "Cargo.toml", "macro-consumer", None)
            for invalid in (root / "../external", "hosts/bricks-svg"):
                with patch.object(package, "cargo", return_value=line.replace(str(source), str(invalid))):
                    with self.assertRaisesRegex(ValueError, "本機相依來源錯誤"):
                        package.dependencies(root, "Cargo.toml", "macro-consumer", None)

    def test_wrong_counts(self):
        """<summary>個別操作發生配置、重複取樣與動畫釋放都必須使檢查失敗。</summary>"""
        data = verify_integrated.read("allocations")
        verify_integrated.allocations(data)
        for sample in (data.replace("allocs=0", "allocs=1", 1),
                       data.replace(data.splitlines()[1], data.splitlines()[0]),
                       data.replace("deallocations: 0", "deallocations: 1")):
            with self.assertRaises(ValueError):
                verify_integrated.allocations(sample)

    def test_lifecycle(self):
        """<summary>拒絕漏項、重複、提前發布、資源未退出與快照大小低報的紀錄。</summary>"""
        data = verify_integrated.read("lifecycle")
        verify_integrated.lifecycle(data)
        for before, after in (("... ok", "... FAILED"), ("峰值=4", "峰值=3"), ("可發布=0", "可發布=1"),
                              ("剩餘位置=0", "剩餘位置=1"), ("剩餘工作=0", "剩餘工作=1"),
                              ("歸還後=0", "歸還後=1"), ("池大小=", "池大小=0 "), ("容量 掛載=128", "容量 掛載=127")):
            with self.subTest(before=before), self.assertRaises(ValueError):
                verify_integrated.lifecycle(data.replace(before, after, 1))
        with self.assertRaises(ValueError):
            verify_integrated.lifecycle(data + data.splitlines()[0])
        with self.assertRaises(ValueError):
            verify_integrated.allocations(verify_integrated.read("allocations").replace("snapshot_32x256_handoff", "unknown"))

    def test_form_lifecycle_names(self):
        """<summary>即使總數一致，重複成功案例也不能替代缺漏的表單情境。</summary>"""
        data = verify_integrated.read("lifecycle")
        name = "latest_check_wins_in_every_order"
        self.assertEqual(data.count(name), 1)
        with self.assertRaisesRegex(ValueError, "生命週期案例"):
            verify_integrated.lifecycle(data.replace(name, "business_ownership_changes_only_at_delivery"))

    def test_list_delivery_evidence(self):
        """<summary>以同數量的其他成功行替換匯出或外部範例，核對驗收器仍能發現缺項。</summary>"""
        read = verify_integrated.read
        for report, marker, replacement, error in (
            ("catalog", "published_theme_paints_actual_native_buttons", "lost_style", "按鈕配色實繪"),
            ("catalog", "decorated_menu_separates_state_icons_and_commands", "lost_menu", "明暗與方向"),
            ("catalog", "split_focus_drag_and_disable_follow_published_direction", "lost_split", "明暗與方向"),
            ("catalog", "translated_tooltips_obey_modal_mask_and_keyboard_insets", "lost_mask", "明暗與方向"),
            ("consumer", "新專案已用單一相依完成分層主題載入、發布與原生繪製", "未執行", "分層主題"),
            ("catalog", "live_updates_follow_the_focused_item", "lost_announcement", "拖曳"),
            ("catalog", "interrupted_split_never_writes_back", "unrelated_case", "拖曳"),
            ("consumer", "新專案已用單一相依完成欄寬確認、面板回復與交錯標記", "未執行", "幾何操作"),
            ("consumer", "新專案已用單一相依完成受控排序及拒絕重複發布", "未執行", "受控排序"),
            ("catalog", "export_cannot_cross_identical_record_mounts", "frozen_export_is_single_use", "列表"),
            ("catalog", "header_cannot_cross_windows_or_republished_order", "frozen_export_is_single_use", "重複測試 frozen_export_is_single_use"),
            ("catalog", "header_cannot_cross_windows_or_republished_order", "unrelated_case", "列表"),
            ("consumer", "新專案已用單一相依完成跨頁選取、凍結及確認", "新專案已用單一相依完成表單凍結、交付和結案", "跨頁選取"),
        ):
            def altered(name):
                """<summary>只覆寫記憶體中的一行，保留原始交付證據。</summary>"""
                data = read(name)
                if name == report:
                    self.assertEqual(data.count(marker), 1)
                    return data.replace(marker, replacement)
                return data

            with self.subTest(marker=marker), patch.object(verify_integrated, "read", side_effect=altered):
                with self.assertRaisesRegex(ValueError, error):
                    verify_integrated.comparison()

    def test_capture_report_is_not_playback(self):
        """<summary>拒絕以靜態重播充當前景驗收，或以同一份應用重複充當兩個來源。</summary>"""
        report = verify_integrated.read("captures")
        verify_integrated.captures(report)
        with self.assertRaisesRegex(ValueError, "播放或暫停"):
            verify_integrated.vectors(report)
        with self.assertRaisesRegex(ValueError, "靜態圖拒收"):
            verify_integrated.captures(report.replace("starter", "mac"))

    def test_early_exit_reports_input_without_retry(self):
        """<summary>視窗在回報前結束須指出哪個檔案失敗，不能當成暫時失焦。</summary>"""
        failed = CompletedProcess(["preview"], 1, "", 'Error: "未能擷取展廳"')
        with patch.object(verify_vectors.subprocess, "run", return_value=failed) as calls:
            with self.assertRaisesRegex(ValueError, r"\[preview --check-svg logo-dark.svg\].*未能擷取展廳") as error:
                verify_vectors.replay("/private/preview", "--check-svg", Path("/private/logo-dark.svg"))
            self.assertNotIn("/private/", str(error.exception))
            calls.assert_called_once()

    def test_vector_foreground_timeout(self):
        """<summary>前景播放未完成仍須報錯，且須保留原始訊息。其他錯誤不能歸因於桌面狀態。</summary>"""
        for message, expected in (("標誌未在前景完成播放", "舊預覽.*標誌未在前景完成播放"),
                                  ("其他錯誤", "視窗無法完成檢查 1 其他錯誤")):
            failed = CompletedProcess(["preview"], 1, "", message)
            with patch.object(verify_vectors.subprocess, "run", return_value=failed):
                with self.assertRaisesRegex(ValueError, expected):
                    verify_vectors.replay("preview")

    def test_interruption_recovery_requires_exact_states(self):
        """<summary>缺項、重複、擅自採用未發布檔、回退已發布檔或暫存未回收均須拒收。</summary>"""
        data = verify_integrated.read("recovery")
        verify_integrated.recovery(data)
        rows = data.splitlines(keepends=True)
        for bad in (data + rows[0], "".join(rows[1:]), data.replace("原版本", "新版本", 1),
                    data.replace("新版本", "缺檔", 1), data.replace("殘留=0", "殘留=1", 1)):
            with self.assertRaisesRegex(ValueError, "儲存中斷"):
                verify_integrated.recovery(bad)

    def test_catalog_groups_cannot_be_counted_twice(self):
        """<summary>同名目標、同一目標內的重複成功與截斷的尾段都不可充當新通過。</summary>"""
        rows = verify_integrated.read("catalog").splitlines()[2:]
        groups = verify_integrated.catalog_groups(rows)
        self.assertEqual(sum(map(len, groups.values())), 264)
        for case in ("search_commits_only_confirmed_text", "vector_preview_and_motion"):
            with self.assertRaisesRegex(ValueError, "搜尋組字或向量預覽案例缺漏"):
                verify_integrated.catalog_groups([row.replace(case, "substitution") for row in rows])
        for case in ("published_motion_is_scoped", "scoped_vectors_do_not_drive_the_window_clock",
                     "scoped_dialog_inherits_motion", "scoped_preview_preserves_manual_pause"):
            with self.assertRaisesRegex(ValueError, "區域動效案例缺漏"):
                verify_integrated.catalog_groups([row.replace(case, "substitution") for row in rows])
        for case in ("command_palette_named_focus_cycle", "command_accessible_selection_tracks_results",
                     "command_focused_row_cannot_activate_a_replacement", "command_long_list_focus_scroll_and_commit",
                     "commands_ime_and_stale_item"):
            with self.assertRaisesRegex(ValueError, "命令焦點案例缺漏"):
                verify_integrated.catalog_groups([row.replace(case, "substitution") for row in rows])
        self.assertIn("command_focus_returns_once_to_an_eligible_source", groups["rust-ui-bricks/reuse"])
        self.assertIn("bento::tests::nested_window_shortcuts", groups["rust-ui-bricks/egui_bento"])
        self.assertIn("check::nested_dialog_in_catalog", groups["rust-ui-bricks/catalog"])
        self.assertIn("nested_dialog_restores_one_trigger_per_escape", groups["rust-ui-bricks/panels"])
        self.assertIn("disabled_check_keeps_focus_and_global_position",groups["rust-ui-bricks/rows"])
        self.assertIn("table_cache_only_reuses_a_valid_publication",groups["rust-ui-bricks/compose"])
        self.assertIn("related_messages_only_point_to_current_nodes", groups["rust-ui-bricks/fields"])
        self.assertIn("preview_is_decoration_and_only_keyboard_draws_focus", groups["rust-ui-bricks/agenda"])
        index = rows.index("測試組 rust-ui-bricks/catalog")
        for bad in (rows[:index] + rows[index:] * 2, rows[:-1],
                    rows[:index+1] + [rows[index+2]] + rows[index+2:]):
            with self.assertRaises(ValueError):
                verify_integrated.catalog_groups(bad)

    def test_display_requires_measured_frames(self):
        """<summary>舊版、截斷、交換前後、畫布冒充雙倍視窗、過量色差與重用讀回圖片皆不可通過。</summary>"""
        report = verify_display.REPORT.read_text(encoding="utf-8")
        rows = report.splitlines()
        build = verify_support.fingerprint()
        verify_display.verify(report, build=build)
        with self.assertRaises(ValueError):
            verify_display.verify(report, build="0" * 64)
        with self.assertRaises(ValueError):
            verify_display.verify("\n".join(rows[:-1]))
        first, second = [row.split("\t") for row in rows[2:4]]
        for field, value in [(0, "dark"), (2, "before"), (3, "1121"), (5, first[5]),
                             (6, first[6]), (7, "3"), (8, first[8])]:
            changed = second.copy()
            changed[field] = value
            with self.subTest(field=field), self.assertRaises(ValueError):
                verify_display.verify("\n".join([*rows[:3], "\t".join(changed), *rows[4:]]))
        if second[3] == "1120":
            with self.assertRaises(ValueError):
                verify_display.verify(report.replace(second[6], second[5], 1))

    def test_five_renderers_cannot_share_or_exchange_evidence(self):
        """<summary>同一組驗收必須有五個不同執行檔和正確後端，不接受缺頁、跨平台或混用工具鏈。</summary>"""
        reports = {host: path.read_text(encoding="utf-8") for host, path in verify_display.REPORTS.items()}
        verified = verify_display.verify_all(reports=reports, system=verify_support.PLATFORM)
        self.assertEqual(verified.count("356 張"), 5)
        for missing in reports:
            with self.subTest(host=missing), self.assertRaisesRegex(ValueError, "五個宿主"):
                verify_display.verify_all(reports={key: value for key, value in reports.items() if key != missing})
        with self.assertRaisesRegex(ValueError, "繪製後端"):
            verify_display.verify_all(reports={**reports, "Iced": reports["Gpui"]})
        with self.assertRaisesRegex(ValueError, "實測平台"):
            verify_display.verify_all(reports=reports, system="不符的平台")
        header, body = reports["Gtk4"].split("\n", 1)
        for field, value in [(2, "glow"), (3, "另一平台"), (5, reports["Egui"].split("\t")[5]),
                             (6, "rustc 0.0.0")]:
            columns = header.split("\t")
            columns[field] = value
            with self.subTest(field=field), self.assertRaises(ValueError):
                verify_display.verify_all(reports={**reports, "Gtk4": "\t".join(columns) + "\n" + body})

    def test_web_canvas_requires_exact_original_pixels(self):
        """<summary>網頁取回的是未縮放的畫布，拒絕把兩倍繪製結果或容差套在直接取樣上。</summary>"""
        report = verify_display.REPORTS["Tauri"].read_text(encoding="utf-8")
        rows = report.splitlines()
        verify_display.verify(report, host="Tauri")
        for fields in ({3: "1120", 4: "1240", 6: "0" * 16, 7: "1"}, {6: "0" * 16, 7: "1"}, {7: "1"}):
            first = rows[2].split("\t")
            for index, value in fields.items():
                first[index] = value
            changed = "\n".join([*rows[:2], "\t".join(first), *rows[3:]])
            with self.subTest(fields=fields), self.assertRaisesRegex(ValueError, "尺寸、差異"):
                verify_display.verify(changed, host="Tauri")

    def test_display_requires_archived_pixels_when_requested(self):
        """<summary>報告格式正確也不能充當原圖，原圖缺少、截斷或尺寸錯誤都要拒收。</summary>"""
        report = verify_display.REPORT.read_text(encoding="utf-8")
        with TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            with self.assertRaisesRegex(ValueError, "影像缺失"):
                verify_display.verify(report, root)
            (root / "light").mkdir()
            (root / "light/bricks.button-before.png").write_bytes(b"\x89PNG")
            with self.assertRaisesRegex(ValueError, "尺寸或格式"):
                verify_display.verify(report, root)

    def test_idle_precedes_each_window(self):
        """<summary>首次播放及失焦重開前均須確認閒置。無法核對或逾時時不得啟動視窗。</summary>"""
        busy = '    "HIDIdleTime" = 7999999999'
        idle = '    "HIDIdleTime" = 8000000000'
        lost = CompletedProcess(["preview"], 1, "", 'Error: "標誌未在前景完成播放，焦點 Some(false)，時間 1s，已讀取 1 幀"')
        ok = CompletedProcess(["preview"], 0, "完整", "")
        with patch.object(verify_vectors.subprocess, "check_output", side_effect=[idle+"\n"+busy, idle, idle]) as reads, \
                patch.object(verify_vectors.time, "sleep") as sleep, \
                patch.object(verify_vectors.subprocess, "run", side_effect=[lost, ok]) as starts:
            self.assertEqual(verify_vectors.replay("preview", "--check-animation", wait_idle=True), "完整")
            self.assertEqual((reads.call_count, sleep.call_count, starts.call_count), (3, 1, 2))
        with patch.object(verify_vectors.subprocess, "run") as starts:
            with patch.object(verify_vectors.subprocess, "check_output", return_value='    "HIDIdleTime" = -1'):
                with self.assertRaisesRegex(ValueError, "閒置時間"):
                    verify_vectors.replay("preview", "--capture", wait_idle=True)
            with patch.object(verify_vectors.time, "monotonic", side_effect=[0, 60]):
                with self.assertRaisesRegex(TimeoutError, "等待桌面"):
                    verify_vectors.replay("preview", "--check-svg", "logo.svg", wait_idle=True)
            starts.assert_not_called()

    def test_focus_restart_needs_a_whole_new_run(self):
        """<summary>只有明確失焦會重試，最多三次。任一次實際輸出錯誤都立即停止。</summary>"""
        lost = CompletedProcess(["preview"], 1, "部分畫面", 'Error: "標誌未在前景完成播放，焦點 Some(false)，時間 1.108714292s，已讀取 1 幀"')
        ok = CompletedProcess(["preview"], 0, "新畫面", "")
        bad = CompletedProcess(["preview"], 1, "", "標誌未改變")
        with patch.object(verify_vectors.subprocess, "run", side_effect=[lost, ok]) as calls:
            self.assertEqual(verify_vectors.replay("preview", "--check-animation"), "新畫面")
            self.assertEqual(calls.call_count, 2)
        for args, results, count in [
                (("--check-svg", "x.svg"), [lost, lost, lost, ok], 3),
                (("--check-animation",), [lost, bad, ok], 2),
                (("--capture",), [lost, ok], 1)]:
            with patch.object(verify_vectors.subprocess, "run", side_effect=results) as calls:
                with self.assertRaises(ValueError):
                    verify_vectors.replay("preview", *args)
                self.assertEqual(calls.call_count, count)

    def test_vector_sources(self):
        """<summary>兩個來源、七份動態原稿、外部匯入、靜態對照及配置量測缺一不可。</summary>"""
        data = verify_integrated.read("import")
        verify_integrated.vectors(data)
        for before, after in (("allocations: 0", "allocations: 1"), ("1000 次", "999 次"),
                              ("測試來源 starter", "測試來源 mac"), ("mark-dark.svg", "mark.svg"),
                              ("logo-cast-dark.svg", "logo-cast-light.svg"), ("mark-app.svg", "mark.svg"),
                              ("logo-light.svg", "logo-dark.svg"),
                              ("預覽區域 ", "標誌區域 "), ("暫停後圖示逐像素一致", "未驗證"),
                              ("靜態圖拒絕動畫驗收", "")):
            with self.subTest(before=before), self.assertRaises(ValueError):
                verify_integrated.vectors(data.replace(before, after, 1))

    def test_unclosed_window(self):
        """<summary>每個情境都要在自己的範圍內結案且只能結案一次。</summary>"""
        data = verify_integrated.read("desktop")
        verify_integrated.desktop(data)
        first = next(line for line in data.splitlines() if line.startswith("視窗結案 "))
        for sample in (data.replace(first, "", 1), data.replace(first, first + "\n" + first, 1),
                       data.replace("未結案 0", "未結案 1", 1)):
            with self.assertRaises(ValueError):
                verify_integrated.desktop(sample)


class PairEvidenceTest(unittest.TestCase):
    """<summary>由已通過的明暗證據複製錯誤樣本，每次只改一個條件。</summary>"""

    def test_same_build_device_evidence(self):
        """<summary>INV-20 驗證同一格的來源、宿主、鎖檔、平台與實測內容，換版或混用一律拒收。</summary>"""
        header = verify_support.verified_reports()["Egui"].splitlines()[0].split("\t")
        stamp = verify_support.identity("bricks.dialog", "Egui", header[4])
        device = f"裝置\t{header[2]}\t{header[6]}\t字型\t輔助工具"
        record = stamp + "\n" + device + "\n" + "\n".join(
            f"{key}\t通過\t在實體視窗觀察到 {key}" for key in verify_support.CHECKS)
        self.assertEqual(verify_support.missing(stamp, record), ())
        for item in stamp.split("\t"):
            with self.subTest(field=item), self.assertRaises(ValueError):
                verify_support.missing(stamp, record.replace(item, "別版", 1))
        with self.assertRaises(ValueError):
            verify_support.missing(stamp, record + "\n" + record.splitlines()[2])
        with self.assertRaises(ValueError):
            verify_support.missing(stamp, record.replace(device, "未記錄"))
        with self.assertRaises(ValueError):
            verify_support.missing(stamp, record.replace("在實體視窗觀察到 鍵盤", " "))
        for invalid in (stamp.replace(header[4], "a" * 64), stamp.replace("bricks.dialog", "bricks.unknown")):
            with self.assertRaises(ValueError):
                verify_support.missing(invalid, record.replace(stamp, invalid))

    def test_device_reports_match_actual_host(self):
        """<summary>在隔離目錄逐宿主改錯後端或工具鏈，保留完整五項記錄，確認正式驗收也會拒收。</summary>"""
        reports = verify_support.verified_reports()
        with TemporaryDirectory() as tmp, patch.object(verify_support, "DEVICE", Path(tmp).resolve()), \
                patch.object(verify_support, "verified_reports", return_value=reports):
            for host, report in reports.items():
                header = report.splitlines()[0].split("\t")
                stamp = verify_support.identity("bricks.dialog", host, header[4])
                device = f"測試裝置\t{header[2]}\t{header[6]}\t測試字型\t測試工具"
                path = verify_support.DEVICE / f"{host}-bricks.dialog.tsv"
                lines = [f"{name}\t通過\t模擬 {name}" for name in verify_support.CHECKS]
                for old, new in ((header[2], "gsk" if header[2] != "gsk" else "glow"),
                                 (header[6], "rustc 0.0.0")):
                    path.write_text("\n".join([stamp, device.replace(old, new), *lines]))
                    with self.subTest(host=host, field=old), self.assertRaisesRegex(ValueError, "繪製後端或工具鏈"):
                        verify_support.audit()
                path.write_text("\n".join([stamp, device, *lines]))
                self.assertEqual(verify_support.audit()["bricks.dialog", host], ())
            self.assertEqual(len(verify_support.audit()), 445)
            invalid = verify_support.DEVICE / "Egui-bricks.button.tsv"
            invalid.symlink_to(path)
            with self.assertRaisesRegex(ValueError, "不可為連結"):
                verify_support.audit()
            invalid.unlink()
            invalid.mkdir()
            with self.assertRaisesRegex(ValueError, "一般檔案"):
                verify_support.audit()
            invalid.rmdir()
            (verify_support.DEVICE / "非登錄.TSV").write_text("無效")
            with self.assertRaisesRegex(ValueError, "未列入配對"):
                verify_support.audit()

    def test_device_partial_and_failed(self):
        """<summary>盤點頁只需要分類結果。檢查未測、部分完成、失敗與待覆核，避免帶入觀察者的原始資料。</summary>"""
        header = verify_support.verified_reports()["Gtk4"].splitlines()[0]
        fields = header.split("\t")
        stamp = verify_support.identity("bricks.dialog", "Gtk4", fields[4])
        device = f"測試裝置\t{fields[2]}\t{fields[6]}\t字型\t讀屏"
        text = stamp + "\n" + device + "\n"
        for invalid in ("", "讀屏\t未測\t空", "鍵盤\t通過\t甲\t乙", "縮放\t通過\t\x00"):
            with self.assertRaises(ValueError):
                verify_support.observation(stamp, text + invalid, header)
        self.assertEqual(verify_support.progress({})[0], "尚未實測")
        text += "鍵盤\t通過\t測試鍵盤與證據位置\n"
        partial = verify_support.observation(stamp, text, header)
        self.assertEqual(partial, {"鍵盤": "通過"})
        self.assertEqual(verify_support.progress(partial)[0], "部分實測")
        mixed = verify_support.observation(stamp, text + "讀屏\t未通過\t無回應", header)
        self.assertEqual(verify_support.progress(mixed), ("實測未通過", "受限，未通過 讀屏。待驗 縮放、減少動效、實際呈現"))
        self.assertEqual(verify_support.gaps(mixed), verify_support.CHECKS[1:])
        self.assertEqual(verify_support.progress(dict.fromkeys(verify_support.CHECKS, "通過"))[0], "待人工覆核")

    def test_overlay_device_dependencies(self):
        """<summary>OVL-36 逐宿主移除或拒絕一項實測，檢查共用畫布的成功不能抵銷缺項。</summary>"""
        required = ("鍵盤", "讀屏", "縮放", "減少動效", "實際呈現")
        for host, report in verify_support.verified_reports().items():
            header = report.splitlines()[0]
            fields = header.split("\t")
            device = f"裝置\t{fields[2]}\t{fields[6]}\t字型\t讀屏"
            for name in ("dialog", "tooltip", "popover", "menu", "drawer"):
                stamp = verify_support.identity("bricks." + name, host, fields[4])
                self.assertEqual(verify_support.gaps(verify_support.observation(stamp, None, header)), required)
                for absent in required:
                    rows = [f"{k}\t通過\t個別觀察 {k}" for k in required if k != absent]
                    for extra in ([], [f"{absent}\t未通過\t功能無回應"]):
                        record = "\n".join([stamp, device, *rows, *extra])
                        self.assertEqual(verify_support.gaps(verify_support.observation(stamp, record, header)), (absent,))

    def test_capture_order_and_source(self):
        """<summary>同一組圖片交換次序、缺圖或配對版本變動，皆不能延用舊收據。</summary>"""
        table = pairs.FILE.read_text(encoding="utf-8")
        keys = list(pairs.cases())
        # 只測試收據分隔及順序，圖片解碼與真實像素另交給瀏覽器回歸。
        header = bytes.fromhex("89504e470d0a1a0a0000000d49484452000002300000026c0806")
        end = bytes.fromhex("49454e44ae426082")
        images = {key: [header + bytes([index, phase]) + end for phase in range(4)]
                  for index, key in enumerate(keys)}
        expected = pairs.canvas_proof(table, images)
        self.assertEqual(expected, pairs.canvas_proof(table, dict(reversed(list(images.items())))))
        first = images[keys[0]]
        for changed in (first[::-1], images[keys[1]], [first[0], *first[:-1]]):
            with patch.dict(images, {keys[0]: changed}):
                self.assertNotEqual(expected, pairs.canvas_proof(table, images))
        for invalid in (first[:3], [*first[:3], first[3][:-1]]):
            with patch.dict(images, {keys[0]: invalid}), self.assertRaisesRegex(ValueError, "畫布"):
                pairs.canvas_proof(table, images)
        with self.assertRaisesRegex(ValueError, "畫布清單"):
            pairs.canvas_proof(table, {keys[0]: first})
        lines = table.splitlines()
        for index in range(1, 6):
            row = lines[index].split("\t")
            row[2] = str(int(row[2]) + 1)
            lines[index] = "\t".join(row)
        self.assertNotEqual(expected, pairs.canvas_proof("\n".join(lines) + "\n", images))

    def test_broken_matrix(self):
        """<summary>少列、多列、宿主或劇本錯配都不能被其他配對補足。</summary>"""
        lines = pairs.FILE.read_text(encoding="utf-8").splitlines()
        self.assertEqual(len(pairs.read("\n".join(lines))), 445)
        for invalid in (lines[:-1], lines + lines[-1:], [*lines[:2], *lines[1:]], [lines[0], *lines[2:]]):
            with self.assertRaises(ValueError):
                pairs.read("\n".join(invalid))

    def test_broken_observations(self):
        """<summary>同畫面、零輸入、不同畫布和不同劇本都應拒收。</summary>"""
        lines = pairs.FILE.read_text(encoding="utf-8").splitlines()
        row = lines[2].split("\t")
        for column, replacement in ((1, "Egui"), (2, "0"), (2, str(int(row[2]) + 1)),
                                    (4, row[3]), (6, row[5]), (3, "f"*16), (7, "錯誤事件"), (8, "錯誤條件")):
            changed = row.copy()
            changed[column] = replacement
            with self.subTest(column=column, replacement=replacement), self.assertRaises(ValueError):
                pairs.read("\n".join([*lines[:2], "\t".join(changed), *lines[3:]]))


class GalleryEvidenceTest(unittest.TestCase):
    """<summary>每筆展廳操作必須能在搬移後的原生測試找到結果。</summary>"""

    def test_wrong_host_or_missing_case(self):
        """<summary>流程總數不變時仍要拒絕跨宿主、重複名稱與不存在的測試。</summary>"""
        with (EVIDENCE / "component-coverage.tsv").open(encoding="utf-8", newline="") as file:
            rows = list(csv.DictReader(file, delimiter="\t"))
        evidence = (EVIDENCE / "catalog-macos-arm64.txt").read_text(encoding="utf-8")
        verify_gallery(evidence, rows)
        row = next(row for row in rows if row["元件識別"] == "bricks.seat_map" and row["宿主"] == "Egui")
        for field, value in (("宿主", "Iced"), ("可重跑操作", "展廳 · 選座 · nonexistent"), ("元件識別", "bricks.slider")):
            with self.subTest(field=field), patch.dict(row, {field: value}), self.assertRaises(ValueError):
                verify_gallery(evidence, rows)
        with self.assertRaises(ValueError):
            verify_gallery(evidence.replace("展廳通過 quote_and_seat", "展廳通過 scroll_and_footer"), rows)


class CoreEvidenceTest(unittest.TestCase):
    """<summary>即使附錄和報告一起更新，仍須與 Rust 量測清單相符。</summary>"""

    def test_missing_measurement(self):
        """<summary>同時刪除一項量測、附錄列並修訂總數，驗證仍可查出缺少的欄位。</summary>"""
        report = (EVIDENCE / "core-macos-arm64.txt").read_text(encoding="utf-8")
        appendix = (BASE / "驗收記錄.md").read_text(encoding="utf-8")
        count = verify_core(report, appendix)
        for name in ("rejected_turn", "textarea_commit_check", "password_blur", "combobox_reply", "otp_delivery", "calendar_delivery", "segment_delivery", "stepper_hold", "range_drag", "half_star"):
            with self.subTest(name=name):
                lines = [line for line in report.splitlines() if not line.startswith(f"[0GC PROOF] {name} ")]
                rows = [line for line in appendix.splitlines() if not line.startswith(f"| `{name}` |")]
                amended = "\n".join(rows).replace(f"{count} 條指定路徑", f"{count - 1} 條指定路徑")
                with self.assertRaisesRegex(ValueError, name):
                    verify_core("\n".join(lines), amended)


class DistributionTest(unittest.TestCase):
    """<summary>即使舊版包的校驗清單有效，也要能查出跨包及來源差異。</summary>"""

    def setUp(self):
        """<summary>建立有一個入口及一個展廳模組的最小套件。</summary>"""
        temporary = TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.files = {"examples/egui_bento.rs": b"main", "examples/bento/board.rs": b"board",
                      "examples/catalog_ui/embedded.rs": b"catalog", "examples/catalog_ui/exports.rs": b"api"}
        self.package = dict(self.files, **{"Cargo.lock": b"locked"})
        self.write(kit.NAME, self.package)
        self.apps = {kit.NAME + "/" + key: data for key, data in self.package.items()}
        self.apps.update({"README.md": kit.starter_guide(), "鏽磚展廳/src/main.rs": b"main",
                          "鏽磚展廳/src/catalog_ui.rs": b"api",
                          "鏽磚展廳/src/bento/board.rs": b"board"})
        self.write(kit.STARTER, self.apps)

    def write(self, name, files):
        """<summary>刻意更新校驗清單，測試逐檔比較能否獨立偵測變更。</summary>"""
        files["SHA256SUMS"] = kit.manifest(files)
        kit.write_archive(self.root / (name + ".zip"), name, files)

    def verify(self):
        """<summary>只替換來源讀取，保留實際的解壓檢查路徑。</summary>"""
        with patch.object(kit, "sources", return_value=self.files.items()):
            kit.verify_pair(self.root)

    def test_stale_source(self):
        """<summary>已封裝來源發生增、刪、改時均須拒絕。</summary>"""
        self.verify()
        for key, value in (("new.rs", b"new"), ("examples/bento/board.rs", b"changed"),
                           ("examples/egui_bento.rs", None)):
            with self.subTest(key=key), patch.dict(self.files):
                if value is None:
                    del self.files[key]
                else:
                    self.files[key] = value
                with self.assertRaisesRegex(ValueError, "精簡開發包"):
                    self.verify()

    def test_split_bundle(self):
        """<summary>個別應用入口及套件根鎖檔都在比對範圍。</summary>"""
        for name in ("鏽磚展廳/src/bento/board.rs", "鏽磚展廳/src/catalog_ui.rs", kit.NAME + "/Cargo.lock"):
            with self.subTest(name=name), patch.dict(self.apps, {name: b"old"}):
                self.write(kit.STARTER, self.apps)
                with self.assertRaisesRegex(ValueError, "起始工程"):
                    self.verify()

    def test_manifest(self):
        """<summary>缺少或損壞的清單不能作為成功證據。</summary>"""
        self.package["SHA256SUMS"] = b""
        kit.write_archive(self.root / (kit.NAME + ".zip"), kit.NAME, self.package)
        with self.assertRaisesRegex(ValueError, "校驗清單"):
            self.verify()

    def test_duplicate_app(self):
        """<summary>不同應用夾重複內含同名執行檔時不可覆寫前一份摘要。</summary>"""
        path = self.root / "app.zip"
        with ZipFile(path, "w") as archive:
            for title in ("a", "b"):
                archive.writestr(title + ".app/Contents/MacOS/demo", b"data")
        with self.assertRaisesRegex(ValueError, "重複"):
            executables(path, {"demo"})

    def test_stale_embedded_pairs(self):
        """<summary>同一份單一執行檔即使名稱和結構正確，也必須和這輪配對表逐位元組一致。</summary>"""
        path = self.root / "app.zip"
        with ZipFile(path, "w") as archive:
            archive.writestr("鏽磚.app/Contents/MacOS/demo", b"prefix\0A\t123\nB\t456\n\0tail")
        executables(path, {"demo"}, pair_table=b"A\t123\nB\t456\n")
        for invalid in (b"", b"A\t123\nB\t457\n", b"A\t123\nB\t456\nC"):
            with self.subTest(invalid=invalid), self.assertRaisesRegex(ValueError, "內嵌配對表"):
                executables(path, {"demo"}, pair_table=invalid)

    def app_sample(self):
        """<summary>建立含中英名稱及原稿摘要的最小封裝素材，測試不需存取簽章憑證或啟動程式。</summary>"""
        root = self.root / "sample" / mac_preview.NAME
        app = root / (mac_preview.TITLE + ".app") / "Contents"
        for folder in ("MacOS", "Resources", "_CodeSignature"):
            (app / folder).mkdir(parents=True)
        (root / "使用說明.txt").write_text(mac_preview.TITLE, encoding="utf-8")
        info = {"CFBundleName": mac_preview.TITLE, "CFBundleDisplayName": mac_preview.TITLE,
                "CFBundleExecutable": mac_preview.BINARY, "CFBundleIdentifier": "dev.rust-ui-bricks.desktop",
                "CFBundleIconFile": "RustUIBricks.icns", "CFBundlePackageType": "APPL"}
        (app / "Info.plist").write_bytes(plistlib.dumps(info))
        icon = b"icns\0\0\0\x0csign"
        (app / "Resources/RustUIBricks.icns").write_bytes(icon)
        receipt = {"files2": {"Resources/RustUIBricks.icns": {"hash2": sha256(icon).digest()}}}
        (app / "_CodeSignature/CodeResources").write_bytes(plistlib.dumps(receipt))
        logos = package.ROOT / "assets/logo"
        binary = app / "MacOS" / mac_preview.BINARY
        binary.write_bytes(pairs.FILE.read_bytes() + (logos / "native/mark-app.png").read_bytes() +
                           b"".join((logos / f"{key}.svg").read_bytes() for key in kit.LOGOS) +
                           b"".join(sha256((logos / key).read_bytes()).hexdigest().encode("ascii")
                                    for key in ("mark.svg", "mark-dark.svg")))
        binary.chmod(0o755)
        return root, app

    def test_chinese_archive_and_brand(self):
        """<summary>測試解壓後的名稱、顯示名、圖示、向量來源及權限，保留有效的配對表以隔離失敗原因。</summary>"""
        root, app = self.app_sample()
        path = self.root / "brand.zip"
        mac_preview.archive_preview(root, path)
        with ZipFile(path) as archive:
            self.assertTrue(all(entry.flag_bits & 0x800 for entry in archive.infolist()))
        expected = {mac_preview.BINARY}
        executables(path, expected, pair_table=pairs.FILE.read_bytes(), branded=True)
        binary = app / "MacOS" / mac_preview.BINARY
        info = app / "Info.plist"
        icon = app / "Resources/RustUIBricks.icns"
        for index, (file, changed, reason) in enumerate((
            (info, plistlib.dumps(dict(plistlib.loads(info.read_bytes()), CFBundleDisplayName="舊預覽")), "應用資訊"),
            (binary, binary.read_bytes()[:-64], "mark-dark.svg"),
            (binary, binary.read_bytes().replace((package.ROOT / "assets/logo/logo-dark.svg").read_bytes(), b""), "logo-dark.svg"),
            (binary, pairs.FILE.read_bytes() + binary.read_bytes()[-128:], "視窗圖示"),
            (icon, icon.read_bytes()[:-1] + b"X", "應用圖示"),
        )):
            old = file.read_bytes()
            file.write_bytes(changed)
            archive = self.root / f"changed-{index}.zip"
            mac_preview.archive_preview(root, archive)
            file.write_bytes(old)
            with self.subTest(reason=reason), self.assertRaisesRegex(ValueError, reason):
                executables(archive, expected, pair_table=pairs.FILE.read_bytes(), branded=True)
        app.parent.rename(root / "Old.app")
        mac_preview.archive_preview(root, self.root / "old.zip")
        with self.assertRaisesRegex(ValueError, "中文名稱"):
            executables(self.root / "old.zip", expected, branded=True)

    def prepare_delivery(self):
        """<summary>組合五個最小壓縮包，只替換各種包的檔案來源和目標目錄。</summary>"""
        build = self.root / "build"
        build.mkdir()
        self.incoming = build / portable_kit.NAME
        self.delivered = self.root / portable_kit.NAME
        self.checksums = self.root / "SHA256SUMS"
        kit.write_archive(self.incoming, portable_kit.DIRECTORY, {"lib.rs": b"new"})
        (build / "SHA256SUMS").write_text(f"{sha256(self.incoming.read_bytes()).hexdigest()}  {self.incoming.name}\n")
        source = build / "lib.rs"
        source.write_bytes(b"current")
        self.write(package.NAME, {"lib.rs": source.read_bytes()})
        root, _ = self.app_sample()
        mac_preview.archive_preview(root, self.root / (mac_preview.NAME + ".zip"))
        for module, directory, files in ((kit, self.root, self.files), (package, self.root, {"lib.rs": source}),
                                         (portable_kit, build, {"lib.rs": b"new"})):
            for replacement in (patch.object(module, "OUTPUT", directory),
                                patch.object(module, "sources", return_value=files.items())):
                replacement.start()
                self.addCleanup(replacement.stop)

    def test_delivery_copy(self):
        """<summary>複驗只讀交付目錄，錯版按需包即使更新校驗清單也不能通過。</summary>"""
        self.prepare_delivery()
        self.delivered.write_bytes(b"old")
        (self.root / "交付說明.md").write_text("新版")
        delivery(assemble=True)
        self.assertEqual(self.incoming.read_bytes(), self.delivered.read_bytes())
        self.incoming.write_bytes(b"unrelated")
        delivery(assemble=False)
        (self.root / "交付說明.md").write_text("已更改")
        with self.assertRaisesRegex(ValueError, "校驗清單不一致"):
            delivery(assemble=False)
        kit.write_archive(self.delivered, portable_kit.DIRECTORY, {"lib.rs": b"old"})
        self.checksums.write_bytes(delivery_manifest(self.root, self.delivered))
        with self.assertRaisesRegex(ValueError, "按需開發包"):
            delivery(assemble=False)

    def test_assembly_rejects_stale_inputs(self):
        """<summary>部分套件已過期時，保留交付目錄原先的副本與清單。</summary>"""
        self.prepare_delivery()
        self.delivered.write_bytes(b"previous")
        self.checksums.write_bytes(b"old list")
        self.files["examples/egui_bento.rs"] = b"changed"
        with self.assertRaisesRegex(ValueError, "精簡開發包"):
            delivery(assemble=True)
        self.assertEqual(self.delivered.read_bytes(), b"previous")
        self.assertEqual(self.checksums.read_bytes(), b"old list")

    def test_delivery_rebuilds_review_without_local_shots(self):
        """<summary>允許未附元件圖的文字版。來源、程式與畫布都必須相符，即使重新算過整包摘要也一樣。</summary>"""
        # 先計算真實工程識別。下方最小包會把覆核用的來源清單暫時換成單一測試檔。
        source_stamp = patch.object(verify_support, "fingerprint", return_value=verify_support.fingerprint())
        source_stamp.start()
        self.addCleanup(source_stamp.stop)
        self.prepare_delivery()
        spec = spec_from_file_location("review", package.ROOT / "research/acceptance-review/build.py")
        review = module_from_spec(spec)
        spec.loader.exec_module(review)
        page = self.root / "驗收盤點.html"
        original, _ = review.render()
        page.write_text(original, encoding="utf-8")
        with patch.dict(os.environ, {"BRICKS_SNAPSHOTS": str(self.root / "no-such-folder")}):
            delivery(assemble=True)
            delivery(assemble=False)
        self.incoming.write_bytes(self.delivered.read_bytes())
        for stale in ("過期錯誤資料", original.replace("ARCH-01", "ARCH-02", 1),
                      original.replace('"layer":"GSK 圖片節點"', '"layer":"錯誤的繪製器"', 1),
                      original.replace("four_presentations_preserve_one_frozen_write", "obsolete_test", 1),
                      original.replace('"images":[]', '"images":["AA=="]', 1),
                      original.replace("const data=", "const obsolete=", 1)):
            self.assertNotEqual(original, stale)
            page.write_text(stale, encoding="utf-8")
            self.checksums.write_bytes(delivery_manifest(self.root, self.delivered))
            for assemble in (True, False):
                with self.subTest(assemble=assemble), self.assertRaisesRegex(ValueError, "驗收盤點"):
                    delivery(assemble)
        self.assertEqual(self.delivered.read_bytes(), self.incoming.read_bytes())


if __name__ == "__main__":
    unittest.main()
