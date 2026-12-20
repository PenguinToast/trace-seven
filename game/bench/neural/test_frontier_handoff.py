"""E849. Both new starts must carry the selected E712 policy and its AdamW state."""
from pathlib import Path
import sys
import tarfile
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import e769_inputs
import frontier_plan as plan
import frontier_rule
import queue_frontier
import queue_stream


SEALED = plan.source.TARGET/'inputs.tar.gz'


class FrontierHandoff(unittest.TestCase):
    def test_dispatch_uses_only_the_two_new_parents_and_restores_the_prior_queue(self):
        old = queue_stream.SEEDS, queue_stream.PARENTS, queue_stream.CROSSOVER
        for job in plan.jobs():
            name, seeds = job['name'], plan.SEEDS[job['name']]
            parent = frontier_rule.PARENTS[name]
            self.assertEqual((parent['checkpoint'], parent['adam_steps']),
                             (e769_inputs.HASHES[name[-1]], e769_inputs.AGES[name[-1]]))
            self.assertNotIn(parent['checkpoint'], queue_stream.PARENTS.values())
            for slot, seed in enumerate(seeds):
                workload = plan.WORKLOADS[f'{name}-{slot}']
                self.assertNotIn(workload, queue_stream.WORKLOADS.values())
                with self.assertRaises(ValueError):
                    frontier_rule.assignment(seed, f'lane{1-slot}', workload)

            def admit(args):
                self.assertEqual(queue_stream.job(args), job)
                self.assertEqual(queue_stream.PARENTS[name], parent['checkpoint'])
                self.assertIs(queue_stream.CROSSOVER, plan.CROSSOVER)
                self.assertEqual(queue_stream.__file__, queue_frontier.__file__)

            with patch.object(queue_stream, 'main', admit):
                queue_frontier.main(job['args'])
            self.assertEqual(old, (queue_stream.SEEDS, queue_stream.PARENTS, queue_stream.CROSSOVER))

    @unittest.skipUnless(SEALED.is_file(), 'Requires E844 source')
    def test_later_parent_requires_all_240_updates_and_the_exact_optimizer_age(self):
        with tarfile.open(SEALED, 'r:gz') as archive:
            source = archive.extractfile(plan.PREFIX+'warm_rate.py').read()
        code = frontier_rule.inject(source)
        with self.assertRaisesRegex(ValueError, 'E844'):
            frontier_rule.inject(code)
        loader = {}
        helper = SimpleNamespace(_optimizer=Mock(), _names=lambda *_: [['x']])
        with patch.dict(sys.modules, stream_rule=frontier_rule, native_resume=helper):
            exec(compile(code, 'warm_rate.py', 'exec'), loader)
            model = SimpleNamespace(spec={}, config={}, named_parameters=lambda: [('x', 1)])
            for name, pair in plan.SEEDS.items():
                pin = frontier_rule.PARENTS[name]
                root = Path('.neural')/name
                args = SimpleNamespace(output=root/'lane1', checkpoint=root/'scratch.pt', seed=pair[1],
                                       epochs=2, entropy=.003, lr=3e-6, device='cpu', iterations=4)
                record = frontier_rule.assignment(args.seed, 'lane1', plan.WORKLOADS[name+'-1'])
                origin = dict(seed=pin['seed'], workload=pin['workload'], rate=args.lr,
                              parent=dict(checkpoint=pin['initial']))
                meta = dict(source='.neural/'+pin['job']+'/scratch.pt', games=103680, teacher_free=True,
                            profile=loader['PROFILE'], ppo_no_prefill=True, catalogue_padding=True, warm_rate=origin)
                step = Mock()
                step.item.return_value = pin['adam_steps']
                state = dict(step=480, schema={}, config={}, metadata=meta, model={'x': 1},
                             optimizer=dict(state={0: dict(step=step)}))
                restore = loader['restore']
                helper._optimizer.reset_mock()
                restore(model, None, state, args, record)
                with self.assertRaisesRegex(ValueError, 'E712'):
                    restore(model, None, dict(state, step=80, metadata=dict(meta, games=17280)), args, record)
                step.item.return_value -= 1
                with self.assertRaisesRegex(ValueError, 'optimizer order or age'):
                    restore(model, None, state, args, record)
                helper._optimizer.assert_called_once()


if __name__ == '__main__':
    unittest.main()
