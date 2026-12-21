"""E1174. Check the joint receipt and primary-only interception on CPU."""
from contextlib import contextmanager, nullcontext
from copy import deepcopy
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import route_gate as gate
import stock_gate


KEY = (384, 160, 32)
SIZE = 7*384*160
RAW = 2*300*(4+48+32*5+36*6)


def marker(device, slot, i, *, start=0, smoke=False, cold=False):
    active = not smoke and gate.enabled(device, i)
    full = active and gate.checked(device, i, start)
    values = dict(behavior_sha256='b'*64, rollout_sha256='a'*64)
    log = [dict(iteration=i, games=2 if smoke else 432, decisions=10, teacher_free=True, **values),
           dict(ppo=dict(choices=10)), dict(ppo=dict(choices=10)),
           dict(warm_rate=dict(seed=77), shared=dict(device='cpu' if smoke else 'cuda'))]
    who = dict(job=gate.JOBS[device], lane=f'lane{slot}', iteration=i)
    stats = None
    if active:
        stats = dict(calls=2, rows=578, captures=int(cold), checked=2 if full else int(cold),
                     bytes=2*SIZE, route_ns=50000, dense_calls=1, dense_rows=300,
                     shapes={'384x160x32': dict(calls=2, rows=578, cold=300 if cold else 0)})
    cold_dense = start == i and not smoke
    extra = RAW if cold_dense else 0
    payload = 140000+extra+(2*SIZE if active else 0)
    raw = None if smoke else dict(frames=3, rows=878, cold=300 if cold_dense else 0,
                                  dynamic=0, indexed=578 if cold_dense else 878,
                                  indexed_bytes=140000, upload_bytes=payload)
    upload = dict(**who, indexed=not smoke, arena=dict(upload_bytes=payload), primary=raw)
    proof = dict(**who, device=device, slot=slot, seed=77, start=start,
                 enabled=active, checked=full, router=gate.PIN if active else None,
                 dense_captures=int(cold_dense), unindexed_bytes=extra,
                 timed=i >= 8 and start == 0 and not cold_dense and not (active and (full or cold)),
                 memory=None if smoke else dict(total=24 << 30, start=3 << 30, end=4 << 30,
                                                peak_reserved=5 << 30, peak_allocated=4 << 30,
                                                captures=[4 << 30] if cold and active else []),
                 stats=stats, **values)
    return proof, dict(log=log, upload=upload, slot=slot)


