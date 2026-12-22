"""Check the exact ordinary-to-Advance handoff without loading any model."""
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import advance_parents as parents
import advance_registration as field
import traverse_rule as previous


ROOT = Path('.neural/cloud-traverse-e1343')
ATTEMPT = ROOT/parents.ATTEMPT


class AdvanceParents(unittest.TestCase):
    def test_refuse_planning_attempt_or_changed_selection_before_archive_read(self):
        with patch.object(parents.source, 'seal') as read, patch('checkpoint_window.regular') as regular:
            with self.assertRaisesRegex(ValueError, 'assignment'):
                parents.seal(Path('another-attempt'))
            regular.assert_not_called()
            regular.return_value.read_bytes.return_value = b'planning'
            with self.assertRaisesRegex(ValueError, 'assignment'):
                parents.seal(ATTEMPT)
            regular.assert_called_once_with(ATTEMPT/'selection.json')
            read.assert_not_called()

    def test_new_seed_and_inherited_rate_checked_before_restore(self):
        with patch.object(parents.source, '_restore') as restore:
            for job, seeds in field.SEEDS.items():
                for i, lane in enumerate(parents.LANES):
                    args = SimpleNamespace(output=Path('.neural')/job/lane)
                    rate = previous.rate('traverse-'+job[-1], i)
                    record = dict(seed=seeds[i], rate=rate, parent=dict(rate=rate))
                    for bad in (dict(seed=seeds[1-i]), dict(rate=rate*2)):
                        with self.assertRaisesRegex(ValueError, 'seed or inherited rate'):
                            parents.restore(None, None, None, args, record | bad)
                    restore.assert_not_called()
                    parents.restore(None, None, None, args, record)
                    restore.assert_called_once_with(None, None, None, args, record)
                    restore.reset_mock()

    @unittest.skipUnless((ATTEMPT/'traverse.verified.json').is_file(), 'Needs ordinary Traverse records')
    def test_each_start_and_adam_age_matches_the_ordinary_terminal_report(self):
        saved = (ATTEMPT/'traverse.verified.json').read_bytes()
        self.assertEqual(parents.digest(saved), parents.REPORT)
        report = json.loads(saved)
        course = previous.Course((ROOT/'origins.json').read_bytes(), parents.MANIFEST)
        expected = {}
        for job, device in zip(field.SEEDS, report['devices'], strict=True):
            prior = 'traverse-'+job[-1]
            self.assertEqual(device['job'], prior)
            pair = expected[job] = {}
            for slot, lane in enumerate(parents.LANES):
                origin = parents.lineage(course, job, lane)
                stats = device['training'][lane]
                self.assertEqual((origin['job'], origin['lane'], origin['initial'], origin['rate']),
                                 (prior, slot, stats['parent'], stats['rate']))
                pair[lane] = dict(origin, checkpoint=device['endpoints'][lane],
                                  archive=device['archive'], adam_steps=stats['steps'])
        raw = parents.canonical(dict(version=1, updates=240, plan=parents.PLAN, launch=parents.LAUNCH,
                                     report=parents.digest(parents.canonical(report)), parents=expected))
        self.assertEqual(parents.decode(raw, parents.PARENTS), expected)
        with patch.object(parents, '_terminal', return_value=(raw, {})):
            self.assertEqual(parents.seal(ATTEMPT), (raw, {}))
        expected['advance-a']['lane1']['adam_steps'] += 1
        changed = parents.canonical(dict(json.loads(raw), parents=expected))
        with patch.object(parents, '_terminal', return_value=(changed, {})):
            with self.assertRaisesRegex(ValueError, 'optimizer manifest'):
                parents.seal(ATTEMPT)


if __name__ == '__main__':
    unittest.main()
