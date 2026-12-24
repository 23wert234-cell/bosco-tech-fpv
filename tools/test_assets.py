"""Check every distribution file, including untracked additions in a clean checkout."""
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[1]


class Inventory(unittest.TestCase):
    def test_register(self):
        rows = re.findall(r'^`((?:assets|data)/[^`]+)` \| ',
                          (ROOT/'docs/ASSETS.md').read_text(), re.M)
        files = [p.relative_to(ROOT).as_posix() for folder in ('assets', 'data')
                 for p in (ROOT/folder).rglob('*') if p.is_file()]
        self.assertCountEqual(files, rows)
        for path in files:
            self.assertNotIn(Path(path).suffix, {'.ubulk', '.uasset', '.bin'})


if __name__ == '__main__':
    unittest.main()
