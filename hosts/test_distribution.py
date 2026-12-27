"""<summary>在暫存目錄模擬壓縮包改動。所有測試均不讀寫既有交付包。</summary>"""
from hashlib import sha256
import csv
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
from zipfile import ZipFile

import kit
import package
import portable_kit
from verify_distribution import delivery, delivery_manifest, executables
from verify_preview import BASE, EVIDENCE, verify_core, verify_gallery


class GalleryEvidenceTest(unittest.TestCase):
    """<summary>每筆展廳操作必須能在搬移後的原生測試找到結果。</summary>"""

    def test_wrong_host_or_missing_case(self):
        """<summary>流程總數不變時仍要拒絕跨宿主、重複名稱與不存在的測試。</summary>"""
        with (EVIDENCE / "component-coverage.tsv").open(encoding="utf-8", newline="") as file:
            rows = list(csv.DictReader(file, delimiter="\t"))
        evidence = (EVIDENCE / "catalog-macos-arm64.txt").read_text(encoding="utf-8")
        verify_gallery(evidence, rows)
        row = next(row for row in rows if row["元件識別"] == "bricks.seat_map" and row["宿主"] == "Egui")
        for field, value in (("宿主", "Iced"), ("可重跑操作", "展廳 · 選座 · nonexistent"), ("元件識別", "bricks.slider")):
            with self.subTest(field=field), patch.dict(row, {field: value}), self.assertRaises(ValueError):
                verify_gallery(evidence, rows)
        with self.assertRaises(ValueError):
            verify_gallery(evidence.replace("展廳通過 quote_and_seat", "展廳通過 scroll_and_footer"), rows)


class CoreEvidenceTest(unittest.TestCase):
    """<summary>即使附錄和報告一起更新，仍須與 Rust 量測清單相符。</summary>"""

    def test_missing_measurement(self):
        """<summary>同時刪除一項量測、附錄列並修訂總數，驗證仍可查出缺少的欄位。</summary>"""
        report = (EVIDENCE / "core-macos-arm64.txt").read_text(encoding="utf-8")
        appendix = (BASE / "驗收記錄.md").read_text(encoding="utf-8")
        count = verify_core(report, appendix)
        for name in ("textarea_commit_check", "password_blur", "combobox_reply", "otp_delivery", "calendar_delivery", "segment_delivery", "stepper_hold", "range_drag", "half_star"):
            with self.subTest(name=name):
                lines = [line for line in report.splitlines() if not line.startswith(f"[0GC PROOF] {name} ")]
                rows = [line for line in appendix.splitlines() if not line.startswith(f"| `{name}` |")]
                amended = "\n".join(rows).replace(f"{count} 條指定路徑", f"{count - 1} 條指定路徑")
                with self.assertRaisesRegex(ValueError, name):
                    verify_core("\n".join(lines), amended)


