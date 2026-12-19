"""E379 pairs must retain the converted full references and separate control caches."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_queue
import panel_pair_plan as plan


def source():
    trial = '.neural/bounded-ab-source/bench/neural/native_trial.py'
    return [dict(name=name, args=[trial, '.neural/'+name, '--horizon-order', order, '--current-links',
                                  '--scratch', '.neural/long-f/horizon-scratch.pt',
                                  '--past', '.neural/long-d/horizon-past.pt',
                                  '--exe', '.neural/progress-e367', '--training-seed', seed],
                 outputs=['.neural/'+name, '.neural/'+name+'-controls'])
            for name, order, seed in [('horizon-g', 'control-first', '479'), ('horizon-h', 'scaled-first', '487')]]


class PanelPairPlan(unittest.TestCase):
    def test_crossover_uses_only_the_original_references_and_disjoint_outputs(self):
        old = source()
        jobs = plan.jobs(old)
        self.assertEqual(old, source())
        self.assertEqual(len(jobs), 2)
        for spec, name, order in zip(jobs, ('panel-a', 'panel-b'), ('serial-first', 'overlap-first')):
            root = '.neural/'+name
            self.assertEqual(spec['name'], name)
            self.assertEqual(spec['outputs'], [root, root+'-controls'])
            self.assertEqual(spec['args'], [old[0]['args'][0], root, '--panel-pair', order, *old[0]['args'][5:11]])
            self.assertEqual(cloud_queue.harness_for(spec), 'queue_panel_pair.py')

    def test_refuse_mixed_checkpoints_or_reversed_assignments(self):
        with self.assertRaises(ValueError):
            plan.jobs(source()[::-1])
        for flag, bad in (('--scratch', plan.SCRATCH), ('--past', plan.PAST), ('--exe', '.neural/progress-e320')):
            old = source()
            args = old[1]['args']
            args[args.index(flag)+1] = bad
            with self.subTest(flag=flag), self.assertRaisesRegex(ValueError, flag):
                plan.jobs(old)
        old = source()
        old[0]['args'].extend(['--scratch', plan.SCRATCH])
        with self.assertRaises(ValueError):
            plan.jobs(old)
