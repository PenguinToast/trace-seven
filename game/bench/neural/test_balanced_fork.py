"""E1435. Balanced settings and receipts must not alter the original wave."""
from ast import literal_eval
from copy import deepcopy
import unittest
from unittest.mock import patch

import balanced_fork as study
from test_fork_receipt import sample


class BalancedFork(unittest.TestCase):
    def test_only_schedule_and_pin_change(self):
        rows = [dict(learner=job+'/'+lane, lane=lane) for job in study.baseline.ORDER for lane in study.ORDERS]
        for wave in range(2):
            arms = {r['learner']: (study.baseline.ORDER[r['learner'].split('/')[0]][wave],
                                   i, 3e-6 if i in (0, 3) else 6e-6, str(i)*64, 'deal'+str(i))
                    for i, r in enumerate(rows)}
            d = dict(PIN=study.baseline.PIN, WAVE=wave, ARMS=arms, EXE='same')
            text = ''.join(f'{k} = {v!r}\n' for k, v in d.items())
            with (patch.object(study.fork_overlay, 'settings', return_value=text) as generate,
                  patch.object(study.queue_fork, 'SETTINGS', (study.baseline.digest(text.encode()),)*2)):
                payload = study.settings(dict(rows=rows), wave)
                generated = {k: literal_eval(v) for k, v in
                             (line.split(' = ', 1) for line in payload.decode().splitlines())}
                self.assertEqual(generated['PIN'], study.PIN)
                self.assertNotEqual(generated['PIN'], d['PIN'])
                self.assertEqual((generated['WAVE'], generated['EXE']), (wave, 'same'))
                for name, row in generated['ARMS'].items():
                    self.assertEqual(row[1:], arms[name][1:])
                    self.assertEqual(row[0], 'paired' if name.endswith(str(wave)) else 'single')
                generate.return_value = text+'\n'
                with self.assertRaises(ValueError):
                    study.settings(dict(rows=rows), wave)

    def test_marker_is_bound_to_learner_mode_wave_and_new_pin(self):
        for job in study.baseline.ORDER:
            for slot in range(2):
                lane = 'lane'+str(slot)
                for wave in range(2):
                    good = sample(wave=slot ^ wave)
                    good[-1]['planning'].update(learner=job+'/'+lane, wave=wave, pin=study.PIN)
                    study.check(good, job, lane, wave)
                    with self.assertRaises(ValueError):
                        study.fork_receipt.check(good, job, lane, wave)
                    for fields in (dict(pin=study.baseline.PIN), dict(wave=1-wave),
                                   dict(learner=job+'/lane'+str(1-slot)), dict(alternatives=1)):
                        bad = deepcopy(good)
                        bad[-1]['planning'].update(fields)
                        with self.assertRaises(ValueError):
                            study.check(bad, job, lane, wave)
        # Original consumers still see the locked job-level assignments.
        for w in (0, 1):
            study.fork_receipt.check(sample(wave=w), 'traverse-a', 'lane0', w)

    def test_count_only_estimate_conserves_supplementary_work(self):
        r = study.estimate(11., 3.)
        self.assertEqual(sum(r['balanced_s']), sum(r['original_s']))
        self.assertEqual((r['original_gap_s'], r['balanced_gap_s'], r['ideal_wall_saved_s']), (8., 0., 4.))
        with self.assertRaises(ValueError):
            study.estimate(-1, 2)


if __name__ == '__main__':
    unittest.main()
