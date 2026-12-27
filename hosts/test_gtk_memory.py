"""<summary>驗收失敗分支，保留實測檔案不動，只在暫存目錄改壞輸入。</summary>"""
from contextlib import redirect_stdout
import csv
from io import StringIO
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from gtk4_macos import balance
from verify_gtk_memory import EVIDENCE, read_profile, verify
import verify_windows


class GtkMemory(unittest.TestCase):
    """<summary>實際來源、原生配置和逐輪終態各自驗證，不允許彼此代替。</summary>"""

    def test_actual_evidence(self):
        """<summary>八份真實開關紀錄皆須通過。</summary>"""
        with redirect_stdout(StringIO()):
            verify()

    def test_unknown_source(self):
        """<summary>未知及已修改過的檔案不得被文字替換。</summary>"""
        with self.assertRaises(ValueError):
            balance(b"-(void)setInputArea:\n  [self removeTrackingArea:trackingArea];")

    def test_profiles(self):
        """<summary>缺樣、重複、混入其他紀錄和追蹤區殘留都應失敗。</summary>"""
        lines = (EVIDENCE / "fixed.txt").read_text().splitlines()
        variants = [lines[1:], lines + lines[-1:], lines[:-1], lines[:7] + lines[8:]]
        for index, value in [(0, "mac-control,1,0,0"), (2, "mac-blank,50,5,400"),
                             (5, "mac-tracking,0,1,80"), (6, "mac-memory,0,0"),
                             (-2, "mac-tracking,1000,1,80"), (-2, "mac-tracking,1000,0,80")]:
            bad = lines.copy()
            self.assertNotEqual(bad[index], value)
            bad[index] = value
            variants.append(bad)
        for case, bad in enumerate(variants):
            with self.subTest(case=case), self.assertRaises(ValueError):
                read_profile("\n".join(bad), "fixed")
        with self.assertRaises(ValueError):
            read_profile("\n".join(lines), "stock")

    def test_window_rows(self):
        """<summary>樣式衝突、假重用、缺常駐量、漏收據和錯誤差額都應失敗。</summary>"""
        with (EVIDENCE / "fixed.csv").open(newline="") as file:
            rows = list(csv.reader(file))
        with TemporaryDirectory() as directory:
            path = Path(directory) / "windows.csv"
            for column, value in [("dark_class", rows[1][-2]), ("light_class", "4294967295"),
                                  ("light_class", "0"), ("rss_kib", ""), ("runtime_closed", "0"),
                                  ("delta_rust_bytes", "1")]:
                with self.subTest(column=column, value=value):
                    bad = rows[1].copy()
                    self.assertNotEqual(bad[rows[0].index(column)], value)
                    bad[rows[0].index(column)] = value
                    with path.open("w", newline="") as out:
                        csv.writer(out).writerows([rows[0], bad, *rows[2:]])
                    with self.assertRaises(ValueError), redirect_stdout(StringIO()):
                        verify_windows.verify(path, classes="pooled")


if __name__ == "__main__":
    unittest.main()
