"""<summary>從同一工作區執行純核心測試。中止型目標的四項故障注入必須在獨立實例驗證。</summary>"""
import argparse
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
WASI = "wasm32-wasip2"
INTEL = "x86_64-apple-darwin"
DEATHS = {
    "readiness_unwind_keeps_unattempted_item": "模擬就緒檢查展開",
    "host_unwind_has_fixed_diagnostics": "模擬外部介面展開",
    "receiver_unwind_quarantines_only_the_faulty_window": "模擬接收器展開",
    "shutdown_stops_using_a_faulty_shared_receiver": "模擬接收器展開",
}
RECOVERABLE = {"readiness_failure_recovers_the_current_item_once",
               "readiness_keeps_fifo_and_close_waits_for_the_tail",
               "host_faults_have_fixed_diagnostics", "explicit_host_failure_preserves_only_the_undelivered_tail"}


def execute(args, timeout=90):
    """<summary>以前景程序執行單一測試檔。保留輸出以便指出第一處失敗。</summary>"""
    result = subprocess.run(args, cwd=ROOT, text=True, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, timeout=timeout)
    if result.returncode:
        raise RuntimeError(result.stdout[-4000:])
    return result.stdout


def build(target, directory):
    """<summary>只讀取本輪編譯器回傳的測試路徑，不掃描舊產物或以檔名猜測。</summary>"""
    args = ["cargo", "test", "--locked", "--offline", "--workspace", "--lib", "--tests",
            "--no-run", "--release", "--target", target, "--message-format=json",
            "--target-dir", str(directory), "--jobs", "1"]
    result = subprocess.run(args, cwd=ROOT, text=True, stdout=subprocess.PIPE, timeout=600,
                            env={**os.environ, "CARGO_HOME": str(directory / "empty-home")})
    if result.returncode:
        raise RuntimeError(result.stdout[-4000:])
    binaries = {}
    for entry in map(json.loads, result.stdout.splitlines()):
        if entry["reason"] != "compiler-artifact" or not entry["profile"]["test"] or not entry["executable"]:
            continue
        name = entry["target"]["name"]
        path = Path(entry["executable"]).resolve()
        if name in binaries or directory not in path.parents or not path.is_file():
            raise ValueError(f"測試路徑重複或超出本輪編譯目錄 {name}")
        binaries[name] = path
    tests = {p.stem for p in ROOT.glob("crates/*/tests/*.rs")}
    libraries = {p.name.replace("-", "_") for p in (ROOT / "crates").glob("bricks-*") if (p / "src/lib.rs").is_file()}
    if set(binaries) != tests | libraries:
        raise ValueError(f"測試檔案不符 {set(binaries) ^ (tests | libraries)}")
    return binaries


def check_abort(name, result):
    """<summary>只接受指定故障點的預期中止。載入失敗、其他斷言及正常退出均拒收。</summary>"""
    log = result.stdout
    message = re.escape(DEATHS[name])
    if (result.returncode != 134 or log.count("panicked at") != 1 or
            not re.search(r"running 1 test\ntest " + re.escape(name) + r" \.\.\. ", log) or
            not re.search(r"panicked at crates/bricks-testkit/tests/window_cleanup.rs:\d+:\d+:\n" + message + r"\n", log) or
            "wasm trap: wasm `unreachable` instruction executed" not in log or "test result:" in log):
        raise RuntimeError(f"隔離中止不符 {name}\n{log[-1500:]}")


