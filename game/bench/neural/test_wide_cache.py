"""E1412. A normal cached menu must not evict either 512-row capture."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import wide_cache as cache


class Eviction(unittest.TestCase):
    def test_preserve_capturable_menus_and_common_graphs(self):
        keys = ((384, 192, 64), (512, 160, 32), (512, 192, 64))
        pool = SimpleNamespace(entries=dict.fromkeys(keys), compact=True, lean=False,
                               net=SimpleNamespace(device='cuda'))
        with patch.object(cache.torch.cuda, 'empty_cache') as empty, \
                patch.object(cache.torch.cuda, 'synchronize') as sync:
            # Constant area boundary, a capturable 512 and a late sparse menu.
            for shape in [(384, 202, 64), (419, 178, 64), (97, 188, 251)]:
                self.assertEqual(cache.release(pool, *shape), ())
            sync.assert_not_called()
            empty.assert_not_called()
            self.assertEqual(cache.release(pool, 98, 188, 251), keys[1:])
            self.assertEqual(tuple(pool.entries), keys[:1])
            self.assertEqual(cache.release(pool, 384, 188, 251), ())
            sync.assert_called_once_with('cuda')
            empty.assert_called_once_with()

    def test_unsupported_cache_layout_does_not_change(self):
        for compact, lean in [(False, False), (True, True)]:
            graph = SimpleNamespace(entries={512: None}, compact=compact, lean=lean)
            self.assertEqual(cache.release(graph, 384, 156, 251), ())
            self.assertIn(512, graph.entries)


if __name__ == '__main__':
    unittest.main()
