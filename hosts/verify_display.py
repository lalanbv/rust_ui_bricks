"""<summary>重播原生 egui 視窗並檢查畫布、繪製回覆與逐張影像。此工具不更動實機觀察單。</summary>"""
from hashlib import sha256
import os
from pathlib import Path
import platform
import re
import struct
import subprocess
import sys

import pairs
import verify_support

REPORT = pairs.HERE / "evidence/integrated-macos-arm64/display-egui.tsv"
FIELDS = "主題\t元件\t時點\t像素寬\t像素高\t畫布指紋\t視窗指紋\t最大通道差\t圖片摘要"


def scenarios():
    """<summary>只使用五宿主已核對的同一份情境順序、輸入次數和明暗畫布指紋。</summary>"""
    table = pairs.FILE.read_text(encoding="utf-8")
    pairs.read(table)
    cases = [line.split("\t") for line in table.splitlines()[1:] if line.split("\t")[1] == "Egui"]
    for mode, start in (("light", 3), ("dark", 5)):
        for row in cases:
            yield mode, row[0], row[start:start+2], [row[1], row[0], row[2], *row[start:start+2], *row[7:]]


def png_digest(path, width, height):
    """<summary>原圖尺寸必須取自實際檔頭。拒絕檔案連結、過大或截斷的圖片。</summary>"""
    if path.resolve() != path or not path.is_file() or path.stat().st_size > 8_000_000:
        raise ValueError(f"讀回影像缺失或路徑不符 {path.name}")
    data = path.read_bytes()
    if (not data.startswith(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR" + struct.pack(">II", width, height) + b"\x08\x06")
            or not data.endswith(b"IEND\xaeB`\x82")):
        raise ValueError(f"視窗圖片尺寸或格式不符 {path.name}")
    return sha256(data).hexdigest()


def verify(report, directory=None, *, build=None):
    """<summary>離線核對逐筆結果，提供原圖時另逐一讀檔。不得把共用畫布的雜湊當成兩倍視窗回覆。</summary>"""
    lines = report.splitlines()
    if len(lines) != 358 or lines[1] != FIELDS:
        raise ValueError("讀回結果不足或有重複項")
    owner, version, backend, system, stamp, binary, compiler = lines[0].split("\t")
    if ((owner, version, backend) != ("Egui", verify_support.VERSIONS["Egui"], "glow")
            or not system.strip() or not compiler.startswith("rustc ")
            or not all(re.fullmatch("[0-9a-f]{64}", s) for s in (stamp, binary))
            or (build is not None and stamp != build)):
        raise ValueError("視窗版本、繪製後端或執行檔識別錯誤")
    dimensions, seen, images, maximum = set(), {}, {}, 0
    rows = iter(lines[2:])
    for mode, key, hashes, _ in scenarios():
        for phase, expected in zip(("before", "after"), hashes):
            tone, item, state, width, height, source, result, diff, digest = next(rows).split("\t")
            if (tone, item, state, source) != (mode, key, phase, expected):
                raise ValueError(f"視窗情境、時點或畫布不符 {key} {phase}")
            if ((width, height) not in {("560", "620"), ("1120", "1240")} or diff not in {"0","1","2"}
                    or not re.fullmatch("[0-9a-f]{16}", result) or not re.fullmatch("[0-9a-f]{64}", digest)
                    or (width == "1120" and source == result)):
                raise ValueError(f"視窗尺寸、差異或影像識別異常 {key}")
            dimensions.add((width, height))
            maximum = max(maximum, int(diff))
            if result in seen.setdefault(key, set()) or digest in images.setdefault(key, set()):
                raise ValueError(f"重複使用同一張讀回影像 {key}")
            seen[key].add(result)
            images[key].add(digest)
            if directory is not None:
                path = directory / mode / f"{key}-{phase}.png"
                if png_digest(path, int(width), int(height)) != digest:
                    raise ValueError(f"實際視窗圖片摘要不符 {path.name}")
    if len(dimensions) != 1 or len(seen) != 89:
        raise ValueError("兩次重播必須使用同一視窗尺寸並包含全部元件")
    width, height = dimensions.pop()
    return f"egui 視窗讀回 89 項、356 張，{width} × {height}，最大通道差 {maximum}/255"


def capture(executable, directory):
    """<summary>只寫入新目錄。兩個視窗都正常退出，且回覆、腳本和原圖全部通過後才建立報告。</summary>"""
    directory.mkdir()
    stamp = verify_support.fingerprint()
    binary = sha256(executable.read_bytes()).hexdigest()
    system = " ".join(("macOS", platform.mac_ver()[0], platform.machine())) if sys.platform == "darwin" else platform.platform()
    compiler = subprocess.check_output(["rustc", "--version"], text=True).strip()
    lines = ["\t".join(("Egui", verify_support.VERSIONS["Egui"], "glow", system, stamp, binary, compiler)), FIELDS]
    for theme in ("light", "dark"):
        out = directory / theme
        out.mkdir()
        env = os.environ.copy()
        env.pop("BRICKS_SNAPSHOTS", None)
        env.pop("BRICKS_DARK", None)
        if theme == "dark":
            env["BRICKS_DARK"] = "1"
        env["BRICKS_EGUI_READBACK"] = str(out)
        result = subprocess.run([executable], cwd=pairs.HERE.parent, env=env, encoding="utf-8",
                                stdout=subprocess.PIPE, check=True, timeout=300)
        rows = [s.split("\t") for s in result.stdout.splitlines() if s.startswith(("BRICKS\t", "DISPLAY\t"))]
        if len(rows) != 267:
            raise ValueError(f"{theme} 視窗提前退出或回覆次數錯誤")
        observed = iter(rows)
        for mode, key, hashes, expected in scenarios():
            if mode != theme:
                continue
            for phase, source in zip(("before", "after"), hashes):
                record = next(observed)
                if record[:3] != ["DISPLAY", key, phase] or len(record) != 8 or record[5] != source:
                    raise ValueError(f"原生讀回識別不符 {key}")
                digest = png_digest(out / f"{key}-{phase}.png", int(record[3]), int(record[4]))
                lines.append("\t".join([mode, *record[1:], digest]))
            if next(observed) != ["BRICKS", *expected]:
                raise ValueError(f"視窗沒有確認相同的輸入、操作及判定 {key}")
        print(f"{theme} 完成 178 張視窗讀回", flush=True)
    if sha256(executable.read_bytes()).hexdigest() != binary:
        raise ValueError("重播期間執行檔改變")
    report = "\n".join(lines) + "\n"
    message = verify(report, directory, build=verify_support.fingerprint())
    with (directory / REPORT.name).open("x", encoding="utf-8") as output:
        output.write(report)
    print(message)


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--verify":
        folder = Path(sys.argv[2]).resolve(strict=True)
        print(verify((folder / REPORT.name).read_text(encoding="utf-8"), folder, build=verify_support.fingerprint()))
    elif len(sys.argv) == 3:
        capture(Path(sys.argv[1]).resolve(strict=True), Path(sys.argv[2]).absolute())
    else:
        raise SystemExit("用法 python3 -B hosts/verify_display.py {執行檔 新目錄 | --verify 已留存目錄}")
