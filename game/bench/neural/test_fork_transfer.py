"""Only use the exact selected endpoints to rebuild later forks."""
from contextlib import chdir
from pathlib import Path
import random
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_delta as transfer
import dual_queue as dual
import forecast_plan
import stride_plan


class ForkTransfer(unittest.TestCase):
    def test_worker_paths_match_all_four_stride_lanes_and_forecast_subset(self):
        self.assertEqual(transfer.STRIDE_END, stride_plan.LAUNCH)
        roots = {k: dual.directory_for(stride_plan.LAUNCH, str(i)) for i, k in enumerate(stride_plan.SEEDS)}
        actual = {}
        for job, path in forecast_plan.paths():
            old, slot, *_ = forecast_plan.parents.STREAMS[job]
            actual[path] = f'{roots[old]}/.neural/{old}/lane{slot}/0239.pt'
        self.assertEqual(transfer.FORK_SOURCES['forecast'], actual)
        credit = {path.replace('stride-', 'credit-'): f'{roots[job]}/.neural/{job}/{lane}/0239.pt'
                  for job, lane, path in stride_plan.paths()}
        self.assertEqual(transfer.FORK_SOURCES['credit'], credit)
        with self.assertRaises(ValueError):
            transfer._route(False, True, 'credit')

    def test_cache_reuses_credit_endpoints_and_never_the_replay_handoff(self):
        import anchor_plan
        import cache_plan
        credit = cache_plan.previous
        self.assertIn(cache_plan.TARGET.name, transfer.ENDPOINT_RUNS)
        fork = transfer.FORKS[cache_plan.TARGET.name]
        launch, prior, sources = transfer._route(False, False, fork)
        self.assertEqual((launch, prior), (credit.LAUNCH, transfer.CREDIT_BASE))
        self.assertNotEqual(launch, anchor_plan.LAUNCH)
        roots = {k: dual.directory_for(launch, str(i)) for i, k in enumerate(credit.SEEDS)}
        expected = {path: f'{roots[old]}/.neural/{old}/{lane}/0239.pt'
                    for job, lane, path in cache_plan.paths() for old in [job.replace('cache-', 'credit-')]}
        self.assertEqual(sources, expected)
        args = (None, 'ssh', dual.directory_for(cache_plan.LAUNCH, 'inputs'),
                cache_plan.TARGET/'inputs.tar.gz', 'a'*64, [(anchor_plan.TARGET, anchor_plan.LAUNCH)], None)
        with patch.object(dual, 'execute') as command:
            self.assertEqual(transfer.stage_delta(*args), ('ssh', None))
            command.assert_not_called()

    def test_context_reuses_only_the_two_lower_rate_credit_endpoints(self):
        import cache_plan
        import context_plan
        import credit_rule
        credit = cache_plan.previous
        self.assertIn(context_plan.TARGET.name, transfer.ENDPOINT_RUNS)
        fork = transfer.FORKS[context_plan.TARGET.name]
        launch, prior, sources = transfer._route(False, False, fork)
        self.assertEqual((launch, prior), (credit.LAUNCH, cache_plan.parents.INPUTS))
        self.assertNotEqual(launch, cache_plan.LAUNCH)
        expected = {}
        for name, path in context_plan.paths():
            job, lane, seed, pin = context_plan.parents.STREAMS[name]
            self.assertEqual((seed, pin), (credit.SEEDS[job][lane], credit.WORKLOADS[f'{job}-{lane}']))
            self.assertEqual(credit_rule.rate(job, lane), 3e-6)
            slot = list(credit.SEEDS).index(job)
            root = dual.directory_for(launch, str(slot))
            expected[path] = f'{root}/.neural/{job}/lane{lane}/0239.pt'
        self.assertEqual(len(expected), 2)
        self.assertEqual(sources, expected)
        # Even if a cache handoff is available, wait for a verified E991
        # source or fall back to ordinary input staging.
        args = (None, 'ssh', dual.directory_for('b'*64, 'inputs'), context_plan.TARGET/'inputs.tar.gz',
                'a'*64, [(cache_plan.TARGET, cache_plan.LAUNCH)], None)
        with patch.object(dual, 'execute') as command:
            self.assertEqual(transfer.stage_delta(*args), ('ssh', None))
            command.assert_not_called()

    def test_refuse_partial_and_swapped_parent_sets_before_publication(self):
        root = Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        self.enterContext(chdir(root))
        old = root/'old.tar.gz'
        transfer._base(old, dict.fromkeys(transfer.SOURCES, b'before'))
        for fork, sources in transfer.FORK_SOURCES.items():
            target, bundle = root/(fork+'.tar.gz'), root/(fork+'.delta')
            bodies = {k: random.Random(i).randbytes(32768) for i, k in enumerate(sources)}
            paths = {k: str(root/f'{i}.pt') for i, k in enumerate(sources)}
            for k, name in paths.items():
                Path(name).write_bytes(bodies[k])
            transfer._base(target, bodies, fork=fork)
            info, pins = transfer.prepare(target, dual.digest(target), old, bundle, fork=fork)
            output = root/(fork+'-out.tar.gz')
            with patch.dict(transfer.FORK_SOURCES, {fork: paths}):
                for wrong in (pins[:-1], pins[::-1]):
                    with self.assertRaises(ValueError):
                        transfer.apply(bundle, old, output, wrong, fork=fork)
                    self.assertFalse(output.exists())
                self.assertEqual(transfer.apply(bundle, old, output, pins, fork=fork), info)
                self.assertEqual(output.read_bytes(), target.read_bytes())
