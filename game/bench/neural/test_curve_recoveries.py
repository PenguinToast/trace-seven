"""A successful replacement must not conceal a rejected simulator path."""
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve_recoveries import cases, pairs
from dual_report import digest


class RecoveryPairsTest(unittest.TestCase):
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
