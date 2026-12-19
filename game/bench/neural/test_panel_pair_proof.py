"""Exercise raw commit checks and E379's timing-independent learner proof."""
from copy import deepcopy
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from panel_pair_proof import _round
from queue_native import artifacts, digest


class PanelProof(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.spec = dict(seed='d', games=2, parallel=2,
                         pairs=[[{'cards': {'a': 1, 'b': 2}}, {}], [{}, {}]])
        self.snapshot = dict(self.spec, forced_passes=True, live_ice=True, subroutines=True,
                             captions=True, access_links=True, current_links=True, run_history=True,
                             mode='policy', warmup=0)
        self.write('.json', self.snapshot)
        self.write('.choices.json', [[0, 1], [0]])
        self.write('.pt', 'checkpoint')
        (self.root/'args.json').write_text('{}')
        self.checked = [dict(deal=i, steps=3, passes=i+1, digest=str(i)*64, winner=side)
                        for i, side in enumerate(('corp', 'runner'))]
        self.audit = dict(native_s=1., recovery_s=.1, audit_s=.1, streamed=True, replayed=[], disputed=[])

    def write(self, ext, data):
        (self.root/('0000'+ext)).write_text(json.dumps(data))

    def commit(self):
        self.write('.audit.json', dict(self.audit, checked=self.checked))
        files = artifacts(self.root, 0)
        files['args.json'] = digest(self.root/'args.json')
        if self.audit['replayed']:
            files['0000.retry.json'] = digest(self.root/'0000.retry.json')
        metrics = dict(steps=3, choices=2, policy_loss=-.2, entropy=1., clip_fraction=.1,
                       value_mse=.5, change_loss=.2, behavior_kl=0.)
        timer = dict(rollout_s=2., credit_s=1., staging_s=1., epochs_s=[2., 1.], save_s=1.,
                     decisions_s=.25, games_s=.25, total_s=8., early_credit_s=.2, reused_credit=False)
        update = dict(iteration=0, games=2, decisions=2, forced_passes=3, corp_wins=1, teacher_free=True,
                      decisions_per_second=1., behavior_sha256='a'*64, rollout_sha256='b'*64)
        return dict(segment=400., wall_s=19., files=files, shuffle={}, cpu=[1], cuda=None,
                    log=[dict(self.audit, verified=2), update, dict(ppo=metrics), dict(ppo=metrics.copy()), timer])

    def proof(self, row):
        return _round(self.root, 0, self.spec, row)

    def test_absolute_timer_separate_from_exact_proof(self):
        original = self.commit()
        expected, timing = self.proof(original)
        self.assertEqual((timing['start'], timing['end'], timing['ppo_s']), (411., 419., 3.))
        self.audit['native_s'] = 1.5
        faster = self.commit()
        faster['segment'] += 10
        self.assertEqual(self.proof(faster)[0], expected)
        with self.assertRaisesRegex(ValueError, 'uncommitted'):
            self.proof(original)
        for edit in (lambda r: r['log'][1].update(behavior_sha256='c'*64),
                     lambda r: r['log'][1].update(rollout_sha256='d'*64),
                     lambda r: r['log'][2]['ppo'].update(policy_loss=.01),
                     lambda r: r['log'][3]['ppo'].update(entropy=2.),
                     lambda r: r['cpu'].append(2)):
            changed = deepcopy(faster)
            edit(changed)
            self.assertNotEqual(self.proof(changed)[0], expected)
        self.write('.pt', 'other weights')
        with self.assertRaisesRegex(ValueError, 'uncommitted'):
            self.proof(faster)
        self.assertNotEqual(self.proof(self.commit())[0], expected)

    def test_reject_resealed_partial_evidence_and_shuffled_inputs(self):
        for edit in (lambda r: r['log'][1].update(teacher_free=False),
                     lambda r: r['log'][1].update(forced_passes=1),
                     lambda r: r['log'].pop(3),
                     lambda r: r['log'][2]['ppo'].update(steps=2),
                     lambda r: r['log'][3]['ppo'].update(choices=1)):
            marker = self.commit()
            edit(marker)
            with self.assertRaises(ValueError):
                self.proof(marker)
        self.checked[1]['digest'] = 'bad'
        with self.assertRaisesRegex(ValueError, 'audit'):
            self.proof(self.commit())
        self.checked[1]['digest'] = '1'*64
        changed = deepcopy(self.snapshot)
        changed['pairs'][0][0]['cards'] = {'b': 2, 'a': 1}
        self.write('.json', changed)
        with self.assertRaisesRegex(ValueError, 'ordered'):
            self.proof(self.commit())

    def test_retry_preserves_unrelated_games_and_original_deal(self):
        self.audit['replayed'] = [1]
        subset = dict(self.snapshot, games=1, parallel=1, ordinals=[1], pairs=self.spec['pairs'][1:])
        self.write('.retry.json', subset)
        self.write('.provisional.json', [[0, 1], []])
        self.proof(self.commit())
        self.write('.retry.json', dict(subset, ordinals=[0]))
        with self.assertRaisesRegex(ValueError, 'repair schedule'):
            self.proof(self.commit())
        self.write('.retry.json', subset)
        self.write('.provisional.json', [[1, 0], []])
        with self.assertRaisesRegex(ValueError, 'unrelated'):
            self.proof(self.commit())