def counters(log):
    """<summary>核對正負對照、既有路徑全集、三種次數和四種位元組。釋放整個執行期另列。</summary>"""
    pattern = r"\[0GC PROOF\]\s+(\S+)"
    baseline = (ROOT / "hosts/evidence/core-macos-arm64.txt").read_text()
    expected = set(re.findall(pattern, baseline))
    rows = re.findall(pattern + r" +iters=10000 allocs=0 reallocs=0 deallocs=0 bytes=0/0/0/0"
                      r" p50=\d+ns p95=\d+ns p99=(\d+)ns max=\d+ns", log)
    if ("rejected_turn" not in expected or len(expected) != 84 or len(rows) != len(expected) or {name for name, _ in rows} != expected or
            log.count("[0GC PROOF]") != len(rows) or
            log.count("[CONTROL] nested_rejected=true host_total=[1, 0, 1, 48, 0, 0, 48]") != 1 or
            "positive=[1, 1, 1, 64, 64, 128, 128] empty=[0, 0, 0, 0, 0, 0, 0]" not in log):
        raise ValueError("配置對照或逐路徑量測不符")
    if (log.count("[DROP]") != 2 or
            "[DROP] connected=true iters=10000 allocs=0 reallocs=0 deallocs=0" not in log or
            not re.search(r"\[DROP\] connected=false iters=10000 allocs=0 reallocs=0 deallocs=[1-9]\d*", log)):
        raise ValueError("執行期釋放帳目不符")
    scale = re.findall(r"^\[LIST SCALE\] (\w+) rows=(\d+) samples=200 counts=0/0/0/0/0/0/0 "
                       r"p50=(\d+)ns p99=(\d+)ns max=(\d+)ns over_60hz=(\d+)$", log, re.M)
    if [(work, int(n)) for work,n,*_ in scale] != [
            ("filter_sort",32),("filter_sort",512),("filter_sort",4096),("focus_window",100000)]:
        raise ValueError("列表工作量或配置計數不符")
    for work,n,median,p99,peak,late in scale:
        if not int(median) <= int(p99) <= int(peak) or not 0 <= int(late) <= 200:
            raise ValueError("列表百分位或參考幀數不符")
    for row in log.splitlines():
        if row.startswith(("[0GC PROOF]", "[DROP]", "[LIST SCALE]")) or "[CONTROL]" in row:
            print(row[row.index("["):])
    print("量測", len(rows), "項，最大第 99 百分位", max(int(p99) for _, p99 in rows), "奈秒")


