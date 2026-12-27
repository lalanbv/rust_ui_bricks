"""<summary>在隔離目錄建置 GTK 4.24.2 的 macOS 追蹤區修正。不替換系統框架或下載外部檔案。</summary>"""
from hashlib import sha256
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ARCHIVE = "05561abc25d1b1400136bf79ab68830cb4b053d1922ae97e551b3f19755bf3cb"
ORIGINAL = "4e3656d6da6b002f4ea77b22216428c5748ed888687e38dbb02a97b6a3c839cc"
LIBRARY = "libgtk-4.1.dylib"


def balance(source):
    """<summary>只處理已核對的未修改上游檔案，每個新建物件由持有它的視圖在替換或銷毀時對應釋放一次。</summary>"""
    if sha256(source).hexdigest() != ORIGINAL:
        raise ValueError("GTK 視圖來源不符，拒絕套用修正")
    text = source.decode("utf-8")
    cleanup = """
/* Rust UI Bricks (macOS) — balance ownership of the last tracking area. */
-(void)dealloc
{
  [trackingArea release];
  [super dealloc];
}
"""
    marker = "\n-(void)setInputArea:"
    remove = "  [self removeTrackingArea:trackingArea];"
    if text.count(marker) != 1 or text.count(remove) != 1 or "-(void)dealloc" in text:
        raise ValueError("原生追蹤區的生命週期已改變")
    text = text.replace(marker, cleanup + marker)
    return text.replace(remove, remove + "\n  [trackingArea release];").encode("utf-8")


def build(archive, output):
    """<summary>解開固定版本的官方原始檔。先建原版再增量重建同一份函式庫，每一步都等候前一步結束。</summary>"""
    if sys.platform != "darwin":
        raise ValueError("此修正只適用 macOS")
    data = archive.read_bytes()
    if sha256(data).hexdigest() != ARCHIVE:
        raise ValueError("只接受 GTK 4.24.2 官方原始檔")
    output = output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    with tempfile.TemporaryDirectory(dir=output) as stage:
        root = Path(stage)
        subprocess.run(["/usr/bin/tar", "-xJf", "-"], input=data, cwd=root, check=True)
        source = root / "gtk-4.24.2"
        view = source / "gdk/macos/GdkMacosBaseView.c"
        corrected = balance(view.read_bytes())
        subprocess.run([
            "meson", "setup", "native", source, "--prefix=" + str(root / "prefix"),
            "--buildtype=plain", "--wrap-mode=nofallback", "-Dintrospection=disabled",
            "-Dbuild-demos=false", "-Dbuild-testsuite=false", "-Dbuild-tests=false",
            "-Dbuild-examples=false", "-Dmedia-gstreamer=disabled", "-Dvulkan=disabled",
            "-Dprint-cups=disabled", "-Dx11-backend=false", "-Dwayland-backend=false",
        ], check=True, cwd=root)
        for variant in ("stock", "fixed"):
            if variant == "fixed":
                view.write_bytes(corrected)
            subprocess.run(["ninja", "-j1", "-C", "native", "gtk/" + LIBRARY], check=True, cwd=root)
            folder = output / variant
            folder.mkdir()
            library = (root / "native/gtk" / LIBRARY).read_bytes()
            (folder / LIBRARY).write_bytes(library)
            print(variant, sha256(library).hexdigest(), flush=True)


def replay(binary, libraries, output):
    """<summary>同一個執行檔按序載入兩個獨立版本。驗證載入路徑，只保存無位址、無個人路徑的數字摘要。</summary>"""
    from verify_gtk_memory import verify
    if sys.platform != "darwin":
        raise ValueError("只可在 macOS 重播")
    binary = binary.resolve(strict=True)
    folders = [(libraries / name).resolve(strict=True) for name in ("stock", "fixed")]
    binaries = [(folder / LIBRARY).read_bytes() for folder in folders]
    if binaries[0] == binaries[1]:
        raise ValueError("原版及修正版本相同")
    output = output.resolve()
    if output.exists():
        raise ValueError("請指定尚未使用的輸出目錄")
    original = os.environ.get("BRICKS_TEST_LIBS") or os.environ.get("DYLD_LIBRARY_PATH")
    with tempfile.TemporaryDirectory(dir=output.parent) as stage:
        work = Path(stage)
        for variant, folder in zip(("stock", "fixed"), folders):
            path = str(folder) + (os.pathsep + original if original else "")
            env = dict(os.environ, DYLD_LIBRARY_PATH=path, DYLD_PRINT_LIBRARIES="1")
            profile = []
            for mode in ("--mac-blank", "--mac-memory"):
                result = subprocess.run([binary, mode], check=False, timeout=240, env=env,
                                        text=True, capture_output=True)
                lines = result.stderr.splitlines()
                loaded = [line for line in lines if line.startswith("dyld[") and line.endswith("/" + LIBRARY)]
                if result.returncode or "-CRITICAL" in result.stderr:
                    raise ValueError(f"{variant} {mode} 失敗 " + "\n".join(lines[-4:]))
                if len(loaded) != 1 or not loaded[0].endswith(" " + str(folder / LIBRARY)):
                    raise ValueError(f"{variant} 實際載入的 GTK 路徑不符")
                for line in lines:
                    if line.startswith("mac-"):
                        profile.append(line)
                    elif not line.startswith("dyld["):
                        print(line, file=sys.stderr)
                if mode == "--mac-blank":
                    profile.extend(result.stdout.splitlines())
                else:
                    (work / (variant + ".csv")).write_text(result.stdout, encoding="utf-8")
            (work / (variant + ".txt")).write_text("\n".join(profile) + "\n", encoding="utf-8")
        verify(work, ("stock", "fixed"))
        work.rename(output)


if __name__ == "__main__":
    if len(sys.argv) == 3:
        build(Path(sys.argv[1]), Path(sys.argv[2]))
    elif len(sys.argv) == 5 and sys.argv[1] == "--replay":
        replay(*map(Path, sys.argv[2:]))
    else:
        raise SystemExit("用法  python3 -B hosts/gtk4_macos.py gtk-4.24.2.tar.xz 新的輸出目錄\n"
                         "或    python3 -B hosts/gtk4_macos.py --replay gtk4_windows 函式庫目錄 新的紀錄目錄")
