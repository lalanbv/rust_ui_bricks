"""<summary>比較先前交付與目前版本的真實編碼器。先確認封存來源，再在隔離目錄編譯和讀寫。</summary>"""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

import kit

PRIOR = "0c3e829e5c1781418f21d45a2ce103362fe5c19383a2a24495c0b17157110355"


def consumer(root, label, archive, desktop):
    """<summary>純核心使用空白登錄及全新輸出。桌面應用只重用第三方建置快取。</summary>"""
    folder = root / label
    folder.mkdir()
    for name, data in kit.checked_files(archive, kit.NAME).items():
        path = folder / "kit" / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    project = folder / "consumer"
    project.mkdir()
    (project / "src").mkdir()
    (project / "src/main.rs").write_bytes(Path(__file__).with_name("compatibility.rs").read_bytes())
    manifest = f'''[package]
name = "bricks-migration-{label}"
version = "0.1.0"
edition = "2024"
[workspace]
[features]
desktop = []
[profile.dev]
debug = 0
[dependencies]
bricks-resolve = {{ path = "../kit/crates/bricks-resolve" }}
'''
    env = dict(os.environ, CARGO_BUILD_JOBS="1", CARGO_NET_OFFLINE="true")
    if desktop:
        manifest += 'rust-ui-bricks = { path = "../kit" }\n'
        (project / "Cargo.lock").write_bytes((folder / "kit/Cargo.lock").read_bytes())
    else:
        env.update(CARGO_TARGET_DIR=str(folder / "clean"), CARGO_HOME=str(folder / "registry"))
    (project / "Cargo.toml").write_text(manifest)
    command = ["cargo", "build", "--offline", "-q", "--message-format=json-render-diagnostics"]
    if desktop:
        command.extend(["--features", "desktop"])
    response = subprocess.check_output(command, cwd=project, env=env, text=True)
    outputs = [item["executable"] for item in map(json.loads, response.splitlines())
               if item.get("executable") and item["target"]["kind"] == ["bin"]]
    if len(outputs) != 1:
        raise ValueError("未取得唯一的消費端")
    return outputs[0]


def verify(older):
    """<summary>舊版和新版各自交叉讀回。兩次乾淨建置必須產生逐位元相同的快照。</summary>"""
    current = kit.OUTPUT / (kit.NAME + ".zip")
    kit.verify_pair(kit.OUTPUT)
    if older and hashlib.sha256(older.read_bytes()).hexdigest() != PRIOR:
        raise ValueError("舊版校驗不符，拒絕建置")
    with TemporaryDirectory(prefix="bricks-migration-") as temp:
        root = Path(temp)
        apps = [consumer(root, label, current, False) for label in ("first", "second")]
        if older:
            apps.extend([consumer(root, "prior", older, True), consumer(root, "current", current, True)])
        outputs = []
        for i, app in enumerate(apps):
            directory = root / str(i)
            directory.mkdir()
            subprocess.run([app, directory, "write"], check=True)
            outputs.append([(directory / (name + ".bin")).read_bytes() for name in ("plain", "additive")])
            for j, reader in enumerate(apps):
                if j < 2 or i >= 2:
                    subprocess.run([reader, directory, "read"], check=True)
        if any(item != outputs[0] for item in outputs):
            raise ValueError("編譯產物未產生相同快照")
        for title, data in zip(("標準目錄", "增補目錄"), outputs[0]):
            print(title, len(data), hashlib.sha256(data).hexdigest())
        print("兩次乾淨建置逐位元相符，嚴格及增補目錄讀取政策均通過")
        if older:
            print("已封存 0.1.0 和本輪 0.1.0 互讀主題及工作台，含重新命名、移欄及置頂")


if __name__ == "__main__":
    verify(Path(sys.argv[1]) if len(sys.argv) > 1 else None)
