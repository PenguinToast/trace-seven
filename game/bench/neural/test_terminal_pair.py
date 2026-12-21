"""E972. Never trust a detached or reassigned terminal result."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from circuit_results import VerifiedTerminals
import terminal_pair as pair


class Verification(unittest.TestCase):
    def setUp(self):
        self.path = Path('.neural/cloud-stride-e900/example').absolute()
        self.jobs = [dict(name='a'), dict(name='b')]
        self.hashes = {'a': 'left', 'b': 'right'}
        self.rows = [dict(job=job['name'], archive=self.hashes[job['name']], slot=i, games=480*432)
                     for i, job in enumerate(self.jobs)]

    def test_pair_order_identity_coverage_and_receipts(self):
        def check(rows):
            return pair.check_pair(rows, self.jobs, self.hashes)
        self.assertEqual(check(self.rows), self.rows)
        for changed in (dict(slot=False), dict(archive='right'), dict(job='b'), dict(games=479*432)):
            with self.assertRaises(ValueError):
                check([self.rows[0] | changed, self.rows[1]])
        for rows in (self.rows[:1], self.rows[::-1]):
            with self.assertRaises(ValueError):
                check(rows)

    def test_revalidate_child_before_expanding(self):
        study = SimpleNamespace(manifest='m', launch='l', reference='r', seeds={'a': [1], 'b': [2]})
        parents, scripts = {'left': 'first'}, {'native': 'base'}
        course = SimpleNamespace(parents=parents)
        reader = Mock()
        reader.protocol.return_value = study
        reader._inputs.return_value = self.jobs, course, scripts
        reader._device.return_value = self.rows[1]
        key = VerifiedTerminals.key(self.path, study, self.jobs, parents, scripts, self.hashes, reader._device)
        with patch.object(pair, '_reader', return_value=reader), patch.object(pair, 'receipts', return_value=self.hashes):
            self.assertEqual(pair._second(self.path, key[-1]), self.rows[1])
            reader._device.assert_called_once_with(self.path, self.jobs[1], 'right', 1, course, scripts)
            for changed in (self.hashes, scripts, parents):
                with patch.dict(changed, extra='different'), self.assertRaisesRegex(ValueError, 'assignment'):
                    pair._second(self.path, key[-1])
            self.assertEqual(reader._device.call_count, 1)


if __name__ == '__main__':
    unittest.main()
