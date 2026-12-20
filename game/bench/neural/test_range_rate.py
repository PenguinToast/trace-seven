"""E712 lane isolation and E542 continuation checks with inert checkpoint data."""
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_range as worker
import range_parents
import range_rate as rate


class RangeRateTest(unittest.TestCase):
    def test_worker_and_sparse_windows_remain_separate_from_e542(self):
        span = worker.span
        self.assertEqual(worker.SEEDS, rate.SEEDS)
        self.assertEqual(len(set(worker.WORKLOADS.values())), 4)
        self.assertEqual(set(worker.WORKLOADS), {f'{k}-{i}' for k in worker.SEEDS for i in (0, 1)})
        for key, source in [('warm_rate.py', rate), ('range_parents.py', range_parents)]:
            raw = Path(source.__file__).read_bytes().replace(b'\r\n', b'\n')
            self.assertEqual(sha256(raw).hexdigest(), worker.SCRIPTS[key])
        for name, pair in worker.SEEDS.items():
            parent = rate.PARENTS[name]
            self.assertEqual(parent['checkpoint'], worker.PARENTS[name])
            self.assertEqual(parent['initial'], span.PARENTS[parent['job']])
            self.assertEqual(parent['seed'], span.SEEDS[parent['job']][parent['lane']])
            self.assertEqual(parent['workload'], span.WORKLOADS[f"{parent['job']}-{parent['lane']}"])
            self.assertNotIn(parent['workload'], worker.WORKLOADS.values())
            cmd = ['native_trial.py', '.neural/'+name, '--window-curve', '240', '--scratch',
                   f'.neural/study/{name}/parent.pt', '--past', worker.PAST, '--exe', worker.EXE]
            job = worker.job(cmd)
            self.assertEqual(job, worker.job([*cmd, '--smoke']))
            with self.assertRaises(ValueError):
                span.job(cmd)
            for i, seed in enumerate(pair):
                with self.assertRaises(ValueError):
                    rate.assignment(seed, f'lane{1-i}', 'other')
            for smoke in (False, True):
                with worker.worker(), span._worker(smoke):
                    self.assertEqual(worker.span_window.NAMES, tuple(worker.SEEDS))
                    self.assertEqual(span.window_worker.__file__, worker.__file__)
                    self.assertEqual(span.warm.SEEDS, worker.SEEDS)
                    self.assertEqual(span.job(cmd), job)
                self.assertEqual(worker.span_window.NAMES, ('span-a', 'span-b'))
                self.assertEqual(span.SEEDS['span-a'], (769, 773))

    def test_only_the_selected_extract_may_start_each_pair(self):
        root = Path(self.enterContext(TemporaryDirectory())).resolve()
        self.enterContext(patch.object(range_parents, 'ROOT', root))
        for file, name in [('a0.pt', 'range-a'), ('b1.pt', 'range-b')]:
            raw = name.encode()
            (root/file).write_bytes(raw)
            with patch.dict(rate.PARENTS[name], checkpoint=sha256(raw).hexdigest()):
                self.assertEqual(range_parents.parent_bytes(name), raw)
                (root/file).write_bytes(b'other')
                with self.assertRaisesRegex(ValueError, 'checkpoint'):
                    range_parents.parent_bytes(name)

    def test_full_and_smoke_schedules_reject_a_single_sibling_round(self):
        base = Path(self.enterContext(TemporaryDirectory())).resolve()
        for name, seeds in worker.SEEDS.items():
            root = base/name
            root.mkdir()
            checkpoint = root/'scratch.pt'
            checkpoint.write_bytes(name.encode())
            self.enterContext(patch.dict(rate.PARENTS[name], checkpoint=sha256(name.encode()).hexdigest()))
            for slot, seed in enumerate(seeds):
                lane = f'lane{slot}'
                for device, rounds, games in [('cpu', 4, 2), ('cuda', 240, 432)]:
                    args = SimpleNamespace(
                        output=root/lane, workload=root/(lane+'-workload.json'), checkpoint=checkpoint,
                        device=device, iterations=rounds, seed=seed, parallel=min(games, 384),
                        audit_workers=min(games, 12), transfer=False, lr=rate.BASE, epochs=2, length=16,
                        batch=1024, kl_penalty=.2, entropy=.003, forced_passes=True, current_links=True,
                        ppo_no_prefill=True, stream_audit=True, persistent_audit=True, overlap_credit=True,
                        catalogue_padding=True, packed_rollout=True, defer_hashes=True, repair_mismatches=True)
                    rows = [dict(seed=f'{name}-{slot}/{i}/0', games=games) for i in range(rounds)]
                    raw = json.dumps(dict(rounds=rows)).encode()
                    spec = dict(profile=rate.PROFILE)
                    record = rate.admit(args, spec, raw, rows)
                    self.assertEqual(record, rate.assignment(seed, lane, sha256(raw).hexdigest()))
                    rows[-1]['seed'] = f'{name}-{1-slot}/{rounds-1}/0'
                    with self.assertRaisesRegex(ValueError, 'settings'):
                        rate.admit(args, spec, json.dumps(dict(rounds=rows)).encode(), rows)

    def test_old_parent_and_new_restart_have_distinct_age_and_assignment_checks(self):
        net = SimpleNamespace(spec={}, config={}, named_parameters=lambda: [('x', 1)])
        restore = Mock()
        helper = SimpleNamespace(_names=lambda *_: [['x']], _optimizer=restore)
        self.enterContext(patch.dict(sys.modules, native_resume=helper))
        for name, pair in rate.SEEDS.items():
            pin = rate.PARENTS[name]
            args = SimpleNamespace(checkpoint=Path('.neural', name, 'scratch.pt'), iterations=4, device='cpu')
            record = rate.assignment(pair[1], 'lane1', 'fresh')
            old = dict(seed=pin['seed'], workload=pin['workload'], rate=rate.BASE,
                       parent=dict(checkpoint=pin['initial']))
            meta = dict(source='.neural/'+pin['job']+'/scratch.pt', games=103680, teacher_free=True,
                        profile=rate.PROFILE, ppo_no_prefill=True, catalogue_padding=True, warm_rate=old)
            slot = dict(step=SimpleNamespace(item=lambda: pin['adam_steps']))
            state = dict(metadata=meta, schema={}, config={}, step=480, model={'x': 1},
                         optimizer=dict(state={0: slot}))
            restore.reset_mock()
            rate.restore(net, None, state, args, record)
            restore.assert_called_once()
            with patch.dict(old, seed=pair[1]), self.assertRaisesRegex(ValueError, 'E542'):
                rate.restore(net, None, state, args, record)
            with patch.dict(slot, step=SimpleNamespace(item=lambda: 0)), self.assertRaisesRegex(ValueError, 'age'):
                rate.restore(net, None, state, args, record)
            state['step'] = 2
            meta.update(source=str(args.checkpoint), games=2, warm_rate=record)
            rate.restore(net, None, state, args, record)
            restore.assert_called_once()
            other = rate.assignment(pair[0], 'lane0', 'other')
            with self.assertRaisesRegex(ValueError, 'restart'):
                rate.restore(net, None, state, args, other)


if __name__ == '__main__':
    unittest.main()
