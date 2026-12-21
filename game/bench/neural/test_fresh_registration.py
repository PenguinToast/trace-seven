import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fresh_registration as fresh


class Fresh(unittest.TestCase):
    def test_splice_reindexes_each_source_and_preserves_absolute_order(self):
        def decks(a, b):
            return dict(decks=[a, b, 'unused'], registrations=[[[0, 1]]*432, [[1, 0]]*432])

        prior = decks('a', 'b')
        prior['registrations'] = [None]*238 + prior['registrations']
        with patch.object(fresh.old, 'table', return_value=json.dumps(prior)), \
                patch.object(fresh, '_new', return_value=decks('b', 'c')) as generate:
            data = json.loads(fresh.table(1831, 3))
            generate.assert_called_once_with(1832, 2)
            self.assertEqual(data['decks'], ['b', 'a', 'c'])
            self.assertEqual(data['registrations'], [[[0, 1]]*432, [[0, 2]]*432, [[2, 0]]*432])
            self.assertEqual(json.loads(fresh.table(1831, 1))['decks'], ['b', 'a'])
            generate.assert_called_once()

    def test_never_reads_old_tables_for_late_slices_or_accepts_invalid_ids(self):
        with patch.object(fresh.old, 'table', side_effect=AssertionError), \
                patch.object(fresh, '_new', return_value=dict(decks=['x'], registrations=[[[-1, 0]]*432])) as new:
            for start, rounds in ((1631, 1), (1832, 0), (1832, True)):
                with self.assertRaises(ValueError):
                    fresh.table(start, rounds)
            new.assert_not_called()
            with self.assertRaisesRegex(ValueError, 'index'):
                fresh.table(6592, 1)
            new.assert_called_once_with(6592, 1)


if __name__ == '__main__':
    unittest.main()
