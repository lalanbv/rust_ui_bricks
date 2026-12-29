"""只封裝原生套件、公開範例和必要的本機依賴。解壓後根目錄就是可引用的套件。"""
from pathlib import Path
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED
import hashlib
import json
import os
import re
import subprocess
import tempfile

HOSTS = Path(__file__).resolve().parent
KIT = HOSTS / "rust-ui-bricks"
APP = HOSTS / "consumers/dashboard"
OUTPUT = HOSTS.parent / "target/rust-ui-bricks"
NAME = "rust-ui-bricks-0.2.0-kit"
STARTER = NAME.removesuffix("-kit") + "-starter"
LOGOS = ("mark", "mark-dark", "mark-app", "mark-mono", "logo-light", "logo-dark", "logo-cast-light", "logo-cast-dark")


def sources():
    """<summary>沿用圖形工作區版本、依賴和編譯設定，將所有本機路徑收在同一目錄內。</summary>"""
    package = (KIT / "Cargo.toml").read_text().replace('"../bricks-egui"', '"bricks-egui"')
    for name in ("bricks-svg", "bricks-svg-core"):
        package = package.replace(f'"../{name}"', f'"{name}"')
        yield f"{name}/Cargo.toml", (HOSTS / name / "Cargo.toml").read_bytes()
        yield from rust_files(HOSTS / name, "src", name + "/")
    settings = (HOSTS / "Cargo.toml").read_text().split("[workspace.package]", 1)[1]
    settings = settings.replace("../crates/", "crates/").split("# iced 在開發組態", 1)[0]
    # 精簡開發包只提供原生桌面和公開畫布。其他宿主轉接與驗收驅動程式放在完整源碼包。
    package = re.sub(r"(?ms)^# 跨宿主診斷起點.*?^# 跨宿主診斷終點\n", "", package)
    workspace = """
[workspace]
resolver = "3"
members = ["bricks-svg-core", "bricks-svg", "bricks-egui", "workbench", "crates/*"]
default-members = ["."]
exclude = ["dashboard"]

[workspace.package]"""
    yield "Cargo.toml", (package + workspace + settings).encode()
    guide = (KIT / "README.md").read_text().replace("../consumers/dashboard/", "dashboard/")
    yield "README.md", guide.encode()
    yield "evidence/bricks-pairs.tsv", (HOSTS / "evidence/bricks-pairs.tsv").read_bytes()
    yield "examples/orbit.svg", (KIT / "examples/orbit.svg").read_bytes()
    for name in LOGOS:
        svg = f"assets/logo/{name}.svg"
        yield svg, (HOSTS.parent / svg).read_bytes()
    for mark in ("mark", "mark-dark", "mark-app"):
        path = f"assets/logo/native/{mark}.png"
        yield path, (HOSTS.parent / path).read_bytes()
    for directory in ("src", "tests", "examples"):
        for name, source in rust_files(KIT, directory):
            if name.startswith(("examples/pair_", "src/acceptance/")) or name in {
                    "src/acceptance.rs", "src/zed.rs", "src/gtk.rs", "src/ice.rs",
                    "examples/inspect.rs", "examples/replay.rs"}:
                continue
            if name == "src/lib.rs":
                source = re.sub(r"(?ms)^// 跨宿主診斷起點.*?^// 跨宿主診斷終點.*?\n".encode(), b"", source)
            if name == "src/brand.rs":
                source = source.replace(b"../../../assets/logo/native/", b"../assets/logo/native/")
                source = source.replace(b"../../assets/logo/", b"assets/logo/")
            if name == "src/catalog.rs":
                source = source.replace(b"../../evidence/bricks-pairs.tsv", b"../evidence/bricks-pairs.tsv")
            yield name, source
    # 可選的設定頁只需工作台的無框架資料層，其他桌面宿主不進入開發包。
    yield "workbench/Cargo.toml", (HOSTS / "workbench/Cargo.toml").read_bytes()
    yield from rust_files(HOSTS / "workbench", "src", "workbench/")
    adapter = HOSTS / "bricks-egui"
    manifest = (adapter / "Cargo.toml").read_text().split("[dev-dependencies]", 1)[0]
    manifest = manifest.split("# 兩個應用", 1)[0] + "[lints]" + manifest.split("[lints]", 1)[1]
    manifest = manifest.replace('"../../crates/bricks-components"', '"../crates/bricks-components"')
    yield "bricks-egui/Cargo.toml", manifest.encode()
    yield from rust_files(adapter, "src", "bricks-egui/")
    for name in ("tokens", "behavior", "components", "list-data", "adapters", "resolve"):
        prefix = f"crates/bricks-{name}/"
        root = HOSTS.parent / prefix
        yield prefix + "Cargo.toml", (root / "Cargo.toml").read_bytes()
        yield from rust_files(root, "src", prefix)
    app = (APP / "Cargo.toml").read_text().replace('"../../rust-ui-bricks"', '".."')
    yield "dashboard/Cargo.toml", app.encode()
    yield "dashboard/Cargo.lock", (APP / "Cargo.lock").read_bytes()
    for name, source in rust_files(APP, "src", "dashboard/"):
        yield name, source


