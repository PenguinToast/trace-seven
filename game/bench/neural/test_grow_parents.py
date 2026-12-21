"""E1201. Protect the Sustain lane mapping, optimizer ages and manifest."""
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import grow_parents as parents
from grow_registration import SEEDS


class GrowParents(unittest.TestCase):
    def test_terminal_handoff_needs_both_pins(self):
        with patch.object(parents.source, 'seal', return_value=(b'other endpoints', {})) as seal:
            with patch.object(parents, 'REPORT', 'a'*64), self.assertRaisesRegex(ValueError, 'terminal report'):
                parents.seal(Path('unused'))
            seal.assert_not_called()
            with self.assertRaisesRegex(ValueError, 'optimizer manifest'):
                parents.seal(Path('unused'))

    def test_restore_checks_lane_seed_and_inherited_rate_before_loading(self):
        with patch.object(parents.source, '_restore') as restore:
            for job, seeds in SEEDS.items():
                for i, lane in enumerate(parents.LANES):
                    args = SimpleNamespace(output=Path(job)/lane)
                    rate = (3e-6, 6e-6)[i if job == 'grow-a' else 1-i]
                    assignment = dict(seed=seeds[i], rate=rate, parent=dict(rate=rate))
                    parents.restore(None, None, None, args, assignment)
                    for changed in (dict(seed=seeds[1-i]), dict(rate=rate*2)):
                        with self.assertRaisesRegex(ValueError, 'seed or inherited rate'):
                            parents.restore(None, None, None, args, assignment | changed)
            self.assertEqual(restore.call_count, 4)

    @unittest.skipUnless(Path('.neural/cloud-sustain-e1148/origins.json').is_file(), 'Operator E1148 receipts')
    def test_signed_sustain_origins_and_adam_ages_in_device_order(self):
        import sustain_rule
        root = Path('.neural/cloud-sustain-e1148')
        proof, = root.glob('attempt-*/sustain.verified.json')
        self.assertEqual(parents.digest(proof.read_bytes()), parents.REPORT)
        report = json.loads(proof.read_bytes())
        course = sustain_rule.Course((root/'origins.json').read_bytes(), parents.MANIFEST)
        starts = {}
        for job, device in zip(SEEDS, report['devices'], strict=True):
            pair = starts[job] = {}
            for i, lane in enumerate(parents.LANES):
                base = parents.lineage(course, job, lane)
                stats = device['training'][lane]
                self.assertEqual((base['job'], base['lane'], base['initial'], base['rate']),
                                 (device['job'], i, stats['parent'], stats['rate']))
                pair[lane] = dict(base, adam_steps=stats['steps'], archive=device['archive'],
                                  checkpoint=device['endpoints'][lane])
                with self.assertRaisesRegex(ValueError, 'swapped'):
                    parents.admit(pair[lane], job, lane, b'wrong endpoint')
        doc = dict(version=1, updates=240, plan=parents.PLAN, launch=parents.LAUNCH,
                   report=parents.digest(parents.canonical(report)), parents=starts)
        raw = parents.canonical(doc)
        self.assertEqual(parents.decode(raw, parents.PARENTS), starts)
        pair = starts['grow-b']
        pair['lane0'], pair['lane1'] = pair['lane1'], pair['lane0']
        changed = parents.canonical(doc)
        with self.assertRaisesRegex(ValueError, 'lineage'):
            parents.decode(changed, parents.digest(changed))


if __name__ == '__main__':
    unittest.main()
