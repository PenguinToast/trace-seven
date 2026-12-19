"""A successful replacement must not conceal a rejected simulator path."""
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve_recoveries import cases, pairs
from dual_report import digest
from published_window import remaining


class RecoveryPairsTest(unittest.TestCase):
    def test_new_backups_only_skip_the_identical_verified_receipt_prefix(self):
        def snapshot(n):
            return dict(job_sha256='a'*64, initial='b'*64, count=n,
                        markers={f'lane{i%2}/{i//2:04d}': f'{i:064x}' for i in range(n)})

        listener = ('c'*64, 'd'*64)
        stems, cursor = remaining(snapshot(3), listener)
        self.assertEqual(stems, ['lane0/0000', 'lane1/0000', 'lane0/0001'])
        self.assertEqual(remaining(snapshot(3), listener, cursor), ([], cursor))
        new, end = remaining(snapshot(5), listener, cursor)
        self.assertEqual(new, ['lane1/0001', 'lane0/0002'])
        self.assertEqual(end, remaining(snapshot(5), listener)[1])
        changed = snapshot(5)
        changed['markers']['lane1/0000'] = 'd'*64
        for bad in (changed, snapshot(2), dict(snapshot(5), initial='e'*64),
                    dict(snapshot(5), job_sha256='f'*64)):
            with self.assertRaisesRegex(ValueError, 'prefix'):
                remaining(bad, listener, cursor)
        for changed_build in [('a'*64, listener[1]), (listener[0], 'a'*64)]:
            with self.assertRaisesRegex(ValueError, 'build'):
                remaining(snapshot(5), changed_build, cursor)

    def cases(self, replayed, disputed):
        raw = json.dumps(dict(replayed=replayed, disputed=disputed)).encode()
        marker = json.dumps(dict(files={'.audit.json': digest(raw)})).encode()
        return cases({'r.audit.json': raw, 'r.ready.json': marker}, 'r')

    def test_mixed_update_is_partitioned_once(self):
        self.assertEqual(self.cases([31, 3, 4], [3]), [('--conflict', {3}), ('--retired', {31, 4})])
        self.assertEqual(self.cases([], []), [])
        for ids, disputes in (([1], [2]), ([1, 1], []), ([432], []), ([1], [1, 1])):
            with self.assertRaises(ValueError):
                self.cases(ids, disputes)

    def test_both_paths_and_all_listener_windows_are_required(self):
        def row(kind):
            return dict(deal=7, kind=kind, evidence=dict(deal=7, steps=41),
                        result=dict(steps=41, passed=True, checked=41, states=42, listeners=42))
        original, replacement = row('invalid-continuation'), row('accepted')
        for data in ([replacement], [replacement, original], [replacement, replacement]):
            with self.assertRaises(ValueError):
                pairs(data, '--conflict', {7})
        self.assertTrue(pairs([original, replacement], '--conflict', {7}))
        original['result']['listeners'] -= 1
        with self.assertRaises(ValueError):
            pairs([original, replacement], '--conflict', {7})
        original['result']['passed'] = False
        self.assertFalse(pairs([original, replacement], '--conflict', {7}))
