"""<summary>讀取瀏覽器實際產生的相依片段。逐項在解壓包旁建立外部應用，檢查入口、正式相依與功能聯集。</summary>"""
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "target/portable-kit"


def check(directory, key, code, env):
    """<summary>使用畫面上的原始片段建置；檢查對應規格，有原生控制項時還要能直接匯入函式。</summary>"""
    package, feature = key.split("/")
    if package not in ("bricks-components", "bricks-egui", "bricks-iced") or not re.fullmatch("[a-z0-9_]+", feature):
        raise ValueError(key)
    folder = "crates" if package == "bricks-components" else "hosts"
    expected = (f'[dependencies]\n{package} = {{ path = "../rust_ui_bricks/{folder}/{package}", '
                f'default-features = false, features = ["{feature}"] }}')
    if code != expected:
        raise ValueError(f"相依宣告不符 {key}")
    name = package.replace("-", "_")
    widget = "".join(part.title() for part in feature.split("_")) + "Spec"
    source = f"pub use {name}::{widget};"
    if folder == "hosts":
        source = f"pub use {name}::{{components::{widget}, {feature}}};"
    (directory / "src/lib.rs").write_text(source)
    (directory / "Cargo.toml").write_text('[workspace]\n[package]\nname="consumer"\nversion="0.0.0"\nedition="2024"\n'
                                          '[profile.dev]\ndebug=0\n' + code + "\n")
    result = subprocess.check_output(["cargo", "check", "--offline", "-q", "-j1", "--message-format=json"],
                                     cwd=directory, env=env, text=True)
    local = {}
    for row in result.splitlines():
        data = json.loads(row)
        if data["reason"] == "compiler-artifact":
            module = data["target"]["name"]
            if module.startswith("bricks_"):
                local[module] = set(data["features"])
    selected = local["bricks_components"] - {"bricks-behavior"}
    if selected != {feature} or (folder == "hosts" and local[name] != {feature}):
        raise ValueError(f"啟用了預期外的元件 {key} {local}")
    if any(flags & {"default", "full"} for flags in local.values()):
        raise ValueError(f"引入完整套件 {key} {local}")


def main():
    """<summary>將重複的核心宣告合併，保留兩個宿主各自十八個可引用的原生入口。</summary>"""
    configs = json.loads((OUT / "map-configs.json").read_text())
    if len(configs) != 125:
        raise ValueError("範例數量不符")
    env = dict(os.environ, CARGO_TARGET_DIR=str(ROOT / "target/native"), CARGO_BUILD_JOBS="1")
    if (ROOT / "target/native-cache/registry").is_dir():
        env.setdefault("CARGO_HOME", str(ROOT / "target/native-cache"))
    with tempfile.TemporaryDirectory(prefix="bricks-guide-") as tmp:
        folder = Path(tmp).resolve()
        with ZipFile(OUT / "rust-ui-bricks-0.2.0-portable.zip") as archive:
            archive.extractall(folder)
        project = folder / "sample"
        (project / "src").mkdir(parents=True)
        for key, code in sorted(configs.items()):
            check(project, key, code, env)
    print(f"外部消費端編譯通過，{len(configs)} 份相依片段，逐項核對原生函式、元件規格與啟用功能")


if __name__ == "__main__":
    main()
