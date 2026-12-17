import unittest
from timing import PROFILES, assignments, summary, timing_probe


class TimingTests(unittest.TestCase):
    def test_live_ice_only_changes_compact_inputs_and_preserves_pass_control(self):
        for name, (manual, selective, compact, skip) in PROFILES.items():
            old = dict(compact=compact, forcedPasses=skip)
            self.assertEqual(timing_probe(compact, skip), old)
            current = timing_probe(compact, skip, live_ice=True)
            if name in ('compact', 'passes'):
                self.assertEqual((manual, selective), (True, False))
                self.assertEqual(current, dict(compact=True, forcedPasses=name == 'passes', liveIce=True))
            else:
                self.assertEqual(current, old)

    def test_paired_results_keep_wins_losses_and_seats_separate(self):
        jobs = assignments(8)
        ref = [dict(winner='corp', timing=dict(prompts=10, choices=5, passes=0),
                    lists=[j['index'] % 4, 'runner']) for j in jobs]
        current = [dict(r, winner='runner' if i in (2, 4) else 'corp') for i,r in enumerate(ref)]
        result = summary(jobs, current, ref)
        self.assertEqual(result['seats']['corp']['hard'], dict(wins=7, changes=[0, 1]))
        self.assertEqual(result['seats']['runner']['guarded'], dict(wins=1, changes=[1, 0]))
        self.assertEqual(result['choices'], 240)
        for change in (dict(winner=None), dict(lists=['different', 'runner'])):
            self.assertRaises(ValueError, summary, jobs, [dict(current[0], **change), *current[1:]], ref)
        self.assertRaises(ValueError, summary, jobs, current[:-1], ref)
        self.assertRaises(ValueError, assignments, 7)
