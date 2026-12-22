"""E1278. Reject mixed gradient horizons and impossible coverage markers."""
from copy import deepcopy
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_shared_epoch import marker
import unroll_gate as gate


def fixture(device, slot, i, log, *, smoke=False):
    n = log[-1]['shared']['blocks']
    enabled = gate.assignment(device, slot)
    k = (n+63)//64
    stats = dict(bundles=n-2, runner=n-3, corp=3, short=2, round=5, joins=2,
                 cuts=0 if enabled else 2, batches=k, calls=k)
    coverage = dict(games=2 if smoke else 430, main=12, rounds=5, same16=3, same64=4,
                    pairs=4, pair16=1, pair64=3, sha256='c'*64)
    return dict(device=device, slot=slot, iteration=i, enabled=enabled, blocks=n, population='9'*64,
                rollout_sha256=log[-4]['rollout_sha256'], behavior_sha256=log[-4]['behavior_sha256'],
                reach=coverage, passes=[dict(stats, order=p*64) for p in '12'])


class UnrollGate(unittest.TestCase):
    def test_require_correct_both_passes_and_reach(self):
        log = marker()
        log[-4].update(iteration=0, games=432, teacher_free=True, rollout_sha256='0'*64, behavior_sha256='4'*64)
        for device in (0, 1):
            for slot in (0, 1):
                good = fixture(device, slot, 0, log)
                gate.verify(good, device, 0, False, slot=slot, log=log)
                self.assertEqual(set(good['reach']) - {'sha256'}, set(gate.COUNTS))
                for delta in (dict(games=432), dict(main=9), dict(same16=5), dict(pair64=5),
                              dict(pair16=4), dict(rounds=True), dict(sha256=''), dict(pair16=-1)):
                    proof = dict(good, reach=dict(good['reach'], **delta))
                    with self.assertRaisesRegex(ValueError, 'reach'):
                        gate.verify(proof, device, 0, False, slot=slot, log=log)
                for bad in ('order', 'cuts', 'calls', 'joins', 'short'):
                    proof = deepcopy(good)
                    proof['passes'][1][bad] = 5
                    with self.assertRaises(ValueError):
                        gate.verify(proof, device, 0, False, slot=slot, log=log)
                proof = deepcopy(good)
                for p in proof['passes']:
                    p['cuts'] = p['round']
                with self.assertRaises(ValueError):
                    gate.verify(proof, device, 0, False, slot=slot, log=log)
                del proof['reach']
                with self.assertRaisesRegex(ValueError, 'reach'):
                    gate.verify(proof, device, 0, False, slot=slot, log=log)

    def test_resume_rejects_cross_job_and_unpublished_prefix(self):
        lane = Path('.neural/unroll-b/lane1')
        info = dict(smoke=True, commands=[[], ['worker', str(lane)]], starts=[4, 3], rounds=4)
        queue = SimpleNamespace(read=lambda _: info, receipt=Mock())
        worker = SimpleNamespace(_Gate=Mock())
        original = worker._Gate, queue.receipt
        with patch.dict(sys.modules, duplex_worker=worker):
            with self.assertRaisesRegex(ValueError, 'worker'):
                with gate.install(Path('.'), 1, queue, 0):
                    pass
            with self.assertRaisesRegex(ValueError, 'Unpublished'):
                with gate.install(Path('.'), 1, queue, 1):
                    pass
            with self.assertRaisesRegex(ValueError, 'marker'):
                with gate.install(Path('.'), 1, queue, 1):
                    queue.receipt(lane/'0003.ready.json', {})
        self.assertEqual((worker._Gate, queue.receipt), original)
        queue.receipt.assert_not_called()


if __name__ == '__main__':
    unittest.main()
