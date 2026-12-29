"""<summary>比對兩輪原生圖檔、字形行框與輔助節點。索引僅引用實際存在且尺寸相符的畫面。</summary>"""
import argparse
import csv
import itertools
import json
from pathlib import Path
import struct

ROOT = Path(__file__).resolve().parent / "previews" / "inspection"
PREV = ROOT.parent / "appearance"
WIDTHS = (320, 360, 390, 535, 536, 599, 600, 759, 760, 815, 816, 999, 1000, 1180, 1920)
FIELDS = ("文字行", "排版省略", "水平裁切", "垂直裁切", "文字交疊候選", "操作交疊候選", "末行或操作距底", "操作水平越界")


def measure(rows, width, height):
    """<summary>按可見行框估計交疊。保留被對話框遮住的背景和固定列候選，交由輸入重播與人工核對。</summary>"""
    seen = []
    lines = short = cut = vertical = overlap = hit = outside = 0
    bottom = 0
    for row in rows:
        kind = row[3]
        if kind == "box":
            continue
        x, y, right, end, l, t, r, b = map(float, row[4:12])
        text = kind in ("line", "elided")
        bottom = max(bottom, b)
        if text:
            lines += 1
            short += kind == "elided"
            cut += l - x > 1.5 or right - r > 1.5
            vertical += t - y > 3 or end - b > 3
        else:
            outside += x < -1.5 or right > width + 1.5
        if b - t < 6:
            continue
        for prior, left, top, a, d in seen:
            if text != prior:
                continue
            dx, dy = min(r, a) - max(l, left), min(b, d) - max(t, top)
            if dx <= 1 or dy < min(b - t, d - top) * 0.47:
                continue
            if text:
                overlap += 1
            # 輔助樹包含整張卡片及內部操作。排除幾乎完全包含的巢狀範圍。
            elif dx > 3 and dy > 3 and dx * dy < 0.98 * min((r - l) * (b - t), (a - left) * (d - top)):
                hit += 1
        seen.append((text, l, t, r, b))
    return [lines, short, cut, vertical, overlap, hit, round(height - bottom), outside]


def scan(folder):
    """<summary>每個場景按邏輯尺寸分開量測。兩倍像素的原圖沿用原生點座標。</summary>"""
    output = {}
    with (folder / "geometry.tsv").open(encoding="utf-8") as stream:
        data = csv.reader(stream, delimiter="\t", quoting=csv.QUOTE_NONE)
        for (key, w, h), group in itertools.groupby(data, lambda row: row[:3]):
            item = (key, int(w), int(h))
            if item in output:
                raise ValueError(f"{folder} 有重複場景 {item}")
            output[item] = measure(group, int(w), int(h))
    return output


def save(name, rows):
    """<summary>前後欄成對排列，方便試算表直接篩選橫向裁切與需要查看原圖的候選。</summary>"""
    with (ROOT / name).open("w", encoding="utf-8", newline="") as stream:
        writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
        writer.writerow(["場景", "寬", "高", "圖檔不同"] + [k + v for k in FIELDS for v in ("前", "後")])
        writer.writerows(rows)
    print(name, len(rows), dict(zip(FIELDS, [tuple(map(sum, zip(*(r[i:i+2] for r in rows))))
                                             for i in range(4, len(rows[0]), 2)])))


def pair(key, different, old, new):
    """<summary>以同一場景與視窗尺寸為比較基準，不用字串中的省略號推測排版器行為。</summary>"""
    return [*key, different, *itertools.chain.from_iterable(zip(old[key], new[key]))]


def store(path, data):
    """<summary>只複製本輪新增或變動的原圖，避免再編碼和修改前次交付。</summary>"""
    dest = ROOT / path
    dest.parent.mkdir(exist_ok=True, parents=True)
    dest.write_bytes(data)
    return path


def compare(view, previous, current, filename, target):
    """<summary>同時核對前後檔頭及前次存檔，原圖相同便沿用前次位址。</summary>"""
    before, after = previous.read_bytes(), current.read_bytes()
    for data in (before, after):
        if data[:8] != b"\x89PNG\r\n\x1a\n" or struct.unpack(">II", data[16:24]) != (view["width"], view["height"]):
            raise ValueError(f"圖檔或尺寸不符 {filename}")
    if target == "points":
        view["before"] = store("baseline/" + filename, before)
    else:
        if before != (PREV / view["after"]).read_bytes():
            raise ValueError(f"本輪基準與前次存檔不一致 {filename}")
        view["before"] = "../appearance/" + view["after"]
    view["after"] = view["before"] if before == after else store(target + "/" + filename, after)
    return before != after


