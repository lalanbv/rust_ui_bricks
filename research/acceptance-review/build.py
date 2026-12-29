"""<summary>把現有元件對照表、原始驗收契約與實測缺口合併為單檔離線盤點頁。</summary>"""
import base64
import csv
import json
import os
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
GROUPS = {
    "Actions": "操作", "Forms": "表單", "Navigation": "導覽", "DataDisplay": "資料",
    "Overlays": "浮層", "Feedback": "回饋", "DirectManipulation": "互動",
    "DateTime": "日期", "LayoutTheme": "版面", "StylizedGame": "遊戲",
}
HOSTS = {"Egui": "egui", "Gtk4": "GTK4", "Iced": "iced", "Gpui": "GPUI", "Tauri": "Tauri"}
LAYERS = {
    "StatefulEngine": "狀態引擎", "CorePrimitive": "基礎元件",
    "CompositePattern": "複合模式", "DomainShowcase": "領域示例",
}
MATERIALS = {"Flat": "平面", "Glass": "玻璃"}
SUPPORT = {
    "NativeFull": "預計採原生呈現",
    "DegradedSupported(ModalSheetFallback)": "改用模態面板",
    "DegradedSupported(PagedFallback)": "改用分頁",
    "DegradedSupported(ImeCompositionFallback)": "組字降級",
}


def records(path):
    """<summary>讀取完整欄位，拒絕重複欄名、空值及破損資料。</summary>"""
    with (ROOT / path).open(encoding="utf-8", newline="") as file:
        rows = csv.DictReader(file, delimiter="\t")
        if not rows.fieldnames or len(set(rows.fieldnames)) != len(rows.fieldnames):
            raise ValueError(f"表頭錯誤 {path}")
        for row in rows:
            if None in row or not all(row.values()):
                raise ValueError(f"缺欄或空欄 {path}")
            yield row


