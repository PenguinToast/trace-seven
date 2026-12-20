"""Offline E850 promotion must use the verified accepted tape, even on resume."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import redirect_stdout
from hashlib import sha256
from io import BytesIO, StringIO
import json
from pathlib import Path
import struct
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_promotion as check
from test_curve_replay import fixture
from test_stock_gate import tagged


def encoded(value):
    return json.dumps(value, sort_keys=True, separators=(',', ':')).encode()


class ActorPromotion(unittest.TestCase):
    def test_parallel_replay_propagates_a_failure_in_the_last_partial_batch(self):
        raw = encoded(dict(rounds=[dict(seed='first', pairs=[[]]), dict(seed='next', pairs=[[]])]))
        plan = SimpleNamespace(PARENTS={'job': 'parent'}, ROUNDS=2, CROSSOVER=None,
                               WORKLOADS={f'job-{i}': check.digest(raw) for i in range(2)})
        files = {f'lane{i}-workload.json': raw for i in range(2)}
        window = dict(initial='parent', count=3, terminal=False,
                      markers={'lane0/0000': 'a', 'lane0/0001': 'b', 'lane1/0000': 'c'})
        counts = dict(games=432, steps=864, rows=432, passes=432, corp=216, runner=216, recovered=0)

        def listen(_binary, _pin, _receipt, record, *_):
            if json.loads(record)['marker'] == 'c':
                raise ValueError('different observation')
            return True

        with (ThreadPoolExecutor(2) as pool, redirect_stdout(StringIO()),
              patch.object(check.published_window, 'read', return_value=(files, window, 'archive')),
              patch.object(check, 'inputs', return_value=(b'', [], [], counts)),
              patch.object(check, 'verify_one', side_effect=listen),
              self.assertRaisesRegex(ValueError, 'job/lane1/0000 first: different observation')):
            check.verify_job(None, dict(name='job'), None, 'pin', Path('.'), plan=plan, pool=pool, workers=2)

    def test_verified_schedule_and_accepted_replacement_take_priority(self):
        key = 'lane0/0000'
        expected = dict(seed='stream-a-0/0/0', games=432, pairs=[[]]*432)
        config = dict(expected, parallel=384, forced_passes=True, live_ice=True, subroutines=True,
                      captions=True, access_links=True, current_links=True, run_history=True,
                      mode='policy', warmup=0)
        rows = [dict(deal=i, winner='corp' if i % 2 else 'runner', steps=2, passes=1, digest='a'*64)
                for i in range(432)]
        files = {key+'.json': encoded(config), key+'.choices.json': encoded([[1]]*432),
                 key+'.disputed.json': encoded([[0]]*432), key+'.provisional.json': encoded([[2]]*432),
                 key+'.audit.json': encoded(dict(checked=rows, replayed=[66]))}
        marker = tagged('test-a', 'lane0', 0)
        marker['upload']['job'] = 'stream-a'
        marker['log'][0]['replayed'] = [66]
        marker['files'] = {k[len(key):]: check.digest(v) for k, v in files.items()}
        files[key+'.ready.json'] = encoded(marker)
        pin = check.digest(files[key+'.ready.json'])
        args = ('stream-a', key, pin, files)
        _, choices, receipts, counts = check.inputs(*args, expected)
        self.assertEqual((choices[66], receipts[66]), ([1], rows[66]))
        self.assertEqual(counts, dict(games=432, rows=432, steps=864, passes=432,
                                      recovered=1, corp=216, runner=216))
        with self.assertRaisesRegex(ValueError, 'registrations'):
            check.inputs(*args, dict(expected, seed='other'))
        files[key+'.choices.json'] = files[key+'.disputed.json']
        with self.assertRaisesRegex(ValueError, 'accepted tape'):
            check.inputs(*args, expected)

    def test_late_update_uses_the_actual_circuit_and_seat(self):
        import circuit_results
        import curve_results
        from test_queue_circuit import receipt
        plan = circuit_results.plan
        self.assertEqual(curve_results.study_for(plan.TARGET), circuit_results.protocol())
        key = 'lane1/0239'
        expected = dict(seed='circuit-a-1/239/0', games=432, pairs=[[]]*432)
        work = dict(expected, parallel=384, forced_passes=True, live_ice=True, subroutines=True,
                    captions=True, access_links=True, current_links=True, run_history=True,
                    mode='policy', warmup=0)
        rows = [dict(deal=i, winner='runner', steps=2, passes=1, digest='b'*64) for i in range(432)]
        files = {key+'.json': encoded(work), key+'.choices.json': encoded([[0]]*432),
                 key+'.audit.json': encoded(dict(checked=rows, replayed=[]))}
        marker = receipt('circuit-a', 1, 239)
        marker['files'] = {k[len(key):]: check.digest(v) for k, v in files.items()}

        def read():
            files[key+'.ready.json'] = encoded(marker)
            return check.inputs('circuit-a', key, check.digest(files[key+'.ready.json']), files, expected,
                                gates=circuit_results.worker.CROSSOVER)

        self.assertEqual(read()[-1]['runner'], 432)
        marker['upload']['lane'] = 'lane0'
        with self.assertRaisesRegex(ValueError, 'assignment'):
            read()

    def test_wrong_seat_and_privileged_labels_fail_even_when_outcomes_match(self):
        for word, value in ((4, 0), (-1, 0)):
            wire, choices, expected = fixture()
            changed = bytearray(wire)
            size, = struct.unpack_from('<I', changed, 20)
            struct.pack_into('<h', changed, 24+2*(word % size), value)
            with self.subTest(word=word), self.assertRaises(ValueError):
                check.curve_replay.check_frames(BytesIO(changed), BytesIO(), choices, expected, 2)

    def test_cache_is_written_only_after_replay_and_bound_to_the_exact_marker(self):
        root = Path(self.enterContext(TemporaryDirectory()))
        binary = root/'sim'
        binary.write_bytes(b'binary')
        pin = sha256(binary.read_bytes()).hexdigest()
        target = root/'proof'
        counts = dict(games=432, rows=432, steps=864, passes=432)
        proof = encoded(dict(marker='first', counts=counts))
        args = (binary, pin, target, proof, b'data', [], [])
        simulate = Mock(side_effect=[ValueError('mismatch'), dict(counts, rows=430), counts])
        with patch.object(check, 'replay', simulate):
            for error in ('mismatch', 'replay counts'):
                with self.assertRaisesRegex(ValueError, error):
                    check.verify_one(*args)
                self.assertFalse(target.exists())
            self.assertTrue(check.verify_one(*args))
            self.assertFalse(check.verify_one(*args))
            self.assertEqual(simulate.call_count, 3)
            target.write_bytes(encoded(dict(marker='other', counts=counts)))
            with self.assertRaisesRegex(ValueError, 'Changed replay proof'):
                check.verify_one(*args)


if __name__ == '__main__':
    unittest.main()
