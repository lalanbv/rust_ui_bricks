"""<summary>從逐輪原始記錄重算雙窗進度、拒絕數、恢復時間與清理順序。</summary>"""
import csv
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parent / "evidence/gtk4-pressure-macos-arm64"
HEADER = "route phase turn frames pending rejected text cleanup delivered workers hosts abandoned ns".split()


def inspect_rows(text):
    """<summary>兩條路徑都要有一百輪受阻、四批恢復和一次結案。畫格只認單調前進。</summary>"""
    rows = list(csv.reader(text.splitlines(), strict=True))
    if len(rows) != 211 or rows[0] != HEADER:
        raise ValueError("壓力紀錄欄位或筆數錯誤")
    result = []
    for offset, route in ((1, "complete"), (106, "cancel")):
        previous_frame = 0
        elapsed = 0
        for stage, row in enumerate(rows[offset:offset+105], 1):
            if len(row) != len(HEADER) or any(not re.fullmatch(r"0|[1-9][0-9]{0,19}", s) for s in row[2:]):
                raise ValueError(f"欄位錯誤 {route} 第 {stage} 筆")
            turn, frames, *values, ns = map(int, row[2:])
            if stage <= 100:
                phase = "hold"
                index = stage
                pending = min(128, stage * 64)
                expected = [pending, stage * 64 - pending, 32, 32, 1 + stage, 1, 2, 0]
                if frames <= previous_frame or ns == 0:
                    raise ValueError(f"重繪未前進 {route} 第 {stage} 輪")
                previous_frame = frames
            else:
                phase = "closed" if stage == 105 else "drain"
                index = 0 if stage == 105 else stage - 100
                remaining = max(0, 128 - 32 * (stage - 100))
                worker = int(stage < 105)
                expected = [remaining, 0, 0, 0, 229 - remaining, worker, worker * int(route == "complete"), 0]
                if frames or ns <= elapsed:
                    raise ValueError(f"恢復耗時或畫格錯誤 {route} 第 {stage} 筆")
                elapsed = ns
                if stage == 104:
                    result.append(ns)
            if row[:2] != [route, phase] or turn != index or values != expected:
                raise ValueError(f"順序、交付或清理數錯誤 {route} 第 {stage} 筆")
    return tuple(result)


def verify(directory=ROOT):
    """<summary>三次實測不能複製同一條時間序列，也不允許額外檔案混入。</summary>"""
    files = [directory / f"run-{i}.csv" for i in range(1, 4)]
    if sorted(directory.iterdir()) != files or any(p.is_symlink() or not p.is_file() for p in files):
        raise ValueError("雙視窗壓力資料缺漏或多出檔案")
    source = [p.read_text(encoding="utf-8") for p in files]
    if len(set(source)) != len(source):
        raise ValueError("雙視窗壓力資料重複")
    recovery = [ns for text in source for ns in inspect_rows(text)]
    print(f"雙視窗 6 條流程各 100 輪，累計 1,374 筆全數交付，四批排空 {min(recovery)} 至 {max(recovery)} 奈秒")


if __name__ == "__main__":
    if len(sys.argv) == 1:
        verify()
    elif len(sys.argv) == 2:
        print("完成與取消排空耗時（奈秒）", inspect_rows(Path(sys.argv[1]).read_text(encoding="utf-8")))
    else:
        raise SystemExit("用法 python3 -B hosts/verify_pressure.py [單次紀錄.csv]")
