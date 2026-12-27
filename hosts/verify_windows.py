"""檢查 GTK4 逐輪資源證據，分開報告 Rust 配置差及平台常駐頁。"""
import csv
from pathlib import Path
from statistics import median
import sys


def verify(path, *, classes=None):
    """<summary>含一筆預熱基準與一千筆可追溯終態，缺列或超限即失敗。</summary>"""
    with path.open(encoding="utf-8", newline="") as stream:
        reader = csv.DictReader(stream)
        required = ("cycle,paint_callbacks,save,late_rejected,subscriptions,live_widgets,live_rust_bytes,"
                    "delta_rust_bytes,rss_kib,elapsed_us,close_count,route,close_generation,last_pending,"
                    "transferred,accepted,callbacks,delivered,abandoned,unconfirmed_hosts,unconfirmed_workers,"
                    "unconfirmed_subscriptions,unconfirmed_resources,runtime_closed").split(",")
        if classes is not None:
            if classes not in {"pooled", "serial"}:
                raise ValueError("未知的識別檢查模式")
            required.extend(["light_class", "dark_class"])
        if reader.fieldnames != required:
            raise ValueError("關窗資料欄位不完整、次序變更或重複")
        rows = list(reader)
    if len(rows) != 1001:
        raise ValueError(f"預期 1001 列，收到 {len(rows)} 列")
    if any(None in row or None in row.values() for row in rows):
        raise ValueError("關窗資料列欄數不符")
    baseline = int(rows[0]["live_rust_bytes"])
    samples, rss = [], []
    identifiers = set()
    for index, row in enumerate(rows):
        if classes is not None:
            active = {int(row["light_class"]), int(row["dark_class"])}
            if len(active) != 2 or min(active) <= 0 or max(active) > 0xffffffff:
                raise ValueError(f"第 {index} 輪明暗樣式不能共用識別或使用無效識別")
            identifiers.update(active)
            if len(identifiers) != (2 if classes == "pooled" else 2 * (index + 1)):
                raise ValueError(f"第 {index} 輪樣式名稱數與實驗組不符")
            if row["delta_rust_bytes"] != "0":
                raise ValueError(f"第 {index} 輪原生對照的 Rust 存活量變動")

        expected = "cancelled" if index % 2 else "completed"
        if int(row["cycle"]) != index or row["save"] != expected:
            raise ValueError(f"第 {index} 輪缺少預定提交終態")
        if int(row["paint_callbacks"]) < 2 or int(row["elapsed_us"]) <= 0:
            raise ValueError(f"第 {index} 輪缺少繪製證據")
        if row["close_count"] != "1" or (row["late_rejected"], row["subscriptions"], row["live_widgets"]) != ("1", "0", "0"):
            raise ValueError(f"第 {index} 輪仍有未結案資源")
        route = ("explicit", "transfer", "continue", "stopped")[(index % 4) ^ ((index // 4) % 2)]
        stopped = route == "stopped"
        # 第 0 列是預熱第 20 輪。交替延後宿主與工作者，重複關閉不能建立第二輪。
        last = "unconfirmed" if stopped else ("worker" if ((index + 20) // 8) % 2 else "host")
        if (row["route"], row["last_pending"]) != (route, last):
            raise ValueError(f"第 {index} 輪移交方式或延遲順序錯誤")
        columns = ("close_generation", "transferred", "accepted", "callbacks", "delivered", "abandoned",
                   "unconfirmed_hosts", "unconfirmed_workers", "unconfirmed_subscriptions",
                   "unconfirmed_resources", "runtime_closed")
        alive = int(not stopped)
        expected = (alive, int(route in ("continue", "transfer")), 1, alive, alive, int(stopped),
                    int(stopped), int(stopped), 4 * int(stopped), int(stopped), alive)
        if tuple(int(row[key]) for key in columns) != expected:
            raise ValueError(f"第 {index} 輪交付、移交或未確認責任不符")
        delta = int(row["live_rust_bytes"]) - baseline
        if delta != int(row["delta_rust_bytes"]) or delta > 4096:
            raise ValueError(f"第 {index} 輪記憶體差額錯誤或超限")
        samples.append(delta)
        if int(row["live_rust_bytes"]) < 0:
            raise ValueError(f"第 {index} 輪出現負存活量")
        if row["rss_kib"]:
            if index % 25 or int(row["rss_kib"]) <= 0:
                raise ValueError(f"第 {index} 輪常駐量取樣無效")
            rss.append(int(row["rss_kib"]))
    # 檢查持續增加的小幅累積，避免只看最後一輪與固定上限。
    bands = [median(samples[i:i+100]) for i in range(1, 1001, 100)]
    if all(a < b for a, b in zip(bands, bands[1:])):
        raise ValueError("每百輪的 Rust 存活位元組中位數持續上升")
    print(f"一千輪實體視窗已歸還，成功與取消各五百輪，最大存活差額 {max(samples)} 位元組")
    print("明確關閉、執行中移交、關閉中移交、宿主先停止各 250 輪。750 筆只交付一次，250 筆明確拋棄")
    print("每百輪差額中位數", bands)
    if (rss or classes is not None) and len(rss) != 41:
        raise ValueError("常駐量取樣缺列")
    if rss:
        print(f"常駐量共 {len(rss)} 筆，初始 {rss[0]}、峰值 {max(rss)}、最後 {rss[-1]} KiB")
    print(path)
    if classes is not None:
        print(f"實際使用 {len(identifiers)} 個原生樣式識別")
        return len(identifiers), rss


if __name__ == "__main__":
    verify(Path(sys.argv[1]))
