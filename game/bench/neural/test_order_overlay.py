"""CPU checks for the E521 order-only treatment and its paired receipts."""
from copy import copy, deepcopy
import json
from pathlib import Path
import sys
import tarfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import order_overlay as overlay


def seat(side, length, count=2):
    return SimpleNamespace(rows=[np.array([1, count, 0, 0, side], dtype=np.int16)] * length)


def batches(seqs):
    rows = [(s, i) for s in seqs for i in range(0, len(s.rows), 16)]
    return [rows[i:i+64] for i in range(0, len(rows), 64)]


def fixture():
    # The first 64 blocks contain only forced prompts. The last block
    # contains seven rows and must never move ahead of the three full groups.
    return [seat(0, 1024, 1), seat(1, 2048), seat(0, 1024), seat(1, 7)]


def receipt(seqs, enabled):
    groups = batches(seqs)
    steps = sum(len(s.rows) for s in seqs)
    choices = sum(int(r[1]) > 1 for s in seqs for r in s.rows)
    allocated = sum(map(len, groups))*16
    padding = dict(steps=dict(live=steps, allocated=allocated),
                   board=dict(live=steps, allocated=allocated),
                   actions=dict(live=steps+choices, allocated=2*allocated))
    ordered = dict(observations=steps, peaks=[1, 1], maxima=[1, 2], fallback='none', passes=[])
    log = [dict(verified=2), dict(games=2, decisions=choices, teacher_free=True, iteration=0,
                                 rollout_sha256='a'*64, behavior_sha256='b'*64)]
    for epoch in range(2):
        order = overlay.Pass(seqs, iter(groups), enabled, epoch)
        for g in order.groups:
            order.observe(g)
        ppo = dict(steps=steps, choices=choices, padding=padding)
        ppo['seat_order'] = order.finish(ppo)
        log.append(dict(ppo=ppo))
        ordered['passes'].append(dict(forward=len(groups), backward=len(groups),
                                      board=allocated, actions=2*allocated))
    return json.loads(json.dumps(log + [dict(total_s=1., ppo_no_prefill=True, ordered_ppo=ordered)]))


