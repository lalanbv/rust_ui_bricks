"""<summary>在暫存目錄模擬壓縮包改動。所有測試均不讀寫既有交付包。</summary>"""
from hashlib import sha256
from importlib.util import module_from_spec, spec_from_file_location
from shutil import copyfile
from subprocess import CompletedProcess
import csv
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
from zipfile import ZipFile

import kit
import pairs
import package
import portable_kit
import verify_integrated
import verify_vectors
from verify_distribution import delivery, delivery_manifest, executables
from verify_preview import BASE, EVIDENCE, verify_core, verify_gallery


class IntegratedEvidenceTest(unittest.TestCase):
    """<summary>確定本輪驗收器會拒絕偽造的零配置或重複視窗結案。</summary>"""

    def test_catalog_round_trip_rejects_stale_or_incomplete_proofs(self):
        """<summary>兩輪各十張、建置數與搬移案例須同時相符，不能只看集合或總數。</summary>"""
        read = verify_integrated.read
        for key, fragment, replacement in (
                ("consumer", "比對通過 bricks-home-1180.png", "比對通過 bricks-board-1180.png"),
                ("consumer", "118 份圖鑑", "63 份圖鑑"),
                ("consumer", "展廳通過 vector_preview_and_motion", "展廳通過 studio_uses_shared_controls"),
                ("catalog", "check::controlled_station_in_catalog", "check::embedded_routes"),
                ("catalog", "clipped_grid_reflows_once_without_replaying_children", "unexpected_grid"),
                ("catalog", "0 failed", "1 failed")):
            old = read(key)
            damaged = old.replace(fragment, replacement, 1)
            self.assertNotEqual(old, damaged)
            with self.subTest(fragment=fragment), patch.object(
                verify_integrated, "read", side_effect=lambda name: damaged if name == key else read(name)
            ), self.assertRaises(ValueError):
                verify_integrated.comparison()

    def test_nested_delivery_keeps_references(self):
        """<summary>交付位置的上層目錄可以叫 target，只有工程內部的同名重建目錄才排除。</summary>"""
        spec = spec_from_file_location("review", package.ROOT / "research/acceptance-review/build.py")
        review = module_from_spec(spec)
        spec.loader.exec_module(review)
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            snapshots = []
            for root in (folder / "source", folder / "target/source"):
                docs = root / "research/web-ui-component-libraries"
                docs.mkdir(parents=True)
                for source in (package.ROOT / "research/web-ui-component-libraries").glob("*.md"):
                    copyfile(source, docs / source.name)
                for name in ("crates/app/tests/keep.rs", "hosts/target/app/tests/exclude.rs"):
                    file = root / name
                    file.parent.mkdir(parents=True)
                    file.write_text("// TH-01\n")
                with patch.object(review, "ROOT", root):
                    snapshots.append(review.requirements([]))
            self.assertEqual(snapshots[0], snapshots[1])
            self.assertEqual(next(row[7] for row in snapshots[1] if row[0] == "TH-01"),
                             "crates/app/tests/keep.rs#1")

    def test_packaged_macro(self):
        """<summary>接受 Cargo 程序巨集和重複相依標記，同時拒絕解析後落在壓縮包外的來源。</summary>"""
        with TemporaryDirectory() as tmp:
            root = Path(tmp).resolve() / "source (local)"
            source = root / "hosts/bricks-svg"
            source.mkdir(parents=True)
            line = f"bricks-svg v0.1.0 (proc-macro) ({source}) (*)"
            with patch.object(package, "cargo", return_value=line):
                package.dependencies(root, "Cargo.toml", "macro-consumer", None)
            for invalid in (root / "../external", "hosts/bricks-svg"):
                with patch.object(package, "cargo", return_value=line.replace(str(source), str(invalid))):
                    with self.assertRaisesRegex(ValueError, "本機相依來源錯誤"):
                        package.dependencies(root, "Cargo.toml", "macro-consumer", None)

    def test_wrong_counts(self):
        """<summary>個別操作發生配置、重複取樣與動畫釋放都必須使檢查失敗。</summary>"""
        data = verify_integrated.read("allocations")
        verify_integrated.allocations(data)
        for sample in (data.replace("allocs=0", "allocs=1", 1),
                       data.replace(data.splitlines()[1], data.splitlines()[0]),
                       data.replace("deallocations: 0", "deallocations: 1")):
            with self.assertRaises(ValueError):
                verify_integrated.allocations(sample)

    def test_lifecycle(self):
        """<summary>拒絕漏項、重複、提前發布、資源未退出與快照大小低報的紀錄。</summary>"""
        data = verify_integrated.read("lifecycle")
        verify_integrated.lifecycle(data)
        for before, after in (("... ok", "... FAILED"), ("峰值=4", "峰值=3"), ("可發布=0", "可發布=1"),
                              ("剩餘位置=0", "剩餘位置=1"), ("剩餘工作=0", "剩餘工作=1"),
                              ("歸還後=0", "歸還後=1"), ("池大小=", "池大小=0 "), ("容量 掛載=128", "容量 掛載=127")):
            with self.subTest(before=before), self.assertRaises(ValueError):
                verify_integrated.lifecycle(data.replace(before, after, 1))
        with self.assertRaises(ValueError):
            verify_integrated.lifecycle(data + data.splitlines()[0])
        with self.assertRaises(ValueError):
            verify_integrated.allocations(verify_integrated.read("allocations").replace("snapshot_32x256_handoff", "unknown"))

    def test_form_lifecycle_names(self):
        """<summary>即使總數一致，重複成功案例也不能替代缺漏的表單情境。</summary>"""
        data = verify_integrated.read("lifecycle")
        name = "latest_check_wins_in_every_order"
        self.assertEqual(data.count(name), 1)
        with self.assertRaisesRegex(ValueError, "生命週期案例"):
            verify_integrated.lifecycle(data.replace(name, "business_ownership_changes_only_at_delivery"))

    def test_list_delivery_evidence(self):
        """<summary>以同數量的其他成功行替換匯出或外部範例，核對驗收器仍能發現缺項。</summary>"""
        read = verify_integrated.read
        for report, marker, replacement, error in (
            ("catalog", "export_cannot_cross_identical_record_mounts", "frozen_export_is_single_use", "列表"),
            ("catalog", "header_cannot_cross_windows_or_republished_order", "frozen_export_is_single_use", "列表"),
            ("consumer", "新專案已用單一相依完成跨頁選取、凍結及確認", "新專案已用單一相依完成表單凍結、交付和結案", "跨頁選取"),
        ):
            def altered(name):
                """<summary>只覆寫記憶體中的一行，保留原始交付證據。</summary>"""
                data = read(name)
                if name == report:
                    self.assertEqual(data.count(marker), 1)
                    return data.replace(marker, replacement)
                return data

            with self.subTest(marker=marker), patch.object(verify_integrated, "read", side_effect=altered):
                with self.assertRaisesRegex(ValueError, error):
                    verify_integrated.comparison()

    def test_vector_foreground_timeout(self):
        """<summary>前景播放未完成仍須報錯，且須保留原始訊息。其他錯誤不能歸因於桌面狀態。</summary>"""
        for message, expected in (("標誌未在前景完成播放", "舊預覽.*標誌未在前景完成播放"),
                                  ("其他錯誤", "視窗無法完成檢查 1 其他錯誤")):
            failed = CompletedProcess(["preview"], 1, "", message)
            with patch.object(verify_vectors.subprocess, "run", return_value=failed):
                with self.assertRaisesRegex(ValueError, expected):
                    verify_vectors.replay("preview")

    def test_vector_sources(self):
        """<summary>兩個來源、三種匯入、靜態對照及配置量測缺一不可。</summary>"""
        data = verify_integrated.read("import")
        verify_integrated.vectors(data)
        for before, after in (("allocations: 0", "allocations: 1"), ("1000 次", "999 次"),
                              ("測試來源 starter", "測試來源 mac"), ("mark-dark.svg", "mark.svg"),
                              ("預覽區域 ", "標誌區域 "), ("暫停後圖示逐像素一致", "未驗證"),
                              ("靜態圖拒絕動畫驗收", "")):
            with self.subTest(before=before), self.assertRaises(ValueError):
                verify_integrated.vectors(data.replace(before, after, 1))

    def test_unclosed_window(self):
        """<summary>每個情境都要在自己的範圍內結案且只能結案一次。</summary>"""
        data = verify_integrated.read("desktop")
        verify_integrated.desktop(data)
        first = next(line for line in data.splitlines() if line.startswith("視窗結案 "))
        for sample in (data.replace(first, "", 1), data.replace(first, first + "\n" + first, 1),
                       data.replace("未結案 0", "未結案 1", 1)):
            with self.assertRaises(ValueError):
                verify_integrated.desktop(sample)


