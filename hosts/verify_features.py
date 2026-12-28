"""<summary>在獨立工作區逐一編譯元件，防止其他測試相依替它們開啟全功能。</summary>"""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CRATES = ROOT / "crates"
COVERAGE = ROOT / "hosts/evidence/component-coverage.tsv"


def probe(keys, enabled, registry):
    """<summary>以同名占位型別偵測外洩。若未啟用的規格也被公開，兩個萬用匯入會產生歧義並拒絕編譯。</summary>"""
    hidden, visible = [], []
    if registry:
        visible.append("const _: usize = core::mem::size_of::<ComponentDescriptor>();")
    else:
        hidden.append("ComponentDescriptor")
    for key in keys:
        spec = "".join(part.title() for part in key.split("_")) + "Spec"
        if key in enabled:
            lifetime = "" if key in {"pagination", "skeleton", "scroll_area", "sonner_stack", "split_pane"} else "<'static>"
            visible.append(f"const _: &str = <{spec}{lifetime} as Component>::ID;")
        else:
            hidden.append(spec)
    source = ["#![no_std]", "#![allow(unused_imports)]", "use bricks_components::*;"]
    if hidden:
        source.append("pub mod hidden {")
        source.extend(f"pub struct {name};" for name in hidden)
        source.extend(["}", "use hidden::*;"])
        source.extend(f"const _: usize = core::mem::size_of::<{name}>();" for name in hidden)
    return "\n".join(source + visible)


def engines(enabled):
    """<summary>以元件需要的最小行為集合驗證功能聯集，防止無關模組隨共用套件一起開啟。</summary>"""
    expected = set()
    groups = {
        "orientation": "button_group divider tabs",
        "slider": "slider range_slider split_pane",
        "otp": "otp_input", "dropzone": "upload dropzone", "menu": "menu context_menu",
        "command": "command_palette", "tree": "tree cascader", "number_flow": "currency_swap number_flow",
        "overlay": "dialog drawer tooltip floating_arrow sortable_list", "sonner": "sonner_stack",
        "manipulation": "split_pane", "sortable": "sortable_list", "seatmap": "seat_map",
        "calendar": "date_picker date_range_picker", "layout": "zone_container block_widget",
    }
    for engine, components in groups.items():
        if enabled.intersection(components.split()):
            expected.add(engine)
    return expected | enabled.intersection({
        "segmented_control", "combobox", "range_slider", "rate", "tag_input", "tabs", "pagination",
        "stepper", "accordion", "toast", "carousel", "transfer", "pull_refresh", "swipe_cell",
        "infinite_scroll", "time_picker",
    })


def check(project, keys, enabled, registry=False, target=None):
    """<summary>核對編譯器實際載入的套件和功能，包含首次建置與快取命中。</summary>"""
    selected = sorted(enabled) + (["registry"] if registry else [])
    (project / "src/lib.rs").write_text(probe(keys, enabled, registry))
    dep = json.dumps(str(CRATES / "bricks-components"))
    (project / "Cargo.toml").write_text(f'''[workspace]
[package]
name = "feature-probe"
version = "0.0.0"
edition = "2024"
[dependencies]
bricks-components = {{ path = {dep}, default-features = false, features = {json.dumps(selected)} }}
''')
    proc = subprocess.run(
        ["cargo", "check", "--offline", "-q", "-j", "1", "--message-format=json",
         *(["--target", target] if target else [])],
        cwd=project, text=True, stdout=subprocess.PIPE,
        env=dict(os.environ, CARGO_TARGET_DIR=str(ROOT / "target/feature-probes"),
                 CARGO_INCREMENTAL="0", RUSTFLAGS=os.environ.get("RUSTFLAGS", "") + " -Dwarnings"),
    )
    artifacts = {}
    for line in proc.stdout.splitlines():
        item = json.loads(line)
        if item["reason"] == "compiler-message":
            print(item["message"]["rendered"])
        if item["reason"] == "compiler-artifact":
            artifacts[item["target"]["name"]] = set(item["features"])
    if proc.returncode:
        raise RuntimeError(f"單獨編譯失敗 {selected}")
    allowed = {"feature_probe", "bricks_components", "bricks_tokens", "bricks_resolve"}
    if enabled & {"data_list", "data_table"}:
        allowed.add("bricks_list_data")
        if artifacts.get("bricks_list_data") != ({"table"} if "data_table" in enabled else set()):
            raise ValueError(f"非預期列表功能 {artifacts}")
    expected = engines(enabled)
    if expected:
        allowed.add("bricks_behavior")
        selected.append("bricks-behavior")
    if set(artifacts) != allowed or artifacts["bricks_components"] != set(selected):
        raise ValueError(f"非預期相依或功能 {selected} {artifacts}")
    if any(features & {"default", "full"} for features in artifacts.values()):
        raise ValueError(f"誤用完整功能 {artifacts}")
    if artifacts.get("bricks_behavior", set()) != expected:
        raise ValueError(f"行為功能不符 {selected} 預期 {expected} 實際 {artifacts}")


