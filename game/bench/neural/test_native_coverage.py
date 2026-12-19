import json
from pathlib import Path
import tempfile
import unittest

from native_coverage import profile_flags, recovery_ids


class CoverageTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.path = Path(temp.name) / '0000.json'
        self.spec = dict(games=3, seed='fresh', pairs=[[i, i] for i in range(3)])
        self.audit = dict(replayed=[0, 2], disputed=[0],
                          checked=[dict(deal=i, steps=2, passes=1) for i in range(3)])
        self.write('audit', self.audit)
        self.write('choices', [[0], [1], [2]])
        self.write('provisional', [[2], [1], []])
        self.write('disputed', [[2], [1], []])
        self.write('disputes', {'0': dict(native=dict(i=0), referee=dict(deal=0))})
        for kind, ids in [('referee', [0]), ('retry', [2]), ('combined', [0, 2])]:
            self.write(kind, dict(seed='fresh', games=len(ids), ordinals=ids,
                                  pairs=[self.spec['pairs'][i] for i in ids]))

    def write(self, kind, data):
        self.path.with_suffix(f'.{kind}.json').write_text(json.dumps(data), encoding='utf8')

    def test_access_and_corp_are_separate_extensions_of_the_pass_profile(self):
        self.assertEqual(profile_flags('manual-compact-6-pass'), ())
        self.assertEqual(profile_flags('manual-compact-7-pass'), ('--corp-text',))
        self.assertEqual(profile_flags('manual-compact-8-pass'), ('--access-links',))
        self.assertEqual(profile_flags('manual-compact-9-pass'), ('--current-links',))
        self.assertEqual(profile_flags('manual-compact-10-pass'), ('--structured-runs',))
        self.assertEqual(profile_flags('manual-compact-11-pass'), ('--linked-choices',))
        for invalid in ('manual-compact-8', 'manual-compact-9', 'manual-compact-10', 'manual-compact-11',
                        'manual-compact-12-pass', None):
            self.assertRaises(ValueError, profile_flags, invalid)

    def test_one_stop_one_dispute_one_unchanged(self):
        self.assertEqual(recovery_ids(self.path, self.spec),
                         dict(seed='fresh', direct=1, stopped=[2], disputed=[0]))

    def test_reject_unrepaired_or_duplicate_dispute(self):
        for ids in ([1], [0, 0], [-1]):
            self.write('audit', dict(self.audit, disputed=ids))
            with self.assertRaisesRegex(ValueError, 'replacement IDs'):
                recovery_ids(self.path, self.spec)

    def test_reject_mutation_of_clean_game(self):
        self.write('choices', [[0], [0], [2]])
        with self.assertRaisesRegex(ValueError, 'direct game'):
            recovery_ids(self.path, self.spec)

    def test_reject_recovery_with_wrong_registered_lists(self):
        self.write('retry', dict(seed='fresh', games=1, ordinals=[2], pairs=[[0, 0]]))
        with self.assertRaisesRegex(ValueError, 'scheduled deals'):
            recovery_ids(self.path, self.spec)