class PairEvidenceTest(unittest.TestCase):
    """<summary>由已通過的明暗證據複製錯誤樣本，每次只改一個條件。</summary>"""

    def test_broken_matrix(self):
        """<summary>少列、多列、宿主或劇本錯配都不能被其他配對補足。</summary>"""
        lines = pairs.FILE.read_text(encoding="utf-8").splitlines()
        self.assertEqual(len(pairs.read("\n".join(lines))), 445)
        for invalid in (lines[:-1], lines + lines[-1:], [*lines[:2], *lines[1:]], [lines[0], *lines[2:]]):
            with self.assertRaises(ValueError):
                pairs.read("\n".join(invalid))

    def test_broken_observations(self):
        """<summary>同畫面、零輸入、不同畫布和不同劇本都應拒收。</summary>"""
        lines = pairs.FILE.read_text(encoding="utf-8").splitlines()
        row = lines[2].split("\t")
        for column, replacement in ((1, "Egui"), (2, "0"), (2, str(int(row[2]) + 1)),
                                    (4, row[3]), (6, row[5]), (3, "f"*16), (7, "錯誤事件"), (8, "錯誤條件")):
            changed = row.copy()
            changed[column] = replacement
            with self.subTest(column=column, replacement=replacement), self.assertRaises(ValueError):
                pairs.read("\n".join([*lines[:2], "\t".join(changed), *lines[3:]]))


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
        for name in ("rejected_turn", "textarea_commit_check", "password_blur", "combobox_reply", "otp_delivery", "calendar_delivery", "segment_delivery", "stepper_hold", "range_drag", "half_star"):
            with self.subTest(name=name):
                lines = [line for line in report.splitlines() if not line.startswith(f"[0GC PROOF] {name} ")]
                rows = [line for line in appendix.splitlines() if not line.startswith(f"| `{name}` |")]
                amended = "\n".join(rows).replace(f"{count} 條指定路徑", f"{count - 1} 條指定路徑")
                with self.assertRaisesRegex(ValueError, name):
                    verify_core("\n".join(lines), amended)


