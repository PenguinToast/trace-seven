"""A deliberately bounded repair trace can still fail policy input parity."""
import json
from pathlib import Path
import subprocess
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import repair_replay as replay


class RepairReplay(unittest.TestCase):
    def test_compact_fixture_keeps_registration_order_and_deal_index(self):
        cases = {}
        for key, spec in {**replay.CASES, 'memory': replay.MEMORY}.items():
            _, deal, _, steps, _ = spec
            work = dict(games=432, seed=key, pairs=[None]*432)
            work['pairs'][deal] = [{'cards': {'z': 2, 'a': 1}}, {'cards': {'q': 3}}]
            cases[key] = ('a'*64, dict(deal=deal, steps=steps, work=work))
        raw = replay.encode_fixtures(cases)
        with patch.object(replay, 'FIXTURES', replay.digest(raw)):
            restored = replay.decode_fixtures(raw)
            self.assertEqual(replay.encode_fixtures(restored), raw)
            for name, (_, case) in restored.items():
                self.assertEqual(case['deal'], cases[name][1]['deal'])
                pairs = case['work']['pairs']
                self.assertEqual(len(pairs), 432)
                self.assertEqual(list(pairs[case['deal']][0]['cards']), ['z', 'a'])
            with self.assertRaisesRegex(ValueError, 'Changed E900 repair'):
                replay.decode_fixtures(raw.replace(b'"z":2', b'"z":3'))

    def verify(self, complete=False, **changes):
        # E1033 returns status 1 for every truncated path, even a clean one.
        report = dict(passed=complete, complete=int(complete), truncated=int(not complete),
                      first={}, unsupported=0, checkedSamples=95, checkedStates=8, checkedMenus=7,
                      checkedTensors=7, differentTensors=0, firstTensor={}, tensorDifferences={}, tensorFailures=[])
        report.update(changes)
        proc = subprocess.CompletedProcess([], int(not complete), stdout=json.dumps(report).encode())
        with patch.object(replay.subprocess, 'run', return_value=proc):
            return replay.verify(['sim'], b'trace', 7, complete)

    def test_bounded_trace_must_match_every_tensor_even_with_equal_menus_and_states(self):
        self.assertEqual(self.verify(), dict(sha256=replay.digest(b'trace'), steps=7, samples=95, complete=False))
        with self.assertRaisesRegex(ValueError, r'firstTensor.*state\.1.*step.*2'):
            self.verify(differentTensors=1, firstTensor={'state.1': dict(step=2, native=0, oracle=1)},
                        tensorDifferences={'state.1': 1}, tensorFailures=[dict(game=0, step=2, field='state.1')])

    def test_inconsistent_tensor_evidence_fails_for_prefixes_and_terminals(self):
        for complete in (False, True):
            for key, value in (('differentTensors', 1), ('firstTensor', {'state.1': dict(step=2)}),
                               ('tensorDifferences', {'state.1': 1}), ('tensorFailures', [dict(step=2)])):
                with self.subTest(complete=complete, field=key), self.assertRaises(ValueError):
                    self.verify(complete, **{key: value})


if __name__ == '__main__':
    unittest.main()
