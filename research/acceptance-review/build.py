"""<summary>把現有元件對照表、原始驗收契約與實測缺口合併為單檔離線盤點頁。</summary>"""
import base64
import csv
import json
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
GROUPS = {
    "Actions": "操作", "Forms": "表單", "Navigation": "導覽", "DataDisplay": "資料呈現",
    "Overlays": "彈層", "Feedback": "回饋", "DirectManipulation": "直接操作",
    "DateTime": "日期時間", "LayoutTheme": "排版與主題", "StylizedGame": "遊戲介面",
}
HOSTS = {"Egui": "egui", "Gtk4": "GTK4", "Iced": "iced", "Gpui": "GPUI", "Tauri": "Tauri"}
LAYERS = {
    "StatefulEngine": "狀態引擎", "CorePrimitive": "基礎元件",
    "CompositePattern": "複合模式", "DomainShowcase": "領域示例",
}
MATERIALS = {"Flat": "平面", "Glass": "玻璃"}
SUPPORT = {
    "NativeFull": "原生支援",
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
                      row["通過條件"], row["必要證據"], row["原規格追溯"], row["狀態"]])
    if progress or [item[0] for item in tasks] != [f"ARCH-{i:02}" for i in range(1, 37)]:
        raise ValueError("案例範圍不完整")
    return tasks


def screenshots():
    """<summary>只嵌入本機擷取的固定畫面。比對影像簽名與像素尺寸，禁止把其他資源當成擷取結果。</summary>"""
    images = []
    for case, width, height, density, title, description in (
        ("bento", 1180, 1910, 1, "澄序展廳", "原生視窗逐屏擷取，保留固定導覽列一次。輪播、選座、表格、通知均可在開發包中操作。"),
        ("board", 1120, 880, 2, "行程工作台", "從展廳開啟工作台，七張卡可跨欄拖動、置頂、復原和重做。儲存後重開沿用排列。日期、預算和行程與首頁共用，不寫入版面。"),
        ("bento-start", 1120, 760, 2, "旅程範本", "三欄範本共用展廳的天氣、趨勢、換算和選單。選取折線日期或調整人數，旅費明細和示範換算會一起更新。"),
        ("surfaces", 1120, 760, 2, "材質圖鑑", "同一組原生卡片和開關，對照 12 種材質的輪廓、陰影與表面效果。"),
        ("catalog", 1120, 820, 2, "元件圖鑑", "89 個登錄項目可依應用或遊戲篩選，全部可預覽和複製，共用 63 份原生 Rust 程式。"),
        ("preferences", 1120, 690, 2, "旅程偏好", "三欄表單共用原生套件的搜尋式單選、分段選擇、整數步進器、時間、雙端滑桿、星級、標籤和通知。"),
        ("dashboard", 1120, 760, 2, "空間預約", "獨立專案只直接引用一個套件，透過分欄與卡片組合出選座與預約畫面。"),
        ("records", 760, 720, 2, "紀錄列表", "六個明細按鈕在首屏靠右對齊。五筆可勾選匯出，已取消的印件仍可查閱。"),
        ("cards", 760, 720, 2, "深色卡片", "六張卡片分兩欄，停用的 2414 仍保留明細入口。"),
        ("settings", 760, 720, 2, "設定中心", "獨立視窗與展廳共用原生設定頁。左欄調整工作區與版面，右欄預覽品牌與材質。"),
        ("settings-dark", 760, 720, 2, "深色設定", "18 套色票和 12 種材質。儲存前只調整本次草稿。"),
        ("settings", 340, 400, 2, "窄窗設定", "兩行工具列保持可見，內容改為可捲動的單欄。"),
        ("records", 340, 400, 2, "窄窗紀錄", "摘要、進度和每頁筆數依序排列，向下捲動可查看印件。"),
        ("palette", 340, 400, 2, "快速命令", "清單可垂直捲動，翻頁按鈕和操作提示留在視窗內。"),
        ("confirm", 340, 400, 2, "確認匯出", "選取摘要下方保留取消和匯出檔案兩個入口。"),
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


def build():
    """<summary>重用工程驗收器檢查每一組搭配，所有資料以純文字嵌入，不連網取得資源。</summary>"""
    sys.path.insert(0, str(ROOT / "hosts"))
    from verify_preview import verify_catalog, verify_coverage
    rows = list(records("hosts/evidence/component-coverage.tsv"))
    traces, combinations = verify_coverage(rows)
    verify_catalog((ROOT / "hosts/evidence/catalog-macos-arm64.txt").read_text(encoding="utf-8"))
    document = (ROOT / "hosts/驗收記錄.md").read_text(encoding="utf-8")
    items = [[r["元件識別"], r["名稱"], GROUPS[r["分類"]], HOSTS[r["宿主"]], r["應用流程"],
              r["可重跑操作"], SUPPORT[r["能力推算"]], r["獨立元件驗收"],
              MATERIALS[r["玻璃材質推算"]], LAYERS[r["層級"]], r["核心引擎"], r["規格角色"]] for r in rows]
    date = re.search(r"^\d{4}-\d\d-\d\d(?: 至 \d{4}-\d\d-\d\d)?(?= 在 )", document, re.MULTILINE)
    if not date:
        raise ValueError("缺少取樣日期")
    data = {"date": date[0], "items": items, "tasks": cases(document), "screens": screenshots()}
    source = (HERE / "review.html").read_text(encoding="utf-8")
    if source.count("@@EVIDENCE@@") != 1:
        raise ValueError("模板缺少唯一資料位置")
    payload = json.dumps(data, ensure_ascii=False, separators=(",", ":")).replace("<", "\\u003c")
    output = ROOT / "target/distribution/驗收盤點.html"
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(source.replace("@@EVIDENCE@@", payload), encoding="utf-8")
    print(f"{output}　{traces}/{combinations} 組有應用流程，{len(data['tasks'])} 項原始案例")


if __name__ == "__main__":
    build()