def rust_files(root, directory, prefix=""):
    """<summary>只讀取實體原始碼，拒絕任何指向工程外部的捷徑。</summary>"""
    for path in sorted((root / directory).rglob("*.rs")):
        if path.resolve() != path or not path.is_file():
            raise ValueError(f"來源路徑不可為連結 {path}")
        yield prefix + path.relative_to(root).as_posix(), path.read_bytes()


def cargo(root, action, *args):
    """<summary>順序執行並共用本機已編譯的第三方套件。所有本機元件都從移動後的包取得。</summary>"""
    env = dict(os.environ, CARGO_BUILD_JOBS="1")
    done = subprocess.run(["cargo", action, "--offline", *args], cwd=root, env=env,
                          text=True, stdout=subprocess.PIPE)
    if done.returncode:
        print(done.stdout)
        done.check_returncode()
    return done.stdout


def generated_binary(project, *, locked=False):
    """<summary>由建置結果取得應用本身的輸出，避免把相依的程序或先前專案當成本次成果。</summary>"""
    flags = ["--locked"] if locked else []
    output = cargo(project, "build", *flags, "-q", "--profile", "dev", "--config", "profile.dev.debug=0",
                   "--message-format=json")
    records = [json.loads(line) for line in output.splitlines()]
    binaries = [Path(r["executable"]) for r in records
                if r.get("reason") == "compiler-artifact" and r.get("executable")
                and r["target"]["kind"] == ["bin"]
                and Path(r["target"]["src_path"]).resolve() == (project / "src/main.rs").resolve()]
    if len(binaries) != 1 or not binaries[0].is_file():
        raise ValueError(f"找不到所產生專案的唯一執行檔 {project}")
    return binaries[0]