class Cross(unittest.TestCase):
    def test_small_batches_use_no_routing_storage(self):
        class Router:
            def route(self, body, rows):
                return len(rows)
        router = Router()
        with gate.large_frames(Router):
            self.assertIsNone(router.route(None, range(256)))
            self.assertEqual(router.route(None, range(257)), 257)
            self.assertEqual(router.route(None, range(384)), 384)
        self.assertEqual(router.route(None, range(256)), 256)

    def test_reject_excess_residency_and_unmeasured_recordings(self):
        proof, opts = marker(1, 1, 8, cold=True)
        for change in ({'peak_reserved': 7 << 30}, {'peak_allocated': 6 << 30},
                       {'captures': []}, {'captures': [6 << 30]}, {'start': True}):
            with self.subTest(change=change), self.assertRaises(ValueError):
                gate.verify(dict(proof, memory=dict(proof['memory'], **change)), 1, 8, False, **opts)
        proof['stats']['shapes']['256x160x32'] = proof['stats']['shapes'].pop('384x160x32')
        with self.assertRaisesRegex(ValueError, 'Unknown routed bucket'):
            gate.verify(proof, 1, 8, False, **opts)

    def test_full_schedule_including_restored_shell(self):
        original = stock_gate.enabled
        with patch.object(stock_gate, 'enabled', return_value=True):
            for device in (0, 1):
                self.assertEqual([gate.enabled(device, i) for i in range(8)],
                                 [True, True] + [bool((i+device) % 2) for i in range(2, 8)])
                self.assertEqual([gate.enabled(device, i) for i in range(8, 40)],
                                 [original(device, i) for i in range(8, 40)])
                for slot in (0, 1):
                    for restart in (0, 8, 13, 30):
                        known, proofs = False, []
                        for i in range(40):
                            if i == restart:
                                known = False
                            start = restart if i >= restart else 0
                            p, opts = marker(device, slot, i, start=start, cold=not known)
                            gate.verify(p, device, i, False, **opts)
                            known |= p['enabled']
                            proofs.append(p)
                        gate.verify_series(proofs, device, slot)
                        if restart:
                            actual = [x for x in proofs[restart:] if x['enabled']]
                            self.assertTrue(all(x['checked'] for x in actual[:2]))
                            self.assertFalse(any(x['timed'] for x in proofs[restart:]))
                        else:
                            self.assertEqual(sum(x['timed'] for x in proofs), 32)
                            self.assertEqual(sum(x['timed'] and x['enabled'] for x in proofs), 16)

    def test_invalid_timing_receipts_and_graph_reuse(self):
        p, opts = marker(1, 1, 8, cold=True)
        gate.verify(p, 1, 8, False, **opts)
        for key, replacement in [('slot', 0), ('iteration', 9), ('job', 'route-a'), ('seed', 11),
                                 ('router', 'c'*64), ('timed', True), ('behavior_sha256', 'b'*63),
                                 ('unindexed_bytes', 1), ('start', 7), ('enabled', False)]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                gate.verify(dict(p, **{key: replacement}), 1, 8, False, **opts)
        for key in gate.COUNTERS:
            damaged = deepcopy(p)
            damaged['stats'][key] = 0
            with self.subTest(key=key), self.assertRaises(ValueError):
                gate.verify(damaged, 1, 8, False, **opts)
        bad = deepcopy(p)
        bad['stats']['shapes']['384x160x32']['cold'] = 64
        with self.assertRaises(ValueError):
            gate.verify(bad, 1, 8, False, **opts)
        proofs = [marker(1, 1, i, cold=i == 0)[0] for i in range(9)]
        gate.verify_series(proofs, 1, 1)
        with self.assertRaisesRegex(ValueError, 'recapture'):
            gate.verify_series([*proofs[:8], p], 1, 1)
        proofs[6]['start'] = 3
        with self.assertRaisesRegex(ValueError, 'restart'):
            gate.verify_series(proofs, 1, 1)

    def test_weight_rebinding_is_detected_even_if_module_is_unchanged(self):
        item = SimpleNamespace(data_ptr=Mock(return_value=24), device='cuda', dtype='float32',
                               shape=(12,), stride=lambda: (1,))
        net = SimpleNamespace(parameters=lambda: [item], buffers=lambda: [])
        graph = SimpleNamespace(compact=True, bf16=True, lean=False, net=net, oom=set(), entries={})
        guard = gate._Binding()
        guard.check(net, graph)
        guard.check(net, graph)
        item.data_ptr.return_value = 42
        with self.assertRaisesRegex(ValueError, 'Rebound'):
            guard.check(net, graph)

    def test_mandatory_cold_check_before_state_advance(self):
        class Primary:
            def consume(self, batch):
                self.actor = SimpleNamespace(shape=batch)
                self.index = SimpleNamespace(route=(KEY,))
                return batch

        class Capture:
            capture = None

            def replay(self):
                self.capture = True
                return 'candidate'

        owner, actor, dense = Primary(), Capture(), Mock()
        actor.static = ('state', 'board', 'actions')
        graphs = SimpleNamespace(entries={}, _routes={KEY: actor})

        @contextmanager
        def install(library, *, verify):
            self.assertEqual(library, gate.LIBRARY)
            self.assertFalse(verify)
            yield dict(checked=0)

        cuda = SimpleNamespace(get_device_properties=lambda _: SimpleNamespace(total_memory=24 << 30),
                               memory_reserved=lambda: 3 << 30, max_memory_reserved=lambda: 4 << 30,
                               max_memory_allocated=lambda: 3 << 30)
        module = SimpleNamespace(_Capture=Capture, install=install, _check=Mock(),
                                 torch=SimpleNamespace(cuda=cuda), Router=SimpleNamespace(route=Mock()),
                                 stock=SimpleNamespace(Primary=Primary, bucket=lambda *a, **k: KEY))
        before = Primary.consume, Capture.replay
        for reject in (False, True):
            actor.capture = None
            graphs.entries.clear()
            module._check.reset_mock()
            module._check.side_effect = ValueError('cold drift') if reject else None
            context = self.assertRaisesRegex(ValueError, 'cold drift') if reject else nullcontext()
            with context, gate._observe(module, graphs, True, False) as result:
                owner.consume((300, 5, 6))
                graphs.entries[KEY] = actor.static, dense, 'reference'
                for n in (300, 278):
                    owner.consume((n, 5, 6))
                    actor.replay()
            self.assertEqual((Primary.consume, Capture.replay), before)
            module._check.assert_called_once_with('reference', 'candidate', 'actions', 300)
            if not reject:
                self.assertEqual(result['unindexed_bytes'], RAW)
                self.assertEqual(result['dense_captures'], 1)
                self.assertEqual(result['stats']['checked'], 1)
                self.assertEqual(result['stats']['shapes']['384x160x32'], dict(calls=2, rows=578, cold=300))

    def test_resumed_worker_publishes_one_primary_and_bypasses_cpu(self):
        folder = Path('child')
        for smoke, end, device in ((False, 40, 0), (True, 4, 1)):
            lane = Path(gate.JOBS[device])/'lane1'
            i = end-1
            info = dict(smoke=smoke, commands=[[], ['file', str(lane), '--seed', '77']],
                        starts=[i, i], rounds=end, script='native.py')
            source = [marker(device, 1, k, smoke=smoke, cold=k == 0)[0] for k in range(i)]

            def read(p):
                return info if p.name == 'run.json' else dict(route=source[int(p.name[:4])])

            queue = SimpleNamespace(read=read, receipt=Mock())
            target = queue.receipt
            p, opts = marker(device, 1, i, start=i, smoke=smoke, cold=True)
            counts = {k: p[k] for k in ('dense_captures', 'stats', 'unindexed_bytes', 'memory')}
            net = SimpleNamespace(device=SimpleNamespace(type='cuda'))
            args = (Mock(), dict(seed=f'{lane.parent.name}-0/{i}/0', bf16=True), [], dict(net=net))
            kwargs = dict(sample=True, record=True, graphs=dict(net=object()))
            with (patch.object(stock_gate, 'primary', return_value='result') as base,
                  patch.object(gate, '_Binding'), patch.object(gate, '_runtime',
                       return_value=(object(), SimpleNamespace(initial_seed=lambda: 77))) as runtime,
                  patch.object(gate, '_observe', return_value=nullcontext(counts)),
                  gate.install(folder, 1, queue, device)):
                if not smoke:
                    sim = SimpleNamespace(shadow=True)
                    self.assertEqual(stock_gate.primary(sim, Mock(), args, kwargs), 'result')
                    with self.assertRaises(ValueError):
                        stock_gate.primary(sim, Mock(), args, kwargs)
                queue.receipt(lane/f'{i:04d}.ready.json', dict(log=opts['log']))
            self.assertIs(queue.receipt, target)
            self.assertEqual(runtime.call_count, int(not smoke))
            self.assertEqual(base.call_count, int(not smoke))
            submitted = target.call_args.args[1]['route']
            self.assertEqual(submitted, p)
            gate.verify(submitted, device, i, smoke, **opts)


if __name__ == '__main__':
    unittest.main()
