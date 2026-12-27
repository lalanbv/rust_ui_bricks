"""為 Apple 晶片電腦建立元件庫三應用或完整四應用預覽，僅使用系統函式庫。"""
from pathlib import Path
import platform
import plistlib
import shutil
import struct
import subprocess
import sys
import tempfile
from smoke import check, scenarios

ROOT = Path(__file__).resolve().parent.parent
OUTPUT = ROOT / "target" / "distribution"
NAME = "rust-ui-bricks-0.1.0-macos-arm64"
BINARY = {"bento": "egui_bento", "dashboard": "dashboard-consumer", "settings": "egui_settings", "records": "egui_records"}
SCREENS = {"bento": "澄序展廳", "dashboard": "澄序空間預約", "settings": "鏽磚設定中心", "records": "鏽磚紀錄瀏覽器"}


def command(*args):
    """<summary>以系統工具在前景檢查架構、函式庫及本機臨時簽章。</summary>"""
    return subprocess.run(args, check=True, stdout=subprocess.PIPE, text=True).stdout


def bundle(stage, screen, title):
    """<summary>複製剛建置的範例，不改動開發用二進位檔，不存取開發者憑證。</summary>"""
    contents = stage / (title + ".app") / "Contents"
    resources = contents / "Resources"
    resources.mkdir(parents=True)
    binary = BINARY[screen]
    executable = contents / "MacOS" / binary
    executable.parent.mkdir()
    source = Path(sys.argv[1])
    shutil.copyfile((source.parent if screen == "dashboard" else source) / binary, executable)
    executable.chmod(0o755)
    if command("/usr/bin/lipo", "-archs", executable).strip() != "arm64":
        raise RuntimeError("需以 Apple 晶片原生工具鏈建置")
    for lib in command("/usr/bin/otool", "-L", executable).splitlines()[1:]:
        if not lib.strip().startswith(("/System/Library/", "/usr/lib/")):
            raise RuntimeError(f"出現未隨系統提供的函式庫 {lib}")
    # ic07 對應 128 像素，直接封裝原有 PNG 資料，不重新採樣或轉碼。
    icon = (ROOT / "hosts/bricks-tauri/icons/icon.png").read_bytes()
    if icon[:8] != b"\x89PNG\r\n\x1a\n" or struct.unpack(">II", icon[16:24]) != (128, 128):
        raise ValueError("需要 128 像素專案標誌")
    header = struct.pack(">4sI4sI", b"icns", len(icon) + 16, b"ic07", len(icon) + 8)
    (resources / "Bricks.icns").write_bytes(header + icon)
    metadata = {
        "CFBundleName": title, "CFBundleDisplayName": title,
        "CFBundleExecutable": binary, "CFBundleIconFile": "Bricks.icns",
        "CFBundleIdentifier": "dev.rust-ui-bricks.preview." + screen,
        "CFBundleVersion": "1", "CFBundleShortVersionString": "0.1.0",
        "CFBundlePackageType": "APPL", "NSHighResolutionCapable": True,
        "CFBundleDevelopmentRegion": "zh-Hant",
    }
    (contents / "Info.plist").write_bytes(plistlib.dumps(metadata))
    command("/usr/bin/plutil", "-lint", contents / "Info.plist")
    command("/usr/bin/codesign", "--force", "--sign", "-", "--timestamp=none", contents.parent)