def verify_consumers():
    """<summary>以三個獨立建置的實際相依樹核對功能，鎖檔可含未啟用的選項。</summary>"""
    for selection in ("core", "egui", "iced", "core,forms", "egui,forms", "iced,forms"):
        mode = selection.split(",")[0]
        tree = subprocess.check_output(
            ["cargo", "tree", "--locked", "--manifest-path", str(ROOT / "hosts/consumers/portable/Cargo.toml"),
             "--no-default-features", "--features", selection, "-e", "normal,build", "--prefix", "none",
             "--format", "{p}|{f}"], text=True)
        actual = {}
        for line in tree.splitlines():
            package, features = line.removesuffix(" (*)").split("|", 1)
            name = package.split()[0]
            if mode == "core" or name.startswith("bricks-") or name in {"rust-ui-bricks", "eframe", "egui", "iced"}:
                actual[name] = set(filter(None, features.split(",")))
        wanted = {"bricks-portable-consumer": {mode}, "bricks-components": {"button", "switch", "badge"},
                  "bricks-tokens": set(), "bricks-resolve": set()}
        if selection.endswith(",forms"):
            wanted["bricks-portable-consumer"].add("forms")
            wanted["bricks-components"].update({"range_slider", "rate", "number_stepper", "segmented_control", "date_picker", "date_range_picker", "otp_input", "combobox", "textarea", "password", "text_field", "checkbox", "radio_group", "select", "slider"})
            wanted["bricks-behavior"] = {"slider", "combobox", "otp", "calendar", "segmented_control", "range_slider", "rate"}
        if mode != "core":
            wanted["bricks-" + mode] = wanted["bricks-components"].copy()
            if not actual.pop(mode, None):
                raise ValueError(f"缺少預期框架 {mode}")
        if selection.endswith(",forms"):
            wanted["bricks-components"].add("bricks-behavior")
        if actual != wanted:
            raise ValueError(f"消費端功能不符 {mode} {actual}")
        print(f"{selection} 相依隔離通過")


def feature_keys(coverage, features):
    """<summary>比對覆蓋表、可單選功能與完整功能清單，避免漏列整個元件時縮減驗收範圍。</summary>"""
    ids = {row.split("\t", 1)[0] for row in coverage.splitlines()[1:]}
    if not ids or any(not re.fullmatch(r"bricks\.[a-z][a-z0-9_]*", name) for name in ids):
        raise ValueError("元件識別缺漏或格式無效")
    keys = {name.removeprefix("bricks.") for name in ids}
    # Cargo 會另外列出預設、完整、註冊表與可選相依開關。跨套件功能以斜線分隔。
    selectable = set(features) - {"default", "full", "registry", "bricks-behavior"}
    bundled = {key for key in features["full"] if "/" not in key and key != "registry"}
    if keys != selectable or keys != bundled:
        raise ValueError(f"規格清單不一致，單項差異 {sorted(keys ^ selectable)}，完整功能差異 {sorted(keys ^ bundled)}")
    return sorted(keys)


def main():
    """<summary>用宿主覆蓋表的穩定識別當外部清單，同時驗證空集合、註冊表和功能聯集。</summary>"""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--consumers", action="store_true", help="另核對三個消費端的實際相依")
    parser.add_argument("--target", action="append", default=[], help="額外編譯指定平台的全部可攜元件")
    args = parser.parse_args()
    # 讓編譯工具解析實際交付的清單。只需本機套件，不解析第三方相依。
    metadata = subprocess.check_output(
        ["cargo", "metadata", "--offline", "--no-deps", "--format-version", "1"],
        cwd=CRATES / "bricks-components",
    )
    package, = (item for item in json.loads(metadata)["packages"] if item["name"] == "bricks-components")
    keys = feature_keys(COVERAGE.read_text(), package["features"])
    with tempfile.TemporaryDirectory(prefix="bricks-features-") as tmp:
        project = Path(tmp)
        (project / "src").mkdir()
        check(project, keys, set())
        check(project, keys, set(), registry=True)
        for key in keys:
            check(project, keys, {key})
        check(project, keys, {"switch", "button", "badge", "checkbox", "number_stepper"})
        check(project, keys, set(keys))
        for target in args.target:
            check(project, keys, set(keys), registry=True, target=target)
            print(f"{target} 可攜元件編譯通過")
    if args.consumers:
        verify_consumers()
    print(f"獨立消費者驗證通過，{len(keys)} 個單項及 4 組邊界組合")


if __name__ == "__main__":
    main()
