"""逐筆重建預定到達、輸入鏈與分派順序。正常、突發及暫停消費的負載分開統計。"""
import csv
import sys
from pathlib import Path

FRAME_NS = 16_670_000


def read(path):
    """<summary>讀取整數奈秒欄位，缺列和非數字資料不容錯。</summary>"""
    with path.open(encoding="utf-8", newline="") as stream:
        return [{key: value if key in ("group", "status") else int(value)
                 for key, value in row.items()} for row in csv.DictReader(stream)]


def stats(label, values, frame=False):
    """<summary>按上取整的序數報告，不做內插，也不排除最慢樣本。</summary>"""
    ordered = sorted(values)
    count = len(ordered)
    if not count or ordered[0] < 0:
        raise ValueError(f"{label} 無樣本或時鐘倒退")
    quantiles = [ordered[(count * pct + 99) // 100 - 1] for pct in (50, 95, 99, 100)]
    print(f"{label} n={count} p50/p95/p99/max(ns)={'/'.join(map(str,quantiles))}", end="")
    if frame:
        over = sum(value > FRAME_NS for value in values)
        print(f" 超過 16.67 ms 共 {over}/{count} ({over/count:.3%})", end="")
    print()
    return quantiles[2]


def verify(directory, quick=False):
    """<summary>獨立核對每筆預定時刻與目標，檢出遺失、重複、拒絕及超時。</summary>"""
    events = read(directory / "events.csv")
    frames = read(directory / "frames.csv")
    load = read(directory / "overload.csv")
    pos, offset, slow = 0, 0, False
    if any(a["after_ns"] > b["before_ns"] for a, b in zip(frames, frames[1:])):
        raise ValueError("繪製時鐘順序錯誤")
    if not frames or frames[-1]["after_ns"] < events[-1]["dispatch_ns"]:
        raise ValueError("缺少最後一輪繪製")
    plan = [("warm", 12, 32, 60), ("normal", 60 if quick else 10800, 1, 60),
            ("burst", 10 if quick else 320, 32, 10)]
    for group, batches, width, rate in plan:
        rows = events[pos:pos + batches * width]
        if len(rows) != batches * width:
            raise ValueError(f"{group} 樣本不足")
        rejects = sum(e["status"] != "dispatched" for e in rows)
        print(f"{group} 送入 {len(rows)} 筆，未交付 {rejects} 筆")
        for i, e in enumerate(rows):
            batch, j = divmod(i, width)
            seed = 1 + batch % 100
            target = (seed * 17 + batch // 100 * 7 + j * (2 * ((seed * 13 + batch // 100) % 16) + 1)) % 32
            planned = offset + batch * 1_000_000_000 // rate
            if (e["group"], e["seed"], e["target"], e["due_ns"]) != (group, seed, target, planned):
                raise ValueError(f"第 {pos+1} 筆計畫不符")
            if e["status"] != "dispatched" or e["request"] != pos+1:
                raise ValueError(f"第 {pos+1} 筆遺失、拒絕或重複")
            if not planned <= e["enter_ns"] <= e["queued_ns"] <= e["dispatch_ns"]:
                raise ValueError(f"第 {pos+1} 筆時鐘順序錯誤")
            if pos and events[pos-1]["dispatch_ns"] > e["dispatch_ns"]:
                raise ValueError(f"第 {pos+1} 筆分派錯序")
            pos += 1
        start = offset
        offset += batches * 1_000_000_000 // rate
        if group == "warm":
            continue
        if not quick and (len({e["seed"] for e in rows}) != 100 or len(rows) < 10000):
            raise ValueError("種子或有效樣本不足")
        p99 = stats("訊號進入至分派", [e["dispatch_ns"] - e["enter_ns"] for e in rows])
        slow |= group == "normal" and p99 > 2_000_000
        for name, first, last in [("到達偏差", "due", "enter"), ("捕捉及入列", "enter", "queued"),
                                  ("排隊至分派", "queued", "dispatch"), ("預定至分派", "due", "dispatch")]:
            stats(name, [e[last+"_ns"] - e[first+"_ns"] for e in rows])
        paints = [e for e in frames if start <= e["before_ns"] < offset]
        stats("繪製開始至回呼", [e["after_ns"] - e["before_ns"] for e in paints], True)
        # 只計正常 60 筆每秒，突發之間本來就有 100 ms 的空檔。
        if group == "normal":
            stats("相鄰繪製完成間隔", [b["after_ns"]-a["after_ns"] for a, b in zip(paints, paints[1:])], True)
    if len(events) != pos or len(load) != 993:
        raise ValueError("多餘或缺少樣本")
    close, recovered = load[0]["close_ns"], load[0]["recovered_ns"]
    for index, row in enumerate(load, 1):
        if (row["sequence"], row["close_ns"], row["recovered_ns"]) != (index, close, recovered):
            raise ValueError("過載序號或關閉時刻不符")
        if not row["enter_ns"] <= row["queued_ns"] <= close <= recovered:
            raise ValueError("過載時刻錯序")
        if index < 993:
            if row["status"] != "dispatched" or not close <= row["dispatch_ns"] <= recovered:
                raise ValueError("已接受的過載工作未完成")
            if index > 1 and row["dispatch_ns"] < load[index-2]["dispatch_ns"]:
                raise ValueError("過載分派錯序")
        elif row["status"] != "full" or row["dispatch_ns"]:
            raise ValueError("第 993 筆未明確拒絕")
    stats("過載等待", [e["dispatch_ns"]-e["enter_ns"] for e in load[:-1]])
    print(f"過載拒絕 1/993，關閉到重建並交付 {recovered-close} ns")
    if quick:
        print("短程診斷，不能用作正式統計")
    elif slow:
        raise ValueError("正常負載訊號至分派的第 99 百分位超過 2 ms")


if __name__ == "__main__":
    verify(Path(sys.argv[1]), "--quick" in sys.argv[2:])
