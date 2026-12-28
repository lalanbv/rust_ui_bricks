"""<summary>依序開啟五個驗收視窗，收齊明暗兩組實測結果後才更新覆蓋表。</summary>"""
from hashlib import sha256
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
HOSTS = {"Egui": "egui", "Gtk4": "gtk", "Iced": "iced", "Gpui": "gpui", "Tauri": "tauri"}
CASES = HERE / "rust-ui-bricks/src/cases.tsv"
FILE = HERE / "evidence/bricks-pairs.tsv"
CANVAS_PROOF = FILE.with_name("bricks-canvases.txt")
HEADER = "元件識別\t宿主\t輸入數\t淺色起始\t淺色完成\t深色起始\t深色完成\t操作\t判定"


def cases():
    """<summary>逐列收取公開元件鍵、操作劇本與預期結果，禁止重複列。</summary>"""
    table = {}
    for line in CASES.read_text(encoding="utf-8").splitlines():
        key, script, expected = line.split("\t")
        if not script or not expected or "bricks." + key in table:
            raise ValueError(f"無效情境 {key}")
        table["bricks." + key] = (script, expected)
    if len(table) != 89:
        raise ValueError("登錄數量已變動，需重新核對")
    return table


def read(text):
    """<summary>比對元件次序、宿主、輸入數、完整判定和四張畫布的指紋。</summary>"""
    lines = text.splitlines()
    if not lines or lines.pop(0) != HEADER:
        raise ValueError("配對證據欄位錯誤")
    result = {}
    for key, scenario in cases().items():
        reference = None
        for host in HOSTS:
            if not lines:
                raise ValueError(f"缺少 {key} {host}")
            name, owner, count, a, b, c, d, act, check = lines.pop(0).split("\t")
            if (key, host, *scenario) != (name, owner, act, check) or int(count) < 1:
                raise ValueError(f"事件或劇本不符 {key} {host}")
            if len({a,b,c,d}) != 4 or not all(re.fullmatch("[a-f0-9]{16}", x) for x in (a,b,c,d)):
                raise ValueError(f"操作或明暗畫面未改變 {key} {host}")
            actual = (count, a, b, c, d)
            if reference and reference != actual:
                raise ValueError(f"跨宿主畫布或事件數不符 {key} {host} {actual} {reference}")
            reference = actual
            result[key, host] = f"共用畫布 · {act} → {check}"
    if lines:
        raise ValueError("出現多餘紀錄")
    return result


def canvas_images(directory):
    """<summary>按情境與明暗、操作前後的固定次序讀取原始擷取。畫布名稱一律從本機劇本取得。</summary>"""
    root = Path(directory).resolve(strict=True)
    result = {}
    for key in cases():
        images = []
        for mode in ("light", "dark"):
            for phase in ("before", "after"):
                path = root / mode / (key + "-" + phase + ".png")
                if path.resolve() != path or not path.is_file() or path.stat().st_size > 2_000_000:
                    raise ValueError(f"缺少或無效的畫布 {path}")
                images.append(path.read_bytes())
        result[key] = images
    return result


