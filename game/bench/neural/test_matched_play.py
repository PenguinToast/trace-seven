"""Use exact tapes and referee evidence on the same deals, including forced passes."""
import json
from collections import Counter
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from matched_play import compare, digest, overlap, recovered


class MatchedPlayTest(unittest.TestCase):
    def setUp(self):
        self.files = {}
        for i in range(2):
            self.files[f'lane{i}-workload.json'] = b'shared'
            for update in (0, 1):
                stem = f'lane{i}/{update:04d}'
                self.files[stem+'.choices.json'] = json.dumps([[0, 1], [1, i*update, 0]])
                rows = [dict(deal=d, steps=3+d, passes=1, winner='corp', digest=str(i*d*update)*64)
                        for d in (1, 0)]
                self.files[stem+'.audit.json'] = json.dumps(dict(checked=rows, replayed=[], disputed=[]))

    def test_winners_can_match_after_different_play(self):
        self.assertEqual(compare(self.files, 2, 2), dict(opening=2, later=2, identical=1, same_winner=2,
                                                        median_equal_choices_before_divergence=1))

    def test_peer_repair_checks_full_rollout_and_only_learner_epochs(self):
        from test_peer_results import child
        case = child(0)
        files, seed, spec = case['files'], case['seed'], case['rounds'][0]
        stem = 'lane0/0000'
        recovered(files, stem, spec, peer_seed=seed)
        with self.assertRaisesRegex(ValueError, 'invalid training evidence'):
            recovered(files, stem, spec)
        marker = json.loads(files[stem+'.ready.json'])
        marker['log'][-3]['ppo']['steps'] = 864
        files[stem+'.ready.json'] = json.dumps(marker)
        with self.assertRaises(ValueError):
            recovered(files, stem, spec, peer_seed=seed)

    def test_cross_study_counts_all_current_matches_once_even_if_repeated_previously(self):
        records = Counter()
        compare(self.files, 2, 2, records=records)
        earlier = Counter({('0'*64, 'corp', 3, 1): 7, ('1'*64, 'runner', 4, 1): 1})
        self.assertEqual(overlap(records, earlier),
                         dict(games=8, distinct=3, previous_games=8, previous_distinct=2,
                              shared_distinct=1, seen_before=4, frames=20, seen_before_frames=8))

    def test_recovery_requires_the_accepted_tape_and_verified_replacement(self):
        spec = {'seed': 'test', 'games': 432}
        rows = [dict(deal=i, steps=2, passes=1, digest='a'*64, winner='runner') for i in range(432)]
        audit = dict(replayed=[7], disputed=[7], streamed=True)
        update = dict(iteration=0, teacher_free=True, games=432, decisions=432, forced_passes=432,
                      corp_wins=0, behavior_sha256='b'*64, rollout_sha256='c'*64)
        epochs = [dict(ppo=dict(steps=432, choices=432))]*2
        log = [dict(audit, verified=432), update, *epochs]
        files = {'.json': json.dumps(spec).encode(), '.audit.json': json.dumps(dict(audit, checked=rows)).encode(),
                 '.choices.json': json.dumps([[0]]*432).encode()}
        marker = dict(files={k: digest(v) for k, v in files.items()}, log=log)
        files['.ready.json'] = json.dumps(marker)
        recovered(files, '', spec)
        with self.assertRaisesRegex(ValueError, 'Changed accepted'):
            recovered({**files, '.choices.json': json.dumps([[1]]*432).encode()}, '', spec)
        log[0]['replayed'] = []
        files['.ready.json'] = json.dumps(marker)
        with self.assertRaisesRegex(ValueError, 'incomplete audit'):
            recovered(files, '', spec)

    def test_changed_opening_and_incomplete_or_inconsistent_evidence_are_rejected(self):
        for n, tape in [(0, [[0, 1], [1, 1, 0]]), (1, [[0, 1], [1]]), (1, [[0, 1], [1, 0, 0]])]:
            with self.assertRaises(ValueError):
                compare(dict(self.files, **{f'lane1/{n:04d}.choices.json': json.dumps(tape)}), 2, 2)
