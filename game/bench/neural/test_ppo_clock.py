"""Exercise the same resident update and two independent timing summaries on CPU."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ppo_clock
from ppo_bench import operator_times
from test_belief_loss import learner, seat


class ClockTest(unittest.TestCase):
    def test_kernel_and_launcher_are_not_added_to_same_total(self):
        def event(name, kind, cpu, gpu):
            return SimpleNamespace(key=name, device_type=kind, count=1,
                                   self_cpu_time_total=cpu, self_device_time_total=gpu)

        kind = torch.autograd.DeviceType
        times = operator_times([event('ProfilerStep#4', kind.CPU, 10000, 10000),
                                event('aten::index_put_', kind.CPU, 1200, 2900),
                                event('index_kernel', kind.CUDA, 0, 2900),
                                event('unmatched', kind.CUDA, 0, 400)])
        self.assertEqual(times['cpu']['total_ms'], 1.2)
        self.assertEqual(times['device']['total_ms'], 2.9)
        self.assertEqual(times['cuda_events']['total_ms'], 3.3)
        self.assertEqual(times['device']['operators'][0]['name'], 'aten::index_put_')

    def test_exclusive_backward_spans_accept_both_orders_and_reject_overlap(self):
        def phases(tags):
            names = [*ppo_clock.PHASES[:-2], *tags, 'clip', 'adam', 'end']
            return ppo_clock.split(list(zip(names, range(len(names)))), lambda a, b: b-a)

        for a, b in (('board', 'actions'), ('actions', 'board')):
            times = phases([a+'.start', a+'.end', b+'.start', b+'.end'])
            self.assertEqual((times[a], times[b], times['backward'], sum(times.values())), (1, 1, 3, 13))
        with self.assertRaisesRegex(ValueError, 'non-overlapping'):
            phases(['board.start', 'actions.start', 'actions.end', 'board.end'])
        with self.assertRaisesRegex(ValueError, 'catalogue'):
            phases(['board.start', 'board.end'] * 2)

    def test_real_optimizer_and_two_seat_replay_keep_each_gradient_once(self):
        torch.set_num_threads(1)
        args = SimpleNamespace(length=2, batch=4, entropy=.003, kl_penalty=.2, belief_mode='none',
                               device='cpu', seed=17, epochs=2, profile=True, bucket=True)
        data = (*learner(), [seat(0), seat(1)], args)
        with patch.object(ppo_clock, 'emit') as emit:
            ppo_clock.benchmark(data)
        record = emit.call_args.kwargs
        self.assertTrue(record['exact'])
        self.assertEqual(record['updates'], 6)
        self.assertEqual(set(record['phase_ms']), set(ppo_clock.PHASES + ppo_clock.READS))
        for k in ppo_clock.READS:
            self.assertEqual(record['slots'][k], sum(m['padding'][k]['allocated'] for m in record['metrics']))
        self.assertLessEqual(record['between_ms'] + sum(record['phase_ms'].values()), 1000 * record['observed_s'])
        self.assertEqual(data[0]._index_mode, 'dense')
        self.assertFalse(data[1].state)
        self.assertFalse(data[0].text._forward_hooks)


if __name__ == '__main__':
    unittest.main()