def canvas_proof(table, images):
    """<summary>綁定同次配對表及有順序的 356 份圖片。逐檔用固定長度摘要分隔，避免交換操作前後的圖仍通過。</summary>"""
    read(table)
    keys = cases()
    if images.keys() != keys.keys():
        raise ValueError("畫布清單與情境不符")
    digest = sha256(table.encode("utf-8"))
    for key in keys:
        if len(images[key]) != 4:
            raise ValueError(f"明暗畫布缺漏 {key}")
        for png in images[key]:
            if (len(png) > 2_000_000 or not png.startswith(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR")
                    or png[16:26] != bytes.fromhex("000002300000026c0806")
                    or not png.endswith(b"IEND\xaeB\x60\x82")):
                raise ValueError(f"畫布規格不符 {key}")
            digest.update(sha256(png).digest())
    return digest.hexdigest() + "\n"


def run(directory, dark, host, binary, shots):
    """<summary>逐一等待視窗正常退出，已收到部分輸出的逾時視窗也不得通過。</summary>"""
    env = os.environ.copy()
    env.pop("BRICKS_DARK", None)
    env.pop("BRICKS_SNAPSHOTS", None)
    for backend in HOSTS:
        env.pop(f"BRICKS_{backend.upper()}_READBACK", None)
    if env.get("BRICKS_TEST_LIBS"):
        env["DYLD_LIBRARY_PATH"] = env["BRICKS_TEST_LIBS"]
    if dark:
        env["BRICKS_DARK"] = "1"
    tone = "dark" if dark else "light"
    if shots and host == "Egui":
        path = Path(shots).resolve() / tone
        path.mkdir(parents=True)
        env["BRICKS_SNAPSHOTS"] = str(path)
    try:
        done = subprocess.run([directory / ("pair_" + binary)], cwd=HERE.parent, env=env, check=True,
                              encoding="utf-8", stdout=subprocess.PIPE, timeout=120)
    except subprocess.TimeoutExpired as error:
        received = (error.stdout or b"").decode("utf-8", errors="replace")
        completed = [row.split("\t")[2] for row in received.splitlines()
                     if row.startswith("BRICKS\t") and row.count("\t") == 7]
        last = completed[-1] if completed else "尚無"
        raise ValueError(f"{host} {tone} 逾時，已回報 {len(completed)} 項，最後為 {last}") from error
    output = {}
    for line in done.stdout.splitlines():
        if not line.startswith("BRICKS\t"):
            continue
        _, owner, key, count, before, after, script, check = line.split("\t")
        if host != owner or key in output:
            raise ValueError(f"重複或錯誤宿主 {owner} {key}")
        output[key] = (count, before, after, script, check)
    if list(output) != list(cases()):
        raise ValueError(f"{host} {tone} 不完整或次序不符")
    print(f"{host} {tone} 通過 {len(output)} 項", flush=True)
    return output


def main():
    """<summary>驗收期間先保留上一份完整證據，全部通過才分別置換兩張表。</summary>"""
    directory = Path(sys.argv[1]).resolve()
    shots = os.environ.get("BRICKS_SNAPSHOTS")
    data = {(dark, host): run(directory, dark, host, binary, shots)
            for dark in (False, True) for host, binary in HOSTS.items()}
    lines = [HEADER]
    for key, (script, check) in cases().items():
        for host in HOSTS:
            light, dark = data[False,host][key], data[True,host][key]
            for observed in (light, dark):
                if (observed[0], *observed[3:]) != (light[0], script, check):
                    raise ValueError(f"明暗事件不符 {key} {host}")
            lines.append("\t".join([key, host, *light[:3], *dark[1:3], script, check]))
    text = "\n".join(lines) + "\n"
    proof = read(text)
    with TemporaryDirectory(dir=FILE.parent) as tmp:
        report = Path(tmp) / FILE.name
        report.write_text(text, encoding="utf-8")
        coverage = Path(tmp) / "component-coverage.tsv"
        with coverage.open("w", encoding="utf-8") as out:
            subprocess.run(["cargo", "run", "--locked", "-q", "-p", "bricks-testkit", "--example",
                            "component_coverage", "--", report], cwd=HERE.parent, stdout=out, check=True)
        if len(coverage.read_text(encoding="utf-8").splitlines()) != len(proof)+1:
            raise ValueError("覆蓋表不完整")
        if shots:
            receipt = Path(tmp) / CANVAS_PROOF.name
            receipt.write_text(canvas_proof(text, canvas_images(shots)), encoding="ascii")
        report.replace(FILE)
        coverage.replace(FILE.parent / coverage.name)
        if shots:
            receipt.replace(CANVAS_PROOF)
    print(f"通過 {len(proof)} 組，明暗合計 {len(proof)*2} 次。指紋取自交給宿主的共用 Rust 畫布。")


if __name__ == "__main__":
    main()
