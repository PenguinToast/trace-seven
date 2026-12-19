"""E541 validates the full audit and the smaller PPO population, even after pruning."""
from copy import deepcopy
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import checkpoint_window as window
from lagged_credit import rotation
from lagged_proof import _roles
from peer_league import assignment, ROLE_SEED
import queue_peer as peer
from queue_native import artifacts, digest
from test_peer_league import fixture


class PeerQueue(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(TemporaryDirectory()))/'peer-b'
        self.root.mkdir()
        (self.root/'scratch.pt').write_bytes(b'initial')
        self.lane = self.root/'lane0'
        self.spec = dict(seed='peer-b-0/1/0', games=8, parallel=8, pairs=[[{}, {}]]*8)
        self.choices = [[0, 1] for _ in range(8)]
        self.marker = self.commit()

    def commit(self):
        self.lane.mkdir(exist_ok=True)
        stem = self.lane/'0001'
        log = fixture()
        log[0].update(replayed=[], disputed=[])
        log[-1].update(early_credit_s=0., reused_credit=False)
        audit = dict(log[0])
        del audit['verified']
        audit['checked'] = [dict(deal=j, steps=len(t), passes=0, digest=str(j)*64,
                                 winner='corp' if j < 3 else 'runner') for j, t in enumerate(self.choices)]
        snapshot = dict(self.spec, forced_passes=True, live_ice=True, subroutines=True, captions=True,
                        access_links=True, current_links=True, run_history=True, mode='policy', warmup=0)
        for suffix, value in (('.choices.json', self.choices), ('.audit.json', audit), ('.json', snapshot)):
            stem.with_suffix(suffix).write_text(json.dumps(value))
        stem.with_suffix('.pt').write_bytes(b'weights')
        (self.lane/'args.json').write_text('{}')
        files = artifacts(self.lane, 1)
        files['args.json'] = digest(self.lane/'args.json')
        marker = dict(files=files, log=log, segment=0., wall_s=10., shuffle={}, cpu=[], cuda=None)
        stem.with_suffix('.ready.json').write_text(json.dumps(marker))
        return marker

    def test_only_learner_rows_reach_both_passes_and_only_peer_games_lose_rows(self):
        original = peer.proof._round
        with peer.round_proof():
            def verify(marker):
                return peer.curve._round(self.lane, 1, self.spec, marker)

            self.assertEqual(verify(self.marker)[1]['decisions'], 14)
            altered = deepcopy(self.marker)
            altered['log'][2]['ppo']['steps'] = 16
            with self.assertRaises(ValueError):
                verify(altered)
            roles = rotation(8, ROLE_SEED, 1)
            self.choices[roles.index(None)].append(1)
            with self.assertRaisesRegex(ValueError, 'Frozen rows'):
                verify(self.commit())
            self.choices[roles.index(None)].pop()
            self.choices[roles.index('corp')].append(1)
            verify(self.commit())
        self.assertIs(peer.proof._round, original)
        self.assertIs(peer.curve._round, original)

    def test_sparse_review_checks_the_historical_peer_and_materialized_evidence(self):
        # Commit five alternating updates. Only lane0/0001 is retired.
        for j in (0, 1, 3, 4):
            stem = self.root/f'lane{j%2}/{j//2:04d}'
            stem.parent.mkdir(exist_ok=True)
            stem.with_suffix('.pt').write_bytes(bytes([j]))
            other = dict(files={'.pt': digest(stem.with_suffix('.pt'))}, log=[dict(iteration=j//2)])
            stem.with_suffix('.ready.json').write_text(json.dumps(other))
        window_file = self.root/'window.json'
        window_file.write_text(json.dumps(window.committed(self.root, 5, rounds=4, mid=1)))
        (self.lane/'0001.pt').unlink()
        with peer.round_proof():
            review = window.reviewer(self.root, digest(window_file), rounds=4, mid=1)
            review(self.lane, 1, self.spec, self.marker)
            wrong = deepcopy(self.marker)
            wrong['log'][1]['rotation'].update(assignment(751, 'lane1', 1),
                                               roles_sha256=_roles(ROLE_SEED, 1, 8))
            with self.assertRaisesRegex(ValueError, 'opponent'):
                review(self.lane, 1, self.spec, wrong)
            (self.lane/'0001.choices.json').write_text('[]')
            with self.assertRaisesRegex(ValueError, 'uncommitted'):
                review(self.lane, 1, self.spec, self.marker)


if __name__ == '__main__':
    unittest.main()
