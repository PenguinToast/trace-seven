"""The peer league changes policy identity only after the shared opening."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from lagged_proof import _roles
import peer_league as league
import peer_proof
from peer_schedule import coverage
from test_lagged_proof import receipt


def fixture():
    seed = 751
    log = receipt(index=0)
    _, update, _, _, timer = log
    r = update['rotation']
    for field in ('rival_lag', 'rival_version', 'rival_sha256'):
        del r[field]
    r.update(league.assignment(seed, 'lane0', 1), roles_sha256=_roles(league.ROLE_SEED, 1, 8))
    update['iteration'] = 1
    counts = dict(forward=1, backward=1, board=2240, actions=448)
    timer.update(effective_lr=3e-6, warm_rate=dict(parent=dict(checkpoint=league.PARENT), rate=3e-6,
                 seed=seed, opening=league.assignment(seed, 'lane0', 0)),
                 ordered_ppo=dict(observations=14, peaks=[1, 1], maxima=[10, 2],
                                  fallback='none', passes=[counts, deepcopy(counts)]))
    return log


class PeerLeague(unittest.TestCase):
    def test_balanced_over_time_and_across_registration_seats(self):
        self.assertEqual(coverage([league.ROLE_SEED]*4), 0)
        self.assertGreater(coverage(league.SEEDS), 0)
        for i, seed in enumerate(league.SEEDS):
            for lane in ('lane0', 'lane1'):
                peers = [league.assignment(seed, lane, step)['peer'] for step in range(40)]
                self.assertEqual(peers[0], i)
                if (i % 2 == 0) == (lane == 'lane1'):
                    self.assertTrue(all(peers.count(j) == 10 for j in range(4)))
                else:
                    self.assertEqual(peers, [i]*40)
        for bad in ((743, 'lane0', 40), (619, 'lane1', 0), (751, 'lane0', False), (751, 'other', 0)):
            with self.assertRaises(ValueError):
                league.assignment(*bad)

    def test_reject_wrong_rival_including_after_a_restart_and_excluded_seats_in_ppo(self):
        def check(log):
            return peer_proof.check(log, 751, 'lane0', 1, 8)

        self.assertEqual(check(fixture()), dict(peer=2, rotating=True, rows=14, decisions=14, excluded=2))
        for mutate in (
            lambda r: r[1]['rotation'].update(peer_sha256=league.PEERS[1]),
            lambda r: r[1]['rotation'].update(rotating=False),
            lambda r: r[1]['rotation'].update(roles_sha256='0'*64),
            lambda r: r[1]['rotation']['seats']['corp'].update(seats=8, excluded=0),
            lambda r: r[1].update(behavior_sha256=r[1]['rotation']['all_behavior_sha256']),
            lambda r: r[3]['ppo'].update(choices=16),
            lambda r: r[-1]['warm_rate'].update(rate=1.5e-6),
            lambda r: r[0].update(verified=7),
        ):
            log = fixture()
            mutate(log)
            with self.assertRaises(ValueError):
                check(log)


if __name__ == '__main__':
    unittest.main()
