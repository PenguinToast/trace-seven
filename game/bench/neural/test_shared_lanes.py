"""CPU integration of E698's per-thread actor, gate, repair and log routing."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
from io import BytesIO, StringIO
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import threading
import time
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_speed
import arena
import encoder_graph
import inference
import native
import native_audit
import native_forward
import ppo_graph
import resident
from duplex_worker import PHASES
from encoder_matched import FLAGS
from shared_lanes import Lane, SharedDevice, dispatch
from test_native import frame, observation
from test_shared_capture import FakeCuda


class Simulator:
    """Two decision frames and one terminal frame through native.Driver."""
    spec = dict(captions=True, forced_passes=True, run_history=True, current_links=True, access_links=True)

    def __init__(self, retry=None):
        self.retry = retry
        self.reference = retry is not None
        self.shadow = not self.reference

    @contextmanager
    def __call__(self, command, config, jobs, pool):
        indices = range(len(jobs))
        packets = [frame([(i, observation(side)) for i in indices]) for side in (0, 1)]
        packets.append(frame([], [(i, 0, 2) for i in indices]))
        magic = (native.POLICY_MAGIC + 2*self.shadow).to_bytes(4, 'little')
        wire = b''.join(magic + packet[4:] for packet in packets)
        process = SimpleNamespace(stdout=BytesIO(wire), stdin=BytesIO())
        driver = native.Driver(process, jobs, len(jobs), shadow=self.shadow)
        yield driver
        self.trace = driver.trace


def graphs(net):
    return SimpleNamespace(net=net, entries={}, compact=True, bf16=True, lean=False,
                           replays=0, fallback=0, oom=set())


def capture(module, tag):
    cuda = module.torch.cuda
    stream = cuda.Stream()
    with cuda.stream(stream), cuda.graph(tag, stream=stream):
        pass


class SharedLanesTest(unittest.TestCase):
    def setUp(self):
        self.addCleanup(torch.set_rng_state, torch.get_rng_state())
        self.root = Path(self.enterContext(TemporaryDirectory()))
        self.cuda = FakeCuda()
        self.device = SharedDevice(timeout=5, _cuda=self.cuda)
        self.actor_b = threading.Event()
        self.learning_a = threading.Event()
        self.verified_b = threading.Event()
        self.lanes = []
        self.published = [[], []]
        self.models = []
        checkpoint = self.root/'parent.pt'
        torch.save(dict(metadata=dict(teacher_free=True)), checkpoint)
        for slot, arm in enumerate('ab'):
            dest = self.root/(arm+'-graph')
            dest.mkdir()
            args = native.arguments(['games', str(dest), *FLAGS, '--epochs', '2', '--iterations', '2',
                                     '--seed', str(1021+10*slot), '--device', 'cuda', '--audit-workers', '1',
                                     '--checkpoint', str(checkpoint), '--shared-encoder', '--carry-adam'])
            lane = Lane(self.device, self.root, slot, time.monotonic()+10, args, StringIO())
            lane.audit = lane.stage = lambda slot=slot: slot
            lane.save = lambda path, slot=slot, **kw: self.published[slot].append(path)
            self.lanes.append(lane)
            net = torch.nn.Module()
            net.spec = dict(version=2, profile='manual-compact-9-pass')
            net.width, net.relation, net.device = 192, None, torch.device('cpu')
            self.models.append(net)

    def step(self, actor, batch, *, bf16):
        # Keep B's primary actor alive through A's repair and into A's PPO.
        slot = self.device.slot()
        self.assertIs(actor.model, self.models[slot])
        if slot == 1 and actor.games > 1 and not self.actor_b.is_set():
            self.actor_b.set()
            self.assertTrue(self.learning_a.wait(5))
            capture(inference, 'actor')
        if slot == 0 and actor.games == 1:
            self.assertTrue(self.actor_b.wait(5))
        actor.ordered = True
        actor.fast.replays += 1
        n = len(batch)
        return torch.zeros(n, 2), torch.zeros(n), torch.zeros(n, 192), time.perf_counter()

    def update(self, plan, net):
        if self.device.slot() == 0 and not self.learning_a.is_set():
            self.learning_a.set()
            capture(ppo_graph, 'ppo')
            self.assertTrue(self.verified_b.wait(5))
        return net

    def simulate(self, args):
        # Keep the actual play loop, ordered ledger, driver, gates and saves'
        # validation. Stand in only for model setup, referee and optimizer.
        slot = self.device.slot()
        torch.random.default_generator.manual_seed(args.seed)
        self.cuda.state = torch.tensor([7, slot], dtype=torch.uint8)
        net = self.models[slot]
        cache = {'net': graphs(net)}
        jobs = [dict(index=i, corp='net', runner='net') for i in range(2+slot)]
        for i in range(2):
            self.assertEqual(native_audit.StreamAudit(), slot)
            self.assertEqual(arena.torch.initial_seed(), args.seed)
            settings = dict(parallel=len(jobs), maxSteps=10, profile=True, seed=99+i, bf16=True)

            def play(sim, subset):
                native.play(settings, subset, {'net': net}, graphs=cache, simulator=sim,
                            packed_rollout=True, pinned_readback=True, sample=True, record=True)

            primary = Simulator()
            play(primary, jobs)
            repaired = [len(jobs)-1] if i == slot else []
            if repaired:
                recovery = Simulator(repaired)
                play(recovery, [jobs[j] for j in repaired])
                # A one-game repair has local ID zero, but still samples
                # from the original global deal and each original seat.
                self.assertEqual(recovery.trace, [primary.trace[repaired[0]]])
            if slot == 1:
                self.verified_b.set()
            self.assertEqual(resident.Resident(), slot)
            with self.assertRaisesRegex(ValueError, 'Wrong model'):
                encoder_graph.Plan.update(None, self.models[1-slot])
            self.assertIs(encoder_graph.Plan.update(None, net), net)
            native.torch.cuda.synchronize()
            native.print(json.dumps(dict(slot=slot, iteration=i)), flush=True)
            native.save(args.output/f'{i:04d}.pt', resume=dict(audit=dict(replayed=repaired)),
                        teacher_free=True, shared_encoder=True)

    def test_two_rounds_interleaved_repairs_ppo_and_lane_logs(self):
        original = (native.play, native.Driver.receive, resident.Resident, native_forward.Forward)
        with (self.device, patch.object(native, 'run', self.simulate),
              patch.object(actor_speed, '_graphs', graphs),
              patch.object(actor_speed.OrderedForward, 'step', lambda *a, **kw: self.step(*a, **kw)),
              patch.object(encoder_graph.Plan, 'update', self.update),
              dispatch(self.device, self.lanes), ThreadPoolExecutor(2) as pool):
            tasks = [pool.submit(lane.run) for lane in reversed(self.lanes)]
            for task in tasks:
                task.result(timeout=15)
        self.assertEqual(original, (native.play, native.Driver.receive, resident.Resident, native_forward.Forward))
        self.assertCountEqual(self.cuda.captures, ['actor', 'ppo'])
        timeline = {}
        for slot, lane in enumerate(self.lanes):
            rows = list(map(json.loads, lane.log.getvalue().splitlines()))
            self.assertEqual([r for r in rows if 'slot' in r], [dict(slot=slot, iteration=i) for i in range(2)])
            expected = [2+slot, 2+slot]
            expected.insert(1+slot, 1)
            self.assertEqual([r['arena']['games'] for r in rows if 'arena' in r], expected)
            self.assertEqual(self.published[slot], [lane.args.output/f'{i:04d}.pt' for i in range(2)])
            proofs = json.loads((lane.args.output/'delivery.json').read_bytes())
            self.assertEqual([p['discarded'] for p in proofs], [[2, 2] if i == slot else [0, 0] for i in range(2)])
            self.assertEqual([p['ordered'] for p in proofs], [[2*(2+slot)]*2]*2)
            windows = json.loads((self.root/f'{slot}.handoff.json').read_bytes())
            self.assertEqual([w['tail_frames'] for w in windows], [2, 2])
            streams = json.loads((self.root/f'{slot}.streams.json').read_bytes())
            self.assertEqual(streams, {'actor': [slot]*2, 'ppo': [1-slot]*2})
            events = list(map(json.loads, (self.root/f'{slot}.jsonl').read_bytes().splitlines()))
            self.assertEqual([(e['index'], e['event']) for e in events],
                             [(2*i+slot, phase) for i in range(2) for phase in PHASES])
            timeline.update({(e['index'], e['event']): e['clock'] for e in events})
        for i in range(1, 4):
            self.assertLessEqual(timeline[i-1, 'collected'], timeline[i, 'rollout'])
            self.assertLessEqual(timeline[i-1, 'saved'], timeline[i, 'learning'])


if __name__ == '__main__':
    unittest.main()