def verify(root):
    """<summary>核對外部應用只直接引用根套件。驗證工作區與消費者都不依賴原工程路徑。</summary>"""
    for path in (root, root / "dashboard"):
        tree = cargo(path, "tree", "--locked", "--prefix", "depth", "--format", "{p}",
                     "--edges", "normal,build")
        for line in tree.splitlines():
            if " v0.2.0 (" in line and "bricks" in line and str(root) not in line:
                raise ValueError(f"出現套件外的本機元件 {line}")
        if path != root:
            direct = [line for line in tree.splitlines() if line.startswith("1") and not line[1].isdigit()]
            if len(direct) != 1 or not direct[0].startswith("1rust-ui-bricks "):
                raise ValueError(f"外部範例出現額外直接相依 {direct}")
    # 逐字取出開發指南中的相依與完整表單，在與開發包並排的新專案建置。
    project = root.parent / "new-app"
    (project / "src").mkdir(parents=True)
    guide = (root / "README.md").read_text()
    fence = chr(96) * 3
    dependency = guide.split(fence + "toml\n", 1)[1].split(fence, 1)[0]
    # 公開範例、圖鑑及下游專案逐位元比較原文，保留路徑和型別。
    snippet = guide.split(fence + "rust\n", 1)[1].split(fence, 1)[0]
    if snippet != (root / "examples/quick_start.rs").read_bytes().decode():
        raise ValueError("開發指南與最小範例不同步")
    manifest = '[package]\nname = "new-app"\nversion = "0.1.0"\nedition = "2024"\n[profile.dev]\ndebug = 0\n'
    (project / "Cargo.toml").write_text(manifest + dependency)
    (project / "src/main.rs").write_text(snippet)
    (project / "Cargo.lock").write_bytes((root / "Cargo.lock").read_bytes())
    cargo(project, "build", "-q")
    print("新專案已依照開發指南建置最小表單")
    # 同一個外部專案直接重播文件的凍結、交付及結案，核對單一相依可見的公開型別。
    freeze = guide.split("## 表單凍結與跨視窗回覆", 1)[1].split(fence + "rust\n", 1)[1].split(fence, 1)[0]
    (project / "src/main.rs").write_text(freeze)
    cargo(project, "run", "--locked", "-q")
    print("新專案已用單一相依完成表單凍結、交付和結案")
    # 模擬下游專案只引用根套件，以相反順序交回兩個欄位的結果。
    cross = guide.split("## 跨欄驗證與重排", 1)[1].split(fence + "rust\n", 1)[1].split(fence, 1)[0]
    (project / "src/main.rs").write_text(cross)
    cargo(project, "run", "--locked", "-q")
    print("新專案已用單一相依完成跨欄驗證及整批發布")
    # 在同一個外部應用載入明暗宣告，從子作用域建立原生色盤並真正繪製。
    theme = guide.split("## 從同一份主題檔切換明暗和作用域", 1)[1].split(fence + "rust\n", 1)[1].split(fence, 1)[0]
    (project / "src/main.rs").write_text(theme)
    cargo(project, "run", "--locked", "-q")
    print("新專案已用單一相依完成分層主題載入、發布與原生繪製")
    # 表單命令與警告政策必須可從公開元件庫取得，不依賴工作台的內部文字欄位。
    typed = guide.split("## 型別化欄位與驗證", 1)[1].split(fence + "rust\n", 1)[1].split(fence, 1)[0]
    (project / "src/main.rs").write_text(typed)
    cargo(project, "run", "--locked", "-q")
    print("新專案已用單一相依完成受控重設、空值檢查與一次性警告確認")
    # 範例從套件直接取用列表核心及原生表格。
    listing = guide.split("## 資料列表與穩定排序", 1)[1].split(fence + "rust\n", 1)[1].split(fence, 1)[0]
    (project / "src/main.rs").write_text(listing)
    cargo(project, "run", "--locked", "-q")
    print("新專案已用單一相依完成樹狀核取、穩定排序與篩選查詢")
    # 外部工程實際執行浮窗開啟、外點、單次確認及釋放。
    layers = guide.split("## 彈層與焦點交接", 1)[1].split(fence + "rust\n", 1)[1].split(fence, 1)[0]
    (project / "src/main.rs").write_text(layers)
    cargo(project, "run", "--locked", "-q")
    print("新專案已用單一相依完成浮窗開啟、外點攔截與焦點交接")
    # 直接執行文件中的單一相依範例，避免使用工程內部型別或私有路徑。
    selection = guide.split("## 跨頁選取與延後確認", 1)[1].split(fence + "rust\n", 1)[1].split(fence, 1)[0]
    (project / "src/main.rs").write_text(selection)
    cargo(project, "run", "--locked", "-q")
    print("新專案已用單一相依完成跨頁選取、凍結及確認")
    # 同一個公開套件須能延後確認順序，不倚賴工程內的測試工具或範例資料。
    ordering = guide.split("## 受控排序與延後發布", 1)[1].split(fence + "rust\n", 1)[1].split(fence, 1)[0]
    (project / "src/main.rs").write_text(ordering)
    cargo(project, "run", "--locked", "-q")
    print("新專案已用單一相依完成受控排序及拒絕重複發布")
    # 直接使用套件的公開欄鍵與把手，確認核心無須第二份路徑相依。
    geometry = guide.split("## 欄寬、分欄與滑桿", 1)[1].split(fence + "rust\n", 1)[1].split(fence, 1)[0]
    (project / "src/main.rs").write_text(geometry)
    cargo(project, "run", "--locked", "-q")
    print("新專案已用單一相依完成欄寬確認、面板回復與交錯標記")
    # 在外部應用使用自己的向量資產，錯誤的編譯時來源根目錄會令重建失敗。
    (project / "examples").mkdir()
    (project / "examples/orbit.svg").write_bytes((root / "examples/orbit.svg").read_bytes())
    (project / "src/main.rs").write_bytes((root / "examples/vector.rs").read_bytes())
    cargo(project, "build", "--locked", "-q")
    print("外部專案已用單一相依編譯自己的向量動畫")
    # 第二份範例使用執行期載入。建置前移開圖形，確保沒有意外依賴編譯期原稿。
    (project / "examples/orbit.svg").unlink()
    (project / "src/main.rs").write_bytes((root / "examples/runtime_svg.rs").read_bytes())
    cargo(project, "build", "--locked", "-q")
    print("不含原圖的單一相依專案已編譯向量載入與換圖範例")
    # 用開發包內的三欄範例直接替換入口，無需追加資源、樣式表或其他相依。
    (project / "src/main.rs").write_bytes((root / "examples/bento_start.rs").read_bytes())
    cargo(project, "build", "--locked", "-q")
    print("新專案已建置三欄旅程範本")
    settings = guide.split("## 使用原生設定中心", 1)[1].split(fence + "rust\n", 1)[1].split(fence, 1)[0]
    if settings != (root / "examples/settings.rs").read_bytes().decode():
        raise ValueError("設定中心範例與指南不同步")
    (project / "src/main.rs").write_text(settings)
    cargo(project, "build", "--locked", "-q")
    print("同一個外部專案已用單一相依建置設定中心")
    (project / "src/main.rs").write_bytes((root / "examples/workspace.rs").read_bytes())
    cargo(project, "build", "--locked", "-q")
    print("外部專案已建置共用主頁及設定中心的原生工作區")
    (project / "src/main.rs").write_bytes((root / "examples/records.rs").read_bytes())
    cargo(project, "build", "--locked", "-q")
    print("單一相依紀錄瀏覽器建置成功")
    (project / "src/main.rs").write_bytes((root / "examples/surfaces.rs").read_bytes())
    cargo(project, "build", "--locked", "-q")
    print("單一相依材質圖鑑建置成功")
    # 指南的互動程式涵蓋命令、排序、附件、數字和提示。用同一個外部專案確認只需一個直接相依。
    board = guide.split("## 直接重用展廳的互動", 1)[1].split(fence + "rust\n", 1)[1].split(fence, 1)[0]
    (project / "src/main.rs").write_text(board)
    cargo(project, "build", "--locked", "-q")
    print("新專案已依照開發指南建置五項互動元件")
    # 以同一份指南的程式片段驗證可選功能邊界。獨立樣式不應引入工作台。
    styles = guide.split("## 單獨使用材質與配色", 1)[1].split(fence + "rust\n", 1)[1].split(fence, 1)[0]
    minimal = dependency.replace(" }", ", default-features = false }")
    (project / "Cargo.toml").write_text(manifest + minimal)
    (project / "src/main.rs").write_text(
        'use rust_ui_bricks::prelude::*;\n'
        '/// <summary>驗證獨立材質及局部色盤。</summary>\n'
        'fn main() -> AppResult { run("旅程", |page| {\n' + styles + '}) }\n')
    cargo(project, "build", "-q")
    # 直接使用指南中的自訂資料列，避免應用為了勾選和查閱就必須引入印件工作台。
    rows = guide.split("## 使用自己的資料列", 1)[1].split(fence + "rust\n", 1)[1].split(fence, 1)[0]
    (project / "src/main.rs").write_text(rows)
    cargo(project, "build", "--locked", "-q")
    print("獨立清單已用應用自己的資料建置")
    # 在停用預設功能的外部專案直接編譯文件中的搜尋欄，不借用圖鑑或工作台的相依。
    search = guide.split("## 即時搜尋\n", 1)[1].split("\n## ", 1)[0]
    snippet = search.split(fence + "rust\n", 1)[1].split(fence, 1)[0]
    (project / "src/main.rs").write_text(snippet)
    cargo(project, "build", "--locked", "-q")
    print("精簡專案已用單一相依建置即時搜尋與組字範例")
    # 消費者一律關閉工作台。逐份編譯從圖鑑輸出的完整程式，避免預覽能用、複製到外部卻缺少相依。
    bins = project / "src/bin"
    cargo(root, "run", "-q", "--locked", "--no-default-features", "--example", "catalog",
          "--", "--export", str(bins))
    exported = {p.name for p in bins.glob("*.rs")}
    samples = root / "examples/catalog_ui/samples"
    expected = {p.name for p in samples.glob("*.rs")} - {"mod.rs"}
    if not expected or expected != exported:
        raise ValueError(f"圖鑑範例來源與輸出不一致 {sorted(expected ^ exported)}")
    count = len(exported)
    cargo(project, "build", "-q", "--locked", "--bins")
    print(f"外部專案僅依賴原生元件庫，{count} 份圖鑑範例全部完成建置")
    tree = cargo(project, "tree", "--locked", "--edges", "normal,build")
    if "bricks-workbench " in tree:
        raise ValueError("關閉設定頁後仍帶入工作台")
    print("獨立材質範例已停用設定頁，未引入工作台")
    # 使用圖鑑本身建立專案，中文、空白和相對路徑均交給 Cargo 實際解析。
    executables = {}
    for template, original in (("preferences", root / "examples/preferences.rs"),
                               ("dates", root / "examples/dates.rs"),
                               ("remote", root / "examples/remote.rs"),
                               ("bricks.combobox", bins / "combo.rs"),
                               ("bricks.segmented_control", bins / "segment.rs"),
                               ("bricks.number_stepper", bins / "number_stepper.rs"),
                               ("bricks.range_slider", bins / "range_slider.rs"),
                               ("bricks.rate", bins / "rating.rs"),
                               ("board", root / "examples/board.rs"),
                               ("workspace", root / "examples/workspace.rs")):
        generated = root.parent / ("新應用 " + template)
        cargo(root, "run", "-q", "--locked", "--no-default-features", "--example", "catalog",
              "--", "--new", template, str(generated))
        if (generated / "src/main.rs").read_bytes() != original.read_bytes():
            raise ValueError(f"範本程式不一致 {template}")
        binary = generated_binary(generated)
        if binary in executables:
            raise ValueError(f"共用編譯目錄時範本覆蓋另一個執行檔 {template}")
        executables[binary] = generated
        tree = cargo(generated, "tree", "--locked", "--edges", "normal,build", "--prefix", "depth")
        direct = [line for line in tree.splitlines() if line.startswith("1") and not line[1].isdigit()]
        if len(direct) != 1 or not direct[0].startswith("1rust-ui-bricks "):
            raise ValueError(f"產生的應用相依異常 {direct}")
        if ("bricks-workbench " in tree) != (template in ("workspace", "board")):
            raise ValueError(f"產生的設定功能與範本不符 {template}")
    # 交替建置後回到第一個應用。若路徑重複，Cargo 可能判定快取有效而開啟另一個視窗。
    first, *others = executables.items()
    if not others or generated_binary(first[1]) != first[0] or not all(path.is_file() for path in executables):
        raise ValueError("共用編譯目錄重建後未保留各自的輸出檔案")
    print("九個範本共用編譯目錄，交替建置後各自保留獨立執行檔")
    print("航程分段與整數步進器已各自用圖鑑建立單一相依專案")
    print("日期範本已用單一相依建置，未引入設定工作台")
    print("旅程偏好、搜尋式單選、可儲存工作台與工作區均由圖鑑建立單一相依專案並完成建置")
    print(cargo(root, "test", "--locked", "-p", "bricks-svg-core", "-q", "--", "--test-threads=1"))
    print(cargo(root, "test", "--locked", "-q", "--", "--test-threads=1"))
    cargo(root, "build", "--examples", "--locked", "-q")
    print(cargo(root / "dashboard", "run", "--locked", "-q", "--", "--check").strip())