# 逐項比對執行名稱，防止只用無關的新增測試補足總數。
LIFECYCLE = {
    "bricks_resolve": {
        "snapshot::resource_closure_has_bounded_paths",
    },
    "theme_format_and_fuzz": {
        "explicit_format_limits_and_overflow",
        "structural_and_semantic_checks_are_independent_of_section_digests",
        "theme_declarations_reject_non_catalog_input",
        "invalid_declaration_graph_preserves_publication",
        "explicit_button_paints_survive_state_recipes",
        "rejected_assets_preserve_font_and_measurement",
        "declaration_roundtrip_preserves_resets_and_limits",
        "icon_catalog_keeps_index_and_theme_limits_separate",
    },
    "recovery": {
        "composite_text_requires_actual_contrast",
        "latest_appearance_owns_measurements_and_forced_color_evidence",
    },
    "list_contract": {
        "reusing_row_storage_cannot_reuse_measurements_or_queries",
        "scoped_delivery_preserves_the_frozen_eligible_set",
    },
    "fixed_text": {
        "editor_defers_rebuild_and_consumes_only_current_measurements",
    },
    "anchored_geometry": {
        "shuffled_preferences_are_independent_of_prior_layouts",
        "translated_corner_menu_keeps_its_safe_area_or_declines",
    },
    "adapters_and_widgets": {
        "recovery_rejects_substituted_baselines",
    },
    "overlay_session": {
        "five_surface_roles_keep_independent_hover_and_focus",
        "full_overlay_rejects_non_visual_fields_atomically",
        "invalidation_before_first_frame_requires_new_position",
        "modal_menu_chain_has_one_keyboard_owner",
        "reopening_before_animations_finish_keeps_the_latest_lock",
        "stale_geometry_has_a_typed_reply_only_for_hit_dependent_input",
        "stale_release_cannot_steal_a_new_pointer",
        "style_refresh_only_invalidates_measured_properties",
        "invalid_open_never_owns_a_lock",
        "unversioned_reply_never_settles_another_request",
        "scroll_never_bypasses_pending_interception",
        "debug_never_serializes_overlay_contents",
        "relayout_cancels_only_geometric_interception",
        "empty_tip_keyboard_and_zero",
        "detached_surfaces_follow_source_and_keep_independent_recipes",
        "detached_menu_bubbling_and_manual_open",
        "top_tooltip_consumes_one_escape_only",
        "logical_menu_navigation_has_explicit_leave",
        "back_is_a_single_interceptable_input",
        "dragging_in_either_direction_consumes_backdrop_capture",
        "initial_focus_and_restore_are_conditional",
        "fallback_respects_kind_and_modal_permission",
        "internal_scroll_viewport_and_threshold_use_distinct_paths",
        "scoped_lock_restores_original_only_at_last_handoff",
        "parent_detach_retires_the_entire_lineage",
        "thousand_reopens_balance_every_subscription",
        "authority_cannot_be_swapped_mid_handoff",
        "tauri_reload_fences_position_interception_and_delivery",
    },
    "list_policies": {
        "reset_sort_is_a_new_order",
        "size_and_correction_do_not_share_a_policy",
        "invalid_request_preserves_the_active_query",
        "extending_at_a_boundary_does_not_undo_selection",
        "focus_and_activation_are_not_checkboxes",
        "lazy_children_never_inherit_a_past_command",
        "tree_rejects_cycles_and_orders_siblings_atomically",
        "typed_sort_orders_nulls_numbers_and_localized_text",
        "remote_keeps_provider_order_and_rejects_missing_schema",
        "independent_insertion_sort_matches_multi_column_orders",
        "normalized_filters_own_exactly_one_request",
        "controlled_rejection_preserves_draft_and_retires_old_authority",
        "one_hundred_thousand_keys_outlive_the_window",
        "accessible_page_fallback_preserves_logical_positions",
        "redacted_diagnostics_do_not_advance_revisions",
        "list_commands_require_negotiated_actions",
        "adapters_project_the_same_selection_and_query",
        "list_reload_rejects_pending_work_and_late_acks",
    },
    "form_contract": {
        "cross_field_dependencies_are_checked_before_any_write",
        "partial_validation_freezes_the_declared_output_set",
        "semantic_order_and_navigation_use_independent_revisions",
        "discard_tracks_only_values_that_actually_changed",
        "accepting_the_same_station_keeps_the_error",
        "replacing_rules_retires_finished_local_checks",
        "required_and_clear_use_the_declared_empty_value",
        "warnings_are_lazy_and_confirmation_is_scoped",
        "selected_rule_change_preserves_unrelated_work",
        "controlled_changes_require_current_authority",
        "activation_sources_share_one_frozen_delivery",
        "reload_separates_form_validation_and_delivery",
        "randomized_local_field_matches_a_history_model",
    },
    "drag_preview": {
        "decoration_never_changes_target_or_edge_scroll",
        "palette_repaint_and_resize_have_separate_lifetimes",
        "conversion_preserves_space_scroll_and_revision",
        "grip_focus_tracks_input_and_falls_back_after_unmount",
        "insertion_mark_mirrors_only_the_leading_indent",
        "recovery_retires_drag_and_pending_paint",
        "theme_publication_changes_paint_without_changing_the_drop",
    },
    "geometry_contract": {
        "uneven_end_step_preserves_both_thumb_identities",
        "table_observation_does_not_expire_geometry",
        "final_short_step_uses_the_same_tie_rule",
        "navigation_retires_the_previous_drag",
        "column_proposals_keep_one_owner",
        "pinned_and_overflowing_columns_choose_the_correct_side",
        "all_small_column_pairs_match_feasible_widths",
        "pane_pairs_ignore_unrelated_keys_and_cancel_on_mode_change",
        "restoring_after_collapse_never_overflows",
        "marked_steps_and_crossings_preserve_the_active_thumb",
        "fractional_pointer_does_not_jump_on_grab",
        "edge_direction_and_velocity_have_strict_thresholds",
        "carousel_reports_actual_changes_once",
        "external_drop_only_delivers_to_the_current_window",
    },
    "manipulation_contract": {
        "remount_of_the_same_source_rejects_old_window_events",
        "returning_to_source_cancels_only_an_active_drag",
        "collision_uses_locked_axis_and_half_open_bounds",
        "continuous_operations_cannot_issue_reorder_tickets",
        "controlled_and_direct_orders_agree_with_remove_then_insert",
        "every_active_exit_absorbs_the_trailing_click",
        "exhaustion_still_allows_detach_and_ignores_stale_callbacks",
        "keyboard_navigation_saturates_before_indexing",
        "lost_release_finishes_at_last_valid_target",
        "missing_geometry_cannot_commit_the_last_hover",
        "only_fresh_geometry_retires_a_proposal",
        "only_one_contact_per_window_can_take_capture",
        "policy_is_captured_once_per_pointer",
        "publication_is_bound_to_the_original_order",
        "scroll_speed_is_bounded_and_symmetric",
        "scrolling_competes_only_before_capture",
        "stable_hit_testing_rejects_cycles_and_revokes_old_geometry",
        "terminal_history_never_reopens",
        "threshold_is_exclusive_in_both_directions",
    },
    "bricks_behavior": {"motion::tests::exhausted_motion_preserves_the_last_timeline"},
    "runtime_ledger": {"rewound_allocator_cannot_resurrect_a_mount", "switching_mount_allocators_preserves_the_root_quota"},
    "activation": {"rejected_input_preserves_the_last_request", "pointer_keyboard_and_assistive_share_one_delivery"},
    "window_cleanup": {
        "callbacks_queue_changes_for_the_next_turn",
        "delayed_initialization_cannot_leak_across_a_thousand_windows",
        "saturated_inputs_keep_their_original_text_and_close_lane",
        "late_animation_frames_cannot_reopen_a_closing_window",
        "every_cleanup_order_blocks_shutdown_until_the_last_ack",
        "full_queue_moves_once_and_continues_the_original_shutdown",
        "stopped_writer_never_forges_delivery_or_destruction",
    },
    "dialog": {"conflicting_decisions_never_block_forced_destruction",
               "force_keeps_exactly_one_accepted_intent_until_consumed"},
    "invariants": {"interrupted_split_stays_single_until_constraints_change"},
    "replay": {"reentrant_session_and_completion_history"},
    "submission": {"post_dispatch_late_result_does_not_touch_new_form", "completion_and_cleanup_have_separate_lifetimes"},
}