def cases(document):
    """<summary>將同組進度展開到每個原始案例。只呈現文件記錄的判斷，不自動升級驗收狀態。</summary>"""
    import verify_scenarios
    executed = verify_scenarios.verify()
    progress = {}
    for line in document.splitlines():
        if not line.startswith("| ARCH-"):
            continue
        label, status, gap = (s.strip() for s in line.strip("|").split("|"))
        match = re.fullmatch(r"ARCH-(\d\d)(?: 至 (\d\d))?", label)
        if not match:
            raise ValueError(label)
        start, end = match.groups()
        for n in range(int(start), int(end or start) + 1):
            key = f"ARCH-{n:02}"
            if key in progress:
                raise ValueError(f"重複進度 {key}")
            progress[key] = [status, re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", gap)]
    tasks = []
    for row in records("research/native-architecture/驗收案例.tsv"):
        key = row["案例編號"]
        tasks.append([key, row["驗收層"], *progress.pop(key), row["前置條件"], row["操作順序"],
                      row["通過條件"], row["必要證據"], row["原規格追溯"], row["狀態"], executed.get(key, "")])
    if progress or [item[0] for item in tasks] != [f"ARCH-{i:02}" for i in range(1, 37)]:
        raise ValueError("案例範圍不完整")
    return tasks


def screenshots():
    """<summary>只嵌入本機擷取的固定畫面。比對影像簽名與像素尺寸，禁止把其他資源當成擷取結果。</summary>"""
    images = []
    for case, width, height, density, title, description in (
        ("bricks-home", 1180, 1910, 1, "鏽磚展廳", "原生視窗逐屏擷取，保留固定導覽列一次。試用輪播、選座、日期與航班表格。"),
        ("bricks-board", 1180, 760, 2, "行程工作台", "跨欄拖動卡片，置頂、復原與重做。儲存後重開沿用排列。"),
        ("bricks-catalog", 1180, 760, 2, "元件圖鑑", "95 個單件與 23 組搭配均可操作並複製。依四個層級及十種分類篩選。"),
        ("bricks-studio", 1180, 760, 2, "向量圖片與標誌動畫", "在圖鑑選擇八份標誌原稿或拖入本機向量圖，可播放、暫停、定位和還原。"),
        ("bricks-dashboard", 1180, 760, 2, "空間預約", "用同一套卡片和控制項完成日期、選座和預約摘要。"),
        ("bricks-records", 1180, 760, 2, "圖鑑資料表", "使用原生表格排序，從相關組合取用可搜尋分頁表格。"),
        ("bricks-settings", 1180, 760, 2, "設定中心", "左欄調整工作區與版面，右欄預覽品牌與材質。"),
        ("bricks-catalog", 450, 760, 2, "窄窗圖鑑", "搜尋、篩選和項目預覽改成由上往下排列。"),
        ("bricks-settings", 450, 760, 2, "窄窗設定", "兩行工具列保持可見，內容改為可捲動的單欄。"),
        ("bricks-records", 450, 760, 2, "窄窗資料表", "由圖鑑定位單一資料表，窄窗上下排列分類與實際預覽。"),
    ):
        file = ROOT / f"hosts/evidence/egui/{case}-{width}.png"
        if file.resolve() != file or file.stat().st_size > 2_000_000:
            raise ValueError(f"畫面來源或大小異常 {file}")
        art = file.read_bytes()
        if (not art.startswith(b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR")
                or int.from_bytes(art[16:20], "big") != width * density
                or int.from_bytes(art[20:24], "big") != height * density
                or not art.endswith(b"IEND\xaeB\x60\x82")):
            raise ValueError(f"畫面格式或尺寸異常 {file}")
        images.append({"title": title, "description": description, "width": width, "height": height,
                       "density": density, "png": base64.b64encode(art).decode("ascii")})
    return images


def frames(folder=None, embedded=None):
    """<summary>一個元件只嵌入一份五宿主共用的畫布。指定了擷取目錄時，任一圖缺失就拒絕建置。</summary>"""
    import pairs
    table = (ROOT / "hosts/evidence/bricks-pairs.tsv").read_text(encoding="utf-8")
    pairs.read(table)
    images = pairs.canvas_images(folder) if folder else embedded
    if images is not None and pairs.canvas_proof(table, images) != pairs.CANVAS_PROOF.read_text(encoding="ascii"):
        raise ValueError("畫布與本次配對證據不符，請用同一次擷取重建盤點")
    result = {}
    for row in records("hosts/evidence/bricks-pairs.tsv"):
        key = row["元件識別"]
        if key in result:
            continue
        hashes = [row[tone + state] for tone in ("淺色", "深色") for state in ("起始", "完成")]
        encoded = [] if images is None else [base64.b64encode(png).decode("ascii") for png in images[key]]
        result[key] = {"images": encoded, "hashes": hashes, "events": row["輸入數"],
                       "script": row["操作"], "expected": row["判定"]}
    return result


def requirements(tasks):
    """<summary>逐列讀取九類原始規格。重複定義保留兩份來源，測試註解僅作追溯線索。</summary>"""
    groups = {
        "API": ("公開介面", 52, 0), "LC": ("生命週期", 56, 0), "INV": ("不變條件", 56, 0),
        "TH": ("主題相容", 40, 0), "FORM": ("表單驗證", 26, 0), "CMB": ("搜尋單選", 24, 0),
        "OVL": ("浮層", 36, 18), "LIST": ("資料列表", 36, 15), "MAN": ("互動", 40, 24),
    }
    expected = {}
    for prefix, (label, count, letters) in groups.items():
        indices = [f"{i:02}" for i in range(1, count+1)] + [chr(65+i) for i in range(letters)]
        for index in indices:
            expected[f"{prefix}-{index}"] = label
    definitions, tests, links = {}, {}, {}
    pattern = re.compile(r"^\| ((?:API|LC|INV|TH|FORM|CMB|OVL|LIST|MAN)-(?:[0-9]{2}|[A-Z])) \| (.+?) \|$")
    for path in sorted((ROOT / "research/web-ui-component-libraries").glob("*.md")):
        for line, text in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            match = pattern.match(text)
            if match:
                key, rule = match.groups()
                definitions.setdefault(key, []).append((path.name + "#" + str(line), rule))
    if set(definitions) != set(expected):
        raise ValueError(f"規格編號異動 {sorted(set(definitions) ^ set(expected))}")
    # 註解的範圍或清單不可直接視為每個子項都已通過，只收集明確提及的編號。
    reference = re.compile(r"(?<![A-Z0-9])(?:API|LC|INV|TH|FORM|CMB|OVL|LIST|MAN)-(?:[0-9]{2}|[A-Z])(?![a-zA-Z0-9])")
    for dirname in ["crates", "hosts", "research/combobox-contract-lab", "research/visual-contract-lab"]:
        for path in sorted((ROOT / dirname).glob("**/tests/*.rs")):
            # 只排除工程內的建置產物。交付包本身可能就解壓在另一個工程的 target 之下。
            if "target" in path.relative_to(ROOT).parts:
                continue
            for line, text in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
                for key in set(reference.findall(text)):
                    tests.setdefault(key, []).append(str(path.relative_to(ROOT)) + "#" + str(line))
    # 單元測試也可能內嵌在套件入口。僅索引緊鄰測試標記的文件註解，避免計入一般產品說明。
    # 桌面編輯器和儲存流程需要直接存取內部狀態，故放在套件內的單元測試檔。
    # 只掃描各套件的原始碼目錄，避免把產物、測試副本或第三方相依一併列入。
    unit_files = set((ROOT / "research").glob("*-contract-lab/src/lib.rs"))
    # 雙區塊發布與重載測試需要注入宿主私有狀態，直接內嵌在工作階段及目標集合旁。
    unit_files.update(ROOT / "hosts/bricks-tauri/src" / name for name in ("lib.rs", "targets.rs"))
    for dirname in ("hosts", "crates"):
        for pattern in ("*/src/**/tests.rs", "*/src/**/*_tests.rs"):
            unit_files.update((ROOT / dirname).glob(pattern))
    for path in sorted(unit_files):
        lines = path.read_text(encoding="utf-8").splitlines()
        for line, (text, attribute) in enumerate(zip(lines, lines[1:]), 1):
            if attribute.strip() == "#[test]" and text.lstrip().startswith("///"):
                for key in set(reference.findall(text)):
                    tests.setdefault(key, []).append(str(path.relative_to(ROOT)) + "#" + str(line))
    # 交付驗證器只測證據約束。實機觀察必須另行提供，索引時單獨標示。
    checks = {}
    source = ROOT / "hosts/test_distribution.py"
    lines = source.read_text(encoding="utf-8").splitlines()
    for line, (signature, doc) in enumerate(zip(lines, lines[1:]), 2):
        if signature.strip().startswith("def test_") and doc.strip().startswith('"""<summary>'):
            for key in reference.findall(doc):
                if key in {"INV-20", "OVL-36"}:
                    checks[key] = f"hosts/test_distribution.py#{line}"
    for task in tasks:
        for key in reference.findall(task[8]):
            if key not in expected:
                raise ValueError("案例引用未知規格 " + key)
            links.setdefault(key, []).append(task[0])
    rows = []
    for key, label in expected.items():
        rules = definitions[key]
        if key in checks:
            rows.append([key, label, "實機待核對", "、".join(links.get(key, [])) or "未直接列入原始案例",
                         "　".join(t[0] for t in rules), rules[0][1].split(" | ")[0],
                         "　".join(t[1] for t in rules), checks[key],
                         "只測同版證據和缺項處理。請依元件與框架檢視各宿主的實機缺口。"])
            continue
        rows.append([key, label, "測試有引用" if key in tests else "待核對", "、".join(links.get(key, [])) or "未直接列入原始案例",
                     "　".join(t[0] for t in rules), rules[0][1].split(" | ")[0],
                     "　".join(t[1] for t in rules), "　".join(tests.get(key, [])) or "無直接編號引用",
                     "僅按文件、案例和測試原文建立索引，個別引用不代表完整通過。"])
    return rows


def readbacks(reports):
    """<summary>只使用通過同版檢查的五份紀錄。每種宿主分開保存淺色前後與深色前後四次實測。</summary>"""
    labels = {"Egui": "OpenGL 視窗", "Gtk4": "GSK 圖片節點", "Iced": "tiny-skia 視窗",
              "Gpui": "Metal 場景", "Tauri": "網頁畫布"}
    result = {}
    for host, report in reports.items():
        rows = {}
        for line in report.splitlines()[2:]:
            _, key, _, w, h, _, pixels, diff, _ = line.split("\t")
            item = rows.setdefault(key, {"layer": labels[host], "size": f"{w} × {h}", "samples": []})
            item["samples"].append({"difference": int(diff), "pixels": pixels})
        result[HOSTS[host]] = rows
    return result


def render(folder=None, embedded=None):
    """<summary>重用工程驗收器檢查每一組搭配，所有資料以純文字嵌入，不連網取得資源。</summary>"""
    if str(ROOT / "hosts") not in sys.path:
        sys.path.insert(0, str(ROOT / "hosts"))
    from verify_preview import verify_catalog, verify_coverage
    import verify_support
    from verify_scenarios import trace_rows
    rows = list(records("hosts/evidence/component-coverage.tsv"))
    traces, combinations = verify_coverage(rows)
    reports, observations = verify_support.observations()
    # 讀回圖與匯出格式共用同一輪檢驗，不另行手填平台、工具鏈及來源指紋。
    environments = {}
    for host, report in reports.items():
        _, version, backend, platform, build, _, compiler = report.splitlines()[0].split("\t")
        environments[HOSTS[host]] = {"stamp": [host, version, platform, build], "backend": backend, "compiler": compiler}
    verify_catalog((ROOT / "hosts/evidence/catalog-macos-arm64.txt").read_text(encoding="utf-8"))
    document = (ROOT / "hosts/驗收記錄.md").read_text(encoding="utf-8")
    items = [[r["元件識別"], r["名稱"], GROUPS[r["分類"]], HOSTS[r["宿主"]], r["應用流程"],
              r["可重跑操作"], SUPPORT[r["能力推算"]], r["獨立元件驗收"],
              MATERIALS[r["玻璃材質推算"]], LAYERS[r["層級"]], r["核心引擎"], r["規格角色"],
              HOSTS[r["宿主"]] + " " + verify_support.VERSIONS[r["宿主"]] + " · " + verify_support.PLATFORM,
              *verify_support.progress(observations[r["元件識別"], r["宿主"]])] for r in rows]
    date = re.search(r"^\d{4}-\d\d-\d\d(?: 至 \d{4}-\d\d-\d\d)?(?= 在 )", document, re.MULTILINE)
    if not date:
        raise ValueError("缺少取樣日期")
    data = {"frames": frames(folder, embedded), "display": readbacks(reports), "date": date[0], "items": items,
            "environments": environments, "checks": verify_support.CHECKS,
            "tasks": cases(document), "screens": screenshots()}
    data["rules"] = requirements(data["tasks"])
    data["steps"] = [row.split(",")[1:] for row in trace_rows()[:8]]
    source = (HERE / "review.html").read_text(encoding="utf-8")
    if source.count("@@EVIDENCE@@") != 1:
        raise ValueError("模板缺少唯一資料位置")
    payload = json.dumps(data, ensure_ascii=False, separators=(",", ":")).replace("<", "\\u003c")
    for key in ("mark", "mark-dark"):
        image = (ROOT / "assets/logo/native" / (key + ".png")).read_bytes()
        source = source.replace("@@" + key + "@@", base64.b64encode(image).decode("ascii"))
    summary = f"{traces}/{combinations} 組有應用流程，{len(data['tasks'])} 項原始案例，{len(data['rules'])} 項編號規格"
    return source.replace("@@EVIDENCE@@", payload), summary


def verify(path):
    """<summary>只取回內嵌的畫布。其餘資料、圖示、視窗與頁面程式全部以當前工程重建，絕不執行交付頁。</summary>"""
    if path.is_symlink() or not path.is_file() or path.stat().st_size > 64 * 1024 * 1024:
        raise ValueError("驗收盤點來源或大小異常")
    source = path.read_text(encoding="utf-8")
    marker = '<script type="application/json" id="evidence">'
    if source.count(marker) != 1:
        raise ValueError("驗收盤點缺少唯一證據區段")
    try:
        payload = json.loads(source.partition(marker)[2].partition("</script>")[0])
        captured = {key: frame["images"] for key, frame in payload["frames"].items()}
        if any(not isinstance(group, list) or len(group) not in (0, 4) for group in captured.values()):
            raise ValueError("畫布缺漏")
        images = None
        if any(captured.values()):
            images = {key: [base64.b64decode(png, validate=True) for png in group]
                      for key, group in captured.items()}
    except (KeyError, TypeError, ValueError, AttributeError, RecursionError) as error:
        raise ValueError("驗收盤點資料格式異常") from error
    expected, summary = render(embedded=images)
    if expected != source:
        raise ValueError("驗收盤點與當前工程不符")
    return summary, sum(map(len, captured.values()))


def build():
    """<summary>完成所有配對及圖片查驗後才寫入產物，避免錯版畫布覆蓋先前的盤點。</summary>"""
    source, summary = render(folder=os.environ.get("BRICKS_SNAPSHOTS"))
    output = ROOT / "target/rust-ui-bricks/驗收盤點.html"
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(source, encoding="utf-8")
    print(f"{output}　{summary}")


if __name__ == "__main__":
    build()