def write_archive(archive, name, items):
    """<summary>兩種開發包共用固定的檔案順序、壓縮方式、權限及時間戳。</summary>"""
    with ZipFile(archive, "w") as out:
        for path, data in sorted(items.items()):
            entry = ZipInfo(f"{name}/{path}")
            entry.create_system = 3
            entry.external_attr = 0o100644 << 16
            out.writestr(entry, data, compress_type=ZIP_DEFLATED)


def starter_guide():
    """<summary>將開發樹中的教學連結改為可搬移的專案相對位置。</summary>"""
    guide = (HOSTS / "起始工程.md").read_text()
    guide = guide.replace("](rust-ui-bricks/examples/bento/", "](鏽磚展廳/src/bento/")
    guide = guide.replace("](rust-ui-bricks/examples/catalog_ui/embedded.rs)", "](鏽磚展廳/src/catalog_ui.rs)")
    return guide.replace("](rust-ui-bricks/README.md)", f"]({NAME}/README.md)").encode()


def starter(stage, root, kit_items):
    """<summary>從剛解壓的套件建立單一整合應用。只收錄相對路徑、原文及鎖檔，再換一個目錄重建驗證。</summary>"""
    archive = stage / (STARTER + ".zip")
    items = {f"{NAME}/{name}": data for name, data in kit_items.items()}
    items["README.md"] = starter_guide()
    apps = {"bento": "鏽磚展廳"}
    for template, dirname in apps.items():
        project = root.parent / dirname
        cargo(root, "run", "-q", "--locked", "--no-default-features", "--example", "catalog",
              "--", "--new", template, str(project))
        # 沿用這次開發包的第三方版本。由 Cargo 按範本增刪選用功能所需的套件。
        (project / "Cargo.lock").write_bytes(kit_items["Cargo.lock"])
        cargo(project, "tree", "-q")
        original = root / ("examples/egui_bento.rs" if template == "bento" else "examples/catalog_ui/embedded.rs")
        if original.read_bytes() != (project / "src/main.rs").read_bytes():
            raise ValueError(f"入口原文不符 {template}")
        if template == "bento":
            for file in (root / "examples/bento").glob("*.rs"):
                if file.read_bytes() != (project / "src/bento" / file.name).read_bytes():
                    raise ValueError(f"展廳模組不符 {file.name}")
        for file in sorted(project.rglob("*")):
            if file.is_dir():
                continue
            if file.resolve() != file or (file.name not in (".gitignore", "Cargo.toml", "Cargo.lock")
                                         and file.suffix != ".rs"):
                raise ValueError(f"起始工程出現非預期檔案 {file}")
            items[f"{dirname}/{file.relative_to(project).as_posix()}"] = file.read_bytes()
    items["SHA256SUMS"] = manifest(items)
    write_archive(archive, STARTER, items)
    moved = stage / "搬移重建" / STARTER
    with ZipFile(archive) as saved:
        saved.extractall(moved.parent)
    for name, data in items.items():
        if (moved / name).read_bytes() != data:
            raise ValueError(f"起始工程搬移不符 {name}")
    # 原包仍存在時，錯誤引用舊目錄也能建置。從另一個工作目錄指定搬移副本，
    # 共用圖鑑編譯快取並核對 Cargo 解析後的相依位置，而非只看建置成功。
    board = moved / "雙欄 工作台"
    cargo(stage, "run", "-q", "--manifest-path", str(moved / NAME / "Cargo.toml"),
          "--locked", "--no-default-features", "--example", "catalog",
          "--", "--new", "bricks.block_widget", str(board))
    tree = cargo(board, "tree", "--prefix", "depth", "--depth", "1", "--edges", "normal,dev,build")
    dependencies = [line for line in tree.splitlines() if line.startswith("1")]
    if len(dependencies) != 1 or not dependencies[0].startswith("1rust-ui-bricks ") or not dependencies[0].endswith(f"({moved / NAME})"):
        raise ValueError(f"雙欄工作台未引用搬移後的本機套件 {dependencies}")
    cargo(board, "build", "--locked", "-q", "--config", "profile.dev.debug=0")
    print("共用編譯快取重建雙欄工作台通過，直接相依指向搬移副本")
    for template, dirname in apps.items():
        project = moved / dirname
        tree = cargo(project, "tree", "--locked", "--prefix", "depth", "--edges", "normal,dev,build")
        direct = [line for line in tree.splitlines() if line.startswith("1") and not line[1].isdigit()]
        if len(direct) != 1 or not direct[0].startswith("1rust-ui-bricks ") or str(moved / NAME) not in direct[0]:
            raise ValueError(f"起始工程直接相依異常 {direct}")
        if ("bricks-workbench " in tree) != (template == "bento"):
            raise ValueError(f"工作台功能不符 {template}")
        args = ["--locked", "-q", "--config", "profile.dev.debug=0"]
        cargo(project, "build", *args)
        if template == "bento":
            # 從原始範例取得預期清單，搬移後必須逐名對上，新增了測試也要一併執行。
            listing = cargo(root, "test", *args, "--features", "catalog", "--example", "egui_bento",
                            "--", "--list", "--format", "pretty")
            planned = [line.removeprefix("bento::tests::").removesuffix(": test")
                       for line in listing.splitlines() if line.startswith("bento::tests::") and line.endswith(": test")]
            required = {"command_palette_named_focus_cycle", "settings_round_trip",
                        "catalog_routes", "records_first_screen_and_resize", "nested_window_focus_return"}
            if len(planned) < 24 or len(set(planned)) != len(planned) or not required.issubset(planned):
                raise ValueError("原始展廳測試清單缺漏")
            result = cargo(project, "test", *args, "--", "--test-threads=1", "--format", "pretty")
            if f"test result: ok. {len(planned)} passed; 0 failed; 0 ignored;" not in result:
                raise ValueError(f"展廳操作未全部通過 {result}")
            # 保存搬移後真正執行的名稱，覆蓋表可逐筆回查，避免只核對測試總數。
            cases = [line.removeprefix("test bento::tests::").removesuffix(" ... ok")
                     for line in result.splitlines() if line.startswith("test bento::tests::") and line.endswith(" ... ok")]
            if sorted(cases) != sorted(planned):
                raise ValueError("展廳重播缺少具名結果")
            for name in sorted(cases):
                print(f"展廳通過 {name}")
    print(f"整合應用搬移重建通過，含測試僅一個直接相依，展廳重播 {len(cases)} 項通過")
    return archive


