"""<summary>故意改動副本，確認進度與終態的異常都能由離線核對發現。</summary>"""
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from verify_pressure import ROOT, inspect_rows, verify


class Pressure(unittest.TestCase):
    """<summary>避免只驗收最後一筆摘要，逐類破壞中間紀錄。</summary>"""

    def test_bad_turns(self):
        """<summary>兩種順序各自必須維持畫格進度、交付數、資源數和結案時機。</summary>"""
        rows = (ROOT / "run-1.csv").read_text().splitlines()
        self.assertEqual(len(inspect_rows("\n".join(rows))), 2)
        for offset in (0, 105):
            for position, column, value in (
                (2, 0, "wrong"), (50, 1, "closed"), (75, 2, "74"), (90, 3, "1"),
                (2, 4, "127"), (100, 5, "6271"), (73, 6, "31"), (50, 7, "0"),
                (99, 8, "101"), (103, 9, "0"), (104, 10, "2"), (104, 11, "1"),
                (104, 12, "1"), (105, 9, "1"), (105, 8, "228"), (105, 12, "-1"),
            ):
                candidate = rows.copy()
                fields = candidate[offset + position].split(",")
                fields[column] = value
                candidate[offset + position] = ",".join(fields)
                with self.subTest(offset=offset, row=position, column=column):
                    with self.assertRaises(ValueError):
                        inspect_rows("\n".join(candidate))
        for candidate in (rows[1:], rows[:-1], rows + rows[-1:], rows[::-1]):
            with self.assertRaises(ValueError):
                inspect_rows("\n".join(candidate))

    def test_missing_and_duplicate(self):
        """<summary>一次取樣複製多份不能充作多次重跑。</summary>"""
        with TemporaryDirectory() as folder:
            root = Path(folder)
            for i in range(1, 4):
                (root / f"run-{i}.csv").write_bytes((ROOT / "run-1.csv").read_bytes())
                with self.assertRaises(ValueError):
                    verify(root)


if __name__ == "__main__":
    unittest.main()
