"""E889. Reuse requires the same authenticated physical pair and operator."""
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
import gzip
from hashlib import sha256
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_results as results
import relay_results as relay
from span_window import _bind


class TerminalReports(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(TemporaryDirectory())).resolve()
        self.jobs = [dict(name='a'), dict(name='b')]
        self.pair = {}
        for job in self.jobs:
            path = self.root/(job['name']+'.tar.gz')
            path.write_bytes(gzip.compress(job['name'].encode()))
            self.pair[job['name']] = sha256(path.read_bytes()).hexdigest()
        self.scripts = {'actor': '1'}
        self.parents = {'a': {'weight': '0'}}
        self.study = SimpleNamespace(manifest='m', launch='l', reference='r', seeds={'a': [1]})
        self.inputs = self.enterContext(patch.object(results, '_inputs', return_value=(
            self.jobs, SimpleNamespace(parents=self.parents), self.scripts)))
        self.enterContext(patch.object(results, 'protocol', return_value=self.study))
        self.receipts = self.enterContext(patch.object(results.heads, 'receipts', return_value=self.pair))
        self.enterContext(patch.object(results, '_verified', results.VerifiedTerminals()))
        self.devices = self.enterContext(patch.object(results, '_device', side_effect=self.device))

    @staticmethod
    def device(attempt, job, sha, slot, course, scripts):
        return dict(games=207360, resumed=True, archive=sha, midpoints={'0': 4*slot, '1': 4*slot+1},
                    endpoints={'0': 4*slot+2, '1': 4*slot+3})

    def test_revalidate_origin_and_receipts_across_controller_threads(self):
        returned = results.report(self.root)
        expected = deepcopy(returned)
        returned['devices'].clear()
        with ThreadPoolExecutor(max_workers=1) as pool:
            hit = pool.submit(results.report, self.root).result()
        self.assertEqual(hit, expected)
        hit['devices'][0]['endpoints'].clear()
        self.assertEqual(results.report(self.root), expected)
        self.assertEqual(self.devices.call_count, 2)
        self.assertEqual((self.inputs.call_count, self.receipts.call_count), (3, 3))
        self.receipts.side_effect = ValueError('wrong claim')
        with self.assertRaisesRegex(ValueError, 'wrong claim'):
            results.report(self.root)

    def test_both_archives_must_still_match_even_at_same_size_and_mtime(self):
        results.report(self.root)
        for job in self.jobs:
            path = self.root/(job['name']+'.tar.gz')
            raw, stat = path.read_bytes(), path.stat()
            path.write_bytes(raw[:-1] + bytes([raw[-1] ^ 1]))
            os.utime(path, ns=(stat.st_atime_ns, stat.st_mtime_ns))
            with self.assertRaisesRegex(ValueError, 'Changed terminal archive'):
                results.report(self.root)
            path.unlink()
            with self.assertRaises(ValueError):
                results.report(self.root)
            path.write_bytes(raw)
        self.assertEqual(self.devices.call_count, 2)

    def test_separate_authorities_and_changed_inputs_cannot_hit(self):
        results.report(self.root)
        self.scripts['actor'] = '2'
        results.report(self.root)
        self.parents['a']['weight'] = '1'
        results.report(self.root)
        self.study.launch = 'other'
        results.report(self.root)
        self.pair['a'] = 'different'
        results.report(self.root)
        results.report(self.root, self.root/'other.log')
        results.report(self.root/'other')
        self.assertEqual(self.devices.call_count, 14)
        self.assertIs(relay._checked.__globals__['_device'], relay._device)
        alternate = _bind(results.report, _device=self.device)
        alternate(self.root/'other')
        self.assertIs(results._verified.last[0][1], self.device)

    def test_failed_pair_is_never_cached(self):
        self.devices.side_effect = ValueError('bad terminal')
        with self.assertRaisesRegex(ValueError, 'bad terminal'):
            results.report(self.root)
        self.assertIsNone(results._verified.last)
        self.devices.side_effect = self.device
        results.report(self.root)
        self.assertEqual(self.devices.call_count, 3)


if __name__ == '__main__':
    unittest.main()
