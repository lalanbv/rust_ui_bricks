"""<summary>比對各個獨立建置的壓縮包。在沒有圖形環境的機器上也可重跑。</summary>"""
from argparse import ArgumentParser
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile

import kit
import package
import portable_kit


def verify_source():
    """<summary>完整源碼包包含開發套件以外的宿主、操作證據和測試，逐一核對當前來源。</summary>"""
    files = kit.checked_files(package.OUTPUT / (package.NAME + ".zip"), package.NAME)
    del files["SHA256SUMS"]
    kit.compare_files("完整源碼包", {name: path.read_bytes() for name, path in package.sources()}, files)
    print(f"完整源碼包與工程相符，共 {len(files)} 個來源檔案")


def verify_portable(delivered=False):
    """<summary>按需開發包使用獨立工作區，按自己的路徑和相依裁剪規則比對同一份來源。</summary>"""
    path = (kit.OUTPUT if delivered else portable_kit.OUTPUT) / portable_kit.NAME
    files = kit.checked_files(path, portable_kit.DIRECTORY, checksums=False)
    kit.compare_files("按需開發包", dict(portable_kit.sources()), files)
    if not delivered:
        digest = sha256(path.read_bytes()).hexdigest()
        if (path.parent / "SHA256SUMS").read_text() != f"{digest}  {path.name}\n":
            raise ValueError("按需開發包的外部校驗清單不相符")
    print(f"按需開發包與工程相符，共 {len(files)} 個檔案")


def executables(path, expected):
    """<summary>以包內執行檔名稱比對，不依賴解壓工具的中文目錄編碼。</summary>"""
    files = {}
    with ZipFile(path) as archive:
        for item in archive.infolist():
            if (item.is_dir() or item.filename.startswith("__MACOSX/")
                    or ".app/Contents/MacOS/" not in item.filename):
                continue
            name = Path(item.filename).name
            if name in files or not item.file_size:
                raise ValueError(f"{path.name} 存在重複或空白執行檔 {name}")
            files[name] = sha256(archive.read(item)).digest()
    if files.keys() != expected:
        raise ValueError(f"{path.name} 應用清單不符 {sorted(files)}")
    return files


def verify_mac():
    """<summary>兩種本機預覽的共用程式必須完全相同，僅完整版提供獨立紀錄瀏覽器。</summary>"""
    prefix = kit.NAME.removesuffix("-kit")
    shared = {"egui_bento", "egui_settings", "dashboard-consumer"}
    small = executables(kit.OUTPUT / (kit.NAME + "-macos-arm64.zip"), shared)
    full = executables(kit.OUTPUT / (prefix + "-macos-arm64.zip"), shared | {"egui_records"})
    del full["egui_records"]
    kit.compare_files("三應用與四應用預覽", small, full)
    print("展廳、設定中心及空間預約在兩種應用包的執行檔一致")


def delivery_manifest(directory, portable):
    """<summary>固定六種包的順序，附上存在的兩份說明，避免把暫存檔或其他版本列入清單。</summary>"""
    prefix = kit.NAME.removesuffix("-kit")
    paths = [directory / (kit.NAME + ".zip"), directory / (kit.STARTER + ".zip"), portable,
             directory / (kit.NAME + "-macos-arm64.zip"), directory / (prefix + "-macos-arm64.zip"),
             directory / (package.NAME + ".zip")]
    paths.extend(path for path in (directory / "驗收盤點.html", directory / "交付說明.md") if path.exists())
    lines = []
    for path in paths:
        if path.is_symlink() or not path.is_file() or path.stat().st_size == 0:
            raise ValueError(f"交付檔案缺少或無效 {path.name}")
        lines.append(f"{sha256(path.read_bytes()).hexdigest()}  {path.name}\n")
    return "".join(lines).encode()


def delivery(assemble):
    """<summary>組裝時只讀已建置的按需包，複驗時只讀交付副本，兩種模式都逐檔核對來源。</summary>"""
    root = kit.OUTPUT
    path = (portable_kit.OUTPUT if assemble else root) / portable_kit.NAME
    expected = delivery_manifest(root, path)
    kit.verify_pair(root)
    verify_source()
    verify_portable(delivered=not assemble)
    verify_mac()
    manifest = root / "SHA256SUMS"
    if assemble:
        # 在同一檔案系統暫存，先核對即將交付的副本。任何版本在檢查途中改變都拒絕更新。
        with TemporaryDirectory(dir=root) as tmp:
            staged = Path(tmp) / portable_kit.NAME
            staged.write_bytes(path.read_bytes())
            if delivery_manifest(root, staged) != expected:
                raise ValueError("檢查期間交付檔案有變動")
            checksums = Path(tmp) / manifest.name
            checksums.write_bytes(expected)
            staged.replace(root / staged.name)
            checksums.replace(manifest)
    if (manifest.is_symlink() or not manifest.is_file() or manifest.read_bytes() != expected
            or delivery_manifest(root, root / portable_kit.NAME) != expected):
        raise ValueError("交付目錄與校驗清單不一致")
    print("六個交付包及校驗清單核對通過")


def main():
    """<summary>最小驗證只需要精簡包和起始工程，其餘套件由使用者指定。</summary>"""
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--source", action="store_true", help="另核對完整源碼包")
    parser.add_argument("--portable", action="store_true", help="另核對按需開發包")
    parser.add_argument("--mac", action="store_true", help="另比對兩種本機預覽的共用執行檔")
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--assemble", action="store_true", help="核對六包並更新本機交付目錄的按需包與校驗清單")
    modes.add_argument("--delivery", action="store_true", help="唯讀驗證交付目錄中的六個壓縮包和校驗清單")
    options = parser.parse_args()
    if options.assemble or options.delivery:
        if options.source or options.portable or options.mac:
            parser.error("整批模式已包括所有套件，請單獨使用")
        delivery(options.assemble)
        return
    kit.verify_pair(kit.OUTPUT)
    if options.source:
        verify_source()
    if options.portable:
        verify_portable()
    if options.mac:
        verify_mac()


if __name__ == "__main__":
    main()
