"""Keep the control policies unmodified and require the same first-click histories."""
from unittest import TestCase
from unittest.mock import patch

import turn_replication as rep


class TrialTest(TestCase):
    def test_diagonal_and_double_swap_reuse_the_original_worker(self):
        with patch.object(rep.play.sim,'evaluate') as original, patch.object(rep.play,'synthetic') as extra:
            for name in rep.ROLES[:4]:
                rep.simulate(None,None,dict(role=name),True)
            self.assertEqual([entry.args[-1] for entry in original.call_args_list],[False,True])
            self.assertEqual([entry.args[2]['role'] for entry in extra.call_args_list],['runner','corp'])
            with self.assertRaisesRegex(ValueError,'synthetic'):
                rep.simulate(None,None,dict(role='one'),True)

    def test_fresh_schedule_rejects_unmatched_root_or_lost_terminal(self):
        job = dict(index=1,corp='guarded',turn=6)
        root = dict(turn=6,step=100,moves=[2,1],count=3,greedy=1)
        record = dict(job,root=root,live=None)
        rep.check_jobs([record],[job],True)
        for r in (dict(record,root=None),dict(record,corp='medium'),
                  dict(record,root=dict(root,moves=[1,1])),dict(record,root=dict(root,turn=3))):
            with self.assertRaises(ValueError):
                rep.check_jobs([r],[job],True)