def verify_resize(folder):
    """<summary>僅憑本次換窗結果即可檢查回歸。以已登錄清單為下限，新增的範例同樣須覆蓋全部寬度。</summary>"""
    with (folder / "index.tsv").open(encoding="utf-8") as stream:
        entries = list(csv.DictReader(stream, delimiter="\t"))
    scenes = json.loads((PREV / "index.js").read_text(encoding="utf-8").split("=", 1)[1].strip()[:-1])
    keys = {s["key"] for s in scenes if len(s["views"]) == 4}
    keys.update(r["key"] for r in entries)
    expected = {(f"{key}-{theme}", w, 420 if w in (600, 1180) else 844)
                for key in keys for theme in ("light", "dark") for w in WIDTHS}
    measured = scan(folder)
    captured = {(r["key"] + "-" + r["theme"], int(r["width"]), int(r["height"])) for r in entries}
    if captured != expected or len(entries) != len(expected) or measured.keys() != expected:
        missing = sorted((expected - captured) | (expected - measured.keys()))
        raise ValueError(f"換窗清單或量測不完整，檢查重複紀錄和缺少項目 {missing[:5]}")
    issues = [(k, stats[1], stats[2], stats[-1]) for k, stats in measured.items()
              if stats[1] or stats[2] or stats[-1]]
    controls = [(r["key"], r["width"], r["findings"]) for r in entries if int(r["outside"])]
    if issues or controls:
        raise ValueError(f"場景、排版省略、水平裁切、可見操作越界 {issues[:10]}，"
                         f"完整輔助樹越界 {controls[:10]}")
    print(f"{len(measured)} 次換窗，{sum(v[0] for v in measured.values())} 行文字，未發現省略或水平越界")
    return measured


def build(base):
    """<summary>從工作區的兩輪量測建立寬窄窗、固定劇本、額外尺寸和連續換窗的離線證據。</summary>"""
    ROOT.mkdir(exist_ok=True, parents=True)
    scenes = json.loads((PREV / "index.js").read_text(encoding="utf-8").split("=", 1)[1].strip()[:-1])
    a, b = scan(base / "sizes-before"), verify_resize(base / "resize")
    if a.keys() != b.keys():
        raise ValueError("兩輪換窗範圍不同")
    save("resizing.tsv", [pair(k, "", a, b) for k in sorted(b)])
    extra = {}
    with (base / "points/index.tsv").open(encoding="utf-8") as stream:
        for row in csv.DictReader(stream, delimiter="\t"):
            key = "point-" + row["key"]
            w, h = int(row["width"]), int(row["height"])
            scene = extra.setdefault(key, dict(key=key, label=f"{row['label']} · {w}", group="臨界尺寸", views=[]))
            scene["views"].append(dict(width=w, height=h, theme=row["theme"], scale=1))
    if len(extra) != 10 or any({v["theme"] for v in s["views"]} != {"light", "dark"} for s in extra.values()):
        raise ValueError("額外尺寸缺少場景或主題")
    scenes.extend(extra.values())
    sources = {"after": ("base", "final"), "points": ("old-points", "points"),
               "search": ("orig-search", "final-search"), "scenes": ("orig-scenes", "final-scenes")}
    metrics = {k: (scan(base / left), scan(base / right)) for k, (left, right) in sources.items()}
    audit = []
    for s in scenes:
        for v in s["views"]:
            w, h = v["width"] // v["scale"], v["height"] // v["scale"]
            if s["group"] == "操作劇本":
                filename = Path(v["after"]).name
                slug = Path(filename).stem
                target = "search" if v["scale"] == 2 else "scenes"
            else:
                target = "points" if s["key"] in extra else "after"
                slug = s["key"].removeprefix("point-") + "-" + v["theme"]
                filename = f"{slug}-{w}.png"
            left, right = sources[target]
            previous = base / ("before" if target == "after" else left) / filename
            changed = compare(v, previous, base / right / filename, filename, target)
            key = (slug, w, h)
            old, new = metrics[target]
            audit.append(pair(key, int(changed), old, new))
            v["short"] = [old[key][1], new[key][1]]
            v["cut"] = [old[key][2], new[key][2]]
            del old[key], new[key]
    if len(audit) != 696 or any(x or y for x, y in metrics.values()):
        raise ValueError("圖檔與量測無法逐一配對")
    save("audit.tsv", audit)
    data = json.dumps(scenes, ensure_ascii=False, separators=(",", ":"))
    (ROOT / "index.js").write_text("const scenes=" + data + ";\n", encoding="utf-8")
    print(f"{len(scenes)} 項，圖檔變化 {sum(row[3] for row in audit)} 組")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="確認目前換窗結果，或以兩輪資料建立前後對照")
    parser.add_argument("folder", type=Path, help="單次換窗目錄，或包含兩輪擷取的根目錄")
    parser.add_argument("--check", action="store_true", help="只檢查單次換窗，不寫入任何檔案")
    args = parser.parse_args()
    if args.check:
        verify_resize(args.folder)
    else:
        build(args.folder)
