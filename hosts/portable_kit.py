"""<summary>建立可搬移的元件開發包。以獨立專案編譯指南中的原始碼並驗證解壓後的相依。</summary>"""
from hashlib import sha256
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED

from kit import rust_files
from portable_map import render

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "target/portable-kit"
NAME = "rust-ui-bricks-0.2.0-portable.zip"
DIRECTORY = "rust_ui_bricks"


def read(name):
    """<summary>只讀取明列的工程檔案，來源或上層路徑不可為符號連結。</summary>"""
    path = ROOT / name
    if path.resolve() != path or not path.is_file():
        raise ValueError(f"來源檔案無效 {name}")
    return path.read_bytes()


def workspace(name, members, extra=""):
    """<summary>保留套件版本與編譯規則。只移除打包範圍以外的工作區成員。</summary>"""
    settings = read(name).decode().split("[workspace.package]", 1)[1]
    settings=settings.split("# 軟體畫布逐像素合成",1)[0]
    # 只有樣式、權杖和完整介面的轉接器仍由精簡宿主工作區繼承。
    omitted = ("bricks-workbench =", "bricks-behavior =", "bricks-components =", "bricks-list-data =")
    settings = "".join(line for line in settings.splitlines(keepends=True) if not line.startswith(omitted))
    return (f'[workspace]\nresolver = "3"\nmembers = [{members}]\n' + extra +
            '\n[workspace.package]' + settings).encode()


def sources():
    """<summary>宿主保留原生元件及完整相容介面，移除只供桌面示範和測試的相依。</summary>"""
    yield "README.md", ("# Rust UI Bricks（鏽磚） · 按需開發包\n\n先讀[按需引用指南](hosts/按需引用.md)和[設計說明](hosts/元件設計與驗收.md)，再開啟[離線接入地圖](元件接入地圖.html)。"
                        "只需核心時保留根目錄的 Cargo.toml 和 crates 目錄即可。\n").encode()
    yield "元件接入地圖.html", render()
    yield "Cargo.toml", workspace("Cargo.toml", '"crates/*"', 'exclude = ["hosts"]\n')
    yield "hosts/Cargo.toml", workspace("hosts/Cargo.toml", '"bricks-egui", "bricks-iced"')
    for name in ("tokens", "resolve", "components", "list-data", "behavior", "adapters"):
        prefix = f"crates/bricks-{name}/"
        yield prefix + "Cargo.toml", read(prefix + "Cargo.toml")
        yield from rust_files(ROOT / prefix, "src", prefix)
    for host in ("egui", "iced"):
        prefix = f"hosts/bricks-{host}/"
        manifest = read(prefix + "Cargo.toml").decode()
        # 只攜帶套件、功能、正式相依和檢查規則。來源相對位置不變。
        package = manifest.split("[[", 1)[0].split("# 兩個應用", 1)[0].rstrip()
        library = manifest.split("[lints]", 1)[1].split("[dev-dependencies]", 1)[0]
        yield prefix + "Cargo.toml", (package + "\n\n[lints]" + library).encode()
        yield from rust_files(ROOT / prefix, "src", prefix)
    for name in ("按需引用.md", "元件設計與驗收.md", "元件契約.tsv", "verify_features.py", "evidence/component-coverage.tsv", "evidence/bricks-pairs.tsv",
                 "consumers/portable/Cargo.toml", "consumers/portable/Cargo.lock"):
        yield "hosts/" + name, read("hosts/" + name)
    prefix = "hosts/consumers/portable/"
    yield from rust_files(ROOT / prefix, "src", prefix)


def cargo(directory, action, *args, clean=False):
    """<summary>桌面相依可共用既有編譯快取。純核心接入另用空白快取，實測無第三方下載。</summary>"""
    env = dict(os.environ, CARGO_BUILD_JOBS="1", CARGO_NET_OFFLINE="true")
    if clean:
        env.update(CARGO_HOME=str(directory / "empty-home"), CARGO_TARGET_DIR=str(directory / "target"))
    subprocess.run(["cargo", action, "-q", "--offline", *args], cwd=directory, env=env, check=True)


def write_archive(path):
    """<summary>以固定順序、時間及權限封裝。壓縮包內不包含工程絕對路徑或開發機快取。</summary>"""
    with ZipFile(path, "w") as archive:
        for name, content in sources():
            entry = ZipInfo(f"{DIRECTORY}/{name}")
            entry.create_system = 3
            entry.external_attr = 0o100644 << 16
            archive.writestr(entry, content, compress_type=ZIP_DEFLATED, compresslevel=9)


