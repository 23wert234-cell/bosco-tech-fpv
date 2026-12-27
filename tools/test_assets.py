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

    def test_lettering(self):
        """No names of brands or of the old game on the models."""
        said = [w for p in (ROOT/'tools/cad').glob('*.py')
                for w in re.findall(r'\b(?:text|lettering)\("([^"]*)"', p.read_text())]
        self.assertEqual({'BOSCO', 'TECH', 'BT', 'FPV 900', '07', 'TWIN', 'TRAINER'}, set(said))


if __name__ == '__main__':
    unittest.main()
