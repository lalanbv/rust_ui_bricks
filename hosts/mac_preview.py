"""為 Apple 晶片電腦建立單一鏽磚預覽，僅使用系統函式庫。"""
from pathlib import Path
import platform
import plistlib
import shutil
import struct
import subprocess
import sys
import tempfile
from hashlib import sha256
from zipfile import ZIP_DEFLATED, ZipFile

ROOT = Path(__file__).resolve().parent.parent
OUTPUT = ROOT / "target" / "rust-ui-bricks"
NAME = "rust-ui-bricks-0.2.0-macos-arm64"
TITLE = "Rust UI Bricks（鏽磚）"
BINARY = "rust-ui-bricks"


def command(*args, cwd=None):
    """<summary>以系統工具在前景檢查架構、函式庫及本機臨時簽章。</summary>"""
    return subprocess.run(args, cwd=cwd, check=True, stdout=subprocess.PIPE, text=True).stdout


def bundle(stage, title):
    """<summary>複製剛建置的範例，不改動開發用二進位檔，不存取開發者憑證。</summary>"""
    contents = stage / (title + ".app") / "Contents"
    resources = contents / "Resources"
    resources.mkdir(parents=True)
    binary = BINARY
    executable = contents / "MacOS" / binary
    executable.parent.mkdir()
    source = Path(sys.argv[1])
    shutil.copyfile(source / "egui_bento", executable)
    executable.chmod(0o755)
    if command("/usr/bin/lipo", "-archs", executable).strip() != "arm64":
        raise RuntimeError("需以 Apple 晶片原生工具鏈建置")
    for lib in command("/usr/bin/otool", "-L", executable).splitlines()[1:]:
        if not lib.strip().startswith(("/System/Library/", "/usr/lib/")):
            raise RuntimeError(f"出現未隨系統提供的函式庫 {lib}")
    # 同一份原始向量輸出各倍率，讓 Dock、Finder 和高解析度螢幕各自取用對應尺寸。
    native = ROOT / "assets/logo/native"
    command("/usr/bin/shasum", "-a", "256", "-c", "SHA256SUMS", cwd=native)
    with tempfile.TemporaryDirectory(dir=stage) as icons:
        iconset = Path(icons) / "RustUIBricks.iconset"
        iconset.mkdir()
        for points in (16, 32, 128, 256, 512):
            for scale in (1, 2):
                size = points * scale
                suffix = "" if size == 128 else f"-{size}"
                icon = (native / f"mark-app{suffix}.png").read_bytes()
                if icon[:8] != b"\x89PNG\r\n\x1a\n" or struct.unpack(">II", icon[16:24]) != (size, size):
                    raise ValueError(f"應用標誌尺寸有誤 {size}")
                name = f"icon_{points}x{points}" + ("" if scale == 1 else "@2x") + ".png"
                (iconset / name).write_bytes(icon)
        command("/usr/bin/iconutil", "-c", "icns", iconset, "-o", resources / "RustUIBricks.icns")
    metadata = {
        "CFBundleName": title, "CFBundleDisplayName": title,
        "CFBundleExecutable": binary, "CFBundleIconFile": "RustUIBricks.icns",
        "CFBundleIdentifier": "dev.rust-ui-bricks.desktop",
        "CFBundleVersion": "2", "CFBundleShortVersionString": "0.2.0",
        "CFBundlePackageType": "APPL", "NSHighResolutionCapable": True,
        "CFBundleDevelopmentRegion": "zh-Hant",
    }
    (contents / "Info.plist").write_bytes(plistlib.dumps(metadata))
    command("/usr/bin/plutil", "-lint", contents / "Info.plist")
    command("/usr/bin/codesign", "--force", "--sign", "-", "--timestamp=none", contents.parent)


def archive_preview(source, archive):
    """<summary>以標準 UTF-8 檔名封裝簽章後的應用，保留主程式執行權限和資源原始位元組。</summary>"""
    # 系統 ditto 寫入中文字節時未標示 UTF-8，其他解壓工具會把「鏽磚」當作舊字碼。
    # 此應用只連結系統函式庫，沒有要複製的外部框架、資源分支或捷徑。
    with ZipFile(archive, "x", compression=ZIP_DEFLATED) as output:
        for path in sorted(source.rglob("*")):
            if path.is_symlink():
                raise ValueError(f"應用資源不可為連結 {path}")
            if path.is_file():
                output.write(path, path.relative_to(source.parent).as_posix())


