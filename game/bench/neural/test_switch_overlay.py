"""Mode transitions must not move the RNG, optimizer or game history."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_queue
import ordered_actor
import peer_follow
import switch_overlay as modes
import switch_plan


class SwitchTest(unittest.TestCase):
    def test_live_stock_graph_counts_include_only_the_right_periods(self):
        # Exercise the actual Session and Ledger on two synthetic CUDA counters.
        net = SimpleNamespace(net=object(), bf16=True, entries=[], oom=[], replays=0, fallback=0)
        fast = SimpleNamespace(entries=[], oom=[], replays=0, fallback=0)
        original = {'net': net}
        args = SimpleNamespace(device='cuda', output=Path('.neural/switch-b/lane1'))
        with patch('ordered_actor.attach', side_effect=lambda graphs, *unused:
                   self.attach(graphs, fast)):
            backend = modes.Backend(original, args, True)
        prior = None
        for i in range(40):
            expected = 'BAABABBA'[i//5] == 'B'
            changed = prior is not None and prior != expected
            prior = expected
            net.entries[:] = ['stock']
            fast.entries[:] = ['fast']
            with patch('torch.cuda.empty_cache') as release:
                graphs, actor, update_args, queued = backend.begin(i)
            self.assertEqual(release.call_count, int(changed))
            self.assertEqual(net.entries, [] if changed else ['stock'])
            self.assertEqual(fast.entries, [] if changed else ['fast'])
            self.assertEqual(queued, expected)
            self.assertFalse(hasattr(args, 'queued_ppo'))
            if queued:
                self.assertIsNot(update_args, args)
                self.assertTrue(update_args.queued_ppo)
                self.assertIs(graphs['net'], actor)
                self.assertEqual(actor.previous, [fast.replays, net.replays, net.fallback])
                local = actor.ledger.begin([{'index': 0}])
                actor.ledger.record(local, [{'i': 0, 'row': bytes([0, 0, 2, 0])}], 0, .01)
                fast.replays += 1
                proof = actor.finish([[0]], [])
                self.assertEqual(proof['frames'], [1, 0, 0])
            else:
                self.assertIsNone(actor)
                self.assertIs(graphs, original)
                self.assertIs(update_args, args)
                net.replays += 3
                net.fallback += 1
        self.assertEqual((fast.replays, net.replays, net.fallback), (20, 60, 20))
        self.assertIs(original['net'], net)

    @staticmethod
    def attach(graphs, fast):
        graphs['net'] = ordered_actor.Session(graphs['net'], fast)
        return graphs['net']

    def test_restart_selects_mode_by_absolute_update_and_refuses_a_gap(self):
        args = SimpleNamespace(device='cuda', output=Path('.neural/switch-a/lane0'))
        with patch('ordered_actor.attach', return_value=SimpleNamespace(
                ledger=ordered_actor.Ledger(), oom=[], fast=SimpleNamespace(replays=0, fallback=0, entries={}),
                stock=SimpleNamespace(replays=0, entries={}), fallback=0)):
            backend = modes.Backend({'net': object()}, args, True)
        self.assertTrue(backend.begin(14)[-1])
        with patch('torch.cuda.empty_cache') as release:
            self.assertFalse(backend.begin(15)[-1])
        release.assert_called_once()
        with self.assertRaisesRegex(ValueError, 'Nonconsecutive'):
            backend.begin(17)
        with self.assertRaisesRegex(ValueError, 'Unexpected'):
            modes.Backend(None, args, True)

    def test_successor_requires_both_complete_lanes_even_when_clocks_omitted(self):
        expected, _, file = peer_follow.predecessor('switch')
        self.assertEqual(expected.name, 'cloud-span-e542')
        with TemporaryDirectory() as tmp:
            folder = Path(tmp).resolve()
            proof = dict(games_per_seed={'120': 51840, '240': 103680}, devices=[])
            for name in ('span-a', 'span-b'):
                path = folder/(name+'.tar.gz')
                path.write_bytes(name.encode())
                proof['devices'].append(dict(job=name, archive=peer_follow.follow.d.digest(path),
                                             totals=None, resumed=True,
                                             training={a: dict(updates=240, games=103680)
                                                       for a in ('lane0', 'lane1')}))
            ends = {d['job']: d['archive'] for d in proof['devices']}
            with patch('heads_replicates.receipts', return_value=ends):
                (folder/file).write_text(json.dumps(proof))
                self.assertTrue(peer_follow.signed_off('switch', folder, file))
                proof['devices'][1]['training']['lane0']['games'] -= 432
                (folder/file).write_text(json.dumps(proof))
                with self.assertRaisesRegex(RuntimeError, 'continuations'):
                    peer_follow.signed_off('switch', folder, file)

    def test_worker_requires_its_own_parent_and_control_cache(self):
        a, b = switch_plan.jobs()
        self.assertEqual(cloud_queue.harness_for(a), 'queue_switch.py')
        for key, value in [('args', b['args']), ('outputs', b['outputs']), ('name', 'span-a')]:
            with self.assertRaises(ValueError):
                cloud_queue.harness_for(dict(a, **{key: value}))