def verify(archive, destination):
    """<summary>從解壓副本抽出原文範例，各自只給一筆相依，再跑兩個實際宿主的輸入迴圈。</summary>"""
    with ZipFile(archive) as package:
        files = package.namelist()
        if len(files) != len(set(files)) or package.testzip() is not None:
            raise ValueError("可攜開發包有重複或損壞檔案")
        package.extractall(destination)
    root = destination / DIRECTORY
    # 工作區合併功能時，完整執行期可能遮住單一規格的編譯錯誤。以空白套件快取逐項檢查解壓出的來源。
    subprocess.run([sys.executable, "-B", "hosts/verify_features.py"], cwd=root, check=True,
                   env=dict(os.environ, CARGO_HOME=str(destination / "probe-home"),
                            CARGO_BUILD_JOBS="1", CARGO_NET_OFFLINE="true"))
    guide = (root / "hosts/按需引用.md").read_text()
    fence = chr(96) * 3
    manifests = guide.split(fence + "toml\n")[1:]
    snippets = guide.split(fence + "rust\n")[1:]
    if len(manifests) != 3 or len(snippets) != 3:
        raise ValueError("指南需要三組完整範例")
    for mode, manifest, code in zip(("core", "egui", "iced"), manifests, snippets):
        project = destination / mode
        (project / "src").mkdir(parents=True)
        header = f'[package]\nname = "sample-{mode}"\nversion = "0.0.0"\nedition = "2024"\n[profile.dev]\ndebug = 0\n'
        (project / "Cargo.toml").write_text(header + manifest.split(fence)[0])
        binary = mode == "core"
        (project / "src" / ("main.rs" if binary else "lib.rs")).write_text(code.split(fence)[0])
        cargo(project, "run" if binary else "check", clean=binary)
        if binary:
            design = (root / "hosts/元件設計與驗收.md").read_text()
            example = design.split(fence + "rust\n", 1)[1].split(fence, 1)[0]
            (project / "src/main.rs").write_text(example)
            cargo(project, "run", "--locked", clean=True)
            print("受控值回填及舊訊息拒收範例通過", flush=True)
        print(f"指南範例通過 {mode}", flush=True)
    # 編輯器與搜尋框各自獨立，避免沿用先前開關範例的功能聯集。
    editors = guide.split("~~~rust\n")[1:]
    dependencies = guide.split("~~~toml\n")[1:]
    examples = [("editors", "多行與密碼欄位"), ("search", "可搜尋單選框"), ("otp", "分格驗證碼"), ("dates", "區間月曆"), ("adjust", "分段與人數"), ("scale", "雙端滑桿與評分")]
    cases = [(name, title, mode) for name, title in examples for mode in ("egui", "iced")]
    if len(editors) != len(cases) or len(dependencies) != len(cases):
        raise ValueError("缺少兩個宿主的編輯器、搜尋、驗證碼、月曆、分段與人數或區間與評分範例")
    for (name, title, mode), manifest, code in zip(cases, dependencies, editors):
        project = destination / (name + "-" + mode)
        (project / "src").mkdir(parents=True)
        header = f'[package]\nname="{name}-{mode}"\nversion="0.0.0"\nedition="2024"\n[profile.dev]\ndebug=0\n'
        config = manifest.split("~~~")[0]
        expected = {"search": '["combobox"]', "editors": '["textarea", "password"]',
                    "otp": '["otp_input"]', "dates": '["date_range_picker"]',
                    "adjust": '["segmented_control", "number_stepper"]',
                    "scale": '["range_slider", "rate"]'}[name]
        if f"bricks-{mode} =" not in config or f"features = {expected}" not in config:
            raise ValueError(f"指南啟用額外功能或錯誤框架 {name}-{mode}")
        (project / "Cargo.toml").write_text(header + config)
        (project / "src/lib.rs").write_text(code.split("~~~")[0])
        cargo(project, "check")
        print(f"{title}獨立專案通過 {mode}", flush=True)
    cargo(root, "check", "--workspace", "--lib", clean=True)
    cargo(root / "hosts", "check", "--workspace", "--lib")
    for mode in ("core", "egui", "iced", "core,forms", "egui,forms", "iced,forms"):
        cargo(root / "hosts/consumers/portable", "run", "--locked", "--no-default-features", "--features", mode)
    print(f"解壓後驗證通過，共 {len(files)} 個檔案", flush=True)


def main():
    """<summary>只在解壓實測和重建一致後替換本類開發包，其他既有交付物維持原狀。</summary>"""
    OUTPUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=OUTPUT) as stage, tempfile.TemporaryDirectory() as tmp:
        candidate = Path(stage) / NAME
        repeat = Path(stage) / "repeat.zip"
        write_archive(candidate)
        verify(candidate, Path(tmp).resolve())
        write_archive(repeat)
        if candidate.read_bytes() != repeat.read_bytes():
            raise ValueError("來源在打包期間有變動")
        digest = sha256(candidate.read_bytes()).hexdigest()
        candidate.replace(OUTPUT / NAME)
        (OUTPUT / "SHA256SUMS").write_text(f"{digest}  {NAME}\n")
        print(OUTPUT / NAME, digest)


if __name__ == "__main__":
    main()