class DistributionTest(unittest.TestCase):
    """<summary>即使舊版包的校驗清單有效，也要能查出跨包及來源差異。</summary>"""

    def setUp(self):
        """<summary>建立有兩個入口及一個展廳模組的最小套件。</summary>"""
        temporary = TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.files = {"examples/egui_bento.rs": b"main", "examples/bento/board.rs": b"board",
                      "examples/catalog_ui/embedded.rs": b"catalog", "examples/catalog_ui/exports.rs": b"api"}
        self.package = dict(self.files, **{"Cargo.lock": b"locked"})
        self.write(kit.NAME, self.package)
        self.apps = {kit.NAME + "/" + key: data for key, data in self.package.items()}
        self.apps.update({"README.md": kit.starter_guide(), "澄序展廳/src/main.rs": b"main",
                          "個人圖鑑/src/main.rs": b"catalog", "澄序展廳/src/catalog_ui.rs": b"api",
                          "澄序展廳/src/bento/board.rs": b"board"})
        self.write(kit.STARTER, self.apps)

    def write(self, name, files):
        """<summary>刻意更新校驗清單，測試逐檔比較能否獨立偵測變更。</summary>"""
        files["SHA256SUMS"] = kit.manifest(files)
        kit.write_archive(self.root / (name + ".zip"), name, files)

    def verify(self):
        """<summary>只替換來源讀取，保留實際的解壓檢查路徑。</summary>"""
        with patch.object(kit, "sources", return_value=self.files.items()):
            kit.verify_pair(self.root)

    def test_stale_source(self):
        """<summary>已封裝來源發生增、刪、改時均須拒絕。</summary>"""
        self.verify()
        for key, value in (("new.rs", b"new"), ("examples/bento/board.rs", b"changed"),
                           ("examples/egui_bento.rs", None)):
            with self.subTest(key=key), patch.dict(self.files):
                if value is None:
                    del self.files[key]
                else:
                    self.files[key] = value
                with self.assertRaisesRegex(ValueError, "精簡開發包"):
                    self.verify()

    def test_split_bundle(self):
        """<summary>個別應用入口及套件根鎖檔都在比對範圍。</summary>"""
        for name in ("澄序展廳/src/bento/board.rs", "個人圖鑑/src/main.rs", kit.NAME + "/Cargo.lock"):
            with self.subTest(name=name), patch.dict(self.apps, {name: b"old"}):
                self.write(kit.STARTER, self.apps)
                with self.assertRaisesRegex(ValueError, "起始工程"):
                    self.verify()

    def test_manifest(self):
        """<summary>缺少或損壞的清單不能作為成功證據。</summary>"""
        self.package["SHA256SUMS"] = b""
        kit.write_archive(self.root / (kit.NAME + ".zip"), kit.NAME, self.package)
        with self.assertRaisesRegex(ValueError, "校驗清單"):
            self.verify()

    def test_duplicate_app(self):
        """<summary>不同應用夾重複內含同名執行檔時不可覆寫前一份摘要。</summary>"""
        path = self.root / "app.zip"
        with ZipFile(path, "w") as archive:
            for title in ("a", "b"):
                archive.writestr(title + ".app/Contents/MacOS/demo", b"data")
        with self.assertRaisesRegex(ValueError, "重複"):
            executables(path, {"demo"})

    def prepare_delivery(self):
        """<summary>組合六個最小壓縮包，只替換各種包的檔案來源和目標目錄。</summary>"""
        build = self.root / "build"
        build.mkdir()
        self.incoming = build / portable_kit.NAME
        self.delivered = self.root / portable_kit.NAME
        self.checksums = self.root / "SHA256SUMS"
        kit.write_archive(self.incoming, portable_kit.DIRECTORY, {"lib.rs": b"new"})
        (build / "SHA256SUMS").write_text(f"{sha256(self.incoming.read_bytes()).hexdigest()}  {self.incoming.name}\n")
        source = build / "lib.rs"
        source.write_bytes(b"current")
        self.write(package.NAME, {"lib.rs": source.read_bytes()})
        for name in (kit.NAME, kit.NAME.removesuffix("-kit")):
            apps = ["egui_settings", "egui_bento", "dashboard-consumer"]
            if name != kit.NAME:
                apps.append("egui_records")
            with ZipFile(self.root / (name + "-macos-arm64.zip"), "w") as archive:
                for app in apps:
                    archive.writestr(f"{app}.app/Contents/MacOS/{app}", app.encode())
        for module, directory, files in ((kit, self.root, self.files), (package, self.root, {"lib.rs": source}),
                                         (portable_kit, build, {"lib.rs": b"new"})):
            for replacement in (patch.object(module, "OUTPUT", directory),
                                patch.object(module, "sources", return_value=files.items())):
                replacement.start()
                self.addCleanup(replacement.stop)

    def test_delivery_copy(self):
        """<summary>複驗只讀交付目錄，錯版按需包即使更新校驗清單也不能通過。</summary>"""
        self.prepare_delivery()
        self.delivered.write_bytes(b"old")
        (self.root / "交付說明.md").write_text("新版")
        delivery(assemble=True)
        self.assertEqual(self.incoming.read_bytes(), self.delivered.read_bytes())
        self.incoming.write_bytes(b"unrelated")
        delivery(assemble=False)
        (self.root / "交付說明.md").write_text("已更改")
        with self.assertRaisesRegex(ValueError, "校驗清單不一致"):
            delivery(assemble=False)
        kit.write_archive(self.delivered, portable_kit.DIRECTORY, {"lib.rs": b"old"})
        self.checksums.write_bytes(delivery_manifest(self.root, self.delivered))
        with self.assertRaisesRegex(ValueError, "按需開發包"):
            delivery(assemble=False)

    def test_assembly_rejects_stale_inputs(self):
        """<summary>部分套件已過期時，保留交付目錄原先的副本與清單。</summary>"""
        self.prepare_delivery()
        self.delivered.write_bytes(b"previous")
        self.checksums.write_bytes(b"old list")
        self.files["examples/egui_bento.rs"] = b"changed"
        with self.assertRaisesRegex(ValueError, "精簡開發包"):
            delivery(assemble=True)
        self.assertEqual(self.delivered.read_bytes(), b"previous")
        self.assertEqual(self.checksums.read_bytes(), b"old list")


if __name__ == "__main__":
    unittest.main()
