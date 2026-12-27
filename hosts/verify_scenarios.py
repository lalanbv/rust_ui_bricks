"""<summary>在核心測試中按架構案例重播，或離線核對相同來源的具名執行紀錄。</summary>"""
from argparse import ArgumentParser
from hashlib import sha256
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
EVIDENCE = ROOT / "hosts/evidence"
REPORT = EVIDENCE / "core-scenarios.txt"
TRACE = EVIDENCE / "presentations.csv"
FOUR_MODES = "four_presentations_preserve_one_frozen_write"
TWO_VIEWS = "two_views_and_deferred_close_never_mix_rounds"
ACTIVATION = "one_input_one_intent_and_one_terminal"

# 每項只連至有對應斷言的測試。相同測試涉及兩項案例時，整批重播只執行一次。
CASES = {
    "ARCH-01": {"presentation": [FOUR_MODES]},
    "ARCH-02": {"presentation": [TWO_VIEWS, "bindings_notify_once_then_detach"]},
    "ARCH-03": {"presentation": ["passive_view_does_not_replay_focus"]},
    "ARCH-04": {"presentation": ["bindings_notify_once_then_detach"]},
    "ARCH-05": {"presentation": ["records_out_of_order_responses_keep_current_selection"],
                "list_contract": ["three_queries_finish_in_every_order"]},
    "ARCH-06": {"presentation": [TWO_VIEWS]},
    "ARCH-07": {"window_cleanup": ["construction_failure_leaves_no_new_window"]},
    "ARCH-08": {"activation": ["tickets_belong_to_runtime_window_and_mount"]},
    "ARCH-09": {"activation": ["pointer_keyboard_and_assistive_share_one_delivery", ACTIVATION]},
    "ARCH-10": {"activation": ["cancelled_press_or_full_queue_never_leaves_a_busy_slot"]},
    "ARCH-11": {"activation": [ACTIVATION]},
    "ARCH-12": {"activation": [ACTIVATION, "rejected_input_preserves_the_last_request"]},
    "ARCH-13": {"fixed_text": ["only_latest_proposal_can_settle", "independent_text_owners_cannot_settle_matching_stamps"]},
    "ARCH-14": {"fixed_text": ["unchanged_reset_revokes_without_user_intent"]},
    "ARCH-15": {"fixed_text": ["local_duplicates_and_stale_mounts_are_inert"]},
    "ARCH-16": {"fixed_text": ["reversed_validation_replies_are_stale"],
                "submission": ["independent_windows_cannot_consume_each_others_validation"]},
    "ARCH-17": {"submission": ["warning_review_keeps_navigation_separate", "cancelled_review_never_revives_on_repeated_identifiers"]},
    "ARCH-18": {"submission": ["pre_dispatch_changes_invalidate_candidate", "transient_edits_retire_undelivered_reviews"]},
    "ARCH-19": {"submission": ["post_dispatch_late_result_does_not_touch_new_form", "independent_windows_cannot_settle_each_others_save"]},
    "ARCH-20": {"submission": ["completion_and_cleanup_have_separate_lifetimes"]},
    "ARCH-21": {"runtime_ledger": ["every_id_rejects_sentinel_and_wraparound", "failed_reuse_preserves_old_window_until_shutdown"],
                "activation": ["rejected_input_preserves_the_last_request"]},
    "ARCH-22": {"snapshot_pool": ["full_snapshot_pool_preserves_values_and_reclaims_each_lease", "production_capacity_edges_and_shutdown"],
                "runtime_ledger": ["diagnostic_boundaries_and_shutdown"],
                "fixed_text": ["oversized_utf8_and_full_queue_can_recover"]},
    "ARCH-23": {"theme_format_and_fuzz": ["adversarial_fuzz_binary_snapshot_and_strict_json_never_panic_th10_th20"],
                "invariants": ["strict_bricks_json_rejects_malformed_and_accepts_valid", "id_quota_never_wraps_and_theme_publisher_is_atomic"],
                "submission": ["submission_diagnostics_omit_values"],
                "snapshot_pool": ["failed_freeze_never_consumes_a_slot_or_discloses_text"]},
    "ARCH-24": {"replay": ["reentrant_session_and_completion_history", "reduce_missing_accounting_to_two_commands"]},
}


def plan(keys):
    """<summary>每個測試由測試檔和全名共同識別。不可用一個檔案的同名測試抵銷另一個缺口。</summary>"""
    targets = {}
    for key in keys:
        for target, names in CASES[key].items():
            targets.setdefault(target, set()).update(names)
    return targets


def fingerprint():
    """<summary>綁定核心、測試、相依、原始案例和核對程式，允許解壓後更換路徑與換行符號。</summary>"""
    files = {ROOT / "Cargo.toml", ROOT / "Cargo.lock", Path(__file__).resolve(),
             ROOT / "research/native-architecture/驗收案例.tsv", TRACE}
    for pattern in ("*/Cargo.toml", "*/build.rs", "*/src/**/*.rs", "*/tests/**/*.rs"):
        files.update((ROOT / "crates").glob(pattern))
    digest = sha256()
    for path in sorted(files, key=lambda p: p.relative_to(ROOT).as_posix()):
        if path.resolve() != path:
            raise ValueError(f"核心證據來源不可為連結 {path}")
        digest.update(path.relative_to(ROOT).as_posix().encode("utf-8") + b"\0")
        digest.update(sha256(path.read_text(encoding="utf-8").encode("utf-8")).digest())
    return digest.hexdigest()


