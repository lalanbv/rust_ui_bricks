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


def missing(stamp, text):
    """<summary>觀察結果須分項且唯一。缺件或失敗保留在清單，拒收其他版次或空白敘述。</summary>"""
    if text is None:
        return CHECKS
    lines = text.splitlines()
    if len(lines) < 2 or lines[0] != stamp:
        raise ValueError("實機觀察單與元件、宿主、平台或來源版次不同")
    fields = lines[1].split("\t")
    if len(fields) != 5 or any(not field.strip() for field in fields):
        raise ValueError("須註明裝置、繪製後端、工具鏈、字型及輔助工具")
    results = {}
    for line in lines[2:]:
        name, outcome, observation = line.split("\t")
        if (name not in CHECKS or name in results or outcome not in ("通過", "未通過")
                or not observation.strip()):
            raise ValueError("實機觀察項目無效、重複或缺少觀察內容")
        results[name] = outcome
    return tuple(key for key in CHECKS if results.get(key) != "通過")


def audit():
    """<summary>每格獨立計算待驗項目，保留人工覆核，避免將配對或完整的文字紀錄自動升格為平台支援。</summary>"""
    build = fingerprint()
    proof = pairs.read(pairs.FILE.read_text(encoding="utf-8"))
    pending = {}
    files = set()
    for key, host in proof:
        stamp = identity(key, host, build)
        path = DEVICE / f"{host}-{key}.tsv"
        if path.resolve() != path:
            raise ValueError("實機觀察單不可為連結")
        files.add(path)
        pending[key, host] = missing(stamp, path.read_text(encoding="utf-8") if path.exists() else None)
    if DEVICE.exists() and set(DEVICE.glob("*.tsv")) - files:
        raise ValueError("未列入配對的實機觀察單")
    return pending


if __name__ == "__main__":
    print(PLATFORM, fingerprint())
    for (component, owner), gaps in audit().items():
        print(component, owner, VERSIONS[owner], "受限，待驗 " + "、".join(gaps) if gaps else "待人工覆核")
