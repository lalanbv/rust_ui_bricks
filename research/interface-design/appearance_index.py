"""<summary>從兩次原生擷取和操作劇本建立離線索引。只讀影像檔頭和位元組，不修改畫面。</summary>"""
import csv
import json
from pathlib import Path
import struct

ROOT = Path(__file__).resolve().parent / "previews" / "appearance"
STEPS = {
    "scope": "圖鑑未找到輪播", "compact": "窄窗搜尋與放寬條件", "flights": "航班選取",
    "blocked": "直飛條件無結果", "recovered": "保留原選取並找回航班",
    "settings-scope": "設定範圍無結果", "settings-result": "保留草稿跨區搜尋",
    "records-scope": "篩選隱藏選取", "records-result": "移除日期後找回紀錄",
    "remote-available": "時段查詢完成", "remote-confirm": "確認前核對",
    "remote-wait": "等待新結果", "remote-retry": "離線與重試",
    "remote-receipt": "成功收據", "remote-booked": "預約後重新查詢", "remote-compact": "窄窗檢視收據"
}


def read_run(phase):
    """<summary>以場景、明暗與寬度作為唯一鍵，拒絕重複、遺漏及未列案的圖檔。</summary>"""
    output = {}
    with (ROOT / phase / "index.tsv").open(encoding="utf-8") as stream:
        for row in csv.DictReader(stream, delimiter="\t"):
            key = (row["key"], row["theme"], int(row["width"]))
            if key in output:
                raise ValueError(f"重複的畫面 {key}")
            if phase == "after" and int(row["outside"]):
                raise ValueError(f"配對畫面控制項越界 {key} {row['findings']}")
            output[key] = (row["label"], row["group"], int(row["height"]))
    expected = {f"{k}-{theme}-{w}.png" for k, theme, w in output}
    if expected != {p.name for p in (ROOT / phase).glob("*.png")}:
        raise ValueError(f"{phase} 的檔名和清單不一致")
    return output


def check(before, after):
    """<summary>直接核對原生檔頭。回傳是否逐位元相同，供審閱者區分無視覺改變的案例。</summary>"""
    left = (ROOT / before).read_bytes()
    right = (ROOT / after).read_bytes()
    if any(data[:8] != b"\x89PNG\r\n\x1a\n" for data in (left, right)) or left[16:24] != right[16:24]:
        raise ValueError(f"前後檔案格式或尺寸不符 {before}")
    return (*struct.unpack(">II", left[16:24]), left == right)


def build():
    """<summary>將同一項目的四種檢視和固定劇本分開索引，支援直接在檔案系統開啟預覽。</summary>"""
    before, after = map(read_run, ("before", "after"))
    if before != after:
        raise ValueError("場景、標題、分組或尺寸未配對")
    scenes = {}
    unchanged = []
    for (key, theme, width), (label, group, height) in after.items():
        name = f"{key}-{theme}-{width}.png"
        w, h, same = check("before/" + name, "after/" + name)
        if (width, height) != (w, h):
            raise ValueError(name)
        if same:
            unchanged.append(name)
        scene = scenes.setdefault(key, dict(key=key, label=label, group=group, views=[]))
        if (label, group) != (scene["label"], scene["group"]):
            raise ValueError(f"名稱不一致 {key}")
        scene["views"].append(dict(theme=theme, width=w, height=h, scale=1,
                                   before="before/" + name, after="after/" + name))
    for key, item in scenes.items():
        widths = {660, 390} if key.startswith("bricks.") else {1180, 390}
        if {(v["theme"], v["width"]) for v in item["views"]} != {
                (mode, width) for mode in ("light", "dark") for width in widths}:
            raise ValueError(f"缺少明暗或寬度 {key}")
    if {path.stem for path in (ROOT / "steps").glob("*.png")} != set(STEPS):
        raise ValueError("操作劇本圖檔與原始清單不一致")
    for slug, label in STEPS.items():
        search = not slug.startswith(("remote-", "settings-", "records-"))
        old = "../native-" + ("search" if search else "scenes") + "/" + slug + ".png"
        new = "steps/" + slug + ".png"
        w, h, same = check(old, new)
        if same:
            unchanged.append(slug)
        key = "step-" + slug
        theme = "dark" if slug.endswith("compact") else "light"
        scenes[key] = dict(key=key, label=label, group="操作劇本", views=[
            dict(width=w, height=h, scale=2 if search else 1, theme=theme, before=old, after=new)])
    with (ROOT / "resizing.tsv").open(encoding="utf-8") as stream:
        sizes = list(csv.DictReader(stream, delimiter="\t"))
    plan = {(key, theme, w) for key, scene in scenes.items() if len(scene["views"]) == 4
            for theme in ("light", "dark")
            for w in (320,360,390,535,536,599,600,759,760,815,816,999,1000,1180,1920)}
    if len(plan) != len(sizes) or plan != {(r["key"],r["theme"],int(r["width"])) for r in sizes}:
        raise ValueError("換窗紀錄未完整覆蓋兩種主題和十五個寬度")
    if any(int(r["height"]) != (420 if int(r["width"]) in (600, 1180) else 844) for r in sizes):
        raise ValueError("換窗紀錄缺少低視窗或高度與擷取程式不一致")
    issues = [r for r in sizes if int(r["outside"])]
    if issues:
        raise ValueError(f"請檢查超出視窗的控制項 {issues[:5]}")
    data = json.dumps(list(scenes.values()), ensure_ascii=False, separators=(",", ":"))
    (ROOT / "index.js").write_text("const scenes=" + data + ";\n", encoding="utf-8")
    count = sum(len(v["views"]) for v in scenes.values())
    print(f"{len(scenes)} 個項目，{count} 組同尺寸畫面，{len(sizes)} 次換窗，未改變 {unchanged}")


if __name__ == "__main__":
    build()