def trace_rows():
    """<summary>按模式、步驟和欄位核實預期資料。四模式每欄一致時，畫面才可合併成八步。</summary>"""
    header, *trace = TRACE.read_text(encoding="utf-8").splitlines()
    if header != "mode,step,name,revision,baseline,can_save,busy,proposals,delivered" or len(trace) != 32:
        raise ValueError("呈現軌跡缺列或欄位不符")
    steps = [line.partition(",")[2] for line in trace[:8]]
    if (trace != [f"{mode},{step}" for mode in ("MVC", "MVP", "MVVM", "MVU") for step in steps]
            or any(not re.fullmatch(rf"{n},[^,]+,\d+,[^,]+,(true|false),(true|false),\d+,\d+", step)
                   for n, step in enumerate(steps))):
        raise ValueError("四模式呈現軌跡不一致")
    return trace


def check_result(target, names, output):
    """<summary>只接受精確名稱的成功結果與同一執行檔的成功總結。逐列比對四模式的實際輸出。</summary>"""
    lines = output.strip().splitlines()
    count = len(names)
    summary = (rf"test result: ok\. {count} passed; 0 failed; 0 ignored; 0 measured; "
               r"\d+ filtered out; finished in [0-9.]+s")
    if (not lines or lines[0] != f"running {count} test{'s' if count != 1 else ''}"
            or not re.fullmatch(summary, lines[-1])
            or sorted(line for line in lines[:-1] if line.startswith("test ")) !=
            sorted(f"test {name} ... ok" for name in names)):
        raise ValueError(f"具名測試或總結不符 {target}\n{output[-1000:]}")
    if target == "presentation" and FOUR_MODES in names:
        marker = f"---- {FOUR_MODES} stdout ----"
        if lines.count(marker) != 1:
            raise ValueError("缺少四模式輸出")
        start = lines.index(marker) + 1
        if lines[start:start+33] != [*trace_rows(), ""]:
            raise ValueError("四模式的步驟或交付軌跡不符")
    return [f"{target} {line}" for line in lines[:-1] if line.startswith("test ")]


def run(keys):
    """<summary>只操作純核心，鎖檔離線、單一編譯工作、單一測試執行緒，逐一等待退出。</summary>"""
    before = fingerprint()
    compiler = subprocess.check_output(["rustc", "-vV"], cwd=ROOT, text=True).splitlines()
    rows = [compiler[0], next(line for line in compiler if line.startswith("host: ")), f"來源 {before}"]
    for target, names in plan(keys).items():
        args = ["cargo", "test", "-q", "-p", "bricks-testkit", "--offline", "--locked", "--jobs", "1",
                "--test", target, "--", "--test-threads=1", "--format", "pretty", "--color", "never",
                "--show-output", "--exact", *sorted(names)]
        result = subprocess.run(args, cwd=ROOT, stdout=subprocess.PIPE, text=True, timeout=600)
        if result.returncode:
            raise RuntimeError(f"重播失敗 {target}\n{result.stdout[-4000:]}")
        rows.extend(check_result(target, names, result.stdout))
    if before != fingerprint():
        raise ValueError("重播期間來源變更")
    return "\n".join(rows) + "\n"


def verify(text=None):
    """<summary>只核對已執行的核心子集，不將結果升級為裝置或完整案例驗收。</summary>"""
    rows = (REPORT.read_text(encoding="utf-8") if text is None else text).splitlines()
    if (len(rows) < 4 or not re.fullmatch(r"rustc \d+\.\d+\.\d+[\w. -]* \(.+\)", rows[0])
            or not re.fullmatch(r"host: [\w.-]+", rows[1]) or rows[2] != f"來源 {fingerprint()}"):
        raise ValueError("核心案例來源或執行環境不符，請重新執行完整重播")
    expected = {f"{target} test {name} ... ok" for target, names in plan(CASES).items() for name in names}
    if (list(CASES) != [f"ARCH-{n:02}" for n in range(1, 25)] or len(rows[3:]) != len(expected)
            or set(rows[3:]) != expected or any(not groups or any(not names or len(names) != len(set(names))
               for names in groups.values()) for groups in CASES.values())):
        raise ValueError("核心案例測試缺漏、重複或結果不符")
    trace_rows()
    return {key: "\n".join(f"{target}.rs · {name}" for target, tests in groups.items() for name in tests)
            for key, groups in CASES.items()}


def main():
    """<summary>單案只讀。整批重播也只有明確指定寫入時才會替換上次成功紀錄。</summary>"""
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("case", nargs="?", choices=CASES, help="指定一項核心案例")
    parser.add_argument("--record", action="store_true", help="全部重播成功後更新整份紀錄")
    args = parser.parse_args()
    if args.case and args.record:
        parser.error("單項重播不能覆蓋整批報告")
    text = run([args.case] if args.case else CASES)
    if not args.case:
        verify(text)
        if args.record:
            with TemporaryDirectory(dir=REPORT.parent) as directory:
                staged = Path(directory) / REPORT.name
                staged.write_text(text, encoding="utf-8")
                staged.replace(REPORT)
    print(text, end="")


if __name__ == "__main__":
    main()