class DistributionTest(unittest.TestCase):
    """<summary>即使舊版包的校驗清單有效，也要能查出跨包及來源差異。</summary>"""

    def setUp(self):
        """<summary>建立有一個入口及一個展廳模組的最小套件。</summary>"""
        temporary = TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.files = {"examples/egui_bento.rs": b"main", "examples/bento/board.rs": b"board",
                      "examples/catalog_ui/embedded.rs": b"catalog", "examples/catalog_ui/exports.rs": b"api"}
        self.package = dict(self.files, **{"Cargo.lock": b"locked"})
        self.write(kit.NAME, self.package)
        self.apps = {kit.NAME + "/" + key: data for key, data in self.package.items()}
        self.apps.update({"README.md": kit.starter_guide(), "鏽磚展廳/src/main.rs": b"main",
                          "鏽磚展廳/src/catalog_ui.rs": b"api",
                          "鏽磚展廳/src/bento/board.rs": b"board"})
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
        for name in ("鏽磚展廳/src/bento/board.rs", "鏽磚展廳/src/catalog_ui.rs", kit.NAME + "/Cargo.lock"):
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

    def test_stale_embedded_pairs(self):
        """<summary>同一份單一執行檔即使名稱和結構正確，也必須和這輪配對表逐位元組一致。</summary>"""
        path = self.root / "app.zip"
        with ZipFile(path, "w") as archive:
            archive.writestr("鏽磚.app/Contents/MacOS/demo", b"prefix\0A\t123\nB\t456\n\0tail")
        executables(path, {"demo"}, pair_table=b"A\t123\nB\t456\n")
        for invalid in (b"", b"A\t123\nB\t457\n", b"A\t123\nB\t456\nC"):
            with self.subTest(invalid=invalid), self.assertRaisesRegex(ValueError, "內嵌配對表"):
                executables(path, {"demo"}, pair_table=invalid)

    def prepare_delivery(self):
        """<summary>組合五個最小壓縮包，只替換各種包的檔案來源和目標目錄。</summary>"""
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
        name = kit.NAME.removesuffix("-kit")
        with ZipFile(self.root / (name + "-macos-arm64.zip"), "w") as archive:
            archive.writestr("鏽磚.app/Contents/MacOS/rust-ui-bricks",
                             b"single" + (kit.HOSTS / "evidence/bricks-pairs.tsv").read_bytes())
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