def checked_files(path, directory, *, checksums=True):
    """<summary>直接讀取壓縮包，拒絕重複名稱、目錄不符和校驗清單遺漏。</summary>"""
    prefix = directory + "/"
    with ZipFile(path) as archive:
        files = {}
        for item in archive.infolist():
            name = item.filename.removeprefix(prefix)
            if (name == item.filename or name in files or "\\" in name
                    or any(part in ("", ".", "..") for part in name.split("/"))):
                raise ValueError(f"{path.name} 路徑錯誤或重複 {item.filename}")
            files[name] = archive.read(item)
    if checksums:
        # 只排除本層清單。起始工程仍需核對內含套件自己的清單。
        if files.get("SHA256SUMS") != manifest(files):
            raise ValueError(f"{path.name} 校驗清單與內容不一致")
    return files


def manifest(files):
    """<summary>三種源碼包共用相同的排序及逐檔摘要格式。</summary>"""
    return "".join(f"{hashlib.sha256(data).hexdigest()}  {name}\n"
                   for name, data in sorted(files.items()) if name != "SHA256SUMS").encode()


def compare_files(label, expected, actual):
    """<summary>同時找出已修改、新增和移除的檔案，避免舊包悄悄漏掉新模組。</summary>"""
    changed = [name for name in sorted(expected.keys() | actual.keys())
               if expected.get(name) != actual.get(name)]
    if changed:
        raise ValueError(f"{label} 與來源不一致，共 {len(changed)} 個檔案，包括 {', '.join(changed[:5])}")


