"""The timing comparison must leave the same work in both groups."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import staging_crossover as study


class TestCrossover(unittest.TestCase):
    def test_no_opt_in_or_missing_parity_keeps_original_execution(self):
        import after_training, dispatch_trial
        with TemporaryDirectory() as temp, patch.object(study, 'PILOT', Path(temp)):
            root = Path(temp)
            self.assertIs(study.activate(root), False)
            for arm in 'ab':
                (root/(arm+'.json')).write_bytes(arm.encode())
            pins = {a: study.sha256(a.encode()).hexdigest() for a in 'ab'}
            with patch.object(after_training, 'PINS', pins):
                study.request(root)
                self.assertIs(study.activate(root), False)
                pilot = dict(verified=432, batches=1111)
                receipt = root/'pilot.json'
                receipt.write_text(json.dumps(pilot))
                with patch.object(dispatch_trial, 'report', return_value=pilot) as report:
                    self.assertEqual(study.activate(root), study.PROTOCOL)
                    report.assert_called_once_with(root, prepare=True)
                    receipt.write_text(json.dumps(dict(pilot, verified=0)))
                    with self.assertRaisesRegex(ValueError, 'pilot'):
                        study.activate(root)

    def test_balanced_realized_work_and_transition_exclusion(self):
        events = [[], []]
        timers = [[], []]
        t = 0
        for i in range(144):
            active = study.enabled(i)
            t += 300 if i % 9 == 0 else 10 if active else 12
            for slot in range(2):
                events[slot].append(dict(event='saved', index=2*i+slot, clock=t+slot))
                timers[slot].append(dict(stage_requested=active, reused_credit=True, reused_stage=active,
                                         early_stage_s=float(active), staging_s=2., decisions=3,
                                         audit_s=.5, repairs=0))
        # One proposed stage is discarded and charged to its assigned group.
        timers[0][10].update(reused_stage=False, reused_credit=False, repairs=1)
        out = study.measure(events, timers)
        self.assertEqual(out['A']['games'], 55296)
        self.assertEqual(out['B']['games'], 55296)
        self.assertEqual((out['B']['prepared'], out['B']['reused'], out['B']['repairs']), (128, 127, 1))
        self.assertEqual(out['quartet_ratios'], [1.2]*4)
        self.assertEqual(out['omit_last_ratios'], [1.2]*4)
        timers[1][0]['stage_requested'] = True
        with self.assertRaisesRegex(ValueError, 'schedule'):
            study.measure(events, timers)


if __name__ == '__main__':
    unittest.main()