class OrderOverlayTest(unittest.TestCase):
    def test_intact_groups_with_frozen_forced_batch_and_tail(self):
        seqs = fixture()
        groups = batches(seqs)
        for arm, indices in [(False, [0, 1, 2, 3, 4]), (True, [0, 1, 3, 2, 4])]:
            order = overlay.Pass(seqs, iter(groups), arm, 0)
            self.assertEqual(list(map(id, order.groups)), [id(groups[i]) for i in indices])
            for group in order.groups:
                order.observe(group)
            info = order.finish(dict(steps=4103, choices=3079))
            self.assertEqual(info['moved'], 2)
            self.assertEqual(info['runner'], 2055)
            self.assertEqual(info['counts'][0], [0, 0])
            self.assertEqual(info['counts'][-1], [7, 7])
            self.assertEqual(info['used_sha256'], info['interleaved_sha256' if arm else 'baseline_sha256'])

    def test_opening_proof_and_resumed_arms(self):
        for histories in (fixture(), [seat(i % 2, 15) for i in range(4)]):
            control, treatment = [receipt(histories, arm) for arm in (False, True)]
            self.assertEqual(overlay.check(control, False), overlay.check(treatment, True, games=2))
            with self.assertRaises(ValueError):
                overlay.check(control, True)
            with self.assertRaises(ValueError):
                overlay.check(treatment, True, games=432)
        log = receipt(fixture(), True)
        for key, value in [('counts', [[0, 0]]), ('used_sha256', 'e'*64), ('blocks', 256),
                           ('interleaved_sha256', 'd'*64), ('moved', 0), ('enabled', 1)]:
            changed = deepcopy(log)
            changed[-2]['ppo']['seat_order'][key] = value
            with self.assertRaises(ValueError, msg=key):
                overlay.check(changed, True)
        log[-2] = log[-3]
        with self.assertRaises(ValueError):
            overlay.check(log, True)

    def test_reject_missing_blocks_changed_groups_and_incorrect_execution(self):
        seqs = fixture()
        groups = batches(seqs)
        with self.assertRaises(ValueError):
            overlay.Pass(seqs, groups[:-1], False, 0)
        with self.assertRaises(ValueError):
            overlay.Pass(seqs, groups[:-1] + [[groups[0][0]]], True, 0)
        with self.assertRaises(ValueError):
            overlay.Pass(seqs, groups, None, 0)
        order = overlay.Pass(seqs, groups, True, 0)
        for group in groups:
            order.observe(group)
        with self.assertRaises(ValueError):
            order.finish(dict(steps=4103, choices=3079))
        with self.assertRaises(ValueError):
            order.observe(groups[1].copy())
        groups[1].reverse()
        with self.assertRaises(ValueError):
            order.observe(groups[1])

    def test_pinned_injection_keeps_the_exact_two_shuffles_and_rng(self):
        with self.assertRaises(ValueError):
            overlay.inject(b'changed source')
        archive = HERE.parents[1]/'.neural/cloud-ordered-curve-e428/inputs.tar.gz'
        if not archive.is_file():
            self.skipTest('Optional local E428 package')
        with tarfile.open(archive, 'r|gz', bufsize=1 << 20) as tar:
            source = next(tar.extractfile(f).read() for f in tar if f.name.endswith('/bench/neural/learning.py'))
        changed = overlay.inject(source)  # Authenticate before executing either copy.
        with self.assertRaises(ValueError):
            overlay.inject(changed)
        seqs = [seat(i % 2, 33, 2 if i % 2 else 10) for i in range(864)]
        ids = {id(s): i for i, s in enumerate(seqs)}
        args = SimpleNamespace(bucket=True, batch=1024, length=16, epochs=2, entropy=.003, kl_penalty=.2)
        net = SimpleNamespace(device=SimpleNamespace(type='cpu'), train=lambda mode: None, effects=None)

        def run(data, flag):
            # Run the authenticated epoch and sampler with only the numerical
            # update replaced. Capture every block handed to that update.
            rng = np.random.default_rng(17)
            resident = SimpleNamespace(sequences=seqs)
            calls, results = [], []

            def update(net, opt, chunk, *a, **kw):
                calls[-1].append([(ids[id(s)], i) for s, i in chunk])
                n = sum(len(s.rows[i:i+16]) for s, i in chunk)
                return np.array([n, 0, 0, n] + [0]*9)

            torch = SimpleNamespace(float64=np.float64, zeros=lambda n, **kw: np.zeros(n))
            ns = dict(torch=torch, update=update, CHANGES=(), DEFAULT_MECHANICS_WEIGHT=.2,
                      copy=copy, deepcopy=deepcopy)
            code = data[data.index(b'PASS_SIX ='):data.index(b'def _host_batch(')] + data[data.index(b'def epoch('):]
            exec(compile(code, 'learning.py', 'exec'), ns)
            with patch.object(overlay, 'ENABLED', flag):
                for _ in range(2):
                    calls.append([])
                    results.append(ns['epoch'](net, object(), seqs, args, rng, rl=True, resident=resident))
            return rng.bit_generator.state, calls, results

        state, reference, _ = run(source, None)
        control = run(changed, False)
        treatment = run(changed, True)
        self.assertEqual(control[:2], (state, reference))
        self.assertEqual(treatment[0], state)
        for i, original in enumerate(reference):
            used = treatment[1][i]
            self.assertNotEqual(used, original)
            self.assertEqual(sorted(used), sorted(original))
            self.assertEqual(used[-1], original[-1])
            for key in ('baseline_sha256', 'interleaved_sha256', 'counts', 'membership_sha256'):
                self.assertEqual(control[2][i]['seat_order'][key], treatment[2][i]['seat_order'][key])


if __name__ == '__main__':
    unittest.main()