def verify_pair(directory):
    """<summary>重讀目前來源及兩份實際壓縮包，避免編譯期間的更新混入下一批套件。</summary>"""
    kit = checked_files(directory / (NAME + ".zip"), NAME)
    apps = checked_files(directory / (STARTER + ".zip"), STARTER)
    embedded = {name.removeprefix(NAME + "/"): data for name, data in apps.items()
                if name.startswith(NAME + "/")}
    compare_files("起始工程內的元件庫", kit, embedded)
    # 根鎖檔由 Cargo 依消費者鎖檔產生，已在解壓重建時以 --locked 驗證。
    if not kit.get("Cargo.lock"):
        raise ValueError("開發包缺少根鎖檔")
    originals = {name: data for name, data in kit.items() if name not in ("Cargo.lock", "SHA256SUMS")}
    compare_files("精簡開發包", dict(sources()), originals)
    expected = {"README.md": starter_guide(), "鏽磚展廳/src/main.rs": kit["examples/egui_bento.rs"],
                "鏽磚展廳/src/catalog_ui.rs": kit["examples/catalog_ui/exports.rs"]}
    for name, data in kit.items():
        if name.startswith("examples/bento/"):
            expected["鏽磚展廳/src/" + name.removeprefix("examples/")] = data
    actual = {name: data for name, data in apps.items() if name == "README.md" or
              name.startswith(("鏽磚展廳/src/", "個人圖鑑/src/"))}
    compare_files("起始工程範例", expected, actual)
    print(f"兩份元件庫逐檔一致，含清單共 {len(kit)} 個檔案，起始工程入口和展廳模組與範例相符")


