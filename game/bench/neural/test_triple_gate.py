"""No policy can admit an unverified replacement, skip a save or start a third actor."""
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import time
from types import SimpleNamespace
import unittest
from unittest.mock import Mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
from encoder_overlap import _EarlyRelease
from triple_gate import ACTOR, LEARNER, Gate, validate


class TripleGate(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.deadline = time.monotonic()+10

    def test_three_streams_complete_multiple_updates_with_tail_and_retry(self):
        def run(slot):
            gate = Gate(self.root, slot, self.deadline, None)

            def play(*, simulator):
                if simulator.shadow and slot != 1:
                    for n in (33, 32, 1):
                        release.frame(n)

            release = _EarlyRelease(gate, play, tail=True)
            for turn in range(3):
                self.assertEqual(gate.index, 3*turn+slot)
                gate.event('rollout')
                release(simulator=SimpleNamespace(shadow=True, retry=None))
                if slot == 0:
                    release(simulator=SimpleNamespace(shadow=False, reference=True, retry=[1]))
                self.assertFalse((self.root/f'verified-{gate.index}').exists())
                release.verified()
                gate.event('learning')
                gate.event('saved')
            (self.root/f'{slot}.handoff.json').write_text(json.dumps(release.windows))

        with ThreadPoolExecutor(3) as pool:
            list(pool.map(run, [2, 1, 0]))
        report = validate(self.root, 3)
        self.assertEqual(report['updates'], 9)
        self.assertGreater(report['seconds'], 0.)
        self.assertEqual([w['slot'] for w in report['windows']], [0, 1, 2]*3)
        self.assertLessEqual(report['overlap_s'], min(report['release_s'], report['learning_s']))
        with self.assertRaises(FileExistsError):
            Gate(self.root, 0, self.deadline, None)
        (self.root/'verified-9').touch()
        with self.assertRaisesRegex(ValueError, 'stale signal'):
            validate(self.root, 3)

    def test_second_actor_cannot_release_a_third_before_first_verified(self):
        (self.root/'collected-1').touch()
        gate = Gate(self.root, 2, 0., None)
        with self.assertRaisesRegex(TimeoutError, 'verified-0'):
            gate.event('rollout')
        self.assertFalse(gate.trace.read_bytes())

    def test_verified_signal_precedes_learner_admission_but_never_replaces_a_save(self):
        (self.root/'collected-0').touch()
        gate = Gate(self.root, 1, 0., None)
        gate.event('rollout')
        with self.assertRaises(ValueError):
            gate.event('learning')
        gate.event('collected')
        with self.assertRaisesRegex(TimeoutError, 'saved-0'):
            gate.event('learning')
        self.assertTrue((self.root/'verified-1').exists())
        self.assertFalse((self.root/'saved-1').exists())
        with self.assertRaises(FileExistsError):
            gate.signal('verified-1')

    def test_save_does_not_release_an_oversized_actor(self):
        cuda = Mock()
        cuda.get_device_properties.return_value.total_memory = 10000
        cuda.memory_reserved.return_value = 1
        gate = Gate(self.root, 0, self.deadline, cuda)
        for name in ('rollout', 'collected', 'learning'):
            gate.event(name)
        cuda.set_per_process_memory_fraction.assert_called_with(LEARNER)
        cuda.memory_reserved.return_value = 1+int(ACTOR*10000)
        with self.assertRaisesRegex(ValueError, 'headroom'):
            gate.event('saved')
        cuda.set_per_process_memory_fraction.assert_called_with(ACTOR)
        self.assertFalse((self.root/'saved-0').exists())

    def test_readback_rejects_impossible_interleavings_and_swapped_children(self):
        # The third rollout at 8 must follow both release 1 at 4 and verification 0 at 7.
        for i, (start, release, verified, learn, save) in enumerate(
                [(1, 2, 7, 7, 10), (3, 4, 5, 11, 12), (8, 9, 10, 13, 14)]):
            for kind in ('collected', 'verified', 'saved'):
                (self.root/f'{kind}-{i}').touch()
            rows = [dict(index=i, slot=i, event=name, clock=t, requested=req, wait_s=t-req,
                         reserved=0, total=0, actor=ACTOR, learner=LEARNER)
                    for name, t, req in [('rollout', start, start), ('collected', release, release),
                                         ('learning', learn, verified), ('saved', save, save)]]
            (self.root/f'{i}.jsonl').write_text(''.join(json.dumps(e)+'\n' for e in rows))
            (self.root/f'{i}.handoff.json').write_text(json.dumps([
                dict(index=i, primary_end=release, verified=verified)]))
        self.assertEqual(validate(self.root, 1)['overlap_s'], 1.)
        for stream, pos, change, error in [
                (1, 0, dict(requested=1, clock=1), 'full collectors'),
                (2, 0, dict(requested=6, clock=6), 'occupied actor'),
                (1, 2, dict(clock=9, wait_s=4), 'learners'),
                (1, 1, dict(slot=0), 'identity'),
                (1, 2, dict(requested=4, wait_s=7), 'verification')]:
            path = self.root/f'{stream}.jsonl'
            old = path.read_bytes()
            rows = list(map(json.loads, old.splitlines()))
            rows[pos].update(change)
            path.write_text(''.join(json.dumps(e)+'\n' for e in rows))
            with self.assertRaisesRegex(ValueError, error):
                validate(self.root, 1)
            path.write_bytes(old)


if __name__ == '__main__':
    unittest.main()
