"""A new predecessor must never bypass the old Unroll condition or publication check."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import after_cadence as operator
import unroll_follow
import stream_follow


class AfterCadence(unittest.TestCase):
    def test_require_complete_matching_replication_regardless_of_sign(self):
        with TemporaryDirectory() as tmp:
            proof = Path(tmp)/'cadence.verified.json'
            for passed in (True, False):
                report = dict(games=69120, replication=dict(passes=passed), scores=[1, 3])
                proof.write_text(json.dumps(report))
                operator.decision(proof, lambda _: dict(report, scores=(1, 3)))
                for different in (dict(report, scores=[3, 1]), dict(report, games=69119),
                                  dict(report, replication=dict(passes=not passed))):
                    with self.assertRaises(ValueError):
                        operator.decision(proof, lambda _: different)
                for invalid in (dict(report, games=69119), dict(report, replication={}),
                                dict(report, replication=dict(passes=int(passed)))):
                    proof.write_text(json.dumps(invalid))
                    with self.assertRaises(ValueError):
                        operator.decision(proof, lambda _: invalid)

    def test_previous_attempt_still_uses_original_rule(self):
        class Reached(Exception):
            pass
        folder = operator.plan.TARGET.absolute()/'attempt-test'
        for active, other, path in (
                (operator, unroll_follow, 'cloud-cadence-e1304'),
                (unroll_follow, operator, 'cloud-sequence-e1276')):
            after = Path(path)/'attempt-previous'
            with patch.object(active, 'gate', side_effect=Reached) as called, patch.object(other, 'gate') as unused:
                with self.assertRaises(Reached):
                    stream_follow.run(folder, Path('receipt'), operator.plan.LAUNCH, 0,
                                      Path('tools'), after=after, quoted=True)
                called.assert_called_once_with(folder, Path('receipt'), operator.plan.LAUNCH, 0, after)
                unused.assert_not_called()


if __name__ == '__main__':
    unittest.main()