def main():
    """<summary>從消費者現有鎖檔推導根鎖檔。只有完整通過解壓和驗證的版本才替換舊包。</summary>"""
    OUTPUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="bricks-kit-") as temp:
        stage = Path(temp).resolve()
        items = dict(sources())
        for name, data in items.items():
            path = stage / "input" / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
        lock = stage / "input/Cargo.lock"
        lock.write_bytes(items["dashboard/Cargo.lock"])
        cargo(stage / "input", "tree", "-q")
        items["Cargo.lock"] = lock.read_bytes()
        items["SHA256SUMS"] = manifest(items)
        archive = stage / (NAME + ".zip")
        write_archive(archive, NAME, items)
        with ZipFile(archive) as out:
            out.extractall(stage / "unpacked")
        root = stage / "unpacked" / NAME
        for name, data in items.items():
            if (root / name).read_bytes() != data:
                raise ValueError(f"解壓比對未通過 {name}")
        verify(root)
        starter_archive = starter(stage, root, items)
        verify_pair(stage)
        starter_archive.replace(OUTPUT / starter_archive.name)
        destination = OUTPUT / archive.name
        archive.replace(destination)
        print(f"單一相依開發包通過，{len(items)} 個檔案，{destination}")


if __name__ == "__main__":
    main()
