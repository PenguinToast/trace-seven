"""Marker validation for the two E721 learners, including a mixed graph/tail pass."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ordered_learner
import shared_epoch


def marker(enabled=True):
    # 64 full histories and one short tail. The two shuffles use the same
    # population. A captured forward uses padded projections only once.
    pad = dict(steps=dict(live=1030, allocated=1040), board=dict(live=26000, allocated=31200),
               actions=dict(live=1820, allocated=16640))
    metrics = dict(steps=1030, choices=610, padding=pad)
    counts = dict(forward=2, backward=2, board=31200, actions=16640)
    shared = dict(enabled=enabled)
    if enabled:
        submitted = dict(gathers=2, steps=2, norm_groups=[2],
                         shapes=[[1, 40, 20, 11, 16, 1], [64, 144, 48, 160, 16, 1]])
        counts.update(board=64*144+40, actions=64*48+20)
        shared.update(device='cuda', library=shared_epoch.LIBRARIES['cuda'], blocks=65,
                      live=[5500, 1610, 6400], passes=[submitted, deepcopy(submitted)],
                      eligible=2, dynamic=2, captures=1, capture_host_s=.17, readout=33280,
                      projected=2*(counts['board']+counts['actions']), dense=95680)
    coverage = dict(observations=1030, peaks=[1, 4], maxima=[30, 16],
                    fallback='shared' if enabled else 'none', passes=[counts, counts.copy()])
    warm = dict(rate=3e-6, entropy=.003, shared=enabled)
    timer = dict(total_s=1., ppo_no_prefill=True, effective_lr=3e-6, effective_entropy=.003,
                 warm_rate=warm, ordered_ppo=coverage, shared=shared)
    return [dict(iteration=0), dict(decisions=610), dict(ppo=metrics), dict(ppo=deepcopy(metrics)), timer]


class MarkerTest(unittest.TestCase):
    def test_worker_routing_preserves_dense_verification_and_reports_real_projections(self):
        with patch.object(ordered_learner, 'verify', shared_epoch.verify):
            for enabled in (False, True):
                log = marker(enabled)
                self.assertIs(ordered_learner.verify(log), log[-1]['ordered_ppo'])
                log[-1]['warm_rate']['shared'] = not enabled
                with self.assertRaises(ValueError):
                    ordered_learner.verify(log)
        with self.assertRaises(ValueError):
            ordered_learner.verify(marker())

    def test_cannot_substitute_dense_coverage_or_omit_a_tail_gradient(self):
        for path, bad in (
            (('ordered_ppo', 'passes', 0, 'actions'), 16640),
            (('ordered_ppo', 'passes', 1, 'backward'), 1),
            (('shared', 'passes', 1, 'steps'), 1),
            (('shared', 'passes', 0, 'shapes', 0, 0), 2),
            (('shared', 'passes', 0, 'norm_groups'), [1]),
            (('shared', 'passes', 0, 'gathers'), 1),
            (('shared', 'captures'), 2),
            (('shared', 'readout'), 33000),
            (('shared', 'projected'), 95680),
            (('shared', 'library'), shared_epoch.LIBRARIES['cpu']),
            (('shared', 'enabled'), 1),
            (('effective_entropy',), .009),
        ):
            with self.subTest(path=path):
                log = marker()
                entry = log[-1]
                for key in path[:-1]:
                    entry = entry[key]
                entry[path[-1]] = bad
                with self.assertRaises(ValueError):
                    shared_epoch.verify(log)

    def test_live_trajectory_coverage_must_match_on_both_passes(self):
        for enabled in (False, True):
            log = marker(enabled)
            log[-2]['ppo']['padding']['board']['live'] -= 1
            with self.assertRaises(ValueError):
                shared_epoch.verify(log)


if __name__ == '__main__':
    unittest.main()
