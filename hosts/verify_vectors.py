"""<summary>從封裝後的兩份交付物重新開窗。完成驗證前不更新基準、不修改使用者設定。</summary>"""
from contextlib import redirect_stdout
import argparse
from pathlib import Path
import re
import subprocess
import sys
import time
from tempfile import TemporaryDirectory
from zipfile import ZipFile

import kit
import mac_preview
import verify_integrated

LOGOS = kit.HOSTS.parent / "assets/logo"


def wait_for_idle():
    """<summary>只在要求時檢查 macOS 的閒置時長。逾時或取不到數值便停止，不喚醒螢幕或操作其他應用。</summary>"""
    deadline = time.monotonic() + 60
    while time.monotonic() < deadline:
        # 只取本機輸入裝置的閒置計數，不擷取事件或記錄裝置資料。
        data = subprocess.check_output(["/usr/sbin/ioreg", "-r", "-c", "IOHIDSystem", "-d", "1"],
                                       text=True, timeout=3)
        values = re.findall(r'^\s*"HIDIdleTime"\s*=\s*(\d+)\s*$', data, re.M)
        if not values:
            raise ValueError("讀不到桌面閒置時間，取消開窗")
        if min(map(int, values)) >= 8_000_000_000:
            return
        time.sleep(1)
    raise TimeoutError("等待桌面閒置逾時，取消開窗")


def replay(program, *args, static=False, wait_idle=False):
    """<summary>限定視窗存活時間。靜態檔案只接受明確的無動畫回覆，崩潰或逾時一律失敗。</summary>"""
    # 程序未留下擷取結果時也要能定位該輪的執行檔、操作與輸入，不輸出私人目錄。
    context = " ".join(Path(value).name for value in (program, *args))
    # 只重開明確回報失焦的播放視窗。保留每次失敗，禁止拼接兩個程序的影格。
    for attempt in range(1, 4):
        if wait_idle:
            wait_for_idle()
        result = subprocess.run([program, *args], text=True, capture_output=True, timeout=30)
        if (result.returncode != 1 or static or attempt == 3 or
                args[:1] not in (("--check-animation",), ("--check-svg",)) or
                not re.fullmatch(r'Error: "標誌未在前景完成播放，焦點 Some\(false\)，時間 [0-9.]+(?:ns|µs|ms|s)，已讀取 [0-3] 幀"',
                                 result.stderr.strip().split("\n")[-1])):
            break
        print(f"動畫視窗失焦，第 {attempt} 次作廢，重新完整取樣 {Path(program).name} {args[0]} {result.stderr.strip()}", file=sys.stderr)
    if static:
        if result.returncode != 1 or "此檔案沒有可播放的動畫" not in result.stderr:
            raise ValueError(f"[{context}] 未正確拒絕靜態檔案 {result.returncode} {result.stderr}")
        return "靜態圖拒絕動畫驗收"
    if result.returncode and "標誌未在前景完成播放" in result.stderr:
        raise ValueError(f"[{context}] 請保持桌面可用並先結束同名舊預覽，再重跑完整驗收。{result.stderr.strip()}")
    if result.returncode:
        raise ValueError(f"[{context}] 視窗無法完成檢查 {result.returncode} {result.stderr}")
    return result.stdout.strip()


def compare(program, work, *, wait_idle=False):
    """<summary>兩份應用各自比對同一套已審查畫面，避免兩者同時改變仍誤判通過。</summary>"""
    for width, pages in ((1180, "home board catalog dashboard records settings studio"),
                         (450, "catalog records settings")):
        for page in pages.split():
            name = f"bricks-{page}-{width}.png"
            target = work / name
            action = "--capture-narrow" if width == 450 else "--capture-page"
            args = ["--capture"] if page == "home" else [action, page]
            replay(program, *args, target, wait_idle=wait_idle)
            if target.read_bytes() != (kit.HOSTS / "evidence/egui" / name).read_bytes():
                raise ValueError(f"交付畫面與基準不符 {name}")
            print(f"比對通過 {name}", file=sys.stderr)


def verify(work, *, captures_only=False, wait_idle=False):
    """<summary>先鎖版重建，再產生原始碼裡沒有的不同週期、半徑和配色，防止預設圖誤判成功。</summary>"""
    with redirect_stdout(sys.stderr):
        kit.verify_pair(kit.OUTPUT)
    archive = kit.OUTPUT / (mac_preview.NAME + ".zip")
    mac_preview.command("/usr/bin/ditto", "-x", "-k", archive, work)
    app = work / mac_preview.NAME / (mac_preview.TITLE + ".app")
    mac_preview.command("/usr/bin/codesign", "--verify", "--strict", "--deep", app)
    with ZipFile(kit.OUTPUT / (kit.STARTER + ".zip")) as bundle:
        bundle.extractall(work)
    consumer = work / kit.STARTER / "鏽磚展廳"
    binary = kit.generated_binary(consumer, locked=True)
    original = (work / kit.STARTER / kit.NAME / "examples/orbit.svg").read_text()
    source = original.replace("#ff6729", "#058a55").replace("#285eea", "#6a1eb1")
    source = source.replace('dur="2s"', 'dur="1.6s"').replace('r="3.5"', 'r="4.5"')
    if source == original:
        raise ValueError("未產生獨立動畫圖檔")
    fresh = work / "外部動畫.svg"
    fresh.write_text(source)
    # 擷取測試程序的完整配置紀錄，測量範圍由測試程式界定。
    result = kit.cargo(work / kit.STARTER / kit.NAME, "test", "--locked", "-q", "--test", "svg",
                       "--", "--nocapture", "--test-threads=1")
    lines = [row for row in result.splitlines() if row.startswith(("匯入圖形", "十萬幀"))]
    for origin, program in (("mac", app / "Contents/MacOS" / mac_preview.BINARY), ("starter", binary)):
        lines.append(f"測試來源 {origin}")
        if not captures_only:
            lines.append(replay(program, "--check-animation", wait_idle=wait_idle))
            for path in (fresh, *(LOGOS / name for name in verify_integrated.ANIMATED_LOGOS)):
                lines.append(f"測試檔案 {path.name}")
                lines.append(replay(program, "--check-svg", path, wait_idle=wait_idle))
        lines.append(replay(program, "--check-svg", LOGOS / "mark-mono.svg", static=True, wait_idle=wait_idle))
        folder = work / origin
        folder.mkdir()
        compare(program, folder, wait_idle=wait_idle)
    report = "\n".join(lines)
    if captures_only:
        report = "只核對取樣、靜態拒收與兩組畫面，未驗證前景播放\n" + report
        verify_integrated.captures(report)
    else:
        verify_integrated.vectors(report)
    print(report)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--wait-idle", action="store_true", help="每次開窗前等待 macOS 閒置八秒，最多等一分鐘")
    parser.add_argument("--captures-only", action="store_true", help="產出獨立取樣紀錄，無法取代完整播放驗收")
    args = parser.parse_args()
    with TemporaryDirectory(prefix="bricks-verify-") as tmp:
        verify(Path(tmp).resolve(), captures_only=args.captures_only, wait_idle=args.wait_idle)
