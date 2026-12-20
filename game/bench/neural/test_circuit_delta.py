"""The worker may reuse only byte-identical E849 endpoints."""
from pathlib import Path
import random
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_delta as transfer


class CircuitDelta(unittest.TestCase):
    def test_roundtrip_and_changed_endpoint(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            files = {key: str(root/f'{i}.pt') for i, key in enumerate(transfer.SOURCES)}
            train = {key: random.Random(i).randbytes(8192) for i, key in enumerate(files)}
            for key, file in files.items():
                Path(file).write_bytes(train[key])
            old, target, wire, out = [root/name for name in ('old', 'target', 'bundle', 'out')]
            transfer._base(old, dict.fromkeys(files, b'other weights'))
            transfer._base(target, train)
            expected = transfer._digest(target)
            with self.assertRaises(ValueError):
                transfer.prepare(target, '0'*64, old, wire)
            with patch.object(transfer, 'SOURCES', files):
                info, pins = transfer.prepare(target, expected, old, wire)
                self.assertLess(info['bundle_size'], info['size']//10)
                self.assertEqual(transfer.apply(wire, old, out, pins), info)
                self.assertEqual(out.read_bytes(), target.read_bytes())
                first = Path(next(iter(files.values())))
                for changed in (b'bad', b'X'*8192):
                    first.write_bytes(changed)
                    with self.assertRaises(ValueError):
                        transfer.apply(wire, old, root/'bad', pins)
                    self.assertFalse((root/'bad').exists())


if __name__ == '__main__':
    unittest.main()