def main():
    """<summary>只交付經過解壓、簽章核對、實際開窗與資料讀回的成品。</summary>"""
    if platform.system() != "Darwin" or platform.machine() != "arm64":
        raise SystemExit("本機預覽只支援 Apple 晶片的 macOS")
    if len(sys.argv) not in (2, 3) or (len(sys.argv) == 3 and sys.argv[2] != "--kit"):
        raise SystemExit("請指定範例目錄，另可加上 --kit 僅封裝元件庫的三個應用")
    kit_only = len(sys.argv) == 3
    screens = {k: SCREENS[k] for k in ("bento", "dashboard", "settings")} if kit_only else SCREENS
    name = NAME.replace("macos", "kit-macos") if kit_only else NAME
    OUTPUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=OUTPUT) as temp:
        source = Path(temp) / name
        archive = Path(temp) / (name + ".zip")
        for screen, title in screens.items():
            bundle(source, screen, title)
        intro = (
            "這是 Apple 晶片 macOS 本機開發預覽。雙擊應用即可使用。\n"
            "澄序展廳提供輪播、行程排序、選座、表格及通知。機票及憑證操作僅作本機示範。\n"
            "在澄序展廳選「工作台」可拖動標題跨欄排列七張卡片，也可用空白鍵取放、方向鍵定位。版面只保留於本次視窗。\n"
            "在澄序展廳選「元件圖鑑」可搜尋與試用範例，按「複製程式碼」可取得完整 Rust 程式。\n"
            "展廳頂部的「工作台」可拖曳卡片跨欄，也可聚焦標題後按空白鍵拿起、方向鍵移動，再按空白鍵放下。按「儲存版面」或 ⌘S 將排列寫入 ~/.rust-ui-bricks/board-journey.json。\n"
            "澄序空間預約示範單一套件組合。確認後在下方查看紀錄，關閉後清除。\n"
            "頁首可切換會議準備、預約紀錄，或按 ⌘K 搜尋會議室。窄窗請使用頁首選單。\n"
            "展廳頂部和獨立的設定中心共用同一頁。按 ⌘K 搜尋紫韻，按 ⌘S 儲存。按左上角箭頭返回展廳。\n"
            "設定中心只在儲存時寫入 ~/.rust-ui-bricks/settings.json。\n"
        )
        workbench = (
            "在紀錄瀏覽器中，按 ⌘K 搜尋卡片，按確認鍵執行。按退出鍵即可關閉。\n"
            "紀錄瀏覽器提供十四筆示範資料，確認匯出後在同一目錄建立新檔案。\n"
            "按明細查閱取件站與預約，複製完整編號後可貼回搜尋。已取消的印件無法匯出。\n"
            "聚焦或指向複製編號可閱讀提示。按一次退出鍵收起提示，再按一次關閉明細。\n"
            "列內按方向鍵移動、空白鍵勾選、確認鍵查閱。按住 Shift（範圍選取鍵）可在本頁連選。\n"
            "展開篩選可組合取件區與狀態。匯出含所有已選印件，請先核對確認視窗中的隱藏編號。\n"
        )
        notes = "應用使用 egui 0.33.3。僅有本機臨時簽章，未經 Apple 公證。\n"
        (source / "使用說明.txt").write_text(intro + ("" if kit_only else workbench) + notes, encoding="utf-8")
        command("/usr/bin/ditto", "-c", "-k", "--keepParent", source, archive)
        with tempfile.TemporaryDirectory(prefix="bricks-unpacked-") as extracted:
            command("/usr/bin/ditto", "-x", "-k", archive, extracted)
            for screen, title in screens.items():
                app = Path(extracted) / name / (title + ".app")
                command("/usr/bin/codesign", "--verify", "--strict", app)
                binary = BINARY[screen]
                if screen in ("bento", "dashboard"):
                    shot = Path(extracted) / (screen + ".png")
                    subprocess.run([app / "Contents/MacOS" / binary, "--capture", shot], timeout=30, check=True)
                    with shot.open("rb") as image:
                        header = image.read(24)
                    size = struct.unpack(">II", header[16:24])
                    allowed = [(1180, 1910)] if screen == "bento" else [(1120, 760), (2240, 1520)]
                    if not header.startswith(b"\x89PNG\r\n\x1a\n") or size not in allowed:
                        raise ValueError(f"擷取尺寸錯誤 {size}")
                    if screen == "bento":
                        # 同一個應用另有自動分欄的工作台，與固定參考尺寸的展廳分開核對。
                        board = Path(extracted) / "board.png"
                        subprocess.run([app / "Contents/MacOS" / binary, "--capture-board", board], timeout=30, check=True)
                        with board.open("rb") as image:
                            start = image.read(24)
                        if len(start) != 24 or not start.startswith(b"\x89PNG\r\n\x1a\n"):
                            raise ValueError("工作台擷取檔無效")
                        dimensions = struct.unpack(">II", start[16:24])
                        if dimensions not in [(1120, 880), (2240, 1760)]:
                            raise ValueError(f"工作台尺寸錯誤 {dimensions}")
                        print("行程工作台", dimensions, flush=True)
                    if screen == "dashboard":
                        # 除了畫面尺寸，另從解壓後的獨立應用核對動作，避免只驗到建置目錄的版本。
                        replay = command(app / "Contents/MacOS" / binary, "--check")
                        if "頁籤切換、返回首頁、空白紀錄與跨頁保留選座通過" not in replay:
                            raise ValueError("缺少空間預約的導覽驗證")
                        print(replay.strip(), flush=True)
                    print(title, size, flush=True)
                    continue
                markers, options = next((m, args) for name, m, args in scenarios() if name == binary)
                check(binary, markers, *options, binary_path=app / "Contents" / "MacOS" / binary)
        result = OUTPUT / archive.name
        archive.replace(result)
        print(result)


if __name__ == "__main__":
    main()