def main():
    """<summary>只交付經過解壓、簽章核對、實際開窗與畫面讀回的成品。</summary>"""
    if platform.system() != "Darwin" or platform.machine() != "arm64":
        raise SystemExit("本機預覽只支援 Apple 晶片的 macOS")
    if len(sys.argv) != 2:
        raise SystemExit("請指定編譯目錄")
    OUTPUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=OUTPUT) as temp:
        source = Path(temp) / NAME
        archive = Path(temp) / (NAME + ".zip")
        bundle(source, TITLE)
        intro = (
            "Rust UI Bricks（鏽磚） · Apple 晶片 macOS 本機開發預覽。雙擊 Rust UI Bricks（鏽磚）即可使用。\n"
            "主導覽提供元件圖鑑、元件展廳、範例工作台與設定中心。窄窗請按品牌旁的選單。\n"
            "在設定中心統一儲存外觀。圖鑑內的向量圖片元件可暫停標誌動畫及調整播放位置。系統減少動作優先。\n"
            "選取八份內建原稿即可檢視橫標、雙語標誌或圖示。切換橫標的預覽底色不影響整體主題。\n"
            "將一份 256 KiB 內的本地 SVG 拖入向量預覽，即可預覽圖形或動畫。換圖失敗會保留原圖，切換元件即釋放。\n"
            "按 ⌘K 搜尋目的地、設定或頁面。設定中心提供工作區命令。\n"
            "上下鍵選取命令。Tab 在搜尋、目前可用的結果與關閉之間循環，Shift+Tab 反向切換。\n"
            "工作台可拖曳卡片，也可聚焦標題後用空白鍵取放、方向鍵移動。按 ⌘S 才會儲存。\n"
            "設定和工作台沿用 ~/.rust-ui-bricks 內的 settings.json 和 board-journey.json。\n"
            "搜尋「液態玻璃」可試調五項參數。在設定中心的表面材質選擇玻璃並儲存，即可套用到工作區。\n"
            "在圖鑑搜尋資料表、分頁或工作區入口即可個別取用。\n"
            "在元件圖鑑搜尋元件並複製完整程式碼。在範例工作台試用空間預約、旅程偏好、日期和材質。\n"
            "機票、附件與預約只作本機示範。程式使用 egui 0.33.3，只有本機臨時簽章，未經 Apple 公證。\n"
        )
        (source / "使用說明.txt").write_text(intro, encoding="utf-8")
        archive_preview(source, archive)
        with tempfile.TemporaryDirectory(prefix="bricks-unpacked-") as extracted:
            command("/usr/bin/ditto", "-x", "-k", archive, extracted)
            app = Path(extracted) / NAME / (TITLE + ".app")
            command("/usr/bin/codesign", "--verify", "--strict", app)
            executable = app / "Contents/MacOS" / BINARY
            if list((app / "Contents/MacOS").iterdir()) != [executable]:
                raise ValueError("封裝內容並非單一主程式")
            # 除了畫面尺寸，逐頁對比解壓後的實際畫面，防止所有路徑誤開同一頁。
            for narrow in (False, True):
                seen = set()
                for page in ("home","board","records","remote","bricks.glass","bricks.data_table","bricks.combobox","settings","catalog","vector","bricks.account","bricks.combo.flight","dashboard","preferences","dates","surfaces","bricks.seat_map"):
                    shot = Path(extracted) / (page + ".png")
                    flag = "--capture-narrow" if narrow else "--capture-page"
                    subprocess.run([executable,flag,page,shot],check=True,timeout=30)
                    data = shot.read_bytes()
                    width = 450 if narrow else 1180
                    size = struct.unpack(">II", data[16:24])
                    if not data.startswith(b"\x89PNG\r\n\x1a\n") or size not in [(width,760),(width*2,1520)]:
                        raise ValueError(f"擷取尺寸錯誤 {page} {size}")
                    key = sha256(data).digest()
                    if key in seen:
                        raise ValueError(f"頁面重複 {page}")
                    seen.add(key)
                    shot.unlink()
                print(f"解壓後視窗 {width} 點，{len(seen)} 個入口通過")
        result = OUTPUT / archive.name
        archive.replace(result)
        print(result)


if __name__ == "__main__":
    main()
