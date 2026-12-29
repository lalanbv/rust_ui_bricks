"""<summary>把 macOS 本機配對和實機觀察分開。只核對資料完整性，正式支援範圍另行審查。</summary>"""
from hashlib import sha256
from pathlib import Path
import re

import package
import pairs

CHECKS = ("鍵盤", "讀屏", "縮放", "減少動效", "實際呈現")
HERE = Path(__file__).resolve().parent
DEVICE = HERE / "evidence/integrated-macos-arm64/devices"
PLATFORM = "macOS 27.3.1 arm64"


def fingerprint():
    """<summary>用交付源碼相同的清單固定版本，包含鎖檔、原圖、宿主資源和實際配對，排除觀察單本身。</summary>"""
    digest = sha256()
    for name, path in sorted(package.sources()):
        if name.startswith(("research/", "hosts/evidence/")):
            continue
        if path.suffix not in {".toml", ".lock", ".rs", ".svg", ".png", ".js", ".css", ".html", ".json", ".tsv"}:
            continue
        digest.update(name.encode("utf-8") + b"\x00" + sha256(path.read_bytes()).digest())
    for table in ("bricks-pairs.tsv", "component-coverage.tsv", "bricks-canvases.txt"):
        digest.update(sha256((HERE / "evidence" / table).read_bytes()).digest())
    return digest.hexdigest()


def versions():
    """<summary>分別讀取桌面和網頁宿主實際鎖定的套件，拒收缺少或有歧義的版本。</summary>"""
    result = {}
    for folder, names in ((HERE, ("Egui", "Iced", "Gtk4", "Gpui")), (HERE / "bricks-tauri", ("Tauri",))):
        lock = (folder / "Cargo.lock").read_text(encoding="utf-8")
        for host in names:
            (result[host],) = re.findall(r'^name = "' + host.lower() + r'"\nversion = "([^"]+)"$', lock, re.M)
    return result


VERSIONS = versions()


def identity(key, host, build):
    """<summary>同名元件在不同宿主與平台有不同身分。檔名只接受登錄鍵。</summary>"""
    if not re.fullmatch(r"bricks\.[a-z0-9_]+", key) or not re.fullmatch(r"[0-9a-f]{64}", build):
        raise ValueError("實機驗收的元件或版次無效")
    return "\t".join((key, host, VERSIONS[host], PLATFORM, build))


def verified_reports(*, verbose=False):
    """<summary>只對照本次完整通過的五份報告。讀回驗證也會使用這裡的來源指紋，延後載入避免互相初始化。</summary>"""
    import verify_display
    reports = {host: verify_display.read_report(path) for host, path in verify_display.REPORTS.items()}
    summary = verify_display.verify_all(reports=reports, system=PLATFORM)
    if verbose:
        print(summary)
    return reports


def observation(stamp, text, header):
    """<summary>觀察結果須分項且唯一。缺件或失敗保留在清單，拒收其他版次或空白敘述。</summary>"""
    host, version, backend, system, build, _, compiler = header.split("\t")
    if stamp.split("\t")[1:] != [host, version, system, build]:
        raise ValueError("實機觀察單與繪製報告不同版")
    # 後端與工具鏈來自已驗證的讀回報告。裝置、字型、輔助工具及操作結果必須由觀察者提供。
    # 只傳遞分類結果。裝置名稱、工具設定及證據路徑留在觀察單，不複製到盤點頁。
    results = {}
    if text is None:
        return results
    lines = text.splitlines()
    if len(lines) < 2 or lines[0] != stamp or "\0" in text:
        raise ValueError("實機觀察單與元件、宿主、平台或來源版次不同")
    fields = lines[1].split("\t")
    if len(fields) != 5 or any(not field.strip() for field in fields):
        raise ValueError("須註明裝置、繪製後端、工具鏈、字型及輔助工具")
    if fields[1:3] != [backend, compiler]:
        raise ValueError("實機觀察單的繪製後端或工具鏈與同版報告不同")
    for line in lines[2:]:
        name, outcome, notes = line.split("\t")
        if (name not in CHECKS or name in results or outcome not in ("通過", "未通過")
                or not notes.strip()):
            raise ValueError("實機觀察項目無效、重複或缺少觀察內容")
        results[name] = outcome
    if not results:
        raise ValueError("實機觀察單至少須有一項觀察")
    return results


def gaps(row):
    """<summary>未觀察與未通過都不能抵銷缺項，另保留失敗文字供人工複核。</summary>"""
    return tuple(key for key in CHECKS if row.get(key) != "通過")


def progress(row):
    """<summary>缺項與失敗分開列出。只要有一項失敗，篩選時優先歸入未通過。</summary>"""
    failed = [key for key in CHECKS if row.get(key) == "未通過"]
    remaining = [key for key in CHECKS if key not in row]
    details = []
    if failed:
        details.append("未通過 " + "、".join(failed))
    if remaining:
        details.append("待驗 " + "、".join(remaining))
    if not details:
        return "待人工覆核", "資料齊備，待人工覆核"
    state = "實測未通過" if failed else ("部分實測" if row else "尚未實測")
    return state, "受限，" + "。".join(details)


def missing(stamp, text):
    """<summary>單張檔案也必須能對回相同的正式報告。</summary>"""
    key, host, _, _, build = stamp.split("\t")
    if host not in VERSIONS or key not in pairs.cases() or identity(key, host, build) != stamp:
        raise ValueError("實機觀察單的宿主或版號無效")
    return gaps(observation(stamp, text, verified_reports()[host].splitlines()[0]))


def observations(*, verbose=False):
    """<summary>每格獨立計算待驗項目，保留人工覆核，避免將配對或完整的文字紀錄自動升格為平台支援。</summary>"""
    reports = verified_reports(verbose=verbose)
    headers = {host: report.splitlines()[0] for host, report in reports.items()}
    proof = pairs.read(pairs.FILE.read_text(encoding="utf-8"))
    records = {}
    files = set()
    if DEVICE.is_symlink() or (DEVICE.exists() and not DEVICE.is_dir()):
        raise ValueError("實機觀察單目錄無效")
    for key, host in proof:
        stamp = identity(key, host, headers[host].split("\t")[4])
        path = DEVICE / f"{host}-{key}.tsv"
        if path.is_symlink() or path.resolve() != path:
            raise ValueError("實機觀察單不可為連結")
        if path.exists() and not path.is_file():
            raise ValueError(f"{path.name} 必須是一般檔案")
        files.add(path)
        try:
            text = path.read_text(encoding="utf-8") if path.exists() else None
            records[key, host] = observation(stamp, text, headers[host])
        except ValueError as error:
            raise ValueError(f"{path.name}　{error}") from error
    if DEVICE.exists() and {p for p in DEVICE.iterdir() if p.suffix.lower() == ".tsv"} - files:
        raise ValueError("未列入配對的實機觀察單")
    return reports, records


def audit():
    """<summary>保留既有查詢格式。檢查全部觀察單時只讀取一輪繪製證據。</summary>"""
    _, records = observations()
    return {key: gaps(row) for key, row in records.items()}


if __name__ == "__main__":
    reports, records = observations()
    print(PLATFORM, reports["Egui"].splitlines()[0].split("\t")[4])
    for (component, owner), results in records.items():
        print(component, owner, VERSIONS[owner], *progress(results))
