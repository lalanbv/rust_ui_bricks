"""<summary>以套件功能宣告、五種宿主資料和逐項驗收設計產生離線接入地圖。</summary>"""
import base64
import csv
import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]
HOSTS = ROOT / "hosts"
PLATFORMS = ("Egui", "Iced", "Gtk4", "Gpui", "Tauri")


def metadata(manifest):
    """<summary>只讀取本機套件中繼資料。未啟用的相依和測試相依不算作元件入口。</summary>"""
    data = subprocess.check_output(["cargo", "metadata", "--offline", "--locked", "--no-deps",
                                    "--format-version", "1", "--manifest-path", str(manifest)], cwd=ROOT)
    return {pkg["name"]: pkg["features"] for pkg in json.loads(data)["packages"]}


def rows(path, width):
    """<summary>核對每列欄位數量與空白，禁止缺列後以預設狀態補足。</summary>"""
    with path.open(encoding="utf-8", newline="") as stream:
        reader = csv.reader(stream, delimiter="\t")
        next(reader)
        for row in reader:
            if len(row) != width or not all(item.strip() for item in row):
                raise ValueError(f"資料格式錯誤 {path} 第 {reader.line_num} 行")
            yield row


def catalog():
    """<summary>每個設計情境必須唯一。五種宿主分別保留應用流程、獨立驗收與可單選功能。</summary>"""
    packages = metadata(ROOT / "Cargo.toml")
    features = packages["bricks-components"]
    adapters = metadata(HOSTS / "Cargo.toml")
    adapters.update(metadata(HOSTS / "bricks-tauri/Cargo.toml"))
    plans = {}
    for key, owner, scenario, expected in rows(HOSTS / "元件契約.tsv", 4):
        if key in plans or not re.fullmatch("[a-z][a-z0-9_]*", key):
            raise ValueError(f"重複或無效元件 {key}")
        plans[key] = dict(key=key, owner=owner, scenario=scenario, expected=expected, hosts={})
    if set(plans) != set(features) - {"default", "full", "registry", "bricks-behavior"}:
        raise ValueError("元件功能和驗收設計不符")
    for row in rows(HOSTS / "evidence/component-coverage.tsv", 12):
        key = row[0].removeprefix("bricks.")
        host = row[6]
        plan = plans[key]
        if host not in PLATFORMS or host in plan["hosts"] or not row[0].startswith("bricks."):
            raise ValueError(f"不明或重複的宿主組合 {key} {host}")
        if plan.setdefault("identity", row[1:6]) != row[1:6]:
            raise ValueError(f"宿主使用不同元件定義 {key}")
        manifest = adapters["bricks-" + host.lower()]
        # 原生畫布只負責繪圖，不會引入其他元件。仍要求唯一的核心元件與同名功能對應。
        permitted = {"iced/canvas"} if host == "Iced" else set()
        required = set(manifest.get(key, ())) - permitted
        direct = required == {"bricks-components/" + key}
        plan["hosts"][host] = dict(direct=direct, flow=row[9], step=row[10], audit=row[11])
    for key, plan in plans.items():
        if set(plan["hosts"]) != set(PLATFORMS):
            raise ValueError(f"缺少宿主 {key}")
        # 展開功能間接引入的共用模組，例如何種元件需要刻度、方向或浮層引擎。
        stack = list(features[key])
        deps = set()
        while stack:
            dep = stack.pop()
            if dep in deps:
                continue
            deps.add(dep)
            if dep.startswith("bricks-behavior/"):
                stack.extend("bricks-behavior/" + name for name in packages["bricks-behavior"][dep.split("/")[1]])
        plan["deps"] = sorted(deps)
    return list(plans.values())


def render():
    """<summary>以 JSON 資料區嵌入靜態頁。先轉義 HTML 結束標記，瀏覽器僅以文字節點顯示來源。</summary>"""
    template = (HOSTS / "portable_map.html").read_text(encoding="utf-8")
    for key in ("mark", "mark-dark"):
        png = (ROOT / "assets/logo/native" / (key + ".png")).read_bytes()
        template = template.replace("@@" + key + "@@", base64.b64encode(png).decode("ascii"))
    if template.count("__DATA__") != 1:
        raise ValueError("資料插槽必須唯一")
    data = json.dumps(catalog(), ensure_ascii=False, separators=(",", ":")).replace("<", "\\u003c")
    return template.replace("__DATA__", data).encode("utf-8")


if __name__ == "__main__":
    target = ROOT / "target/portable-kit/元件接入地圖.html"
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(render())
    print(target)