def verify(target, binaries, runner):
    """<summary>逐檔核對全部結果及隔離清單，最後重啟相同模組，確認可回報錯誤仍能正常結案。</summary>"""
    if not LIFECYCLE.keys() <= binaries.keys():
        raise ValueError("生命週期測試檔缺漏")
    required_list = {
        "background_publication_retires_an_older_query",
        "cursor_progress_is_bound_to_the_accepted_chain",
        "detached_items_do_not_pay_for_a_new_selection",
        "exact_ranges_use_the_actual_page_length",
        "failed_empty_cancelled_and_closed_are_distinct",
        "matching_identifiers_are_not_authority",
        "optional_and_controlled_rows_wait_for_the_owner",
        "ranges_use_one_publication_and_current_anchors",
        "removal_cannot_reanimate_navigation_or_selection",
        "replacement_and_reconciliation_never_revive_old_tickets",
        "republication_retires_input_without_reordering",
        "same_page_rules_drive_the_header_and_targets",
        "scope_replay_matches_an_independent_bitset",
        "scoped_actions_check_their_own_basis",
        "scrolling_preserves_logical_keys_and_saturates_extremes",
        "semantic_noops_leave_revisions_and_tickets_unchanged",
        "three_queries_finish_in_every_order",
    }
    if not {"list_contract", "bricks_list_data"} <= binaries.keys():
        raise ValueError("列表回歸測試檔缺漏")
    total = 0
    for name, binary in sorted(binaries.items()):
        log = execute([*runner, binary, "--test-threads=1", "--nocapture", "--color=never"])
        result = re.findall(r"^test result: ok\. (\d+) passed; 0 failed; (\d+) ignored; 0 measured; 0 filtered out;", log, re.M)
        if len(result) != 1:
            raise ValueError(f"無法核對 {name} 的執行結果")
        passed, ignored = map(int, result[0])
        isolated = set(DEATHS) if target == WASI and name == "window_cleanup" else set()
        excluded = re.findall(r"^test (\S+) \.\.\. ignored", log, re.M)
        cases = re.findall(r"^test (\S+) \.\.\. ", log, re.M)
        if (ignored != len(isolated) or set(excluded) != isolated or len(cases) != passed + ignored or
                len(set(cases)) != len(cases)):
            raise ValueError(f"測試缺漏或意外略過 {name} {excluded}")
        if name in LIFECYCLE:
            missing = LIFECYCLE[name].difference(cases)
            if missing:
                raise ValueError(f"生命週期回歸測試缺漏 {name} {sorted(missing)}")
            print("生命週期", name, *sorted(LIFECYCLE[name]))
        if name == "list_contract":
            if not required_list.issubset(cases):
                raise ValueError(f"選取與查詢測試缺漏 {sorted(required_list.difference(cases))}")
            print("資料列表", *sorted(required_list))
        if name == "bricks_list_data" and "query::tests::exhausted_list_keeps_cancellation_and_close" not in cases:
            raise ValueError("列表滿載關閉測試缺漏")
        total += passed
        print(name, "通過", passed, "另行隔離", ignored)
        if name == "combobox_delivery" and not {"bounded_page_checks_identity_before_touching_scratch",
                "bounded_page_rejects_a_whole_bad_reply_and_retries_once"}.issubset(cases):
            raise ValueError("搜尋整頁交付測試缺漏")
        if name == "combobox_selection" and not {
                "empty_text_clear_reject_and_reset_are_distinct",
                "authoritative_removal_and_readd_require_new_selection",
                "translated_summary_and_same_choice_do_not_edit_value",
                "proposal_is_bound_to_the_field_and_formal_basis",
                "composing_and_rollback_retire_undelivered_reviews",
                "exhausted_worker_and_unmount_publish_nothing",
                "completion_and_exit_are_independent",
                "catalog_rejects_broken_indexes_and_untrusted_pages"}.issubset(cases):
            raise ValueError("受控選取、表單或搜尋工作測試缺漏")
        if name == "window_cleanup":
            if not RECOVERABLE.union(DEATHS).issubset(cases):
                raise ValueError("回呼故障案例缺漏")
            if not isolated and (log.count("panicked at") != len(DEATHS) or
                                 any(log.count(message) != list(DEATHS.values()).count(message)
                                     for message in set(DEATHS.values()))):
                raise ValueError("預期展開次數或來源錯誤")
            for case in sorted(isolated):
                # 每份故障都須單獨啟動，絕不把失敗回傳碼本身當作通過。
                probe = subprocess.run([*runner, binary, "--ignored", "--exact", case,
                                        "--nocapture", "--test-threads=1", "--color=never"],
                                       cwd=ROOT, text=True, stdout=subprocess.PIPE,
                                       stderr=subprocess.STDOUT, timeout=30)
                check_abort(case, probe)
                print("預期中止", case, DEATHS[case], probe.returncode)
            if isolated:
                for case in sorted(RECOVERABLE):
                    again = execute([*runner, binary, "--exact", case, "--test-threads=1", "--color=never"])
                    if "test result: ok. 1 passed; 0 failed; 0 ignored;" not in again:
                        raise ValueError(f"新實例複驗失敗 {case}")
                    print("新實例複驗", case, "通過")
        if name == "snapshot_pool":
            for line in log.splitlines():
                if "峰值=" in line or "容量 掛載=" in line:
                    print(line.split(" ... ")[-1])
        if name == "zero_gc_proof":
            counters(log)
    probes = len(DEATHS) if target == WASI else 0
    if total + probes < 356:
        raise ValueError("核心測試缺漏")
    print(target, "測試檔", len(binaries), "一般通過", total, "獨立預期中止", probes)


