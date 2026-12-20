"""A matched credit fork must reconstruct the ordinary opening, not the changed targets."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import continued_training as trial


class MatchedOpening(unittest.TestCase):
    def test_match_both_ordinary_inputs_and_reject_changed_audit_or_recipe(self):
        with TemporaryDirectory() as location:
            first, second = [Path(location)/key for key in ('ordinary', 'two_step')]
            details = {}
            for root in (first, second):
                details[root] = {}
                for a in 'ab':
                    folder = root/'graph'/(a+'-graph')
                    folder.mkdir(parents=True)
                    settings = dict(workload=str(root), seed=42, epochs=2)
                    row = dict(iteration=0, teacher_free=True, decisions=9,
                               rollout_sha256='rollout', behavior_sha256='ordinary')
                    if root == second:
                        row.update(baseline_behavior_sha256='ordinary', behavior_sha256='modified')
                        settings['two_step_credit'] = True
                    folder.with_suffix('.log').write_text(json.dumps(row))
                    (folder/'0000.audit.json').write_text(json.dumps(dict(checked=[a], replayed=[], disputed=[])))
                    (folder/'0000.json').write_text(a)
                    (folder/'0000.choices.json').write_text('[[0, 1]]')
                    details[root][a] = dict(checkpoints=[root.name]), [1, 0], settings
            config = dict(dispatch=True, two_step=True)
            with patch.object(trial, 'report', lambda root, _: (root.name, details[root])):
                self.assertEqual(trial.compare(first, second, config),
                                 dict(control='ordinary', two_step='two_step'))
                details[second]['b'][2]['seed'] += 1
                with self.assertRaisesRegex(ValueError, 'shuffle'):
                    trial.compare(first, second, config)
                details[second]['b'][2]['seed'] -= 1
                details[second]['a'][1].reverse()
                with self.assertRaisesRegex(ValueError, 'shuffle'):
                    trial.compare(first, second, config)
                details[second]['a'][1].reverse()
                folder = second/'graph/b-graph'
                audit = folder/'0000.audit.json'
                before = audit.read_bytes()
                audit.write_text(json.dumps(dict(checked=['b'], replayed=[0], disputed=[0])))
                with self.assertRaisesRegex(ValueError, 'audit'):
                    trial.compare(first, second, config)
                audit.write_bytes(before)
                log = folder.with_suffix('.log')
                log.write_text(json.dumps(dict(json.loads(log.read_bytes()), baseline_behavior_sha256='other')))
                with self.assertRaisesRegex(ValueError, 'PPO input mismatch'):
                    trial.compare(first, second, config)