def main():
    """<summary>使用既有目標和執行器。原生版本直接執行，轉譯版本明示機器與轉譯狀態。</summary>"""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target", choices=["native", INTEL, WASI])
    parser.add_argument("--wasmtime", default="wasmtime")
    args = parser.parse_args()
    version = execute(["rustc", "-vV"])
    host = re.search(r"^host: (\S+)", version, re.M)[1]
    target = host if args.target == "native" else args.target
    cfg = execute(["rustc", "--print", "cfg", "--target", target])
    panic = re.search(r'^panic="(\w+)"', cfg, re.M)[1]
    if panic != ("abort" if target == WASI else "unwind"):
        raise ValueError(f"請先核對此目標的恐慌策略 {panic}")
    print(version.splitlines()[0], platform.system(), platform.release(), host, "目標", target, panic)
    runner = []
    if target == WASI:
        print(execute([args.wasmtime, "--version"]).strip())
        runner = [args.wasmtime, "run"]
    elif target == INTEL and platform.machine() == "arm64":
        runner = ["/usr/bin/arch", "-x86_64"]
        if execute([*runner, "/usr/sbin/sysctl", "-in", "sysctl.proc_translated"]).strip() != "1":
            raise RuntimeError("未能核對轉譯環境")
        print("Rosetta 轉譯執行，非 Intel 實機")
    with tempfile.TemporaryDirectory(prefix="bricks-replay-") as temp:
        verify(target, build(target, Path(temp).resolve()), runner)


if __name__ == "__main__":
    main()
